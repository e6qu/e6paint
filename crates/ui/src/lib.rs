//! egui chrome (DESIGN D10): tool bar, HUD, and canvas overlays.
//! Emoji previews share tightly fitted vector outlines with canvas objects.
//! Pen controls offer cubic and smooth paths. The stroke editor previews layered alpha effects.
//! Web and preview contours bevel acute joins after projection.
//! Canvas tabs track scene identity across edits. Console tabs own separate transcripts.
//! The read-only Actions log filters display and copying separately from recording and REPL tabs.
//! Source inspection opens the existing scene and shader editors.
//! The alignment palette separates center spacing from equal edge gaps.
//! Arrange opens rotation controls. Closing the dial preserves selection.
//! The selection toolbar exposes path splitting and independent color and alpha controls.
//! The Work area creates managed boards and diagrams. Macros expose editable commands.
//!
//! Canvas text is drawn above the native Vello or web mesh scene in egui points. The overlay and canvas
//! input share the same pixel-aligned viewport as the scene. The selection strip
//! and compact type menu dispatch the same alignment changes. Theme and stroke
//! preferences are local to the editor. The tutorial, timeline and playback
//! source views share one syntax highlighter and egui's scale-aware font cache.
//! The work area opens the deck, motion and paint editors from a board-wide list.
//! Shader lessons present rendered examples, a code walkthrough and live pixel values.
//! AI clients, Help and board tour steps expose stable guide paths for browser navigation.
//! The selection toolbar exposes Boolean operations and a preview of row and column layout.

pub use e6_editor::Tool;
use e6_scene::{Camera, Element, ElementId, ElementKind};

mod canvas;
#[cfg(any(test, target_arch = "wasm32"))]
mod web_renderer;
#[cfg(any(test, target_arch = "wasm32"))]
pub use web_renderer::{WebRenderer, WebStyle};
mod chrome;
mod contour;
mod decks;
mod diagram;
pub mod emoji;
mod gallery;
mod grid;
pub mod macros;
pub mod projects;
pub use gallery::{inset_in, scene_inset};
mod ai;
mod fill;
mod floating;
mod icons;
mod motion;
mod nature;
mod playback_code;
mod source;
mod syntax;
pub use source::{Attachment, SourceView};
mod scenes;
mod tabs;
pub use tabs::{Change as TabChange, MotionDraft, Tabs};
mod workspace;
pub use workspace::{Page as WorkspacePage, ShapeSource, WindowName, WindowState, WorkspaceAction};
mod work;
pub use work::WorkAction;
mod timeline;
pub mod tutorial;
pub use chrome::*;
pub use diagram::{Pins, Shortcut};
pub use fill::{FillEditor, presentation_fills};
pub use playback_code::{PlaybackCode, PlaybackCodeView};
pub use timeline::animation_controls;
pub use tutorial::{Drawing, LessonAction, LessonView, TutorialCategory, Workshop, tutorial_hub};

pub use canvas::CanvasViewport;

/// Commands from library, layer and style controls.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    SetColor(u32),
    ToggleHidden(ElementId),
    ToggleLock(ElementId),
    Insert(LibraryEntry),
}

/// Reusable presets the library panel can stamp onto the board.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryEntry {
    Sticky,
    Card,
    Heading,
    Frame16x9,
    FlowTrio,
    Diagram(e6_editor::templates::Template),
    Stamp(char, u32),
    Emoji(char),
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

pub fn layer_name(e: &Element) -> String {
    if e.text.is_empty() {
        kind_label(e.kind).to_owned()
    } else {
        e.text.replace('\n', " ")
    }
}

/// The library content: preset stamps to insert. Returns the picked entry, if any.
pub fn draw_library_content(ui: &mut egui::Ui) -> Option<PanelAction> {
    let mut picked = None;
    ui.strong("Diagrams");
    if let Some(template) = diagram::starters(ui) {
        picked = Some(PanelAction::Insert(LibraryEntry::Diagram(template)));
    }
    ui.separator();
    ui.strong("Objects");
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
    /// The current connection can distribute viewer links.
    pub can_share_view: bool,
    /// Present needs at least one frame on the board.
    pub can_present: bool,
    /// Dot grid visible on the canvas.
    pub show_grid: bool,
}

