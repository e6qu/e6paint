//! Per-room actor. Writes reach SQLite before the actor broadcasts them.

use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use loro::LoroDoc;
use tokio::sync::{mpsc, oneshot};

use super::{
    RoomRegistry,
    store::{self, Database},
};

/// WS binary payloads carry a one-byte tag: `1` = board update batch (Loro updates),
/// `2` = presence JSON, `3` = snapshot.
pub const TAG_BATCH: u8 = 1;
pub const TAG_PRESENCE: u8 = 2;
pub const TAG_SNAPSHOT: u8 = 3;
pub const TAG_WELCOME: u8 = 4;
pub const TAG_PING: u8 = 5;
pub const TAG_PONG: u8 = 6;
pub const TAG_TRACKED_BATCH: u8 = 7;
pub const TAG_COMMITTED: u8 = 8;

/// Opaque per-connection identity (uuid v4 minted by the WS handler).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PeerId(pub Arc<String>);

impl PeerId {
    pub fn mint() -> Self {
        Self(Arc::new(uuid::Uuid::new_v4().to_string()))
    }
}

/// Messages the connection tasks send into the room actor.
pub enum RoomMsg {
    /// The connection has already checked write access.
    Batch {
        peer: PeerId,
        bytes: Vec<u8>,
        reply: oneshot::Sender<Result<(), String>>,
    },
    /// A peer sent ephemeral presence JSON.
    Presence { peer: PeerId, json: String },
    /// A joining peer requests the current snapshot.
    Snapshot {
        reply: oneshot::Sender<Result<Vec<u8>, String>>,
    },
}

/// Default number of committed batches between periodic checkpoints.
pub const DEFAULT_COMPACT_EVERY_BATCHES: usize = 500;

pub type RoomBroadcast = tokio::sync::broadcast::Receiver<(PeerId, u8, Vec<u8>)>;

/// Handles a connection task holds to talk to the room actor and hear broadcasts.
#[derive(Clone)]
pub struct RoomHandles {
    pub ingest: mpsc::Sender<RoomMsg>,
    pub broadcast: tokio::sync::broadcast::Sender<(PeerId, u8, Vec<u8>)>,
}

