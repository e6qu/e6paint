//! e6paint relay: WebSocket rooms, token auth, snapshot persistence.
//!
//! Clients exchange tagged binary frames (see [`room`]) and ephemeral presence JSON.
//! The relay holds a live [`loro::LoroDoc`] per active room: incoming batches are
//! committed to SQLite before fanout. Periodic snapshots compact committed journal
//! prefixes in the background while the room accepts later edits. Joiners receive
//! a snapshot followed by later updates. The wire protocol is the only coupling
//! to the app.

mod access;
mod account;
mod admin;
pub use admin::{GuestActivity, activity_receiver};

pub use account::AccountSave;
mod delivery;
pub mod monitoring;
mod outbound;
mod people;
pub mod room;
mod room_work;
pub mod store;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use tokio::sync::{broadcast, mpsc, oneshot};

use access::Role;
use outbound::{Outgoing, SEND_DEADLINE};
use room::{
    PeerId, RoomHandles, RoomMsg, TAG_BATCH, TAG_COMMITTED, TAG_PING, TAG_PONG, TAG_PRESENCE,
    TAG_PROFILE, TAG_SNAPSHOT, TAG_TRACKED_BATCH, TAG_WELCOME,
};

pub(crate) type RoomRegistry = Mutex<HashMap<String, Arc<RoomHandles>>>;

/// Shared relay state: SQLite handle + live room registry.
pub struct RelayState {
    db_path: PathBuf,
    db: store::Database,
    rooms: Arc<RoomRegistry>,
    guests: Mutex<admin::GuestReport>,
    room_work: room_work::RoomWork,
    compact_every: usize,
    public_origin: Option<axum::http::HeaderValue>,
}

impl RelayState {
    /// Opens (creating) the database at `db_path`; `compact_every` is the room-doc
    /// journal checkpoint cadence handed to every room actor this state spawns.
    pub fn open(db_path: PathBuf, compact_every: usize) -> Result<Self, String> {
        let room_work = room_work::RoomWork::new()?;
        let db = store::Database::claim(&db_path)?;
        Ok(Self {
            db_path,
            db,
            rooms: Arc::new(Mutex::new(HashMap::new())),
            room_work,
            compact_every,
            public_origin: None,
            guests: Mutex::new(None),
        })
    }

    /// Require the first-party gateway's identity on multiplayer and account routes.
    /// This mode requires a listener reachable only by the gateway.
    pub fn with_public_origin(mut self, origin: &str) -> Result<Self, String> {
        self.public_origin = Some(account::public_origin(origin)?);
        Ok(self)
    }

    /// Database path (exposed for logging at startup).
    pub fn db_path(&self) -> &std::path::Path {
        &self.db_path
    }
}

/// The relay's HTTP/WS surface.
pub fn router(state: Arc<RelayState>) -> Router {
    let router = Router::new()
        .route("/healthz", get(healthz))
        .route("/rooms", post(create_room))
        .route("/ws/{room_id}", get(ws_upgrade));
    if state.public_origin.is_some() {
        router.merge(account::routes()).with_state(state)
    } else {
        router.with_state(state)
    }
}

/// Wait for a service-manager stop or an interactive interrupt.
pub async fn shutdown_signal() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::select! {
            pressed = tokio::signal::ctrl_c() => pressed,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await
    }
}

async fn healthz() -> impl IntoResponse {
    (
        StatusCode::OK,
        concat!("e6paint relay v", env!("CARGO_PKG_VERSION"), "\n"),
    )
}

/// POST /rooms: mint a room with write and read-only tokens. The JSON response
/// carries `room_id`, `token`, `read_token` — exactly the fields the web
/// client's join flow requires (the DAG keeps the two sides decoupled; this
/// comment and the e2e are the contract).
async fn create_room(
    State(state): State<Arc<RelayState>>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    if state.public_origin.is_some() {
        account::subject(&state, &headers, true)?;
    }
    let room = state
        .db
        .run(|db| store::create_managed_room(db))
        .await
        .map_err(|error| internal(&error))?;
    // The static client and relay can live on different origins. This public
    // POST only mints a fresh room, with no cookies or access to existing rooms.
    let mut response = Json(json!({
        "room_id": room.id,
        "token": room.token,
        "read_token": room.read_token,
        "owner_token": room.owner_token,
    }))
    .into_response();
    if state.public_origin.is_none() {
        response.headers_mut().insert(
            axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
            axum::http::HeaderValue::from_static("*"),
        );
    }
    Ok(response)
}

fn internal(message: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": message })),
    )
}

#[derive(serde::Deserialize)]
struct WsQuery {
    token: String,
    #[serde(default)]
    people: bool,
}

struct ConnectionGrant {
    role: Role,
    wants_people: bool,
    welcome: Vec<u8>,
    owner_profile: Option<(store::Database, String)>,
    owner_name: Option<String>,
}

