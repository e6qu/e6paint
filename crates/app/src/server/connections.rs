//! Native connection manager. Connecting reads metadata only. Sharing board
//! history is a separate, explicit action scoped to the current document.
use super::{
    Inbox, client_auth,
    client_config::{self, OAuth, Target},
    client_http, port,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use std::{sync::mpsc, time::Duration};

enum Action {
    Login,
    Connect,
    Sync(Vec<u8>),
}
enum Reply {
    SignedIn,
    Connected,
    Synced(Vec<u8>),
}
struct Pending {
    result: mpsc::Receiver<Result<Reply, String>>,
    name: String,
    generation: u64,
}

#[derive(Default)]
pub(crate) struct Connections {
    servers: Option<Vec<Target>>,
    selected: usize,
    connected: bool,
    pending: Option<Pending>,
    status: String,
    name: String,
    url: String,
    issuer: String,
    client: String,
}

fn request(ctx: egui::Context, target: &Target, action: Action) -> Result<Reply, String> {
    if target.shauth.is_none() && !client_config::loopback(&target.origin) {
        return Err("Configure OAuth before connecting to a remote server".into());
    }
    match action {
        Action::Login => {
            client_auth::login_with(target, false, |url| {
                ctx.open_url(egui::OpenUrl::new_tab(url))
            })?;
            Ok(Reply::SignedIn)
        }
        Action::Connect => {
            client_http::call(target, json!({"op":"read"}))?;
            Ok(Reply::Connected)
        }
        Action::Sync(bytes) => {
            let reply = client_http::call(
                target,
                json!({"op":"sync_board","confirm":true,"base64":STANDARD.encode(bytes)}),
            )?;
            Ok(Reply::Synced(
                STANDARD
                    .decode(reply["base64"].as_str().ok_or("Missing server history")?)
                    .map_err(|e| e.to_string())?,
            ))
        }
    }
}

impl Connections {
    fn launch(
        &mut self,
        ctx: &egui::Context,
        target: Target,
        action: Action,
        generation: u64,
    ) -> Result<(), String> {
        let (tx, result) = mpsc::channel();
        let name = target.name.clone();
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("e6paint-sync".into())
            .spawn(move || {
                let reply = request(ctx.clone(), &target, action);
                if tx.send(reply).is_err() {
                    log::warn!("Desktop closed during sync");
                }
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        self.pending = Some(Pending {
            result,
            name,
            generation,
        });
        self.status = "Waiting for server…".into();
        Ok(())
    }

    fn server_menu(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        doc: &e6_doc::BoardDoc,
        generation: u64,
        listening: bool,
    ) -> Result<(), String> {
        let servers = self.servers.as_ref().ok_or("Missing servers")?;
        let before = self.selected;
        egui::ComboBox::from_id_salt("servers")
            .selected_text(&servers[before].name)
            .show_ui(ui, |ui| {
                for (i, s) in servers.iter().enumerate() {
                    ui.selectable_value(&mut self.selected, i, &s.name);
                }
            });
        if before != self.selected {
            self.connected = false;
            self.status.clear();
        }
        let target = servers[self.selected].clone();
        ui.label(target.origin.as_str());
        let mut action = None;
        if target.shauth.is_some() && ui.button("Sign in with OAuth").clicked() {
            self.connected = false;
            action = Some(Action::Login);
        }
        if self.connected {
            ui.label(format!(
                "Merge “{}” with the server board in both directions, including edit history.",
                doc.title()
            ));
            if ui.button("Sync both ways now").clicked() {
                action = Some(Action::Sync(doc.snapshot().map_err(|e| e.to_string())?));
            }
            if ui.button("Disconnect").clicked() {
                self.connected = false;
                self.status.clear();
            }
        } else if ui.button("Connect").clicked() {
            action = Some(Action::Connect);
        }
        if let Some(action) = action {
            if listening
                && client_config::loopback(&target.origin)
                && target.origin.port_or_known_default() == Some(port()?)
            {
                return Err("Choose a different port from the desktop listener".into());
            }
            self.launch(ctx, target, action, generation)?;
        }
        ui.collapsing("Add server", |ui| self.add_server(ui))
            .body_returned
            .transpose()?;
        Ok(())
    }

    fn add_server(&mut self, ui: &mut egui::Ui) -> Result<(), String> {
        ui.label("Profile name");
        ui.text_edit_singleline(&mut self.name);
        ui.label("Server origin");
        ui.text_edit_singleline(&mut self.url);
        ui.label(
            "Loopback servers use E6PAINT_API_TOKEN. For cloud servers enter the OAuth settings.",
        );
        ui.label("OAuth issuer");
        ui.text_edit_singleline(&mut self.issuer);
        ui.label("Client ID");
        ui.text_edit_singleline(&mut self.client);
        if ui.button("Save server").clicked() {
            let oauth = (!self.issuer.is_empty() || !self.client.is_empty()).then(|| OAuth {
                issuer: self.issuer.clone(),
                client_id: self.client.clone(),
                callback_port: Some(17652),
            });
            match client_config::add_server(&self.name, &self.url, oauth)
                .and_then(|()| client_config::servers())
            {
                Ok(list) => {
                    self.selected = list
                        .iter()
                        .position(|t| t.name == self.name.trim())
                        .ok_or("Saved server missing")?;
                    self.servers = Some(list);
                    self.connected = false;
                    self.status.clear();
                }
                Err(e) => self.status = e,
            }
        }
        Ok(())
    }

    pub(crate) fn update(
        &mut self,
        ctx: &egui::Context,
        inbox: &mut Option<Inbox>,
        chrome: &mut e6_ui::Chrome,
        doc: &e6_doc::BoardDoc,
        generation: u64,
        dirty: &mut bool,
    ) -> Result<(), String> {
        let elapsed = if let Some(inbox) = inbox {
            inbox
                .1
                .lock()
                .map_err(|e| e.to_string())?
                .map(|last| last.elapsed())
        } else {
            None
        };
        chrome.mcp_recent = elapsed.is_some_and(|d| d.as_secs() < 60);
        if chrome.mcp_recent || chrome.servers_open {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if let Some(job) = self.pending.take() {
            match job.result.try_recv() {
                Err(mpsc::TryRecvError::Empty) => self.pending = Some(job),
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err("Connection worker stopped".into());
                }
                Ok(Err(e)) => {
                    self.connected = false;
                    self.status = e.clone();
                    return Err(e);
                }
                Ok(Ok(reply)) => {
                    self.status = match reply {
                        Reply::SignedIn => format!("Signed in to {}", job.name),
                        Reply::Connected => {
                            self.connected = true;
                            format!("Connected to {}", job.name)
                        }
                        Reply::Synced(bytes) => {
                            if job.generation != generation {
                                self.status="Server updated. Board changed during sync, so the reply was discarded.".into();
                                return Err(self.status.clone());
                            }
                            doc.merge_snapshot(&bytes).map_err(|e| e.to_string())?;
                            *dirty = true;
                            format!("Synced with {}", job.name)
                        }
                    };
                }
            }
        }
        if !chrome.servers_open {
            return Ok(());
        }
        if self.servers.is_none() {
            match client_config::servers() {
                Ok(servers) => self.servers = Some(servers),
                Err(e) => {
                    chrome.servers_open = false;
                    return Err(e);
                }
            }
        }
        let window = egui::Window::new("Servers and MCP")
            .open(&mut chrome.servers_open)
            .default_width(345.)
            .vscroll(true);
        window.show(ctx,|ui|{
            if inbox.is_some(){
                ui.strong("Desktop MCP");
                ui.monospace(format!("http://127.0.0.1:{}/mcp",port()?));
                ui.label(match elapsed{
                    Some(t)=>format!("Last MCP request {} s ago",t.as_secs()),
                    None=>"Listening · no requests yet".into()
                });
            }else{
                ui.strong("Desktop MCP is off");
                ui.label("Local programs can edit this board while the listener is enabled. It stops when the app exits.");
                if ui.button("Enable loopback API and MCP").clicked(){
                    *inbox=Some(super::listen()?);
                }
            }
            ui.separator();
            ui.strong("Board sync");
            ui.add_enabled_ui(self.pending.is_none(),|ui|->Result<(),String>{
                self.server_menu(ui,ctx,doc,generation,inbox.is_some())
            }).inner?;
            ui.label(&self.status);
            Ok::<(),String>(())
        }).and_then(|r|r.inner).transpose()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BoardCommand, server::account_command};
    use e6_doc::BoardDoc;
    #[test]
    fn sync_board_preserves_edits_and_requires_consent() -> Result<(), Box<dyn std::error::Error>> {
        let local = BoardDoc::new();
        local.set_title("Shared")?;
        let remote = BoardDoc::from_snapshot(&local.snapshot()?)?;
        remote.set_title("Server title")?;
        let command = |confirm| -> Result<BoardCommand, e6_doc::DocError> {
            Ok(BoardCommand::SyncBoard {
                base64: STANDARD.encode(local.snapshot()?),
                confirm,
            })
        };
        local.insert_element(&e6_doc::ElementSpec::simple(
            e6_scene::ElementKind::Rect,
            e6_scene::Aabb::from_min_size(
                e6_scene::Point::new(0., 0.),
                e6_scene::Size::new(20., 20.),
            ),
            0,
        ))?;
        let saved = remote.snapshot()?;
        assert!(account_command(Some(&saved), command(false)?).is_err());
        let (reply, persisted) = account_command(Some(&saved), command(true)?)?;
        assert_eq!(
            BoardDoc::from_snapshot(&persisted.ok_or("Not persisted")?)?
                .elements()
                .len(),
            1
        );
        local.merge_snapshot(&STANDARD.decode(reply["base64"].as_str().ok_or("No history")?)?)?;
        assert_eq!(local.title(), "Server title");
        Ok(())
    }
}
