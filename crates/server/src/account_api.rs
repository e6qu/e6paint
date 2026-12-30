//! An OAuth-protected API for the signed-in user's saved E6Paint board.

use std::{
    env,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    body::Bytes,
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
    tools: Arc<Vec<Value>>,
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
    mcp_client: Option<String>,
    generic: bool,
    basic: Option<BasicAuth>,
    mcp_basic: Option<BasicAuth>,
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
    aud: Value,
    token_type: Option<String>,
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
        let mcp_client = environment("E6PAINT_MCP_OAUTH_CLIENT_ID")?;
        let mcp_password = environment("E6PAINT_MCP_INTROSPECTION_PASSWORD")?;
        if mcp_password.is_some() && mcp_client.is_none() {
            return Err(
                "Set E6PAINT_MCP_OAUTH_CLIENT_ID with the MCP introspection password".into(),
            );
        }
        let generic = environment("E6PAINT_OAUTH_ISSUER")?.is_some();
        let setting = |key: &str| -> Result<Option<String>, String> {
            let standard = environment(&format!("E6PAINT_OAUTH_{key}"))?;
            let shauth = environment(&format!("E6PAINT_SHAUTH_{key}"))?;
            match (standard, shauth, generic) {
                (value, None, true) | (None, value, false) => Ok(value),
                _ => Err(
                    "Configure one account issuer with either E6PAINT_OAUTH_* or E6PAINT_SHAUTH_*"
                        .into(),
                ),
            }
        };
        let issuer = setting("ISSUER")?;
        let client_id = setting("CLIENT_ID")?;
        let endpoint = setting("INTROSPECTION_URL")?;
        let username = setting("INTROSPECTION_USER")?;
        let password = setting("INTROSPECTION_PASSWORD")?;
        let (issuer, client_id, endpoint) = match (issuer, client_id, endpoint) {
            (None, None, None)
                if username.is_none() && password.is_none() && mcp_client.is_none() =>
            {
                return Ok(None);
            }
            (Some(issuer), Some(client_id), Some(endpoint)) => (issuer, client_id, endpoint),
            _ => {
                return Err(
                    "Set the account OAuth issuer, client ID and introspection URL together".into(),
                );
            }
        };
        let audience = audience.ok_or("Set E6PAINT_PUBLIC_ORIGIN to the account API audience")?;
        let parsed_issuer = safe_url(&issuer, "OAuth issuer")?;
        if !generic && parsed_issuer.path() != "/" {
            return Err("E6PAINT_SHAUTH_ISSUER must be an origin".into());
        }
        let endpoint = safe_url(&endpoint, "OAuth introspection endpoint")?;
        let basic = match (username, password) {
            (Some(username), Some(password)) => Some(BasicAuth { username, password }),
            (None, None) if loopback(&endpoint) => None,
            _ => return Err("Set both OAuth introspection credentials for a non-loopback introspection endpoint".into()),
        };
        let mcp_basic = match (&mcp_client, mcp_password) {
            (Some(client), Some(password)) => Some(BasicAuth {
                username: client.clone(),
                password,
            }),
            (Some(_), None) if !generic && !loopback(&endpoint) => {
                return Err(
                    "Set E6PAINT_MCP_INTROSPECTION_PASSWORD for the Shauth MCP client".into(),
                );
            }
            (Some(_), None) if generic => basic.clone(),
            _ => None,
        };
        let http = reqwest::Client::builder()
            .redirect(Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|error| {
                format!(
                    "Could not initialize OAuth introspection: {}",
                    error.without_url()
                )
            })?;
        Ok(Some(Self {
            http,
            endpoint,
            issuer,
            client_id,
            mcp_client,
            generic,
            audience: safe_url(audience, "E6PAINT_PUBLIC_ORIGIN")?
                .origin()
                .ascii_serialization(),
            basic,
            mcp_basic,
        }))
    }

    async fn subject(&self, headers: &HeaderMap, mcp: bool) -> Result<String, ApiError> {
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
        let request = match if mcp { &self.mcp_basic } else { &self.basic } {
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
        self.validate(token, now, mcp)
    }

    fn validate(&self, token: Token, now: u64, mcp: bool) -> Result<String, ApiError> {
        let (audience, client, scope) = if mcp {
            (
                self.resource(),
                self.mcp_client.as_ref().ok_or(UNAUTHORIZED)?,
                MCP_SCOPE,
            )
        } else {
            (self.audience.clone(), &self.client_id, SCOPE)
        };
        // Shauth supplies token_use. RFC 7662 providers may instead
        // identify access tokens by their Bearer token type.
        let access = token.token_use == "access_token"
            || (self.generic
                && token.token_use.is_empty()
                && token
                    .token_type
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case("bearer")));
        let audience_matches = match &token.aud {
            Value::String(a) => a == &audience,
            Value::Array(values) => values.len() == 1 && values[0] == audience,
            _ => false,
        };
        if !token.active
            || token.iss != self.issuer
            || token.client_id != *client
            || !audience_matches
            || !access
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
        if !token.scope.split_ascii_whitespace().any(|s| s == scope) {
            return Err(if mcp {
                ApiError(StatusCode::FORBIDDEN, "Missing e6paint.mcp scope")
            } else {
                UNAUTHORIZED
            });
        }
        Ok(token.sub)
    }

    fn resource(&self) -> String {
        format!("{}{MCP_PATH}", self.audience)
    }
}