/// WS /ws/{room_id}?token=…: authenticated realtime join.
#[axum::debug_handler]
async fn ws_upgrade(
    State(state): State<Arc<RelayState>>,
    Path(room_id): Path<String>,
    Query(query): Query<WsQuery>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<axum::response::Response, (StatusCode, Json<serde_json::Value>)> {
    if state.public_origin.is_some() {
        account::subject(&state, &headers, true)?;
    }
    let row = state
        .db
        .access(room_id.clone())
        .await
        .map_err(|error| internal(&error))?
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "no such room" })),
            )
        })?;
    let role = row.role(&query.token).ok_or_else(|| {
        (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "bad room token" })),
        )
    })?;
    let (handles, snapshot, updates) = join_room(&state, &room_id)
        .await
        .map_err(|err| internal(&err))?;
    let peer = PeerId::mint();
    let welcome = wrap(
        TAG_WELCOME,
        json!({
            "read_only": !role.can_edit(), "role": role.wire(), "peer": peer.0.as_str(),
            "owner_name": row.owner_name.as_deref(),
            "ordered_updates": true, "commit_acks": true,
            "share": role.can_invite(Role::Editor).then(|| json!({
                "editor": row.token,
                "viewer": role.can_invite(Role::Viewer).then_some(row.read_token).flatten(),
                "admin": role.can_invite(Role::Admin).then_some(row.admin_token).flatten(),
            })),
        })
        .to_string()
        .as_bytes(),
    );
    let grant = ConnectionGrant {
        role,
        wants_people: query.people,
        welcome,
        owner_profile: (role == Role::Owner).then(|| (state.db.clone(), room_id)),
        owner_name: row.owner_name,
    };
    Ok(upgrade
        .on_upgrade(move |socket| run_connection(socket, handles, peer, snapshot, updates, grant)))
}

/// Get (or create) the room actor's handles; the returned snapshot is the live doc's
/// current state — the single snapshot source, seeded from storage at actor spawn.
/// The registry guard is never held across an await (std Mutex is not Send).
async fn join_room(
    state: &RelayState,
    room_id: &str,
) -> Result<(Arc<RoomHandles>, Bytes, room::RoomBroadcast), String> {
    let handles = {
        let mut rooms = state.rooms.lock().map_err(|_| "room registry poisoned")?;
        if let Some(handles) = rooms
            .get(room_id)
            .filter(|handle| !handle.ingest.is_closed())
        {
            handles.clone()
        } else {
            let (ingest, ingest_rx) = mpsc::channel::<RoomMsg>(64);
            let (updates, _) = broadcast::channel(128);
            let (presence, _) = broadcast::channel(64);
            let (people, _) = tokio::sync::watch::channel(Vec::new());
            let handles = Arc::new(RoomHandles {
                ingest,
                presence,
                people,
            });
            rooms.insert(room_id.to_owned(), handles.clone());
            room::spawn(
                ingest_rx,
                updates,
                state.db.clone(),
                state.room_work.clone(),
                Arc::downgrade(&state.rooms),
                state.compact_every,
                room_id.to_owned(),
            );
            handles
        }
    };

    let (reply, receiver) = oneshot::channel();
    handles
        .ingest
        .send(RoomMsg::Snapshot { reply })
        .await
        .map_err(|_| "room closed during join".to_string())?;
    let snapshot = receiver
        .await
        .map_err(|_| "room closed during join".to_string())??;
    Ok((handles, snapshot.frame, snapshot.updates))
}

