//! Guest URLs are private capabilities, independent of OAuth identities.
//! Persist only their digests. Nothing retains an idle editor in memory.
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const IDLE: i64 = 900;
const LIMIT: usize = 16 * 1024 * 1024;
const REV: &str = "e6paint-board-revision";
type Key = [u8; 32];

#[derive(Debug)]
enum Failure {
    Full,
    Busy,
    Missing,
    Conflict,
    Invalid,
    Storage,
}
impl Failure {
    fn message(&self) -> &'static str {
        match self {
            Self::Full => {
                "All 100 guest boards are saved. Delete an unused guest board to free a slot."
            }
            Self::Busy => {
                "All 10 guest sessions are active. Try again after a guest has been idle for 15 minutes."
            }
            Self::Missing => "Guest board not found. Check the private link.",
            Self::Conflict => {
                "The guest board changed elsewhere. Export your edits before reloading."
            }
            Self::Invalid => "Invalid guest request or board.",
            Self::Storage => "Guest storage is unavailable.",
        }
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Full | Self::Busy => StatusCode::TOO_MANY_REQUESTS,
            Self::Missing => StatusCode::NOT_FOUND,
            Self::Conflict => StatusCode::CONFLICT,
            Self::Invalid => StatusCode::BAD_REQUEST,
            Self::Storage => StatusCode::SERVICE_UNAVAILABLE,
        };
        (status, Json(json!({"error":self.message()}))).into_response()
    }
}
impl From<rusqlite::Error> for Failure {
    fn from(error: rusqlite::Error) -> Self {
        log::error!("Guest database operation failed: {error}");
        Self::Storage
    }
}
fn key(id: &str) -> Result<Key, Failure> {
    let uuid = Uuid::parse_str(id).map_err(|_| Failure::Missing)?;
    if uuid.to_string() != id || uuid.get_version_num() != 4 {
        return Err(Failure::Missing);
    }
    Ok(Sha256::digest(uuid.as_bytes()).into())
}

#[derive(Clone)]
struct Guests {
    path: PathBuf,
    tools: Arc<Vec<Value>>,
}
impl Guests {
    fn new(path: PathBuf) -> Result<Self, String> {
        let db = Connection::open(&path).map_err(|e| e.to_string())?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS guests(
            id BLOB PRIMARY KEY, touched INTEGER NOT NULL,
            revision INTEGER NOT NULL, board BLOB NOT NULL
        ) WITHOUT ROWID;",
        )
        .map_err(|e| e.to_string())?;
        Ok(Self {
            path,
            tools: Arc::new(e6_app::server::mcp_catalog()?),
        })
    }
    async fn db<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Connection, i64) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || {
            let mut db =
                Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
            db.busy_timeout(Duration::from_secs(5))?;
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| Failure::Storage)?
                .as_secs() as i64;
            f(&mut db, now)
        })
        .await
        .map_err(|_| Failure::Storage)?
    }
}

// One write transaction admits new guests and reactivates existing ones.
// An expired row stops counting at the boundary, without a timer or eviction.
fn admit(db: &mut Connection, now: i64, id: Key, new: bool) -> Result<(), Failure> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let cutoff = now - IDLE;
    if new {
        if tx.query_row("SELECT count(*) FROM guests", [], |row| {
            row.get::<_, i64>(0)
        })? >= 100
        {
            return Err(Failure::Full);
        }
    } else if tx
        .query_row("SELECT touched FROM guests WHERE id=?", [id], |row| {
            row.get::<_, i64>(0)
        })
        .optional()?
        .ok_or(Failure::Missing)?
        > cutoff
    {
        tx.execute("UPDATE guests SET touched=? WHERE id=?", params![now, id])?;
        return Ok(tx.commit()?);
    }
    if tx.query_row(
        "SELECT count(*) FROM guests WHERE touched>?",
        [cutoff],
        |row| row.get::<_, i64>(0),
    )? >= 10
    {
        return Err(Failure::Busy);
    }
    if new {
        let blank = e6_doc::BoardDoc::new()
            .snapshot()
            .map_err(|_| Failure::Storage)?;
        tx.execute(
            "INSERT INTO guests VALUES(?,?,1,?)",
            params![id, now, blank],
        )?;
    } else {
        tx.execute("UPDATE guests SET touched=? WHERE id=?", params![now, id])?;
    }
    Ok(tx.commit()?)
}

