//! Metadata only. Authorization comes from the gateway on each request.
//! A collaboration room's owner and admin capabilities have no site privileges.
use super::{RelayState, account};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::put,
};
use serde_json::{Value, json};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const ACTIVE_SECONDS: i64 = 900;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuestActivity {
    pub label: u32,
    pub touched: i64,
    pub revision: i64,
}

pub(crate) type GuestReport = Option<(Instant, Vec<GuestActivity>)>;

impl RelayState {
    pub fn report_guests(&self, guests: Vec<GuestActivity>) -> Result<(), String> {
        if guests.len() > 100 || guests.iter().any(|g| g.revision < 0 || g.touched < 0) {
            return Err("Invalid guest activity report".into());
        }
        *self
            .guests
            .lock()
            .map_err(|_| "Guest activity unavailable")? = Some((Instant::now(), guests));
        Ok(())
    }

    pub(crate) async fn observe(
        &self,
        subject: &str,
        username: Option<String>,
        board: bool,
    ) -> Result<(), String> {
        let subject = subject.to_owned();
        self.db
            .run(move |db| {
                db.execute(
                    "INSERT INTO account_activity(subject,username,seen,board_seen)
                VALUES(?1,?2,unixepoch(),CASE WHEN ?3 THEN unixepoch() END)
                ON CONFLICT(subject) DO UPDATE SET
                username=coalesce(excluded.username,username),seen=excluded.seen,
                board_seen=coalesce(excluded.board_seen,board_seen)
                WHERE seen<=unixepoch()-30 OR (?2 IS NOT NULL AND username IS NOT ?2)
                OR (?3 AND (board_seen IS NULL OR board_seen<=unixepoch()-30))",
                    rusqlite::params![subject, username, board],
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })
            .await
    }

    async fn overview(&self) -> Result<Value, String> {
        let people = self
            .rooms
            .lock()
            .map_err(|_| "Room registry unavailable")?
            .iter()
            .map(|(id, h)| (id.clone(), h.people.borrow().len()))
            .collect::<std::collections::HashMap<_, _>>();
        let guests = self
            .guests
            .lock()
            .map_err(|_| "Guest activity unavailable")?
            .as_ref()
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(90))
            .map(|(_, rows)| rows.clone());
        self.db
            .read(move |db| activity_rows(db, &people, guests).map_err(|error| error.to_string()))
            .await
    }
}

fn activity_rows(
    db: &rusqlite::Connection,
    people: &std::collections::HashMap<String, usize>,
    guests: Option<Vec<GuestActivity>>,
) -> rusqlite::Result<Value> {
    let now: i64 = db.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    let active = |t: Option<i64>| t.is_some_and(|t| t > now - ACTIVE_SECONDS);
    let mut workspaces = Vec::new();
    let mut users = Vec::new();
    // Existing accounts may own a board without any observations yet.
    let mut query = db.prepare(
        "SELECT subject, username, seen, board_seen, revision
         FROM (SELECT subject FROM account_boards UNION SELECT subject FROM account_activity)
         LEFT JOIN account_activity USING(subject) LEFT JOIN account_boards USING(subject)
         ORDER BY seen DESC, subject",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let subject: String = row.get(0)?;
        let name: Option<String> = row.get(1)?;
        let seen: Option<i64> = row.get(2)?;
        users.push(json!({
            "subject": subject, "name": name, "last_seen": seen, "active": active(seen)
        }));
        if let Some(revision) = row.get::<_, Option<i64>>(4)? {
            let board_seen: Option<i64> = row.get(3)?;
            workspaces.push(json!({
                "kind": "account", "name": name.as_deref().unwrap_or(&subject), "subject": subject,
                "last_seen": board_seen, "revision": revision, "active": active(board_seen)
            }));
        }
    }

    let mut rooms =
        db.prepare("SELECT id, owner_name, updated_at FROM rooms ORDER BY updated_at DESC,id")?;
    let mut rows = rooms.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let count = people.get(&id).copied().unwrap_or(0);
        workspaces.push(json!({
            "kind": "room", "name": id, "owner": row.get::<_,Option<String>>(1)?,
            "connections": count, "active": count > 0, "last_seen": row.get::<_,i64>(2)?
        }));
    }
    let reported = guests.is_some();
    for row in guests.into_iter().flatten() {
        workspaces.push(json!({
            "kind": "guest", "name": format!("Guest {:08X}",row.label), "last_seen": row.touched,
            "revision": row.revision, "active": active(Some(row.touched))
        }));
    }
    Ok(json!({
        "observed_at": now, "active_seconds": ACTIVE_SECONDS, "guests_reported": reported,
        "users": users, "workspaces": workspaces
    }))
}

