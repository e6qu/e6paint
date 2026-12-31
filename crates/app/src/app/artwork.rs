//! Resolve board export scopes, then send the rendered artwork to its destination.

use super::{story::SlideScope, *};
use base64::{Engine, engine::general_purpose::STANDARD};
use e6_editor::catalog::story_key;
use e6_render::artwork::{embedded_html, scene_svg};
use e6_ui::ArtworkTarget;
use serde_json::{Value, json};
use std::collections::BTreeSet;

impl From<ArtworkTarget> for ExportScope {
    fn from(target: ArtworkTarget) -> Self {
        match target {
            ArtworkTarget::Board => Self::Board,
            ArtworkTarget::Selection => Self::Selection,
            ArtworkTarget::Scene(id) => Self::Scene { id: id.into() },
            ArtworkTarget::Presentation(id) => Self::Presentation { slide: id.into() },
        }
    }
}

pub(super) fn toolbar_export(command: HudCommand) -> Option<(ExportScope, ExportFormat)> {
    let format = match command {
        HudCommand::ExportJson => ExportFormat::Json,
        HudCommand::ExportSvg => ExportFormat::Svg,
        HudCommand::ExportPng => ExportFormat::Png,
        HudCommand::ExportArtwork(target, format) => return Some((target.into(), format)),
        _ => return None,
    };
    Some((ExportScope::Board, format))
}

struct Artwork {
    title: String,
    stem: &'static str,
    pages: Vec<String>,
}

impl Artwork {
    fn svg(&self) -> Result<&str, String> {
        match self.pages.as_slice() {
            [svg] => Ok(svg),
            _ => Err("This format requires one scene or selection".into()),
        }
    }
}

impl BoardApi {
    #[cfg(target_arch = "wasm32")]
    pub(super) fn finish_artwork_downloads(&mut self) {
        let results = std::mem::take(&mut *self.artwork_notifications.borrow_mut());
        for result in results {
            match result {
                Ok(()) => self.notify("Artwork download started"),
                Err(message) => self.fail(message),
            }
        }
    }

    fn export_frame(&self, id: ElementId) -> Result<Element, String> {
        let frame = self.element(id)?;
        if frame.kind != ElementKind::Frame || frame.hidden {
            return Err("Choose a visible scene frame to export".into());
        }
        Ok(frame)
    }

    fn scene_artwork(
        &self,
        frame: &Element,
        frames: &[Element],
        elements: &[Element],
    ) -> Result<String, String> {
        let scope = SlideScope::new(frame, frames);
        let members: Vec<_> = elements
            .iter()
            .filter(|e| scope.contains(e, e.has_shape_fill()))
            .cloned()
            .collect();
        scene_svg(&self.paint_artwork(&members)?, &frame.text, frame.bounds)
    }

    fn selection_artwork(&self, ids: BTreeSet<ElementId>, title: &str) -> Result<String, String> {
        let elements = self.doc.elements();
        if elements.iter().filter(|e| ids.contains(&e.id)).count() != ids.len() {
            return Err("An export target is no longer on the board".into());
        }
        let members: Vec<_> = elements
            .into_iter()
            .filter(|e| e.visible_on_canvas() && ids.contains(&e.id))
            .collect();
        if members.is_empty() {
            return Err("Select visible artwork to export".into());
        }
        e6_render::export_svg(&self.paint_artwork(&members)?, title)
    }

