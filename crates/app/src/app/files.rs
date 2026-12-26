//! Portable board files and platform file pickers.

use super::*;

impl BoardApi {
    pub(super) fn refresh_workspace_code(&mut self) {
        let inspector = &mut self.chrome.workspace;
        if !inspector.needs_board() || self.doc.has_pending_local_edits() {
            return;
        }
        let revision = self.doc.source_revision();
        if inspector
            .board
            .as_ref()
            .is_some_and(|(v, _)| *v == revision)
        {
            return;
        }
        match self.doc.json_dump() {
            Ok(source) => {
                inspector.board = Some((revision, source));
                inspector.error = None;
            }
            Err(err) => {
                inspector.error = Some(err.to_string());
                inspector.board = None;
            }
        }
    }

    pub(super) fn apply_workspace_code(&mut self) {
        let inspector = &mut self.chrome.workspace;
        inspector.apply = false;
        let Some(source) = inspector.draft.take() else {
            return;
        };
        let result = if self.doc.has_pending_local_edits()
            || !inspector
                .board
                .as_ref()
                .is_some_and(|(v, _)| *v == self.doc.source_revision())
        {
            Err("Board changed. Copy your draft and reopen the current source.".into())
        } else if self.chrome.macros.recording || self.chrome.has_motion_drafts() {
            Err("Finish recording or editing the scene first.".into())
        } else {
            self.open_board_bytes(source.as_bytes())
        };
        if let Err(message) = result {
            self.chrome.workspace.draft = Some(source);
            self.chrome.workspace.error = Some(message);
        }
    }

    pub(super) fn open_board_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        if self.room_first || self.collab.is_some() || self.join_flow.is_some() {
            return Err("Open board files from a local board".into());
        }
        let json = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
        let mut doc = match json.iter().find(|byte| !byte.is_ascii_whitespace()) {
            Some(b'{' | b'[') => BoardDoc::from_json(json),
            _ => BoardDoc::from_snapshot(bytes),
        }
        .map_err(|error| format!("Could not open this board file. {error}"))?;
        if !doc.seeded() {
            doc.set_seeded().map_err(api::error)?;
            // Opening a board starts with an empty undo history, including for room exports.
            doc = BoardDoc::from_snapshot(&doc.snapshot().map_err(api::error)?)
                .map_err(api::error)?;
        }
        #[cfg(target_arch = "wasm32")]
        if self.demo {
            let id = links::keep_copy().map_err(|error| {
                format!("Could not create a local board for this file. {error:?}")
            })?;
            self.local_copy = Some(id);
            self.demo = false;
        }
        self.reset_recovery()?;
        self.replace_doc(doc);
        self.clipboard.clear();
        self.last_inserted = None;
        self.chrome.code = Default::default();
        #[cfg(target_arch = "wasm32")]
        if let Some(picker) = &self.image_picker {
            picker.discard();
        }
        self.notify("Board file opened");
        Ok(())
    }

    pub(super) fn save_board_file(&mut self) -> Result<(), String> {
        let title: String = self
            .doc
            .title()
            .chars()
            .map(|c| {
                if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let title = title.trim_matches([' ', '.']);
        let filename = format!(
            "{}.e6p",
            if title.is_empty() {
                "e6paint-board"
            } else {
                title
            }
        );
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("e6paint board", &["e6p"])
                .set_file_name(&filename)
                .save_file()
            else {
                return Ok(());
            };
            let bytes = self.doc.snapshot().map_err(api::error)?;
            storage::native::save(&path, &bytes).map_err(|error| {
                format!("Could not save board file at {}. {error}", path.display())
            })?;
            self.notify("Board file saved");
        }
        #[cfg(target_arch = "wasm32")]
        {
            let bytes = self.doc.snapshot().map_err(api::error)?;
            storage::web::download_bytes(&filename, "application/octet-stream", &bytes)
                .map_err(|error| format!("Could not download the board file. {error}"))?;
            self.notify("Board download started");
        }
        Ok(())
    }

    pub(super) fn pick_board_file(&mut self) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("E6Paint board files", &["e6p", "json"])
            .pick_file()
        {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}. {error}", path.display()))?;
            self.open_board_bytes(&bytes)?;
        }
        #[cfg(target_arch = "wasm32")]
        self.board_picker
            .as_ref()
            .ok_or("Board file picker unavailable")?
            .open();
        Ok(())
    }

    pub(super) fn pick_image_file(&mut self) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg"])
            .pick_file()
        {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}. {error}", path.display()))?;
            self.insert_image_bytes(bytes);
        }
        #[cfg(target_arch = "wasm32")]
        self.image_picker
            .as_ref()
            .ok_or("Image file picker unavailable")?
            .open();
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    use wasm_bindgen::{JsCast, closure::Closure, prelude::*};

    #[wasm_bindgen(inline_js = r#"
