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
export function registerClock(callback) { window.e6Projection?.setClock(callback); }
export function active() { return !!window.e6Projection?.active(); }
export function state() { return window.e6Projection?.state() ?? "unavailable"; }
"#)]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=registerClock)]
    fn register_clock(callback: wasm_bindgen::JsValue);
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

#[cfg(target_arch = "wasm32")]
impl super::E6App {
    /// Hidden documents can lose their entire requestAnimationFrame loop.
    /// The worker schedules only the existing playhead and pixel transport.
    pub fn install_projection_clock(runner: eframe::WebRunner) {
        use wasm_bindgen::closure::Closure;
        let callback = Closure::<dyn FnMut()>::new(move || {
            if let Some(mut app) = runner.app_mut::<Self>() {
                let app = &mut *app;
                if app.api.pending_capture.is_none() {
                    super::api::drain_browser(&mut app.api, &app.context);
                }
                let api = &mut app.api;
                if !active() || api.tutorial.as_ref().is_some_and(|t| t.open) {
                    return;
                }
                api.tick();
                if ready(api.present.is_some()) {
                    api.project_frame(api.viewport_svg());
                }
            }
        });
        register_clock(callback.into_js_value());
    }
}

#[cfg(target_arch = "wasm32")]
impl super::BoardApi {
    pub(super) fn project_frame(&self, svg: Result<String, String>) {
        let caption = self
            .animation
            .as_ref()
            .and_then(|a| a.clip.caption(a.ms))
            .unwrap_or_default();
        match svg {
            Ok(svg) => publish(&svg, caption),
            Err(message) => failed(&message),
        }
    }
}
