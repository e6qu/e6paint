//! Bearer-authenticated relay observations on a listener with no board routes.

use super::RelayState;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::json;
use std::{sync::Arc, time::Duration};
use subtle::ConstantTimeEq;

#[derive(Clone)]
struct Observation {
    relay: Arc<RelayState>,
    credential: Arc<str>,
}

pub fn router(relay: Arc<RelayState>, token: &str) -> Result<Router, String> {
    if token.len() < 32 || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(
            "The monitoring token must be at least 32 non-whitespace ASCII characters".into(),
        );
    }
    let state = Observation {
        relay,
        credential: Arc::from(format!("Bearer {token}")),
    };
    Ok(Router::new()
        .route("/monitoring/observation", get(observe))
        .with_state(state))
}

async fn observe(State(state): State<Observation>, headers: HeaderMap) -> Response {
    let mut credentials = headers.get_all(header::AUTHORIZATION).iter();
    let authenticated = credentials
        .next()
        .is_some_and(|value| bool::from(value.as_bytes().ct_eq(state.credential.as_bytes())))
        && credentials.next().is_none();
    if !authenticated {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::CACHE_CONTROL, "no-store")],
        )
            .into_response();
    }
    let read = state.relay.db.read(|db| {
        db.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now'),
                    (SELECT count(*) FROM rooms), (SELECT count(*) FROM account_boards)",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .map_err(|error| error.to_string())
    });
    let (observed_at, rooms, boards) =
        match tokio::time::timeout(Duration::from_secs(2), read).await {
            Ok(Ok(observation)) => observation,
            failure => {
                log::error!("Relay monitoring could not read SQLite: {failure:?}");
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    [(header::CACHE_CONTROL, "no-store")],
                )
                    .into_response();
            }
        };
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "schema_version": "e6qu.monitoring/v2",
            "observed_at": observed_at,
            "resources": [{
                "id": "e6paint-relay",
                "name": "E6Paint relay",
                "kind": "sqlite-store",
                "health": "healthy",
                "metrics": [
                    {"name":"rooms","label":"Stored rooms","value":rooms,"unit":"rooms","status":"available"},
                    {"name":"account_boards","label":"Saved account boards","value":boards,"unit":"boards","status":"available"}
                ]
            }]
        })),
    ).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn read_sqlite_counts_on_the_monitors_only_listener()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let relay = Arc::new(RelayState::open(
            directory.path().join("relay.sqlite"),
            500,
        )?);
        relay
            .db
            .run(|db| super::super::store::create_managed_room(db))
            .await?;
        let token = "local-test-monitoring-token-long-enough";
        let app = router(relay.clone(), token)?;
        let path = "/monitoring/observation";
        let request = || Request::builder().uri(path);
        let denied = app.clone().oneshot(request().body(Body::empty())?).await?;
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        let allowed = app
            .clone()
            .oneshot(
                request()
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(allowed.status(), StatusCode::OK);
        let body: serde_json::Value =
            serde_json::from_slice(&allowed.into_body().collect().await?.to_bytes())?;
        assert_eq!(body["schema_version"], "e6qu.monitoring/v2");
        assert_eq!(body["resources"][0]["metrics"][0]["value"], 1);
        let room = app
            .oneshot(Request::post("/rooms").body(Body::empty())?)
            .await?;
        assert_eq!(room.status(), StatusCode::NOT_FOUND);
        let public_relay = super::super::router(relay)
            .oneshot(request().body(Body::empty())?)
            .await?;
        assert_eq!(public_relay.status(), StatusCode::NOT_FOUND);
        Ok(())
    }
}