/// A room actor owns the current document and is the only writer for its room.
pub(crate) fn spawn(
    mut ingest: mpsc::Receiver<RoomMsg>,
    broadcast: tokio::sync::broadcast::Sender<(PeerId, u8, Vec<u8>)>,
    database: Database,
    registry: Weak<RoomRegistry>,
    compact_every: usize,
    room_id: String,
) {
    tokio::spawn(async move {
        let (mut doc, mut journal_dirty) = match restore(&database, &room_id).await {
            Ok(restored) => restored,
            Err(error) => {
                refuse_room(&mut ingest, &room_id, &error).await;
                remove_closed(&registry, &room_id);
                return;
            }
        };
        let mut batches = 0usize;
        let mut ticker = tokio::time::interval(Duration::from_secs(30));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            let checkpoint_due = tokio::select! {
                msg = ingest.recv() => {
                    match msg {
                        Some(RoomMsg::Batch { peer, bytes, reply }) => {
                            match accept(&database, &room_id, &doc, bytes).await {
                                Ok(Some(bytes)) => {
                                    journal_dirty = true;
                                    batches += 1;
                                    log::info!("batch from {} committed; broadcasting", peer.0);
                                    log::debug!(
                                        target: "e6_relay::geometry",
                                        "DOCDBG room={} {}",
                                        room_id,
                                        rectangle_bounds(&doc)
                                    );
                                    let _ = broadcast.send((peer, TAG_BATCH, bytes));
                                    let _ = reply.send(Ok(()));
                                }
                                Ok(None) => { let _ = reply.send(Ok(())); }
                                Err(error) => {
                                    log::warn!("batch from {} rejected: {error}", peer.0);
                                    let _ = reply.send(Err(error));
                                    // An import can apply part of a batch before reporting missing
                                    // dependencies. Only the durable past may serve the next request.
                                    match restore(&database, &room_id).await {
                                        Ok((restored, dirty)) => {
                                            doc = restored;
                                            journal_dirty = dirty;
                                        }
                                        Err(error) => {
                                            refuse_room(&mut ingest, &room_id, &error).await;
                                            remove_closed(&registry, &room_id);
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        Some(RoomMsg::Presence { peer, json }) => {
                            let _ = broadcast.send((peer, TAG_PRESENCE, json.into_bytes()));
                        }
                        Some(RoomMsg::Snapshot { reply }) => {
                            let snapshot = export_snapshot(&doc).map(|bytes| wrap(TAG_SNAPSHOT, &bytes));
                            let _ = reply.send(snapshot);
                        }
                        None => break,
                    }
                    false
                },
                _ = ticker.tick() => true,
            };
            if journal_dirty && (checkpoint_due || batches >= compact_every.max(1)) {
                match checkpoint(&database, &room_id, &doc).await {
                    Ok(()) => {
                        journal_dirty = false;
                        batches = 0;
                    }
                    Err(error) => {
                        log::error!("Room {room_id} checkpoint failed: {error}");
                        // Reattempt on the next timer tick. The committed journal stays intact.
                        batches = 0;
                    }
                }
            }
            if checkpoint_due {
                match evict_idle(&registry, &room_id, &ingest) {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(error) => {
                        log::error!("Room {room_id} could not check for idle eviction: {error}")
                    }
                }
            }
        }
    });
}

async fn refuse_room(ingest: &mut mpsc::Receiver<RoomMsg>, room: &str, error: &str) {
    let message = format!("Room {room} could not recover: {error}");
    log::error!("{message}");
    ingest.close();
    while let Some(message_in) = ingest.recv().await {
        match message_in {
            RoomMsg::Snapshot { reply } => {
                let _ = reply.send(Err(message.clone()));
            }
            RoomMsg::Batch { reply, .. } => {
                let _ = reply.send(Err(message.clone()));
            }
            RoomMsg::Presence { .. } => {}
        }
    }
}

fn remove_closed(registry: &Weak<RoomRegistry>, room: &str) {
    if let Some(registry) = registry.upgrade() {
        match registry.lock() {
            Ok(mut rooms) => {
                if rooms
                    .get(room)
                    .is_some_and(|handle| handle.ingest.is_closed())
                {
                    rooms.remove(room);
                }
            }
            Err(error) => log::error!("Could not remove closed room {room}: {error}"),
        }
    }
}

fn evict_idle(
    registry: &Weak<RoomRegistry>,
    room: &str,
    ingest: &mpsc::Receiver<RoomMsg>,
) -> Result<bool, String> {
    let Some(registry) = registry.upgrade() else {
        return Ok(true);
    };
    let mut rooms = registry.lock().map_err(|_| "Room registry poisoned")?;
    // A joining socket owns its handle before releasing this lock. Only the
    // actor makes this decision, after its last durable write and with an empty inbox.
    if rooms
        .get(room)
        .is_some_and(|handle| Arc::strong_count(handle) == 1)
        && ingest.is_empty()
    {
        rooms.remove(room);
        return Ok(true);
    }
    Ok(false)
}

async fn restore(database: &Database, room: &str) -> Result<(LoroDoc, bool), String> {
    let room = room.to_owned();
    database.run(move |conn| store::restore(conn, &room)).await
}

async fn accept(
    database: &Database,
    room: &str,
    doc: &LoroDoc,
    bytes: Vec<u8>,
) -> Result<Option<Vec<u8>>, String> {
    let metadata =
        LoroDoc::decode_import_blob_meta(&bytes, false).map_err(|error| error.to_string())?;
    if !matches!(
        metadata.mode,
        loro::EncodedBlobMode::Updates | loro::EncodedBlobMode::OutdatedRle
    ) {
        return Err("Expected a Loro update batch".into());
    }
    if !store::import_complete(doc, &bytes)? {
        return Ok(None);
    }
    let room = room.to_owned();
    database
        .run(move |conn| {
            store::append(conn, &room, &bytes)?;
            Ok(Some(bytes))
        })
        .await
}

async fn checkpoint(database: &Database, room: &str, doc: &LoroDoc) -> Result<(), String> {
    let room = room.to_owned();
    let snapshot = export_snapshot(doc)?;
    database
        .run(move |conn| store::checkpoint(conn, &room, &snapshot))
        .await
}

/// Browser drag tests need numeric bounds. Never log the full document,
/// which can include private notes and uploaded files.
fn rectangle_bounds(doc: &LoroDoc) -> serde_json::Value {
    use loro::{Container, LoroValue, ValueOrContainer};
    let mut bounds = Vec::new();
    doc.get_map("elements").for_each(|_, entry| {
        let ValueOrContainer::Container(Container::Map(element)) = entry else {
            return;
        };
        if !matches!(element.get("kind"), Some(ValueOrContainer::Value(LoroValue::String(kind))) if kind.as_str() == "rect") {
            return;
        }
        let mut rect = serde_json::json!({"kind": "rect"});
        for key in ["x", "y", "w", "h"] {
            let Some(ValueOrContainer::Value(LoroValue::Double(value))) = element.get(key) else {
                return;
            };
            rect[key] = value.into();
        }
        bounds.push(rect);
    });
    serde_json::Value::Array(bounds)
}

fn export_snapshot(doc: &LoroDoc) -> Result<Vec<u8>, String> {
    doc.export(loro::ExportMode::Snapshot)
        .map_err(|err| err.to_string())
}

fn wrap(tag: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 1);
    out.push(tag);
    out.extend_from_slice(payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_diagnostics_exclude_board_content() -> Result<(), Box<dyn std::error::Error>> {
        let doc = LoroDoc::new();
        let rect = doc
            .get_map("elements")
            .insert_container("id", loro::LoroMap::new())?;
        rect.insert("kind", "rect")?;
        rect.insert("text", "private")?;
        rect.insert("png", vec![42_u8])?;
        for key in ["x", "y", "w", "h"] {
            rect.insert(key, 1.0_f64)?;
        }
        assert_eq!(
            rectangle_bounds(&doc),
            serde_json::json!([
                {"kind": "rect", "x": 1.0, "y": 1.0, "w": 1.0, "h": 1.0}
            ])
        );
        Ok(())
    }
}
