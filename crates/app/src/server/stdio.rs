//! Newline-delimited MCP. Only protocol replies go to stdout. The reader
//! stays responsive while the board samples an animation or captures pixels.
use super::*;
use std::{
    collections::HashMap,
    io::{BufRead, Read},
    sync::{
        Weak,
        atomic::{AtomicBool, Ordering},
    },
};

struct Message {
    request: Value,
    cancelled: Arc<AtomicBool>,
}

fn read(tx: mpsc::SyncSender<Result<Message, String>>) -> Result<(), String> {
    let mut pending = HashMap::<Value, Weak<AtomicBool>>::new();
    let mut input = std::io::stdin().lock();
    loop {
        let mut line = Vec::new();
        if input
            .by_ref()
            .take(MAX_BYTES as u64 + 2)
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?
            == 0
        {
            return Ok(());
        }
        if line.len() > MAX_BYTES + 1 || (line.len() > MAX_BYTES && !line.ends_with(b"\n")) {
            return Err("MCP request exceeds 16 MiB".into());
        }
        let request: Value = match serde_json::from_slice(&line) {
            Ok(request) => request,
            Err(e) => {
                tx.send(Err(e.to_string())).map_err(|e| e.to_string())?;
                continue;
            }
        };
        pending.retain(|_, flag| flag.strong_count() != 0);
        if request["jsonrpc"] == "2.0"
            && request["method"] == "notifications/cancelled"
            && request.get("id").is_none()
        {
            if let Some(flag) = pending
                .get(&request["params"]["requestId"])
                .and_then(Weak::upgrade)
            {
                flag.store(true, Ordering::Release);
            }
            continue;
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        if let Some(id) = request.get("id") {
            pending.insert(id.clone(), Arc::downgrade(&cancelled));
        }
        tx.send(Ok(Message { request, cancelled }))
            .map_err(|e| e.to_string())?;
    }
}

pub(super) fn serve(target: Option<client_config::Target>) -> Result<(), String> {
    // Only private sessions may own a local board. A failed remote request
    // must never start mutating an unrelated private document.
    enum Backend {
        Local(Box<BoardApi>),
        Remote(Box<client_config::Target>),
    }
    let mut board = match target {
        Some(t) => Backend::Remote(Box::new(t)),
        None => Backend::Local(Box::new(BoardApi::headless()?)),
    };
    let tools = tools::catalog(&schema())?;
    let (tx, rx) = mpsc::sync_channel(8);
    let reader = std::thread::Builder::new()
        .name("mcp-input".into())
        .spawn(move || read(tx))
        .map_err(|e| e.to_string())?;
    let mut legacy = false;
    let mut output = std::io::stdout().lock();
    loop {
        if let Backend::Local(api) = &mut board {
            api.tick();
        }
        let reply = match rx.recv_timeout(Duration::from_millis(32)) {
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return reader.join().map_err(|_| "MCP reader failed")?;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Ok(Err(message)) => rpc::error(&Value::Null, -32700, &message, None),
            Ok(Ok(Message { request, cancelled })) => {
                if cancelled.load(Ordering::Acquire) {
                    continue;
                }
                let reply = match rpc::prepare(&request, None, legacy, &tools) {
                    rpc::Action::Reply(reply) => reply,
                    rpc::Action::Call(input) => {
                        let image = rpc::image(&input);
                        let result = match &mut board {
                            Backend::Local(api) => {
                                let data = serde_json::from_value(input)
                                    .map_err(|e| e.to_string())
                                    .and_then(|cmd| api.execute(cmd));
                                api.persist_headless().and(data)
                            }
                            Backend::Remote(target) => client_http::send(target, input, true),
                        };
                        rpc::completed(&request["id"], result, image, legacy)
                    }
                };
                if request["method"] == "initialize" && reply.body.get("result").is_some() {
                    legacy = true;
                }
                if cancelled.load(Ordering::Acquire) {
                    continue;
                }
                reply
            }
        };
        if !reply.body.is_null() {
            writeln!(output, "{}", reply.body)
                .and_then(|()| output.flush())
                .map_err(|e| e.to_string())?;
        }
    }
}
