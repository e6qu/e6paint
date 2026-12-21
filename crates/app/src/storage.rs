//! Board persistence: CRDT snapshots into local-first storage (OPFS on web, the platform
//! cache dir on native) and JSON export. All filesystem/browser IO lives in this shell
//! module; the core never touches it.

pub(crate) mod recovery;

#[cfg(not(target_arch = "wasm32"))]
pub mod native {
    use std::{
        fs::File,
        io::{self, Write},
        path::{Path, PathBuf},
    };

    /// Board snapshots and exports share a directory. An explicit board
    /// directory isolates separate native sessions from the default board.
    pub fn board_path() -> PathBuf {
        if let Some(directory) = std::env::var_os("E6PAINT_BOARD_DIR") {
            return PathBuf::from(directory).join("board.e6p");
        }
        let mut path = dirs::cache_dir().unwrap_or_else(std::env::temp_dir);
        path.push("e6paint");
        path.push("board.e6p");
        path
    }

    /// Where JSON exports land (next to the snapshot).
    pub fn json_path() -> PathBuf {
        let mut path = board_path();
        path.set_extension("json");
        path
    }

    /// Where SVG exports land (next to the snapshot).
    pub fn svg_path() -> PathBuf {
        let mut path = board_path();
        path.set_extension("svg");
        path
    }