export function readPickedFile(file) {
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result);
        reader.onerror = () => reject(reader.error);
        reader.onabort = () => reject(new Error("File read cancelled"));
        reader.readAsArrayBuffer(file);
    });
}
"#)]
    extern "C" {
        #[wasm_bindgen(js_name = readPickedFile)]
        fn read_file(file: &web_sys::File) -> js_sys::Promise;
    }

    type ReadResult = Result<Vec<u8>, String>;

    pub(in crate::app) struct Picker {
        input: web_sys::HtmlInputElement,
        ready: Rc<RefCell<Option<ReadResult>>>,
        generation: Rc<Cell<u64>>,
        _change: Closure<dyn FnMut(web_sys::Event)>,
    }

    impl Picker {
        pub(in crate::app) fn new(
            id: &str,
            accept: &str,
            ctx: egui::Context,
        ) -> Result<Self, String> {
            let document = web_sys::window()
                .and_then(|window| window.document())
                .ok_or("Page unavailable")?;
            let input: web_sys::HtmlInputElement = document
                .create_element("input")
                .map_err(|error| format!("Could not create file input. {error:?}"))?
                .dyn_into()
                .map_err(|_| "Could not create a file input")?;
            input.set_id(id);
            input.set_type("file");
            input.set_accept(accept);
            input.set_hidden(true);
            let ready = Rc::new(RefCell::new(None));
            let generation = Rc::new(Cell::new(0u64));
            let change = {
                let ready = ready.clone();
                let generation = generation.clone();
                Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                    let Some(input) = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                    else {
                        *ready.borrow_mut() = Some(Err("File input unavailable".into()));
                        ctx.request_repaint();
                        return;
                    };
                    let file = input.files().and_then(|files| files.get(0));
                    input.set_value("");
                    let Some(file) = file else { return };
                    let ticket = generation.get().wrapping_add(1);
                    generation.set(ticket);
                    ready.borrow_mut().take();
                    let (ready, generation, ctx) = (ready.clone(), generation.clone(), ctx.clone());
                    wasm_bindgen_futures::spawn_local(async move {
                        let result = wasm_bindgen_futures::JsFuture::from(read_file(&file))
                            .await
                            .map(|data| js_sys::Uint8Array::new(&data).to_vec())
                            .map_err(|error| format!("Could not read {}. {error:?}", file.name()));
                        if generation.get() == ticket {
                            *ready.borrow_mut() = Some(result);
                            ctx.request_repaint();
                        }
                    });
                })
            };
            input.set_onchange(Some(change.as_ref().unchecked_ref()));
            document
                .body()
                .ok_or("Page body unavailable")?
                .append_child(&input)
                .map_err(|error| format!("Could not attach file input. {error:?}"))?;
            Ok(Self {
                input,
                ready,
                generation,
                _change: change,
            })
        }

        pub(in crate::app) fn open(&self) {
            self.input.click();
        }

        pub(in crate::app) fn take(&self) -> Option<ReadResult> {
            self.ready.borrow_mut().take()
        }

        pub(in crate::app) fn discard(&self) {
            self.generation.set(self.generation.get().wrapping_add(1));
            self.ready.borrow_mut().take();
        }
    }

    impl Drop for Picker {
        fn drop(&mut self) {
            self.input.set_onchange(None);
            self.input.remove();
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) use web::Picker;

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};

    #[test]
    fn open_board_requires_confirmation_and_preserves_live_work_on_error() -> Result<(), String> {
        let mut app = BoardApi::empty();
        app.doc.set_title("Working board").map_err(api::error)?;
        app.recovery = recovery::Gate::Protected;
        app.restore_error = Some("Damaged autosave".into());
        let other = BoardDoc::new();
        other.set_title("Imported board").map_err(api::error)?;
        let base64 = STANDARD.encode(other.snapshot().map_err(api::error)?);

        assert!(
            app.execute(BoardCommand::OpenBoard {
                base64: base64.clone(),
                confirm: false
            })
            .is_err()
        );
        assert!(
            app.execute(BoardCommand::OpenBoard {
                base64: STANDARD.encode(b"invalid"),
                confirm: true
            })
            .is_err()
        );
        assert_eq!(app.doc.title(), "Working board");
        assert_eq!(app.recovery, recovery::Gate::Protected);
        assert!(app.restore_error.is_some());
        app.execute(BoardCommand::OpenBoard {
            base64,
            confirm: true,
        })?;
        assert_eq!(app.doc.title(), "Imported board");
        assert_eq!(app.recovery, recovery::Gate::Ready);
        assert!(app.restore_error.is_none());
        assert!(app.doc.seeded());
        assert!(!app.doc.can_undo());
        assert!(app.dirty);
        other.set_title("Imported JSON").map_err(api::error)?;
        let json = other.json_dump().map_err(api::error)?;
        app.execute(BoardCommand::OpenBoard {
            base64: STANDARD.encode(format!("\u{feff} \n{json}")),
            confirm: true,
        })?;
        assert_eq!(app.doc.title(), "Imported JSON");
        assert!(app.open_board_bytes(b"{\"version\":99}").is_err());
        assert_eq!(app.doc.title(), "Imported JSON");
        Ok(())
    }
}