pub(crate) async fn overview(State(state): State<Arc<RelayState>>, headers: HeaderMap) -> Response {
    let reply = match account::account_subject(&state, &headers, false) {
        Err(err) => err.into_response(),
        Ok(_)
            if !headers
                .get_all("x-forwarded-role")
                .iter()
                .map(|h| h.as_bytes())
                .eq([b"admin".as_slice()]) =>
        {
            StatusCode::FORBIDDEN.into_response()
        }
        Ok(_) => match state.overview().await {
            Ok(data) => Json(data).into_response(),
            Err(message) => account::database_error(message).into_response(),
        },
    };
    ([(header::CACHE_CONTROL, "no-store")], reply).into_response()
}

/// Mounted only by the split relay on its private gateway loopback listener.
/// The public proxy forwards /api/account/* and never this service endpoint.
pub fn activity_receiver(state: Arc<RelayState>) -> Router {
    Router::new()
        .route(
            "/internal/guest-activity",
            put(
                |State(state): State<Arc<RelayState>>,
                 headers: HeaderMap,
                 Json(rows): Json<Vec<GuestActivity>>| async move {
                    if headers.contains_key(header::ORIGIN)
                        || headers.contains_key("x-forwarded-subject")
                    {
                        return StatusCode::FORBIDDEN;
                    }
                    match state.report_guests(rows) {
                        Ok(()) => StatusCode::NO_CONTENT,
                        Err(error) => {
                            log::error!("{error}");
                            StatusCode::BAD_REQUEST
                        }
                    }
                },
            ),
        )
        .layer(DefaultBodyLimit::max(16384))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn site_admin_only_and_activity_excludes_secrets()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let state = Arc::new(
            RelayState::open(dir.path().join("relay.db"), 500)?
                .with_public_origin("https://paint.example")?,
        );
        state
            .observe("alice", Some("Alice".to_owned()), true)
            .await?;
        state.db.run(|db|{
            db.execute_batch("INSERT INTO account_boards VALUES ('alice',x'73736f',3),('bob',x'6869',1);
                INSERT INTO rooms(id,token,owner_name) VALUES ('room1','sensitive-invitation','Ada');
                INSERT INTO account_activity VALUES ('carol',NULL,unixepoch()-900,NULL);").map_err(|e|e.to_string())
        }).await?;
        state.report_guests(vec![GuestActivity {
            label: 123,
            touched: 1,
            revision: 4,
        }])?;
        let app = crate::router(state);
        let request = || {
            Request::get("/api/account/admin")
                .header("x-forwarded-subject", "alice")
                .header("e6paint-account-subject", "alice")
        };
        for (r, expected) in [
            (Request::get("/api/account/admin"), StatusCode::UNAUTHORIZED),
            (request(), StatusCode::FORBIDDEN),
            (
                request().header("x-forwarded-role", "developer"),
                StatusCode::FORBIDDEN,
            ),
            (
                request()
                    .header("x-forwarded-role", "admin")
                    .header("x-forwarded-role", "admin"),
                StatusCode::FORBIDDEN,
            ),
            (
                Request::get("/api/account/admin")
                    .header("x-forwarded-subject", "alice")
                    .header("e6paint-account-subject", "bob")
                    .header("x-forwarded-role", "admin"),
                StatusCode::CONFLICT,
            ),
        ] {
            let response = app.clone().oneshot(r.body(Body::empty())?).await?;
            assert_eq!(response.status(), expected);
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        }
        let response = app
            .oneshot(
                request()
                    .header("x-forwarded-role", "admin")
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(response.status(), StatusCode::OK);
        let data: Value =
            serde_json::from_slice(&response.into_body().collect().await?.to_bytes())?;
        let users = data["users"].as_array().ok_or("no users")?;
        assert_eq!(users.len(), 3);
        assert_eq!(users.iter().filter(|u| u["active"] == true).count(), 1);
        let workspaces = data["workspaces"].as_array().ok_or("no workspaces")?;
        assert_eq!(workspaces.len(), 4);
        assert_eq!(workspaces.iter().filter(|w| w["active"] == true).count(), 1);
        assert!(!data.to_string().contains("sensitive-invitation"));
        assert!(!data.to_string().contains("snapshot"));
        Ok(())
    }
}
