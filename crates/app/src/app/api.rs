//! Typed board operations shared by the canvas, native and browser hosts and remote clients.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use e6_editor::catalog::{Preset, Scheme, parent_of};
use e6_editor::shortcut::ShortcutAction;
use e6_scene::{Diagram, Pattern};
pub use e6_ui::ExportFormat;
use e6_ui::PenSettings;
use serde_json::{Value, json};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExportScope {
    #[default]
    Board,
    Selection,
    Elements {
        ids: Vec<Target>,
    },
    Group {
        member: Target,
    },
    Scene {
        id: Target,
    },
    Presentation {
        slide: Target,
    },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Navigation {
    Parent,
    First,
    Previous,
    Next,
    Last,
}

/// A numeric board handle, its decimal spelling, or an exact @name.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Target {
    Id(ElementId),
    Reference(String),
}

impl From<ElementId> for Target {
    fn from(id: ElementId) -> Self {
        Self::Id(id)
    }
}

impl Target {
    pub(super) fn resolve(self, board: &BoardApi) -> Result<ElementId, String> {
        match self {
            Self::Id(id) => Ok(id),
            Self::Reference(name) => board.doc.with_elements(|es| {
                let mut matches = es.iter().filter(|e| e.reference() == name);
                let found = matches
                    .next()
                    .ok_or_else(|| format!("Unknown element {name}. Use an ID or @name."))?;
                if matches.next().is_some() {
                    return Err(format!("Ambiguous name {name}. Use a numeric ID."));
                }
                Ok(found.id)
            }),
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionAction {
    Status,
    Choose,
    Stop,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresentationEditor {
    #[default]
    Slide,
    Code,
    Motion,
    Fill,
}

/// Geometry uses world coordinates. Pan deltas and zoom pivots use viewport pixels.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum BoardCommand {
    /// Record, inspect, check or run editable board commands, one JSON object per line.
    Macro { action: super::macros::Action },
    /// Translate the current selection by a world-space offset.
    Move { dx: f32, dy: f32 },
    /// Inspect elements, selection, editing state, camera, tools and presentation path.
    Read {},
    /// Manage canvas and REPL tabs, floating windows and workspace sources.
    Workspace { action: e6_ui::WorkspaceAction },
    /// Inspect a saved script, its named form and any simple camera steps by ID or @name.
    GetScript { id: Target },
    /// Read all saved code grouped by slide for a scene, deck, or the current presentation path.
    GetSource { id: Option<Target> },
    /// List all scenes, triggers and shader sources with owner and target ids.
    GetWorkspaceSource {},
    /// Open a slide or its code, motion, or shape fill editor. Defaults to the active slide or sole selection.
    EditPresentation {
        id: Option<Target>,
        #[serde(default)]
        editor: PresentationEditor,
    },
    /// Inspect a shape's saved appearance and its current playback rehearsal.
    GetAppearance { id: Target },
    /// Run replacement code on the active animation without saving it.
    RehearseScript { source: String },
    /// Run a shape's replacement appearance on the active slide without saving it.
    RehearseAppearance {
        id: Target,
        appearance: e6_scene::appearance::Appearance,
    },
    /// Keep a temporary browser demo as a separate editable local copy, or retry saving its copy.
    KeepDemoCopy {},
    /// Query projection status, open the browser display chooser or stop projecting. The user selects the device.
    Projection { action: ProjectionAction },
    /// List this board's presentations, animations (including camera moves), fill and line shaders, gradients and timeline shaders.
    WorkArea {},
    /// Generate or update an editable project. Stable source ids retain manual offsets unless reset.
    Project {
        id: Option<Target>,
        spec: e6_scene::project::Spec,
        #[serde(default)]
        reset: bool,
    },
    /// Read source, task timings and original and current frame-local coordinates.
    GetProject { id: Target },
    /// Copy the saved BPMN model with current frame-local bounds and connector waypoints.
    ExportBpmn { id: Target },
    /// Remove a managed frame and its generated parts.
    DeleteProject { id: Target },
    /// Compute earliest/latest starts and zero-slack tasks and links.
    CriticalPath { tasks: Vec<e6_scene::project::Task> },
    /// Create a presentation with one blank slide. Returns deck and slide.
    CreatePresentation {
        name: Option<String>,
        origin: Option<Point>,
    },
    /// Create a frame and an editable three-key animation. Returns its owner id for get_script.
    CreateAnimation { name: Option<String> },
    /// List editable recipes for the plant studio.
    PlantPresets {},
    /// Expand a plant recipe into an animated frame and editable vector organs.
    CreatePlant { recipe: e6_editor::botany::Recipe },
    /// Create a repeating Mandelbrot zoom with editable shader source.
    CreateMandelbrot {},
    /// Create a shader on a new shape or append to id. Set line for outline paint. Supply source or gradient with ARGB endpoints.
    CreateShader {
        id: Option<Target>,
        name: Option<String>,
        #[serde(default)]
        line: bool,
        source: Option<String>,
        gradient: Option<e6_editor::animation::gradient::Gradient>,
        effect: Option<String>,
    },
    /// Convert a gradient layer into editable shader source without changing its pixels. Use work_area for zero-based operand and index.
    ConvertToShader {
        id: Target,
        #[serde(default)]
        line: bool,
        #[serde(default)]
        operand: Vec<usize>,
        index: usize,
    },
    /// Inspect every scene, click target, entry action, script and broken link on the page.
    Scenes {},
    /// Open, practice or inspect an animation lesson on a separate canvas.
    Tutorial { action: e6_ui::LessonAction },
    /// List named presentations with their slide order, world bounds and zoom loops.
    Presentations {},
    /// Create, name, arrange and edit a presentation. Any member slide identifies its deck.
    Deck { action: e6_editor::decks::Action },
    /// List editable template IDs, purposes, frame counts and available color schemes.
    Templates {
        #[serde(default)]
        query: String,
    },
    /// Compile and validate an animation without changing the board.
    CheckScript { source: String, id: Option<Target> },
    /// Rehearse code on the canvas. Supplying time_ms seeks to a paused sample.
    PreviewScript {
        source: String,
        time_ms: Option<u32>,
    },
    /// Attach code to a slide or button. Empty source removes its action.
    SetScript { id: Target, source: String },
    /// Set a shape's saved Boolean geometry and ordered fill shaders.
    SetAppearance {
        id: Target,
        appearance: e6_scene::appearance::Appearance,
    },
    /// Set a unique script reference such as @sun. Saved actions keep their targets.
    NameElement { id: Target, name: String },
    /// Rehearse camera moves without editing the board. ExitPresentation restores the view.
    PreviewMoves { steps: Vec<e6_scene::CameraStep> },
    /// Set moves on a shape or a slide. A slide targets itself on arrival. Empty steps remove the action.
    SetButton {
        id: Target,
        steps: Vec<e6_scene::CameraStep>,
    },
    /// Play a button's camera sequence, entering its target presentation.
    ActivateButton { id: Target },
    /// Insert an editable template beside existing work. Set present to start its presentation.
    InsertTemplate {
        template: Preset,
        #[serde(default)]
        scheme: Scheme,
        #[serde(default)]
        present: bool,
    },
    /// Capture PNG pixels. Live hosts include editor controls by default. Headless defaults to viewport.
    Screenshot { scope: Option<ScreenshotScope> },
    /// Identify the topmost object and world point at a location. Use screen for screenshot pixels.
    HitTest {
        at: Point,
        #[serde(default)]
        screen: bool,
    },
    /// Choose a palette shape, line, arrow or routed connector without placing it.
    Pick { tool: e6_ui::Shortcut },
    /// Pin or unpin a drawing tool without replacing other preferences.
    Pin { tool: e6_ui::Shortcut, pinned: bool },
    /// Restore initial drawing styles while keeping pinned tools.
    ResetDefaults {},
    /// Permanently clear the local board and preferences. Requires confirm=true. Unavailable in rooms.
    ResetLocal { confirm: bool },
    /// Filter layers or comments in board order from front to back. Open the corresponding panel if requested.
    Search {
        query: String,
        #[serde(default)]
        comments: bool,
        #[serde(default)]
        open: bool,
    },
    /// Move along the presentation path like the keyboard controls. Use the toolbar to start or exit.
    Navigate { direction: Navigation },
    /// Commit the inline editor and end text entry.
    FinishEditing {},
    /// Paste the board clipboard centered at a world point.
    PasteAt { at: Point },
    /// Click once with a tool at a world point, using the current drawing settings.
    Place { tool: Tool, at: Point },
    /// Subtract a round brush along a world-space path in one edit.
    Erase { points: Vec<Point>, width: f32 },
    /// Obtain the edit or viewer URL of an attached browser room. Treat links as secrets.
    RoomLink { view: bool },
    /// Obtain a browser invitation URL for the viewer, editor or admin role.
    RoomInvite { role: String },
    /// Set the browser profile’s display name for multiplayer boards.
    RoomProfile { name: String },
    /// Center the active board on a participant's visible pointer.
    RoomLocate { peer: String },
    /// Run a toolbar action on the current selection, insert a template, format text or control playback.
    Toolbar { command: HudCommand },
    /// Invoke an editor shortcut such as SelectAll, CopySelection, Paste or Undo.
    Shortcut { action: ShortcutAction },
    /// Send a canvas gesture in world units or use screen=true for screenshot pixels. Release alone clicks.
    Pointer {
        events: Vec<gesture::PointerEvent>,
        #[serde(default)]
        screen: bool,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        free: bool,
        #[serde(default)]
        centered: bool,
    },
    /// Set the text of a note, shape, frame, line or other label by ID.
    Label { id: Target, text: String },
    /// Set the board title.
    Rename { title: String },
    /// Create one object with explicit world bounds and optional script name. Returns its ID and reference.
    Create {
        name: Option<String>,
        kind: ElementKind,
        bounds: Aabb,
        text: Option<String>,
        fill: Option<u32>,
        stroke: Option<PenSettings>,
        diagram: Option<Diagram>,
        points: Option<Vec<Point>>,
        font_size: Option<f32>,
    },
    /// Create a connector attached to two node ports.
    Connect {
        start: Anchor,
        end: Anchor,
        text: Option<String>,
        diagram: Option<Diagram>,
        stroke: Option<PenSettings>,
    },
    /// Change individual style properties while preserving bindings and frame order.
    Style {
        id: Target,
        form: Option<Form>,
        fill_style: Option<e6_scene::FillStyle>,
        fill: Option<u32>,
        stroke: Option<PenSettings>,
        pattern: Option<Pattern>,
        stroke_curve: Option<e6_scene::StrokeCurve>,
        route: Option<Route>,
        tips: Option<[Tip; 2]>,
        font_size: Option<f32>,
        typography: Option<e6_scene::Typography>,
        label_color: Option<u32>,
        label_position: Option<e6_scene::LabelPosition>,
    },
    /// Set an object’s world bounds and scale its text with the object.
    Geometry { id: Target, bounds: Aabb },
    /// Edit a cubic stroke in place. Points are start, outgoing control, incoming control, end.
    SetBezier { id: Target, points: [Point; 4] },
    /// Select visible elements by ID. An empty list clears the selection.
    Select { ids: Vec<Target> },
    /// Extend a diagram from a port with a new node and attached arrow.
    Grow { anchor: Anchor },
    /// Move line endpoints or attach them to new ports, using null to detach an endpoint.
    Reconnect {
        id: Target,
        points: [Point; 2],
        anchors: [Option<Anchor>; 2],
    },
    /// Update the dark theme, grid, minimap, repeat, reduced motion or drawing preferences. defaults replaces all styles and pins.
    Settings {
        dark: Option<bool>,
        defaults: Option<e6_ui::DrawingDefaults>,
        form: Option<Form>,
        route: Option<Route>,
        pattern: Option<Pattern>,
        pen: Option<PenSettings>,
        fill: Option<u32>,
        sticky: Option<u32>,
        repeat: Option<bool>,
        minimap: Option<bool>,
        reduced_motion: Option<bool>,
        grid: Option<bool>,
    },
    /// Open a board panel or pass null to close it.
    Panel { tab: Option<DrawerTab> },
    /// Set the camera center in world units and the absolute zoom factor.
    View { center: Point, zoom: f32 },
    /// Move the board by a delta in physical pixels.
    Pan { delta: Point },
    /// Zoom around a physical pixel in the current viewport.
    Zoom { at: Point, factor: f32 },
    /// Start a timer in seconds or stop it with zero.
    Timer { seconds: u32 },
    /// Insert PNG or JPEG bytes encoded as base64.
    Image { base64: String },
    /// Edit diagram source, optionally convert Mermaid and expand to editable board elements.
    Code {
        source: String,
        #[serde(default)]
        mermaid: bool,
        #[serde(default)]
        expand: bool,
    },
    /// Export artwork from the board, selection, a scene, or an ordered presentation.
    /// A presentation supports PDF and png_zip. A scene supports embedded HTML.
    /// JSON and native snapshots require the whole board.
    Export {
        format: ExportFormat,
        #[serde(default)]
        scope: ExportScope,
    },
    /// Replace the current local board with a base64-encoded .e6p or JSON board file after confirmation.
    OpenBoard { base64: String, confirm: bool },
    /// Merge a complete E6Paint CRDT snapshot and return the combined history.
    SyncBoard {
        base64: String,
        confirm: bool,
        protocol: u8,
    },
}

pub(super) fn check_point(p: Point) -> Result<(), String> {
    if p.x.abs() <= 1.0e12 && p.y.abs() <= 1.0e12 {
        Ok(())
    } else {
        Err("Invalid coordinates".into())
    }
}
pub(super) fn check_bounds(bounds: Aabb) -> Result<(), String> {
    check_point(bounds.min)?;
    check_point(bounds.max)?;
    if !bounds.size().is_positive() {
        return Err("Expected positive width and height".into());
    }
    Ok(())
}
fn check_curve(
    curve: e6_scene::StrokeCurve,
    kind: ElementKind,
    count: usize,
) -> Result<(), String> {
    use e6_scene::StrokeCurve;
    match curve {
        StrokeCurve::Polyline => Ok(()),
        StrokeCurve::Smooth if kind == ElementKind::Stroke && count >= 2 => Ok(()),
        StrokeCurve::Bezier if kind == ElementKind::Stroke && count == 4 => Ok(()),
        _ => Err("Use a freehand stroke or four cubic Bézier points".into()),
    }
}

fn check_pen(p: PenSettings) -> Result<(), String> {
    if !(0.0..=1024.).contains(&p.width) {
        return Err("Invalid pen width".into());
    }
    Ok(())
}
fn check_zoom(zoom: f32) -> Result<(), String> {
    if !zoom.is_finite() || zoom <= 0. {
        return Err("Expected a positive zoom".into());
    }
    Ok(())
}
pub(super) fn error(e: e6_doc::DocError) -> String {
    e.to_string()
}

impl BoardApi {
    pub(super) fn workspace_state(&self) -> Value {
        let chrome = &self.chrome;
        json!({"canvas":&chrome.tabs,"console":&chrome.macros.console.tabs,
                "console_open":chrome.macros.console.open, "console_window": &chrome.macros.console.window,
                "scenes_window": &chrome.scene_window, "code":&chrome.workspace})
    }

    fn state(&self) -> Value {
        let elements = self.doc.with_elements(|es| {
            es.iter()
                .map(|e| {
                    json!({
                        "script":e.script,"reference":e.reference(),"named_script":e6_editor::animation::named(&e.script,es),"button":e.button, "deck":e6_editor::catalog::story_key(e), "id": e.id, "kind": e.kind, "bounds": e.bounds, "fill": e.color,
                        "stroke": {"color": e.stroke_color, "width": e.stroke_width},
                        "diagram": e.diagram, "appearance": e.appearance.as_deref(), "text": e.text, "font_size": e.font_size,
                        "points": e.points, "locked": e.locked, "hidden": e.hidden, "link_pending": e.link_pending,
                        "rotation": e.rotation, "frame": e.frame, "group": e.group
                    })
                })
                .collect::<Vec<_>>()
        });
        #[cfg(target_arch = "wasm32")]
        let room = self.collab.as_ref().map(|s| {
            let people = s.people_view();
            json!({
                "id": s.room.room_id, "read_only": s.read_only,
                "role": s.role, "peer": s.connection_peer, "display_name": s.identity.name, "owner_name": s.owner_name,
                "can_share_view": s.can_share_view(), "can_share_edit": s.can_share_edit(),
                "can_share_admin":s.share.admin.is_some(),
                "commit_acks": s.commit_acks,
                "unconfirmed_changes": s.has_unconfirmed_edits(&self.doc),
                "unprotected_changes": s.unprotected_changes(&self.doc),
                "local_recovery_failed": s.outbox.recovery_failed,
                "people": people.iter().map(|person| &person.name).collect::<Vec<_>>(),
                "participants": &s.people,
                "pointers": s.remote_cursors.iter().map(|cursor| {
                    json!({"peer":cursor.peer,"name":cursor.name,"at":cursor.at})
                }).collect::<Vec<_>>()
            })
        });
        #[cfg(not(target_arch = "wasm32"))]
        let room = Value::Null;
        let chrome = &self.chrome;
        let pivots = self
            .doc
            .with_elements(|es| self.gesture.rotation_pivots(es, &self.selection));
        let shared = match pivots.as_slice() {
            [(_, p)] if self.selection.len() > 1 => Some(*p),
            _ => None,
        };
        json!({
            "room": room, "title": self.doc.title(), "elements": elements,
            "rotation_owner":self.gesture.rotation_owner(&self.selection),
            "selection_pivot":shared,
            "selection_pivots":pivots.iter().map(|(id,point)|json!({"id":id,"point":point})).collect::<Vec<_>>(),
            "selection_angle":self.gesture.rotation_owner(&self.selection).and(self.gesture.multi_rotation.as_ref()).map(|m|m.angle),
            "selection": self.selection.iter().collect::<Vec<_>>(),
            "tool": self.gesture.tool, "editing": self.editing,
            "workspace":self.workspace_state(),
            "panel": chrome.panel, "search":chrome.search, "template_search":chrome.template_search, "sketch": self.doc.sketch(),
            "clipboard_count":self.clipboard.len(),
            "code_errors":chrome.code.errors,
            "view": {
                "center": self.viewport_center_world(), "zoom": self.camera.zoom,
                "world":self.camera.viewport_aabb(self.last_viewport),"transitioning":self.camera_tween.is_some(),
                "viewport": self.last_viewport, "pixels_per_point": self.pixels_per_point
            },
            "projection":projection::state(),
            "authoring":self.authoring_state(),
            "presentation": {
                "controls_hidden":self.hide_controls,
                "path": self.presentation_frames().iter().map(|e|e.id).collect::<Vec<_>>(),
                "seconds": self.playback_seconds, "repeat":self.playback_repeat,
                "parent": self.present.and_then(|i|parent_of(&self.presentation_frames(),i)),
                "animation":self.animation.as_ref().map(|a|a.state()),"deck":self.deck, "rotation":self.angle.to_degrees(),"shear":self.shear, "steps_remaining":self.steps.len(), "scripted_history":self.scripted_history.len(), "ultrazoom":self.ultra(),"laps":self.laps,
                "index": self.present, "overview": self.overview, "playing": self.auto_play.is_some()
            },
            "settings": {
                "defaults":chrome.drawing, "dark":chrome.dark,
                "widths":e6_ui::PEN_WIDTHS.map(|(_,w)|w),
                "grid": self.show_grid, "minimap": chrome.minimap,
                "reduced_motion": chrome.reduced_motion, "pen": chrome.drawing.pen,
                "fill": chrome.drawing.fill, "sticky": chrome.note_color(), "form": chrome.form,
                "route": chrome.drawing.route, "pattern": chrome.drawing.pattern, "repeat": chrome.repeat
            },
            "timer": chrome.timer.map(|t|t.saturating_duration_since(Instant::now()).as_secs_f32()),
            "code": chrome.code.text, "can_undo": self.doc.can_undo(), "can_redo": self.doc.can_redo()
        })
    }

    pub(super) fn fail(&mut self, err: impl std::fmt::Display) {
        let message = err.to_string();
        log::error!("{message}");
        self.notify(message.clone());
        self.command_error = Some(message);
    }

    pub(super) fn send(&mut self, command: BoardCommand) {
        if let Err(message) = self.dispatch(command) {
            self.fail(message);
        }
    }

    /// The external boundary returns data for exports and never opens a host dialog.
    pub fn execute(&mut self, command: BoardCommand) -> Result<Value, String> {
        use BoardCommand::*;
        use HudCommand as H;
        #[cfg(target_arch = "wasm32")]
        if self.board_loading() {
            return Err("Board is loading".into());
        }
        #[cfg(target_arch = "wasm32")]
        if self.collab.as_ref().is_some_and(|s| s.read_only)
            && !matches!(
                command,
                Read {}
                    | GetSource { .. }
                    | GetWorkspaceSource {}
                    | GetScript { .. }
                    | GetAppearance { .. }
                    | RehearseScript { .. }
                    | RehearseAppearance { .. }
                    | Projection { .. }
                    | Scenes {}
                    | WorkArea {}
                    | PlantPresets {}
                    | GetProject { .. }
                    | ExportBpmn { .. }
                    | CriticalPath { .. }
                    | Tutorial { .. }
                    | Presentations {}
                    | Deck {
                        action: e6_editor::decks::Action::Fit { .. }
                    }
                    | Templates { .. }
                    | ActivateButton { .. }
                    | PreviewMoves { .. }
                    | CheckScript { .. }
                    | PreviewScript { .. }
                    | Screenshot { .. }
                    | HitTest { .. }
                    | Navigate { .. }
                    | RoomProfile { .. }
                    | RoomLocate { .. }
                    | RoomInvite { .. }
                    | Search { .. }
                    | Panel {
                        tab: None
                            | Some(
                                DrawerTab::Help
                                    | DrawerTab::Comments
                                    | DrawerTab::Layers
                                    | DrawerTab::WorkArea
                                    | DrawerTab::Scenes
                                    | DrawerTab::Presentations
                            )
                    }
                    | Timer { .. }
                    | Settings {
                        defaults: None,
                        form: None,
                        route: None,
                        pattern: None,
                        pen: None,
                        fill: None,
                        sticky: None,
                        repeat: None,
                        ..
                    }
                    | Export { .. }
                    | View { .. }
                    | Pan { .. }
                    | Zoom { .. }
                    | Toolbar {
                        command: H::Tutorial
                            | H::Ai
                            | H::EditFill(_)
                            | H::ShowSlideCode
                            | H::ViewSource(_)
                            | H::WorkspaceSource
                            | H::Fit
                            | H::Present
                            | H::BeginPresentation(_)
                            | H::ParentSlide
                            | H::NextSlide
                            | H::PreviousSlide
                            | H::PlayButton(_)
                            | H::Overview
                            | H::ExitPresentation
                            | H::TogglePresentationControls
                            | H::Project
                            | H::StopProjection
                            | H::BackToMain
                            | H::Playback { .. }
                            | H::AutoPlay
                            | H::Animation { .. }
                            | H::ActualSize
                            | H::Zoom(_)
                            | H::ToggleMinimap
                            | H::ToggleGrid
                            | H::ToggleTheme
                            | H::ExportPng
                            | H::ExportSvg
                            | H::ExportJson
                            | H::ExportArtwork(..)
                            | H::Focus(_)
                    }
            )
        {
            return Err("Read-only board".into());
        }
        #[cfg(target_arch = "wasm32")]
        if (self.room_first || self.collab.is_some() || self.join_flow.is_some())
            && matches!(
                command,
                ResetLocal { .. }
                    | Toolbar {
                        command: H::Reset | H::ClearLocal
                    }
            )
        {
            return Err("Cannot reset local data while sharing a board".into());
        }
        let command = match command {
            Toolbar {
                command: H::InsertImage,
            } => return Err("Use image with base64 encoded bytes".into()),
            Toolbar {
                command: H::OpenBoardFile | H::SaveBoardFile,
            } => return Err("Use open_board or export with snapshot format".into()),
            Toolbar { command } if let Some((scope, format)) = artwork::toolbar_export(command) => {
                Export { format, scope }
            }
            Shortcut {
                action: ShortcutAction::ExportSvg,
            } => Export {
                format: ExportFormat::Svg,
                scope: ExportScope::Board,
            },
            Shortcut {
                action: ShortcutAction::ExportPng,
            } => Export {
                format: ExportFormat::Png,
                scope: ExportScope::Board,
            },
            Toolbar { command: H::Rename } => return Err("Use rename with a title".into()),
            #[cfg(not(target_arch = "wasm32"))]
            Toolbar {
                command: H::ShareView | H::ShareEdit | H::ShareAdmin,
            } => return Err("Sharing requires a web room".into()),
            other => other,
        };
        self.command_error = None;
        let result = self.dispatch(command)?;
        if let Some(err) = self.command_error.take() {
            return Err(err);
        }
        if result.is_null() {
            Ok(json!({"selection":self.selection.iter().collect::<Vec<_>>() }))
        } else {
            Ok(result)
        }
    }

    pub(super) fn world_point(&self, point: Point, screen: bool) -> Result<Point, String> {
        check_point(point)?;
        let at = if screen {
            self.unturn(self.camera.screen_to_world(point))
        } else {
            point
        };
        check_point(at)?;
        Ok(at)
    }

    pub(super) fn element(&self, id: ElementId) -> Result<Element, String> {
        self.doc
            .with_elements(|es| es.iter().find(|e| e.id == id).cloned())
            .ok_or_else(|| format!("Unknown element {}", id.raw()))
    }
    pub(super) fn editable(&self, id: ElementId) -> Result<Element, String> {
        let e = self.element(id)?;
        if e.locked || e.hidden {
            return Err("Element is locked or hidden".into());
        }
        Ok(e)
    }
    fn port(&self, anchor: Anchor) -> Result<Point, String> {
        let e = self.element(anchor.id)?;
        if e.hidden || !e.is_node() {
            return Err("Expected a visible node".into());
        }
        e.attachment_port(anchor.side)
            .ok_or_else(|| "This shape has no geometry for the connection".into())
    }
    fn dispatch(&mut self, command: BoardCommand) -> Result<Value, String> {
        if !matches!(
            command,
            BoardCommand::Read {} | BoardCommand::HitTest { .. }
        ) {
            self.doc
                .remember_selection(self.selection.iter())
                .map_err(error)?;
        }
        self.record_dispatch(command)
    }

    pub(super) fn apply_board_command(&mut self, command: BoardCommand) -> Result<Value, String> {
        use BoardCommand::*;
        match command {
            Macro { action } => return self.process_macro(action),
            Move { dx, dy } => {
                check_point(Point::new(dx, dy))?;
                if self.selection.is_empty() {
                    return Err("Select objects to move".into());
                }
                let edits = self
                    .selection
                    .iter()
                    .map(|id| {
                        let e = self.editable(id)?;
                        for p in [e.bounds.min, e.bounds.max] {
                            check_point(Point::new(p.x + dx, p.y + dy))?;
                        }
                        Ok((id, e6_doc::GeometryEdit::Translate { dx, dy }))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                self.move_project_parts(&edits)?;
                self.track_group_move(&edits);
                self.commit_edit();
            }
            Read {} => return Ok(self.state()),
            Workspace { action } => {
                self.doc
                    .with_elements(|es| self.chrome.apply_workspace(action, es))?;
                self.sync_tabs();
                self.console_vars
                    .retain(|id, _| self.chrome.macros.console.tabs.contains(*id));
            }
            GetWorkspaceSource {} => {
                let view = self.workspace_source()?;
                return Ok(
                    json!({"entries":view.slides.into_iter().zip(view.attachments).map(|((name,source),attachment)|json!({"name":name,"source":source,"attachment":attachment})).collect::<Vec<_>>()}),
                );
            }
            GetSource { id } => {
                let id = id.map(|id| id.resolve(self)).transpose()?;
                let source = self.source_view(id, false)?;
                return Ok(
                    json!({"slides":source.slides.into_iter().map(|(title,source)|json!({"title":title,"source":source})).collect::<Vec<_>>()}),
                );
            }
            GetScript { id } => {
                let e = self.element(id.resolve(self)?)?;
                let named = self
                    .doc
                    .with_elements(|es| e6_editor::animation::named(&e.script, es));
                return Ok(
                    json!({"id":e.id, "reference":e.reference(),"script":e.script,"named_script":named,"button":e.button}),
                );
            }
            EditPresentation { id, editor } => {
                let id = id.map(|id| id.resolve(self)).transpose()?;
                let id = self.edit_presentation(id, editor, None)?;
                return Ok(json!({"id":id, "editor":editor, "authoring":self.authoring_state()}));
            }
            GetAppearance { id } => {
                let shape = self.element(id.resolve(self)?)?;
                if !e6_scene::appearance::Appearance::can_paint(&shape) {
                    return Err("Choose a shape with a fill".into());
                }
                return Ok(json!({
                    "id": shape.id,
                    "appearance": shape.appearance.as_deref(),
                    "rehearsal": self.preview_fills.get(&shape.id).map(AsRef::as_ref)
                }));
            }
            RehearseScript { source } => self.rehearse_code(source, &self.doc.elements())?,
            RehearseAppearance { id, appearance } => {
                self.rehearse_shape(id.resolve(self)?, appearance)?;
            }
            KeepDemoCopy {} => {
                self.keep_demo_copy()?;
                return Ok(self.authoring_state());
            }
            Projection { action } => {
                let command = match action {
                    ProjectionAction::Choose => Some(HudCommand::Project),
                    ProjectionAction::Stop => Some(HudCommand::StopProjection),
                    ProjectionAction::Status => None,
                };
                if let Some(cmd) = command {
                    projection::command(cmd, self.present.is_some(), self.chrome.dark)?;
                }
                return Ok(json!({"projection":projection::state()}));
            }
            Tutorial { action } => return self.tutorial(action),
            WorkArea {} => return Ok(self.work_area()),
            Project { id, spec, reset } => {
                return self.update_project(id.map(|i| i.resolve(self)).transpose()?, spec, reset);
            }
            GetProject { id } => return self.project_state(id.resolve(self)?),
            ExportBpmn { id } => return Ok(json!({"source":self.export_bpmn(id.resolve(self)?)?})),
            CriticalPath { tasks } => return Ok(json!(e6_scene::project::critical_path(&tasks)?)),
            DeleteProject { id } => self.delete_project(id.resolve(self)?)?,
            CreatePresentation { name, origin } => {
                return self.edit_deck(e6_editor::decks::Action::Create { name, origin });
            }
            CreateAnimation { name } => return self.create_animation(name),
            PlantPresets {} => {
                return Ok(
                    json!({"recipes":e6_editor::botany::SPECIES.iter().map(|p|p.recipe()).collect::<Vec<_>>()}),
                );
            }
            CreatePlant { recipe } => {
                return self.nature_scene(recipe.build()?, e6_editor::botany::STAGE);
            }
            CreateMandelbrot {} => {
                return self.nature_scene(
                    e6_editor::animation::mandelbrot::scene(),
                    e6_editor::animation::mandelbrot::SIZE,
                );
            }
            CreateShader {
                id,
                name,
                line,
                source,
                gradient,
                effect,
            } => {
                return self.create_shader(
                    id.map(|i| i.resolve(self)).transpose()?,
                    name,
                    line,
                    source,
                    gradient,
                    effect,
                );
            }
            ConvertToShader {
                id,
                line,
                operand,
                index,
            } => return self.convert_gradient(id.resolve(self)?, line, &operand, index),
            Presentations {} => return Ok(json!({"presentations":self.decks()})),
            Deck { action } => return self.edit_deck(action),
            Scenes {} => {
                return self.doc.with_elements(|es| {
                    serde_json::to_value(e6_editor::scenes::inventory(es))
                        .map_err(|e| e.to_string())
                });
            }
            CheckScript { source, id } => {
                let id = id.map(|id| id.resolve(self)).transpose()?;
                let clip = self.validate_script(id, &source)?;
                let named = self
                    .doc
                    .with_elements(|es| e6_editor::animation::named(&clip.source(), es));
                return Ok(
                    json!({"duration_ms":clip.duration(),"cues":super::animation::cues(&clip),"events":clip.events.len(),"tracks":clip.tracks.len(),"source":clip.source(),"named_source":named}),
                );
            }
            PreviewScript { source, time_ms } => {
                let clip = self.validate_script(None, &source)?;
                self.start_animation(clip, &source, time_ms)?;
                self.auto_play = None;
                self.scripted_history.clear();
            }
            NameElement { id, name } => {
                let id = id.resolve(self)?;
                self.editable(id)?;
                self.doc.set_alias(id, &name).map_err(error)?;
                self.doc.commit();
                self.dirty = true;
            }
            SetScript { id, source } => {
                let id = id.resolve(self)?;
                self.editable(id)?;
                let source = self
                    .doc
                    .with_elements(|es| e6_editor::animation::resolve(&source, es))?;
                if !source.is_empty() {
                    self.validate_script(Some(id), &source)?;
                }
                self.doc.set_script(id, &source).map_err(error)?;
                self.doc.commit();
                self.dirty = true;
            }
            SetAppearance { id, appearance } => {
                self.save_appearance(id.resolve(self)?, appearance)?;
            }
            SetButton { id, steps } => {
                let id = id.resolve(self)?;
                let e = self.editable(id)?;
                if e.kind == ElementKind::Frame {
                    if steps.iter().any(|s| s.target != id) {
                        return Err("Slide moves must target their own frame".into());
                    }
                } else if !e.is_node() {
                    return Err("Select a slide, shape or label".into());
                }
                self.check_steps(&steps)?;
                self.doc.set_button(id, &steps).map_err(|e| e.to_string())?;
                self.doc.commit();
                self.dirty = true;
            }
            ActivateButton { id } => {
                let id = id.resolve(self)?;
                let e = self.element(id)?;
                if !e.hidden && e.is_node() && !e.script.is_empty() {
                    let clip = self.validate_script(Some(id), &e.script)?;
                    self.record_animation();
                    self.start_authored_animation(clip, &e)?;
                    self.auto_play = None;
                    return Ok(Value::Null);
                }
                if e.hidden || e.button.is_empty() {
                    return Err("Choose a visible presentation button".into());
                }
                if !e.is_node() {
                    return Err("Choose a presentation button".into());
                }
                self.check_steps(&e.button)?;
                self.end_editing();
                self.auto_play = None;
                self.previous_view.get_or_insert(self.camera);
                self.play_button(e.button)?;
            }
            PreviewMoves { steps } => {
                if steps.is_empty() {
                    return Err("Add a move to preview".into());
                }
                self.check_steps(&steps)?;
                self.end_editing();
                self.auto_play = None;
                self.previous_view.get_or_insert(self.camera);
                self.steps = steps.into();
                self.run_steps()?;
            }
            Templates { query } => {
                let templates: Vec<_> = Preset::ALL.into_iter().filter(|t| t.matches(&query)).map(|t|{
                    let layout=t.build(Scheme::default());
                    json!({"template":t,"slug":t.slug(),"title":t.title(),"category":t.category(),"description":t.description(),
                        "frames":layout.elements.iter().filter(|e|e.kind==ElementKind::Frame).count()})
                }).collect();
                return Ok(json!({"templates":templates,"schemes":Scheme::ALL}));
            }
            InsertTemplate {
                template,
                scheme,
                present,
            } => {
                let frames = self.insert_template(template, scheme, present)?;
                return Ok(
                    json!({"frames":frames,"selection":self.selection.iter().collect::<Vec<_>>()}),
                );
            }
            Screenshot {
                scope: Some(ScreenshotScope::Editor),
            } => {
                return Err("Editor screenshots require a live host. Use scope viewport.".into());
            }
            Screenshot { .. } => return self.capture_viewport(),
            HitTest { at, screen } => {
                let at = self.world_point(at, screen)?;
                let hit = |es: &[Element]| {
                    gesture::topmost_at_zoom(es, at, self.camera.zoom / self.pixels_per_point)
                        .map(|e| e.id)
                };
                let id = if self.present.is_some() {
                    let mut visible = self.doc.elements();
                    self.filter_slide(&mut visible)?;
                    hit(&visible)
                } else {
                    self.doc.with_elements(hit)
                };
                return Ok(
                    json!({"at":at,"screen":self.camera.world_to_screen(self.display_point(at)),"id":id}),
                );
            }
            Pick { tool } => {
                let t = tool.activate(&mut self.chrome);
                self.apply_tool(t);
            }
            Pin { tool, pinned } => self.chrome.drawing.pins.set(tool, pinned),
            ResetDefaults {} => self.chrome.reset_defaults(),
            ResetLocal { confirm } => {
                if self.demo {
                    return Err("Local data is separate from this demo".into());
                }
                if !confirm {
                    return Err("Clearing local data requires confirm=true".into());
                }
                self.clear_local()?;
            }
            Search {
                query,
                comments,
                open,
            } => {
                let needle = query.trim().to_lowercase();
                let matches = self.doc.with_elements(|es| {
                    es.iter()
                        .rev()
                        .filter(|e| !comments || e.kind == ElementKind::Comment)
                        .filter_map(|e| {
                            let name = e6_ui::layer_name(e);
                            (name.to_lowercase().contains(&needle) || e.reference().to_lowercase().contains(&needle)).then(|| {
                                json!({
                                    "id": e.id, "name": name, "reference":e.reference(), "kind": e.kind,
                                    "hidden": e.hidden, "locked": e.locked
                                })
                            })
                        })
                        .collect::<Vec<_>>()
                });
                if open {
                    self.chrome.search = query;
                    self.chrome.panel = Some(if comments {
                        DrawerTab::Comments
                    } else {
                        DrawerTab::Layers
                    });
                }
                return Ok(json!({"matches":matches}));
            }
            Navigate { direction } => {
                if matches!(direction, Navigation::Previous) {
                    self.auto_play = None;
                    if self.animation_back()? || self.rewind_scripted_move() {
                        return Ok(Value::Null);
                    }
                }
                let index = self.present.ok_or("Start a presentation first")?;
                let frames = self.presentation_frames();
                let count = frames.len();
                let target = match direction {
                    Navigation::Parent => {
                        if let Some(parent) = parent_of(&frames, index) {
                            parent
                        } else {
                            self.show_overview();
                            return Ok(Value::Null);
                        }
                    }
                    Navigation::Next
                        if !self.overview
                            && index + 1 == count
                            && self.portal(&frames).is_some() =>
                    {
                        let portal = self.portal(&frames).ok_or("Missing ultrazoom target")?;
                        self.steps.clear();
                        self.scripted_history.clear();
                        self.dive(&frames, portal);
                        return Ok(Value::Null);
                    }
                    Navigation::First => 0,
                    Navigation::Last => count.saturating_sub(1),
                    Navigation::Next if self.overview => index,
                    Navigation::Next if index + 1 < count => index + 1,
                    Navigation::Previous if index > 0 => index - 1,
                    Navigation::Previous if !self.overview && count > 1 && self.laps > 0 => {
                        self.laps -= 1;
                        count - 1
                    }
                    _ => return Ok(Value::Null),
                };
                return self.dispatch(Toolbar {
                    command: HudCommand::BeginPresentation(target),
                });
            }
            FinishEditing {} => self.end_editing(),
            PasteAt { at } => {
                check_point(at)?;
                let center = self
                    .clipboard
                    .iter()
                    .map(|e| e.bounds)
                    .reduce(Aabb::union)
                    .ok_or("Board clipboard is empty")?
                    .center();
                self.apply_tool(Tool::Select);
                self.duplicate_elements(
                    self.clipboard.clone(),
                    Point::new(at.x - center.x, at.y - center.y),
                );
            }
            Erase { points, width } => self.erase_ink(&points, width)?,
            Place { tool, at } => {
                if matches!(
                    tool,
                    Tool::Select
                        | Tool::Pan
                        | Tool::Image
                        | Tool::Pen
                        | Tool::Bezier
                        | Tool::Eraser
                ) {
                    return Err("Expected a click-to-place tool".into());
                }
                check_point(at)?;
                self.apply_tool(tool);
                return self.dispatch(Pointer {
                    events: vec![gesture::PointerEvent::Release { at }],
                    screen: false,
                    shift: false,
                    free: false,
                    centered: false,
                });
            }
            #[cfg(target_arch = "wasm32")]
            RoomLink { view } => return Ok(json!({"url":self.room_link(view)?})),
            #[cfg(target_arch = "wasm32")]
            RoomInvite { role } => return Ok(json!({"url":self.invite_link(&role)?})),
            #[cfg(target_arch = "wasm32")]
            RoomProfile { name } => self.change_display_name(&name)?,
            #[cfg(target_arch = "wasm32")]
            RoomLocate { peer } => self.find_pointer(&peer)?,
            #[cfg(not(target_arch = "wasm32"))]
            RoomLink { .. } | RoomInvite { .. } | RoomProfile { .. } | RoomLocate { .. } => {
                return Err("Room controls require a browser".into());
            }
            SyncBoard {
                base64,
                confirm,
                protocol,
            } => {
                if protocol != 1 {
                    return Err("Update both sides before syncing".into());
                }
                if !confirm {
                    return Err("Confirm two-way board sync".into());
                }
                #[cfg(target_arch = "wasm32")]
                if self.room_first || self.collab.is_some() || self.join_flow.is_some() {
                    return Err("Leave the shared room before syncing".into());
                }
                let bytes = STANDARD.decode(base64).map_err(|e| e.to_string())?;
                let merged = self.doc.sync_snapshot(&bytes).map_err(error)?;
                self.dirty = true;
                return Ok(json!({"base64":STANDARD.encode(merged)}));
            }
            OpenBoard { base64, confirm } => {
                if !confirm {
                    return Err("Set confirm to true to replace the current board".into());
                }
                let bytes = STANDARD.decode(base64).map_err(|error| error.to_string())?;
                self.open_board_bytes(&bytes)?;
                return Ok(json!({"title":self.doc.title()}));
            }
            Export { format, scope } => return self.export_result(scope, format),
            Toolbar { command } => {
                use HudCommand as H;
                match command {
                    H::Zoom(f) => check_zoom(f)?,
                    H::EditLabel(id) => {
                        if !self.editable(id)?.can_label() {
                            return Err("Element cannot be labeled".into());
                        }
                    }
                    H::Focus(id) if self.element(id)?.hidden => {
                        return Err("Element is hidden".into());
                    }
                    H::Panel(e6_ui::PanelAction::ToggleHidden(id)) => {
                        self.element(id)?;
                    }
                    H::TogglePresentationControls if self.present.is_none() => {
                        return Err("Start a presentation first".into());
                    }
                    H::BeginPresentation(i) if i >= self.presentation_frames().len() => {
                        return Err("Unknown presentation frame".into());
                    }
                    H::Present | H::Overview | H::AutoPlay | H::Animation { .. }
                        if self.presentation_frames().is_empty() =>
                    {
                        return Err("Create a frame to present".into());
                    }
                    H::FontSize(size) if !(1.0..=1024.).contains(&size) => {
                        return Err("Invalid font size".into());
                    }
                    H::Playback { seconds, .. } if !(1..=600).contains(&seconds) => {
                        return Err("Playback interval must be 1–600 seconds".into());
                    }
                    H::Format(_) | H::FontSize(_) => {
                        for id in self.selection.iter() {
                            let e = self.editable(id)?;
                            if !e.can_label() {
                                return Err("Selection includes a non-text object".into());
                            }
                            if matches!(command, H::Format(e6_ui::TextChange::AutoFit(_)))
                                && e.kind != ElementKind::Sticky
                            {
                                return Err("Auto fit requires sticky notes".into());
                            }
                        }
                    }
                    H::Outline(p) => check_pen(p)?,
                    H::Diagram(style) => {
                        for id in self.selection.iter() {
                            let e = self.editable(id)?;
                            check_curve(style.stroke_curve, e.kind, e.points.len())?;
                            if e.is_compound() && style.form != e.diagram.form {
                                return Err("Edit the operand forms in Shape fill".into());
                            }
                        }
                        for anchor in style.anchors.into_iter().flatten() {
                            self.port(anchor)?;
                        }
                    }
                    _ => {}
                }
                if matches!(
                    command,
                    H::Delete
                        | H::Rotate(_)
                        | H::RotationHandles
                        | H::FlipHorizontal
                        | H::FlipVertical
                        | H::Outline(_)
                        | H::FillColor(_)
                        | H::FillAlpha(_)
                        | H::LineAlpha(_)
                        | H::MergeShapes(_)
                        | H::SplitShapes
                        | H::LineColor(_)
                        | H::Diagram(_)
                        | H::Align(_)
                        | H::Grid(_)
                        | H::Group
                        | H::Ungroup
                        | H::Panel(e6_ui::PanelAction::SetColor(_))
                        | H::BringToFront
                        | H::SendToBack
                ) {
                    for id in self.selection.iter() {
                        self.editable(id)?;
                    }
                }
                let defaults = self.toolbar_defaults(command);
                self.perform_toolbar(command);
                if self.command_error.is_none()
                    && let Some(d) = defaults
                {
                    self.chrome.drawing = d;
                }
                if matches!(command, H::Code(_)) && !self.chrome.code.errors.is_empty() {
                    return Err(self.chrome.code.errors.join("\n"));
                }
            }
            Shortcut { action } => {
                if let ShortcutAction::NudgeSelection { dx, dy } = action {
                    check_point(Point::new(dx, dy))?;
                }
                self.perform_shortcut(action);
                if action == ShortcutAction::ExpandMol && !self.chrome.code.errors.is_empty() {
                    return Err(self.chrome.code.errors.join("\n"));
                }
            }
            Pointer {
                mut events,
                screen,
                shift,
                free,
                centered,
            } => {
                use gesture::PointerEvent::*;
                let tool = self.gesture.tool;
                if tool == Tool::Image {
                    return Err("Use image with base64 encoded bytes".into());
                }
                if matches!(tool, Tool::Rect | Tool::Ellipse)
                    && !self.chrome.drawing.shape_visible()
                    && events.iter().any(|e| matches!(e, Release { .. }))
                {
                    self.gesture.draft = None;
                    return Err("Shape has no fill or outline. Open Line style to restore the outline or choose a fill.".into());
                }
                // Project the whole batch against the camera at press time.
                let camera = self.camera;
                for event in &mut events {
                    let (Press { at } | Move { at } | Release { at } | DoubleClick { at }) = event;
                    *at = self.world_point(*at, screen)?;
                }
                self.last_inserted = None;
                let view = gesture::View {
                    zoom: self.camera.zoom / self.pixels_per_point,
                    fill: self.chrome.drawing.fill,
                    sticky: self.chrome.note_color(),
                    pen_color: self.chrome.drawing.pen.color,
                    pen_width: if tool == Tool::Eraser {
                        self.chrome.drawing.eraser_width
                    } else {
                        self.chrome.drawing.pen.width
                    },
                    shift,
                    free,
                    centered,
                };
                for event in events {
                    if tool == Tool::Pan {
                        match event {
                            Press { at } => self.gesture.press = Some(camera.world_to_screen(at)),
                            Move { at } | Release { at } => {
                                if let Some(last) = self.gesture.press {
                                    let next = camera.world_to_screen(at);
                                    self.dispatch(Pan {
                                        delta: Point::new(next.x - last.x, next.y - last.y),
                                    })?;
                                    self.gesture.press =
                                        matches!(event, Move { .. }).then_some(next);
                                }
                            }
                            DoubleClick { .. } => self.gesture.press = None,
                        }
                        continue;
                    }
                    if matches!(event, Press { .. }) {
                        self.code_gesture = Default::default();
                    }
                    if centered
                        && tool == Tool::Select
                        && let Press { at } = event
                    {
                        self.duplicate_at(at);
                    }
                    let commands = self.doc.with_elements(|es| {
                        gesture::step(&mut self.gesture, es, &self.selection, view, event)
                    });
                    self.apply_gesture_commands(commands);
                    if tool == Tool::Bezier
                        && matches!(event, Release { .. })
                        && self.last_inserted.is_some()
                    {
                        self.apply_tool(Tool::Select);
                    }
                    if self.chrome.repeat
                        && matches!(event, Release { .. })
                        && self.last_inserted.is_some()
                        && matches!(
                            tool,
                            Tool::Rect | Tool::Ellipse | Tool::Line | Tool::Connector
                        )
                    {
                        self.apply_tool(tool);
                    }
                }
            }
            Label { id, text } => {
                let id = id.resolve(self)?;
                if !self.editable(id)?.can_label() {
                    return Err("Element cannot be labeled".into());
                }
                self.doc.set_text(id, &text).map_err(error)?;
                if self.editing != Some(id) {
                    self.doc.commit();
                }
                self.dirty = true;
            }
            Rename { title } => {
                if title.trim().is_empty() {
                    return Err("Expected a board title".into());
                }
                self.chrome.new_title = title;
                self.perform_toolbar(HudCommand::Rename);
            }
            Style {
                id,
                form,
                fill_style,
                fill,
                stroke,
                pattern,
                stroke_curve,
                route,
                tips,
                font_size,
                typography,
                label_color,
                label_position,
            } => {
                let id = id.resolve(self)?;
                let e = self.editable(id)?;
                let mut style = e.diagram;
                if let Some(value) = fill_style {
                    if !matches!(e.kind, ElementKind::Rect | ElementKind::Ellipse) {
                        return Err("Only shapes have fill patterns".into());
                    }
                    style.fill_style = value;
                }
                if let Some(value) = form {
                    if !matches!(e.kind, ElementKind::Rect | ElementKind::Ellipse) {
                        return Err("Only shapes have a form".into());
                    }
                    if e.is_compound() && value != style.form {
                        return Err("Edit the operand forms in Shape fill".into());
                    }
                    style.form = value;
                }
                if (tips.is_some() || route.is_some() || label_position.is_some()) && !e.is_line() {
                    return Err("Expected a line".into());
                }
                if let Some(p) = stroke {
                    check_pen(p)?;
                }
                if font_size.is_some_and(|s| !(1.0..=1024.).contains(&s)) {
                    return Err("Invalid font size".into());
                }
                if let Some(curve) = stroke_curve {
                    check_curve(curve, e.kind, e.points.len())?;
                    style.stroke_curve = curve;
                }
                if let Some(value) = pattern {
                    style.pattern = value;
                }
                if let Some(value) = route {
                    style.route = value;
                }
                if let Some(value) = tips {
                    style.tips = value;
                }
                if let Some(value) = label_position {
                    style.label_position = value;
                }
                if let Some(t) = typography {
                    if !e.can_label() || (t.auto_fit && e.kind != ElementKind::Sticky) {
                        return Err(
                            "Auto fit requires a sticky note and typography requires a label"
                                .into(),
                        );
                    }
                    style.typography = t;
                } else if font_size.is_some() {
                    style.typography.auto_fit = false;
                }
                if label_color.is_some() {
                    style.label_color = label_color;
                }
                if let Some(value) = fill {
                    self.doc.set_color(id, value).map_err(error)?;
                }
                if let Some(p) = stroke {
                    self.doc.set_outline(id, p.color, p.width).map_err(error)?;
                }
                if let Some(value) = font_size {
                    self.doc.set_font_size(id, value).map_err(error)?;
                }
                if style != e.diagram || (font_size.is_some() && style.typography.auto_fit) {
                    self.doc.set_diagram(id, style).map_err(error)?;
                }
                self.commit_edit();
                self.remember_style(&e, style, fill, stroke, font_size, typography);
            }
            SetBezier { id, points } => {
                self.edit_bezier(id.resolve(self)?, points)?;
                self.commit_edit();
            }
            Geometry { id, bounds } => {
                let id = id.resolve(self)?;
                self.editable(id)?;
                check_bounds(bounds)?;
                self.doc.set_geometry(id, bounds).map_err(error)?;
                self.doc.reattach_to_frame(id).map_err(error)?;
                self.commit_edit();
            }
            Select { ids } => {
                let ids = ids
                    .into_iter()
                    .map(|id| id.resolve(self))
                    .collect::<Result<Vec<_>, _>>()?;
                for &id in &ids {
                    if self.element(id)?.hidden {
                        return Err("Element is hidden".into());
                    }
                }
                self.apply_tool(Tool::Select);
                self.select_groups(ids);
            }
            Grow { anchor } => self.grow(anchor)?,
            Reconnect {
                id,
                mut points,
                anchors,
            } => {
                let id = id.resolve(self)?;
                if !self.editable(id)?.is_line() {
                    return Err("Expected a line".into());
                }
                for (i, p) in points.iter_mut().enumerate() {
                    check_point(*p)?;
                    if let Some(a) = anchors[i] {
                        *p = self.port(a)?;
                    }
                }
                self.apply_command(gesture::Command::Reconnect {
                    id,
                    points,
                    anchors,
                });
                self.commit_edit();
            }
            Connect {
                start,
                end,
                text,
                diagram,
                stroke,
            } => {
                let mut spec = self.line_spec(
                    self.port(start)?,
                    self.port(end)?,
                    [Some(start), Some(end)],
                    true,
                );
                if let Some(mut style) = diagram {
                    style.anchors = spec.diagram.anchors;
                    spec.diagram = style;
                }
                if let Some(p) = stroke {
                    check_pen(p)?;
                    spec = spec.outlined(p.color, p.width);
                    spec.color = p.color;
                }
                spec.text = text.unwrap_or_default();
                return self.place(spec, None);
            }
            Create {
                name,
                kind,
                bounds,
                text,
                fill,
                stroke,
                diagram,
                points,
                font_size,
            } => {
                check_bounds(bounds)?;
                if kind == ElementKind::Image {
                    return Err("Use the image command".into());
                }
                let mut spec = ElementSpec::simple(
                    kind,
                    bounds,
                    match kind {
                        ElementKind::Sticky => self.chrome.note_color(),
                        ElementKind::Rect | ElementKind::Ellipse => self.chrome.drawing.fill,
                        _ => INK,
                    },
                );
                spec.font_size = 18.;
                self.apply_drawing_defaults(&mut spec);
                if let Some(c) = fill {
                    spec.color = c;
                }
                if let Some(style) = diagram {
                    spec.diagram = style;
                } else if matches!(kind, ElementKind::Rect | ElementKind::Ellipse) {
                    spec.diagram.form = self.chrome.form_for(kind);
                }
                if matches!(kind, ElementKind::Rect | ElementKind::Ellipse) {
                    spec.kind = spec.diagram.form.kind();
                }
                if let Some(p) = stroke.or_else(|| {
                    matches!(
                        kind,
                        ElementKind::Rect
                            | ElementKind::Ellipse
                            | ElementKind::Frame
                            | ElementKind::Connector
                            | ElementKind::Stroke
                    )
                    .then(|| self.default_stroke(kind))
                }) {
                    check_pen(p)?;
                    spec = spec.outlined(p.color, p.width);
                }
                if font_size.is_some() && diagram.is_none() {
                    spec.diagram.typography.auto_fit = false;
                }
                if spec.diagram.typography.auto_fit && kind != ElementKind::Sticky {
                    return Err("Auto fit requires a sticky note".into());
                }
                spec.font_size = font_size.unwrap_or(spec.font_size);
                if !(1.0..=1024.).contains(&spec.font_size) {
                    return Err("Invalid font size".into());
                }
                spec.text = text.unwrap_or_default();
                spec.points = points.unwrap_or_default();
                check_curve(spec.diagram.stroke_curve, kind, spec.points.len())?;
                for &p in &spec.points {
                    check_point(p)?;
                }
                match kind {
                    ElementKind::Connector if spec.points.len() != 2 => {
                        return Err("Connector needs two endpoints".into());
                    }
                    ElementKind::Stroke if spec.points.len() < 2 => {
                        return Err("Stroke needs at least two points".into());
                    }
                    ElementKind::Sector if spec.points.len() < 3 => {
                        return Err("Polygon needs at least three points".into());
                    }
                    _ => {}
                }
                for (i, anchor) in spec.diagram.anchors.iter().enumerate() {
                    if let Some(a) = anchor {
                        if kind != ElementKind::Connector {
                            return Err("Only connectors support anchors".into());
                        }
                        spec.points[i] = self.port(*a)?;
                    }
                }
                if !spec.points.is_empty()
                    && !matches!(
                        kind,
                        ElementKind::Connector | ElementKind::Stroke | ElementKind::Sector
                    )
                {
                    return Err("Only paths accept points".into());
                }
                if let Some(extent) = Aabb::from_points(&spec.points) {
                    spec.bounds = extent;
                }
                return self.place(spec, name.as_deref());
            }
            Image { base64 } => {
                self.insert_image_bytes(STANDARD.decode(base64).map_err(|err| err.to_string())?)
            }
            Code {
                source,
                mermaid,
                expand,
            } => {
                self.chrome.code.text = source;
                self.chrome.code.errors.clear();
                if mermaid {
                    self.import_mermaid();
                }
                if expand && self.chrome.code.errors.is_empty() {
                    self.expand_mol();
                }
                if !self.chrome.code.errors.is_empty() {
                    return Err(self.chrome.code.errors.join("\n"));
                }
                return Ok(json!({"source":self.chrome.code.text}));
            }
            Settings {
                dark,
                defaults,
                form,
                route,
                pattern,
                pen,
                fill,
                sticky,
                repeat,
                minimap,
                reduced_motion,
                grid,
            } => {
                if let Some(p) = pen {
                    check_pen(p)?;
                }
                if let Some(d) = defaults {
                    preferences::validate(d)?;
                    self.chrome.drawing = d;
                }
                if let Some(p) = pen {
                    self.chrome.drawing.pen = p;
                    self.chrome.drawing.borderless = false;
                }
                if let Some(dark) = dark {
                    self.chrome.dark = dark;
                }
                if let Some(v) = form {
                    self.chrome.form = v;
                }
                if let Some(v) = route {
                    self.chrome.drawing.route = v;
                }
                if let Some(v) = pattern {
                    self.chrome.drawing.pattern = v;
                }
                if let Some(v) = fill {
                    self.chrome.drawing.fill = v;
                }
                if let Some(c) = sticky {
                    self.chrome.drawing.sticky = c;
                }
                if let Some(v) = repeat {
                    self.chrome.repeat = v;
                }
                if let Some(v) = minimap {
                    self.chrome.minimap = v;
                }
                if let Some(v) = reduced_motion {
                    self.chrome.reduced_motion = v;
                }
                if let Some(v) = grid {
                    self.show_grid = v;
                }
            }
            Panel { tab } => self.chrome.panel = tab,
            Timer { seconds } => {
                self.chrome.timer =
                    (seconds > 0).then(|| Instant::now() + Duration::from_secs(u64::from(seconds)))
            }
            View { center, zoom } => {
                check_point(center)?;
                check_zoom(zoom)?;
                self.inspect_view();
                self.camera.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
                self.camera.origin = Point::new(
                    center.x - self.last_viewport.width * 0.5 / self.camera.zoom,
                    center.y - self.last_viewport.height * 0.5 / self.camera.zoom,
                );
                self.fitted = true;
            }
            Pan { delta } => {
                check_point(delta)?;
                self.inspect_view();
                self.camera.pan_by(e6_scene::geom::unrotate_about(
                    self.unskew(delta, Point::ZERO),
                    Point::ZERO,
                    self.angle,
                ));
            }
            Zoom { at, factor } => {
                check_point(at)?;
                check_zoom(factor)?;
                self.inspect_view();
                let pivot = Point::new(
                    self.last_viewport.width * 0.5,
                    self.last_viewport.height * 0.5,
                );
                self.camera.zoom_at(
                    e6_scene::geom::unrotate_about(self.unskew(at, pivot), pivot, self.angle),
                    factor,
                );
            }
        }
        Ok(Value::Null)
    }

    fn place(&mut self, spec: ElementSpec, name: Option<&str>) -> Result<Value, String> {
        if let Some(name) = name {
            self.doc.check_alias(None, name).map_err(error)?;
        }
        self.apply_tool(Tool::Select);
        let id = if spec.kind == ElementKind::Frame {
            self.doc.insert_frame(&spec)
        } else {
            self.doc.insert_element(&spec)
        }
        .map_err(error)?;
        if let Some(name) = name {
            self.doc.set_alias(id, name).map_err(error)?;
        }
        self.selection.set([id]);
        self.commit_edit();
        Ok(json!({"id":id,"reference":self.element(id)?.reference(),"selection":[id]}))
    }
    pub(super) fn edit_bezier(&mut self, id: ElementId, points: [Point; 4]) -> Result<(), String> {
        for p in points {
            check_point(p)?;
        }
        self.doc.set_bezier(id, points).map_err(error)?;
        self.doc.reattach_to_frame(id).map_err(error)?;
        Ok(())
    }
    fn commit_edit(&mut self) {
        self.doc.commit();
        self.dirty = true;
    }
    pub(super) fn line_spec(
        &self,
        start: Point,
        end: Point,
        anchors: [Option<Anchor>; 2],
        arrow: bool,
    ) -> ElementSpec {
        let p = self.chrome.drawing.pen;
        let mut spec = ElementSpec::simple(
            ElementKind::Connector,
            Aabb::from_two_points(start, end),
            p.color,
        )
        .outlined(p.color, p.width)
        .with_points(vec![start, end]);
        spec.font_size = 16.;
        self.apply_drawing_defaults(&mut spec);
        spec.diagram.anchors = anchors;
        if !arrow {
            spec.diagram.tips = [Tip::None; 2];
        }
        spec
    }
    pub(super) fn grow(&mut self, anchor: Anchor) -> Result<(), String> {
        let mut source = self.editable(anchor.id)?;
        let start = self.port(anchor)?;
        let d = anchor.side.direction();
        let size = source.bounds.size();
        let gap = 96. * self.pixels_per_point / self.camera.zoom;
        let (dx, dy) = e6_scene::geom::rotate_vec(
            d.x * (size.width + gap),
            d.y * (size.height + gap),
            source.rotation,
        );
        source.bounds = Aabb::from_min_size(
            Point::new(source.bounds.min.x + dx, source.bounds.min.y + dy),
            size,
        );
        source.text.clear();
        let end = source
            .attachment_port(anchor.side.opposite())
            .ok_or("The new shape has no geometry for the connection")?;
        let id = self
            .doc
            .insert_element(&ElementSpec::of(&source))
            .map_err(error)?;
        let target = Anchor {
            id,
            side: anchor.side.opposite(),
        };
        let spec = self.line_spec(start, end, [Some(anchor), Some(target)], true);
        self.doc.insert_element(&spec).map_err(error)?;
        self.selection.set([id]);
        self.commit_edit();
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
const queue = [];
let wake;
let canvasSizeObserver;
export function installWake(callback) {
    wake = callback;
    addEventListener("hashchange", callback);
    addEventListener("popstate", callback);
    const canvas = document.getElementById("e6paint_canvas");
    canvasSizeObserver?.disconnect();
    canvasSizeObserver = new MutationObserver(() => {
        // Some ResizeObserver implementations report CSS-sized device pixel entries.
        // Keep the backing store in device pixels so rendering and input use the same coordinates.
        const bounds = canvas.getBoundingClientRect();
        const width = Math.round(bounds.width * window.devicePixelRatio);
        const height = Math.round(bounds.height * window.devicePixelRatio);
        if (width > 0 && height > 0 && (canvas.width !== width || canvas.height !== height)) {
            if (canvas.width !== width) canvas.width = width;
            if (canvas.height !== height) canvas.height = height;
            wake();
        }
    });
    canvasSizeObserver.observe(canvas, {attributes: true, attributeFilter: ["width", "height"]});
}
function attach(port, token) {
    if (!Number.isInteger(port) || port < 1 || port > 65535)
        return Promise.reject(new Error("Provide a loopback port and API token"));
    return attachSocket("ws://127.0.0.1:"+port+"/api/v1/browser", token);
}
function attachHosted(token) {
    if (window.e6paintDeployment?.browserAutomation !== true)
        return Promise.reject(new Error("This site has no browser automation bridge"));
    const url = new URL("/api/v1/browser", location.origin);
    url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
    return attachSocket(url, token);
}
function attachSocket(url, token) {
    return new Promise((resolve,reject) => {
        if (!token) throw new Error("Provide the API token");
        const ws = new WebSocket(url);
        ws.onopen = () => ws.send("Bearer "+token);
        ws.onclose = () => reject(new Error("Bridge connection closed"));
        ws.onerror = () => reject(new Error("Cannot reach e6paint bridge"));
        ws.onmessage = async ({data}) => {
            if (data === "ready") { resolve(() => ws.close()); return; }
            let reply;
            try { reply = {Ok:await window.e6paint.command(JSON.parse(data))}; }
            catch(err) { reply = {Err:String(err)}; }
            if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(reply));
        };
    });
}
let captureId = 0;
let pendingCapture;
export function beginCapture() {
    const id = ++captureId;
    const item = queue.shift();
    const timer = setTimeout(() => finishCapture(id,"Editor capture timed out",false),25000);
    pendingCapture = {item, id, timer};
    return id;
}
export function finishCapture(id, output, ok) {
    if (pendingCapture?.id !== id) return;
    const {item, timer} = pendingCapture;
    pendingCapture = undefined;
    clearTimeout(timer);
    if (ok) item.resolve(JSON.parse(output));
    else item.reject(new Error(output));
}
let diagrams, pendingDiagrams;
export function loadDiagrams() {
    if (!pendingDiagrams) pendingDiagrams = import(new URL("worker/diagrams.js",document.baseURI).href)
        .then(async m => {await m.default(); diagrams=m;})
        .catch(error=>{pendingDiagrams=undefined;throw error;});
    return pendingDiagrams;
}
let diagramError;
export function diagramStatus() {
    if (diagrams) return "ready";
    if (diagramError) {const message=diagramError;diagramError=undefined;return message;}
    if (!pendingDiagrams) loadDiagrams().catch(error=>{diagramError=String(error);});
    return "loading";
}
export function bpmnXml(source,body) { return diagrams.with_layout(source,body); }
export function generateProject(body) {
    if(!diagrams) throw new Error("Diagram editor is still loading");
    return diagrams.generate(body);
}
export function nextCommand() {
    if (!window.e6paint) window.e6paint = {attach,attachHosted,async command(body) {
        if (body?.op==="project" || body?.op==="export_bpmn" || (body?.op==="macro" && body.action?.source?.includes('"project"')))
            await loadDiagrams();
        return new Promise((resolve,reject) => {
            queue.push({body:JSON.stringify(body) ?? "null",resolve,reject});
            wake();
        });
    }};
    return pendingCapture ? undefined : queue[0]?.body;
}
let rasterJobs = Promise.resolve();
async function workerBytes(job, field) {
    const worker = new Worker("worker/render_worker_entry.js");
    let timer;
    try {
        return await new Promise((resolve,reject) => {
            timer = setTimeout(() => reject(new Error("Artwork rendering timed out")), job.artwork?.format === "gif" ? 300000 : 60000);
            worker.onerror = event => reject(new Error(event.message));
            worker.onmessage = ({data}) => {
                if (data.error) reject(new Error(data.error));
                else if (data[field] instanceof Uint8Array) resolve(data[field]);
                else reject(new Error("The artwork worker returned an invalid response"));
            };
            worker.postMessage(job);
        });
    } finally {
        clearTimeout(timer);
        worker.terminate();
    }
}
function base64Bytes(bytes, mime) {
    return new Promise((resolve,reject) => {
        const reader = new FileReader();
        reader.onerror = () => reject(reader.error);
        reader.onload = () => resolve({base64:reader.result.split(",")[1]});
        reader.readAsDataURL(new Blob([bytes],{type:mime}));
    });
}
export function renderArtwork(job) {
    return queueRender({artwork:JSON.parse(job)}, "bytes");
}
function queueRender(job, field) {
    const render = () => workerBytes(job, field);
    rasterJobs = rasterJobs.then(render,render);
    return rasterJobs;
}
export function wakeArtwork() { wake(); }
export function finishCommand(output,ok) {
    const item = queue.shift();
    if (!ok) { item.reject(new Error(output)); return; }
    const result = JSON.parse(output);
    if (result.rasterizeArtwork) {
        const {rasterizeArtwork, ...metadata} = result;
        renderArtwork(JSON.stringify(rasterizeArtwork))
            .then(bytes => base64Bytes(bytes,metadata.mimeType))
            .then(binary => item.resolve({...metadata,...binary}), item.reject);
    } else if (result.rasterizeSvg) {
        const {rasterizeSvg, ...metadata} = result;
        queueRender({svg:rasterizeSvg,scale:metadata.scope === "viewport" ? 1 : 2},"png")
            .then(bytes => base64Bytes(bytes,"image/png"))
            .then(png => item.resolve({...metadata,...png}), item.reject);
    } else item.resolve(result);
}
"#)]
extern "C" {
    fn installWake(callback: wasm_bindgen::JsValue);
    pub(super) fn diagramStatus() -> String;
    #[wasm_bindgen::prelude::wasm_bindgen(catch)]
    pub(super) fn generateProject(body: &str) -> Result<String, wasm_bindgen::JsValue>;
    #[wasm_bindgen::prelude::wasm_bindgen(catch)]
    pub(super) fn bpmnXml(source: &str, body: &str) -> Result<String, wasm_bindgen::JsValue>;
    fn nextCommand() -> Option<String>;
    fn beginCapture() -> u32;
    fn finishCapture(id: u32, output: &str, ok: bool);
    fn finishCommand(output: &str, ok: bool);
    pub(super) fn renderArtwork(job: &str) -> js_sys::Promise;
    pub(super) fn wakeArtwork();
}

#[cfg(target_arch = "wasm32")]
pub(super) fn install_wake(ctx: egui::Context) {
    let wake = wasm_bindgen::closure::Closure::<dyn Fn()>::new(move || ctx.request_repaint());
    installWake(wake.into_js_value());
}

#[cfg(target_arch = "wasm32")]
pub(super) fn drain_browser(api: &mut BoardApi, ctx: &egui::Context) {
    for _ in 0..32 {
        let Some(input) = nextCommand() else { break };
        // Leave the request queued until the saved board and camera are ready.
        if api.recovery == recovery::Gate::Loading {
            break;
        }
        let cmd: BoardCommand = match serde_json::from_str(&input) {
            Ok(cmd) => cmd,
            Err(err) => {
                finishCommand(&err.to_string(), false);
                continue;
            }
        };
        if cmd.captures_editor() {
            let id = beginCapture();
            api.capture_editor(ctx, move |result| match result {
                Ok(data) => finishCapture(id, &data.to_string(), true),
                Err(message) => finishCapture(id, &message, false),
            });
            break;
        }
        match api.execute(cmd) {
            Ok(data) => finishCommand(&data.to_string(), true),
            Err(err) => finishCommand(&err, false),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl BoardApi {
    pub(crate) fn headless_snapshot(snapshot: Option<&[u8]>) -> Result<Self, String> {
        let mut api = Self::empty();
        if let Some(snapshot) = snapshot {
            api.doc = BoardDoc::from_snapshot(snapshot).map_err(error)?;
        }
        api.fit_camera(api.last_viewport);
        Ok(api)
    }

    pub(crate) fn persist_snapshot(
        &mut self,
        save: impl FnOnce(&[u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.dirty || self.doc.has_pending_local_edits() {
            save(&self.doc.snapshot().map_err(error)?)?;
            self.dirty = false;
        }
        Ok(())
    }

    pub(crate) fn headless() -> Result<Self, String> {
        let mut api = Self::empty();
        if std::env::var_os("E6PAINT_BOARD_DIR").is_some() {
            api.restore_defaults()?;
            if let Some(data) = storage::native::load(&storage::native::board_path())? {
                api.doc = BoardDoc::from_snapshot(&data).map_err(error)?;
            }
        }
        api.fit_camera(api.last_viewport);
        Ok(api)
    }
    pub(crate) fn persist_headless(&mut self) -> Result<(), String> {
        if std::env::var_os("E6PAINT_BOARD_DIR").is_some() {
            self.persist_defaults()?;
            if self.dirty {
                storage::native::save(
                    &storage::native::board_path(),
                    &self.doc.snapshot().map_err(error)?,
                )?;
            }
        }
        self.dirty = false;
        Ok(())
    }
}
