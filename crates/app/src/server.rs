//! Loopback HTTP and stateless Streamable HTTP MCP. Only the board owner executes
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
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{Arc, mpsc},
    time::Duration,
};
use tokio::sync::oneshot;

const MAX_BYTES: usize = 16 * 1024 * 1024;
const VERSION: &str = "2026-07-28";
const TOOL: &str = "board_command";
const TIMEOUT: Duration = Duration::from_secs(30);

fn port() -> Result<u16, String> {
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
pub struct Inbox(mpsc::Receiver<Job>);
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
        loop {
            api.tick();
            match self.0.recv_timeout(Duration::from_millis(32)) {
                Ok(job) if !job.reply.is_closed() => {
                    let result = api.execute(job.command);
                    let saved = api.persist_headless();
                    if job.reply.send(saved.and(result)).is_err() {
                        log::warn!("Command client disconnected before response");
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
mod rpc;
mod stdio;
mod tools;
#[derive(Clone)]
struct Host {
    browser: Option<browser::Bridge>,
    tx: mpsc::SyncSender<Job>,
    authority: String,
    token: Option<String>,
    schema: Arc<Value>,
    tools: Arc<Vec<Value>>,
}
impl Host {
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
    let (tx, rx) = mpsc::sync_channel(64);
    if bridge && token.is_none() {
        return Err("Set E6PAINT_API_TOKEN before connecting a browser".into());
    }
    let schema = schema();
    let host = Host {
        browser: bridge.then(browser::Bridge::default),
        tx,
        authority: format!("127.0.0.1:{port}"),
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
    Ok(Inbox(rx))
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let first = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(first)
}

async fn authorize(State(h): State<Host>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    let local = h.authority.replace("127.0.0.1", "localhost");
    if !header(headers, "host").is_some_and(|host| host == h.authority || host == local) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if req.uri().path() == "/api/v1/browser" && h.browser.is_some() {
        if !header(headers, "origin").is_some_and(browser::local_origin) {
            return StatusCode::FORBIDDEN.into_response();
        }
        return next.run(req).await;
    }
    if headers.contains_key("origin")
        && !header(headers, "origin").is_some_and(|o| {
            o == format!("http://{}", h.authority) || o == format!("http://{local}")
        })
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if h.token.is_some() && header(headers, "authorization") != h.token.as_deref() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(req).await
}

async fn api(State(h): State<Host>, Json(input): Json<Value>) -> Response {
    match h.run(input).await {
        Ok(data) => Json(data).into_response(),
        Err(e) => (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"error":e}))).into_response(),
    }
}

async fn mcp(State(h): State<Host>, headers: HeaderMap, body: Bytes) -> Response {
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
    let reply = match rpc::prepare(&request, Some(&headers), legacy, &h.tools) {
        rpc::Action::Call(input) => {
            let image = rpc::image(&input);
            rpc::completed(&request["id"], h.run(input).await, image, legacy)
        }
        rpc::Action::Reply(reply) => reply,
    };
    reply.http()
}

fn call(input: Value) -> Result<Value, String> {
    let command: BoardCommand = serde_json::from_value(input).map_err(|e| e.to_string())?;
    let body = serde_json::to_string(&command).map_err(|err| err.to_string())?;
    let port = port()?;
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .map_err(|e| format!("Cannot reach e6paint on port {port} — {e}"))?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .map_err(|e| e.to_string())?;
    let auth = token()?
        .map(|t| format!("Authorization: {t}\r\n"))
        .unwrap_or_default();
    write!(stream,"POST /api/v1/command HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{auth}Content-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).map_err(|e|e.to_string())?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| e.to_string())?;
    let (head, body) = response
        .split_once("\r\n\r\n")
        .ok_or("Invalid HTTP response")?;
    if head.split_whitespace().nth(1) != Some("200") {
        return Err(format!(
            "{} {body}",
            head.lines().next().ok_or("Missing HTTP status")?
        ));
    }
    serde_json::from_str(body).map_err(|e| e.to_string())
}

fn arguments(input: &str) -> Result<Value, String> {
    if input == "-" {
        serde_json::from_reader(std::io::stdin().lock()).map_err(|e| e.to_string())
    } else {
        serde_json::from_str(input).map_err(|e| e.to_string())
    }
}

fn save_screenshot(path: &str, scope: Option<&str>) -> Result<(), String> {
    let result = call(json!({"op":"screenshot","scope":scope}))?;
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

fn save_board(path: &str) -> Result<(), String> {
    let result = call(json!({"op":"export","format":"snapshot"}))?;
    let bytes = STANDARD
        .decode(result["base64"].as_str().ok_or("Missing board file data")?)
        .map_err(|error| error.to_string())?;
    crate::storage::native::save(std::path::Path::new(path), &bytes)
        .map_err(|error| format!("{path}: {error}"))
}

pub fn cli(args: &[String]) -> Result<(), String> {
    if let [command, rest @ ..] = args
        && command == "mcp"
    {
        return mcp_stdio("e6-app mcp", rest);
    }
    cli_commands("e6-app", args)
}

pub fn mcp_stdio(executable: &str, args: &[String]) -> Result<(), String> {
    match args {
        [] => stdio::serve(false),
        [flag] if flag == "--connect" => stdio::serve(true),
        [flag] if matches!(flag.as_str(), "--help" | "-h") => {
            println!(
                "{executable}              Private board over MCP stdio. Set E6PAINT_BOARD_DIR to persist it.
{executable} --connect    Use a running desktop API, serve or bridge host via E6PAINT_PORT and E6PAINT_API_TOKEN.
For Streamable HTTP, use http://127.0.0.1:7456/mcp on the running host.
Setup and sample client configuration are in MCP.md."
            );
            Ok(())
        }
        [flag] if flag == "--version" => {
            println!("{executable} {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => Err(format!("Unknown arguments. See {executable} --help")),
    }
}

pub fn cli_commands(executable: &str, args: &[String]) -> Result<(), String> {
    match args {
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
            println!("{}", call(arguments(input)?)?);
            Ok(())
        }
        [cmd, path] if cmd == "screenshot" && !path.trim_start().starts_with('{') => {
            save_screenshot(path, None)
        }
        [cmd, flag, path]
            if cmd == "screenshot" && matches!(flag.as_str(), "--editor" | "--viewport") =>
        {
            save_screenshot(path, flag.strip_prefix("--"))
        }
        [cmd, path] if cmd == "save-board" => save_board(path),
        [cmd, flag, path] if cmd == "open-board" && flag == "--replace" => {
            let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
            println!(
                "{}",
                call(json!({"op":"open_board","confirm":true,"base64":STANDARD.encode(bytes)}))?
            );
            Ok(())
        }
        [cmd] if cmd == "--version" => {
            println!("{executable} {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        args if args.is_empty() || args == ["--help"] || args == ["-h"] => {
            println!(
                "{executable} [serve | bridge | schema | tools | call JSON | call -]
{executable} guide setup|api|animation|tutorial|skill    read a bundled guide
{executable} OPERATION [JSON | -]   omit op from the JSON fields
{executable} screenshot [--editor | --viewport] FILE    use - for PNG on stdout
{executable} save-board FILE.e6p    write an editable board file
{executable} open-board --replace FILE.e6p    replace the current local board
Set E6PAINT_PORT (default 7456) and optional E6PAINT_API_TOKEN on both ends."
            );
            if executable == "e6-app" {
                println!("e6-app --api    open the desktop window with its local API");
                println!("e6-app mcp [--connect]    serve MCP over stdin and stdout");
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
            println!("{}", call(tools::named(op, args)?)?);
            Ok(())
        }
        _ => Err(format!("Unknown arguments. See {executable} --help")),
    }
}