/// One connected peer: reader + writer halves over the tagged-frame protocol.
async fn run_connection(
    socket: WebSocket,
    handles: Arc<RoomHandles>,
    peer: PeerId,
    snapshot: Bytes,
    mut updates: room::RoomBroadcast,
    ConnectionGrant {
        role,
        wants_people,
        welcome,
        owner_profile,
        owner_name,
    }: ConnectionGrant,
) {
    use futures_util::StreamExt;

    let (mut sink, mut stream) = socket.split();
    log::info!("peer {peer:?} connected");

    // Joining peer receives the current snapshot first. The actor's reply is already a
    // tagged frame.
    if let Err(error) = outbound::send(&mut sink, Message::Binary(snapshot), SEND_DEADLINE).await {
        log::warn!("peer {peer:?} could not receive the room snapshot: {error}");
        return;
    }

    // Tell the peer its access level: a view-only client surfaces this instead of
    // silently dropping its edits on the floor.
    if let Err(error) =
        outbound::send(&mut sink, Message::Binary(welcome.into()), SEND_DEADLINE).await
    {
        log::warn!("peer {peer:?} could not receive its room grant: {error}");
        return;
    }

    let writer_peer = peer.clone();
    let mut participant = people::Participant::join(
        handles.people.clone(),
        &peer,
        role,
        owner_profile.is_some().then_some(owner_name).flatten(),
    );
    let mut roster = wants_people.then(|| {
        let mut receiver = handles.people.subscribe();
        receiver.mark_changed();
        receiver
    });
    let mut presence = handles.presence.subscribe();
    let (local_out_tx, mut local_out_rx) = mpsc::channel::<Message>(16);
    let writer = async move {
        loop {
            let frame = match outbound::next(
                &writer_peer,
                &mut updates,
                &mut presence,
                &mut local_out_rx,
                roster.as_mut(),
            )
            .await
            {
                Outgoing::Frame(frame) => frame,
                Outgoing::Rejoin(count) => {
                    log::warn!(
                        "peer {writer_peer:?} missed {count} committed updates and needs a snapshot"
                    );
                    if let Err(error) =
                        outbound::send(&mut sink, Message::Close(None), SEND_DEADLINE).await
                    {
                        log::warn!(
                            "peer {writer_peer:?} could not receive the room close: {error}"
                        );
                    }
                    break;
                }
                Outgoing::End => break,
            };
            if let Err(error) = outbound::send(&mut sink, frame, SEND_DEADLINE).await {
                log::warn!("peer {writer_peer:?} could not receive a room frame: {error}");
                break;
            }
        }
    };

    let ingest = handles.ingest.clone();
    let reader = async {
        while let Some(message) = stream.next().await {
            let Ok(message) = message else { break };
            match message {
                Message::Binary(bytes) if !bytes.is_empty() => match bytes[0] {
                    TAG_BATCH | TAG_TRACKED_BATCH => {
                        if !role.can_edit() {
                            log::warn!("peer {peer:?} attempted to edit a read-only room");
                            continue;
                        }
                        let (ack, start) = if bytes[0] == TAG_TRACKED_BATCH {
                            let Some(id) = bytes.get(1..9) else {
                                log::warn!("peer {peer:?} sent a tracked batch without its ID");
                                break;
                            };
                            (Some(id), 9)
                        } else {
                            (None, 1)
                        };
                        let (reply, result) = oneshot::channel();
                        if ingest
                            .send(RoomMsg::Batch {
                                peer: peer.clone(),
                                bytes: bytes.slice(start..),
                                reply,
                            })
                            .await
                            .is_err()
                            || !matches!(result.await, Ok(Ok(())))
                        {
                            break;
                        }
                        if let Some(id) = ack
                            && local_out_tx
                                .send(Message::Binary(wrap(TAG_COMMITTED, id).into()))
                                .await
                                .is_err()
                        {
                            break;
                        }
                    }
                    TAG_PRESENCE => match participant.pointer(&bytes[1..], !wants_people) {
                        Ok(pointer) => {
                            let _ = handles.presence.send((peer.clone(), pointer));
                        }
                        Err(error) => {
                            log::warn!("peer {peer:?} sent invalid pointer data: {error}")
                        }
                    },
                    TAG_PROFILE if wants_people => {
                        if bytes.len() > 161 {
                            log::warn!("peer {peer:?} sent an oversized display name");
                            continue;
                        }
                        let result = std::str::from_utf8(&bytes[1..])
                            .map_err(|error| error.to_string())
                            .and_then(|name| {
                                people::valid_name(name)
                                    .ok_or("Use a display name of 1–40 characters".into())
                            });
                        let name = match result {
                            Ok(name) => name,
                            Err(error) => {
                                log::warn!("peer {peer:?} sent an invalid display name: {error}");
                                continue;
                            }
                        };
                        if let Some((db, room)) = &owner_profile {
                            let (room, name) = (room.clone(), name.to_owned());
                            if let Err(error) = db
                                .run(move |conn| store::set_owner_name(conn, &room, &name))
                                .await
                            {
                                log::error!("Could not save the room owner's name: {error}");
                                break;
                            }
                        }
                        if let Err(error) = participant.rename(name) {
                            log::warn!("peer {peer:?} sent an invalid display name: {error}");
                        }
                    }
                    TAG_SNAPSHOT => {
                        log::warn!("peer {peer:?} sent a snapshot frame; ignored");
                    }
                    // Liveness is between the peer and its own connection: echoed
                    // here without the room actor so dead peers are detectable even
                    // while idle.
                    TAG_PING => {
                        let pong = wrap(TAG_PONG, &bytes[1..]);
                        if local_out_tx
                            .send(Message::Binary(pong.into()))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    _ => {}
                },
                Message::Close(_) => break,
                _ => {}
            }
        }
    };
    tokio::select! {
        () = writer => {}
        () = reader => {}
        () = handles.ingest.closed() => {}
    }
    log::info!("peer {peer:?} left");
}

fn wrap(tag: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 1);
    out.push(tag);
    out.extend_from_slice(payload);
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use axum::body::Body;
    pub(crate) use tower::ServiceExt;

    pub(crate) fn test_state() -> Result<Arc<RelayState>, Box<dyn std::error::Error>> {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "e6relay-{}-{}.db",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        Ok(Arc::new(RelayState::open(
            path,
            room::DEFAULT_COMPACT_EVERY_BATCHES,
        )?))
    }

    #[test]
    fn only_one_relay_owns_a_database() -> Result<(), Box<dyn std::error::Error>> {
        let first = test_state()?;
        let path = first.db_path().to_path_buf();
        assert!(RelayState::open(path.clone(), usize::MAX).is_err());
        drop(first);
        let reopened = RelayState::open(path, usize::MAX)?;
        assert!(reopened.db_path().is_file());
        Ok(())
    }

    #[tokio::test]
    async fn healthz_reports_ok_with_version() -> Result<(), Box<dyn std::error::Error>> {
        let request = axum::http::Request::builder()
            .uri("/healthz")
            .body(Body::empty())?;
        let response = router(test_state()?).oneshot(request).await?;
        assert_eq!(response.status(), StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn rooms_are_created_with_tokens() -> Result<(), Box<dyn std::error::Error>> {
        let app = router(test_state()?);
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/rooms")
            .body(Body::empty())?;
        let response = app.oneshot(request).await?;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .ok_or("missing CORS header")?,
            "*"
        );
        let body = http_body_util::BodyExt::collect(response.into_body())
            .await?
            .to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body)?;
        assert!(value["room_id"].as_str().is_some());
        assert!(value["token"].as_str().is_some());
        Ok(())
    }
}

