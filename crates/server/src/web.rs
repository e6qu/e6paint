use std::{collections::HashMap, fs, path::Path, sync::Arc};

use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};

const EMBEDDED: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub fn router(account: bool, browser_automation: bool) -> Result<Router, String> {
    let mut files = HashMap::new();
    if EMBEDDED.is_empty() {
        let directory = std::env::var_os("E6PAINT_WEB_DIST")
            .ok_or("No web assets embedded. Set E6PAINT_WEB_DIST to the Trunk build directory.")?;
        load(Path::new(&directory), "", &mut files)?;
    } else {
        files.extend(
            EMBEDDED
                .iter()
                .map(|(name, bytes)| (name.to_string(), Bytes::from_static(bytes))),
        );
    }
    for name in [
        "index.html",
        "account.js",
        "guest.js",
        "guest.css",
        "me/index.html",
        "me/account.css",
        "me/face.svg",
        "fonts/Emoji.ttf",
        "display/controller.js",
        "worker/render_worker_entry.js",
        "worker/render_worker_bg.wasm",
    ] {
        if files.get(name).is_none_or(Bytes::is_empty) {
            return Err(format!("Web build is missing {name}"));
        }
    }
    let guest = std::env::var_os("E6PAINT_GUEST_DB").is_some();
    files.insert(
        "deployment.js".into(),
        Bytes::from(format!(
            "window.e6paintDeployment = {{relay: \"self\", account: {account}, guest: {guest}, browserAutomation: {browser_automation}}};\n"
        )),
    );
    Ok(Router::new()
        .route("/", get(index))
        .route("/auth/signed-out", get(index))
        .route("/me", get(profile))
        .fallback(asset)
        .with_state(Arc::new(files)))
}

type Files = Arc<HashMap<String, Bytes>>;

async fn index(State(files): State<Files>) -> Response {
    response(&files, "index.html")
}

async fn profile(State(files): State<Files>) -> Response {
    response(&files, "me/index.html")
}

async fn asset(State(files): State<Files>, uri: axum::http::Uri) -> Response {
    response(&files, uri.path().trim_start_matches('/'))
}

fn response(files: &Files, name: &str) -> Response {
    let Some(bytes) = files.get(name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let content_type = match Path::new(name).extension().and_then(|ext| ext.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("ttf") => "font/ttf",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-cache"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes.clone(),
    )
        .into_response()
}

fn load(directory: &Path, prefix: &str, files: &mut HashMap<String, Bytes>) -> Result<(), String> {
    for entry in
        fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?
    {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("Web asset names must be UTF-8")?;
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_dir() {
            load(&entry.path(), &format!("{prefix}{name}/"), files)?;
        } else if file_type.is_file() {
            let bytes = fs::read(entry.path()).map_err(|error| format!("{name}: {error}"))?;
            files.insert(format!("{prefix}{name}"), bytes.into());
        } else {
            return Err(format!("Unexpected file type for web asset {name}"));
        }
    }
    Ok(())
}
