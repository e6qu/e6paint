//! The board surface never resizes when a menu, selection, or inspector opens.
use super::*;
use crate::tutorial::tour::{Target as TourTarget, Tour};
use egui::{Align2, Color32, Context, Frame, Rect, Response, Sense, Stroke, Ui, Vec2, vec2};
use icons::Icon;

pub(super) const INK: Color32 = Color32::from_rgb(35, 37, 58);
pub const ACCENT: Color32 = Color32::from_rgb(83, 70, 215);
pub(super) const TINT: Color32 = Color32::from_rgb(236, 234, 255);
const BORDER: Color32 = Color32::from_rgb(227, 229, 237);

pub(super) fn artwork_menu(ui: &mut Ui, label: &str, target: ArtworkTarget, cmd: &mut HudCommand) {
    let formats: &[(&str, ExportFormat)] = match target {
        ArtworkTarget::Presentation(_) => &[
            ("PDF", ExportFormat::Pdf),
            ("PNGs (ZIP)", ExportFormat::PngZip),
        ],
        ArtworkTarget::Scene(_) => &[
            ("SVG", ExportFormat::Svg),
            ("PNG", ExportFormat::Png),
            ("PDF", ExportFormat::Pdf),
            ("Embedded HTML", ExportFormat::Html),
        ],
        _ => &[
            ("SVG", ExportFormat::Svg),
            ("PNG", ExportFormat::Png),
            ("PDF", ExportFormat::Pdf),
        ],
    };
    ui.menu_button(label, |ui| {
        if let ArtworkTarget::Scene(id) = target {
            gif_menu(ui, "Animated GIF", id, None, cmd);
        }
        for &(name, format) in formats {
            if ui.button(name).clicked() {
                *cmd = HudCommand::ExportArtwork(target, format);
                ui.close();
            }
        }
    });
}

pub(super) fn gif_menu(
    ui: &mut Ui,
    label: &str,
    id: ElementId,
    range: Option<(u32, u32)>,
    cmd: &mut HudCommand,
) {
    ui.menu_button(label, |ui| {
        ui.set_min_width(210.);
        let key = ui.scope_id().with(("gif", id));
        let end = range.map_or(u32::MAX, |(_, end)| end);
        let mut settings = ui.data_mut(|d| {
            *d.get_temp_mut_or_insert_with(key, || GifSettings {
                width: 640,
                start_ms: 0,
                duration_ms: end.min(3000) / 10 * 10,
                interval_ms: 100,
                repeat: true,
            })
        });
        ui.strong("Animated GIF");
        ui.label("Height follows the scene aspect ratio.");
        egui::Grid::new(key).show(ui, |ui| {
            for (name, value, max) in [
                ("Width (px)", &mut settings.width, 2048),
                ("Start (ms)", &mut settings.start_ms, end),
                ("Duration (ms)", &mut settings.duration_ms, 60000),
                ("Interval (ms)", &mut settings.interval_ms, 60000),
            ] {
                ui.label(name);
                ui.add(egui::DragValue::new(value).range(0..=max));
                ui.end_row();
            }
        });
        if let Some((ms, end)) = range {
            if ui.button("Start at playhead").clicked() {
                settings.start_ms = ms;
            }
            settings.duration_ms = settings
                .duration_ms
                .min(end.saturating_sub(settings.start_ms) / 10 * 10);
        }
        ui.checkbox(&mut settings.repeat, "Loop continuously");
        let frames = settings.duration_ms.div_ceil(settings.interval_ms.max(1));
        ui.label(format!("{frames} frames · optimized LZW"));
        match settings.validate(end) {
            Ok(()) => {
                if ui.button("Export GIF").clicked() {
                    *cmd = HudCommand::ExportArtwork(
                        ArtworkTarget::Scene(id),
                        ExportFormat::Gif(settings),
                    );
                    ui.close();
                }
            }
            Err(reason) => {
                ui.label(reason);
            }
        }
        ui.data_mut(|d| d.insert_temp(key, settings));
    })
    .response
    .on_hover_text("Export animation as GIF");
}

impl GifSettings {
    pub fn validate(self, end: u32) -> Result<(), String> {
        if self.width == 0 || self.width > 2048 {
            return Err("Use a width of 1–2048 pixels".into());
        }
        if !(20..=60000).contains(&self.duration_ms)
            || !(20..=self.duration_ms).contains(&self.interval_ms)
            || !self.duration_ms.is_multiple_of(10)
            || !self.interval_ms.is_multiple_of(10)
        {
            return Err(
                "Use 10 ms steps from 20 ms to 60 s. Interval cannot exceed duration.".into(),
            );
        }
        if self.start_ms > end || self.duration_ms > end - self.start_ms {
            return Err(format!("Choose a range ending by {end} ms"));
        }
        if self.duration_ms.div_ceil(self.interval_ms) > 600 {
            return Err("Increase interval to stay within 600 frames".into());
        }
        Ok(())
    }
}

pub(super) fn rgb(c: u32) -> Color32 {
    let [a, r, g, b] = c.to_be_bytes();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn configure(ctx: &Context) {
    configure_theme(ctx, false);
}

pub fn configure_theme(ctx: &Context, dark: bool) {
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.global_style_mut(|s| {
        s.spacing.interact_size.y = 32.;
        for style in [egui::TextStyle::Button, egui::TextStyle::Body] {
            s.text_styles.insert(style, egui::FontId::proportional(14.));
        }
        s.visuals.widgets.inactive.corner_radius = 7.into();
        s.visuals.widgets.hovered.corner_radius = 7.into();
        s.visuals.widgets.active.corner_radius = 7.into();
        s.spacing.button_padding = vec2(9., 5.);
        let v = &mut s.visuals;
        v.override_text_color = Some(if dark {
            Color32::from_rgb(233, 235, 247)
        } else {
            INK
        });
        v.window_fill = if dark {
            Color32::from_rgb(38, 41, 57)
        } else {
            Color32::WHITE
        };
        v.panel_fill = v.window_fill;
        v.window_stroke = Stroke::new(
            1.,
            if dark {
                Color32::from_rgb(66, 70, 91)
            } else {
                BORDER
            },
        );
        v.widgets.inactive.weak_bg_fill = if dark {
            Color32::from_rgb(50, 54, 74)
        } else {
            Color32::from_rgb(245, 246, 250)
        };
        v.widgets.hovered.weak_bg_fill = if dark {
            Color32::from_rgb(64, 59, 103)
        } else {
            TINT
        };
        s.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
        s.visuals.selection.bg_fill = if dark {
            Color32::from_rgb(74, 65, 136)
        } else {
            Color32::from_rgb(204, 201, 255)
        };
        s.visuals.selection.stroke = Stroke::new(
            1.,
            if dark {
                Color32::from_rgb(178, 168, 255)
            } else {
                ACCENT
            },
        );
    });
}

pub(super) fn surface(ctx: &Context, padding: i8) -> Frame {
    let v = &ctx.global_style().visuals;
    Frame::new()
        .fill(v.window_fill)
        .inner_margin(padding)
        .stroke(v.window_stroke)
        .corner_radius(12.)
        .shadow(egui::epaint::Shadow {
            offset: [0, 3],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(30),
        })
}

/// This paints in the canvas layer so the drag keeps pointer capture.
pub fn size_badge(painter: &egui::Painter, viewport: Rect, handle: egui::Pos2, label: &str) {
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        egui::FontId::monospace(12.),
        Color32::WHITE,
    );
    let extent = galley.size() + vec2(20., 12.);
    let mut origin = handle + vec2(18., 18.);
    if origin.x + extent.x > viewport.right() - 8. {
        origin.x = handle.x - extent.x - 18.;
    }
    if origin.y + extent.y > viewport.bottom() - 8. {
        origin.y = handle.y - extent.y - 18.;
    }
    let pos = origin
        .max(viewport.min + vec2(8., 8.))
        .min(viewport.max - extent - vec2(8., 8.));
    painter.rect_filled(Rect::from_min_size(pos, extent), 7., INK);
    painter.galley(pos + vec2(10., 6.), galley, Color32::WHITE);
}

pub(super) fn bar(
    ctx: &Context,
    id: &'static str,
    align: Align2,
    offset: Vec2,
    contents: impl FnOnce(&mut Ui),
) {
    egui::Area::new(egui::Id::unique(id))
        .anchor(align, offset)
        .default_size(Vec2::ZERO)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(3., 3.);
            surface(ui.ctx(), 5).show(ui, contents);
        });
}

pub(super) fn glyph(ui: &mut Ui, icon: Icon, label: &str, active: bool, side: f32) -> Response {
    glyph_with_sense(ui, icon, label, active, side, Sense::click())
}

fn trash_button(ui: &mut Ui, side: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, "Trash · Clear local data…")
    });
    let (base, hover, ink) = if ui.visuals().dark_mode {
        (
            Color32::from_rgb(86, 39, 61),
            Color32::from_rgb(111, 44, 73),
            Color32::from_rgb(255, 195, 205),
        )
    } else {
        (
            Color32::from_rgb(255, 233, 238),
            Color32::from_rgb(255, 217, 226),
            Color32::from_rgb(153, 32, 63),
        )
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 7., if response.hovered() { hover } else { base });
    if response.has_focus() {
        painter.rect_stroke(rect, 7., Stroke::new(1.5, ink), egui::StrokeKind::Inside);
    }
    icons::paint(
        painter,
        Rect::from_min_size(rect.min, Vec2::splat(side)),
        Icon::Trash,
        ink,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Trash · Clear local data…")
}

fn glyph_with_sense(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    active: bool,
    side: f32,
    sense: Sense,
) -> Response {
    let (r, response) = ui.allocate_exact_size(Vec2::splat(side), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    if active || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            r,
            7.,
            if active {
                ACCENT
            } else {
                ui.visuals().widgets.hovered.weak_bg_fill
            },
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            r.expand(1.),
            8.,
            Stroke::new(1.5, ACCENT),
            egui::StrokeKind::Outside,
        );
    }
    let ink = if !ui.is_enabled() {
        ui.visuals().text_color().gamma_multiply(0.38)
    } else if active {
        Color32::WHITE
    } else if icon == Icon::Help {
        ACCENT
    } else {
        ui.visuals().text_color()
    };
    icons::paint(ui.painter(), r, icon, ink);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

pub(super) fn merge_button(ui: &mut Ui, view: &BoardView<'_>, cmd: &mut HudCommand) {
    let selected = view
        .elements
        .iter()
        .filter(|e| view.selection.contains(e.id));
    let reason = if view.selection.len() < 2 {
        Some("Select two or more shapes or stickers")
    } else if selected.clone().any(|e| e.group.is_some()) {
        Some("Ungroup first to merge separate shapes")
    } else if selected.clone().any(|e| e.locked || e.hidden) {
        Some("Unlock and show all selected shapes")
    } else if selected.clone().any(|e| e.kind == ElementKind::Frame) {
        Some("Select shapes inside the frame")
    } else {
        None
    };
    let button = glyph(
        ui,
        Icon::Combine,
        "Merge / Combine shapes",
        reason.is_none(),
        34.,
    );
    if let Some(reason) = reason {
        let button = button.on_hover_text(reason);
        egui::Popup::menu(&button).show(|ui| {
            ui.label(reason);
        });
        return;
    }
    let key = button.id.with("layered");
    let mut layered = !button.clicked() && ui.data(|data| data.get_temp::<bool>(key) == Some(true));
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(surface(ui.ctx(), 6))
        .show(|ui| {
            ui.horizontal(|ui| {
                for (operation, title) in e6_scene::appearance::BooleanOp::ALL {
                    if glyph(ui, Icon::Boolean(operation), title, false, 40.).clicked() {
                        *cmd = if layered {
                            HudCommand::CombineShapes(operation)
                        } else {
                            HudCommand::MergeShapes(operation)
                        };
                        ui.close();
                    }
                }
                ui.separator();
                if glyph(
                    ui,
                    Icon::Layers,
                    "Keep editable layers and operand shaders",
                    layered,
                    40.,
                )
                .clicked()
                {
                    layered = !layered;
                }
            });
        });
    ui.data_mut(|data| data.insert_temp(key, layered));
}

fn item(ui: &mut Ui, icon: Icon, label: &str, active: bool) -> bool {
    let response = ui.add_sized(
        vec2(ui.available_width(), 34.),
        egui::Button::selectable(active, label).frame_when_inactive(false),
    );
    icons::paint(
        ui.painter(),
        Rect::from_min_size(response.rect.min + vec2(4., 2.), Vec2::splat(30.)),
        icon,
        if active {
            ACCENT
        } else {
            ui.visuals().text_color()
        },
    );
    response.clicked()
}

