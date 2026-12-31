//! HTTP automation and stateless Streamable HTTP MCP. Only the board owner executes
//! commands, so a client cannot race the editor's undo stack or render thread.
use crate::{BoardApi, BoardCommand};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    io::Write,
    net::{Ipv4Addr, TcpListener},
    sync::{Arc, mpsc},
    time::Duration,
};
use subtle::ConstantTimeEq;
use tokio::sync::oneshot;

const MAX_BYTES: usize = 16 * 1024 * 1024;
const VERSION: &str = "2026-07-28";
const TOOL: &str = "board_command";
const TIMEOUT: Duration = Duration::from_secs(30);

pub fn port() -> Result<u16, String> {
    match std::env::var("E6PAINT_PORT") {
        Ok(p) => p
            .parse::<u16>()
            .ok()
            .filter(|v| *v != 0)
            .ok_or("Invalid E6PAINT_PORT".into()),
        Err(std::env::VarError::NotPresent) => Ok(7456),
        Err(e) => Err(e.to_string()),
    }
}
fn token() -> Result<Option<String>, String> {
    match std::env::var("E6PAINT_API_TOKEN") {
        Ok(t) if !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic()) => {
            Ok(Some(format!("Bearer {t}")))
        }
        Ok(_) => Err("Invalid E6PAINT_API_TOKEN".into()),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
fn schema() -> Value {
    let mut schema = schemars::schema_for!(BoardCommand);
    schema.insert("type".into(), json!("object"));
    schema.into()
}
struct Job {
    command: BoardCommand,
    reply: oneshot::Sender<Result<Value, String>>,
}
/// Execute one command against a saved account board, returning a snapshot only
/// when the command produced edits.
pub fn account_command(
    snapshot: Option<&[u8]>,
    command: BoardCommand,
) -> Result<(Value, Option<Vec<u8>>), String> {
    let mut api = BoardApi::headless_snapshot(snapshot)?;
    let result = api.execute(command)?;
    let mut updated = None;
    api.persist_snapshot(|bytes| {
        updated = Some(bytes.to_vec());
        Ok(())
    })?;
    Ok((result, updated))
}

type McpActivity = Arc<std::sync::Mutex<Option<std::time::Instant>>>;
pub struct Inbox(mpsc::Receiver<Job>, McpActivity);
mod connections;
mod desktop;
pub(crate) use connections::Connections;
pub use desktop::release_notice;
impl Inbox {
    pub(crate) fn drain(&self, api: &mut BoardApi, ctx: &egui::Context) {
        for job in self.0.try_iter().take(16) {
            if job.reply.is_closed() {
                continue;
            }
            if job.command.captures_editor() {
                api.capture_editor(ctx, move |result| {
                    if job.reply.send(result).is_err() {
                        log::warn!("Screenshot client disconnected");
                    }
                });
                break;
            }
            if job.reply.send(api.execute(job.command)).is_err() {
                log::warn!("Command client disconnected before response");
            }
        }
    }

    pub fn serve(self) -> Result<(), String> {
        let mut api = BoardApi::headless()?;
        self.run(&mut api, BoardApi::persist_headless, false)
    }

    /// Run the server board on its owner thread. A successful response means
    /// the supplied storage has committed any changes.
    pub fn serve_persistent(
        self,
        snapshot: Option<&[u8]>,
        mut save: impl FnMut(&[u8]) -> Result<(), String>,
        ready: oneshot::Sender<()>,
    ) -> Result<(), String> {
        let mut api = BoardApi::headless_snapshot(snapshot)?;
        ready
            .send(())
            .map_err(|()| "Server stopped during startup")?;
        self.run(&mut api, |api| api.persist_snapshot(&mut save), true)
    }

    fn run(
        self,
        api: &mut BoardApi,
        mut persist: impl FnMut(&mut BoardApi) -> Result<(), String>,
        stop_on_save_error: bool,
    ) -> Result<(), String> {
        loop {
            api.tick();
            if stop_on_save_error {
                persist(api)?;
            }
            match self.0.recv_timeout(Duration::from_millis(32)) {
                Ok(job) if !job.reply.is_closed() => {
                    let result = api.execute(job.command);
                    let saved = persist(api);
                    let failure = saved.as_ref().err().cloned();
                    if job.reply.send(saved.and(result)).is_err() {
                        log::warn!("Command client disconnected before response");
                    }
                    if let Some(error) = failure
                        && stop_on_save_error
                    {
                        return Err(error);
                    }
                }
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("HTTP listener stopped".into());
                }
            }
        }
    }
}

