//! egui chrome (DESIGN D10): tool bar, HUD, and canvas overlays.
//!
//! Canvas text is drawn above the Vello scene in egui points. The overlay and canvas
//! input share the same pixel-aligned viewport as the GPU callback.

pub use e6_editor::Tool;
use e6_scene::{Camera, Element, ElementId, ElementKind};

mod canvas;
mod chrome;
mod icons;
pub use chrome::*;

pub use canvas::CanvasViewport;

/// Commands from library, layer and style controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    SetColor(u32),
    ToggleHidden(ElementId),
    Insert(LibraryEntry),
}

/// Reusable presets the library panel can stamp onto the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryEntry {
    Sticky,
    Card,
    Heading,
    Frame16x9,
    FlowTrio,
    Stamp(&'static str, u32),
}

/// Kind display names for the layers list.
pub fn kind_label(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::Rect => "Rect",
        ElementKind::Ellipse => "Ellipse",
        ElementKind::Stroke => "Stroke",
        ElementKind::Text => "Text",
        ElementKind::Sticky => "Sticky",
        ElementKind::Image => "Image",
        ElementKind::Frame => "Frame",
        ElementKind::Sector => "Sector",
        ElementKind::Connector => "Arrow",
        ElementKind::Comment => "Comment",
    }
}

/// The library content: preset stamps to insert. Returns the picked entry, if any.
pub fn draw_library_content(ui: &mut egui::Ui) -> Option<PanelAction> {
    let mut picked = None;
    const ENTRIES: [(LibraryEntry, &str); 5] = [
        (LibraryEntry::Sticky, "Sticky note"),
        (LibraryEntry::Card, "Card"),
        (LibraryEntry::Heading, "Heading"),
        (LibraryEntry::Frame16x9, "Frame 16:9"),
        (LibraryEntry::FlowTrio, "Flow (A -> B)"),
    ];
    for (entry, label) in ENTRIES {
        if ui.button(label).clicked() {
            picked = Some(PanelAction::Insert(entry));
        }
    }
    picked
}

/// What the status HUD shows.
#[derive(Debug, Clone, PartialEq)]
pub struct HudState {
    /// Board title, shown in the top bar.
    pub title: String,
    /// Camera zoom as screen pixels per world unit.
    pub zoom: f32,
    pub visible_elements: usize,
    pub total_elements: usize,
    pub selected_elements: usize,
    /// Exponential moving average of frame time, milliseconds.
    pub frame_ms: f32,
    /// Transient user-facing message (share/sync/export failures, join progress);
    /// shown until `notice_until`, then cleared. `None` shows the plain status.
    pub notice: Option<String>,
    pub notice_until: Option<web_time::Instant>,
}

/// Button availability in the action bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudAvailability {
    pub can_undo: bool,
    pub can_redo: bool,
    pub has_selection: bool,
    pub can_group: bool,
    pub any_selected_locked: bool,
    pub sketch: bool,
    /// True only when this client created the room (owns the read token) and can
    /// therefore hand out view-only links.
    pub can_share_view: bool,
    /// Present needs at least one frame on the board.
    pub can_present: bool,
    /// Dot grid visible on the canvas.
    pub show_grid: bool,
}

/// A command the user pressed in the action bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HudCommand {
    None,
    Tool(Tool),
    Panel(PanelAction),
    Code(CodeAction),
    Rename,
    ExitPresentation,
    Outline(PenSettings),
    Zoom(f32),
    ActualSize,
    Fit,
    Focus(ElementId),
    Delete,
    Duplicate,
    BeginPresentation(usize),
    ToggleGrid,
    Undo,
    Redo,
    Reset,
    /// Rotate the selection by the given delta (radians; negative = clockwise).
    Rotate(f32),
    ExportJson,
    BringToFront,
    SendToBack,
    Align(e6_editor::align::AlignMode),
    Group,
    Ungroup,
    ToggleLock,
    ToggleSketch,
    InsertImage,
    Present,
    ShareEdit,
    ShareView,
    ExportSvg,
    ExportPng,
}

/// One-line status summary. Shared by the HUD and tests so the wording has one home.
pub fn format_status(state: &HudState) -> String {
    format!(
        "zoom {:.0}% \u{b7} {}/{} visible \u{b7} {} selected \u{b7} {:.1} ms/frame",
        state.zoom * 100.0,
        state.visible_elements,
        state.total_elements,
        state.selected_elements,
        state.frame_ms
    )
}

/// Legacy number keys remain stable when tools move between menus.
const TOOLS: [(Tool, &str); 9] = [
    (Tool::Select, "Select"),
    (Tool::Pan, "Pan"),
    (Tool::Pen, "Pen"),
    (Tool::Rect, "Rect"),
    (Tool::Ellipse, "Ellipse"),
    (Tool::Connector, "Arrow"),
    (Tool::Text, "Text"),
    (Tool::Sticky, "Sticky"),
    (Tool::Frame, "Frame"),
];

/// The tool bound to a digit key (1–9), matching the tool bar's order.
pub fn tool_for_digit(digit: u8) -> Option<Tool> {
    if digit == 0 {
        return None;
    }
    TOOLS.get(usize::from(digit) - 1).map(|(tool, _)| *tool)
}

/// Stroke settings for the Pen tool, owned by the app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenSettings {
    pub width: f32,
    pub color: u32,
}

impl Default for PenSettings {
    fn default() -> Self {
        Self {
            width: 2.5,
            color: 0xFF1A_1A2E,
        }
    }
}

