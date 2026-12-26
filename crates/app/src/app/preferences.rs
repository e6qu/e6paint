//! Personal drawing defaults and the theme live outside the replicated board. Only explicit
//! formatting changes teach the tools, never selection, transforms or undo.
use super::*;
use e6_scene::{Diagram, Typography};
use e6_ui::{DrawingDefaults, PenSettings};

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
export function prefersReducedMotion() { return reducedMotion.matches; }
"#)]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_name = prefersReducedMotion)]
    pub(super) fn prefers_reduced_motion() -> bool;
}

pub(super) fn validate(d: DrawingDefaults) -> Result<(), String> {
    if !(0.5..=1024.).contains(&d.eraser_width)
        || d.font_size.is_some_and(|s| !(1.0..=1024.).contains(&s))
        || [Some(d.pen), d.frame_stroke]
            .into_iter()
            .flatten()
            .any(|p| !(0.0..=1024.).contains(&p.width))
    {
        return Err("Invalid drawing size or stroke width".into());
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub(super) fn local() -> Result<web_sys::Storage, String> {
    web_sys::window()
        .ok_or("Missing browser window")?
        .local_storage()
        .map_err(|e| format!("Browser storage: {e:?}"))?
        .ok_or_else(|| "Browser storage unavailable".into())
}

#[cfg(target_arch = "wasm32")]
const KEY: &str = "e6paint.drawing.v1";

// Keep the original flat drawing keys readable across upgrades.
#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Preferences {
    #[serde(default)]
    dark: bool,
    #[serde(flatten)]
    drawing: DrawingDefaults,
}

fn load() -> Result<Option<Preferences>, String> {
    #[cfg(target_arch = "wasm32")]
    let bytes = local()?
        .get_item(KEY)
        .map_err(|e| format!("{e:?}"))?
        .map(String::into_bytes);
    #[cfg(not(target_arch = "wasm32"))]
    let bytes =
        storage::native::load(&storage::native::board_path().with_file_name("drawing.json"))?;
    bytes
        .map(|b| {
            let d: Preferences = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
            validate(d.drawing)?;
            Ok(d)
        })
        .transpose()
}

fn save(d: Preferences) -> Result<(), String> {
    let json = serde_json::to_string(&d).map_err(|e| e.to_string())?;
    #[cfg(target_arch = "wasm32")]
    return local()?.set_item(KEY, &json).map_err(|e| format!("{e:?}"));
    #[cfg(not(target_arch = "wasm32"))]
    storage::native::save_text(
        &storage::native::board_path().with_file_name("drawing.json"),
        &json,
    )
}

fn remember_fill(d: &mut DrawingDefaults, kind: ElementKind, color: u32) {
    match kind {
        ElementKind::Sticky => d.sticky = color,
        ElementKind::Rect | ElementKind::Ellipse => d.fill = color,
        ElementKind::Frame => d.frame = color,
        ElementKind::Comment => d.comment = color,
        ElementKind::Text => d.label_color = Some(color),
        _ => {}
    }
}

fn remember_stroke(d: &mut DrawingDefaults, kind: ElementKind, pen: PenSettings) {
    if kind == ElementKind::Frame {
        d.frame_stroke = Some(pen);
        return;
    }
    if matches!(kind, ElementKind::Rect | ElementKind::Ellipse) {
        d.borderless = pen.width == 0.;
    }
    // A borderless shape must never turn the freehand tool invisible.
    if pen.width > 0. {
        d.pen = pen;
    }
}

fn remember_diagram(d: &mut DrawingDefaults, old: Diagram, new: Diagram) {
    if old.pattern != new.pattern {
        d.pattern = new.pattern;
    }
    if old.fill_style != new.fill_style {
        d.fill_style = new.fill_style;
    }
    if old.tips != new.tips {
        d.tips = new.tips;
    }
    if old.route != new.route {
        d.route = new.route;
    }
    if old.label_position != new.label_position {
        d.label_position = new.label_position;
    }
    if old.label_color != new.label_color {
        d.label_color = new.label_color;
    }
}

impl BoardApi {
    pub(super) fn restore_defaults(&mut self) -> Result<(), String> {
        if let Some(d) = load()? {
            self.chrome.drawing = d.drawing;
            self.chrome.dark = d.dark;
            self.last_preferences = Some(d);
        }
        Ok(())
    }

    pub(super) fn persist_defaults(&mut self) -> Result<(), String> {
        if self.demo {
            return Ok(());
        }
        let prefs = Preferences {
            dark: self.chrome.dark,
            drawing: self.chrome.drawing,
        };
        if self.last_preferences != Some(prefs) {
            // Report storage failure once per change, not on every repaint.
            self.last_preferences = Some(prefs);
            save(prefs)?;
        }
        Ok(())
    }

    pub(super) fn toolbar_defaults(&self, command: HudCommand) -> Option<DrawingDefaults> {
        use HudCommand as H;
        if self.selection.is_empty()
            || !matches!(
                command,
                H::FontSize(_)
                    | H::Format(_)
                    | H::Panel(e6_ui::PanelAction::SetColor(_))
                    | H::Outline(_)
                    | H::FillColor(_)
                    | H::LineColor(_)
                    | H::Diagram(_)
            )
        {
            return None;
        }
        let mut d = self.chrome.drawing;
        match command {
            H::FontSize(n) => {
                d.font_size = Some(n);
                d.typography.auto_fit = false;
            }
            H::Format(change) => {
                let mut style = Diagram {
                    typography: d.typography,
                    label_color: d.label_color,
                    ..Default::default()
                };
                change.apply(&mut style);
                d.typography = style.typography;
                d.label_color = style.label_color;
            }
            _ => self.doc.with_elements(|es| {
                for e in es.iter().filter(|e| self.selection.contains(e.id)) {
                    match command {
                        H::LineColor(color) if e6_ui::accepts_outline(e.kind) => {
                            let mut pen = d.pen;
                            pen.color = color;
                            remember_stroke(&mut d, e.kind, pen);
                        }
                        H::FillColor(color) if e6_ui::accepts_fill(e.kind) => {
                            remember_fill(&mut d, e.kind, color)
                        }
                        H::Panel(e6_ui::PanelAction::SetColor(color)) => {
                            remember_fill(&mut d, e.kind, color)
                        }
                        H::Outline(mut p) => {
                            // A color change on an older shape shouldn't undo
                            // the width just chosen on a different one.
                            if e.kind != ElementKind::Frame && p.width > 0. {
                                if p.width == e.stroke_width && p.color != e.stroke_color {
                                    p.width = d.pen.width;
                                } else if p.color == e.stroke_color && p.width != e.stroke_width {
                                    p.color = d.pen.color;
                                }
                            }
                            remember_stroke(&mut d, e.kind, p);
                        }
                        H::Diagram(style) => remember_diagram(&mut d, e.diagram, style),
                        _ => {}
                    }
                }
            }),
        }
        Some(d)
    }

    pub(super) fn remember_style(
        &mut self,
        e: &Element,
        style: Diagram,
        fill: Option<u32>,
        stroke: Option<PenSettings>,
        font_size: Option<f32>,
        typography: Option<Typography>,
    ) {
        let d = &mut self.chrome.drawing;
        if let Some(color) = fill {
            remember_fill(d, e.kind, color);
        }
        if let Some(p) = stroke {
            remember_stroke(d, e.kind, p);
        }
        if let Some(n) = font_size {
            d.font_size = Some(n);
            d.typography.auto_fit = false;
        }
        if let Some(mut t) = typography {
            if e.kind != ElementKind::Sticky {
                t.auto_fit = d.typography.auto_fit;
            }
            d.typography = t;
        }
        remember_diagram(d, e.diagram, style);
    }

    pub(super) fn default_stroke(&self, kind: ElementKind) -> PenSettings {
        let d = self.chrome.drawing;
        match kind {
            ElementKind::Frame => d.frame_stroke.unwrap_or(PenSettings {
                color: 0xFF7C_7CE8,
                width: 2.,
            }),
            ElementKind::Rect | ElementKind::Ellipse if d.borderless => {
                PenSettings { width: 0., ..d.pen }
            }
            _ => d.pen,
        }
    }

    pub(super) fn apply_drawing_defaults(&self, spec: &mut ElementSpec) {
        let d = self.chrome.drawing;
        let style = &mut spec.diagram;
        style.typography = d.typography;
        style.typography.auto_fit &= spec.kind == ElementKind::Sticky;
        style.label_color = d.label_color;
        spec.font_size = d.font_size.unwrap_or(spec.font_size);
        match spec.kind {
            ElementKind::Rect | ElementKind::Ellipse => {
                style.fill_style = d.fill_style;
                style.pattern = d.pattern;
                if d.borderless {
                    spec.stroke_width = 0.;
                }
            }
            ElementKind::Comment => spec.color = d.comment,
            ElementKind::Frame => {
                spec.color = d.frame;
                let stroke = self.default_stroke(spec.kind);
                spec.stroke_color = stroke.color;
                spec.stroke_width = stroke.width;
            }
            ElementKind::Connector => {
                style.tips = d.tips;
                style.route = d.route;
                style.label_position = d.label_position;
                style.pattern = d.pattern;
            }
            ElementKind::Stroke => style.pattern = d.pattern,
            _ => {}
        }
    }
}