    pub fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
        replace_snapshot(path, |file| file.write_all(bytes)).map_err(|error| error.to_string())
    }

    fn replace_snapshot(
        path: &Path,
        write: impl FnOnce(&mut File) -> io::Result<()>,
    ) -> io::Result<()> {
        let directory = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(directory)?;
        let mut staging = tempfile::Builder::new()
            .prefix(".e6paint-snapshot-")
            .tempfile_in(directory)?;
        write(staging.as_file_mut())?;
        staging.as_file().sync_all()?;
        // Readers see the previous snapshot until the complete replacement is published.
        staging.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    /// `Ok(None)` when nothing has been saved yet (first run) — that is expected, not an
    /// error; every other read failure surfaces.
    pub fn load(path: &Path) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn save_text(path: &Path, text: &str) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        std::fs::write(path, text).map_err(|err| err.to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn temp_path(name: &str) -> PathBuf {
            let mut path = std::env::temp_dir();
            path.push(format!("e6paint-test-{}-{}", std::process::id(), name));
            path
        }

        #[test]
        fn save_load_round_trip_and_first_run_semantics() -> Result<(), Box<dyn std::error::Error>>
        {
            let path = temp_path("roundtrip.e6p");
            assert!(
                matches!(load(&path), Ok(None)),
                "unsaved path reads as first run"
            );
            save(&path, b"e6snapshot")?;
            assert_eq!(load(&path)?, Some(b"e6snapshot".to_vec()));
            std::fs::remove_file(&path)?;
            Ok(())
        }

        #[test]
        fn failed_staging_preserves_the_previous_snapshot() -> Result<(), Box<dyn std::error::Error>>
        {
            let directory = tempfile::tempdir()?;
            let path = directory.path().join("board.e6p");
            save(&path, b"previous snapshot")?;
            let result = replace_snapshot(&path, |file| {
                file.write_all(b"partial bytes")?;
                assert_eq!(std::fs::read(&path)?, b"previous snapshot");
                Err(io::Error::other("injected snapshot write error"))
            });
            assert!(result.is_err());
            assert_eq!(
                load(&path)?.as_deref(),
                Some(b"previous snapshot".as_slice())
            );
            assert_eq!(std::fs::read_dir(directory.path())?.count(), 1);
            save(&path, b"complete replacement")?;
            assert_eq!(
                load(&path)?.as_deref(),
                Some(b"complete replacement".as_slice())
            );
            Ok(())
        }

        #[test]
        fn save_creates_missing_directories() -> Result<(), Box<dyn std::error::Error>> {
            let path = temp_path("nested").join("deep").join("board.e6p");
            save(&path, b"x")?;
            assert_eq!(load(&path)?, Some(b"x".to_vec()));
            let mut ancestors = path.ancestors();
            ancestors.next();
            ancestors.next();
            std::fs::remove_dir_all(ancestors.next().ok_or("missing ancestor")?)?;
            Ok(())
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub mod web {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;
    use wasm_bindgen_futures::JsFuture;

    const BOARD_FILE: &str = "board.e6p";

    pub(crate) fn describe_js_error(what: &str, value: wasm_bindgen::JsValue) -> String {
        match value.dyn_ref::<js_sys::Error>() {
            Some(err) => format!("{what}: {} {}", err.name(), err.message()),
            None => format!("{what}: {value:?}"),
        }
    }

    async fn board_file_handle(
        copy: Option<&str>,
        create: bool,
    ) -> Result<Option<web_sys::FileSystemFileHandle>, String> {
        let window = web_sys::window().ok_or("no window")?;
        let storage = window.navigator().storage();
        let root = JsFuture::from(storage.get_directory())
            .await
            .map_err(|err| describe_js_error("OPFS get_directory", err))?;
        let root: web_sys::FileSystemDirectoryHandle = root
            .dyn_into()
            .map_err(|_| "OPFS get_directory did not yield a directory handle".to_string())?;
        let filename = copy.map_or_else(|| BOARD_FILE.to_owned(), |id| format!("draft-{id}.e6p"));
        let options = web_sys::FileSystemGetFileOptions::new();
        options.set_create(create);
        let handle =
            match JsFuture::from(root.get_file_handle_with_options(&filename, &options)).await {
                Ok(handle) => handle,
                Err(error)
                    if !create
                        && error
                            .dyn_ref::<web_sys::DomException>()
                            .is_some_and(|error| error.name() == "NotFoundError") =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(describe_js_error(&filename, error)),
            };
        handle
            .dyn_into()
            .map(Some)
            .map_err(|_| format!("{filename} did not yield a file handle"))
    }

    /// Autosave the CRDT snapshot into the origin-private filesystem.
    pub async fn save_snapshot(copy: Option<&str>, bytes: &[u8]) -> Result<(), String> {
        let handle = board_file_handle(copy, true)
            .await?
            .ok_or("The browser did not create the snapshot file")?;
        let writable = JsFuture::from(handle.create_writable())
            .await
            .map_err(|err| describe_js_error("create_writable", err))?;
        let writable: web_sys::FileSystemWritableFileStream = writable
            .dyn_into()
            .map_err(|_| "create_writable did not yield a writable stream".to_string())?;
        let write_promise = writable
            .write_with_u8_array(bytes)
            .map_err(|err| describe_js_error("write", err))?;
        JsFuture::from(write_promise)
            .await
            .map_err(|err| describe_js_error("write", err))?;
        JsFuture::from(writable.close())
            .await
            .map_err(|err| describe_js_error("close", err))?;
        Ok(())
    }

    /// Load the autosaved snapshot; `Ok(None)` when none exists yet (first run).
    pub async fn load_snapshot(copy: Option<&str>) -> Result<Option<Vec<u8>>, String> {
        let Some(handle) = board_file_handle(copy, false).await? else {
            return Ok(None);
        };
        let file = JsFuture::from(handle.get_file())
            .await
            .map_err(|err| describe_js_error("get_file", err))?;
        let file: web_sys::File = file
            .dyn_into()
            .map_err(|_| "get_file did not yield a File".to_string())?;
        let buffer = JsFuture::from(file.array_buffer())
            .await
            .map_err(|err| describe_js_error("array_buffer", err))?;
        let buffer: js_sys::ArrayBuffer = buffer
            .dyn_into()
            .map_err(|_| "array_buffer did not yield an ArrayBuffer".to_string())?;
        Ok(Some(js_sys::Uint8Array::new(&buffer).to_vec()))
    }

    /// Copy text to the clipboard (async under the hood; errors surfaced).
    pub async fn copy_to_clipboard(text: &str) -> Result<(), String> {
        let window = web_sys::window().ok_or("missing browser window")?;
        let clipboard = window.navigator().clipboard();
        if clipboard.is_undefined() {
            return Err("Clipboard unavailable in this browser context".into());
        }
        wasm_bindgen_futures::JsFuture::from(clipboard.write_text(text))
            .await
            .map_err(|err| describe_js_error("clipboard write", err))?;
        Ok(())
    }

    /// The dedicated PNG rasterization worker (built by the trunk pre-build
    /// hook into `worker/`). The reply handler downloads the finished PNG
    /// under the fixed export name, or surfaces worker errors loudly.
    pub fn png_worker() -> Result<web_sys::Worker, String> {
        let worker = web_sys::Worker::new("worker/render_worker_entry.js")
            .map_err(|err| describe_js_error("png worker", err))?;
        let on_message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(
            move |event: web_sys::MessageEvent| {
                let data: wasm_bindgen::JsValue = event.data();
                let field = |name: &str| {
                    js_sys::Reflect::get(&data, &js_sys::JsString::from(name).into())
                        .unwrap_or(wasm_bindgen::JsValue::UNDEFINED)
                };
                let error = field("error");
                if error.is_string() {
                    log::error!(
                        "png export failed in the raster worker: {}",
                        error.as_string().unwrap_or_default()
                    );
                    return;
                }
                match field("png").dyn_into::<js_sys::Uint8Array>() {
                    Ok(png) => {
                        let bytes = png.to_vec();
                        log::info!("png export: raster worker produced {} bytes", bytes.len());
                        if let Err(err) = download_bytes("e6paint-board.png", "image/png", &bytes) {
                            log::error!("PNG download failed: {err}");
                        }
                    }
                    Err(err) => log::error!("png export: unexpected reply {err:?}"),
                }
            },
        );
        worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        on_message.forget();
        let on_error =
            Closure::<dyn FnMut(web_sys::ErrorEvent)>::new(|event: web_sys::ErrorEvent| {
                log::error!(
                    "png raster worker failed: {} ({})",
                    event.message(),
                    event.filename()
                );
            });
        worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();
        Ok(worker)
    }

    /// Hand binary bytes to the user via the browser's download flow.
    pub fn download_bytes(filename: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
        let array = js_sys::Uint8Array::from(bytes);
        let parts = js_sys::Array::of1(&array.into());
        let bag = web_sys::BlobPropertyBag::new();
        bag.set_type(mime);
        let Some(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts.into(), &bag).ok()
        else {
            return Err("Blob build failed".to_string());
        };
        let Some(url) = web_sys::Url::create_object_url_with_blob(&blob).ok() else {
            return Err("object URL creation failed".to_string());
        };
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return Err("no document; download unavailable".to_string());
        };
        let Some(anchor) = document
            .create_element("a")
            .ok()
            .and_then(|element| element.dyn_into::<web_sys::HtmlAnchorElement>().ok())
        else {
            return Err("download anchor creation failed".to_string());
        };
        anchor.set_href(&url);
        anchor.set_download(filename);
        anchor.click();
        if let Err(err) = web_sys::Url::revoke_object_url(&url) {
            log::warn!("revoking the download URL failed: {err:?}");
        }
        Ok(())
    }

    /// Hand a text file to the user via the browser's download flow (delegates to
    /// [`download_bytes`] with a JSON mime type).
    pub fn download_text(filename: &str, text: &str) -> Result<(), String> {
        download_bytes(filename, "application/json", text.as_bytes())
    }
}