/// A single formatting change, safe across differently styled selections.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextChange {
    Bold(bool),
    Italic(bool),
    Underline(bool),
    Strike(bool),
    Align(e6_scene::TextAlign),
    Family(e6_scene::Family),
    AutoFit(bool),
    Color(Option<u32>),
}
impl TextChange {
    pub fn apply(self, d: &mut e6_scene::Diagram) {
        let t = &mut d.typography;
        match self {
            Self::Bold(b) => t.bold = b,
            Self::Italic(b) => t.italic = b,
            Self::Underline(b) => t.underline = b,
            Self::Strike(b) => t.strike = b,
            Self::Align(a) => t.align = a,
            Self::Family(f) => t.family = f,
            Self::AutoFit(b) => t.auto_fit = b,
            Self::Color(c) => d.label_color = c,
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Json,
    Svg,
    Png,
    Snapshot,
    Pdf,
    Html,
    PngZip,
    Gif(GifSettings),
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GifSettings {
    pub width: u32,
    pub start_ms: u32,
    pub duration_ms: u32,
    pub interval_ms: u32,
    pub repeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArtworkTarget {
    Board,
    Selection,
    Scene(ElementId),
    Presentation(ElementId),
}

pub fn accepts_fill(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::Rect
            | ElementKind::Ellipse
            | ElementKind::Frame
            | ElementKind::Sticky
            | ElementKind::Comment
    )
}

pub fn accepts_outline(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::Rect
            | ElementKind::Ellipse
            | ElementKind::Frame
            | ElementKind::Stroke
            | ElementKind::Connector
    )
}

/// A command the user pressed in the action bar.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq)]
pub enum HudCommand {
    None,
    Tutorial,
    Ai,
    ShowSlideCode,
    ViewSource(Option<ElementId>),
    WorkspaceSource,
    EditSlide,
    EditSlideCode,
    KeepDemoCopy,
    EditFill(ElementId),
    EditLinePaint(ElementId),
    CombineShapes(e6_scene::appearance::BooleanOp),
    MergeShapes(e6_scene::appearance::BooleanOp),
    SplitShapes,
    AddStickyCounter(ElementId),
    Tool(Tool),
    Panel(PanelAction),
    Code(CodeAction),
    Rename,
    ExitPresentation,
    TogglePresentationControls,
    Project,
    StopProjection,
    BackToMain,
    Overview,
    AutoPlay,
    /// Seek or pause the active timeline. Omit time_ms to resume from the playhead.
    Animation {
        time_ms: Option<u32>,
        playing: bool,
    },
    Playback {
        seconds: u32,
        repeat: bool,
    },
    Format(TextChange),
    ToggleMinimap,
    EditLabel(ElementId),
    FontSize(f32),
    Diagram(e6_scene::Diagram),
    OrderFrame(ElementId, i32),
    Outline(PenSettings),
    FillColor(u32),
    FillAlpha(u8),
    LineAlpha(u8),
    LineColor(u32),
    Zoom(f32),
    ActualSize,
    Fit,
    Focus(ElementId),
    Delete,
    Duplicate,
    BeginPresentation(usize),
    CreatePresentation,
    ReleasePresentation,
    NextSlide,
    PreviousSlide,
    #[serde(skip)]
    SaveButton,
    #[serde(skip)]
    PreviewMoves,
    PlayButton(ElementId),
    ParentSlide,
    UseTemplate {
        template: e6_editor::catalog::Preset,
        scheme: e6_editor::catalog::Scheme,
        #[serde(default)]
        present: bool,
    },
    ToggleGrid,
    ToggleTheme,
    #[serde(skip)]
    ClearLocal,
    Undo,
    Redo,
    Reset,
    /// Rotate the selection by the given delta (radians, positive = clockwise).
    Rotate(f32),
    RotationHandles,
    FlipHorizontal,
    FlipVertical,
    Pivot(Option<e6_scene::Point>),
    ExportJson,
    BringToFront,
    SendToBack,
    Align(e6_editor::align::AlignMode),
    Grid(e6_editor::align::Grid),
    Group,
    Ungroup,
    ToggleLock,
    ToggleSketch,
    InsertImage,
    #[serde(skip)]
    OpenBoardFile,
    #[serde(skip)]
    SaveBoardFile,
    Present,
    ShareEdit,
    ShareView,
    ShareAdmin,
    #[serde(skip)]
    RenameProfile,
    #[serde(skip)]
    FindPointer,
    ExportSvg,
    ExportPng,
    #[serde(skip)]
    ExportArtwork(ArtworkTarget, ExportFormat),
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
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct PenSettings {
    pub width: f32,
    pub color: u32,
}

impl Default for PenSettings {
    fn default() -> Self {
        Self {
            width: PEN_WIDTHS[2].1,
            color: e6_scene::paint::DEFAULT_PEN,
        }
    }
}

pub const PEN_WIDTHS: [(&str, f32); 6] = [
    ("Hairline", 1.),
    ("Thin", 2.),
    ("Normal", 3.),
    ("Medium", 4.),
    ("Thick", 6.),
    ("Extra thick", 10.),
];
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
    e6_scene::paint::DEFAULT_PEN,
    0xFFD6_4E2C, // orange-red
    0xFF2E_7D4E, // green
    0xFF2E_5E8E, // blue
    0xFF8E_44AD, // purple
    0xFFB8_862D, // ochre
];

/// Content of the floating inspector.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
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
    Scenes,
    WorkArea,
    Presentations,
    Code,
}

pub fn label_font(e: &Element, size: f32) -> egui::FontId {
    match e.diagram.typography.family {
        e6_scene::Family::Mono => egui::FontId::monospace(size),
        e6_scene::Family::Sans => egui::FontId::proportional(size),
    }
}

pub fn label_align(e: &Element) -> egui::Align {
    match e.text_align() {
        e6_scene::TextAlign::Center => egui::Align::Center,
        e6_scene::TextAlign::Right => egui::Align::Max,
        _ => egui::Align::Min,
    }
}

pub fn label_job(e: &Element, text: String, size: f32, width: f32) -> egui::text::LayoutJob {
    let t = e.diagram.typography;
    let color = rgb(e.label_ink());
    let mut job = egui::text::LayoutJob::simple(text, label_font(e, size), color, width);
    let stroke = egui::Stroke::new(size / 18., color);
    for section in &mut job.sections {
        let f = &mut section.format;
        f.line_height = Some(size * e6_render::label::LEADING);
        f.italics = t.italic;
        if t.underline {
            f.underline = stroke;
        }
        if t.strike {
            f.strikethrough = stroke;
        }
    }
    job
}

// Only content and world dimensions affect wrapping. Panning, recoloring or
// zooming must not invalidate text metrics for every visible card.
#[derive(Clone, Copy)]
struct LabelKey<'a>(&'a Element);
impl std::hash::Hash for LabelKey<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let e = self.0;
        let size = e.bounds.size();
        (
            e.text.as_str(),
            e.kind as u8,
            e.is_line(),
            size.width.to_bits(),
            size.height.to_bits(),
            e.font_size.to_bits(),
            e.diagram.form as u8,
            e.diagram.typography.family as u8,
            e.diagram.typography.auto_fit,
            e.text_align() as u8,
        )
            .hash(state);
    }
}
#[derive(Default)]
struct Typesetter;
type LabelResult = Result<e6_render::label::Label, String>;
impl egui::cache::ComputerMut<LabelKey<'_>, LabelResult> for Typesetter {
    fn compute(&mut self, key: LabelKey<'_>) -> LabelResult {
        e6_render::label::layout(key.0)
    }
}
fn cached_label(ctx: &egui::Context, e: &Element) -> LabelResult {
    ctx.memory_mut(|mem| {
        mem.caches
            .cache::<egui::cache::FrameCache<LabelResult, Typesetter>>()
            .get(LabelKey(e))
            .clone()
    })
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
    shear: f32,
) -> Result<(), String> {
    let skew = |p: egui::Pos2| egui::pos2(p.x + shear * (p.y - viewport.rect.center().y), p.y);
    for element in elements {
        if !element.paints_on_canvas()
            || element.story_frame()
            || element.text.is_empty()
            || editing == Some(element.id)
        {
            continue;
        }
        let scale = camera.zoom / viewport.pixels_per_point;
        let size = element.font_size * scale;
        let rect = egui::Rect::from_two_pos(
            viewport.project(camera, element.bounds.min),
            viewport.project(camera, element.bounds.max),
        );
        if !rect
            .expand(rect.size().length() + size * 2. + shear.abs() * viewport.rect.height() * 0.5)
            .intersects(viewport.rect)
        {
            continue;
        }
        let layout = cached_label(painter.ctx(), element)?;
        let size = layout.size * scale;
        if size < 4. {
            continue;
        }
        let center = viewport.project(camera, element.label_center());
        let color = rgb(element.label_ink());
        // Limit glyph raster dimensions at deep zoom. Scale the mesh, not the atlas.
        let font_size = size.min(128. / viewport.pixels_per_point);
        let factor = size / font_size;
        let mut job = label_job(element, layout.text, font_size, f32::INFINITY);
        let align = label_align(element);
        job.halign = align;
        let galley = painter.layout_job(job);
        let width = if element.is_line() {
            galley.size().x * factor
        } else {
            layout.width * scale
        };
        let height = galley.size().y * factor;
        let x = match align {
            egui::Align::Min => 0.,
            egui::Align::Center => 0.5,
            egui::Align::Max => 1.,
        };
        let pos = match element.kind {
            ElementKind::Frame => rect.left_top() + egui::vec2(x * width, -6. * scale - height),
            ElementKind::Text => rect.left_top() + egui::vec2(6. * scale + x * width, 4. * scale),
            _ => {
                if element.is_line() {
                    let bg = if element.label_ink() == 0xFFFF_FFFF {
                        chrome::INK
                    } else {
                        egui::Color32::WHITE
                    };
                    let r = egui::Rect::from_center_size(
                        center,
                        galley.size() * factor + egui::vec2(10., 4.),
                    );
                    if shear == 0. {
                        painter.rect_filled(r, 4., bg);
                    } else {
                        painter.add(egui::Shape::convex_polygon(
                            [
                                r.left_top(),
                                r.right_top(),
                                r.right_bottom(),
                                r.left_bottom(),
                            ]
                            .map(skew)
                            .to_vec(),
                            bg,
                            egui::Stroke::NONE,
                        ));
                    }
                }
                center + egui::vec2((x - 0.5) * width, -height * 0.5)
            }
        };
        let rotated =
            rect.center() + egui::emath::Rot2::from_angle(element.rotation) * (pos - rect.center());
        let mut shape =
            egui::epaint::TextShape::new(rotated, galley, color).with_angle(element.rotation);
        shape.transform(egui::emath::TSTransform::new(
            rotated.to_vec2() * (1. - factor),
            factor,
        ));
        // Bake rotation and shear into a private copy of the laid-out glyph mesh.
        // Leave the cached galley and atlas coordinates untouched.
        if shear != 0. {
            let rotate = egui::emath::Rot2::from_angle(shape.angle);
            shape.pos = skew(shape.pos);
            shape.angle = 0.;
            let g = std::sync::Arc::make_mut(&mut shape.galley);
            g.mesh_bounds = egui::Rect::NOTHING;
            for row in &mut g.rows {
                let offset = row.pos.to_vec2();
                row.pos = egui::Pos2::ZERO;
                let visuals = &mut std::sync::Arc::make_mut(&mut row.row).visuals;
                for vertex in &mut visuals.mesh.vertices {
                    let v = rotate * (offset + vertex.pos.to_vec2());
                    vertex.pos = egui::pos2(v.x + shear * v.y, v.y);
                }
                visuals.mesh_bounds = visuals.mesh.calc_bounds();
                g.mesh_bounds = g.mesh_bounds.union(visuals.mesh_bounds);
            }
        }
        // The bundled faces have one weight. Thicken the same glyph outlines
        // without changing advances or line breaks.
        if element.diagram.typography.bold {
            let mut weight = shape.clone();
            let v = egui::emath::Rot2::from_angle(element.rotation) * egui::vec2(size * 0.038, 0.);
            weight.pos += egui::vec2(v.x + shear * v.y, v.y);
            painter.add(weight);
        }
        painter.add(shape);
    }
    Ok(())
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
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeAction {
    None,
    Expand,
    ImportMermaid,
    EditMermaid,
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
        if row.button("Flowchart to mol").clicked() {
            action = CodeAction::ImportMermaid;
        }
    });
    if ui.button("Open as editable Mermaid diagram…").clicked() {
        action = CodeAction::EditMermaid;
    }
    for error in &state.errors {
        ui.label(egui::RichText::new(error).color(egui::Color32::from_rgb(255, 128, 128)));
    }
    action
}