pub fn minimap_controls(ui: &mut Ui) -> HudCommand {
    let mut command = HudCommand::None;
    ui.horizontal(|ui| {
        ui.strong("Minimap");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if glyph(ui, Icon::Close, "Close minimap", false, 26.).clicked() {
                command = HudCommand::ToggleMinimap;
            }
            if glyph(ui, Icon::Fit, "Show entire board", false, 26.).clicked() {
                command = HudCommand::Fit;
            }
        });
    });
    command
}

/// Use the current viewport, including split-screen and browser controls.
/// A short phone in landscape has room for a bottom rail and two help columns.
pub fn compact_landscape(size: Vec2) -> bool {
    size.x > size.y && size.y < 600. && size.x >= 480.
}

pub fn minimap_height(height: f32) -> f32 {
    (height * 0.22).clamp(70., 136.)
}

/// Personal drawing choices. Selection, camera and document identity never
/// enter this value, so restoring it cannot reattach a new connector.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DrawingDefaults {
    pub pins: Pins,
    pub pen: PenSettings,
    pub eraser_width: f32,
    pub smooth_pen: bool,
    pub fill: u32,
    pub sticky: u32,
    pub comment: u32,
    pub frame: u32,
    pub frame_stroke: Option<PenSettings>,
    pub borderless: bool,
    pub pattern: e6_scene::Pattern,
    pub fill_style: e6_scene::FillStyle,
    pub route: e6_scene::Route,
    pub tips: [e6_scene::Tip; 2],
    pub label_position: e6_scene::LabelPosition,
    pub label_color: Option<u32>,
    pub typography: e6_scene::Typography,
    pub font_size: Option<f32>,
}

impl DrawingDefaults {
    /// An empty label cannot make a new shape visible.
    pub fn shape_visible(&self) -> bool {
        self.fill >> 24 != 0
            || (!self.borderless && self.pen.width > 0. && self.pen.color >> 24 != 0)
    }
}

impl Default for DrawingDefaults {
    fn default() -> Self {
        Self {
            pins: Pins::default(),
            pen: PenSettings::default(),
            eraser_width: 22.,
            smooth_pen: false,
            fill: 0,
            sticky: STICKY_COLORS[0],
            comment: 0xFFFF_FFFF,
            frame: 0,
            frame_stroke: None,
            borderless: false,
            pattern: e6_scene::Pattern::default(),
            fill_style: e6_scene::FillStyle::default(),
            route: e6_scene::Route::default(),
            tips: [e6_scene::Tip::None, e6_scene::Tip::Arrow],
            label_position: e6_scene::LabelPosition::Middle,
            label_color: None,
            typography: e6_scene::Typography {
                auto_fit: true,
                ..Default::default()
            },
            font_size: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub panel: Option<DrawerTab>,
    pub drawing: DrawingDefaults,
    pub form: e6_scene::Form,
    pub repeat: bool,
    pub minimap: bool,
    pub reduced_motion: bool,
    pub timer: Option<web_time::Instant>,
}

#[derive(Default)]
pub struct Chrome {
    #[cfg(not(target_arch = "wasm32"))]
    pub servers_open: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub mcp_recent: bool,
    pub(super) nature: Option<crate::nature::Studio>,
    pub tabs: crate::Tabs,
    pub(super) parked: std::collections::BTreeMap<u64, crate::MotionDraft>,
    pub scene_window: crate::floating::Floating,
    pub macros: crate::macros::Editor,
    pub workspace: crate::workspace::Workspace,
    pub source_view: Option<crate::SourceView>,
    pub project: Option<crate::projects::Editor>,
    pub projecting: bool,
    pub system_reduced_motion: bool,
    help_seen: bool,
    tour: Option<Tour>,
    ai: Option<crate::ai::Setup>,
    pub name_edit: Option<(ElementId, String)>,
    pub(super) motion_index: usize,
    pub(super) motion_original: Option<(String, Vec<e6_scene::CameraStep>)>,
    pub(super) studio: Option<crate::timeline::Studio>,
    pub button_editor: Option<(ElementId, Vec<e6_scene::CameraStep>)>,
    pub category: &'static str,
    pub scheme: e6_editor::catalog::Scheme,
    pub dark: bool,
    pub controls: Controls,
    pub dropped_at: Option<egui::Pos2>,
    pub new_title: String,
    pub profile_name: String,
    pub pointer_target: Option<String>,
    people_open: bool,
    pub code: CodePanelState,
    renaming: bool,
    confirm_reset: Option<HudCommand>,
    grid: Option<crate::grid::Editor>,
    pub search: String,
    pub focus_search: bool,
    pub template_search: String,
    pub(super) scenes: crate::scenes::ScenePanel,
    pub(super) navigator: crate::decks::Navigator,
    pub decks: Vec<e6_editor::decks::Deck>,
    pub work_action: Option<WorkAction>,
    pub(super) browser: crate::work::Browser,
    pub deck_action: Option<e6_editor::decks::Action>,
    minutes: u32,
}

impl std::ops::Deref for Chrome {
    type Target = Controls;
    fn deref(&self) -> &Controls {
        &self.controls
    }
}
impl std::ops::DerefMut for Chrome {
    fn deref_mut(&mut self) -> &mut Controls {
        &mut self.controls
    }
}

pub struct PersonView {
    pub peer: String,
    pub name: String,
    pub role: &'static str,
    pub has_pointer: bool,
}

pub struct BoardView<'a> {
    pub hud: &'a HudState,
    pub available: &'a HudAvailability,
    pub active: Tool,
    pub elements: &'a [Element],
    pub selection: &'a e6_editor::Selection,
    pub selection_rect: Option<Rect>,
    pub rotation_angle: Option<f32>,
    pub people: &'a [PersonView],
    pub local_name: &'a str,
    pub role: &'a str,
    pub can_share_edit: bool,
    pub can_share_admin: bool,
    pub owner_name: Option<&'a str>,
    pub room_save_status: Option<&'a str>,
    pub read_only: bool,
    pub in_room: bool,
    pub multiplayer: bool,
    pub hosted_account: bool,
    pub temporary_demo: bool,
    pub demo_save_failed: bool,
}

impl Chrome {
    pub fn start_tour(&mut self) {
        self.panel = None;
        self.ai = None;
        self.tour = Some(Tour::default());
    }

    pub fn open_ai(&mut self) {
        self.panel = None;
        self.tour = None;
        self.ai.get_or_insert_with(crate::ai::Setup::default);
    }

    /// Stable guide destinations are independent of labels and the steps
    /// available on a read-only or temporary board.
    pub fn guide_path(&self) -> Option<&'static str> {
        if let Some(setup) = &self.ai {
            return Some(setup.path());
        }
        if let Some(tour) = &self.tour {
            return Some(tour.path());
        }
        (self.panel == Some(DrawerTab::Help)).then_some("help")
    }

    pub fn close_guide(&mut self) {
        self.ai = None;
        self.tour = None;
        if self.panel == Some(DrawerTab::Help) {
            self.panel = None;
        }
    }

    pub fn open_guide(&mut self, path: &str) -> Result<(), String> {
        self.close_guide();
        if path == "help" {
            self.panel = Some(DrawerTab::Help);
        } else if let Some(setup) = crate::ai::Setup::from_path(path) {
            self.panel = None;
            self.ai = Some(setup);
        } else if let Some(tour) = Tour::from_path(path) {
            self.panel = None;
            self.tour = Some(tour);
        } else {
            return Err("Unknown guide page".into());
        }
        Ok(())
    }

    fn tour_mark(&mut self, target: TourTarget, rect: Rect) {
        if let Some(tour) = &mut self.tour {
            tour.mark(target, rect);
        }
    }

    pub fn reset_defaults(&mut self) {
        self.drawing = DrawingDefaults {
            pins: self.drawing.pins,
            ..Default::default()
        };
    }

    pub fn form_for(&self, kind: ElementKind) -> e6_scene::Form {
        if kind == ElementKind::Ellipse {
            e6_scene::Form::Ellipse
        } else if self.form == e6_scene::Form::Ellipse {
            e6_scene::Form::Rectangle
        } else {
            self.form
        }
    }

    pub fn keyboard_busy(&self) -> bool {
        self.nature.is_some()
            || self.macros.open
            || self.project.is_some()
            || self.renaming
            || (self.panel == Some(DrawerTab::Presentations) && self.navigator.rename.is_some())
            || self.confirm_reset.is_some()
            || self.grid.is_some()
            || self.people_open
            || self.panel == Some(DrawerTab::Library)
            || self.button_editor.is_some()
            || self.tour.is_some()
            || self.ai.is_some()
    }

    pub fn note_color(&self) -> u32 {
        self.drawing.sticky
    }

    pub(super) fn toggle(&mut self, tab: DrawerTab) {
        self.panel = if self.panel == Some(tab) {
            None
        } else {
            Some(tab)
        };
    }

    fn help_button(&mut self, ui: &mut Ui) {
        let open = self.panel == Some(DrawerTab::Help);
        let halo = ui.painter().add(egui::Shape::Noop);
        let button = glyph(ui, Icon::Help, "Help", open, 36.);
        if button.clicked() {
            self.toggle(DrawerTab::Help);
        }
        self.help_seen |= open || button.clicked();
        if self.help_seen
            || self.reduced_motion
            || self.system_reduced_motion
            || self.panel == Some(DrawerTab::Library)
            || !ui.memory(|m| m.is_above_modal_layer(ui.layer_id()))
        {
            return;
        }

        // eframe supplies performance.now() in seconds on the web. Time spent
        // in a background tab or presentation counts toward the same deadline.
        let pulse = help_pulse(ui.input(|i| i.time));
        if pulse > 0. {
            let color = if self.dark {
                Color32::from_rgb(172, 159, 255)
            } else {
                ACCENT
            };
            let glow = egui::epaint::RectShape::filled(
                button.rect.shrink(4.),
                14.,
                color.gamma_multiply(0.7 * pulse),
            )
            .with_blur_width(10.);
            ui.painter().set(halo, glow);
            ui.ctx()
                .request_repaint_after(web_time::Duration::from_millis(80));
        }
    }

