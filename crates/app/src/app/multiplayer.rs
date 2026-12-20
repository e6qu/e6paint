//! Browser profiles and document access links.

use super::*;
use e6_collab::RoomRole;

const PROFILE_KEY: &str = "e6paint.profile.name";

fn storage() -> Result<web_sys::Storage, String> {
    web_sys::window()
        .ok_or("Browser window unavailable")?
        .local_storage()
        .map_err(|error| format!("Could not access browser profiles: {error:?}"))?
        .ok_or_else(|| "Browser profile storage is unavailable".into())
}

fn owner_key(relay: &str, room: &str) -> String {
    format!("e6paint.owner:{}:{relay}:{room}", relay.len())
}

pub(super) fn owner_credential(relay: &str, room: &str) -> Result<Option<String>, String> {
    storage()?
        .get_item(&owner_key(relay, room))
        .map_err(|error| format!("Could not read board ownership: {error:?}"))
}

pub(super) fn remember_owner(relay: &str, room: &str, token: &str) -> Result<(), String> {
    storage()?
        .set_item(&owner_key(relay, room), token)
        .map_err(|error| format!("Could not save board ownership on this device: {error:?}"))
}

pub(super) fn profile_name(guest: &str) -> Result<String, String> {
    let store = storage()?;
    if let Some(name) = store
        .get_item(PROFILE_KEY)
        .map_err(|error| format!("Could not read the display name: {error:?}"))?
    {
        return Ok(name);
    }
    store
        .set_item(PROFILE_KEY, guest)
        .map_err(|error| format!("Could not save the display name: {error:?}"))?;
    Ok(guest.into())
}

#[derive(Default, serde::Deserialize)]
pub(super) struct ShareLinks {
    pub(super) editor: Option<String>,
    pub(super) viewer: Option<String>,
    pub(super) admin: Option<String>,
}

impl BoardApi {
    pub(super) fn change_display_name(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
            return Err("Use a display name of 1–40 characters".into());
        }
        storage()?
            .set_item(PROFILE_KEY, name)
            .map_err(|error| format!("Could not save the display name: {error:?}"))?;
        if let Some(session) = self.collab.as_mut() {
            session.identity.name = name.to_owned();
            session.send_profile()?;
        }
        Ok(())
    }

    fn address(&self, query: &str) -> Result<String, String> {
        let url = web_sys::window()
            .ok_or("Cannot read the board address")?
            .location()
            .href()
            .map_err(|err| format!("Cannot read the board address: {err:?}"))?;
        let base = url
            .split(['?', '#'])
            .next()
            .ok_or("Incomplete board address")?;
        let mut link = format!("{base}?{query}");
        if self.relay_http_base != RELAY_HTTP_BASE {
            link.push_str("&relay=");
            link.push_str(&self.relay_http_base);
        }
        link.push_str(&self.document_fragment());
        Ok(link)
    }

    pub(super) fn open_owner_address(&self, room: &str) -> Result<(), String> {
        let address = self.address(&format!("room={room}&manage=1"))?;
        let history = web_sys::window()
            .ok_or("Browser window unavailable")?
            .history()
            .map_err(|error| format!("Cannot open the owner address: {error:?}"))?;
        history
            .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&address))
            .map_err(|error| format!("Cannot open the owner address: {error:?}"))
    }

    pub(super) fn invite_link(&self, role: &str) -> Result<String, String> {
        let session = self.collab.as_ref().ok_or("No room connected")?;
        if !session.phase.is_ready() {
            return Err("The board is connecting".into());
        }
        if session.commit_acks && session.initial_sync_pending {
            return Err("The relay is still saving the new room".into());
        }
        let token = match role {
            "viewer" => session
                .share
                .viewer
                .as_ref()
                .or(session.room.read_token.as_ref()),
            "editor" => session
                .share
                .editor
                .as_ref()
                .or(session.room.editor_token.as_ref())
                .or_else(|| {
                    (session.connection_peer.is_none() && !session.read_only)
                        .then_some(&session.room.token)
                }),
            "admin" => session.share.admin.as_ref(),
            _ => return Err("Choose viewer, editor or admin".into()),
        }
        .ok_or("Your role cannot share that link")?;
        self.address(&format!("room={}&token={token}", session.room.room_id))
    }

    pub(super) fn copy_invite(&mut self, role: &str) {
        let link = match self.invite_link(role) {
            Ok(link) => link,
            Err(error) => return self.fail(error),
        };
        let inbox = self.clipboard_result.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let result = storage::web::copy_to_clipboard(&link).await;
            match inbox.lock() {
                Ok(mut slot) => *slot = Some(result),
                Err(error) => log::error!("The clipboard result queue is unavailable: {error}"),
            }
        });
    }

    pub(super) fn find_pointer(&mut self, peer: &str) -> Result<(), String> {
        let point = self
            .collab
            .as_ref()
            .and_then(|session| {
                session
                    .remote_cursors
                    .iter()
                    .find(|cursor| cursor.peer == peer)
            })
            .map(|cursor| cursor.at)
            .ok_or("That person has no visible pointer")?;
        self.camera_tween = None;
        self.fitted = true;
        self.camera.origin = Point::new(
            point.x - self.last_viewport.width / (2. * self.camera.zoom),
            point.y - self.last_viewport.height / (2. * self.camera.zoom),
        );
        Ok(())
    }
}

impl CollabSession {
    pub(super) fn people_view(&self) -> Vec<e6_ui::PersonView> {
        if self.connection_peer.is_none() {
            return self
                .remote_cursors
                .iter()
                .map(|cursor| e6_ui::PersonView {
                    peer: cursor.peer.clone(),
                    name: cursor.name.clone(),
                    role: "",
                    has_pointer: true,
                })
                .collect();
        }
        self.people
            .iter()
            .filter(|person| self.connection_peer.as_deref() != Some(person.peer.as_str()))
            .map(|person| e6_ui::PersonView {
                peer: person.peer.clone(),
                name: person.name.clone(),
                role: person.role.label(),
                has_pointer: self
                    .remote_cursors
                    .iter()
                    .any(|cursor| cursor.peer == person.peer),
            })
            .collect()
    }

    pub(super) fn can_share_edit(&self) -> bool {
        self.share.editor.is_some()
            || self.room.editor_token.is_some()
            || (self.connection_peer.is_none() && !self.read_only)
    }

    pub(super) fn can_share_view(&self) -> bool {
        self.share.viewer.is_some() || self.room.read_token.is_some()
    }

    pub(super) fn send_profile(&self) -> Result<(), String> {
        if self.connection_peer.is_some()
            && self.phase.is_ready()
            && let Some(socket) = &self.transport
        {
            return socket.send(frame::wrap(
                frame::TAG_PROFILE,
                self.identity.name.as_bytes(),
            ));
        }
        Ok(())
    }

    pub(super) fn apply_welcome_people(&mut self, welcome: Welcome) -> Result<(), String> {
        self.role = welcome.role.unwrap_or(if welcome.read_only {
            RoomRole::Viewer
        } else {
            RoomRole::Editor
        });
        self.connection_peer = welcome.peer;
        self.share = welcome.share.unwrap_or_default();
        self.owner_name = welcome.owner_name;
        self.send_profile()
    }
}
