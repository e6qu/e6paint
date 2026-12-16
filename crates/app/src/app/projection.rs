//! Only the browser can ask its user to choose a physical display.
//! Commands never encode a destination in a document, shared URL or script.
use super::HudCommand;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(js_namespace = e6Projection)]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(catch,js_name=choose)]
    fn choose(presenting: bool, dark: bool) -> Result<(), wasm_bindgen::JsValue>;
    #[wasm_bindgen::prelude::wasm_bindgen(catch)]
    fn stop() -> Result<(), wasm_bindgen::JsValue>;
    pub(super) fn ready(presenting: bool) -> bool;
    pub(super) fn publish(svg: &str, caption: &str);
    pub(super) fn failed(error: &str);
}

// Startup and API reads must still work if the optional picker script
// could not load. The command boundary reports the missing controller.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function active() { return !!window.e6Projection?.active(); }
export function state() { return window.e6Projection?.state() ?? "unavailable"; }
"#)]
extern "C" {
    pub(super) fn active() -> bool;
    pub(super) fn state() -> String;
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn state() -> &'static str {
    "unavailable"
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn command(_: HudCommand, _: bool, _: bool) -> Result<(), String> {
    Err("Projection needs a live e6paint browser tab".into())
}

#[cfg(target_arch = "wasm32")]
pub(super) fn command(command: HudCommand, presenting: bool, dark: bool) -> Result<(), String> {
    if state() == "unavailable" {
        return Err("The display picker failed to load. Reload the website to try again.".into());
    }
    if command == HudCommand::StopProjection {
        stop()
    } else {
        choose(presenting, dark)
    }
    .map_err(|error| format!("Cannot control the display: {error:?}"))
}