    pub fn draw(&mut self, ctx: &Context, view: &BoardView<'_>) -> HudCommand {
        if let Some(tour) = &mut self.tour {
            tour.begin_frame(view);
        }
        if self.panel != Some(DrawerTab::Presentations) {
            self.navigator.rename = None;
        }
        crate::diagram::begin_tool_frame(ctx);
        let mut cmd = HudCommand::None;
        let size = ctx.content_rect().size();
        // The hosted account control is a DOM link or disclosure beside this bar.
        let account_space = if view.hosted_account { 52. } else { 0. };
        let toolbar_width = size.x - account_space;
        let compact = toolbar_width < 740. || compact_landscape(size);
        let show_decks = toolbar_width >= 460.;
        let hud = view.hud;
        let a = view.available;
        if self.confirm_reset.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.confirm_reset = None;
        }
        if self.renaming && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.renaming = false;
        }
        bar(ctx, "board", Align2::LEFT_TOP, vec2(12., 12.), |ui| {
            ui.horizontal(|ui| {
                if !compact {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(35.), Sense::hover());
                    icons::paint(ui.painter(), r, Icon::Logo, ACCENT);
                    ui.label(
                        egui::RichText::new("e6paint")
                            .size(18.)
                            .strong()
                            .color(ui.visuals().text_color()),
                    );
                    ui.add_space(4.);
                    ui.separator();
                }
                let width = if compact {
                    (toolbar_width - if show_decks { 384. } else { 346. }).clamp(32., 135.)
                } else {
                    let controls = if view.hosted_account { 678. } else { 650. };
                    (toolbar_width - controls).clamp(64., 228.)
                };
                if self.renaming {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.new_title)
                            .desired_width(width)
                            .char_limit(96),
                    );
                    if response.lost_focus() {
                        self.renaming = false;
                        if !self.new_title.trim().is_empty() {
                            cmd = HudCommand::Rename;
                        }
                    } else {
                        response.request_focus();
                    }
                } else if ui
                    .add_enabled_ui(!view.read_only, |ui| {
                        let title = egui::RichText::new(&hud.title).size(14.).strong();
                        let text_width = ui
                            .painter()
                            .layout_no_wrap(
                                hud.title.clone(),
                                egui::FontId::proportional(14.),
                                ui.visuals().text_color(),
                            )
                            .size()
                            .x;
                        ui.add_sized(
                            vec2((text_width + 22.).min(width), 32.),
                            egui::Button::new(title).frame(false).truncate(),
                        )
                    })
                    .inner
                    .on_hover_text("Rename board")
                    .clicked()
                {
                    self.new_title = hud.title.clone();
                    self.renaming = true;
                }
                let menu = glyph(ui, Icon::Menu, "Main menu", false, 32.);
                self.tour_mark(TourTarget::Menu, menu.rect);
                egui::Popup::menu(&menu).show(|ui| {
                    ui.set_min_width(196.);
                    let file_button = |label| {
                        egui::Button::new(label)
                            .min_size(vec2(196., 32.))
                            .frame(false)
                    };
                    if ui.add(file_button("Save board file…")).clicked() {
                        cmd = HudCommand::SaveBoardFile;
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            !view.in_room && !view.read_only,
                            file_button("Open board file…"),
                        )
                        .on_disabled_hover_text("Open files from a local board")
                        .clicked()
                    {
                        self.confirm_reset = Some(HudCommand::OpenBoardFile);
                        ui.close();
                    }
                    if ui
                        .add_enabled(!view.read_only, file_button("Upload image…"))
                        .clicked()
                    {
                        cmd = HudCommand::InsertImage;
                        ui.close();
                    }
                    ui.separator();
                    if view.temporary_demo
                        && !view.read_only
                        && ui.button("Keep editable copy").clicked()
                    {
                        cmd = HudCommand::KeepDemoCopy;
                        ui.close();
                    }
                    if view.demo_save_failed
                        && !view.read_only
                        && ui.button("Retry saving demo copy").clicked()
                    {
                        cmd = HudCommand::KeepDemoCopy;
                        ui.close();
                    }
                    ui.menu_button("Export", |ui| {
                        for (label, c) in [
                            ("SVG (cmd/ctrl+E)", HudCommand::ExportSvg),
                            ("PNG (cmd/ctrl+shift+E)", HudCommand::ExportPng),
                            (
                                "PDF",
                                HudCommand::ExportArtwork(ArtworkTarget::Board, ExportFormat::Pdf),
                            ),
                            ("JSON", HudCommand::ExportJson),
                        ] {
                            if ui.button(label).clicked() {
                                cmd = c;
                            }
                        }
                        if !view.selection.is_empty() {
                            artwork_menu(ui, "Selection", ArtworkTarget::Selection, &mut cmd);
                        }
                        if view.selection.len() == 1
                            && let Some(frame) = view.elements.iter().find(|e| {
                                e.kind == ElementKind::Frame
                                    && !e.hidden
                                    && view.selection.contains(e.id)
                            })
                        {
                            artwork_menu(ui, "Scene", ArtworkTarget::Scene(frame.id), &mut cmd);
                            if e6_editor::catalog::story_key(frame).is_some() {
                                artwork_menu(
                                    ui,
                                    "Presentation",
                                    ArtworkTarget::Presentation(frame.id),
                                    &mut cmd,
                                );
                            }
                        }
                    });
                    if ui.button("Work area · Create & browse").clicked() {
                        self.panel = Some(DrawerTab::WorkArea);
                        ui.close();
                    }
                    if ui.button("Find on board").clicked() {
                        self.search.clear();
                        self.focus_search = true;
                        self.panel = Some(DrawerTab::Layers);
                        ui.close();
                    }
                    ui.menu_button("View", |ui| self.view_options(ui, a, &mut cmd));
                    ui.add_enabled_ui(!view.read_only, |ui| {
                        if ui
                            .button(if a.sketch {
                                "Use clean outlines"
                            } else {
                                "Use sketch outlines"
                            })
                            .clicked()
                        {
                            cmd = HudCommand::ToggleSketch;
                        }
                        if ui.button("Diagram code").clicked() {
                            self.panel = Some(DrawerTab::Code);
                        }
                        if !view.in_room && !view.temporary_demo {
                            ui.separator();
                            if ui.button("Reset board…").clicked() {
                                self.confirm_reset = Some(HudCommand::Reset);
                                ui.close();
                            }
                        }
                    });
                    if !view.read_only && ui.button("Reset drawing defaults").clicked() {
                        self.reset_defaults();
                    }
                    if ui.button("Tutorial").clicked() {
                        cmd = HudCommand::Tutorial;
                        ui.close();
                    }
                    if ui.button("AI setup").clicked() {
                        cmd = HudCommand::Ai;
                        ui.close();
                    }
                    if ui.button("Help and keyboard shortcuts").clicked() {
                        self.panel = Some(DrawerTab::Help);
                    }
                });
                if !view.read_only && toolbar_width >= 380. {
                    ui.separator();
                    let diagrams = glyph(ui, Icon::Diagram, "Diagrams", false, 34.);
                    egui::Popup::menu(&diagrams)
                        .frame(surface(ui.ctx(), 10))
                        .gap(10.)
                        .show(|ui| {
                            ui.set_width(228.);
                            ui.strong("Start a diagram");
                            if let Some(template) = crate::diagram::starters(ui) {
                                self.panel = None;
                                cmd = HudCommand::Panel(PanelAction::Insert(
                                    LibraryEntry::Diagram(template),
                                ));
                                ui.close();
                            }
                            ui.separator();
                            if item(ui, Icon::Code, "Diagram code", false) {
                                self.panel = Some(DrawerTab::Code);
                                ui.close();
                            }
                        });
                }
                if toolbar_width >= 670. {
                    self.learning_buttons(ui, &mut cmd);
                }
            });
        });
        bar(
            ctx,
            "collaboration",
            Align2::RIGHT_TOP,
            vec2(-12. - account_space, 12.),
            |ui| {
                ui.horizontal(|ui| {
                    let side = if compact { 28. } else { 34. };
                    if !view.hosted_account || toolbar_width >= 335. {
                        self.help_button(ui);
                    }
                    let project_shortcut =
                        cfg!(target_arch = "wasm32") && view.multiplayer && toolbar_width >= 1040.;
                    if project_shortcut {
                        project_button(ui, self.projecting, &mut cmd);
                    }
                    if show_decks {
                        self.presentations(ui, side);
                    }
                    if glyph(
                        ui,
                        Icon::Scenes,
                        "Scenes, triggers and scripts",
                        self.panel == Some(DrawerTab::Scenes),
                        side,
                    )
                    .clicked()
                    {
                        self.toggle(DrawerTab::Scenes);
                    }
                    if !view.in_room && !view.temporary_demo && !view.read_only {
                        let trash = trash_button(ui, side);
                        self.tour_mark(TourTarget::Trash, trash.rect);
                        if trash.clicked() {
                            self.confirm_reset = Some(HudCommand::ClearLocal);
                        }
                    }
                    let (icon, label) = if self.dark {
                        (Icon::Sun, "Switch to light mode")
                    } else {
                        (Icon::Moon, "Switch to dark mode")
                    };
                    if glyph(ui, icon, label, false, side).clicked() {
                        cmd = HudCommand::ToggleTheme;
                    }
                    if !compact {
                        let timer = glyph(ui, Icon::Clock, "Timer", self.timer.is_some(), 34.);
                        let now = web_time::Instant::now();
                        if let Some(end) = self.timer {
                            let seconds = end.saturating_duration_since(now).as_secs();
                            ui.label(format!("{:02}:{:02}", seconds / 60, seconds % 60));
                        }
                        egui::Popup::menu(&timer).show(|ui| {
                            if self.timer.is_some() {
                                if ui.button("Stop timer").clicked() {
                                    self.timer = None;
                                }
                            } else {
                                if self.minutes == 0 {
                                    self.minutes = 5;
                                }
                                ui.add(
                                    egui::DragValue::new(&mut self.minutes)
                                        .range(1..=90)
                                        .suffix(" min"),
                                );
                                if ui.button("Start timer").clicked() {
                                    self.timer = Some(
                                        now + web_time::Duration::from_secs(
                                            u64::from(self.minutes) * 60,
                                        ),
                                    );
                                }
                            }
                        });
                        if glyph(
                            ui,
                            Icon::Tool(Tool::Comment),
                            "Comments",
                            self.panel == Some(DrawerTab::Comments),
                            34.,
                        )
                        .clicked()
                        {
                            self.toggle(DrawerTab::Comments);
                        }
                        if view.multiplayer
                            && glyph(
                                ui,
                                Icon::People,
                                "People on this board",
                                self.people_open,
                                34.,
                            )
                            .clicked()
                        {
                            self.people_open = true;
                            self.profile_name = view.local_name.to_owned();
                        }
                        ui.separator();
                    }
                    ui.add_enabled_ui(a.can_present, |ui| {
                        let present = glyph(ui, Icon::Play, "Present", false, 34.);
                        self.tour_mark(TourTarget::Present, present.rect);
                        if present
                            .on_disabled_hover_text("Create a frame to present")
                            .clicked()
                        {
                            cmd = HudCommand::Present;
                        }
                    });
                    #[cfg(not(target_arch = "wasm32"))]
                    if glyph(
                        ui,
                        Icon::Share,
                        if self.mcp_recent {
                            "Recent MCP activity · Manage servers"
                        } else {
                            "Servers and MCP status"
                        },
                        self.mcp_recent || self.servers_open,
                        34.,
                    )
                    .clicked()
                    {
                        self.servers_open = !self.servers_open;
                    }
                    if !view.multiplayer {
                        let project = project_button(ui, self.projecting, &mut cmd);
                        self.tour_mark(TourTarget::Share, project);
                        return;
                    }
                    let share = glyph(ui, Icon::Share, "Share", true, 34.);
                    self.tour_mark(TourTarget::Share, share.rect);
                    egui::Popup::menu(&share).show(|ui| {
                        ui.set_min_width(164.);
                        if cfg!(target_arch = "wasm32") {
                            if (!view.in_room || view.can_share_edit)
                                && !view.read_only
                                && ui
                                    .button("Share edit link")
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                            {
                                cmd = HudCommand::ShareEdit;
                            }
                            if ui
                                .add_enabled(a.can_share_view, egui::Button::new("Share view link"))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                cmd = HudCommand::ShareView;
                            }
                            if view.can_share_admin && ui.button("Share admin link").clicked() {
                                cmd = HudCommand::ShareAdmin;
                            }
                            if view.in_room {
                                ui.label(format!("Your access · {}", view.role));
                                if let Some(name) = view.owner_name {
                                    ui.label(format!("Owned by {name}"));
                                }
                                if ui.button("People on this board").clicked() {
                                    self.people_open = true;
                                    self.profile_name = view.local_name.to_owned();
                                    ui.close();
                                }
                            }
                            if !project_shortcut {
                                ui.separator();
                                if ui
                                    .button(if self.projecting {
                                        "Manage projection…"
                                    } else {
                                        "Project to a display…"
                                    })
                                    .clicked()
                                {
                                    cmd = HudCommand::Project;
                                    ui.close();
                                }
                            }
                        } else {
                            ui.label("Live links are available in the web app.");
                            if ui.button("Export SVG").clicked() {
                                cmd = HudCommand::ExportSvg;
                            }
                        }
                    });
                });
            },
        );
        if toolbar_width < 670.
            && (self.tour.is_some()
                || self.panel.is_none()
                    && view.selection_rect.is_none()
                    && matches!(view.active, Tool::Select | Tool::Pan))
        {
            bar(
                ctx,
                "tutorial entry",
                Align2::LEFT_TOP,
                vec2(12., 65.),
                |ui| {
                    ui.horizontal(|ui| self.learning_buttons(ui, &mut cmd));
                },
            );
        }
        self.work_button(ctx, view, &mut cmd);
        if !view.read_only {
            if ctx.content_rect().width() >= 810.
                && !crate::compact_landscape(ctx.content_rect().size())
            {
                bar(
                    ctx,
                    "code tools",
                    Align2::LEFT_BOTTOM,
                    vec2(160., -12.),
                    |ui| {
                        ui.horizontal(|ui| {
                            self.macros.console.button(ui, 36.);
                            self.workspace.button(ui, 36.);
                        });
                    },
                );
            }
            if !self.macros.open {
                self.workspace.show(ctx, view, &mut self.work_action);
            }
            self.macros.show(ctx);
        }
        if view.read_only {
            self.project = None;
        } else if let Some(editor) = &mut self.project {
            editor.show(ctx);
        }
        let navigation_width = self.navigation(ctx, view, &mut cmd);
        if !view.read_only {
            self.rail(ctx, view, &mut cmd, navigation_width);
        }
        if self.panel == Some(DrawerTab::Library) {
            self.gallery(ctx, &mut cmd, account_space);
        } else if self.panel.is_some() {
            self.inspector(ctx, view, &mut cmd);
        } else if !view.read_only && size.y >= 260. {
            if view.selection_rect.is_some() {
                self.selection_bar(ctx, view, &mut cmd);
            } else if matches!(
                view.active,
                Tool::Sticky
                    | Tool::Rect
                    | Tool::Ellipse
                    | Tool::Line
                    | Tool::Connector
                    | Tool::Pen
                    | Tool::Bezier
                    | Tool::Eraser
            ) {
                bar(
                    ctx,
                    "drawing",
                    Align2::CENTER_TOP,
                    vec2(if size.x < 540. { 30. } else { 0. }, 68.),
                    |ui| {
                        ui.horizontal(|ui| {
                            if view.active == Tool::Sticky {
                                if size.x >= 480. {
                                    let (r, _) =
                                        ui.allocate_exact_size(Vec2::splat(32.), Sense::hover());
                                    icons::paint(
                                        ui.painter(),
                                        r,
                                        Icon::Tool(Tool::Sticky),
                                        ui.visuals().text_color(),
                                    );
                                    ui.separator();
                                }
                                ui.allocate_ui(vec2(182., 34.), |ui| {
                                    if let Some(c) =
                                        swatches(ui, "Sticky", self.note_color(), &STICKY_COLORS)
                                    {
                                        self.drawing.sticky = c;
                                    }
                                });
                            } else if matches!(view.active, Tool::Pen | Tool::Bezier | Tool::Eraser)
                            {
                                freehand(ui, &mut self.drawing, view, &mut cmd);
                            } else {
                                crate::diagram::ribbon(ui, self, view.active, &mut cmd, a.sketch);
                            }
                        });
                    },
                );
            }
        }
        if toolbar_width >= 1170.
            && self.panel.is_none()
            && view.selection_rect.is_none()
            && !view.read_only
            && view.active == Tool::Select
        {
            let compact_previews = toolbar_width < 1260. || self.timer.is_some();
            bar(
                ctx,
                "gallery previews",
                Align2::CENTER_TOP,
                vec2(
                    (if compact_previews { 0. } else { 40. }) - account_space / 2.,
                    12.,
                ),
                |ui| self.showcase(ui, compact_previews),
            );
        }
        if let Some(editor) = &mut self.grid
            && editor.show(ctx, view, &mut cmd)
        {
            self.grid = None;
        }
        self.button_dialog(ctx, view, &mut cmd);
        self.tab_bar(ctx, view);
        if view.read_only
            || self
                .nature
                .as_mut()
                .is_some_and(|studio| studio.show(ctx, &mut self.work_action))
        {
            self.nature = None;
        }
        self.draw_people(ctx, view, &mut cmd);
        if let Some(notice) = hud.notice.as_deref().or(view.room_save_status) {
            bar(ctx, "notice", Align2::CENTER_BOTTOM, vec2(0., -74.), |ui| {
                ui.set_max_width((size.x - 96.).clamp(96., 440.));
                ui.label(notice);
            });
        }
        if let Some(action) = self.confirm_reset {
            let clear = action == HudCommand::ClearLocal;
            egui::Modal::new(egui::Id::unique("reset")).show(ctx, |ui| {
                ui.set_width((size.x - 64.).clamp(200., 340.));
                let (heading, warning, label) = if clear {
                    ("Clear local data?", concat!("This removes the board, undo history, pins and preferences on this device. ",
                        "You’ll start with a blank board. This cannot be undone."), "Clear local data")
                } else if action == HudCommand::OpenBoardFile {
                    ("Open a board file?", "The file will replace your current board. Save a copy first to keep this work.", "Choose file")
                } else {
                    ("Reset this board?", "The starter board will replace all your work. This cannot be undone.", "Reset")
                };
                ui.heading(heading);
                ui.label(warning);
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm_reset = None;
                    }
                    let button = egui::Button::new(egui::RichText::new(label).color(Color32::WHITE))
                        .fill(Color32::from_rgb(189, 44, 66));
                    if ui.add(button).clicked() {
                        cmd = action;
                        self.confirm_reset = None;
                    }
                });
            });
        }
        if self.ai.as_mut().is_some_and(|setup| setup.show(ctx)) {
            self.ai = None;
        }
        if self.tour.as_mut().is_some_and(|tour| tour.show(ctx, view)) {
            self.tour = None;
            cmd = HudCommand::Tutorial;
        }
        if !matches!(
            self.panel,
            Some(DrawerTab::Scenes | DrawerTab::Presentations | DrawerTab::WorkArea)
        ) && (matches!(
            cmd,
            HudCommand::Panel(PanelAction::Insert(_))
                | HudCommand::Present
                | HudCommand::BeginPresentation(_)
        ) || (matches!(cmd, HudCommand::Focus(_))
            && (self.search.trim().is_empty() || size.x < 620.)))
        {
            self.panel = None;
        }
        cmd
    }

    fn learning_buttons(&mut self, ui: &mut Ui, cmd: &mut HudCommand) {
        if super::tutorial::button(ui) {
            self.panel = None;
            *cmd = HudCommand::Tutorial;
        }
        let ai = crate::ai::button(ui);
        self.tour_mark(TourTarget::Ai, ai.rect);
        if ai.clicked() {
            *cmd = HudCommand::Ai;
        }
    }

    fn view_options(&mut self, ui: &mut Ui, a: &HudAvailability, cmd: &mut HudCommand) {
        if ui.button("Fit to screen").clicked() {
            *cmd = HudCommand::Fit;
        }
        if ui.button("Actual size · 100%").clicked() {
            *cmd = HudCommand::ActualSize;
        }
        if ui
            .button(if a.show_grid {
                "Hide grid"
            } else {
                "Show grid"
            })
            .clicked()
        {
            *cmd = HudCommand::ToggleGrid;
        }
        if ui.selectable_label(self.minimap, "Minimap").clicked() {
            *cmd = HudCommand::ToggleMinimap;
        }
        ui.checkbox(&mut self.reduced_motion, "Reduce motion");
    }

    fn draw_people(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) {
        if !self.people_open {
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("board people")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 52.).clamp(170., 340.));
            ui.horizontal(|ui| {
                ui.heading("People on this board");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Done").clicked() {
                        self.people_open = false;
                    }
                });
            });
            if !view.in_room {
                ui.label(if cfg!(target_arch = "wasm32") {
                    "Share this board to work together."
                } else {
                    "Live rooms are available in the web app."
                });
                return;
            }
            ui.label(format!("You · {}", view.role));
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile_name)
                        .hint_text("Display name")
                        .char_limit(40)
                        .desired_width(160.),
                );
                if ui
                    .add_enabled(
                        !self.profile_name.trim().is_empty()
                            && self.profile_name.trim() != view.local_name,
                        egui::Button::new("Save name"),
                    )
                    .clicked()
                {
                    *cmd = HudCommand::RenameProfile;
                }
            });
            ui.separator();
            if view.people.is_empty() {
                ui.label("No one else is on this board.");
            }
            egui::ScrollArea::vertical()
                .max_height(240.)
                .show(ui, |ui| {
                    for person in view.people {
                        ui.horizontal(|ui| {
                            ui.label(&person.name);
                            ui.weak(person.role);
                            if person.has_pointer && ui.small_button("Find pointer").clicked() {
                                self.pointer_target = Some(person.peer.clone());
                                self.people_open = false;
                                *cmd = HudCommand::FindPointer;
                            }
                        });
                    }
                });
        });
        if modal.should_close() {
            self.people_open = false;
        }
    }

    fn rail(
        &mut self,
        ctx: &Context,
        view: &BoardView<'_>,
        cmd: &mut HudCommand,
        navigation_width: f32,
    ) {
        use DrawerTab as D;
        let size = ctx.content_rect().size();
        let horizontal = compact_landscape(size);
        let count = 12. + self.drawing.pins.tools().count() as f32;
        let (anchor, offset, scroll, side, available) = if horizontal {
            // Reserve the measured zoom controls plus both margins and a gutter.
            let width = (size.x - navigation_width - 34.).max(80.);
            let side = ((width - 56.) / count).clamp(28., 38.);
            (
                Align2::LEFT_BOTTOM,
                vec2(12., -12.),
                egui::ScrollArea::horizontal().max_width(width),
                side,
                vec2(width, side + 12.),
            )
        } else {
            let height = (size.y - 140.).max(80.);
            let side = ((height - 55.) / count).clamp(30., 39.);
            (
                Align2::LEFT_CENTER,
                vec2(12., 0.),
                egui::ScrollArea::vertical().max_height(height),
                side,
                vec2(side + 12., height),
            )
        };
        let active = view.active;
        let tools = [
            (
                Icon::Tool(Tool::Select),
                "Select   V",
                None,
                Some(Tool::Select),
            ),
            (Icon::Templates, "Templates", Some(D::Library), None),
            (
                Icon::Tool(Tool::Sticky),
                "Sticky note   N",
                None,
                Some(Tool::Sticky),
            ),
            (Icon::Tool(Tool::Text), "Text   T", None, Some(Tool::Text)),
            (
                Icon::Shapes,
                "Shapes and lines   S",
                None,
                Some(if self.form == e6_scene::Form::Ellipse {
                    Tool::Ellipse
                } else {
                    Tool::Rect
                }),
            ),
            (Icon::Tool(Tool::Pen), "Pen — 3", None, Some(Tool::Pen)),
            (
                Icon::Tool(Tool::Frame),
                "Frame — 9",
                None,
                Some(Tool::Frame),
            ),
            (Icon::Sticker, "Emoji & stickers", Some(D::Stickers), None),
            (
                Icon::Tool(Tool::Comment),
                "Comment   C",
                None,
                Some(Tool::Comment),
            ),
            (Icon::More, "More tools", Some(D::Tools), None),
        ];
        egui::Area::new(egui::Id::unique(("rail", horizontal)))
            .anchor(anchor, offset)
            .default_size(Vec2::ZERO)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(2., 2.);
                ui.set_max_size(available);
                scroll.auto_shrink([true, true]).show(ui, |ui| {
                    let mut contents = |ui: &mut Ui| {
                        surface(ui.ctx(), 5).show(ui, |ui| {
                            for (icon, label, panel, tool) in tools {
                                let on = match icon {
                                    Icon::Tool(t) => {
                                        t == active
                                            || (t == Tool::Pen
                                                && matches!(active, Tool::Bezier | Tool::Eraser))
                                    }
                                    Icon::Shapes => matches!(
                                        active,
                                        Tool::Rect | Tool::Ellipse | Tool::Line | Tool::Connector
                                    ),
                                    _ => self.panel.is_some() && self.panel == panel,
                                };
                                let sense = if matches!(
                                    tool,
                                    Some(
                                        Tool::Sticky
                                            | Tool::Text
                                            | Tool::Rect
                                            | Tool::Ellipse
                                            | Tool::Frame
                                            | Tool::Comment
                                    )
                                ) {
                                    Sense::click_and_drag()
                                } else {
                                    Sense::click()
                                };
                                let button = glyph_with_sense(ui, icon, label, on, side, sense);
                                if icon == Icon::Shapes {
                                    self.tour_mark(TourTarget::Drawing, button.rect);
                                } else if icon == Icon::Templates {
                                    self.tour_mark(TourTarget::Templates, button.rect);
                                }
                                // The rail doubles as a preview of the next mark.
                                let sample = match tool {
                                    Some(Tool::Sticky) => Some(self.note_color()),
                                    Some(Tool::Text) => self.drawing.label_color,
                                    Some(Tool::Rect | Tool::Ellipse)
                                        if self.drawing.fill >> 24 != 0 =>
                                    {
                                        Some(self.drawing.fill)
                                    }
                                    Some(Tool::Pen) => Some(self.drawing.pen.color),
                                    _ => None,
                                };
                                if let Some(color) = sample {
                                    let center = button.rect.center_bottom() - vec2(0., 3.5);
                                    let swatch = Rect::from_center_size(center, vec2(18., 3.5));
                                    ui.painter().rect_filled(swatch, 2., rgb(color));
                                    ui.painter().rect_stroke(
                                        swatch,
                                        2.,
                                        Stroke::new(
                                            0.7,
                                            if on {
                                                Color32::WHITE
                                            } else {
                                                Color32::from_black_alpha(42)
                                            },
                                        ),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                                if button.dragged()
                                    && let Some(pos) = button.interact_pointer_pos()
                                {
                                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                    let painter = ctx.layer_painter(egui::LayerId::new(
                                        egui::Order::Tooltip,
                                        egui::Id::unique("placement_preview"),
                                    ));
                                    let rect = Rect::from_min_size(pos, Vec2::splat(side));
                                    painter.rect_filled(
                                        rect,
                                        7.,
                                        ui.visuals().widgets.hovered.weak_bg_fill,
                                    );
                                    icons::paint(&painter, rect, icon, ACCENT);
                                }
                                if sense.senses_drag()
                                    && let Some(pos) = crate::diagram::dropped(ui, &button)
                                    && let Some(tool) = tool
                                {
                                    if self.panel != Some(DrawerTab::Presentations) {
                                        self.panel = None;
                                    }
                                    self.dropped_at = Some(pos);
                                    *cmd = HudCommand::Tool(tool);
                                }
                                if button.clicked() {
                                    if let Some(tab) = panel {
                                        self.toggle(tab);
                                    } else if self.panel != Some(DrawerTab::Presentations) {
                                        self.panel = None;
                                    }
                                    if let Some(t) = tool {
                                        *cmd = HudCommand::Tool(if t == active {
                                            Tool::Select
                                        } else {
                                            t
                                        });
                                    }
                                }
                                if icon == Icon::Shapes {
                                    for pin in self.drawing.pins.tools() {
                                        pin.button(ui, self, active, cmd, side, true);
                                    }
                                }
                            }
                        });
                        ui.add_space(6.);
                        surface(ui.ctx(), 5).show(ui, |ui| {
                            for (icon, name, enabled, command) in [
                                (
                                    Icon::Undo,
                                    "Undo",
                                    view.available.can_undo,
                                    HudCommand::Undo,
                                ),
                                (
                                    Icon::Redo,
                                    "Redo",
                                    view.available.can_redo,
                                    HudCommand::Redo,
                                ),
                            ] {
                                ui.add_enabled_ui(enabled, |ui| {
                                    if glyph(ui, icon, name, false, side).clicked() {
                                        *cmd = command;
                                    }
                                });
                            }
                        });
                    };
                    if horizontal {
                        ui.horizontal(contents);
                    } else {
                        contents(ui);
                    }
                });
            });
    }

    fn navigation(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) -> f32 {
        let mut width = 0.;
        let size = ctx.content_rect().size();
        let fold_zoom = size.x < 380. || (compact_landscape(size) && size.x < 760.);
        let side = if size.x < 400. || fold_zoom { 28. } else { 34. };
        bar(
            ctx,
            "navigation",
            Align2::RIGHT_BOTTOM,
            vec2(-12., -12.),
            |ui| {
                ui.horizontal(|ui| {
                    if !view.read_only
                        && glyph(
                            ui,
                            Icon::Tool(Tool::Pan),
                            "Hand   H",
                            view.active == Tool::Pan,
                            side,
                        )
                        .clicked()
                    {
                        *cmd = HudCommand::Tool(if view.active == Tool::Pan {
                            Tool::Select
                        } else {
                            Tool::Pan
                        });
                        self.panel = None;
                    }
                    if !(fold_zoom && size.x < 620.)
                        && glyph(ui, Icon::Map, "Minimap", self.minimap, side).clicked()
                    {
                        *cmd = HudCommand::ToggleMinimap;
                    }
                    if glyph(
                        ui,
                        Icon::Layers,
                        "Frames and layers",
                        self.panel == Some(DrawerTab::Layers),
                        side,
                    )
                    .clicked()
                    {
                        self.toggle(DrawerTab::Layers);
                    }
                    ui.separator();
                    if !fold_zoom && glyph(ui, Icon::Minus, "Zoom out", false, side).clicked() {
                        *cmd = HudCommand::Zoom(1. / 1.2);
                    }
                    let zoom = ui.add(
                        egui::Button::new(format!("{:.0}%", view.hud.zoom * 100.))
                            .min_size(vec2(50., side))
                            .frame(false),
                    );
                    let zoom = zoom.on_hover_text("Zoom and view options");
                    self.tour_mark(TourTarget::Navigation, zoom.rect);
                    egui::Popup::menu(&zoom).show(|ui| {
                        if fold_zoom {
                            ui.horizontal(|ui| {
                                if glyph(ui, Icon::Minus, "Zoom out", false, 34.).clicked() {
                                    *cmd = HudCommand::Zoom(1. / 1.2);
                                }
                                if glyph(ui, Icon::Plus, "Zoom in", false, 34.).clicked() {
                                    *cmd = HudCommand::Zoom(1.2);
                                }
                            });
                        }
                        self.view_options(ui, view.available, cmd);
                    });
                    if fold_zoom {
                        return;
                    }
                    if glyph(ui, Icon::Plus, "Zoom in", false, side).clicked() {
                        *cmd = HudCommand::Zoom(1.2);
                    }
                    if glyph(ui, Icon::Fit, "Fit to screen", false, side).clicked() {
                        *cmd = HudCommand::Fit;
                    }
                });
                width = ui.min_rect().width() + 12.;
            },
        );
        width
    }
    fn find_field(
        &mut self,
        ui: &mut Ui,
        view: &BoardView<'_>,
        comments: bool,
        cmd: &mut HudCommand,
    ) {
        let id = egui::Id::unique("board search");
        if self.focus_search {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let focused = ui.memory(|m| m.has_focus(id));
        let reverse =
            focused && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter));
        let enter = reverse
            || (focused
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)));
        if !egui::Popup::is_any_open(ui.ctx())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            ui.memory_mut(|m| m.surrender_focus(id));
            self.panel = None;
            self.search.clear();
            return;
        }
        ui.horizontal(|ui| {
            let width = ui.available_width() - 40.;
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .id(id)
                    .desired_width(width)
                    .hint_text(if comments {
                        "Find a comment"
                    } else {
                        "Find on board"
                    }),
            );
            if self.focus_search && !ui.is_sizing_pass() {
                field.request_focus();
                self.focus_search = false;
            }
            if !self.search.is_empty()
                && glyph(ui, Icon::Close, "Clear search", false, 26.).clicked()
            {
                self.search.clear();
                ui.memory_mut(|m| m.request_focus(id));
            }
        });
        let query = self.search.trim().to_lowercase();
        if query.is_empty() {
            return;
        }
        let matches: Vec<_> = view
            .elements
            .iter()
            .rev()
            .filter(|e| {
                !e.hidden
                    && (!comments || e.kind == ElementKind::Comment)
                    && (layer_name(e).to_lowercase().contains(&query)
                        || e.reference().to_lowercase().contains(&query))
            })
            .map(|e| e.id)
            .collect();
        let n = matches.len();
        if n == 0 {
            return;
        }
        let current = matches.iter().position(|&id| view.selection.contains(id));
        ui.horizontal(|ui| {
            let label =
                current.map_or_else(|| format!("{n} visible"), |i| format!("{} / {n}", i + 1));
            ui.monospace(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let next = glyph(ui, Icon::Down, "Next result   Enter", false, 28.).clicked();
                let previous =
                    glyph(ui, Icon::Up, "Previous result   Shift+Enter", false, 28.).clicked();
                if next || previous || enter {
                    let i = if previous || reverse {
                        (current.unwrap_or(0) + n - 1) % n
                    } else {
                        current.map_or(0, |i| (i + 1) % n)
                    };
                    *cmd = HudCommand::Focus(matches[i]);
                    ui.memory_mut(|m| m.request_focus(id));
                }
            });
        });
    }

    fn inspector(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) {
        use DrawerTab::*;
        let Some(tab) = self.panel else { return };
        let (title, right) = match tab {
            WorkArea => return self.work_panel(ctx, view, cmd),
            Scenes => return self.scene_panel(ctx, view, cmd),
            Presentations => return self.deck_panel(ctx, view, cmd),
            Library => ("Templates", false),
            Shapes => ("Shapes and lines", false),
            Pen => ("Freehand drawing", false),
            Notes => ("Sticky notes", false),
            Stickers => ("Emoji & stickers", false),
            Tools => ("More tools", false),
            Layers => ("Frames and layers", true),
            Code => ("Diagram code", true),
            Comments => ("Comments", true),
            Help => ("Help", true),
        };
        let size = ctx.content_rect().size();
        // Leave the map reachable even while a panel is open.
        let landscape_help = tab == Help && compact_landscape(size);
        let above_map = self.minimap && !landscape_help && (right || size.x < 740.);
        let reserve = if above_map {
            minimap_height(size.y) + 62.
        } else {
            0.
        };
        let pin_top = above_map || matches!(tab, Layers | Comments | Help);
        let align = match (right, pin_top) {
            (true, true) => Align2::RIGHT_TOP,
            (false, true) => Align2::LEFT_TOP,
            (true, false) => Align2::RIGHT_CENTER,
            (false, false) => Align2::LEFT_CENTER,
        };
        let width = if landscape_help {
            (size.x - 52.).min(590.)
        } else {
            (size.x - 120.).clamp(185., if tab == Code { 340. } else { 244. })
        };
        egui::Area::new(egui::Id::unique(("inspector", title, landscape_help)))
            .anchor(
                align,
                vec2(
                    if right { -12. } else { 76. },
                    if pin_top { 68. } else { 0. },
                ),
            )
            .default_width(width + 28.)
            .show(ctx, |ui| {
                surface(ui.ctx(), 12).show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_max_height((size.y - reserve - 154.).max(112.));
                    ui.horizontal(|ui| {
                        ui.strong(egui::RichText::new(title).size(16.));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if glyph(ui, Icon::Close, "Close", false, 26.).clicked() {
                                self.panel = None;
                            }
                        });
                    });
                    ui.separator();
                    if tab == Help {
                        if help_body(ui, view, landscape_help, (size.y - reserve - 205.).max(60.)) {
                            self.panel = None;
                            *cmd = HudCommand::Tutorial;
                        }
                        return;
                    }
                    let searching = matches!(tab, Layers | Comments);
                    if searching {
                        self.find_field(ui, view, tab == Comments, cmd);
                    }
                    egui::ScrollArea::vertical()
                        .id_salt((title, searching && !self.search.is_empty()))
                        .max_height((size.y - reserve - 220.).max(60.))
                        .show(ui, |ui| match tab {
                            Scenes | Presentations | WorkArea | Help => {}
                            Library => {
                                if let Some(action) = draw_library_content(ui) {
                                    *cmd = HudCommand::Panel(action);
                                    self.panel = None;
                                }
                            }
                            Notes => {
                                if let Some(c) =
                                    swatches(ui, "Sticky", self.note_color(), &STICKY_COLORS)
                                {
                                    self.drawing.sticky = c;
                                    *cmd = HudCommand::Tool(Tool::Sticky);
                                    self.panel = None;
                                }
                            }
                            Shapes | Pen => {
                                if tab == Shapes {
                                    crate::diagram::picker(ui, self, view.active, cmd);
                                } else {
                                    for (tool, name) in
                                        [(Tool::Pen, "Pen   P"), (Tool::Eraser, "Eraser   E")]
                                    {
                                        if item(ui, Icon::Tool(tool), name, view.active == tool) {
                                            *cmd = HudCommand::Tool(tool);
                                        }
                                    }
                                    ui.separator();
                                    pen_settings(ui, &mut self.drawing.pen);
                                }
                                if ui
                                    .selectable_label(view.available.sketch, "Sketch outlines")
                                    .clicked()
                                {
                                    *cmd = HudCommand::ToggleSketch;
                                }
                            }
                            Stickers => {
                                if let Some(entry)=crate::emoji::picker(ui) {
                                    *cmd=HudCommand::Panel(PanelAction::Insert(entry));
                                    self.panel=None;
                                }
                                ui.strong("Paper stickers");
                                ui.horizontal_wrapped(|ui| {
                                    for (stamp, col) in [
                                        ('★', 0xFFEE_9800),
                                        ('♥', 0xFFE0_446A),
                                        ('✓', 0xFF20_9170),
                                        ('!', 0xFF58_4DDD),
                                        ('?', 0xFF38_6BDC),
                                    ] {
                                        if ui
                                            .button(
                                                egui::RichText::new(stamp.to_string())
                                                    .size(24.)
                                                    .color(rgb(col)),
                                            )
                                            .clicked()
                                        {
                                            *cmd = HudCommand::Panel(PanelAction::Insert(
                                                LibraryEntry::Stamp(stamp, col),
                                            ));
                                        }
                                    }
                                });
                            }
                            Tools => {
                                for (icon, label, c) in [
                                    (
                                        Icon::Tool(Tool::Image),
                                        "Upload image",
                                        HudCommand::InsertImage,
                                    ),
                                    (Icon::Code, "Diagram code", HudCommand::None),
                                    (
                                        Icon::Tool(Tool::Pan),
                                        "Hand   H",
                                        HudCommand::Tool(Tool::Pan),
                                    ),
                                ] {
                                    if item(ui, icon, label, false) {
                                        self.panel = (icon == Icon::Code).then_some(Code);
                                        *cmd = c;
                                    }
                                }
                            }
                            Code => {
                                let action = draw_code_content(ui, &mut self.code);
                                if action != CodeAction::None {
                                    *cmd = HudCommand::Code(action);
                                }
                            }
                            Comments | Layers => {
                                let query = self.search.trim().to_lowercase();
                                if tab == Layers && query.is_empty() {
                                    let mut frames: Vec<_> = view
                                        .elements
                                        .iter()
                                        .filter(|e| e.kind == ElementKind::Frame && !e.hidden)
                                        .collect();
                                    frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
                                    if !frames.is_empty() {
                                        ui.horizontal(|ui| {
                                            ui.strong("Presentation path");
                                            if glyph(
                                                ui,
                                                Icon::Map,
                                                "Presentation overview",
                                                false,
                                                30.,
                                            )
                                            .clicked()
                                            {
                                                *cmd = HudCommand::Overview;
                                            }
                                        });
                                    }
                                    for (index, e) in frames.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            if glyph(
                                                ui,
                                                Icon::Play,
                                                "Present from here",
                                                false,
                                                26.,
                                            )
                                            .clicked()
                                            {
                                                *cmd = HudCommand::BeginPresentation(index);
                                            }
                                            if !view.read_only {
                                                for (dir, icon, label, enabled) in [
                                                    (-1, Icon::Up, "Move frame earlier", index > 0),
                                                    (
                                                        1,
                                                        Icon::Down,
                                                        "Move frame later",
                                                        index + 1 < frames.len(),
                                                    ),
                                                ] {
                                                    if ui
                                                        .add_enabled_ui(enabled, |ui| {
                                                            glyph(ui, icon, label, false, 26.)
                                                        })
                                                        .inner
                                                        .clicked()
                                                    {
                                                        *cmd = HudCommand::OrderFrame(e.id, dir);
                                                    }
                                                }
                                            }
                                            let name = if e.text.is_empty() {
                                                format!("Frame {}", index + 1)
                                            } else {
                                                e.text.clone()
                                            };
                                            if ui
                                                .add(egui::Button::new(&name).truncate())
                                                .on_hover_text(format!("Focus on {name}"))
                                                .clicked()
                                            {
                                                *cmd = HudCommand::Focus(e.id);
                                            }
                                        });
                                    }
                                    ui.separator();
                                } else if tab == Comments
                                    && !view.read_only
                                    && glyph(
                                        ui,
                                        Icon::Tool(Tool::Comment),
                                        "Add comment",
                                        false,
                                        30.,
                                    )
                                    .clicked()
                                {
                                    *cmd = HudCommand::Tool(Tool::Comment);
                                    self.panel = None;
                                }
                                let mut count = 0;
                                for e in
                                    view.elements.iter().rev().filter(|e| {
                                        tab != Comments || e.kind == ElementKind::Comment
                                    })
                                {
                                    let name = layer_name(e);
                                    if !name.to_lowercase().contains(&query)
                                        && !e.reference().to_lowercase().contains(&query)
                                    {
                                        continue;
                                    }
                                    count += 1;
                                    ui.push_id(e.id.raw(), |ui| {
                                        ui.horizontal(|ui| {
                                            if !view.read_only
                                                && glyph(
                                                    ui,
                                                    Icon::Visibility(!e.hidden),
                                                    if e.hidden {
                                                        "Show layer"
                                                    } else {
                                                        "Hide layer"
                                                    },
                                                    false,
                                                    26.,
                                                )
                                                .clicked()
                                            {
                                                *cmd = HudCommand::Panel(
                                                    PanelAction::ToggleHidden(e.id),
                                                );
                                            }
                                            if tab == Layers
                                                && !view.read_only
                                                && !e.hidden
                                                && !e.locked
                                            {
                                                let edit = glyph(
                                                    ui,
                                                    Icon::Code,
                                                    &format!("Rename {}", e.reference()),
                                                    false,
                                                    26.,
                                                );
                                                egui::Popup::menu(&edit).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                                                    if let Some(name) = reference_editor(ui, e) {
                                                        self.name_edit = Some((e.id, name));
                                                    }
                                                });
                                            }
                                            let selected = view.selection.contains(e.id);
                                            let row = ui
                                                .add_enabled(
                                                    !e.hidden,
                                                    egui::Button::selectable(selected, &name)
                                                        .truncate(),
                                                )
                                                .on_hover_text(&name);
                                            if row.clicked() {
                                                *cmd = HudCommand::Focus(e.id);
                                            }
                                            if matches!(cmd, HudCommand::Focus(id) if *id == e.id) {
                                                row.scroll_to_me(None);
                                            }
                                        })
                                    });
                                }
                                if count == 0 {
                                    ui.label("No matches");
                                }
                            }
                        });
                });
            });
    }

    fn selection_bar(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) {
        let size = ctx.content_rect().size();
        let compact = size.x < 890. || compact_landscape(size);
        let selected = view
            .elements
            .iter()
            .filter(|e| view.selection.contains(e.id));
        if let Some(rotation) = view.rotation_angle
            && !view.available.any_selected_locked
        {
            bar(ctx, "rotation", Align2::CENTER_TOP, vec2(0., 68.), |ui| {
                ui.horizontal(|ui| {
                    angle_dial(ui, rotation, cmd);
                    let mut degrees = rotation.to_degrees();
                    if ui
                        .add(
                            egui::DragValue::new(&mut degrees)
                                .speed(0.1)
                                .max_decimals(2)
                                .suffix("°"),
                        )
                        .on_hover_text("Drag to adjust the angle or click to enter degrees")
                        .changed()
                    {
                        *cmd = HudCommand::Rotate(degrees.to_radians() - rotation);
                    }
                    for (icon, label, delta) in [
                        (Icon::Rotate(false), "Rotate −15°", -15_f32.to_radians()),
                        (Icon::Rotate(true), "Rotate +15°", 15_f32.to_radians()),
                        (Icon::Undo, "Reset angle", -rotation),
                    ] {
                        if glyph(ui, icon, label, false, 32.).clicked() {
                            *cmd = HudCommand::Rotate(delta);
                        }
                    }
                    let reset = if view.selection.len() > 1
                        && !selected.clone().next().is_some_and(|first| {
                            first.group.is_some()
                                && selected.clone().all(|e| e.group == first.group)
                        }) {
                        "Reset individual rotation centers"
                    } else {
                        "Reset rotation center"
                    };
                    if glyph(ui, Icon::Pivot, reset, false, 32.).clicked() {
                        *cmd = HudCommand::Pivot(None);
                    }
                    if glyph(
                        ui,
                        Icon::Close,
                        "Return to resize handles (Esc)",
                        false,
                        32.,
                    )
                    .clicked()
                    {
                        *cmd = HudCommand::Tool(Tool::Select);
                    }
                });
            });
            return;
        }
        let multiple = view.selection.len() >= 2;
        let grouped = multiple
            && selected.clone().next().is_some_and(|first| {
                first.group.is_some() && selected.clone().all(|e| e.group == first.group)
            });
        let motion = selected.clone().next().filter(|e| {
            !e.locked
                && view.selection.len() == 1
                && (e.is_node() || e.kind == ElementKind::Frame)
                && view
                    .elements
                    .iter()
                    .any(|f| f.kind == ElementKind::Frame && !f.hidden)
        });
        let slide = motion.and_then(|selected| {
            view.elements.iter().find(|e| {
                e.kind == ElementKind::Frame
                    && !e.locked
                    && !e.hidden
                    && (e.id == selected.id
                        || selected.frame.as_deref() == Some(&format!("el_{}", e.id.raw())))
            })
        });
        let code_slide =
            slide.and_then(|e| super::motion::code_action(&e.script).map(|label| (e, label)));
        let direct = (motion.is_some() && !compact) || code_slide.is_some();
        bar(
            ctx,
            "selection",
            Align2::CENTER_TOP,
            vec2(
                if direct {
                    17.5
                } else if size.x < 540. && !multiple {
                    30.
                } else {
                    0.
                },
                68.,
            ),
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = if size.x < 540. { 1. } else { 3. };
                    if let Some(first) = selected.clone().next()
                        && !view.available.any_selected_locked
                    {
                        if view.selection.len() == 1 {
                            crate::diagram::toolbar(ui, first, cmd, compact);
                        } else {
                            crate::diagram::selection_colors(ui, selected.clone(), cmd);
                            merge_button(ui, view, cmd);
                            if selected.clone().all(|e| e.can_label()) {
                                let sample = selected
                                    .clone()
                                    .find(|e| e.kind != ElementKind::Sticky)
                                    .unwrap_or(first);
                                crate::diagram::typography(ui, sample, cmd, compact);
                            }
                            if view.available.can_group {
                                ui.separator();
                                let (icon, label) = if grouped {
                                    (Icon::Ungroup, "Ungroup")
                                } else {
                                    (Icon::Group, "Group")
                                };
                                if glyph(ui, icon, label, false, 32.).clicked() {
                                    *cmd = if grouped {
                                        HudCommand::Ungroup
                                    } else {
                                        HudCommand::Group
                                    };
                                }
                                if !grouped {
                                    let align =
                                        glyph(ui, Icon::Align, "Align and distribute", false, 32.);
                                    egui::Popup::menu(&align).show(|ui| align_menu(ui, view, cmd));
                                }
                            }
                        }
                        ui.separator();
                    }
                    if !compact
                        && !view.available.any_selected_locked
                        && glyph(ui, Icon::Duplicate, "Duplicate", false, 32.).clicked()
                    {
                        *cmd = HudCommand::Duplicate;
                    }
                    if let Some(frame) = selected.clone().find(|e| e.project.is_some())
                        && !frame.locked
                        && glyph(ui, Icon::Code, "Edit project", true, 32.).clicked()
                    {
                        self.work_action = Some(crate::WorkAction::EditProject(frame.id));
                    }
                    if let Some((slide, label)) = code_slide
                        && glyph(ui, Icon::Code, label, true, 32.).clicked()
                    {
                        self.edit_motion(slide, view);
                    }
                    if !compact
                        && let Some(e) = motion
                        && code_slide.is_none_or(|(slide, _)| slide.id != e.id)
                        && glyph(
                            ui,
                            Icon::Motion,
                            "Camera moves",
                            !e.button.is_empty() || !e.script.is_empty(),
                            32.,
                        )
                        .clicked()
                    {
                        self.edit_motion(e, view);
                    }
                    let more = glyph(ui, Icon::Options, "Arrange", false, 32.);
                    egui::Popup::menu(&more)
                        .frame(surface(ui.ctx(), 8))
                        .show(|ui| {
                            ui.set_width(158.);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::splat(2.);
                                if compact
                                    && !view.available.any_selected_locked
                                    && glyph(ui, Icon::Duplicate, "Duplicate", false, 38.).clicked()
                                {
                                    *cmd = HudCommand::Duplicate;
                                }
                                if multiple
                                    && !grouped
                                    && !view.available.any_selected_locked
                                    && glyph(ui, Icon::Grid, "Grid…", false, 38.).clicked()
                                {
                                    self.grid = Some(crate::grid::Editor::new(view));
                                    ui.close();
                                }
                                if view.selection.len() == 1
                                    && let Some(shape) = selected.clone().next().filter(|e| {
                                        !e.locked && e6_scene::appearance::Appearance::accepts(e)
                                    })
                                    && glyph(ui, Icon::Code, "Fill shaders…", false, 38.).clicked()
                                {
                                    *cmd = HudCommand::EditFill(shape.id);
                                    ui.close();
                                }
                                if !view.available.any_selected_locked
                                    && selected
                                        .clone()
                                        .all(|e| e.kind == ElementKind::Frame && !e.story_frame())
                                {
                                    if selected.clone().any(|e| e.diagram.presentation.is_some()) {
                                        if glyph(
                                            ui,
                                            Icon::Ungroup,
                                            "Release from presentation",
                                            false,
                                            38.,
                                        )
                                        .clicked()
                                        {
                                            *cmd = HudCommand::ReleasePresentation;
                                        }
                                    } else if glyph(
                                        ui,
                                        Icon::Deck,
                                        "Create presentation",
                                        false,
                                        38.,
                                    )
                                    .clicked()
                                    {
                                        *cmd = HudCommand::CreatePresentation;
                                    }
                                }
                                if let Some(e) = motion {
                                    if let Some(frame) = slide
                                        && e6_editor::animation::Shader::accepts(e)
                                        && glyph(ui, Icon::Plus, "Add shader to slide…", false, 38.)
                                            .clicked()
                                    {
                                        self.edit_motion(frame, view);
                                        if let Some((_, moves)) = &self.button_editor {
                                            let mut studio = super::timeline::Studio::new(
                                                moves,
                                                &frame.script,
                                                true,
                                            );
                                            studio.target_shader(e.id);
                                            self.studio = Some(studio);
                                        }
                                        ui.close();
                                    }
                                    let slide = e.kind == ElementKind::Frame;
                                    if glyph(
                                        ui,
                                        Icon::Motion,
                                        if slide {
                                            "Slide motion…"
                                        } else {
                                            "Presentation button…"
                                        },
                                        false,
                                        38.,
                                    )
                                    .clicked()
                                    {
                                        self.edit_motion(e, view);
                                        ui.close();
                                    }
                                    if !slide
                                        && (!e.button.is_empty() || !e.script.is_empty())
                                        && glyph(ui, Icon::Play, "Test button", false, 38.)
                                            .clicked()
                                    {
                                        *cmd = HudCommand::PlayButton(e.id);
                                        ui.close();
                                    }
                                }
                                if let Some(lane) = selected.clone().next().filter(|e| {
                                    view.selection.len() == 1
                                        && e.kind == ElementKind::Rect
                                        && !e.locked
                                }) && glyph(ui, Icon::Sticker, "Add sticky counter", false, 38.)
                                    .clicked()
                                {
                                    *cmd = HudCommand::AddStickyCounter(lane.id);
                                    ui.close();
                                }
                                arrange(ui, view, cmd, grouped);
                                if *cmd != HudCommand::None {
                                    ui.close();
                                }
                            });
                        });
                });
            },
        );
    }
}