const GUIDES: [(&str, &str); 5] = [
    ("setup", include_str!("../../../MCP.md")),
    ("api", include_str!("../../../API.md")),
    ("animation", include_str!("../../../ANIMATION.md")),
    ("tutorial", include_str!("../../../TUTORIAL.md")),
    (
        "skill",
        include_str!("../../../.agents/skills/e6paint/SKILL.md"),
    ),
];

fn guide(name: &str) -> Option<&'static str> {
    GUIDES
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, text)| *text)
}

mod browser;
mod client_auth;
mod client_config;
mod client_http;
mod rpc;
mod stdio;
mod tools;
#[derive(Clone)]
struct Host {
    activity: McpActivity,
    browser: Option<browser::Bridge>,
    tx: mpsc::SyncSender<Job>,
    authority: String,
    public_origin: Option<axum::http::Uri>,
    packaged: bool,
    token: Option<String>,
    schema: Arc<Value>,
    tools: Arc<Vec<Value>>,
}
impl Host {
    fn matches_token(&self, value: Option<&str>) -> bool {
        self.token.as_ref().is_none_or(|expected| {
            value.is_some_and(|presented| presented.as_bytes().ct_eq(expected.as_bytes()).into())
        })
    }

    async fn run(&self, input: Value) -> Result<Value, String> {
        let command = serde_json::from_value(input).map_err(|e| e.to_string())?;
        let (reply, rx) = oneshot::channel();
        let job = Job { command, reply };
        if let Some(browser) = &self.browser {
            browser.send(job)?;
        } else {
            self.tx.try_send(job).map_err(|e| e.to_string())?;
        }
        tokio::time::timeout(TIMEOUT, rx)
            .await
            .map_err(|_| "Board request timed out")?
            .map_err(|e| e.to_string())?
    }
}

pub fn listen() -> Result<Inbox, String> {
    start(false)
}
fn start(bridge: bool) -> Result<Inbox, String> {
    let port = port()?;
    let token = token()?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    if bridge && token.is_none() {
        return Err("Set E6PAINT_API_TOKEN before connecting a browser".into());
    }
    let (app, inbox) = router(port, token, bridge, None, false)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let socket = {
        let _guard = rt.enter();
        tokio::net::TcpListener::from_std(listener).map_err(|e| e.to_string())?
    };
    std::thread::Builder::new()
        .name("e6paint-http".into())
        .spawn(move || {
            if let Err(e) = rt.block_on(async { axum::serve(socket, app).await }) {
                eprintln!("HTTP server stopped — {e}");
            }
        })
        .map_err(|e| e.to_string())?;
    eprintln!("e6paint listening on http://127.0.0.1:{port}");
    Ok(inbox)
}

/// Mount the complete automation surface on the packaged site. The caller
/// supplies the loopback port and the relay's validated public origin.
pub fn packaged(
    port: u16,
    public_origin: Option<axum::http::Uri>,
    bridge: bool,
) -> Result<(Router, Option<Inbox>), String> {
    let token = token()?.ok_or("Set E6PAINT_API_TOKEN before starting the server")?;
    let (router, inbox) = router(port, Some(token), bridge, public_origin, true)?;
    Ok((router, (!bridge).then_some(inbox)))
}

fn router(
    port: u16,
    token: Option<String>,
    bridge: bool,
    public_origin: Option<axum::http::Uri>,
    packaged: bool,
) -> Result<(Router, Inbox), String> {
    let (tx, rx) = mpsc::sync_channel(64);
    let schema = schema();
    let activity = McpActivity::default();
    let host = Host {
        activity: activity.clone(),
        browser: bridge.then(browser::Bridge::default),
        tx,
        authority: format!("127.0.0.1:{port}"),
        public_origin,
        packaged,
        token,
        tools: Arc::new(tools::catalog(&schema)?),
        schema: Arc::new(schema),
    };
    let app = Router::new()
        .route(
            "/api/v1/schema",
            get(|State(h): State<Host>| async move { Json((*h.schema).clone()) }),
        )
        .route(
            "/api/v1/tools",
            get(|State(h): State<Host>| async move { Json((*h.tools).clone()) }),
        )
        .route(
            "/api/v1/guides/{name}",
            get(
                |axum::extract::Path(name): axum::extract::Path<String>| async move {
                    guide(&name)
                        .map(|text| ([("content-type", "text/markdown; charset=utf-8")], text))
                        .ok_or(StatusCode::NOT_FOUND)
                },
            ),
        )
        .route("/api/v1/command", post(api))
        .route("/mcp", post(mcp))
        .route("/api/v1/browser", get(browser::upgrade))
        .layer(DefaultBodyLimit::max(MAX_BYTES))
        .layer(middleware::from_fn_with_state(host.clone(), authorize))
        .with_state(host);
    Ok((app, Inbox(rx, activity)))
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let first = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(first)
}