const PEN_WIDTHS: [(&str, f32); 3] = [("Thin", 1.5), ("Normal", 3.0), ("Thick", 6.0)];
/// Miro-style sticky palette.
const STICKY_COLORS: [u32; 6] = [
    0xFFF7_E97B, // yellow (default)
    0xFFFF_B3BA, // pink
    0xFFB3_DEDD, // mint
    0xFFB3_C7FF, // periwinkle
    0xFFFF_D99B, // peach
    0xFFD9_CCFF, // lavender
];
const PEN_COLORS: [u32; 6] = [
    0xFF1A_1A2E, // ink (dark)
    0xFFD6_4E2C, // orange-red
    0xFF2E_7D4E, // green
    0xFF2E_5E8E, // blue
    0xFF8E_44AD, // purple
    0xFFB8_862D, // ochre
];

/// Content of the floating inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerTab {
    Library,
    Shapes,
    Pen,
    Notes,
    Stickers,
    Comments,
    Tools,
    Help,
    Layers,
    Code,
}

/// Draws text payloads of text/sticky elements as an egui overlay over the canvas.
///
/// egui painter coordinates are in points while the camera works in physical pixels, so
/// both position and font size divide by `pixels_per_point`. Tiny text (< 4 px on screen)
/// is dropped — the first LOD tier, applied to text early.
pub fn draw_canvas_text(
    painter: &egui::Painter,
    camera: &Camera,
    elements: &[Element],
    viewport: CanvasViewport,
    editing: Option<ElementId>,
) {
    for element in elements {
        if element.hidden || element.text.is_empty() || editing == Some(element.id) {
            continue;
        }
        let scale = camera.zoom / viewport.pixels_per_point;
        let size = element.font_size * scale;
        if size < 4.0 {
            continue;
        }
        let rect = egui::Rect::from_two_pos(
            viewport.project(camera, element.bounds.min),
            viewport.project(camera, element.bounds.max),
        );
        if !rect
            .expand(rect.size().length() + size * 2.)
            .intersects(viewport.rect)
        {
            continue;
        }
        let centered = matches!(
            element.kind,
            ElementKind::Sticky | ElementKind::Comment | ElementKind::Rect | ElementKind::Ellipse
        );
        let color = match element.kind {
            ElementKind::Frame => egui::Color32::from_rgb(83, 87, 107),
            ElementKind::Text => rgb(element.color),
            _ => egui::Color32::from_rgb(35, 37, 58),
        };
        // Limit glyph raster dimensions at deep zoom. Scale the mesh, not the atlas.
        let font_size = size.min(128.0 / viewport.pixels_per_point);
        let factor = size / font_size;
        let mut job = egui::text::LayoutJob::simple(
            element.text.clone(),
            egui::FontId::proportional(font_size),
            color,
            if centered {
                (rect.width() * 0.92 / factor).max(1.0)
            } else {
                f32::INFINITY
            },
        );
        if centered {
            job.halign = egui::Align::Center;
        }
        let galley = painter.layout_job(job);
        let pos = if centered {
            rect.center() - egui::vec2(0., galley.size().y * factor * 0.5)
        } else if element.kind == ElementKind::Frame {
            rect.left_top() - egui::vec2(0., 6. * scale + galley.size().y * factor)
        } else {
            rect.left_top() + egui::vec2(6., 4.) * scale
        };
        let rotated =
            rect.center() + egui::emath::Rot2::from_angle(element.rotation) * (pos - rect.center());
        let mut shape =
            egui::epaint::TextShape::new(rotated, galley, color).with_angle(element.rotation);
        shape.transform(egui::emath::TSTransform::new(
            rotated.to_vec2() * (1. - factor),
            factor,
        ));
        painter.add(shape);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digit_hotkeys_follow_tool_bar_order() -> Result<(), Box<dyn std::error::Error>> {
        for (index, (tool, _)) in TOOLS.iter().enumerate() {
            let digit = u8::try_from(index + 1)?;
            assert_eq!(tool_for_digit(digit), Some(*tool), "digit {digit}");
        }
        assert_eq!(tool_for_digit(0), None);
        assert_eq!(tool_for_digit(10), None);
        Ok(())
    }

    #[test]
    fn status_line_mentions_zoom_visibility_selection_and_frametime() {
        let line = format_status(&HudState {
            title: "Untitled board".to_owned(),
            notice: None,
            notice_until: None,
            zoom: 1.5,
            visible_elements: 42,
            total_elements: 2500,
            selected_elements: 3,
            frame_ms: 4.2,
        });
        assert_eq!(
            line,
            "zoom 150% \u{b7} 42/2500 visible \u{b7} 3 selected \u{b7} 4.2 ms/frame"
        );
    }
}

/// State of the mol code panel (owned by the app so edits persist across frames).
#[derive(Debug, Clone, Default)]
pub struct CodePanelState {
    pub text: String,
    pub errors: Vec<String>,
}

/// Buttons pressed in the code panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeAction {
    None,
    Expand,
    ImportMermaid,
}

/// The mol code panel: source editor, Expand/Import buttons, located errors.
pub fn draw_code_content(ui: &mut egui::Ui, state: &mut CodePanelState) -> CodeAction {
    let mut action = CodeAction::None;
    egui::ScrollArea::vertical()
        .max_height(220.0)
        .show(ui, |editor| {
            editor.add(
                egui::TextEdit::multiline(&mut state.text)
                    .desired_width(200.0)
                    .hint_text("mol source…")
                    .font(egui::FontId::monospace(12.0)),
            );
        });
    ui.horizontal(|row| {
        if row.button("Expand").clicked() {
            action = CodeAction::Expand;
        }
        if row.button("Import Mermaid").clicked() {
            action = CodeAction::ImportMermaid;
        }
    });
    for error in &state.errors {
        ui.label(egui::RichText::new(error).color(egui::Color32::from_rgb(255, 128, 128)));
    }
    action
}
