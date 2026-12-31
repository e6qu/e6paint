//! Browser and device authorization for native CLI and MCP clients.

use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use oauth2::{
    AuthType, AuthUrl, AuthorizationCode, ClientId, CsrfToken, DeviceAuthorizationUrl,
    EndpointNotSet, EndpointSet, PkceCodeChallenge, RedirectUrl, RefreshToken, Scope,
    StandardDeviceAuthorizationResponse, TokenResponse, TokenUrl,
    basic::{BasicClient, BasicTokenResponse, BasicTokenType},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use url::Url;

use super::client_config::{OAuth, Target, parse_issuer};

const CALLBACK_PATH: &str = "/oauth/callback";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
pub(super) const SCOPE: &str = "e6paint.cli";
const MAX_CREDENTIAL_BYTES: u64 = 128 * 1024;

type Client = BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

#[derive(Deserialize)]
struct Discovery {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    device_authorization_endpoint: Option<String>,
}

struct Provider {
    client: Client,
    http: reqwest::blocking::Client,
    origin: Url,
    device: Option<DeviceAuthorizationUrl>,
}

impl Provider {
    fn discover(config: &OAuth) -> Result<Self, String> {
        let origin = parse_issuer(&config.issuer)?;
        let http = super::client_http::transport(&origin)?;
        let url = origin
            .join(&format!(
                "{}/.well-known/openid-configuration",
                origin.path().trim_end_matches('/')
            ))
            .map_err(|error| error.to_string())?;
        let response = http
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| format!("OAuth discovery failed: {}", error.without_url()))?;
        let mut bytes = Vec::new();
        response
            .take(MAX_CREDENTIAL_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_CREDENTIAL_BYTES {
            return Err("OAuth discovery document exceeded its size limit".into());
        }
        let discovery: Discovery = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Invalid OAuth discovery document: {error}"))?;
        if discovery.issuer != config.issuer {
            return Err("OAuth discovery issuer does not match the configured issuer".into());
        }
        let auth = endpoint(&origin, &discovery.authorization_endpoint)?;
        let token = endpoint(&origin, &discovery.token_endpoint)?;
        let device = discovery
            .device_authorization_endpoint
            .as_deref()
            .map(|value| endpoint(&origin, value))
            .transpose()?
            .map(|url| DeviceAuthorizationUrl::new(url.into()).map_err(|error| error.to_string()))
            .transpose()?;
        let client = BasicClient::new(ClientId::new(config.client_id.clone()))
            .set_auth_type(AuthType::RequestBody)
            .set_auth_uri(AuthUrl::new(auth.into()).map_err(|error| error.to_string())?)
            .set_token_uri(TokenUrl::new(token.into()).map_err(|error| error.to_string())?);
        Ok(Self {
            client,
            http,
            origin,
            device,
        })
    }
}

fn endpoint(issuer: &Url, value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|error| format!("Invalid OAuth endpoint: {error}"))?;
    if url.origin() != issuer.origin()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err("OAuth endpoint is outside the configured issuer origin".into());
    }
    Ok(url)
}

pub(super) fn login(target: &Target, device_code: bool) -> Result<(), String> {
    login_with(target, device_code, |url| {
        eprintln!("Open this URL in your browser to sign in with OAuth:\n{url}")
    })
}

pub(super) fn login_with(
    target: &Target,
    device_code: bool,
    open: impl FnOnce(String),
) -> Result<(), String> {
    let config = target
        .shauth
        .as_ref()
        .ok_or("This instance has no OAuth configuration")?;
    let provider = Provider::discover(config)?;
    let audience = target.origin.origin().ascii_serialization();
    let response = if device_code {
        device(provider, audience)?
    } else {
        browser(provider, audience, config.callback_port, open)?
    };
    let credentials = Credentials::from_response(&response, None)?;
    super::client_http::verify_session(target, &credentials.access)?;
    let file = CredentialFile::new(target, config)?;
    let _lock = file.lock()?;
    file.save(&credentials)?;
    println!("Signed in to {}", target.name);
    Ok(())
}