async fn authorize(State(h): State<Host>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    let local = h.authority.replace("127.0.0.1", "localhost");
    let public_authority = h
        .public_origin
        .as_ref()
        .and_then(|origin| origin.authority());
    if !header(headers, "host").is_some_and(|host| {
        host == h.authority || host == local || public_authority.is_some_and(|a| a == host)
    }) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let same_origin = |origin: &str| {
        origin == format!("http://{}", h.authority)
            || origin == format!("http://{local}")
            || h.public_origin.as_ref().is_some_and(|public| {
                format!(
                    "{}://{}",
                    public.scheme_str().unwrap_or_default(),
                    public_authority.map_or("", |a| a.as_str())
                ) == origin
            })
    };
    if req.uri().path() == "/api/v1/browser" && h.browser.is_some() {
        if !header(headers, "origin").is_some_and(|origin| {
            if h.packaged {
                same_origin(origin)
            } else {
                browser::local_origin(origin)
            }
        }) {
            return StatusCode::FORBIDDEN.into_response();
        }
        return next.run(req).await;
    }
    if headers.contains_key("origin") && !header(headers, "origin").is_some_and(same_origin) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !h.matches_token(header(headers, "authorization")) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(req).await
}

async fn api(State(h): State<Host>, headers: HeaderMap, Json(input): Json<Value>) -> Response {
    let via_mcp = headers
        .get("x-e6paint-client")
        .is_some_and(|v| v == "mcp-stdio");
    let response = match h.run(input).await {
        Ok(data) => Json(data).into_response(),
        Err(e) => (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"error":e}))).into_response(),
    };
    if via_mcp {
        note_activity(&h, &response);
    }
    response
}

async fn mcp(State(h): State<Host>, headers: HeaderMap, body: Bytes) -> Response {
    let response = mcp_request(headers, body, &h.tools, |input| h.run(input)).await;
    note_activity(&h, &response);
    response
}

fn note_activity(h: &Host, response: &Response) {
    if response.status().is_success() {
        match h.activity.lock() {
            Ok(mut last) => *last = Some(std::time::Instant::now()),
            Err(e) => log::error!("MCP activity unavailable: {e}"),
        }
    }
}

pub fn mcp_catalog() -> Result<Vec<Value>, String> {
    tools::catalog(&schema())
}

/// Both the local host and the OAuth account endpoint share the same
/// protocol checks. The authenticated caller supplies the board operation.
pub async fn mcp_request<F: std::future::Future<Output = Result<Value, String>>>(
    headers: HeaderMap,
    body: Bytes,
    tools: &[Value],
    run: impl FnOnce(Value) -> F,
) -> Response {
    if !header(&headers, "content-type").is_some_and(|v| {
        v.split(';')
            .next()
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json"))
    }) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let request = match serde_json::from_slice::<Value>(&body) {
        Ok(value) => value,
        Err(_) => return rpc::error(&Value::Null, -32700, "Parse error", None).http(),
    };
    // A standalone version header identifies handshake-era clients. Never
    // skip modern header validation on a request containing modern metadata.
    let legacy = matches!(
        header(&headers, "mcp-protocol-version"),
        Some("2025-06-18" | "2025-11-25")
    ) && !headers.contains_key("mcp-method")
        && !headers.contains_key("mcp-name")
        && request["params"]["_meta"]
            .get("io.modelcontextprotocol/protocolVersion")
            .is_none();
    let reply = match rpc::prepare(&request, Some(&headers), legacy, tools) {
        rpc::Action::Call(input) => {
            let image = rpc::image(&input);
            rpc::completed(&request["id"], run(input).await, image, legacy)
        }
        rpc::Action::Reply(reply) => reply,
    };
    reply.http()
}

fn arguments(input: &str) -> Result<Value, String> {
    if input == "-" {
        serde_json::from_reader(std::io::stdin().lock()).map_err(|e| e.to_string())
    } else {
        serde_json::from_str(input).map_err(|e| e.to_string())
    }
}

