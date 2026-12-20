//! IndexedDB owns durable room drafts. The app supplies the room's write grant and receipt.

use std::{cell::RefCell, rc::Rc};

use e6_collab::outbox::{Records, can_leave};
use e6_doc::BoardDoc;
use js_sys::{Array, Promise, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_time::{Duration, Instant};

const RETRY_DELAY: Duration = Duration::from_secs(2);
const RECOVERY_WAIT: Duration = Duration::from_secs(5);

struct Restore {
    keys: Vec<String>,
    batches: Vec<Vec<u8>>,
    started: Instant,
    try_merge: bool,
}

#[wasm_bindgen(module = "/src/room_outbox.js")]
extern "C" {
    #[wasm_bindgen(js_name = readRoomOutbox)]
    fn read(room: &str) -> Promise;
    #[wasm_bindgen(js_name = appendRoomOutbox)]
    fn append(room: &str, id: &str, bytes: &[u8]) -> Promise;
    #[wasm_bindgen(js_name = pruneRoomOutbox)]
    fn prune(room: &str, ids: Array) -> Promise;
}

enum Completion {
    Read(Result<Vec<(String, Vec<u8>)>, String>),
    Append {
        key: String,
        revision: u64,
        initial: bool,
        result: Result<(), String>,
    },
    Prune(Vec<String>, Result<(), String>),
}

pub(crate) struct Outbox {
    room: String,
    done: Rc<RefCell<Option<Completion>>>,
    busy: bool,
    restored: bool,
    restore: Option<Restore>,
    staged: u64,
    staged_initial: bool,
    failed_write: Option<Instant>,
    failed_prune: Option<Instant>,
    pub(crate) recovery_failed: bool,
    pub(crate) records: Records,
}

impl Outbox {
    pub(crate) fn new(relay: &str, id: &str) -> Self {
        Self {
            room: serde_json::json!([relay, id]).to_string(),
            done: Rc::default(),
            busy: false,
            restored: false,
            restore: None,
            staged: 0,
            staged_initial: false,
            failed_write: None,
            failed_prune: None,
            recovery_failed: false,
            records: Records::default(),
        }
    }

    pub(crate) fn restored(&self) -> bool {
        self.restored
    }

    pub(crate) fn load(&mut self) {
        if self.restored || self.busy || self.restore.is_some() {
            return;
        }
        let promise = read(&self.room);
        self.run(async move { Completion::Read(wait(promise).await.and_then(decode)) });
    }

    pub(crate) fn poll(&mut self, write_granted: bool, doc: &BoardDoc) -> Result<(), String> {
        let reply = {
            let mut slot = self.done.borrow_mut();
            if !write_granted && matches!(*slot, Some(Completion::Read(_))) {
                return Ok(());
            }
            slot.take()
        };
        let Some(reply) = reply else {
            return self.try_restore(write_granted, doc);
        };
        self.busy = false;
        match reply {
            Completion::Read(Ok(rows)) => {
                let (keys, batches) = rows.into_iter().unzip();
                self.restore = Some(Restore {
                    keys,
                    batches,
                    started: Instant::now(),
                    try_merge: true,
                });
                self.try_restore(write_granted, doc)?;
            }
            Completion::Read(Err(error)) => return self.restore_failure(error),
            Completion::Append {
                key,
                revision,
                initial,
                result,
            } => {
                if let Err(error) = result {
                    self.failed_write = Some(Instant::now());
                    return Err(format!("Could not save room edits on this device: {error}"));
                }
                self.staged = revision;
                self.staged_initial |= initial;
                self.records.retain(key);
                self.failed_write = None;
            }
            Completion::Prune(keys, result) => {
                if let Err(error) = result {
                    self.failed_prune = Some(Instant::now());
                    return Err(format!(
                        "Could not clear confirmed local room edits: {error}"
                    ));
                }
                self.records.deleted(&keys);
                self.failed_prune = None;
            }
        }
        Ok(())
    }

    pub(crate) fn received_history(&mut self) {
        if let Some(restore) = self.restore.as_mut() {
            restore.try_merge = true;
        }
    }

    fn try_restore(&mut self, write_granted: bool, doc: &BoardDoc) -> Result<(), String> {
        let Some(restore) = self.restore.as_mut().filter(|_| write_granted) else {
            return Ok(());
        };
        if std::mem::take(&mut restore.try_merge) {
            match doc.restore_room_updates(&restore.batches) {
                Ok(true) => {
                    for key in std::mem::take(&mut restore.keys) {
                        self.records.retain(key);
                    }
                    self.restore = None;
                    self.restored = true;
                    return Ok(());
                }
                Ok(false) => log::info!("Local room edits are waiting for relay history"),
                Err(error) => return self.restore_failure(error),
            }
        }
        if restore.started.elapsed() >= RECOVERY_WAIT {
            return self
                .restore_failure("The relay did not supply the edits these changes depend on");
        }
        Ok(())
    }

    fn restore_failure(&mut self, error: impl std::fmt::Display) -> Result<(), String> {
        self.restore = None;
        self.restored = true;
        self.recovery_failed = true;
        Err(format!(
            "Could not restore edits saved on this device: {error}"
        ))
    }

    pub(crate) fn can_leave(&self, doc: &BoardDoc, confirmed: u64, initial: bool) -> bool {
        can_leave(
            doc.local_revision(),
            confirmed,
            self.staged,
            doc.has_pending_local_edits(),
            initial,
            self.staged_initial,
        )
    }

    pub(crate) fn ready_to_send(&self, doc: &BoardDoc, confirmed: u64, initial: bool) -> bool {
        self.restored
            && (!self.wants_append(doc, confirmed, initial)
                || (self.failed_write.is_some() && !self.busy))
    }

    fn wants_append(&self, doc: &BoardDoc, confirmed: u64, initial: bool) -> bool {
        (initial && !self.staged_initial) || doc.local_revision() > self.staged.max(confirmed)
    }

    pub(crate) fn save(
        &mut self,
        doc: &BoardDoc,
        peer: &str,
        confirmed: u64,
        initial: bool,
    ) -> Result<(), String> {
        if !self.restored || self.busy {
            return Ok(());
        }
        if self.wants_append(doc, confirmed, initial)
            && self
                .failed_write
                .is_none_or(|failed| failed.elapsed() >= RETRY_DELAY)
        {
            if let Err(error) =
                self.start_append(doc, peer, confirmed, initial && !self.staged_initial)
            {
                self.failed_write = Some(Instant::now());
                return Err(format!(
                    "Could not prepare room edits for local storage: {error}"
                ));
            }
            return Ok(());
        }
        if self
            .failed_prune
            .is_none_or(|failed| failed.elapsed() >= RETRY_DELAY)
        {
            let keys = self.records.ready_to_delete();
            if !keys.is_empty() {
                let ids = keys
                    .iter()
                    .map(|key| JsValue::from_str(key))
                    .collect::<Array>();
                let promise = prune(&self.room, ids);
                self.run(async move { Completion::Prune(keys, wait(promise).await.map(|_| ())) });
            }
        }
        Ok(())
    }

    fn start_append(
        &mut self,
        doc: &BoardDoc,
        peer: &str,
        confirmed: u64,
        initial: bool,
    ) -> Result<(), String> {
        let update = if initial {
            let batch = doc.full_updates().map_err(|error| error.to_string())?;
            Some((doc.local_revision(), batch))
        } else {
            doc.authored_updates_since(self.staged.max(confirmed))
                .map_err(|error| error.to_string())?
        };
        let Some((revision, bytes)) = update else {
            return Ok(());
        };
        let key = format!("{peer}:{revision:016x}");
        let promise = append(&self.room, &key, &bytes);
        self.run(async move {
            Completion::Append {
                key,
                revision,
                initial,
                result: wait(promise).await.map(|_| ()),
            }
        });
        Ok(())
    }

    fn run(&mut self, future: impl Future<Output = Completion> + 'static) {
        self.busy = true;
        let done = self.done.clone();
        spawn_local(async move {
            let result = future.await;
            *done.borrow_mut() = Some(result);
        });
    }
}

async fn wait(promise: Promise) -> Result<JsValue, String> {
    JsFuture::from(promise)
        .await
        .map_err(|error| format!("{error:?}"))
}

fn decode(value: JsValue) -> Result<Vec<(String, Vec<u8>)>, String> {
    if !Array::is_array(&value) {
        return Err("The browser returned invalid room edit records".into());
    }
    Array::from(&value)
        .iter()
        .map(|row| {
            let field = |key| {
                Reflect::get(&row, &JsValue::from_str(key)).map_err(|error| format!("{error:?}"))
            };
            let id = field("id")?
                .as_string()
                .ok_or("A room edit record has no ID")?;
            let data = field("data")?
                .dyn_into::<Uint8Array>()
                .map_err(|_| "A room edit record has invalid update data")?;
            Ok((id, data.to_vec()))
        })
        .collect()
}