fn help_pulse(seconds: f64) -> f32 {
    if seconds >= 30. {
        return 0.;
    }
    let wave = (seconds * std::f64::consts::TAU / 3.).cos();
    ((0.6 + 0.4 * wave) * (30. - seconds).min(1.)) as f32
}

fn help_body(ui: &mut Ui, view: &BoardView<'_>, landscape: bool, height: f32) -> bool {
    let scroll = || egui::ScrollArea::vertical().max_height(height);
    if landscape {
        ui.spacing_mut().item_spacing.x = 18.;
        ui.columns(2, |cols| {
            let tutorial = scroll()
                .id_salt("intro")
                .show(&mut cols[0], |ui| help_intro(ui, view));
            scroll()
                .id_salt("shortcuts")
                .show(&mut cols[1], |ui| help_shortcuts(ui, view));
            tutorial.inner
        })
    } else {
        scroll()
            .show(ui, |ui| {
                let clicked = help_intro(ui, view);
                ui.separator();
                help_shortcuts(ui, view);
                clicked
            })
            .inner
    }
}

fn help_intro(ui: &mut Ui, view: &BoardView<'_>) -> bool {
    let tutorial = ui.add_sized(
        vec2(ui.available_width(), 38.),
        egui::Button::new(
            egui::RichText::new("Browse tutorials")
                .color(Color32::WHITE)
                .strong(),
        )
        .fill(ACCENT),
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            tutorial.rect.left_center() + vec2(20., 0.),
            Vec2::splat(30.),
        ),
        Icon::Tutorial,
        Color32::WHITE,
    );
    if compact_landscape(ui.ctx().content_rect().size()) {
        ui.add_space(4.);
        if !view.read_only {
            ui.label("Tap to place. Drag to size. Tap a selected shape to rotate it.");
        }
        ui.label("Pan with two fingers. Pinch to zoom.");
    } else {
        ui.label("Take the board tour or pick a drawing, agile, animation or shader lesson.");
        ui.separator();
        ui.strong("On the board");
        if !view.read_only {
            ui.label("Drag to size a shape. Click it again to rotate. Use the text button or Enter to edit its label.");
        }
        ui.label(
            "Open Work area from the main menu to find presentations, animations and shaders.",
        );
        ui.label("Drag with two fingers or hold Space and drag to pan. Pinch to zoom.");
    }
    tutorial.clicked()
}

