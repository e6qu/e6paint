use std::{
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use axum::{
    Router,
    extract::Request,
    http::{StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use e6_app::server::{self, Inbox};
use e6_relay::RelayState;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use tokio::sync::oneshot;

mod account_api;
mod guest;
mod web;

const NAME: &str = "e6paint-server";
const HELP: &str = "\
e6paint-server [serve [--browser-board | --account-api]]
e6paint-server cli COMMAND [ARGUMENTS]
e6paint-server mcp [--connect | --public | --instance NAME]
e6paint-server backup NEW_FILE
e6paint-server restore BACKUP_FILE
e6paint-server update [--check]
e6paint-server --version | --release-info

Set E6PAINT_API_TOKEN to start the server.
E6PAINT_PORT selects the loopback HTTP port (default 7456).
E6PAINT_SERVER_DB selects the SQLite file (default e6paint-server.db).
E6PAINT_WEB_DIST selects an unpacked web build when building from source without embedded assets.";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let db = std::env::var_os("E6PAINT_SERVER_DB")
        .map_or_else(|| PathBuf::from("e6paint-server.db"), PathBuf::from);
    match args.as_slice() {
        [] => serve(db, false)?,
        [cmd] if cmd == "serve" => serve(db, false)?,
        [cmd, flag] if cmd == "serve" && flag == "--browser-board" => serve(db, true)?,
        [cmd, flag] if cmd == "serve" && flag == "--account-api" => serve_account_api()?,
        [cmd, rest @ ..] if cmd == "cli" || cmd == "mcp" => {
            let rest = rest
                .iter()
                .map(|arg| {
                    arg.to_str()
                        .map(str::to_owned)
                        .ok_or("Expected UTF-8 command arguments")
                })
                .collect::<Result<Vec<_>, _>>()?;
            env_logger::init();
            if cmd == "cli" {
                server::cli_commands("e6paint-server cli", &rest)?;
            } else {
                server::mcp_stdio("e6paint-server mcp", &rest)?;
            }
        }
        [cmd, output] if cmd == "backup" => e6_relay::store::backup(&db, Path::new(output))?,
        [cmd, input] if cmd == "restore" => e6_relay::store::restore_backup(Path::new(input), &db)?,
        [cmd] if cmd == "update" => e6_release_info::update::run(NAME, false)?,
        [cmd, flag] if cmd == "update" && flag == "--check" => {
            e6_release_info::update::run(NAME, true)?;
        }
        [cmd, flag] if cmd == "update" && (flag == "-h" || flag == "--help") => {
            println!("{NAME} update [--check]");
        }
        [cmd] if cmd == "--version" => println!("{NAME} {}", e6_release_info::VERSION),
        [cmd] if cmd == "--release-info" => println!("{}", e6_release_info::metadata(NAME)),
        [cmd] if cmd == "--help" || cmd == "-h" => println!("{HELP}"),
        _ => return Err(HELP.into()),
    }
    Ok(())
}

#[tokio::main]
async fn serve(db: PathBuf, browser_board: bool) -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let port = server::port()?;
    let origin = match std::env::var("E6PAINT_PUBLIC_ORIGIN") {
        Ok(raw) => Some(raw),
        Err(std::env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let public = origin.as_deref().map(str::parse::<Uri>).transpose()?;
    let (api, owner) = server::packaged(port, public.clone(), browser_board)?;
    let web = web::router(origin.is_some(), browser_board)?;
    let listener =
        tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).await?;
    let mut relay = RelayState::open(db.clone(), e6_relay::room::DEFAULT_COMPACT_EVERY_BATCHES)?;
    if let Some(origin) = origin.as_deref() {
        relay = relay.with_public_origin(origin)?;
    }
    let relay = Arc::new(relay);
    let account_api = account_api::router(relay.clone(), origin.as_deref())?;
    let app = web
        .merge(api)
        .merge(account_api)
        .merge(guest::router(
            origin.as_deref(),
            guest::Reporter::Local(relay.clone()),
        )?)
        .merge(e6_relay::router(relay))
        .layer(middleware::from_fn(move |request, next| {
            site_request(request, next, port, public.clone())
        }));
    let owner = match owner {
        Some(inbox) => Some(start_board(inbox, &db).await?),
        None => None,
    };
    eprintln!(
        "{NAME} listening on http://127.0.0.1:{port} (database: {})",
        db.display()
    );
    run(listener, app, owner).await
}

#[tokio::main]
async fn serve_account_api() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let public_origin = std::env::var("E6PAINT_PUBLIC_ORIGIN")?;
    let relay = std::env::var("E6PAINT_ACCOUNT_RELAY_URL")?;
    let public: Uri = public_origin.parse()?;
    let address = match std::env::var("E6PAINT_ACCOUNT_API_ADDR") {
        Ok(address) => address.parse::<SocketAddr>()?,
        Err(std::env::VarError::NotPresent) => {
            SocketAddr::from((Ipv4Addr::LOCALHOST, server::port()?))
        }
        Err(error) => return Err(error.into()),
    };
    let app = account_api::relay_router(&public_origin, &relay)?.layer(middleware::from_fn(
        move |request, next| site_request(request, next, address.port(), Some(public.clone())),
    ));
    let listener = tokio::net::TcpListener::bind(address).await?;
    eprintln!("{NAME} account API listening on {address}");
    run(listener, app, None).await
}

async fn site_request(req: Request, next: Next, port: u16, public: Option<Uri>) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());
    let local = format!("127.0.0.1:{port}");
    let localhost = format!("localhost:{port}");
    let public_authority = public.as_ref().and_then(Uri::authority).map(|a| a.as_str());
    if !host
        .is_some_and(|host| host == local || host == localhost || Some(host) == public_authority)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    // The local website has no cross-origin relay clients. For the public
    // website, the Shauth relay independently validates the configured origin.
    if public.is_none()
        && let Some(origin) = req.headers().get(header::ORIGIN)
        && !origin.to_str().ok().is_some_and(|origin| {
            origin == format!("http://{local}") || origin == format!("http://{localhost}")
        })
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(req).await
}