    fn artwork(&self, scope: ExportScope, format: ExportFormat) -> Result<Artwork, String> {
        if let ExportFormat::Gif(options) = format {
            let ExportScope::Scene { id } = scope else {
                return Err("Choose an animated scene for GIF export".into());
            };
            let frame = self.export_frame(id.resolve(self)?)?;
            let clip = if let Some(active) =
                self.animation.as_ref().filter(|a| a.clip.frame == frame.id)
            {
                active.clip.clone()
            } else {
                self.validate_script(Some(frame.id), &frame.script)?
            };
            if clip.frame != frame.id {
                return Err("Animation belongs to a different scene".into());
            }
            let mut view = BoardApi::empty();
            view.doc = BoardDoc::from_snapshot(&self.doc.snapshot().map_err(api::error)?)
                .map_err(api::error)?;
            view.inline_stage = true;
            view.last_viewport = frame.bounds.size();
            view.start_animation(clip, &frame.script, Some(0))?;
            options.validate(
                view.animation
                    .as_ref()
                    .ok_or("Missing animation")?
                    .duration(),
            )?;
            let count = options.duration_ms.div_ceil(options.interval_ms);
            let height = (options.width as f32 * view.last_viewport.height
                / view.last_viewport.width)
                .round()
                .max(1.);
            if height > 2048. || height * (options.width * count) as f32 > 120_000_000. {
                return Err("Reduce GIF dimensions or frame count".into());
            }
            let mut pages = Vec::new();
            let mut bytes = 0;
            for i in 0..count {
                view.control_animation(Some(options.start_ms + i * options.interval_ms), false)?;
                let page = view.viewport_svg()?;
                bytes += page.len();
                if bytes > 48 * 1024 * 1024 {
                    return Err(
                        "GIF source exceeds 48 MiB. Shorten duration or increase interval.".into(),
                    );
                }
                pages.push(page);
            }
            return Ok(Artwork {
                title: frame.text,
                stem: "e6paint-animation",
                pages,
            });
        }
        let presentation = matches!(scope, ExportScope::Presentation { .. });
        if (presentation && !matches!(format, ExportFormat::Pdf | ExportFormat::PngZip))
            || (!presentation && format == ExportFormat::PngZip)
        {
            return Err(
                "Use PDF or PNG ZIP for a presentation and SVG, PNG or PDF for single artwork"
                    .into(),
            );
        }
        if format == ExportFormat::Html && !matches!(scope, ExportScope::Scene { .. }) {
            return Err("Choose a scene frame for embedded HTML".into());
        }
        let mut title = self.doc.title();
        let (stem, pages) = match scope {
            ExportScope::Board => (
                "e6paint-board",
                vec![e6_render::export_svg(&self.export_painted()?, &title)?],
            ),
            ExportScope::Selection => (
                "e6paint-selection",
                vec![self.selection_artwork(self.selection.iter().collect(), &title)?],
            ),
            ExportScope::Elements { ids } => {
                let ids = ids
                    .into_iter()
                    .map(|target| target.resolve(self))
                    .collect::<Result<_, _>>()?;
                (
                    "e6paint-selection",
                    vec![self.selection_artwork(ids, &title)?],
                )
            }
            ExportScope::Group { member } => {
                let id = member.resolve(self)?;
                if self.element(id)?.group.is_none() {
                    return Err("Choose a member of a group to export".into());
                }
                let ids = self.doc.group_members(id).into_iter().collect();
                ("e6paint-group", vec![self.selection_artwork(ids, &title)?])
            }
            ExportScope::Scene { id } => {
                let frame = self.export_frame(id.resolve(self)?)?;
                if !frame.text.trim().is_empty() {
                    title = frame.text.clone();
                }
                let frames = self.frames_in_deck(story_key(&frame).as_deref());
                let elements = self.doc.elements();
                (
                    "e6paint-scene",
                    vec![self.scene_artwork(&frame, &frames, &elements)?],
                )
            }
            ExportScope::Presentation { slide } => {
                let frame = self.element(slide.resolve(self)?)?;
                if frame.kind != ElementKind::Frame {
                    return Err("Choose a slide in the presentation to export".into());
                }
                let key = story_key(&frame).ok_or("The scene is not part of a presentation")?;
                let frames = self.frames_in_deck(Some(&key));
                if frames.is_empty() {
                    return Err("The presentation has no visible slides".into());
                }
                let elements = self.doc.elements();
                let pages = frames
                    .iter()
                    .map(|frame| self.scene_artwork(frame, &frames, &elements))
                    .collect::<Result<Vec<_>, _>>()?;
                ("e6paint-slides", pages)
            }
        };
        Ok(Artwork { title, stem, pages })
    }

