//! Account snapshots are private to the subject asserted by the local gateway.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

use crate::RelayState;

const REVISION: &str = "e6paint-board-revision";
const EXPECTED_SUBJECT: &str = "e6paint-account-subject";
const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;
type Error = (StatusCode, Json<Value>);

pub(crate) fn routes() -> Router<Arc<RelayState>> {
    Router::new()
        .route("/api/account/admin", get(crate::admin::overview))
        .route(
            "/api/account/board",
            get(load)
                .head(revision)
                .put(save)
                .layer(DefaultBodyLimit::max(MAX_SNAPSHOT_BYTES)),
        )
}

pub(crate) fn public_origin(value: &str) -> Result<HeaderValue, String> {
    let url = value.parse::<Uri>().map_err(|error| error.to_string())?;
    let https = url.scheme_str() == Some("https");
    let local_http = url.scheme_str() == Some("http")
        && matches!(url.host(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if (!https && !local_http)
        || url.authority().is_none()
        || url.query().is_some()
        || url
            .authority()
            .is_some_and(|authority| authority.as_str().contains('@'))
        || value.ends_with('/')
        || url.path() != "/"
    {
        return Err(
            "E6PAINT_PUBLIC_ORIGIN must be an HTTPS origin or a loopback HTTP origin".into(),
        );
    }
    value
        .parse()
        .map_err(|error: axum::http::header::InvalidHeaderValue| error.to_string())
}

pub(crate) fn subject(
    state: &RelayState,
    headers: &HeaderMap,
    check_origin: bool,
) -> Result<String, Error> {
    let origin = state
        .public_origin
        .as_ref()
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "Account storage is unavailable"))?;
    let mut subjects = headers.get_all("x-forwarded-subject").iter();
    let subject = subjects
        .next()
        .and_then(|header| header.to_str().ok())
        .filter(|value| !value.is_empty() && value.len() <= 255 && !value.contains(','))
        .filter(|_| subjects.next().is_none())
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Sign in with Shauth"))?;
    if check_origin && headers.get(header::ORIGIN) != Some(origin) {
        return Err(error(
            StatusCode::FORBIDDEN,
            "Request origin does not match the editor",
        ));
    }
    Ok(subject.to_owned())
}

async fn load(State(state): State<Arc<RelayState>>, headers: HeaderMap) -> Result<Response, Error> {
    let subject = account_subject(&state, &headers, false)?;
    let (version, snapshot) = state
        .load_account_board(subject)
        .await
        .map_err(database_error)?
        .ok_or_else(no_board)?;
    Ok((
        [
            (REVISION, version.to_string()),
            ("content-type", "application/octet-stream".into()),
            ("cache-control", "no-store".into()),
        ],
        snapshot,
    )
        .into_response())
}

async fn revision(
    State(state): State<Arc<RelayState>>,
    headers: HeaderMap,
) -> Result<Response, Error> {
    let subject = account_subject(&state, &headers, false)?;
    let user = headers
        .get("x-forwarded-user")
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    if headers
        .get("e6paint-presence")
        .is_none_or(|value| value != "idle")
    {
        state
            .observe(&subject, user, false)
            .await
            .map_err(database_error)?;
    }
    let version: Option<i64> = state
        .db
        .read(move |db| {
            db.query_row(
                "SELECT revision FROM account_boards WHERE subject = ?1",
                [&subject],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())
        })
        .await
        .map_err(database_error)?;
    let response = match version {
        Some(value) => ([(REVISION, value.to_string())], ()).into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    };
    Ok(([("cache-control", "no-store")], response).into_response())
}

async fn save(
    State(state): State<Arc<RelayState>>,
    headers: HeaderMap,
    snapshot: Bytes,
) -> Result<Response, Error> {
    let subject = account_subject(&state, &headers, true)?;
    let version = headers
        .get(REVISION)
        .and_then(|header| header.to_str().ok())
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| (0..i64::MAX).contains(value))
        .ok_or_else(|| {
            error(
                StatusCode::PRECONDITION_REQUIRED,
                "Read the saved board revision before saving",
            )
        })?;
    match state
        .save_account_board(subject, version, snapshot)
        .await
        .map_err(database_error)?
    {
        AccountSave::Saved => Ok((
            StatusCode::NO_CONTENT,
            [
                (REVISION, (version + 1).to_string()),
                ("cache-control", "no-store".into()),
            ],
            (),
        )
            .into_response()),
        AccountSave::Conflict => Err(error(
            StatusCode::CONFLICT,
            "The saved board changed. Open the saved board before replacing it.",
        )),
        AccountSave::Invalid => Err(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "The board snapshot is invalid",
        )),
    }
}

pub enum AccountSave {
    Saved,
    Conflict,
    Invalid,
}