fn help_shortcuts(ui: &mut Ui, view: &BoardView<'_>) {
    ui.strong("Keyboard shortcuts");
    let modifier = if ui.ctx().os() == egui::os::OperatingSystem::Mac {
        "Cmd"
    } else {
        "Ctrl"
    };
    egui::Grid::new("board shortcuts")
        .min_row_height(18.)
        .spacing(vec2(12., 5.))
        .show(ui, |ui| {
            let mut row = |keys: &str, action: &str| {
                ui.monospace(keys);
                ui.label(action);
                ui.end_row();
            };
            row("Space + drag", "Pan");
            row(&format!("{modifier} + wheel"), "Zoom");
            row(&format!("{modifier} + F"), "Find on board");
            row("Esc", "Close or cancel");
            if !view.read_only {
                row("V / H", "Select / hand");
                row("N / T", "Sticky note / text");
                row("S / L", "Shape / line");
                row("P / E", "Pen / eraser");
                row("F / C", "Frame / comment");
                row("Shift", "Constrain drawing");
                row("R", "Rotate selection");
                row(&format!("{modifier} + D"), "Duplicate");
                row(&format!("{modifier} + G"), "Group");
                row(&format!("{modifier} + Z"), "Undo");
            }
        });
    ui.separator();
    ui.small(format_status(view.hud));
}