struct ApiError(StatusCode, &'static str);

const UNAUTHORIZED: ApiError = ApiError(
    StatusCode::UNAUTHORIZED,
    "A current OAuth access token for this instance is required",
);
const UNAVAILABLE: ApiError = ApiError(
    StatusCode::SERVICE_UNAVAILABLE,
    "OAuth token validation is unavailable",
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
        tools: Arc::new(e6_app::server::mcp_catalog()?),
        boards: Boards::Local(relay),
    }))
}

pub(super) fn relay_router(public_origin: &str, relay: &str) -> Result<Router, String> {
    let auth = Auth::from_env(Some(public_origin))?
        .ok_or("The account API requires a configured OAuth introspection endpoint")?;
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
    let guests = crate::guest::router(
        Some(public_origin),
        crate::guest::Reporter::Split(
            http.clone(),
            relay
                .join("/internal/guest-activity")
                .map_err(|e| e.to_string())?,
        ),
    )?;
    Ok(routes(Api {
        auth,
        tools: Arc::new(e6_app::server::mcp_catalog()?),
        boards: Boards::Relay {
            http,
            endpoint,
            public_origin: public_origin.into(),
        },
    })
    .merge(guests)
    .route("/healthz", get(|| async { "ok" })))
}

const MCP_PATH: &str = "/api/v1/account/mcp";
const METADATA: &str = "/.well-known/oauth-protected-resource/api/v1/account/mcp";
const MCP_SCOPE: &str = "e6paint.mcp";

fn routes(api: Api) -> Router {
    let mut routes = Router::new();
    if api.auth.mcp_client.is_some() {
        routes = routes
            .route(MCP_PATH, post(mcp))
            .route(METADATA, get(metadata));
    }
    routes
        .route("/api/v1/account/session", get(session))
        .route("/api/v1/account/command", post(command))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(api)
}

async fn metadata(State(api): State<Api>) -> Json<Value> {
    Json(
        json!({"resource":api.auth.resource(),"authorization_servers":[api.auth.issuer],
        "scopes_supported":[MCP_SCOPE],"bearer_methods_supported":["header"]}),
    )
}

async fn mcp(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let subject = match api.auth.subject(&headers, true).await {
        Ok(subject) => subject,
        Err(error) => {
            let status = error.0;
            let mut response = error.into_response();
            if status == StatusCode::UNAUTHORIZED
                || (status == StatusCode::FORBIDDEN && !headers.contains_key(header::ORIGIN))
            {
                let reason = if status == StatusCode::FORBIDDEN {
                    ", error=\"insufficient_scope\""
                } else {
                    ""
                };
                let challenge = format!(
                    "Bearer resource_metadata=\"{}{METADATA}\", scope=\"{MCP_SCOPE}\"{reason}",
                    api.auth.audience
                );
                let Ok(value) = challenge.parse() else {
                    return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                };
                response
                    .headers_mut()
                    .insert(header::WWW_AUTHENTICATE, value);
            }
            return response;
        }
    };
    let mut reply = e6_app::server::mcp_request(headers, body, &api.tools, |input| async {
        let cmd = serde_json::from_value(input).map_err(|e| e.to_string())?;
        execute(&api.boards, subject, cmd)
            .await
            .map_err(|e| e.1.to_owned())
    })
    .await;
    reply.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    reply
}

