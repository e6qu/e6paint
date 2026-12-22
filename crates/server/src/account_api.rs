//! An OAuth-protected API for the signed-in user's saved E6Paint board.

use std::{
    env,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use e6_app::BoardCommand;
use e6_relay::{AccountSave, RelayState};
use reqwest::redirect::Policy;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

const SCOPE: &str = "e6paint.cli";
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;
const MAX_INTROSPECTION_BYTES: usize = 64 * 1024;

#[derive(Clone)]
struct Api {
    auth: Auth,
    boards: Boards,
}

#[derive(Clone)]
enum Boards {
    Local(Arc<RelayState>),
    Relay {
        http: reqwest::Client,
        endpoint: Url,
        public_origin: String,
    },
}

impl Boards {
    async fn load(&self, subject: &str) -> Result<Option<(i64, Vec<u8>)>, ApiError> {
        match self {
            Self::Local(relay) => relay
                .load_account_board(subject.into())
                .await
                .map_err(|_| BOARD_UNAVAILABLE),
            Self::Relay { http, endpoint, .. } => {
                let response = http
                    .get(endpoint.clone())
                    .header("X-Forwarded-Subject", subject)
                    .header("E6Paint-Account-Subject", subject)
                    .send()
                    .await
                    .map_err(|_| BOARD_UNAVAILABLE)?;
                if response.status() == StatusCode::NOT_FOUND {
                    let bytes = read_bounded(response, 4096)
                        .await
                        .map_err(|_| BOARD_UNAVAILABLE)?;
                    let error: Value =
                        serde_json::from_slice(&bytes).map_err(|_| BOARD_UNAVAILABLE)?;
                    return if error["error"] == "You have no board saved to your account" {
                        Ok(None)
                    } else {
                        Err(BOARD_UNAVAILABLE)
                    };
                }
                if response.status() != StatusCode::OK {
                    return Err(BOARD_UNAVAILABLE);
                }
                let revision = response
                    .headers()
                    .get("E6Paint-Board-Revision")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<i64>().ok())
                    .filter(|value| (1..i64::MAX).contains(value))
                    .ok_or(BOARD_UNAVAILABLE)?;
                let snapshot = read_bounded(response, MAX_BODY_BYTES)
                    .await
                    .map_err(|_| BOARD_UNAVAILABLE)?;
                Ok(Some((revision, snapshot)))
            }
        }
    }

    async fn save(
        &self,
        subject: String,
        revision: i64,
        snapshot: Vec<u8>,
    ) -> Result<AccountSave, ApiError> {
        match self {
            Self::Local(relay) => relay
                .save_account_board(subject, revision, snapshot.into())
                .await
                .map_err(|_| BOARD_UNAVAILABLE),
            Self::Relay {
                http,
                endpoint,
                public_origin,
            } => {
                if snapshot.len() > MAX_BODY_BYTES {
                    return Ok(AccountSave::Invalid);
                }
                let response = http
                    .put(endpoint.clone())
                    .header("X-Forwarded-Subject", &subject)
                    .header("E6Paint-Account-Subject", &subject)
                    .header("E6Paint-Board-Revision", revision.to_string())
                    .header(header::ORIGIN, public_origin)
                    .header(header::CONTENT_TYPE, "application/octet-stream")
                    .body(snapshot)
                    .send()
                    .await
                    .map_err(|_| BOARD_UNAVAILABLE)?;
                match response.status() {
                    StatusCode::NO_CONTENT => Ok(AccountSave::Saved),
                    StatusCode::CONFLICT => Ok(AccountSave::Conflict),
                    StatusCode::UNPROCESSABLE_ENTITY => Ok(AccountSave::Invalid),
                    _ => Err(BOARD_UNAVAILABLE),
                }
            }
        }
    }
}

async fn read_bounded(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, ()> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| ())? {
        if bytes.len() + chunk.len() > limit {
            return Err(());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[derive(Clone)]
struct Auth {
    http: reqwest::Client,
    endpoint: Url,
    issuer: String,
    client_id: String,
    audience: String,
    basic: Option<BasicAuth>,
}

#[derive(Clone)]
struct BasicAuth {
    username: String,
    password: String,
}

#[derive(Deserialize)]
struct Token {
    active: bool,
    #[serde(default)]
    iss: String,
    #[serde(default)]
    aud: Vec<String>,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    token_use: String,
    #[serde(default)]
    exp: u64,
    #[serde(default)]
    nbf: u64,
    #[serde(default)]
    sub: String,
}

fn environment(key: &str) -> Result<Option<String>, String> {
    match env::var(key) {
        Ok(value) if !value.is_empty() => Ok(Some(value)),
        Ok(_) => Err(format!("{key} cannot be empty")),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(error) => Err(format!("Invalid {key}: {error}")),
    }
}

fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        Some(url::Host::Domain("localhost")) => true,
        _ => false,
    }
}

