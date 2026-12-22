//! A browser can own the command queue instead of the native editor. The queue
//! belongs to one authenticated socket and is dropped with that socket.
use super::*;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use std::sync::Mutex;
use tokio::sync::mpsc as channel;

#[derive(Clone, Default)]
pub(super) struct Bridge(Arc<Mutex<Option<channel::Sender<Job>>>>);
impl Bridge {
    pub(super) fn send(&self, job: Job) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|e| e.to_string())?
            .as_ref()
            .ok_or("No browser attached")?
            .try_send(job)
            .map_err(|e| e.to_string())
    }
    fn claim(&self) -> Result<channel::Receiver<Job>, String> {
        let mut slot = self.0.lock().map_err(|e| e.to_string())?;
        if slot.as_ref().is_some_and(|tx| !tx.is_closed()) {
            return Err("A browser is already attached".into());
        }
        let (tx, rx) = channel::channel(64);
        *slot = Some(tx);
        Ok(rx)
    }
}
pub(super) fn local_origin(origin: &str) -> bool {
    origin.parse::<axum::http::Uri>().is_ok_and(|uri| {
        uri.scheme_str() == Some("http")
            && matches!(uri.host(), Some("localhost" | "127.0.0.1"))
            && uri.authority().is_some_and(|a| !a.as_str().contains('@'))
            && uri.path() == "/"
            && uri.query().is_none()
    })
}
pub(super) async fn upgrade(State(host): State<Host>, ws: WebSocketUpgrade) -> Response {
    let (Some(bridge), Some(token)) = (host.browser, host.token) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ws.max_message_size(MAX_BYTES)
        .on_upgrade(move |socket| async move {
            if let Err(e) = serve(socket, bridge, token).await {
                log::error!("Browser connection ended — {e}");
            }
        })
}
async fn receive(ws: &mut WebSocket) -> Result<String, String> {
    match tokio::time::timeout(TIMEOUT, ws.recv())
        .await
        .map_err(|_| "Browser timed out")?
        .ok_or("Browser disconnected")?
        .map_err(|e| e.to_string())?
    {
        Message::Text(s) => Ok(s.to_string()),
        _ => Err("Expected browser text message".into()),
    }
}
async fn serve(mut ws: WebSocket, bridge: Bridge, token: String) -> Result<(), String> {
    if !bool::from(receive(&mut ws).await?.as_bytes().ct_eq(token.as_bytes())) {
        return Err("Invalid API token".into());
    }
    let mut rx = bridge.claim()?;
    ws.send(Message::Text("ready".into()))
        .await
        .map_err(|e| e.to_string())?;
    loop {
        let job = tokio::select! {
            job=rx.recv()=>job.ok_or("Command queue closed")?,
            msg=ws.recv()=>match msg{
                None|Some(Ok(Message::Close(_)))=>return Ok(()),
                Some(Ok(Message::Ping(_)|Message::Pong(_)))=>continue,
                Some(Err(e))=>return Err(e.to_string()),
                _=>return Err("Unsolicited browser response".into())
            }
        };
        if job.reply.is_closed() {
            continue;
        }
        let data = serde_json::to_string(&job.command).map_err(|e| e.to_string())?;
        ws.send(Message::Text(data.into()))
            .await
            .map_err(|e| e.to_string())?;
        let reply = serde_json::from_str(&receive(&mut ws).await?).map_err(|e| e.to_string())?;
        if job.reply.send(reply).is_err() {
            log::warn!("Command client disconnected");
        }
    }
}