fn browser(
    provider: Provider,
    audience: String,
    port: Option<u16>,
    open: impl FnOnce(String),
) -> Result<BasicTokenResponse, String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port.unwrap_or(0)))
        .map_err(|error| format!("Could not bind the OAuth browser callback: {error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    let host = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .to_string();
    let redirect = format!("http://{host}{CALLBACK_PATH}");
    let client = provider
        .client
        .set_redirect_uri(RedirectUrl::new(redirect.clone()).map_err(|error| error.to_string())?);
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (authorization, state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("openid".into()))
        .add_scope(Scope::new("offline_access".into()))
        .add_scope(Scope::new(SCOPE.into()))
        .add_extra_param("audience", audience)
        .set_pkce_challenge(challenge)
        .url();
    open(authorization.to_string());
    let code = await_callback(&listener, &host, &redirect, state.secret())?;
    client
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(verifier)
        .request(&provider.http)
        .map_err(|_| "OAuth rejected the authorization code exchange".into())
}

fn device(provider: Provider, audience: String) -> Result<BasicTokenResponse, String> {
    let url = provider
        .device
        .ok_or("This OAuth issuer does not advertise device authorization")?;
    let client = provider.client.set_device_authorization_url(url);
    let response: StandardDeviceAuthorizationResponse = client
        .exchange_device_code()
        .add_scope(Scope::new("openid".into()))
        .add_scope(Scope::new("offline_access".into()))
        .add_scope(Scope::new(SCOPE.into()))
        .add_extra_param("audience", audience)
        .request(&provider.http)
        .map_err(|_| "OAuth could not start device authorization")?;
    let verification = endpoint(&provider.origin, response.verification_uri().as_str())?;
    let lifetime = response.expires_in().min(LOGIN_TIMEOUT);
    let interval = response.interval();
    let code = response.user_code().secret();
    if interval.is_zero()
        || interval >= lifetime
        || !code.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return Err("OAuth returned invalid device authorization settings".into());
    }
    eprintln!("Open {verification} and enter code {code}");
    let deadline = Instant::now() + lifetime;
    std::thread::sleep(interval);
    client
        .exchange_device_access_token(&response)
        .request(
            &provider.http,
            |interval| {
                std::thread::sleep(interval.min(deadline.saturating_duration_since(Instant::now())))
            },
            Some(deadline.saturating_duration_since(Instant::now())),
        )
        .map_err(|_| "OAuth device authorization expired or was declined".into())
}

fn await_callback(
    listener: &TcpListener,
    host: &str,
    redirect: &str,
    state: &str,
) -> Result<String, String> {
    let deadline = Instant::now() + LOGIN_TIMEOUT;
    while Instant::now() < deadline {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let timeout =
                    Duration::from_secs(2).min(deadline.saturating_duration_since(Instant::now()));
                stream
                    .set_read_timeout(Some(timeout))
                    .map_err(|error| error.to_string())?;
                stream
                    .set_write_timeout(Some(timeout))
                    .map_err(|error| error.to_string())?;
                match read_callback(&stream, host, redirect, state) {
                    Ok(Some(code)) => {
                        respond(
                            &mut stream,
                            "200 OK",
                            "Authorization received. Return to E6Paint.",
                        )?;
                        return Ok(code);
                    }
                    Ok(None) => {
                        respond(
                            &mut stream,
                            "400 Bad Request",
                            "Invalid authorization response.",
                        )?;
                    }
                    Err(error) => {
                        respond(
                            &mut stream,
                            "400 Bad Request",
                            "OAuth sign-in did not complete.",
                        )?;
                        return Err(error);
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => return Err(format!("Could not receive the OAuth callback: {error}")),
        }
    }
    Err("Timed out waiting for the OAuth browser callback".into())
}

fn read_callback(
    stream: &TcpStream,
    host: &str,
    redirect: &str,
    state: &str,
) -> Result<Option<String>, String> {
    let mut request = BufReader::new(stream.take(8192));
    let mut line = String::new();
    if request.read_line(&mut line).is_err() {
        return Ok(None);
    }
    let parts: Vec<_> = line.split_whitespace().collect();
    let ["GET", path, "HTTP/1.1"] = parts.as_slice() else {
        return Ok(None);
    };
    let Some(query) = path
        .strip_prefix(CALLBACK_PATH)
        .and_then(|path| path.strip_prefix('?'))
    else {
        return Ok(None);
    };
    let query = query.to_owned();
    let mut hosts = Vec::new();
    loop {
        line.clear();
        match request.read_line(&mut line) {
            Ok(0) | Err(_) => return Ok(None),
            Ok(_) if line == "\r\n" => break,
            Ok(_) => {}
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("host")
        {
            hosts.push(value.trim().to_owned());
        }
    }
    if hosts != [host] {
        return Ok(None);
    }
    let url = Url::parse(&format!("{redirect}?{query}")).map_err(|error| error.to_string())?;
    let mut states = Vec::new();
    let mut codes = Vec::new();
    let mut denied = false;
    for (name, value) in url.query_pairs() {
        match name.as_ref() {
            "state" => states.push(value),
            "code" => codes.push(value),
            "error" => denied = true,
            _ => {}
        }
    }
    let [received] = states.as_slice() else {
        return Ok(None);
    };
    if !bool::from(received.as_bytes().ct_eq(state.as_bytes())) {
        return Ok(None);
    }
    if denied {
        return Err("OAuth sign-in was declined".into());
    }
    match codes.as_slice() {
        [code] if !code.is_empty() => Ok(Some(code.to_string())),
        _ => Ok(None),
    }
}

fn respond(stream: &mut TcpStream, status: &str, body: &str) -> Result<(), String> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len())
        .map_err(|error| format!("Could not answer the browser callback: {error}"))
}