impl RelayState {
    /// Load the saved snapshot for an already authenticated subject.
    pub async fn load_account_board(
        &self,
        subject: String,
    ) -> Result<Option<(i64, Vec<u8>)>, String> {
        self.observe(&subject, None, true).await?;
        self.db
            .read(move |db| {
                db.query_row(
                    "SELECT revision, snapshot FROM account_boards WHERE subject = ?1",
                    [&subject],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(|error| error.to_string())
            })
            .await
    }

    /// Save a complete snapshot when the caller's known revision still matches.
    pub async fn save_account_board(
        &self,
        subject: String,
        version: i64,
        snapshot: Bytes,
    ) -> Result<AccountSave, String> {
        if !(0..i64::MAX).contains(&version) || snapshot.len() > MAX_SNAPSHOT_BYTES {
            return Ok(AccountSave::Invalid);
        }
        self.observe(&subject, None, true).await?;
        self.db.run(move |db| {
            if loro::LoroDoc::new().import(&snapshot).is_err() {
                return Ok(AccountSave::Invalid);
            }
            let changed = if version == 0 {
                db.execute("INSERT INTO account_boards (subject, snapshot, revision) VALUES (?1, ?2, 1) ON CONFLICT(subject) DO NOTHING", params![subject, &snapshot[..]])
            } else {
                db.execute("UPDATE account_boards SET snapshot = ?2, revision = revision + 1 WHERE subject = ?1 AND revision = ?3", params![subject, &snapshot[..], version])
            }.map_err(|error| error.to_string())?;
            Ok(if changed == 1 { AccountSave::Saved } else { AccountSave::Conflict })
        }).await
    }
}

fn no_board() -> Error {
    error(
        StatusCode::NOT_FOUND,
        "You have no board saved to your account",
    )
}

pub(crate) fn account_subject(
    state: &RelayState,
    headers: &HeaderMap,
    check_origin: bool,
) -> Result<String, Error> {
    let subject = subject(state, headers, check_origin)?;
    if headers
        .get(EXPECTED_SUBJECT)
        .and_then(|value| value.to_str().ok())
        != Some(subject.as_str())
    {
        return Err(error(
            StatusCode::CONFLICT,
            "The signed-in account changed. Reload the editor.",
        ));
    }
    Ok(subject)
}

pub(crate) fn database_error(message: String) -> Error {
    log::error!("Account board storage failed: {message}");
    error(
        StatusCode::SERVICE_UNAVAILABLE,
        "Account storage is temporarily unavailable",
    )
}

fn error(status: StatusCode, message: &str) -> Error {
    (status, Json(json!({ "error": message })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use loro::{ExportMode, LoroDoc};
    use tokio_tungstenite::tungstenite;
    use tower::ServiceExt;

    const ORIGIN: &str = "https://paint.example";
    const BOARD: &str = "/api/account/board";

    #[tokio::test]
    async fn anonymous_websocket_is_denied_before_the_room_is_read()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let state =
            RelayState::open(directory.path().join("relay.db"), 500)?.with_public_origin(ORIGIN)?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let server =
            tokio::spawn(
                async move { axum::serve(listener, crate::router(Arc::new(state))).await },
            );
        let joined = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            tokio_tungstenite::connect_async(format!("ws://{address}/ws/unknown?token=guest")),
        )
        .await;
        server.abort();
        match joined? {
            Err(tungstenite::Error::Http(response)) => {
                assert_eq!(response.status(), StatusCode::UNAUTHORIZED)
            }
            _ => return Err("The relay did not reject the anonymous WebSocket".into()),
        }
        Ok(())
    }

    #[tokio::test]
    async fn private_board_survives_restart_and_rejects_stale_saves()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("relay.db");
        let open = || -> Result<Router, String> {
            Ok(crate::router(Arc::new(
                RelayState::open(path.clone(), 500)?.with_public_origin(ORIGIN)?,
            )))
        };
        let app = open()?;
        let guest = Request::builder()
            .method("POST")
            .uri("/rooms")
            .body(Body::empty())?;
        assert_eq!(
            app.clone().oneshot(guest).await?.status(),
            StatusCode::UNAUTHORIZED
        );
        let board = LoroDoc::new();
        board
            .get_map("board")
            .insert("title", "Saved across restarts")?;
        let snapshot = board.export(ExportMode::Snapshot)?;
        let save = |origin: &str, version: &str| {
            Request::builder()
                .method("PUT")
                .uri(BOARD)
                .header("x-forwarded-subject", "first-account")
                .header(EXPECTED_SUBJECT, "first-account")
                .header(header::ORIGIN, origin)
                .header(REVISION, version)
                .body(Body::from(snapshot.clone()))
        };
        assert_eq!(
            app.clone()
                .oneshot(save("https://other.example", "0")?)
                .await?
                .status(),
            StatusCode::FORBIDDEN
        );
        let peek = || {
            Request::builder()
                .method("HEAD")
                .uri(BOARD)
                .header("x-forwarded-subject", "first-account")
                .header(EXPECTED_SUBJECT, "first-account")
                .body(Body::empty())
        };
        let empty = app.clone().oneshot(peek()?).await?;
        assert_eq!(empty.status(), StatusCode::NO_CONTENT);
        assert_eq!(empty.headers()[header::CACHE_CONTROL], "no-store");
        let saved = app.clone().oneshot(save(ORIGIN, "0")?).await?;
        assert_eq!(saved.status(), StatusCode::NO_CONTENT);
        assert_eq!(saved.headers()[REVISION], "1");
        let metadata = app.clone().oneshot(peek()?).await?;
        assert_eq!(metadata.status(), StatusCode::OK);
        assert_eq!(metadata.headers()[REVISION], "1");
        drop(app);

        let restarted = open()?;
        let load = |account: &str| {
            Request::builder()
                .uri(BOARD)
                .header("x-forwarded-subject", account)
                .header(EXPECTED_SUBJECT, account)
                .body(Body::empty())
        };
        assert_eq!(
            restarted
                .clone()
                .oneshot(load("another-account")?)
                .await?
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            restarted
                .clone()
                .oneshot(save(ORIGIN, "0")?)
                .await?
                .status(),
            StatusCode::CONFLICT
        );
        let restored = restarted.oneshot(load("first-account")?).await?;
        assert_eq!(restored.status(), StatusCode::OK);
        assert_eq!(restored.headers()[REVISION], "1");
        assert_eq!(
            to_bytes(restored.into_body(), MAX_SNAPSHOT_BYTES)
                .await?
                .as_ref(),
            snapshot
        );
        Ok(())
    }
}