fn save_screenshot(
    target: &client_config::Target,
    path: &str,
    scope: Option<&str>,
) -> Result<(), String> {
    let result = client_http::call(target, json!({"op":"screenshot","scope":scope}))?;
    let bytes = STANDARD
        .decode(result["base64"].as_str().ok_or("Missing PNG data")?)
        .map_err(|e| e.to_string())?;
    if path == "-" {
        std::io::stdout()
            .lock()
            .write_all(&bytes)
            .map_err(|e| e.to_string())
    } else {
        std::fs::write(path, bytes).map_err(|e| format!("{path}: {e}"))
    }
}

fn save_board(target: &client_config::Target, path: &str) -> Result<(), String> {
    let path = std::path::Path::new(path);
    let export_json = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
    let bytes = if export_json {
        let board = client_http::call(target, json!({"op":"export","format":"json"}))?;
        serde_json::to_vec_pretty(&board).map_err(|error| error.to_string())?
    } else {
        let result = client_http::call(target, json!({"op":"export","format":"snapshot"}))?;
        STANDARD
            .decode(result["base64"].as_str().ok_or("Missing board file data")?)
            .map_err(|error| error.to_string())?
    };
    crate::storage::native::save(path, &bytes)
        .map_err(|error| format!("{}: {error}", path.display()))
}

pub fn cli(args: &[String]) -> Result<(), String> {
    if let [command, rest @ ..] = args
        && command == "mcp"
    {
        return mcp_stdio("e6paint-desktop mcp", rest);
    }
    cli_commands("e6paint-desktop", args)
}

fn update_command(executable: &str, args: &[String]) -> Result<(), String> {
    let product = executable
        .split_whitespace()
        .next()
        .ok_or("Missing executable name")?;
    match args {
        [] => e6_release_info::update::run(product, false),
        [flag] if flag == "--check" => e6_release_info::update::run(product, true),
        [flag] if matches!(flag.as_str(), "--help" | "-h") => {
            println!("{executable} update [--check]");
            Ok(())
        }
        _ => Err(format!("Usage: {executable} update [--check]")),
    }
}

fn remote_mcp(target: client_config::Target, args: &[String]) -> Result<(), String> {
    match args {
        [] => stdio::serve(Some(target)),
        [cmd] if cmd == "login" => client_auth::login(&target, false),
        [cmd, flag] if cmd == "login" && flag == "--device-code" => {
            client_auth::login(&target, true)
        }
        _ => Err("Use login [--device-code] or omit the subcommand to start MCP".into()),
    }
}

pub fn mcp_stdio(executable: &str, args: &[String]) -> Result<(), String> {
    if let [command, rest @ ..] = args
        && command == "update"
    {
        return update_command(executable, rest);
    }
    match args {
        [] => stdio::serve(None),
        [flag] if flag == "--connect" => stdio::serve(Some(client_config::Target::local()?)),
        [flag, rest @ ..] if flag == "--public" => {
            remote_mcp(client_config::Target::public()?, rest)
        }
        [flag, name, rest @ ..] if flag == "--instance" => {
            remote_mcp(client_config::Target::resolve(Some(name))?, rest)
        }
        [flag] if matches!(flag.as_str(), "--help" | "-h") => {
            println!(
                "{executable}              Private board over MCP stdio. Set E6PAINT_BOARD_DIR to persist it.
{executable} --public [login [--device-code]]    Sign in or use the saved board on https://paint.dev.e6qu.dev.
{executable} --instance NAME [login [--device-code]]    Use a configured CLI instance.
{executable} --connect    Use a running desktop API, serve or bridge host via E6PAINT_PORT and E6PAINT_API_TOKEN.
{executable} update [--check]    install or check for the latest release
For Streamable HTTP, use http://127.0.0.1:7456/mcp on the running host.
Setup and sample client configuration are in MCP.md."
            );
            Ok(())
        }
        [flag] if flag == "--version" => {
            println!("{executable} {}", e6_release_info::VERSION);
            Ok(())
        }
        [flag] if flag == "--release-info" => {
            println!("{}", e6_release_info::metadata(executable));
            Ok(())
        }
        _ => Err(format!("Unknown arguments. See {executable} --help")),
    }
}