async fn session(State(api): State<Api>, headers: HeaderMap) -> Result<Response, ApiError> {
    let subject = api.auth.subject(&headers, false).await?;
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
    let subject = api.auth.subject(&headers, false).await?;
    let result = execute(&api.boards, subject, command).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(result)).into_response())
}

async fn execute(
    boards: &Boards,
    subject: String,
    command: BoardCommand,
) -> Result<Value, ApiError> {
    let saved = boards.load(&subject).await?;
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
        match boards.save(subject, revision, snapshot).await? {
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
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    fn auth() -> Result<Auth, Box<dyn Error>> {
        Ok(Auth {
            http: reqwest::Client::builder().no_proxy().build()?,
            endpoint: Url::parse("http://127.0.0.1/introspect")?,
            issuer: "https://auth.example.org/tenant".into(),
            audience: "https://paint.example.org".into(),
            client_id: "cli".into(),
            mcp_client: Some("agent".into()),
            basic: None,
            mcp_basic: None,
            generic: false,
        })
    }

    #[test]
    fn account_and_mcp_tokens_are_bound_to_their_own_resources() -> Result<(), Box<dyn Error>> {
        let mut auth = auth()?;
        let mut token = json!({"active":true,"sub":"alice","client_id":"agent","iss":auth.issuer,
            "aud":[auth.resource()],"token_use":"access_token","scope":"e6paint.mcp","exp":600});
        let read = |v: &Value| serde_json::from_value::<Token>(v.clone());
        assert!(auth.validate(read(&token)?, 10, true).is_ok());
        assert!(auth.validate(read(&token)?, 10, false).is_err());
        for (key, value) in [
            ("active", json!(false)),
            ("exp", json!(10)),
            ("nbf", json!(11)),
            ("iss", json!("https://other.example.org")),
            ("token_use", json!("refresh_token")),
            ("client_id", json!("cli")),
            ("scope", json!("e6paint.cli")),
            ("aud", json!(auth.audience)),
            ("aud", json!([auth.resource(), auth.audience])),
        ] {
            let mut other = token.clone();
            other[key] = value;
            assert!(auth.validate(read(&other)?, 10, true).is_err(), "{key}");
        }
        token["token_use"] = json!("");
        token["token_type"] = json!("Bearer");
        token["aud"] = json!(auth.resource());
        assert!(auth.validate(read(&token)?, 10, true).is_err());
        auth.generic = true;
        assert!(auth.validate(read(&token)?, 10, true).is_ok());
        token["scope"] = json!("read");
        assert!(matches!(
            auth.validate(read(&token)?, 10, true),
            Err(ApiError(StatusCode::FORBIDDEN, _))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn discovery_and_challenge_identify_the_same_resource() -> Result<(), Box<dyn Error>> {
        let auth = auth()?;
        let api = Api {
            boards: Boards::Relay {
                http: auth.http.clone(),
                endpoint: auth.endpoint.clone(),
                public_origin: auth.audience.clone(),
            },
            auth,
            tools: Arc::new(e6_app::server::mcp_catalog()?),
        };
        let meta = metadata(State(api.clone())).await.0;
        assert_eq!(meta["resource"], api.auth.resource());
        assert_eq!(meta["authorization_servers"], json!([api.auth.issuer]));
        assert_eq!(meta["scopes_supported"], json!(["e6paint.mcp"]));
        let reply = mcp(State(api.clone()), HeaderMap::new(), Bytes::new()).await;
        assert_eq!(reply.status(), StatusCode::UNAUTHORIZED);
        let challenge = reply.headers()[header::WWW_AUTHENTICATE].to_str()?;
        assert!(challenge.contains(&format!("{}{}", api.auth.audience, METADATA)));
        let mut headers = HeaderMap::new();
        headers.insert(header::ORIGIN, "https://other.example.org".parse()?);
        assert_eq!(
            mcp(State(api), headers, Bytes::new()).await.status(),
            StatusCode::FORBIDDEN
        );
        Ok(())
    }

    #[tokio::test]
    async fn oauth_mcp_persists_only_the_callers_board() -> Result<(), Box<dyn Error>> {
        use tokio::net::TcpListener;
        let mut auth = auth()?;
        let temp = tempfile::tempdir()?;
        let api = TcpListener::bind("127.0.0.1:0").await?;
        let issuer = TcpListener::bind("127.0.0.1:0").await?;
        auth.audience = format!("http://{}", api.local_addr()?);
        auth.issuer = format!("http://{}", issuer.local_addr()?);
        auth.endpoint = Url::parse(&format!("{}/introspect", auth.issuer))?;
        auth.basic = Some(BasicAuth {
            username: "cli".into(),
            password: "cli-test".into(),
        });
        auth.mcp_basic = Some(BasicAuth {
            username: "agent".into(),
            password: "test".into(),
        });
        let endpoint = auth.resource();
        let http = auth.http.clone();
        let claims = json!({"active":true,"client_id":"agent","iss":auth.issuer,
            "aud":[endpoint],"token_use":"access_token","scope":MCP_SCOPE,"exp":u64::MAX});
        let provider =
            Router::new().route(
                "/introspect",
                post(
                    move |headers: HeaderMap,
                          axum::Form(form): axum::Form<
                        std::collections::HashMap<String, String>,
                    >| async move {
                        let mut token = claims;
                        assert_eq!(headers[header::AUTHORIZATION], "Basic YWdlbnQ6dGVzdA==");
                        match form["token"].as_str() {
                            "alice" | "bob" => token["sub"] = json!(form["token"]),
                            "other-scope" => {
                                token["sub"] = json!("alice");
                                token["scope"] = json!(SCOPE);
                            }
                            _ => token = json!({"active":false}),
                        }
                        Json(token)
                    },
                ),
            );
        let service = routes(Api {
            boards: Boards::Local(Arc::new(RelayState::open(
                temp.path().join("test.db"),
                2048,
            )?)),
            tools: Arc::new(e6_app::server::mcp_catalog()?),
            auth,
        });
        let oauth_task = tokio::spawn(axum::serve(issuer, provider).into_future());
        let api_task = tokio::spawn(axum::serve(api, service).into_future());
        let call = |bearer: &str, name: &str, args: Value| {
            http.post(&endpoint)
            .header("MCP-Protocol-Version","2025-11-25")
            .bearer_auth(bearer)
            .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}}))
        };
        let challenge = http.post(&endpoint).send().await?;
        assert_eq!(challenge.status(), StatusCode::UNAUTHORIZED);
        let discovery = challenge.headers()[header::WWW_AUTHENTICATE]
            .to_str()?
            .split('"')
            .nth(1)
            .ok_or("missing metadata URL")?;
        assert_eq!(
            http.get(discovery).send().await?.json::<Value>().await?["resource"],
            endpoint
        );
        for (bearer, status) in [
            ("inactive", StatusCode::UNAUTHORIZED),
            ("other-scope", StatusCode::FORBIDDEN),
        ] {
            assert_eq!(
                call(bearer, "board_read", json!({})).send().await?.status(),
                status
            );
        }
        let init=http.post(&endpoint).bearer_auth("alice").json(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}})).send().await?.json::<Value>().await?;
        assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
        let created=call("alice","board_create",json!({"name":"sky","kind":"Rect","bounds":{"min":{"x":0,"y":0},"max":{"x":180,"y":120}}})).send().await?.json::<Value>().await?;
        assert_eq!(created["result"]["isError"], false, "{created}");
        for (user, count) in [("alice", 1), ("bob", 0)] {
            let result = call(user, "board_read", json!({}))
                .send()
                .await?
                .json::<Value>()
                .await?;
            assert_eq!(
                result["result"]["structuredContent"]["elements"]
                    .as_array()
                    .ok_or("missing elements")?
                    .len(),
                count
            );
        }
        api_task.abort();
        oauth_task.abort();
        Ok(())
    }
}
