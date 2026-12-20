//! Per-room actor. Writes reach SQLite before the actor broadcasts them.

use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use axum::body::Bytes;
use loro::LoroDoc;
use tokio::{
    sync::{broadcast, mpsc, oneshot},
    task::JoinHandle,
};

use super::{
    RoomRegistry,
    room_work::{RoomWork, Work},
    store::{self, Database, Sequence},
    wrap,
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
pub const TAG_ROSTER: u8 = 9;
pub const TAG_PROFILE: u8 = 10;

/// Opaque per-connection identity (uuid v4 minted by the WS handler).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PeerId(pub Arc<String>);

impl PeerId {
    pub fn mint() -> Self {
        Self(Arc::new(uuid::Uuid::new_v4().to_string()))
    }
}

/// Messages the connection tasks send into the room actor.
pub(crate) enum RoomMsg {
    /// The connection has already checked write access.
    Batch {
        peer: PeerId,
        bytes: Bytes,
        reply: oneshot::Sender<Result<(), String>>,
    },
    /// Hand off a snapshot with its matching live update stream.
    Snapshot {
        reply: oneshot::Sender<Result<RoomSnapshot, String>>,
    },
}

/// Default number of committed batches between periodic checkpoints.
pub const DEFAULT_COMPACT_EVERY_BATCHES: usize = 500;

pub(crate) type RoomBroadcast = broadcast::Receiver<(PeerId, Bytes)>;

pub(crate) struct RoomSnapshot {
    pub frame: Bytes,
    pub updates: RoomBroadcast,
}

/// Live sockets own a handle until they leave the room.
pub(crate) struct RoomHandles {
    pub ingest: mpsc::Sender<RoomMsg>,
    pub presence: broadcast::Sender<(PeerId, Bytes)>,
    pub people: crate::people::Roster,
}

/// A room actor owns the current document and is the only writer for its room.
pub(crate) fn spawn(
    mut ingest: mpsc::Receiver<RoomMsg>,
    updates: broadcast::Sender<(PeerId, Bytes)>,
    database: Database,
    workers: RoomWork,
    registry: Weak<RoomRegistry>,
    compact_every: usize,
    room_id: String,
) {
    tokio::spawn(async move {
        let (mut doc, mut journal) = match restore(&workers, &database, &room_id).await {
            Ok(restored) => restored,
            Err(error) => {
                refuse_room(&mut ingest, &room_id, &error).await;
                remove_closed(&registry, &room_id);
                return;
            }
        };
        let mut snapshot = None;
        let mut checkpoint_job = None;
        let mut batches = 0usize;
        let mut ticker = tokio::time::interval(Duration::from_secs(30));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            let (tick, checkpoint_finished) = tokio::select! {
                msg = ingest.recv() => {
                    match msg {
                        Some(RoomMsg::Batch { peer, bytes, reply }) => {
                            match accept(&workers, &database, &room_id, &doc, bytes).await {
                                Ok(Some((bytes, sequence))) => {
                                    journal = Some(sequence);
                                    snapshot = None;
                                    batches += 1;
                                    log::info!("batch from {} committed; broadcasting", peer.0);
                                    log::debug!(
                                        target: "e6_relay::geometry",
                                        "DOCDBG room={} {}",
                                        room_id,
                                        rectangle_bounds(&doc)
                                    );
                                    let _ = updates.send((peer, wrap(TAG_BATCH, &bytes).into()));
                                    let _ = reply.send(Ok(()));
                                }
                                Ok(None) => { let _ = reply.send(Ok(())); }
                                Err(error) => {
                                    log::warn!("batch from {} rejected: {error}", peer.0);
                                    let _ = reply.send(Err(error));
                                    // An import can apply part of a batch before reporting missing
                                    // dependencies. Only the durable past may serve the next request.
                                    match restore(&workers, &database, &room_id).await {
                                        Ok((restored, restored_journal)) => {
                                            doc = restored;
                                            snapshot = None;
                                            journal = restored_journal;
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
                        Some(RoomMsg::Snapshot { reply }) => {
                            let join = snapshot_frame(&workers, &doc, &mut snapshot).await.map(|frame| RoomSnapshot {
                                frame,
                                // The actor alone publishes updates, so the subscriber starts
                                // immediately after the document captured in the snapshot.
                                updates: updates.subscribe(),
                            });
                            let _ = reply.send(join);
                        }
                        None => break,
                    }
                    (false, false)
                },
                _ = ticker.tick() => (true, false),
                result = wait_checkpoint(&mut checkpoint_job) => {
                    checkpoint_job = None;
                    match result {
                        Ok(CheckpointDone { through, frame }) => {
                            if journal.is_some_and(|latest| latest <= through) {
                                if journal == Some(through) && snapshot.is_none() {
                                    snapshot = frame;
                                }
                                journal = None;
                            }
                        }
                        Err(error) => {
                            log::error!("Room {room_id} checkpoint failed: {error}");
                            // A retry can use the next tick. The durable journal stays intact.
                            batches = 0;
                        }
                    }
                    (false, true)
                }
            };
            if checkpoint_job.is_none()
                && (tick || batches >= compact_every.max(1))
                && let Some(through) = journal
            {
                checkpoint_job = Some(start_checkpoint(
                    workers.clone(),
                    database.clone(),
                    room_id.clone(),
                    through,
                    snapshot.clone(),
                ));
                batches = 0;
            }
            if (tick || checkpoint_finished) && checkpoint_job.is_none() {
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

async fn restore(
    workers: &RoomWork,
    database: &Database,
    room: &str,
) -> Result<(LoroDoc, Option<Sequence>), String> {
    let room = room.to_owned();
    let database = database.clone();
    workers
        .run(Work::Restore, move || database.restore_room(&room))
        .await
}

async fn accept(
    workers: &RoomWork,
    database: &Database,
    room: &str,
    doc: &LoroDoc,
    bytes: Bytes,
) -> Result<Option<(Bytes, Sequence)>, String> {
    // The actor waits for this job before serving any more requests for the document.
    let doc = doc.clone();
    let accepted = workers
        .run(Work::Edit, move || {
            let metadata = LoroDoc::decode_import_blob_meta(&bytes, false)
                .map_err(|error| error.to_string())?;
            if !matches!(
                metadata.mode,
                loro::EncodedBlobMode::Updates | loro::EncodedBlobMode::OutdatedRle
            ) {
                return Err("Expected a Loro update batch".into());
            }
            Ok(store::import_complete(&doc, &bytes)?.then_some(bytes))
        })
        .await?;
    let Some(bytes) = accepted else {
        return Ok(None);
    };
    let room = room.to_owned();
    database
        .run(move |conn| {
            let sequence = store::append(conn, &room, &bytes)?;
            Ok(Some((bytes, sequence)))
        })
        .await
}

async fn snapshot_frame(
    workers: &RoomWork,
    doc: &LoroDoc,
    cached: &mut Option<Bytes>,
) -> Result<Bytes, String> {
    if let Some(frame) = cached {
        return Ok(frame.clone());
    }
    let doc = doc.clone();
    let frame = workers
        .run(Work::Snapshot, move || {
            export_snapshot(&doc).map(|bytes| Bytes::from(wrap(TAG_SNAPSHOT, &bytes)))
        })
        .await?;
    *cached = Some(frame.clone());
    Ok(frame)
}

struct CheckpointDone {
    through: Sequence,
    frame: Option<Bytes>,
}

async fn wait_checkpoint(
    job: &mut Option<JoinHandle<Result<CheckpointDone, String>>>,
) -> Result<CheckpointDone, String> {
    match job {
        Some(job) => job.await.map_err(|error| error.to_string())?,
        None => std::future::pending().await,
    }
}

fn start_checkpoint(
    workers: RoomWork,
    database: Database,
    room: String,
    through: Sequence,
    cached: Option<Bytes>,
) -> JoinHandle<Result<CheckpointDone, String>> {
    tokio::spawn(async move {
        // Encoding a clone of the live document would share its locks. Replay the
        // fixed durable prefix on an independent document when no frame is cached.
        let frame = match cached {
            Some(frame) => Some(frame),
            None => {
                let reader = database.clone();
                let room = room.clone();
                workers
                    .run(Work::Checkpoint, move || {
                        reader
                            .checkpoint_source(&room, through)?
                            .map(|doc| {
                                export_snapshot(&doc)
                                    .map(|bytes| Bytes::from(wrap(TAG_SNAPSHOT, &bytes)))
                            })
                            .transpose()
                    })
                    .await?
            }
        };
        let Some(frame) = frame else {
            return Ok(CheckpointDone {
                through,
                frame: None,
            });
        };
        let result = database
            .run(move |conn| {
                let installed = store::checkpoint(conn, &room, through, &frame[1..])?;
                Ok(installed.then_some(frame))
            })
            .await?;
        Ok(CheckpointDone {
            through,
            frame: result,
        })
    })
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
