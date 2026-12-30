//! Relay binary entry. Persists to `E6PAINT_RELAY_DB` (default `./e6paint-relay.db`),
//! binds `E6PAINT_RELAY_ADDR` (default `127.0.0.1:8480`), checkpoints room docs
//! every `E6PAINT_COMPACT_EVERY` committed batches (default 500), and logs to stderr
//! (`RUST_LOG`, default `warn` per env_logger).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

const USAGE: &str = "Usage: e6-relay [backup NEW_FILE | restore BACKUP_FILE | --version | --release-info]\n\
    Set E6PAINT_RELAY_DB to select the relay database (default ./e6paint-relay.db).\n\
    Restore requires a new database path in an existing directory.";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = std::env::var_os("E6PAINT_RELAY_DB")
        .map_or_else(|| PathBuf::from("e6paint-relay.db"), PathBuf::from);
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => serve(db_path),
        [cmd] if cmd == "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        [cmd] if cmd == "--version" => {
            println!("e6-relay {}", e6_release_info::VERSION);
            Ok(())
        }
        [cmd] if cmd == "--release-info" => {
            println!("{}", e6_release_info::metadata("e6-relay"));
            Ok(())
        }
        [cmd, output] if cmd == "backup" => {
            e6_relay::store::backup(&db_path, Path::new(output))?;
            Ok(())
        }
        [cmd, input] if cmd == "restore" => {
            e6_relay::store::restore_backup(Path::new(input), &db_path)?;
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

#[tokio::main]
async fn serve(db_path: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let addr: std::net::SocketAddr = match std::env::var("E6PAINT_RELAY_ADDR") {
        Ok(raw) => raw.parse()?,
        Err(_) => std::net::SocketAddr::from(([127, 0, 0, 1], 8480)),
    };
    let compact_every = match std::env::var("E6PAINT_COMPACT_EVERY") {
        Ok(raw) => raw.parse::<usize>()?,
        Err(_) => e6_relay::room::DEFAULT_COMPACT_EVERY_BATCHES,
    };
    let mut state = e6_relay::RelayState::open(db_path, compact_every)?;
    match std::env::var("E6PAINT_PUBLIC_ORIGIN") {
        Ok(origin) => {
            if !addr.ip().is_loopback() {
                return Err(
                    "The authenticated relay must listen on the gateway's loopback interface"
                        .into(),
                );
            }
            state = state.with_public_origin(&origin)?;
        }
        Err(std::env::VarError::NotPresent) => {}
        Err(error) => return Err(error.into()),
    }
    let state = Arc::new(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let monitor = match (
        std::env::var("E6PAINT_MONITORING_ADDR"),
        std::env::var("E6PAINT_MONITORING_TOKEN"),
    ) {
        (Ok(addr), Ok(token)) => {
            let addr: std::net::SocketAddr = addr.parse()?;
            let router = e6_relay::monitoring::router(state.clone(), &token)?;
            let listener = tokio::net::TcpListener::bind(addr).await?;
            Some((listener, router))
        }
        (Err(std::env::VarError::NotPresent), Err(std::env::VarError::NotPresent)) => None,
        _ => return Err("Set both E6PAINT_MONITORING_ADDR and E6PAINT_MONITORING_TOKEN".into()),
    };
    eprintln!("e6paint relay listening on {addr} (checkpointing every {compact_every} batches)");
    let router = if addr.ip().is_loopback() && std::env::var_os("E6PAINT_PUBLIC_ORIGIN").is_some() {
        e6_relay::router(state.clone()).merge(e6_relay::activity_receiver(state))
    } else {
        e6_relay::router(state)
    };
    let (stopping, stopped) = watch::channel(false);
    let services = async {
        let relay = axum::serve(listener, router)
            .with_graceful_shutdown(wait_for_shutdown(stopped.clone()));
        if let Some((listener, router)) = monitor {
            let observation =
                axum::serve(listener, router).with_graceful_shutdown(wait_for_shutdown(stopped));
            tokio::try_join!(async { relay.await }, async { observation.await })?;
        } else {
            relay.await?;
        }
        Ok::<(), std::io::Error>(())
    };
    tokio::pin!(services);
    tokio::select! {
        signal = e6_relay::shutdown_signal() => {
            signal?;
            stopping.send_replace(true);
            match tokio::time::timeout(Duration::from_secs(8), services).await {
                Ok(result) => result?,
                Err(_) => log::warn!("Closing relay connections after the shutdown deadline"),
            }
        }
        result = &mut services => result?,
    }
    Ok(())
}

async fn wait_for_shutdown(mut stopped: watch::Receiver<bool>) {
    if stopped.wait_for(|requested| *requested).await.is_err() {
        log::warn!("Relay shutdown coordinator exited");
    }
}