pub fn draw_pivot(p: &egui::Painter, center: egui::Pos2, radius: f32) {
    let gold = Color32::from_rgb(255, 176, 49);
    p.circle(center, radius, INK, Stroke::new(1.5, Color32::WHITE));
    for v in [Vec2::X, Vec2::Y] {
        let ray = v * (radius + 2.);
        p.line_segment([center - ray, center + ray], Stroke::new(1.5, gold));
    }
    p.circle_filled(center, 2.7, gold);
}

fn angle_dial(ui: &mut Ui, current: f32, cmd: &mut HudCommand) {
    let (r, hit) = ui.allocate_exact_size(Vec2::splat(56.), Sense::click_and_drag());
    let c = r.center();
    let mut angle = current;
    if (hit.dragged() || hit.clicked() || hit.drag_stopped())
        && let Some(at) = hit.interact_pointer_pos()
    {
        let v = at - c;
        if v.length() > 3. {
            angle = v.angle();
            if ui.input(|i| i.modifiers.shift) {
                let step = 15_f32.to_radians();
                angle = (angle / step).round() * step;
            }
            *cmd = HudCommand::Rotate(angle - current);
        }
    }
    let p = ui.painter();
    p.circle_filled(c, 27., INK);
    for i in 0..24 {
        let u = Vec2::angled(i as f32 * 15_f32.to_radians());
        let major = i % 6 == 0;
        p.line_segment(
            [c + u * if major { 17. } else { 21. }, c + u * 24.],
            Stroke::new(
                if major { 2. } else { 1. },
                if major {
                    Color32::WHITE
                } else {
                    Color32::from_gray(170)
                },
            ),
        );
    }
    let tip = c + Vec2::angled(angle) * 19.;
    let gold = Color32::from_rgb(255, 176, 49);
    p.line_segment([c, tip], Stroke::new(3., gold));
    p.circle_filled(tip, 3.5, gold);
    p.circle(c, 4., INK, Stroke::new(2., Color32::WHITE));
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Rotation dial"));
    hit.on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text("Drag to rotate · Shift snaps to 15° · Click the shape to resize");
}