    pub(super) fn export_result(
        &self,
        scope: ExportScope,
        format: ExportFormat,
    ) -> Result<Value, String> {
        if matches!(format, ExportFormat::Json | ExportFormat::Snapshot) {
            if !matches!(scope, ExportScope::Board) {
                return Err("JSON and .e6p snapshots export the whole board".into());
            }
            return if format == ExportFormat::Json {
                serde_json::from_str(&self.doc.json_dump().map_err(api::error)?)
                    .map_err(|error| error.to_string())
            } else {
                Ok(json!({"base64": STANDARD.encode(self.doc.snapshot().map_err(api::error)?)}))
            };
        }
        let artwork = self.artwork(scope, format)?;
        match format {
            ExportFormat::Svg => Ok(json!({"svg": artwork.svg()?})),
            ExportFormat::Html => {
                Ok(json!({"html": embedded_html(artwork.svg()?, &artwork.title)}))
            }
            _ => {
                let (_, mime, kind) = binary_format(format)?;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let bytes = binary_artwork(&artwork, format)?;
                    let _ = kind;
                    Ok(json!({"base64": STANDARD.encode(bytes), "mimeType": mime}))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    Ok(json!({
                        "rasterizeArtwork": {"format":kind,"pages":artwork.pages,"scale":2,"options":format},
                        "mimeType": mime
                    }))
                }
            }
        }
    }

    pub(super) fn download_artwork(
        &mut self,
        scope: ExportScope,
        format: ExportFormat,
    ) -> Result<(), String> {
        if format == ExportFormat::Json {
            if !matches!(scope, ExportScope::Board) {
                return Err("JSON exports the whole board".into());
            }
            return self.download_artwork_text(
                "e6paint-board",
                "json",
                "application/json",
                self.doc.json_dump().map_err(api::error)?,
            );
        }
        let artwork = self.artwork(scope, format)?;
        match format {
            ExportFormat::Svg => {
                return self.download_artwork_text(
                    artwork.stem,
                    "svg",
                    "image/svg+xml",
                    artwork.svg()?.to_owned(),
                );
            }
            ExportFormat::Html => {
                return self.download_artwork_text(
                    artwork.stem,
                    "html",
                    "text/html;charset=utf-8",
                    embedded_html(artwork.svg()?, &artwork.title),
                );
            }
            _ => {}
        }
        let (ext, mime, kind) = binary_format(format)?;
        let filename = format!("{}.{ext}", artwork.stem);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (mime, kind);
            self.save_artwork_file(&filename, ext, || binary_artwork(&artwork, format))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let job =
                json!({"format":kind,"pages":artwork.pages,"scale":2,"options":format}).to_string();
            let notifications = self.artwork_notifications.clone();
            let promise = api::renderArtwork(&job);
            wasm_bindgen_futures::spawn_local(async move {
                let result = wasm_bindgen_futures::JsFuture::from(promise)
                    .await
                    .map_err(|error| storage::web::describe_js_error("Artwork export", error))
                    .and_then(|bytes| {
                        storage::web::download_bytes(
                            &filename,
                            mime,
                            &js_sys::Uint8Array::new(&bytes).to_vec(),
                        )
                    });
                notifications.borrow_mut().push(result);
                api::wakeArtwork();
            });
            Ok(())
        }
    }

    fn download_artwork_text(
        &mut self,
        stem: &str,
        extension: &str,
        mime: &str,
        text: String,
    ) -> Result<(), String> {
        let filename = format!("{stem}.{extension}");
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = mime;
            self.save_artwork_file(&filename, extension, || Ok(text.into_bytes()))
        }
        #[cfg(target_arch = "wasm32")]
        {
            storage::web::download_bytes(&filename, mime, text.as_bytes())?;
            self.notify("Artwork download started");
            Ok(())
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_artwork_file(
        &mut self,
        filename: &str,
        extension: &str,
        render: impl FnOnce() -> Result<Vec<u8>, String>,
    ) -> Result<(), String> {
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Export artwork")
            .add_filter(extension, &[extension])
            .set_file_name(filename)
            .save_file()
        else {
            return Ok(());
        };
        if path.extension().is_none_or(std::ffi::OsStr::is_empty) {
            path.set_extension(extension);
        }
        storage::native::save(&path, &render()?)
            .map_err(|error| format!("Could not save artwork at {}. {error}", path.display()))?;
        log::info!("Artwork exported to {}", path.display());
        self.notify(format!(
            "Exported {}",
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
        ));
        Ok(())
    }
}