fn load(db: &Connection, id: Key) -> Result<(i64, Vec<u8>), Failure> {
    db.query_row("SELECT revision,board FROM guests WHERE id=?", [id], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
    .optional()?
    .ok_or(Failure::Missing)
}
fn save(db: &Connection, id: Key, revision: i64, bytes: &[u8]) -> Result<(), Failure> {
    if bytes.len() > LIMIT {
        return Err(Failure::Invalid);
    }
    if db.execute(
        "UPDATE guests SET revision=revision+1,board=? WHERE id=? AND revision=?",
        params![bytes, id, revision],
    )? != 1
    {
        return Err(Failure::Conflict);
    }
    Ok(())
}

pub(super) enum Reporter {
    Local(Arc<e6_relay::RelayState>),
    Split(reqwest::Client, url::Url),
}

impl Reporter {
    async fn publish(&self, guests: &Guests) -> Result<(), String> {
        let rows = guests
            .db(|db, _| {
                let mut query =
                    db.prepare("SELECT id,touched,revision FROM guests ORDER BY touched DESC")?;
                let rows = query.query_map([], |r| {
                    let key: Key = r.get(0)?;
                    Ok(e6_relay::GuestActivity {
                        label: u32::from_be_bytes([key[0], key[1], key[2], key[3]]),
                        touched: r.get(1)?,
                        revision: r.get(2)?,
                    })
                })?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            })
            .await
            .map_err(|e| e.message().to_owned())?;
        match self {
            Self::Local(state) => state.report_guests(rows),
            Self::Split(client, url) => {
                let status = client
                    .put(url.clone())
                    .json(&rows)
                    .send()
                    .await
                    .map_err(|e| e.without_url().to_string())?
                    .status();
                if status != StatusCode::NO_CONTENT {
                    return Err(format!("Relay returned {status}"));
                }
                Ok(())
            }
        }
    }
}

pub(super) fn router(origin: Option<&str>, reporter: Reporter) -> Result<Router, String> {
    let Some(path) = std::env::var_os("E6PAINT_GUEST_DB") else {
        return Ok(Router::new());
    };
    if path.is_empty() {
        return Err("E6PAINT_GUEST_DB needs a persistent file".into());
    }
    let guests = Guests::new(path.into())?;
    if origin.is_some() {
        let source = guests.clone();
        tokio::spawn(async move {
            loop {
                if let Err(message) = reporter.publish(&source).await {
                    log::error!("Guest activity reporting failed: {message}");
                }
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        });
    }
    Ok(routes(guests, origin.map(String::from)))
}
fn routes(guests: Guests, origin: Option<String>) -> Router {
    let capacity = Arc::new(tokio::sync::Semaphore::new(10));
    Router::new()
        .route("/api/v1/guest", post(create))
        .route("/api/v1/guest/{id}", get(read).put(write).delete(remove))
        .route("/api/v1/guest/{id}/mcp", post(mcp))
        .layer(DefaultBodyLimit::max(LIMIT))
        .layer(middleware::from_fn(move |request: Request, next: Next| {
            let capacity = capacity.clone();
            let allowed = request
                .headers()
                .get_all(header::ORIGIN)
                .iter()
                .all(|v| origin.as_ref().is_none_or(|o| v == o.as_str()));
            async move {
                if !allowed {
                    return StatusCode::FORBIDDEN.into_response();
                }
                let Ok(_permit) = capacity.try_acquire_owned() else {
                    return StatusCode::TOO_MANY_REQUESTS.into_response();
                };
                let mut reply = next.run(request).await;
                reply
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                reply
            }
        }))
        .with_state(guests)
}
async fn create(
    State(g): State<Guests>,
    Json(_): Json<serde_json::Map<String, Value>>,
) -> Result<Response, Failure> {
    let uuid = Uuid::new_v4().to_string();
    let id = key(&uuid)?;
    g.db(move |db, now| admit(db, now, id, true)).await?;
    Ok((StatusCode::CREATED, Json(json!({"id":uuid}))).into_response())
}
async fn read(State(g): State<Guests>, Path(uuid): Path<String>) -> Result<Response, Failure> {
    let id = key(&uuid)?;
    let (revision, bytes) = g
        .db(move |db, now| {
            admit(db, now, id, false)?;
            load(db, id)
        })
        .await?;
    Ok(([(REV, revision.to_string())], bytes).into_response())
}
async fn write(
    State(g): State<Guests>,
    Path(uuid): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Failure> {
    let revision = headers
        .get(REV)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|n| (1..i64::MAX).contains(n))
        .ok_or(Failure::Invalid)?;
    let id = key(&uuid)?;
    g.db(move |db, now| {
        admit(db, now, id, false)?;
        e6_doc::BoardDoc::from_snapshot(&body).map_err(|_| Failure::Invalid)?;
        save(db, id, revision, &body)
    })
    .await?;
    Ok((StatusCode::NO_CONTENT, [(REV, (revision + 1).to_string())]).into_response())
}
async fn remove(State(g): State<Guests>, Path(uuid): Path<String>) -> Result<StatusCode, Failure> {
    let id = key(&uuid)?;
    g.db(move |db, _| {
        if db.execute("DELETE FROM guests WHERE id=?", [id])? != 1 {
            return Err(Failure::Missing);
        }
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}
async fn mcp(
    State(g): State<Guests>,
    Path(uuid): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Failure> {
    let id = key(&uuid)?;
    g.db(move |db, now| admit(db, now, id, false)).await?;
    Ok(
        e6_app::server::mcp_request(headers, body, &g.tools, |input| async {
            let command = serde_json::from_value(input).map_err(|e| e.to_string())?;
            g.db(move |db, _| {
                let (revision, bytes) = load(db, id)?;
                let (result, updated) = e6_app::server::account_command(Some(&bytes), command)
                    .map_err(|_| Failure::Invalid)?;
                if let Some(snapshot) = updated {
                    save(db, id, revision, &snapshot)?
                }
                Ok(result)
            })
            .await
            .map_err(|e| e.message().to_owned())
        })
        .await,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn idle_limit_restart_reactivation_and_full_storage() -> Result<(), Box<dyn Error>> {
        let home = tempfile::tempdir()?;
        let path = home.path().join("guest.db");
        Guests::new(path.clone())?;
        let mut db = Connection::open(&path)?;
        for n in 0..10 {
            assert!(admit(&mut db, 1000, [n; 32], true).is_ok())
        }
        assert!(matches!(
            admit(&mut db, 1899, [10; 32], true),
            Err(Failure::Busy)
        ));
        assert!(admit(&mut db, 1899, [0; 32], false).is_ok());
        drop(db);
        let mut db = Connection::open(&path)?;
        for n in 10..19 {
            assert!(admit(&mut db, 1900, [n; 32], true).is_ok())
        }
        assert!(matches!(
            admit(&mut db, 1900, [1; 32], false),
            Err(Failure::Busy)
        ));
        assert!(admit(&mut db, 2799, [1; 32], false).is_ok());
        for n in 19..100 {
            assert!(admit(&mut db, 3000 + 900 * i64::from(n), [n; 32], true).is_ok())
        }
        assert!(matches!(
            admit(&mut db, 100000, [100; 32], true),
            Err(Failure::Full)
        ));
        assert!(admit(&mut db, 100000, [0; 32], false).is_ok());
        assert_eq!(
            db.query_row("SELECT count(*) FROM guests", [], |row| row
                .get::<_, i64>(0))?,
            100
        );
        Ok(())
    }

    #[tokio::test]
    async fn guests_share_only_their_own_browser_and_mcp_snapshot() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let service = routes(
            Guests::new(dir.path().join("guest.db"))?,
            Some("https://example.org".into()),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let root = format!("http://{}/api/v1/guest", listener.local_addr()?);
        let task = tokio::spawn(axum::serve(listener, service).into_future());
        let client = reqwest::Client::new();
        assert_eq!(
            client
                .post(&root)
                .header("Origin", "https://wrong.example.org")
                .json(&json!({}))
                .send()
                .await?
                .status(),
            403
        );
        let create = || client.post(&root).json(&json!({})).send();
        let a = create().await?.error_for_status()?.json::<Value>().await?;
        let b = create().await?.error_for_status()?.json::<Value>().await?;
        assert_ne!(a, b);
        let url = |row: &Value| format!("{root}/{}", row["id"].as_str().unwrap_or_default());
        let first = url(&a);
        let second = url(&b);
        let call = |url: &str, name: &str, args: Value| {
            client.post(format!("{url}/mcp")).header("MCP-Protocol-Version","2025-11-25")
            .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}}))
        };
        let blank = client
            .get(&first)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        let created=call(&first,"board_create",json!({"name":"sky","kind":"Rect","bounds":{"min":{"x":0,"y":0},"max":{"x":180,"y":120}}})).send().await?.json::<Value>().await?;
        assert_eq!(created["result"]["isError"], false, "{created}");
        let board = client.get(&first).send().await?.error_for_status()?;
        assert_eq!(board.headers()[REV], "2");
        assert_eq!(board.headers()[header::CACHE_CONTROL], "no-store");
        let bytes = board.bytes().await?;
        assert_eq!(e6_doc::BoardDoc::from_snapshot(&bytes)?.elements().len(), 1);
        assert_eq!(
            client
                .put(&first)
                .header(REV, "1")
                .body(blank)
                .send()
                .await?
                .status(),
            409
        );
        let count = |v: &Value| {
            v["result"]["structuredContent"]["elements"]
                .as_array()
                .map(Vec::len)
        };
        assert_eq!(
            count(
                &call(&second, "board_read", json!({}))
                    .send()
                    .await?
                    .json()
                    .await?
            ),
            Some(0)
        );
        assert_eq!(
            client
                .put(&second)
                .header(REV, "1")
                .body(bytes)
                .send()
                .await?
                .status(),
            204
        );
        assert_eq!(
            count(
                &call(&second, "board_read", json!({}))
                    .send()
                    .await?
                    .json()
                    .await?
            ),
            Some(1)
        );
        assert_eq!(client.delete(&first).send().await?.status(), 204);
        assert_eq!(
            call(&first, "board_read", json!({})).send().await?.status(),
            404
        );
        task.abort();
        Ok(())
    }
}