fn align_menu(ui: &mut Ui, view: &BoardView<'_>, cmd: &mut HudCommand) {
    use e6_editor::align::AlignMode::*;
    let count = e6_editor::align::items(
        view.elements
            .iter()
            .filter(|e| view.selection.contains(e.id)),
    )
    .len();
    egui::Grid::new("selection alignment")
        .num_columns(5)
        .spacing(Vec2::splat(2.))
        .show(ui, |ui| {
            for (name, mode) in [
                ("Align left edges", Left),
                ("Align horizontal centers", CenterH),
                ("Align right edges", Right),
                ("Distribute horizontal centers", DistributeH),
                ("Equal horizontal gaps", EqualGapsH),
                ("Align top edges", Top),
                ("Align vertical centers", CenterV),
                ("Align bottom edges", Bottom),
                ("Distribute vertical centers", DistributeV),
                ("Equal vertical gaps", EqualGapsV),
            ] {
                ui.add_enabled_ui(count >= e6_editor::align::min_selection(mode), |ui| {
                    if glyph(ui, Icon::Alignment(mode), name, false, 38.).clicked() {
                        *cmd = HudCommand::Align(mode);
                        ui.close();
                    }
                })
                .response
                .on_disabled_hover_text(
                    "Select at least three separate objects or groups to distribute",
                );
                if matches!(mode, EqualGapsH | EqualGapsV) {
                    ui.end_row();
                }
            }
        });
}

fn arrange(ui: &mut Ui, view: &BoardView<'_>, cmd: &mut HudCommand, grouped: bool) {
    let locked = view.available.any_selected_locked;
    if glyph(
        ui,
        Icon::Lock(!locked),
        if locked { "Unlock" } else { "Lock" },
        false,
        38.,
    )
    .clicked()
    {
        *cmd = HudCommand::ToggleLock;
    }
    if locked {
        return;
    }
    if view.available.can_group && !grouped {
        if glyph(ui, Icon::Group, "Group", false, 38.).clicked() {
            *cmd = HudCommand::Group;
        }
        let align = glyph(ui, Icon::Align, "Align and distribute", false, 38.);
        egui::Popup::menu(&align).show(|ui| align_menu(ui, view, cmd));
    }
    if view
        .elements
        .iter()
        .any(|e| view.selection.contains(e.id) && e.group.is_some())
        && glyph(ui, Icon::Ungroup, "Ungroup", false, 38.).clicked()
    {
        *cmd = HudCommand::Ungroup;
    }
    if e6_editor::gesture::can_show_rotation(view.elements, view.selection)
        && glyph(ui, Icon::Pivot, "Show rotation handles", false, 38.).clicked()
    {
        *cmd = HudCommand::RotationHandles;
    }
    for (icon, name, action) in [
        (
            Icon::Rotate(true),
            "Rotate clockwise",
            HudCommand::Rotate(std::f32::consts::FRAC_PI_2),
        ),
        (
            Icon::Rotate(false),
            "Rotate counterclockwise",
            HudCommand::Rotate(-std::f32::consts::FRAC_PI_2),
        ),
        (
            Icon::Flip(false),
            "Flip horizontally",
            HudCommand::FlipHorizontal,
        ),
        (
            Icon::Flip(true),
            "Flip vertically",
            HudCommand::FlipVertical,
        ),
        (Icon::Up, "Bring to front", HudCommand::BringToFront),
        (Icon::Down, "Send to back", HudCommand::SendToBack),
        (Icon::Trash, "Delete", HudCommand::Delete),
    ] {
        if glyph(ui, icon, name, false, 38.).clicked() {
            *cmd = action;
        }
    }
}

pub fn swatches(ui: &mut Ui, name: &str, current: u32, palette: &[u32]) -> Option<u32> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        for (index, &color) in palette.iter().enumerate() {
            let (r, response) = ui.allocate_exact_size(Vec2::splat(25.), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    format!("{name} color {}", index + 1),
                )
            });
            ui.painter().circle_filled(r.center(), 10., rgb(color));
            if current == color {
                let ink = if rgb(color).intensity() > 0.55 {
                    INK
                } else {
                    Color32::WHITE
                };
                let c = r.center();
                ui.painter().add(egui::Shape::line(
                    vec![c + vec2(-4., 0.), c + vec2(-1., 3.), c + vec2(5., -4.)],
                    Stroke::new(1.8, ink),
                ));
            }
            if current == color || response.hovered() || response.has_focus() {
                ui.painter()
                    .circle_stroke(r.center(), 12., Stroke::new(1.7, ACCENT));
            }
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("{name} · #{:06X}", color & 0xFFFFFF))
                .clicked()
            {
                picked = Some(color);
            }
        }
    });
    picked
}