#[cfg(test)]
mod ws_e2e_tests {
    use super::tests::{ServiceExt, test_state};
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use loro::{ExportMode, LoroDoc};
    use std::time::Duration;
    use tokio_tungstenite::tungstenite::Message;

    /// Spawn the relay on an ephemeral port; returns (addr, Arc state).
    async fn spawn_server()
    -> Result<(std::net::SocketAddr, Arc<RelayState>), Box<dyn std::error::Error>> {
        let state = test_state()?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let server_state = state.clone();
        tokio::spawn(async move {
            let _ = axum::serve(listener, router(server_state)).await;
        });
        Ok((addr, state))
    }

    #[allow(unused_variables)]
    async fn create_room(
        state: &Arc<RelayState>,
        addr: std::net::SocketAddr,
    ) -> Result<(String, String, String), Box<dyn std::error::Error>> {
        let app = router(state.clone());
        use axum::body::Body;
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("http://localhost/rooms")
            .body(Body::empty())?;
        let response = app.oneshot(request).await?;
        assert_eq!(response.status(), StatusCode::OK);
        let body = http_body_util::BodyExt::collect(response.into_body())
            .await?
            .to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body)?;
        Ok((
            value["room_id"].as_str().ok_or("room_id")?.to_owned(),
            value["token"].as_str().ok_or("token")?.to_owned(),
            value["read_token"].as_str().ok_or("read_token")?.to_owned(),
        ))
    }

    async fn connect(
        addr: std::net::SocketAddr,
        room: &str,
        token: &str,
    ) -> Result<
        (
            futures_util::stream::SplitSink<
                tokio_tungstenite::WebSocketStream<
                    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
                >,
                Message,
            >,
            futures_util::stream::SplitStream<
                tokio_tungstenite::WebSocketStream<
                    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
                >,
            >,
        ),
        Box<dyn std::error::Error>,
    > {
        let url = format!("ws://{addr}/ws/{room}?token={token}");
        let (socket, _) = tokio_tungstenite::connect_async(url).await?;
        Ok(socket.split())
    }

    async fn next_binary<S>(stream: &mut S) -> Result<Vec<u8>, Box<dyn std::error::Error>>
    where
        S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
            + std::marker::Unpin,
    {
        loop {
            let message = tokio::time::timeout(Duration::from_secs(5), stream.next())
                .await?
                .ok_or("stream ended before a frame arrived")?;
            match message? {
                Message::Binary(data) => return Ok(data.to_vec()),
                Message::Ping(_) | Message::Pong(_) | Message::Text(_) | Message::Frame(_) => {}
                Message::Close(_) => return Err("peer closed".into()),
            }
        }
    }

    async fn roster_until<S>(
        stream: &mut S,
        matches: impl Fn(&[serde_json::Value]) -> bool,
    ) -> Result<Vec<serde_json::Value>, Box<dyn std::error::Error>>
    where
        S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
            + std::marker::Unpin,
    {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let frame = next_binary(stream).await?;
                if frame[0] == room::TAG_ROSTER {
                    let people: Vec<serde_json::Value> = serde_json::from_slice(&frame[1..])?;
                    if matches(&people) {
                        return Ok(people);
                    }
                }
            }
        })
        .await?
    }

    #[tokio::test]
    async fn room_roles_keep_owner_credentials_private_and_gate_invitations()
    -> Result<(), Box<dyn std::error::Error>> {
        let (addr, state) = spawn_server().await?;
        let (id, editor, viewer) = create_room(&state, addr).await?;
        let room = state.db.access(id.clone()).await?.ok_or("Missing room")?;
        let owner = room.owner_token.ok_or("Missing owner credential")?;
        let admin = room.admin_token.ok_or("Missing admin invitation")?;

        for (role, token) in [
            ("owner", &owner),
            ("admin", &admin),
            ("editor", &editor),
            ("viewer", &viewer),
        ] {
            let (mut send, mut receive) = connect(addr, &id, token).await?;
            assert_eq!(next_binary(&mut receive).await?[0], TAG_SNAPSHOT);
            let welcome = next_binary(&mut receive).await?;
            assert_eq!(welcome[0], TAG_WELCOME);
            assert!(!String::from_utf8_lossy(&welcome[1..]).contains(&owner));
            let grant: serde_json::Value = serde_json::from_slice(&welcome[1..])?;
            assert_eq!(grant["role"], role);
            assert_eq!(grant["read_only"], role == "viewer");
            match role {
                "owner" => {
                    assert_eq!(grant["share"]["admin"], admin);
                    assert_eq!(grant["share"]["editor"], editor);
                    assert_eq!(grant["share"]["viewer"], viewer);
                }
                "admin" => {
                    assert!(grant["share"]["admin"].is_null());
                    assert_eq!(grant["share"]["editor"], editor);
                    assert_eq!(grant["share"]["viewer"], viewer);
                }
                _ => assert!(grant["share"].is_null()),
            }
            let mut batch = 1_u64.to_be_bytes().to_vec();
            batch.extend_from_slice(&sample_batch(role)?);
            send.send(Message::Binary(wrap(TAG_TRACKED_BATCH, &batch).into()))
                .await?;
            send.send(Message::Binary(vec![TAG_PING].into())).await?;
            let result = next_binary(&mut receive).await?;
            if role == "viewer" {
                assert_eq!(result, vec![TAG_PONG]);
            } else {
                assert_eq!(result, wrap(TAG_COMMITTED, &1_u64.to_be_bytes()));
            }
        }
        let (doc, _) = state.db.restore_room(&id)?;
        assert!(doc.get_map("proof").get("owner").is_some());
        assert!(doc.get_map("proof").get("admin").is_some());
        assert!(doc.get_map("proof").get("editor").is_some());
        assert!(doc.get_map("proof").get("viewer").is_none());
        Ok(())
    }

    #[tokio::test]
    async fn idle_people_and_pointer_identities_follow_their_connections()
    -> Result<(), Box<dyn std::error::Error>> {
        let (addr, state) = spawn_server().await?;
        let (room, editor, viewer) = create_room(&state, addr).await?;
        let (_, mut alice) = connect(addr, &room, &format!("{editor}&people=true")).await?;
        assert_eq!(next_binary(&mut alice).await?[0], TAG_SNAPSHOT);
        assert_eq!(next_binary(&mut alice).await?[0], TAG_WELCOME);
        let initial = roster_until(&mut alice, |people| people.len() == 1).await?;
        let (mut send, mut ben) = connect(addr, &room, &format!("{viewer}&people=true")).await?;
        assert_eq!(next_binary(&mut ben).await?[0], TAG_SNAPSHOT);
        let welcome = next_binary(&mut ben).await?;
        let grant: serde_json::Value = serde_json::from_slice(&welcome[1..])?;

        send.send(Message::Binary(wrap(TAG_PROFILE, b"Ben").into()))
            .await?;
        let people = roster_until(&mut alice, |people| {
            people.iter().any(|p| p["name"] == "Ben")
        })
        .await?;
        assert_eq!(people.len(), 2);
        let guest = people
            .iter()
            .find(|p| p["name"] == "Ben")
            .ok_or("Missing Ben")?;
        assert_eq!(guest["role"], "viewer");
        assert_eq!(guest["peer"], grant["peer"]);
        send.send(Message::Binary(
            wrap(TAG_PRESENCE, br#"{"peer":"sample","x":11,"y":21}"#).into(),
        ))
        .await?;
        let pointer = next_binary(&mut alice).await?;
        assert_eq!(pointer[0], TAG_PRESENCE);
        let pointer: serde_json::Value = serde_json::from_slice(&pointer[1..])?;
        assert_eq!(pointer["peer"], guest["peer"]);
        assert_eq!(pointer["name"], "Ben");

        send.send(Message::Close(None)).await?;
        let after = roster_until(&mut alice, |people| people.len() == 1).await?;
        assert_eq!(after, initial);
        Ok(())
    }

    /// A small board change encoded as a full-history batch (the proven protocol).
    fn sample_batch(marker: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        use loro::LoroDoc;
        let doc = LoroDoc::new();
        let map = doc.get_map("proof");
        map.insert(marker, marker)?;
        doc.commit();
        Ok(doc.export(ExportMode::all_updates())?)
    }

    #[tokio::test]
    async fn corrupt_checkpoint_refuses_joins_until_repaired()
    -> Result<(), Box<dyn std::error::Error>> {
        let state = test_state()?;
        state
            .db
            .run(|db| {
                store::insert_room(db, "damaged", "edit", "view")?;
                store::seed_snapshot(db, "damaged", b"damaged")
            })
            .await?;
        for _ in 0..2 {
            match join_room(&state, "damaged").await {
                Err(error) => assert!(error.contains("Invalid room checkpoint"), "{error}"),
                Ok(_) => return Err("Corrupt checkpoint admitted a peer".into()),
            }
        }
        state
            .db
            .run(|db| {
                let bytes = LoroDoc::new()
                    .export(ExportMode::Snapshot)
                    .map_err(|error| error.to_string())?;
                store::seed_snapshot(db, "damaged", &bytes)
            })
            .await?;
        let (_, snapshot, _) = join_room(&state, "damaged").await?;
        assert_eq!(snapshot[0], TAG_SNAPSHOT);
        Ok(())
    }

    #[tokio::test]
    async fn failed_append_stays_out_of_live_and_reopened_rooms()
    -> Result<(), Box<dyn std::error::Error>> {
        let state = test_state()?;
        state
            .db
            .run(|db| {
                store::insert_room(db, "test", "edit", "view")?;
                db.execute_batch(
                    "CREATE TRIGGER reject_batch BEFORE INSERT ON room_updates
                BEGIN SELECT RAISE(ABORT, 'injected write failure'); END;",
                )
                .map_err(|error| error.to_string())
            })
            .await?;
        let (handles, _, mut broadcast) = join_room(&state, "test").await?;
        let (reply, result) = oneshot::channel();
        handles
            .ingest
            .send(RoomMsg::Batch {
                peer: PeerId::mint(),
                bytes: sample_batch("uncommitted")?.into(),
                reply,
            })
            .await?;
        assert!(result.await?.is_err());
        let (_, snapshot, _) = join_room(&state, "test").await?;
        assert!(matches!(
            broadcast.try_recv(),
            Err(tokio::sync::broadcast::error::TryRecvError::Empty)
        ));
        let mirror = LoroDoc::new();
        mirror.import(&snapshot[1..])?;
        assert!(mirror.get_map("proof").get("uncommitted").is_none());
        let disk = store::Connection::open(state.db_path())?;
        let (recovered, _) = store::restore(&disk, "test")?;
        assert!(recovered.get_map("proof").get("uncommitted").is_none());
        Ok(())
    }

    #[tokio::test]
    async fn rejected_write_does_not_send_a_commit_receipt()
    -> Result<(), Box<dyn std::error::Error>> {
        let (addr, state) = spawn_server().await?;
        let (room, token, _) = create_room(&state, addr).await?;
        state
            .db
            .run(|db| {
                db.execute_batch(
                    "CREATE TRIGGER reject_batch BEFORE INSERT ON room_updates
                BEGIN SELECT RAISE(ABORT, 'injected write failure'); END;",
                )
                .map_err(|error| error.to_string())
            })
            .await?;
        let (mut tx, mut rx) = connect(addr, &room, &token).await?;
        assert_eq!(next_binary(&mut rx).await?[0], TAG_SNAPSHOT);
        assert_eq!(next_binary(&mut rx).await?[0], TAG_WELCOME);
        let mut tracked = 1_u64.to_be_bytes().to_vec();
        tracked.extend_from_slice(&sample_batch("not-stored")?);
        tx.send(Message::Binary(wrap(TAG_TRACKED_BATCH, &tracked).into()))
            .await?;
        if let Some(Ok(frame)) = tokio::time::timeout(Duration::from_secs(5), rx.next()).await? {
            assert!(matches!(frame, Message::Close(_)), "{frame:?}");
        }
        let (_, snapshot, _) = join_room(&state, &room).await?;
        let mirror = LoroDoc::new();
        mirror.import(&snapshot[1..])?;
        assert!(mirror.get_map("proof").get("not-stored").is_none());
        Ok(())
    }

    #[tokio::test]
    async fn cursor_backlog_never_enters_the_committed_stream()
    -> Result<(), Box<dyn std::error::Error>> {
        use tokio::sync::broadcast::error::TryRecvError;

        let (addr, state) = spawn_server().await?;
        let (room, token, _) = create_room(&state, addr).await?;
        let (handles, _, mut board) = join_room(&state, &room).await?;
        let mut presence = handles.presence.subscribe();
        let (mut tx, mut rx) = connect(addr, &room, &token).await?;
        assert_eq!(next_binary(&mut rx).await?[0], TAG_SNAPSHOT);
        assert_eq!(next_binary(&mut rx).await?[0], TAG_WELCOME);

        for x in 0..96 {
            let frame = wrap(
                TAG_PRESENCE,
                format!(r#"{{"peer":"cursor","x":{x},"y":0}}"#).as_bytes(),
            );
            tx.send(Message::Binary(frame.into())).await?;
        }
        tx.send(Message::Binary(vec![TAG_PING].into())).await?;
        assert_eq!(next_binary(&mut rx).await?, vec![TAG_PONG]);
        assert!(matches!(presence.try_recv(), Err(TryRecvError::Lagged(_))));
        assert!(matches!(board.try_recv(), Err(TryRecvError::Empty)));

        let edit = sample_batch("while-presence-lagged")?;
        tx.send(Message::Binary(wrap(TAG_BATCH, &edit).into()))
            .await?;
        tx.send(Message::Binary(vec![TAG_PING].into())).await?;
        assert_eq!(next_binary(&mut rx).await?, vec![TAG_PONG]);
        let (_, delivered) = board.try_recv()?;
        assert_eq!(&delivered[..], &wrap(TAG_BATCH, &edit));
        Ok(())
    }

    #[tokio::test(flavor = "current_thread")]
    async fn snapshot_subscription_starts_after_queued_commits()
    -> Result<(), Box<dyn std::error::Error>> {
        use tokio::sync::broadcast::error::TryRecvError;

        let state = test_state()?;
        state
            .db
            .run(|db| store::insert_room(db, "queued", "write", "view"))
            .await?;
        let (handles, _, _) = join_room(&state, "queued").await?;

        let (reply, committed) = oneshot::channel();
        handles.ingest.try_send(RoomMsg::Batch {
            peer: PeerId::mint(),
            bytes: sample_batch("before-snapshot")?.into(),
            reply,
        })?;
        // On this current-thread test runtime, queue the join behind the batch
        // before letting the actor run. Neither enqueue waits for buffer space.
        let (_, snapshot, mut updates) =
            tokio::task::unconstrained(join_room(&state, "queued")).await?;
        committed.await??;

        let mirror = LoroDoc::new();
        mirror.import(&snapshot[1..])?;
        assert!(mirror.get_map("proof").get("before-snapshot").is_some());
        assert!(matches!(updates.try_recv(), Err(TryRecvError::Empty)));

        let next = sample_batch("after-snapshot")?;
        let (reply, committed) = oneshot::channel();
        handles
            .ingest
            .send(RoomMsg::Batch {
                peer: PeerId::mint(),
                bytes: next.clone().into(),
                reply,
            })
            .await?;
        committed.await??;
        let (_, future) = updates.try_recv()?;
        assert_eq!(&future[..], &wrap(TAG_BATCH, &next));
        mirror.import(&future[1..])?;
        assert!(mirror.get_map("proof").get("after-snapshot").is_some());
        Ok(())
    }

    #[tokio::test]
    async fn snapshot_frames_are_shared_until_new_history_commits()
    -> Result<(), Box<dyn std::error::Error>> {
        let state = test_state()?;
        state
            .db
            .run(|db| store::insert_room(db, "cache", "write", "view"))
            .await?;
        let (room, first, _) = join_room(&state, "cache").await?;
        let (_, same, _) = join_room(&state, "cache").await?;
        assert_eq!(first.as_ptr(), same.as_ptr());

        let change = sample_batch("cached revision")?;
        let append = |bytes: Vec<u8>| async {
            let (reply, result) = oneshot::channel();
            room.ingest
                .send(RoomMsg::Batch {
                    peer: PeerId::mint(),
                    bytes: bytes.into(),
                    reply,
                })
                .await?;
            result.await??;
            Ok::<(), Box<dyn std::error::Error>>(())
        };
        append(change.clone()).await?;
        let (_, changed, _) = join_room(&state, "cache").await?;
        assert_ne!(first.as_ptr(), changed.as_ptr());
        let restored = LoroDoc::new();
        restored.import(&changed[1..])?;
        assert!(restored.get_map("proof").get("cached revision").is_some());

        append(change).await?;
        let (_, unchanged, _) = join_room(&state, "cache").await?;
        assert_eq!(changed.as_ptr(), unchanged.as_ptr());
        Ok(())
    }

    #[tokio::test]
    async fn room_edits_and_cold_joins_continue_while_a_checkpoint_waits()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut state =
            Arc::try_unwrap(test_state()?).map_err(|_| "A test room is already active")?;
        state.compact_every = 1;
        state.room_work = room_work::RoomWork::with_slots(4);
        let persisted = sample_batch("waiting in the journal")?;
        state
            .db
            .run(move |db| {
                store::insert_room(db, "busy", "edit", "view")?;
                store::insert_room(db, "cold", "edit", "view")?;
                store::append(db, "cold", &persisted)?;
                Ok(())
            })
            .await?;
        let (room, _, mut updates) = join_room(&state, "busy").await?;
        let (started, running) = oneshot::channel();
        let (release, stalled) = std::sync::mpsc::channel();
        let blocker = {
            let workers = state.room_work.clone();
            tokio::spawn(async move {
                workers
                    .run(room_work::Work::Checkpoint, move || {
                        started.send(()).map_err(|_| "Checkpoint observer left")?;
                        stalled
                            .recv_timeout(Duration::from_secs(5))
                            .map_err(|error| error.to_string())
                    })
                    .await
            })
        };
        running.await?;

        let append = |marker: &str| {
            let bytes = sample_batch(marker);
            let ingest = room.ingest.clone();
            async move {
                let (reply, result) = oneshot::channel();
                ingest
                    .send(RoomMsg::Batch {
                        peer: PeerId::mint(),
                        bytes: bytes?.into(),
                        reply,
                    })
                    .await?;
                result.await??;
                Ok::<(), Box<dyn std::error::Error>>(())
            }
        };
        let observed = tokio::time::timeout(Duration::from_secs(2), async {
            append("before checkpoint").await?;
            append("while checkpoint waits").await?;
            let (_, restored, _) = join_room(&state, "cold").await?;
            let watermark = state
                .db
                .run(|db| {
                    db.query_row(
                        "SELECT checkpoint_sequence FROM rooms WHERE id='busy'",
                        [],
                        |row| row.get::<_, i64>(0),
                    )
                    .map_err(|error| error.to_string())
                })
                .await?;
            Ok::<_, Box<dyn std::error::Error>>((watermark, restored))
        })
        .await;
        release.send(())?;
        let (watermark, restored) = observed??;
        assert_eq!(watermark, 0);
        blocker.await??;
        let joined = LoroDoc::new();
        joined.import(&restored[1..])?;
        assert!(
            joined
                .get_map("proof")
                .get("waiting in the journal")
                .is_some()
        );
        let (_, first) = updates.try_recv()?;
        let (_, second) = updates.try_recv()?;
        let replayed = LoroDoc::new();
        replayed.import(&first[1..])?;
        replayed.import(&second[1..])?;
        assert!(replayed.get_map("proof").get("before checkpoint").is_some());
        assert!(
            replayed
                .get_map("proof")
                .get("while checkpoint waits")
                .is_some()
        );
        Ok(())
    }

    #[tokio::test]
    async fn two_peers_exchange_snapshot_batches_and_presence()
    -> Result<(), Box<dyn std::error::Error>> {
        let (addr, state) = spawn_server().await?;
        let (room_id, token, read_token) = create_room(&state, addr).await?;

        // Peer A joins; every joiner (even into a fresh room) receives the live doc
        // snapshot first.
        let (mut a_tx, mut a_rx) = connect(addr, &room_id, &token).await?;
        let join_snapshot = next_binary(&mut a_rx).await?;
        assert_eq!(join_snapshot[0], TAG_SNAPSHOT);
        let join_welcome = next_binary(&mut a_rx).await?;
        assert_eq!(
            join_welcome[0], TAG_WELCOME,
            "joiners learn their access level"
        );

        // Liveness: a ping is echoed as a pong with identical payload.
        a_tx.send(Message::Binary(wrap(TAG_PING, br#"probe"#).into()))
            .await?;
        let pong = next_binary(&mut a_rx).await?;
        assert_eq!(pong[0], TAG_PONG);
        assert_eq!(&pong[1..], br#"probe"#);

        a_tx.send(Message::Binary(
            wrap(TAG_BATCH, &sample_batch("from-a")?).into(),
        ))
        .await?;

        // A payload-free heartbeat is also a barrier behind A's committed batch.
        a_tx.send(Message::Binary(vec![TAG_PING].into())).await?;
        assert_eq!(next_binary(&mut a_rx).await?, vec![TAG_PONG]);

        // Peer B joins later and receives a snapshot containing A's batch.
        let (mut b_tx, mut b_rx) = connect(addr, &room_id, &token).await?;
        let snapshot = next_binary(&mut b_rx).await?;
        assert_eq!(snapshot[0], TAG_SNAPSHOT, "joiners get a snapshot first");
        let welcome = next_binary(&mut b_rx).await?;
        assert_eq!(welcome[0], TAG_WELCOME, "joiners learn their access level");
        let mirror = LoroDoc::new();
        mirror.import(&snapshot[1..])?;
        assert!(
            format!("{:?}", mirror.get_map("proof").get_deep_value()).contains("from-a"),
            "snapshot carries A's marker"
        );

        let b_batch = sample_batch("from-b")?;
        let mut tracked = 1_u64.to_be_bytes().to_vec();
        tracked.extend_from_slice(&b_batch);
        b_tx.send(Message::Binary(wrap(TAG_TRACKED_BATCH, &tracked).into()))
            .await?;
        assert_eq!(
            next_binary(&mut b_rx).await?,
            wrap(TAG_COMMITTED, &1_u64.to_be_bytes())
        );
        let disk = store::Connection::open(state.db_path())?;
        let (recovered, _) = store::restore(&disk, &room_id)?;
        assert!(recovered.get_map("proof").get("from-a").is_some());
        assert!(recovered.get_map("proof").get("from-b").is_some());

        let fanout = next_binary(&mut a_rx).await?;
        assert_eq!(fanout, wrap(TAG_BATCH, &b_batch));

        // Reconnecting can repeat a committed batch whose previous receipt was lost.
        tracked[..8].copy_from_slice(&2_u64.to_be_bytes());
        b_tx.send(Message::Binary(wrap(TAG_TRACKED_BATCH, &tracked).into()))
            .await?;
        assert_eq!(
            next_binary(&mut b_rx).await?,
            wrap(TAG_COMMITTED, &2_u64.to_be_bytes())
        );

        // Presence is forwarded to the other peer only.
        a_tx.send(Message::Binary(
            wrap(TAG_PRESENCE, br#"{"peer":"a","name":"Ada","x":1,"y":2}"#).into(),
        ))
        .await?;
        let presence = next_binary(&mut b_rx).await?;
        assert_eq!(presence[0], TAG_PRESENCE);
        let pointer: serde_json::Value = serde_json::from_slice(&presence[1..])?;
        assert_eq!(pointer["name"], "Ada");
        assert_ne!(pointer["peer"], "a");

        // Bad tokens are rejected at upgrade time.
        let bad =
            tokio_tungstenite::connect_async(format!("ws://{addr}/ws/{room_id}?token=nope")).await;
        assert!(bad.is_err(), "wrong token must not upgrade");

        // Read-only peer: joins fine, presence routes, but batches are rejected.
        let (mut ro_tx, mut ro_rx) = connect(addr, &room_id, &read_token).await?;
        let ro_snapshot = next_binary(&mut ro_rx).await?;
        assert_eq!(ro_snapshot[0], TAG_SNAPSHOT);
        ro_tx
            .send(Message::Binary(
                wrap(TAG_BATCH, &sample_batch("from-ro")?).into(),
            ))
            .await?;
        ro_tx
            .send(Message::Binary(
                wrap(TAG_PRESENCE, br#"{"name":"View guest","x":4,"y":2}"#).into(),
            ))
            .await?;
        let presence = next_binary(&mut a_rx).await?;
        assert_eq!(presence[0], TAG_PRESENCE);
        let pointer: serde_json::Value = serde_json::from_slice(&presence[1..])?;
        assert_eq!(pointer["name"], "View guest");
        // A's next frame is B's presence echo order-safe? No: A receives ro presence
        // only if ro→A broadcast; assert A's board never sees the ro batch by
        // re-reading with a short timeout is flaky, so verify via B's snapshot instead:
        let (c_tx, mut c_rx) = connect(addr, &room_id, &token).await?;
        let fresh = next_binary(&mut c_rx).await?;
        assert_eq!(fresh[0], TAG_SNAPSHOT);
        let mirror = LoroDoc::new();
        mirror.import(&fresh[1..])?;
        assert!(
            !format!("{:?}", mirror.get_map("proof").get_deep_value()).contains("from-ro"),
            "read-only batches must not merge"
        );
        let _ = c_tx;
        Ok(())
    }
}