#[derive(Deserialize, Serialize)]
struct Credentials {
    access: String,
    refresh: Option<String>,
    expires_at: u64,
}

impl Credentials {
    fn from_response(
        response: &BasicTokenResponse,
        previous_refresh: Option<String>,
    ) -> Result<Self, String> {
        let access = response.access_token().secret();
        if response.token_type() != &BasicTokenType::Bearer
            || access.is_empty()
            || !access.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err("OAuth did not return a valid bearer token".into());
        }
        let lifetime = response
            .expires_in()
            .ok_or("OAuth token expiry is missing")?;
        let expires_at = now()?
            .checked_add(lifetime.as_secs())
            .ok_or("Invalid OAuth token expiry")?;
        let refresh = response
            .refresh_token()
            .map(|token| token.secret().clone())
            .or(previous_refresh);
        Ok(Self {
            access: access.clone(),
            refresh,
            expires_at,
        })
    }
}

pub(super) fn access_token(target: &Target, config: &OAuth) -> Result<String, String> {
    let file = CredentialFile::new(target, config)?;
    let _lock = file.lock()?;
    let credentials = file.load()?;
    if credentials.expires_at > now()?.saturating_add(30) {
        return Ok(credentials.access);
    }
    let refresh = credentials
        .refresh
        .ok_or("OAuth login has expired. Run e6paint-cli login.")?;
    let provider = Provider::discover(config)?;
    let response = provider
        .client
        .exchange_refresh_token(&RefreshToken::new(refresh.clone()))
        .request(&provider.http)
        .map_err(|_| "Could not refresh the OAuth login. Run e6paint-cli login again.")?;
    let credentials = Credentials::from_response(&response, Some(refresh))?;
    file.save(&credentials)?;
    Ok(credentials.access)
}

fn now() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .map_err(|error| format!("The system clock is invalid: {error}"))
}

struct CredentialFile {
    path: PathBuf,
}

impl CredentialFile {
    fn new(target: &Target, config: &OAuth) -> Result<Self, String> {
        let directory = match std::env::var_os("E6PAINT_CREDENTIALS_DIR") {
            Some(path) => {
                let path = PathBuf::from(path);
                if !path.is_absolute() {
                    return Err("E6PAINT_CREDENTIALS_DIR must be an absolute path".into());
                }
                path
            }
            None => dirs::data_local_dir()
                .ok_or("Could not locate the per-user data directory")?
                .join("e6paint")
                .join("credentials"),
        };
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .create(&directory)
            .map_err(|error| format!("Could not create the credential directory: {error}"))?;
        let directory_metadata =
            fs::symlink_metadata(&directory).map_err(|error| error.to_string())?;
        if !directory_metadata.is_dir() {
            return Err("The E6Paint credential directory is not a directory".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if directory_metadata.permissions().mode() & 0o077 != 0 {
                return Err(
                    "The E6Paint credential directory must be private to the current user".into(),
                );
            }
        }
        let identity =
            serde_json::to_vec(&(target.origin.as_str(), &config.issuer, &config.client_id))
                .map_err(|error| error.to_string())?;
        let name = format!("{}.json", hex::encode(Sha256::digest(identity)));
        Ok(Self {
            path: directory.join(name),
        })
    }

    fn lock(&self) -> Result<File, String> {
        let lock = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path.with_extension("lock"))
            .map_err(|error| error.to_string())?;
        lock.try_lock()
            .map_err(|error| format!("Could not lock the OAuth credentials: {error}"))?;
        Ok(lock)
    }

    fn load(&self) -> Result<Credentials, String> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err("Sign in to this instance first. For the public board run e6paint-mcp --public login.".into());
            }
            Err(error) => return Err(format!("Could not read the OAuth credentials: {error}")),
        };
        let mut bytes = Vec::new();
        file.take(MAX_CREDENTIAL_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_CREDENTIAL_BYTES {
            return Err("The OAuth credentials exceed the size limit".into());
        }
        serde_json::from_slice(&bytes)
            .map_err(|_| "The OAuth credentials are invalid. Sign in again.".into())
    }

    fn save(&self, credentials: &Credentials) -> Result<(), String> {
        let bytes = serde_json::to_vec(credentials).map_err(|error| error.to_string())?;
        crate::storage::native::save(&self.path, &bytes)
            .map_err(|error| format!("Could not store the OAuth credentials: {error}"))
    }
}
