//! Only the browser can ask its user to choose a physical display.
//! Commands never encode a destination in a document, shared URL or script.
use super::HudCommand;

#[cfg(target_arch = "wasm32")]
use super::{Camera, Element, Size, capture};

#[cfg(target_arch = "wasm32")]
pub(super) struct Frame {
    session: u32,
    viewport: Size,
    camera: Camera,
    dark: bool,
    shear: f32,
    caption: String,
    elements: Vec<Element>,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(js_namespace = e6Projection)]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(catch,js_name=choose)]
    fn choose(presenting: bool, dark: bool) -> Result<(), wasm_bindgen::JsValue>;
    #[wasm_bindgen::prelude::wasm_bindgen(catch)]
    fn stop() -> Result<(), wasm_bindgen::JsValue>;
    pub(super) fn ready(presenting: bool) -> u32;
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
                let session = ready(api.present.is_some());
                if session != 0 {
                    match api.painted_viewport(api.doc.elements()) {
                        Ok(elements) => api.project_frame(session, api.last_viewport, &elements),
                        Err(message) => failed(&message),
                    }
                }
            }
        });
        register_clock(callback.into_js_value());
    }
}

#[cfg(target_arch = "wasm32")]
impl super::BoardApi {
    pub(super) fn project_frame(&mut self, session: u32, viewport: Size, elements: &[Element]) {
        let caption = self
            .animation
            .as_ref()
            .and_then(|a| a.clip.caption(a.ms))
            .unwrap_or_default();
        let dark = self.chrome.dark;
        if self.projected_frame.as_ref().is_some_and(|last| {
            last.session == session
                && last.viewport == viewport
                && last.camera == self.camera
                && last.dark == dark
                && last.shear == self.shear
                && last.caption == caption
                && last.elements.as_slice() == elements
        }) {
            return;
        }
        let svg = capture::encode_display_images(std::borrow::Cow::Borrowed(elements)).and_then(
            |layers| {
                e6_render::skewed_viewport_svg(&layers, &self.camera, viewport, dark, self.shear)
            },
        );
        match svg {
            Ok(svg) => {
                publish(&svg, caption);
                self.projected_frame = Some(Frame {
                    session,
                    viewport,
                    camera: self.camera,
                    dark,
                    shear: self.shear,
                    caption: caption.to_owned(),
                    elements: elements.to_vec(),
                });
            }
            Err(message) => failed(&message),
        }
    }
}