fn safe_url(value: &str, variable: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|error| format!("Invalid {variable}: {error}"))?;
    if url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.query().is_some()
        || !(url.scheme() == "https" || url.scheme() == "http" && loopback(&url))
    {
        return Err(format!("{variable} must be HTTPS or loopback HTTP"));
    }
    Ok(url)
}

impl Auth {
    fn from_env(audience: Option<&str>) -> Result<Option<Self>, String> {
        let issuer = environment("E6PAINT_SHAUTH_ISSUER")?;
        let client_id = environment("E6PAINT_SHAUTH_CLIENT_ID")?;
        let endpoint = environment("E6PAINT_SHAUTH_INTROSPECTION_URL")?;
        let username = environment("E6PAINT_SHAUTH_INTROSPECTION_USER")?;
        let password = environment("E6PAINT_SHAUTH_INTROSPECTION_PASSWORD")?;
        let (issuer, client_id, endpoint) = match (issuer, client_id, endpoint) {
            (None, None, None) if username.is_none() && password.is_none() => return Ok(None),
            (Some(issuer), Some(client_id), Some(endpoint)) => (issuer, client_id, endpoint),
            _ => return Err(
                "Set E6PAINT_SHAUTH_ISSUER, E6PAINT_SHAUTH_CLIENT_ID, and E6PAINT_SHAUTH_INTROSPECTION_URL together".into(),
            ),
        };
        let audience = audience.ok_or("Set E6PAINT_PUBLIC_ORIGIN to the Shauth API audience")?;
        let parsed_issuer = safe_url(&issuer, "E6PAINT_SHAUTH_ISSUER")?;
        if parsed_issuer.path() != "/" {
            return Err("E6PAINT_SHAUTH_ISSUER must be an origin".into());
        }
        let endpoint = safe_url(&endpoint, "E6PAINT_SHAUTH_INTROSPECTION_URL")?;
        let basic = match (username, password) {
            (Some(username), Some(password)) => Some(BasicAuth { username, password }),
            (None, None) if loopback(&endpoint) => None,
            _ => return Err("Set both Shauth introspection credentials for a non-loopback introspection endpoint".into()),
        };
        let http = reqwest::Client::builder()
            .redirect(Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|error| {
                format!(
                    "Could not initialize Shauth introspection: {}",
                    error.without_url()
                )
            })?;
        Ok(Some(Self {
            http,
            endpoint,
            issuer,
            client_id,
            audience: safe_url(audience, "E6PAINT_PUBLIC_ORIGIN")?
                .origin()
                .ascii_serialization(),
            basic,
        }))
    }

    async fn subject(&self, headers: &HeaderMap) -> Result<String, ApiError> {
        if headers.contains_key(header::ORIGIN) {
            return Err(ApiError(
                StatusCode::FORBIDDEN,
                "Use a native E6Paint client for this API",
            ));
        }
        let mut values = headers.get_all(header::AUTHORIZATION).iter();
        let token = values
            .next()
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, value)| {
                scheme.eq_ignore_ascii_case("Bearer")
                    && !value.is_empty()
                    && value.len() <= 16 * 1024
                    && value
                        .bytes()
                        .all(|byte| byte.is_ascii_graphic() && byte != b',')
            })
            .filter(|_| values.next().is_none())
            .map(|(_, token)| token)
            .ok_or(UNAUTHORIZED)?;
        let request = self
            .http
            .post(self.endpoint.clone())
            .form(&[("token", token), ("token_type_hint", "access_token")]);
        let request = match &self.basic {
            Some(auth) => request.basic_auth(&auth.username, Some(&auth.password)),
            None => request,
        };
        let response = request.send().await.map_err(|_| UNAVAILABLE)?;
        if !response.status().is_success() {
            return Err(UNAVAILABLE);
        }
        let bytes = read_bounded(response, MAX_INTROSPECTION_BYTES)
            .await
            .map_err(|_| UNAVAILABLE)?;
        let token: Token = serde_json::from_slice(&bytes).map_err(|_| UNAVAILABLE)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| UNAVAILABLE)?
            .as_secs();
        if !token.active
            || token.iss != self.issuer
            || token.client_id != self.client_id
            || token.aud.len() != 1
            || token.aud[0] != self.audience
            || !token
                .scope
                .split_ascii_whitespace()
                .any(|scope| scope == SCOPE)
            || token.token_use != "access_token"
            || token.exp <= now
            || token.nbf > now
            || token.sub.is_empty()
            || token.sub.len() > 255
            || !token
                .sub
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && byte != b',')
        {
            return Err(UNAUTHORIZED);
        }
        Ok(token.sub)
    }
}