async fn start_board(
    inbox: Inbox,
    path: &Path,
) -> Result<oneshot::Receiver<Result<(), String>>, String> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|error| error.to_string())?;
    db.busy_timeout(Duration::from_secs(5))
        .map_err(|error| error.to_string())?;
    db.execute_batch(
        "PRAGMA synchronous = FULL;
         CREATE TABLE IF NOT EXISTS automation_board (
             id INTEGER PRIMARY KEY CHECK (id = 1),
             snapshot BLOB NOT NULL
         );",
    )
    .map_err(|error| error.to_string())?;
    let snapshot: Option<Vec<u8>> = db
        .query_row(
            "SELECT snapshot FROM automation_board WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let (ready, started) = oneshot::channel();
    let (report, mut stopped) = oneshot::channel();
    std::thread::Builder::new()
        .name("e6paint-board".into())
        .spawn(move || {
            let result = inbox.serve_persistent(
                snapshot.as_deref(),
                |bytes| {
                    db.execute(
                        "INSERT INTO automation_board (id, snapshot) VALUES (1, ?1)
                         ON CONFLICT (id) DO UPDATE SET snapshot = excluded.snapshot",
                        [bytes],
                    )
                    .map(|_| ())
                    .map_err(|error| format!("Could not commit the automation board: {error}"))
                },
                ready,
            );
            let _ = report.send(result);
        })
        .map_err(|error| error.to_string())?;
    if started.await.is_err() {
        board_result(&mut stopped).await?;
    }
    Ok(stopped)
}

async fn board_result(stopped: &mut oneshot::Receiver<Result<(), String>>) -> Result<(), String> {
    stopped.await.map_err(|error| error.to_string())??;
    Err("Automation board stopped".into())
}

async fn run(
    listener: tokio::net::TcpListener,
    app: Router,
    owner: Option<oneshot::Receiver<Result<(), String>>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (stop, stopping) = oneshot::channel::<()>();
    let http = std::future::IntoFuture::into_future(
        axum::serve(listener, app).with_graceful_shutdown(async {
            let _ = stopping.await;
        }),
    );
    tokio::pin!(http);
    tokio::select! {
        result = &mut http => result?,
        result = async move {
            match owner {
                Some(mut owner) => board_result(&mut owner).await,
                None => std::future::pending().await,
            }
        } => result?,
        result = e6_relay::shutdown_signal() => {
            result?;
            let _ = stop.send(());
            match tokio::time::timeout(Duration::from_secs(8), http).await {
                Ok(result) => result?,
                Err(_) => log::warn!("Closing server connections after the shutdown deadline"),
            }
        }
    }
    Ok(())
}
