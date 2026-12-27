//! Live hosts capture only the application's composited surface. Headless
//! clients use the same camera and board data with the CPU viewport renderer.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use image::ImageEncoder;
use serde_json::{Value, json};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenshotScope {
    Editor,
    Viewport,
}

impl BoardCommand {
    pub(crate) fn captures_editor(&self) -> bool {
        matches!(
            self,
            Self::Screenshot {
                scope: None | Some(ScreenshotScope::Editor)
            }
        )
    }
}

pub(super) struct Pending {
    ready: Instant,
    reply: Box<dyn FnOnce(Result<Value, String>) + Send>,
}

impl BoardApi {
    fn capture_metadata(&self, scope: ScreenshotScope) -> Value {
        json!({
            "scope": scope, "mimeType": "image/png",
            "width": self.last_viewport.width.round() as u32,
            "height": self.last_viewport.height.round() as u32,
            "world": self.camera.viewport_aabb(self.last_viewport),
            "rotation":self.angle.to_degrees(),"shear":self.shear, "zoom": self.camera.zoom, "pixels_per_point": self.pixels_per_point,
            "selection": self.selection.iter().collect::<Vec<_>>()
        })
    }

    pub(super) fn capture_viewport(&self) -> Result<Value, String> {
        let mut result = self.capture_metadata(ScreenshotScope::Viewport);
        let svg = self.viewport_svg()?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            result["base64"] =
                Value::String(STANDARD.encode(e6_render::rasterize_svg_png(&svg, 1)?));
        }
        #[cfg(target_arch = "wasm32")]
        {
            result["rasterizeSvg"] = Value::String(svg);
        }
        Ok(result)
    }

    pub(super) fn viewport_svg(&self) -> Result<String, String> {
        let elements = self.painted_viewport(self.doc.elements())?;
        let elements = encode_display_images(Cow::Owned(elements))?;
        e6_render::skewed_viewport_svg(
            &elements,
            &self.camera,
            self.last_viewport,
            self.chrome.dark,
            self.shear,
        )
    }

    pub(super) fn painted_viewport(
        &self,
        mut elements: Vec<Element>,
    ) -> Result<Vec<Element>, String> {
        self.filter_slide(&mut elements)?;
        self.turn_scene(&mut elements);
        if self.chrome.dark {
            e6_render::dark_palette(&mut elements);
        }
        match self.display_paint(&elements)? {
            Cow::Borrowed(_) => Ok(elements),
            Cow::Owned(painted) => Ok(painted),
        }
    }

    pub(super) fn export_painted(&self) -> Result<Vec<Element>, String> {
        self.paint_artwork(&self.doc.elements())
    }

    pub(super) fn paint_artwork(&self, elements: &[Element]) -> Result<Vec<Element>, String> {
        let display = self.fills.borrow_mut().export_layers(elements, 0, 384)?;
        Ok(encode_display_images(display)?.into_owned())
    }

    pub(crate) fn capture_editor(
        &mut self,
        ctx: &egui::Context,
        reply: impl FnOnce(Result<Value, String>) + Send + 'static,
    ) {
        #[cfg(target_arch = "wasm32")]
        if self.board_loading() {
            return reply(Err("Board is loading".into()));
        }
        // Areas measure themselves on their first frame, then fade in. Hold
        // subsequent remote edits until the requested frame has been submitted.
        self.pending_capture = Some(Pending {
            ready: Instant::now() + Duration::from_secs_f32(ctx.global_style().animation_time),
            reply: Box::new(reply),
        });
    }

    pub(super) fn submit_capture(&mut self, ctx: &egui::Context) {
        if (self.camera_tween.is_some() && self.auto_play.is_none())
            || self
                .pending_capture
                .as_ref()
                .is_none_or(|p| Instant::now() < p.ready)
        {
            return;
        }
        let Some(Pending { reply, .. }) = self.pending_capture.take() else {
            return;
        };
        let mut result = self.capture_metadata(ScreenshotScope::Editor);
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
            egui::ScreenshotCallback::new(move |image| {
                let [w, h] = image.resolution();
                result["width"] = json!(w);
                result["height"] = json!(h);
                let mut png = Vec::new();
                let rgba: Vec<u8> = image
                    .pixels()
                    .iter()
                    .flat_map(|p| p.to_srgba_unmultiplied())
                    .collect();
                let encoded = image::codecs::png::PngEncoder::new(&mut png).write_image(
                    &rgba,
                    w as u32,
                    h as u32,
                    image::ExtendedColorType::Rgba8,
                );
                reply(
                    encoded
                        .map(|()| {
                            result["base64"] = Value::String(STANDARD.encode(png));
                            result
                        })
                        .map_err(|e| format!("Screenshot encoding failed: {e}")),
                );
            }),
        ));
    }
}

pub(super) fn encode_display_images(
    mut elements: Cow<'_, [Element]>,
) -> Result<Cow<'_, [Element]>, String> {
    if elements.iter().any(|e| {
        e.image
            .as_ref()
            .is_some_and(|asset| asset.encoded.is_empty())
    }) {
        for e in elements.to_mut() {
            if let Some(asset) = &mut e.image
                && asset.encoded.is_empty()
            {
                let mut png = Vec::new();
                image::codecs::png::PngEncoder::new(&mut png)
                    .write_image(
                        &asset.rgba,
                        asset.width,
                        asset.height,
                        image::ExtendedColorType::Rgba8,
                    )
                    .map_err(|error| format!("Could not encode the painted image: {error}"))?;
                asset.encoded = Arc::new(png);
            }
        }
    }
    Ok(elements)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_capture_reports_when_the_active_slide_disappears() -> Result<(), String> {
        let mut app = BoardApi::empty();
        app.last_viewport = Size::new(800., 600.);
        let bounds = Aabb::from_min_size(Point::ZERO, Size::new(200., 100.));
        let frame = app
            .doc
            .insert_element(&ElementSpec::simple(ElementKind::Frame, bounds, 0))
            .map_err(api::error)?;
        app.present = Some(0);
        app.viewport_svg()?;
        app.doc.remove_element(frame).map_err(api::error)?;

        let result = app.viewport_svg();
        assert!(matches!(result, Err(error) if error == "The active slide is unavailable"));
        Ok(())
    }
}