fn pen_width(ui: &mut Ui, pen: &mut PenSettings) {
    ui.add(
        egui::DragValue::new(&mut pen.width)
            .range(0.5..=1024.)
            .clamp_existing_to_range(false)
            .speed(0.25)
            .suffix(" px"),
    )
    .on_hover_text("Drag to adjust or click to enter a width");
}

fn pen_colors(ui: &mut Ui, pen: &mut PenSettings) {
    if let Some(c) = swatches(ui, "Pen", pen.color, &PEN_COLORS) {
        pen.color = c;
    }
}

pub(super) fn preview_ink(ui: &Ui, color: u32) -> Color32 {
    let sample = rgb(color);
    if (sample.intensity() - ui.visuals().window_fill.intensity()).abs() < 0.22 {
        ui.visuals().text_color()
    } else {
        sample
    }
}

fn width_samples(ui: &mut Ui, pen: &mut PenSettings, side: f32) {
    for (name, width) in PEN_WIDTHS {
        let b = ui.add_sized(
            [side, 32.],
            egui::Button::selectable(pen.width == width, "").frame_when_inactive(true),
        );
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let c = b.rect.center();
        let delta = vec2(side * 0.28, 0.);
        let ink = preview_ink(ui, pen.color);
        ui.painter()
            .line_segment([c - delta, c + delta], Stroke::new(width, ink));
        if b.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("{name} · {width} px"))
            .clicked()
        {
            pen.width = width;
        }
    }
}

pub fn pen_settings(ui: &mut Ui, pen: &mut PenSettings) {
    ui.horizontal(|ui| {
        ui.strong("Stroke");
        pen_width(ui, pen);
    });
    pen_colors(ui, pen);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        let n = PEN_WIDTHS.len() as f32;
        let side =
            ((ui.available_width() - ui.spacing().item_spacing.x * (n - 1.)) / n).clamp(24., 44.);
        width_samples(ui, pen, side);
    });
}

fn freehand(
    ui: &mut Ui,
    drawing: &mut DrawingDefaults,
    view: &BoardView<'_>,
    cmd: &mut HudCommand,
) {
    for (tool, name) in [
        (Tool::Pen, "Draw   P"),
        (
            Tool::Bezier,
            "Bézier   B · Drag from each endpoint toward its control handle",
        ),
        (Tool::Eraser, "Brush eraser   E"),
    ] {
        if glyph(ui, Icon::Tool(tool), name, tool == view.active, 32.).clicked() {
            *cmd = HudCommand::Tool(tool);
        }
    }
    ui.separator();
    if view.active == Tool::Eraser {
        for width in [6., 14., 28., 56.] {
            let b = ui.add_sized(
                [30., 32.],
                egui::Button::selectable(drawing.eraser_width == width, "")
                    .frame_when_inactive(true),
            );
            ui.painter().circle_filled(
                b.rect.center(),
                2. + width * 0.15,
                ui.visuals().text_color(),
            );
            if b.on_hover_text(format!("Eraser diameter · {width} px"))
                .clicked()
            {
                drawing.eraser_width = width;
            }
        }
        ui.add(
            egui::DragValue::new(&mut drawing.eraser_width)
                .range(0.5..=1024.)
                .speed(0.5)
                .suffix(" px"),
        )
        .on_hover_text("Eraser diameter");
        return;
    }
    if view.active == Tool::Pen
        && glyph(
            ui,
            Icon::Smooth,
            "Snap freehand strokes to smooth Bézier curves",
            drawing.smooth_pen,
            32.,
        )
        .clicked()
    {
        drawing.smooth_pen = !drawing.smooth_pen;
    }
    let pen = &mut drawing.pen;
    let wide = ui.ctx().content_rect().width() >= 710.;
    if wide {
        ui.allocate_ui(vec2(182., 34.), |ui| pen_colors(ui, pen));
        ui.separator();
    }
    let room = (ui.ctx().content_rect().width() - 216.) / PEN_WIDTHS.len() as f32;
    width_samples(ui, pen, room.clamp(20., 36.));
    if wide {
        pen_width(ui, pen);
    }
    ui.separator();
    let options = glyph(ui, Icon::Options, "Pen options", false, 32.);
    egui::Popup::from_toggle_button_response(&options)
        .gap(10.)
        .frame(surface(ui.ctx(), 10))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(218.);
            if !wide {
                pen_colors(ui, pen);
                pen_width(ui, pen);
            }
            if let Some(c) = crate::diagram::custom_color(ui, pen.color) {
                pen.color = c;
            }
            if ui
                .selectable_label(view.available.sketch, "Sketch outlines")
                .clicked()
            {
                *cmd = HudCommand::ToggleSketch;
            }
        });
}

fn project_button(ui: &mut Ui, active: bool, cmd: &mut HudCommand) -> egui::Rect {
    let label = if active {
        "Manage projection"
    } else {
        "Project to a TV or display"
    };
    let button = glyph(ui, Icon::Project, label, active, 32.);
    if button.clicked() {
        *cmd = HudCommand::Project;
    }
    button.rect
}

pub struct PlaybackControls {
    pub seconds: u32,
    pub repeat: bool,
    pub overview: bool,
    pub playing: bool,
    pub projecting: bool,
}

pub fn edit_slide_control(
    ctx: &Context,
    animated: bool,
    can_author: bool,
    code_editable: bool,
) -> HudCommand {
    let mut command = HudCommand::None;
    let offset = if animated && ctx.content_rect().width() < 940. {
        62.
    } else {
        14.
    };
    bar(
        ctx,
        "edit current slide",
        Align2::RIGHT_TOP,
        vec2(-12., offset),
        |ui| {
            ui.horizontal(|ui| {
                if glyph(
                    ui,
                    Icon::Code,
                    "View full presentation source by slide",
                    false,
                    30.,
                )
                .clicked()
                {
                    command = HudCommand::ViewSource(None);
                }
                if !can_author {
                    return;
                }
                if ui
                    .add_enabled(
                        code_editable,
                        egui::Button::new(
                            egui::RichText::new("Edit code")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(ACCENT)
                        .min_size(vec2(78., 32.)),
                    )
                    .on_disabled_hover_text("Unlock the slide on the board to edit its code")
                    .on_hover_text("Open the slide’s saved animation and shader source")
                    .clicked()
                {
                    command = HudCommand::EditSlideCode;
                }
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Edit slide").strong())
                            .min_size(vec2(78., 32.)),
                    )
                    .on_hover_text("Open this slide and its layers on the board")
                    .clicked()
                {
                    command = HudCommand::EditSlide;
                }
            });
        },
    );
    command
}

pub fn presentation(
    ctx: &Context,
    index: usize,
    frames: &[Element],
    playback: PlaybackControls,
) -> HudCommand {
    let PlaybackControls {
        seconds,
        repeat,
        overview,
        playing,
        projecting,
    } = playback;
    let mut cmd = HudCommand::None;
    let count = frames.len();
    let title = frames.get(index).map_or("", |e| e.text.as_str());
    bar(
        ctx,
        "presentation",
        Align2::CENTER_BOTTOM,
        vec2(0., -16.),
        |ui| {
            ui.horizontal(|ui| {
                if ctx.content_rect().width() < 400. {
                    ui.spacing_mut().button_padding.x = 4.;
                    ui.spacing_mut().item_spacing.x = 1.;
                }
                if glyph(ui, Icon::Map, "Overview   Home", overview, 32.).clicked() {
                    cmd = if overview {
                        HudCommand::BeginPresentation(index)
                    } else {
                        HudCommand::Overview
                    };
                }
                if cfg!(target_arch = "wasm32") && ctx.content_rect().width() >= 370. {
                    project_button(ui, projecting, &mut cmd);
                }
                if ctx.content_rect().width() > 560. {
                    let name = if overview {
                        "Overview"
                    } else if title.is_empty() {
                        "Frame"
                    } else {
                        title
                    };
                    ui.add_sized(
                        [
                            if cfg!(target_arch = "wasm32") {
                                112. - ui.spacing().item_spacing.x
                            } else {
                                144.
                            },
                            28.,
                        ],
                        egui::Label::new(egui::RichText::new(name).strong()).truncate(),
                    );
                }
                ui.separator();
                if !overview
                    && e6_editor::catalog::parent_of(frames, index).is_some()
                    && glyph(ui, Icon::Up, "Parent topic   ↑", false, 30.).clicked()
                {
                    cmd = HudCommand::ParentSlide;
                }
                if glyph(
                    ui,
                    Icon::Back,
                    "Previous slide or scripted move",
                    false,
                    32.,
                )
                .clicked()
                {
                    cmd = HudCommand::PreviousSlide;
                }
                ui.menu_button(format!("{} / {}", index + 1, count), |ui| {
                    ui.strong("Jump to frame");
                    ui.set_width(206.);
                    egui::ScrollArea::vertical()
                        .max_height(240.)
                        .show(ui, |ui| {
                            for (i, f) in frames.iter().enumerate() {
                                let title = if f.text.trim().is_empty() {
                                    "Frame"
                                } else {
                                    &f.text
                                };
                                if ui
                                    .add(
                                        egui::Button::selectable(
                                            index == i,
                                            format!("{}   {title}", i + 1),
                                        )
                                        .truncate(),
                                    )
                                    .clicked()
                                {
                                    cmd = HudCommand::BeginPresentation(i);
                                    ui.close();
                                }
                            }
                        });
                })
                .response
                .on_hover_text("Jump to frame");
                if glyph(ui, Icon::Next, "Next frame", false, 32.).clicked() {
                    cmd = HudCommand::NextSlide;
                }
                ui.separator();
                let (icon, label) = if playing {
                    (Icon::Pause, "Pause")
                } else {
                    (Icon::Play, "Play")
                };
                if glyph(ui, icon, label, false, 32.)
                    .on_hover_text(format!("Advance every {seconds} seconds"))
                    .clicked()
                {
                    cmd = HudCommand::AutoPlay;
                }
                let settings = glyph(ui, Icon::Clock, "Playback settings", repeat, 28.);
                egui::Popup::menu(&settings).show(|ui| {
                    if ui
                        .button("Hide controls     H")
                        .on_hover_text("Press H or tap an empty area to restore controls")
                        .clicked()
                    {
                        cmd = HudCommand::TogglePresentationControls;
                        ui.close();
                    }
                    ui.separator();
                    if cfg!(target_arch = "wasm32")
                        && ctx.content_rect().width() < 370.
                        && ui
                            .button(if projecting {
                                "Manage projection…"
                            } else {
                                "Project to a display…"
                            })
                            .clicked()
                    {
                        cmd = HudCommand::Project;
                        ui.close();
                    }
                    ui.strong("Time per frame");
                    ui.horizontal(|ui| {
                        for n in [3, 5, 10, 20] {
                            if ui.selectable_label(seconds == n, format!("{n}s")).clicked() {
                                cmd = HudCommand::Playback { seconds: n, repeat };
                            }
                        }
                    });
                    if ui.selectable_label(repeat, "Loop presentation").clicked() {
                        cmd = HudCommand::Playback {
                            seconds,
                            repeat: !repeat,
                        };
                    }
                });
                ui.separator();
                if glyph(ui, Icon::Home, "Back to main page", false, 32.).clicked() {
                    cmd = HudCommand::BackToMain;
                }
            });
        },
    );
    cmd
}

pub fn reference_editor(ui: &mut Ui, element: &Element) -> Option<String> {
    let key = ui.make_persistent_id(("reference", element.id, element.reference()));
    let mut name = ui
        .data_mut(|d| d.get_temp::<String>(key))
        .unwrap_or_else(|| element.reference());
    ui.strong("Script name");
    let edit = ui.add(
        egui::TextEdit::singleline(&mut name)
            .desired_width(160.)
            .char_limit(49),
    );
    let save = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let valid = Element::valid_alias(name.strip_prefix('@').unwrap_or(&name));
    if !valid {
        ui.label("Use a letter first, then letters, digits or _.");
    }
    if ui.add_enabled(valid, egui::Button::new("Rename")).clicked() || (save && valid) {
        ui.data_mut(|d| d.remove::<String>(key));
        ui.close();
        return Some(name);
    }
    ui.data_mut(|d| d.insert_temp(key, name));
    None
}