fn binary_format(
    format: ExportFormat,
) -> Result<(&'static str, &'static str, &'static str), String> {
    match format {
        ExportFormat::Gif(_) => Ok(("gif", "image/gif", "gif")),
        ExportFormat::Png => Ok(("png", "image/png", "png")),
        ExportFormat::Pdf => Ok(("pdf", "application/pdf", "pdf")),
        ExportFormat::PngZip => Ok(("zip", "application/zip", "png_zip")),
        _ => Err("This format is not a binary artwork export".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn binary_artwork(artwork: &Artwork, format: ExportFormat) -> Result<Vec<u8>, String> {
    match format {
        ExportFormat::Gif(g) => e6_render::animated_gif::encode(
            &artwork.pages,
            g.width,
            g.duration_ms,
            g.interval_ms,
            g.repeat,
        ),
        ExportFormat::Png => e6_render::rasterize_svg_png(artwork.svg()?, 2),
        ExportFormat::Pdf => e6_render::artwork::pages_pdf(&artwork.pages, 2),
        ExportFormat::PngZip => e6_render::artwork::slides_zip(&artwork.pages, 2),
        _ => Err("This format is not a binary artwork export".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gif_export_keeps_live_playhead_and_rejects_overrun() -> Result<(), String> {
        let mut board = BoardApi::empty();
        let bounds = Aabb::from_min_size(Point::new(0., 0.), Size::new(320., 180.));
        let id = board
            .doc
            .insert_element(&ElementSpec::simple(ElementKind::Frame, bounds, 0))
            .map_err(api::error)?;
        let source = format!("frame {}\ncamera\nat ms=0\nat ms=500 scale=2", id.raw());
        board.start_animation(board.validate_script(None, &source)?, &source, Some(300))?;
        let options = e6_ui::GifSettings {
            width: 160,
            start_ms: 50,
            duration_ms: 300,
            interval_ms: 100,
            repeat: false,
        };
        let export = |settings| {
            board.export_result(
                ExportScope::Scene { id: id.into() },
                ExportFormat::Gif(settings),
            )
        };
        let data = export(options)?;
        let bytes = STANDARD
            .decode(data["base64"].as_str().ok_or("Missing GIF")?)
            .map_err(|e| e.to_string())?;
        assert_eq!(&bytes[..10], b"GIF89a\xa0\x00\x5a\x00");
        assert!(
            export(e6_ui::GifSettings {
                start_ms: 250,
                ..options
            })
            .is_err()
        );
        assert_eq!(board.animation.as_ref().map(|a| a.ms), Some(300));
        Ok(())
    }

    #[test]
    fn artwork_scopes_expand_groups_and_crop_scenes_without_other_content() -> Result<(), String> {
        let mut board = BoardApi::empty();
        let at = |x, w| Aabb::from_min_size(Point::new(x, 0.), Size::new(w, 60.));
        let frame = board
            .doc
            .insert_element(
                &ElementSpec::simple(ElementKind::Frame, at(0., 320.), 0)
                    .with_text("<Overview>".into(), 14.),
            )
            .map_err(api::error)?;
        let shape = |x, label: &str| {
            board
                .doc
                .insert_element(
                    &ElementSpec::simple(ElementKind::Rect, at(x, 120.), 0xffe6ffac)
                        .with_text(label.into(), 12.),
                )
                .map_err(api::error)
        };
        let first = shape(10., "first")?;
        let sibling = shape(160., "sibling")?;
        shape(450., "other scene")?;
        board.doc.group(&[first, sibling]).map_err(api::error)?;
        board.selection.set([first]);
        let selection = board.export_result(ExportScope::Selection, ExportFormat::Svg)?;
        let svg = selection["svg"].as_str().ok_or("Missing SVG")?;
        assert!(svg.contains("first") && !svg.contains("sibling"));
        let toolbar = board.execute(BoardCommand::Toolbar {
            command: HudCommand::ExportArtwork(ArtworkTarget::Selection, ExportFormat::Svg),
        })?;
        assert_eq!(toolbar, selection);
        let group = board.export_result(
            ExportScope::Group {
                member: first.into(),
            },
            ExportFormat::Svg,
        )?;
        let svg = group["svg"].as_str().ok_or("Missing group SVG")?;
        assert!(svg.contains("first") && svg.contains("sibling"));
        assert!(!svg.contains("other scene"));

        let scene =
            board.export_result(ExportScope::Scene { id: frame.into() }, ExportFormat::Html)?;
        let html = scene["html"].as_str().ok_or("Missing HTML")?;
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("&lt;Overview&gt;"));
        assert!(html.contains(r#"viewBox="0 0 320 60""#));
        assert!(!html.contains("<script") && !html.contains("other scene"));
        Ok(())
    }
}