struct ApiError(StatusCode, &'static str);

const UNAUTHORIZED: ApiError = ApiError(
    StatusCode::UNAUTHORIZED,
    "A current Shauth access token for this instance is required",
);
const UNAVAILABLE: ApiError = ApiError(
    StatusCode::SERVICE_UNAVAILABLE,
    "Shauth token validation is unavailable",
);
const BOARD_UNAVAILABLE: ApiError = ApiError(
    StatusCode::SERVICE_UNAVAILABLE,
    "The saved account board is unavailable",
);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.0,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"error": self.1})),
        )
            .into_response()
    }
}

pub(super) fn router(relay: Arc<RelayState>, audience: Option<&str>) -> Result<Router, String> {
    let Some(auth) = Auth::from_env(audience)? else {
        return Ok(Router::new());
    };
    Ok(routes(Api {
        auth,
        boards: Boards::Local(relay),
    }))
}

pub(super) fn relay_router(public_origin: &str, relay: &str) -> Result<Router, String> {
    let auth = Auth::from_env(Some(public_origin))?
        .ok_or("The account API requires a configured Shauth introspection endpoint")?;
    let relay = safe_url(relay, "E6PAINT_ACCOUNT_RELAY_URL")?;
    if !loopback(&relay) || relay.path() != "/" {
        return Err("E6PAINT_ACCOUNT_RELAY_URL must point to a loopback relay origin".into());
    }
    let endpoint = relay
        .join("/api/account/board")
        .map_err(|error| error.to_string())?;
    let http = reqwest::Client::builder()
        .redirect(Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|error| error.without_url().to_string())?;
    Ok(routes(Api {
        auth,
        boards: Boards::Relay {
            http,
            endpoint,
            public_origin: public_origin.into(),
        },
    })
    .route("/healthz", get(|| async { "ok" })))
}

fn routes(api: Api) -> Router {
    Router::new()
        .route("/api/v1/account/session", get(session))
        .route("/api/v1/account/command", post(command))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(api)
}

async fn session(State(api): State<Api>, headers: HeaderMap) -> Result<Response, ApiError> {
    let subject = api.auth.subject(&headers).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"subject": subject})),
    )
        .into_response())
}

async fn command(
    State(api): State<Api>,
    headers: HeaderMap,
    Json(command): Json<BoardCommand>,
) -> Result<Response, ApiError> {
    let subject = api.auth.subject(&headers).await?;
    let saved = api.boards.load(&subject).await?;
    let (revision, snapshot) =
        saved.map_or((0, None), |(revision, snapshot)| (revision, Some(snapshot)));
    let (result, updated) = tokio::task::spawn_blocking(move || {
        e6_app::server::account_command(snapshot.as_deref(), command)
    })
    .await
    .map_err(|_| BOARD_UNAVAILABLE)?
    .map_err(|error| {
        log::warn!("Account command could not complete: {error}");
        ApiError(
            StatusCode::UNPROCESSABLE_ENTITY,
            "The board command could not be applied",
        )
    })?;
    if let Some(snapshot) = updated {
        match api.boards.save(subject, revision, snapshot).await? {
            AccountSave::Saved => {}
            AccountSave::Conflict => {
                return Err(ApiError(
                    StatusCode::CONFLICT,
                    "The saved board changed. Read the current board before retrying",
                ));
            }
            AccountSave::Invalid => {
                return Err(ApiError(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "The updated board could not be saved",
                ));
            }
        }
    }
    Ok(([(header::CACHE_CONTROL, "no-store")], Json::<Value>(result)).into_response())
}
