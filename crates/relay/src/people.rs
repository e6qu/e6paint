//! Connection identities and ephemeral room rosters.

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::{access::Role, room::PeerId};

pub(crate) type Roster = watch::Sender<Vec<Person>>;

#[derive(Clone, Serialize)]
pub(crate) struct Person {
    peer: String,
    name: String,
    color: String,
    role: &'static str,
}

pub(crate) struct Participant {
    roster: Roster,
    person: Person,
}

#[derive(Deserialize)]
struct Pointer {
    x: f32,
    y: f32,
    name: Option<String>,
}

pub(crate) fn valid_name(name: &str) -> Option<&str> {
    let name = name.trim();
    (!name.is_empty() && name.chars().count() <= 40 && !name.chars().any(char::is_control))
        .then_some(name)
}

impl Participant {
    pub(crate) fn join(roster: Roster, peer: &PeerId, role: Role, name: Option<String>) -> Self {
        let swatches = [
            "#6250dd", "#19746b", "#9d3b64", "#235dab", "#98551e", "#6a731b",
        ];
        let tint = peer.0.bytes().map(usize::from).sum::<usize>() % swatches.len();
        let person = Person {
            peer: peer.0.to_string(),
            name: name.unwrap_or_else(|| format!("Guest {}", &peer.0[..6])),
            color: swatches[tint].into(),
            role: role.wire(),
        };
        roster.send_modify(|list| list.push(person.clone()));
        Self { roster, person }
    }

    pub(crate) fn rename(&mut self, name: &str) -> Result<(), String> {
        let name = valid_name(name).ok_or("Use a display name of 1–40 characters")?;
        if self.person.name != name {
            self.person.name = name.into();
            self.roster.send_modify(|people| {
                if let Some(person) = people.iter_mut().find(|p| p.peer == self.person.peer) {
                    person.name.clone_from(&self.person.name);
                }
            });
        }
        Ok(())
    }

    pub(crate) fn pointer(&mut self, bytes: &[u8], legacy: bool) -> Result<Bytes, String> {
        if bytes.len() > 1024 {
            return Err("Pointer payload is too large".into());
        }
        let pointer: Pointer = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        if !pointer.x.is_finite() || !pointer.y.is_finite() {
            return Err("Pointer coordinates must be finite".into());
        }
        if legacy && let Some(name) = pointer.name.as_deref() {
            self.rename(name)?;
        }
        let payload = serde_json::to_vec(&serde_json::json!({
            "peer": self.person.peer, "name": self.person.name, "color": self.person.color,
            "x": pointer.x, "y": pointer.y,
        }))
        .map_err(|error| error.to_string())?;
        Ok(crate::wrap(crate::room::TAG_PRESENCE, &payload).into())
    }
}

impl Drop for Participant {
    fn drop(&mut self) {
        self.roster
            .send_modify(|people| people.retain(|person| person.peer != self.person.peer));
    }
}