pub fn cli_commands(executable: &str, args: &[String]) -> Result<(), String> {
    let (instance, args) = match args {
        [flag, name, command @ ..] if flag == "--instance" && !command.is_empty() => {
            (Some(name.as_str()), command)
        }
        [flag, ..] if flag == "--instance" => {
            return Err(format!("Usage: {executable} --instance NAME COMMAND"));
        }
        _ => (None, args),
    };
    let target = || client_config::Target::resolve(instance);
    if let [command, rest @ ..] = args
        && command == "update"
    {
        return update_command(executable, rest);
    }
    match args {
        [cmd] if cmd == "login" => client_auth::login(&target()?, false),
        [cmd, flag] if cmd == "login" && flag == "--device-code" => {
            client_auth::login(&target()?, true)
        }
        [cmd, flag] if cmd == "login" && matches!(flag.as_str(), "--help" | "-h") => {
            println!("{executable} [--instance NAME] login [--device-code]");
            Ok(())
        }
        [cmd, subcommand] if cmd == "config" && subcommand == "path" => {
            println!("{}", client_config::path()?.display());
            Ok(())
        }
        [cmd, subcommand] if cmd == "config" && subcommand == "init" => {
            println!("{}", client_config::init()?.display());
            Ok(())
        }
        [cmd, name] if cmd == "guide" => {
            print!(
                "{}",
                guide(name).ok_or("Choose setup, api, animation, tutorial or skill")?
            );
            Ok(())
        }
        [op, flag] if flag == "--help" => {
            let name = format!("board_{op}");
            let tool = tools::catalog(&schema())?
                .into_iter()
                .skip(1)
                .find(|t| t["name"] == name)
                .ok_or_else(|| format!("Unknown command. See {executable} --help"))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&tool).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        [cmd] if cmd == "bridge" => {
            let inbox = start(true)?;
            match inbox.0.recv() {
                Err(_) => Err("Browser bridge stopped".into()),
                Ok(_) => Err("Unexpected local command in bridge mode".into()),
            }
        }
        [cmd] if cmd == "serve" => listen()?.serve(),
        [cmd] if cmd == "schema" => {
            println!("{}", schema());
            Ok(())
        }
        [cmd] if cmd == "tools" => {
            println!("{}", json!(tools::catalog(&schema())?));
            Ok(())
        }
        [cmd, input] if cmd == "call" => {
            println!("{}", client_http::call(&target()?, arguments(input)?)?);
            Ok(())
        }
        [cmd, path] if cmd == "screenshot" && !path.trim_start().starts_with('{') => {
            save_screenshot(&target()?, path, None)
        }
        [cmd, flag, path]
            if cmd == "screenshot" && matches!(flag.as_str(), "--editor" | "--viewport") =>
        {
            save_screenshot(&target()?, path, flag.strip_prefix("--"))
        }
        [cmd, path] if cmd == "save-board" => save_board(&target()?, path),
        [cmd, flag, path] if cmd == "open-board" && flag == "--replace" => {
            let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
            println!(
                "{}",
                client_http::call(
                    &target()?,
                    json!({"op":"open_board","confirm":true,"base64":STANDARD.encode(bytes)})
                )?
            );
            Ok(())
        }
        [cmd] if cmd == "--version" => {
            println!("{executable} {}", e6_release_info::VERSION);
            Ok(())
        }
        [cmd] if cmd == "--release-info" => {
            println!("{}", e6_release_info::metadata(executable));
            Ok(())
        }
        args if args.is_empty() || args == ["--help"] || args == ["-h"] => {
            println!(
                "{executable} [--instance NAME] COMMAND [ARGUMENTS]
{executable} config init|path    create or locate the per-user instance settings
{executable} [--instance NAME] login [--device-code]    sign in with Shauth
{executable} update [--check]    install or check for the latest release
{executable} guide setup|api|animation|tutorial|skill    read a bundled guide
{executable} OPERATION [JSON | -]   omit op from the JSON fields
{executable} screenshot [--editor | --viewport] FILE    use - for PNG on stdout
{executable} save-board FILE.e6p|FILE.json    write an editable board file
{executable} open-board --replace FILE.e6p|FILE.json    replace the current local board
Without configuration, commands use the local E6PAINT_PORT (default 7456) and optional E6PAINT_API_TOKEN."
            );
            if executable == "e6paint-desktop" {
                println!("e6paint-desktop --api    open the desktop window with its local API");
                println!("e6paint-desktop mcp [--connect]    serve MCP over stdin and stdout");
            }
            for t in tools::catalog(&schema())?.iter().skip(1) {
                let name = t["name"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("board_"))
                    .ok_or("Missing operation")?;
                println!(
                    "{name:18} {}",
                    t["description"].as_str().ok_or("Missing description")?
                );
            }
            Ok(())
        }
        [op, rest @ ..] if rest.len() <= 1 && op != "call" => {
            let args = match rest.first() {
                Some(s) => arguments(s)?,
                None => json!({}),
            };
            println!(
                "{}",
                client_http::call(&target()?, tools::named(op, args)?)?
            );
            Ok(())
        }
        _ => Err(format!("Unknown arguments. See {executable} --help")),
    }
}
