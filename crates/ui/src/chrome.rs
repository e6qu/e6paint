//! The board surface never resizes when a menu, selection, or inspector opens.
use super::*;
use egui::{Align2, Color32, Context, Frame, Rect, Response, Sense, Stroke, Ui, Vec2, vec2};
use icons::Icon;

pub(super) const INK: Color32 = Color32::from_rgb(35, 37, 58);
pub(super) const ACCENT: Color32 = Color32::from_rgb(83, 70, 215);
pub(super) const TINT: Color32 = Color32::from_rgb(236, 234, 255);
const BORDER: Color32 = Color32::from_rgb(227, 229, 237);

pub(super) fn rgb(c: u32) -> Color32 {
    let [a, r, g, b] = c.to_be_bytes();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn configure(ctx: &Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.global_style_mut(|s| {
        s.spacing.interact_size.y = 30.;
        s.spacing.button_padding = vec2(9., 5.);
        s.visuals.override_text_color = Some(INK);
        s.visuals.panel_fill = Color32::WHITE;
        s.visuals.window_fill = Color32::WHITE;
        s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(245, 246, 250);
        s.visuals.widgets.hovered.weak_bg_fill = TINT;
        s.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
        s.visuals.selection.bg_fill = Color32::from_rgb(204, 201, 255);
        s.visuals.selection.stroke = Stroke::new(1., ACCENT);
    });
}

pub(super) fn surface(padding: i8) -> Frame {
    Frame::new()
        .fill(Color32::WHITE)
        .inner_margin(padding)
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(12.)
        .shadow(egui::epaint::Shadow {
            offset: [0, 3],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(30),
        })
}

fn bar(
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
            surface(5).show(ui, contents);
        });
}

fn glyph(ui: &mut Ui, icon: Icon, label: &str, active: bool, side: f32) -> Response {
    glyph_with_sense(ui, icon, label, active, side, Sense::click())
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
                TINT
            } else {
                Color32::from_rgb(241, 243, 248)
            },
        );
    }
    icons::paint(ui.painter(), r, icon, if active { ACCENT } else { INK });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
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
        if active { ACCENT } else { INK },
    );
    response.clicked()
}

fn action(ui: &mut Ui, label: &str, primary: bool) -> Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(14.)
                .strong()
                .color(if primary { Color32::WHITE } else { INK }),
        )
        .min_size(vec2(68., 34.))
        .fill(if primary {
            ACCENT
        } else {
            Color32::from_rgb(243, 244, 249)
        })
        .corner_radius(7.),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub panel: Option<DrawerTab>,
    pub pen: PenSettings,
    pub fill: u32,
    pub form: e6_scene::Form,
    pub pattern: e6_scene::Pattern,
    pub route: e6_scene::Route,
    pub repeat: bool,
    pub minimap: bool,
    pub reduced_motion: bool,
    pub sticky: Option<u32>,
    pub timer: Option<web_time::Instant>,
}

#[derive(Default)]
pub struct Chrome {
    pub controls: Controls,
    pub dropped_at: Option<egui::Pos2>,
    pub new_title: String,
    pub code: CodePanelState,
    renaming: bool,
    confirm_reset: bool,
    search: String,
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

pub struct BoardView<'a> {
    pub hud: &'a HudState,
    pub available: &'a HudAvailability,
    pub active: Tool,
    pub elements: &'a [Element],
    pub selection: &'a e6_editor::Selection,
    pub selection_rect: Option<Rect>,
    pub people: &'a [String],
    pub read_only: bool,
    pub in_room: bool,
}

impl Chrome {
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
        self.renaming || self.confirm_reset
    }

    pub fn note_color(&self) -> u32 {
        self.sticky.unwrap_or(STICKY_COLORS[0])
    }

    fn toggle(&mut self, tab: DrawerTab) {
        self.panel = if self.panel == Some(tab) {
            None
        } else {
            Some(tab)
        };
    }

    pub fn draw(&mut self, ctx: &Context, view: &BoardView<'_>) -> HudCommand {
        let mut cmd = HudCommand::None;
        let size = ctx.content_rect().size();
        let compact = size.x < 640.;
        let hud = view.hud;
        let a = view.available;
        if self.confirm_reset && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.confirm_reset = false;
        }
        if self.renaming && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.renaming = false;
        }
        bar(ctx, "board", Align2::LEFT_TOP, vec2(12., 12.), |ui| {
            ui.horizontal(|ui| {
                if !compact {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(35.), Sense::hover());
                    icons::paint(ui.painter(), r, Icon::Logo, ACCENT);
                    ui.label(egui::RichText::new("e6paint").size(18.).strong().color(INK));
                    ui.separator();
                }
                let width = if compact {
                    (size.x - 225.).clamp(54., 135.)
                } else {
                    (size.x - 520.).clamp(96., 228.)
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
                            .layout_no_wrap(hud.title.clone(), egui::FontId::proportional(14.), INK)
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
                egui::Popup::menu(&menu).show(|ui| {
                    ui.set_min_width(196.);
                    ui.menu_button("Export", |ui| {
                        for (label, c) in [
                            ("SVG (cmd/ctrl+E)", HudCommand::ExportSvg),
                            ("PNG (cmd/ctrl+shift+E)", HudCommand::ExportPng),
                            ("JSON", HudCommand::ExportJson),
                        ] {
                            if ui.button(label).clicked() {
                                cmd = c;
                            }
                        }
                    });
                    if ui.button("Find on board").clicked() {
                        self.panel = Some(DrawerTab::Layers);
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
                        if !view.in_room {
                            ui.separator();
                            if ui.button("Reset board…").clicked() {
                                self.confirm_reset = true;
                            }
                        }
                    });
                    if ui.button("Keyboard shortcuts").clicked() {
                        self.panel = Some(DrawerTab::Help);
                    }
                });
            });
        });
        bar(
            ctx,
            "collaboration",
            Align2::RIGHT_TOP,
            vec2(-12., 12.),
            |ui| {
                ui.horizontal(|ui| {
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
                        let people = glyph(ui, Icon::People, "People on this board", false, 34.);
                        ui.painter().circle_filled(
                            people.rect.center(),
                            15.,
                            Color32::from_rgb(255, 221, 159),
                        );
                        ui.painter().text(
                            people.rect.center(),
                            Align2::CENTER_CENTER,
                            "You",
                            egui::FontId::proportional(12.),
                            INK,
                        );
                        egui::Popup::menu(&people).show(|ui| {
                            ui.strong(if view.read_only {
                                "You · View only"
                            } else {
                                "You · Editor"
                            });
                            for name in view.people {
                                ui.label(name);
                            }
                        });
                        ui.separator();
                    }
                    ui.add_enabled_ui(a.can_present, |ui| {
                        let present = if compact {
                            glyph(ui, Icon::Play, "Present", false, 32.)
                        } else {
                            action(ui, "Present", false)
                        };
                        if present
                            .on_disabled_hover_text("Create a frame to present")
                            .clicked()
                        {
                            cmd = HudCommand::Present;
                        }
                    });
                    let share = action(ui, "Share", true);
                    egui::Popup::menu(&share).show(|ui| {
                        ui.set_min_width(164.);
                        if cfg!(target_arch = "wasm32") {
                            if !view.read_only && ui.button("Share edit link").clicked() {
                                cmd = HudCommand::ShareEdit;
                            }
                            if ui
                                .add_enabled(a.can_share_view, egui::Button::new("Share view link"))
                                .clicked()
                            {
                                cmd = HudCommand::ShareView;
                            }
                            if !a.can_share_view {
                                ui.label("Only room creators can copy a view link.");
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
        if !view.read_only {
            self.rail(ctx, view, &mut cmd);
        }
        self.navigation(ctx, view, &mut cmd);
        if self.panel.is_some() {
            self.inspector(ctx, view, &mut cmd);
        } else if let Some(rect) = view.selection_rect
            && !view.read_only
        {
            self.selection_bar(ctx, view, rect, &mut cmd);
        }
        if let Some(notice) = &hud.notice {
            bar(ctx, "notice", Align2::CENTER_TOP, vec2(0., 74.), |ui| {
                ui.set_max_width((size.x - 96.).clamp(96., 440.));
                ui.label(notice);
            });
        }
        if self.confirm_reset {
            egui::Modal::new(egui::Id::unique("reset")).show(ctx, |ui| {
                ui.heading("Reset this board?");
                ui.label("The starter board will replace all your work. This cannot be undone.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm_reset = false;
                    }
                    if ui.button("Reset").clicked() {
                        cmd = HudCommand::Reset;
                        self.confirm_reset = false;
                    }
                });
            });
        }
        if matches!(
            cmd,
            HudCommand::Panel(PanelAction::Insert(_))
                | HudCommand::Present
                | HudCommand::BeginPresentation(_)
                | HudCommand::Focus(_)
        ) {
            self.panel = None;
        }
        cmd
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

    fn rail(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) {
        use DrawerTab as D;
        let height = ctx.content_rect().height();
        let side = ((height - 168.) / 12.).clamp(30., 39.);
        let active = view.active;
        let pointer = if active == Tool::Pan {
            Tool::Pan
        } else {
            Tool::Select
        };
        let tools = [
            (
                Icon::Tool(pointer),
                "Select / Hand   V / H",
                None,
                Some(if active == Tool::Select {
                    Tool::Pan
                } else {
                    Tool::Select
                }),
            ),
            (Icon::Templates, "Templates", Some(D::Library), None),
            (
                Icon::Tool(Tool::Sticky),
                "Sticky note   N",
                Some(D::Notes),
                Some(Tool::Sticky),
            ),
            (Icon::Tool(Tool::Text), "Text   T", None, Some(Tool::Text)),
            (
                Icon::Shapes,
                "Shapes and lines   S",
                Some(D::Shapes),
                Some(Tool::Rect),
            ),
            (
                Icon::Tool(Tool::Pen),
                "Pen — 3",
                Some(D::Pen),
                Some(Tool::Pen),
            ),
            (
                Icon::Tool(Tool::Frame),
                "Frame — 9",
                None,
                Some(Tool::Frame),
            ),
            (Icon::Sticker, "Stickers", Some(D::Stickers), None),
            (
                Icon::Tool(Tool::Comment),
                "Comment   C",
                None,
                Some(Tool::Comment),
            ),
            (Icon::More, "More tools", Some(D::Tools), None),
        ];
        egui::Area::new(egui::Id::unique("rail"))
            .anchor(Align2::LEFT_CENTER, vec2(12., 0.))
            .default_size(Vec2::ZERO)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(2., 2.);
                ui.set_max_size(vec2(side + 12., (height - 140.).max(80.)));
                egui::ScrollArea::vertical()
                    .max_height((height - 140.).max(80.))
                    .auto_shrink([true, true])
                    .show(ui, |ui| {
                        surface(5).show(ui, |ui| {
                            for (icon, label, panel, tool) in tools {
                                let on = match icon {
                                    Icon::Tool(t) => {
                                        t == active || (t == Tool::Pen && active == Tool::Eraser)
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
                                            | Tool::Frame
                                            | Tool::Comment
                                    )
                                ) {
                                    Sense::click_and_drag()
                                } else {
                                    Sense::click()
                                };
                                let button = glyph_with_sense(ui, icon, label, on, side, sense);
                                if button.dragged()
                                    && let Some(pos) = button.interact_pointer_pos()
                                {
                                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                    let painter = ctx.layer_painter(egui::LayerId::new(
                                        egui::Order::Tooltip,
                                        egui::Id::unique("placement_preview"),
                                    ));
                                    let rect = Rect::from_min_size(pos, Vec2::splat(side));
                                    painter.rect_filled(rect, 7., TINT);
                                    icons::paint(&painter, rect, icon, ACCENT);
                                }
                                if button.drag_stopped_by(egui::PointerButton::Primary)
                                    && let Some(pos) = button.interact_pointer_pos()
                                    && ctx.content_rect().contains(pos)
                                    && ctx
                                        .layer_id_at(pos)
                                        .is_none_or(|layer| layer.order == egui::Order::Background)
                                    && let Some(tool) = tool
                                {
                                    self.panel = None;
                                    self.dropped_at = Some(pos);
                                    *cmd = HudCommand::Tool(tool);
                                }
                                if button.clicked() {
                                    if let Some(tab) = panel {
                                        self.toggle(tab);
                                    } else {
                                        self.panel = None;
                                    }
                                    if let Some(t) = tool {
                                        *cmd = HudCommand::Tool(t);
                                    }
                                }
                            }
                        });
                        ui.add_space(6.);
                        surface(5).show(ui, |ui| {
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
                    });
            });
    }

    fn navigation(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) {
        let side = if ctx.content_rect().width() < 400. {
            28.
        } else {
            34.
        };
        bar(
            ctx,
            "navigation",
            Align2::RIGHT_BOTTOM,
            vec2(-12., -12.),
            |ui| {
                ui.horizontal(|ui| {
                    if glyph(ui, Icon::Map, "Minimap", self.minimap, side).clicked() {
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
                    if glyph(ui, Icon::Minus, "Zoom out", false, side).clicked() {
                        *cmd = HudCommand::Zoom(1. / 1.2);
                    }
                    let zoom = ui.add(
                        egui::Button::new(format!("{:.0}%", view.hud.zoom * 100.))
                            .min_size(vec2(50., side))
                            .frame(false),
                    );
                    egui::Popup::menu(&zoom).show(|ui| self.view_options(ui, view.available, cmd));
                    if glyph(ui, Icon::Plus, "Zoom in", false, side).clicked() {
                        *cmd = HudCommand::Zoom(1.2);
                    }
                    if glyph(ui, Icon::Fit, "Fit to screen", false, side).clicked() {
                        *cmd = HudCommand::Fit;
                    }
                    ui.separator();
                    if glyph(ui, Icon::Help, "Help", false, side).clicked() {
                        self.toggle(DrawerTab::Help);
                    }
                });
            },
        );
    }
    fn inspector(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) {
        use DrawerTab::*;
        let Some(tab) = self.panel else { return };
        let (title, right) = match tab {
            Library => ("Templates", false),
            Shapes => ("Shapes and lines", false),
            Pen => ("Freehand drawing", false),
            Notes => ("Sticky notes", false),
            Stickers => ("Stickers", false),
            Tools => ("More tools", false),
            Layers => ("Frames and layers", true),
            Code => ("Diagram code", true),
            Comments => ("Comments", true),
            Help => ("Keyboard shortcuts", true),
        };
        let size = ctx.content_rect().size();
        let align = if right {
            Align2::RIGHT_CENTER
        } else {
            Align2::LEFT_CENTER
        };
        let width = (size.x - 120.).clamp(185., if tab == Code { 340. } else { 244. });
        egui::Area::new(egui::Id::unique(("inspector", title)))
            .anchor(align, vec2(if right { -12. } else { 76. }, 0.))
            .default_width(width + 28.)
            .show(ctx, |ui| {
                surface(12).show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_max_height((size.y - 154.).max(112.));
                    ui.horizontal(|ui| {
                        ui.strong(egui::RichText::new(title).size(16.));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if glyph(ui, Icon::Close, "Close", false, 26.).clicked() {
                                self.panel = None;
                            }
                        });
                    });
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt(title)
                        .max_height((size.y - 220.).max(60.))
                        .show(ui, |ui| match tab {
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
                                    self.sticky = Some(c);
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
                                    pen_settings(ui, &mut self.pen);
                                }
                                if ui
                                    .selectable_label(view.available.sketch, "Sketch outlines")
                                    .clicked()
                                {
                                    *cmd = HudCommand::ToggleSketch;
                                }
                            }
                            Stickers => {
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
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.search)
                                        .hint_text("Find on board"),
                                );
                                let query = self.search.to_lowercase();
                                if tab == Layers {
                                    let mut frames: Vec<_> = view
                                        .elements
                                        .iter()
                                        .filter(|e| e.kind == ElementKind::Frame && !e.hidden)
                                        .collect();
                                    frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
                                    if !frames.is_empty() {
                                        ui.horizontal(|ui| {
                                            ui.strong("Presentation path");
                                            if ui.button("Overview").clicked() {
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
                                                for (dir, label, enabled) in [
                                                    (-1, "↑", index > 0),
                                                    (1, "↓", index + 1 < frames.len()),
                                                ] {
                                                    if ui
                                                        .add_enabled(
                                                            enabled,
                                                            egui::Button::new(label),
                                                        )
                                                        .on_hover_text("Move in path")
                                                        .clicked()
                                                    {
                                                        *cmd = HudCommand::OrderFrame(e.id, dir);
                                                    }
                                                }
                                            }
                                            let name =
                                                if e.text.is_empty() { "Frame" } else { &e.text };
                                            if ui
                                                .add(
                                                    egui::Button::new(format!(
                                                        "{}. {}",
                                                        index + 1,
                                                        name
                                                    ))
                                                    .truncate(),
                                                )
                                                .clicked()
                                            {
                                                *cmd = HudCommand::Focus(e.id);
                                            }
                                        });
                                    }
                                    ui.separator();
                                } else if !view.read_only && ui.button("Add comment").clicked() {
                                    *cmd = HudCommand::Tool(Tool::Comment);
                                    self.panel = None;
                                }
                                let mut count = 0;
                                for e in
                                    view.elements.iter().rev().filter(|e| {
                                        tab != Comments || e.kind == ElementKind::Comment
                                    })
                                {
                                    let name = if e.text.is_empty() {
                                        kind_label(e.kind).to_owned()
                                    } else {
                                        e.text.replace('\n', " ")
                                    };
                                    if !name.to_lowercase().contains(&query) {
                                        continue;
                                    }
                                    count += 1;
                                    ui.push_id(e.id.raw(), |ui| {
                                        ui.horizontal(|ui| {
                                            if !view.read_only
                                                && ui
                                                    .small_button(if e.hidden {
                                                        "Show"
                                                    } else {
                                                        "Hide"
                                                    })
                                                    .clicked()
                                            {
                                                *cmd = HudCommand::Panel(
                                                    PanelAction::ToggleHidden(e.id),
                                                );
                                            }
                                            if ui
                                                .add_enabled(
                                                    !e.hidden,
                                                    egui::Button::selectable(
                                                        view.selection.contains(e.id),
                                                        name,
                                                    )
                                                    .truncate(),
                                                )
                                                .clicked()
                                            {
                                                *cmd = HudCommand::Focus(e.id);
                                            }
                                        })
                                    });
                                }
                                if count == 0 {
                                    ui.label("No matches");
                                }
                            }
                            Help => {
                                for line in [
                                    "V / H     Select / hand",
                                    "N / T     Sticky note / text",
                                    "S / L     Shape / line",
                                    "P / E     Pen / eraser",
                                    "F / C     Frame / comment",
                                    "Shift     Constrain shape or line",
                                    "Space + drag     Pan",
                                    "Pinch or Ctrl / Cmd + wheel     Zoom",
                                    "Ctrl / Cmd + F     Find on board",
                                    "R     Rotate selection",
                                    "Ctrl / Cmd + D     Duplicate",
                                    "Ctrl / Cmd + G     Group",
                                    "Ctrl / Cmd + Z     Undo",
                                    "Esc     Close or cancel",
                                ] {
                                    ui.label(line);
                                }
                                ui.separator();
                                ui.small(format_status(view.hud));
                            }
                        });
                });
            });
    }

    fn selection_bar(&self, ctx: &Context, view: &BoardView<'_>, rect: Rect, cmd: &mut HudCommand) {
        let size = ctx.content_rect().size();
        if !rect.intersects(ctx.content_rect()) || size.y < 260. {
            return;
        }
        let y = if rect.top() > 136. {
            rect.top() - 68.
        } else {
            (rect.bottom() + 30.).min(size.y - 112.)
        };
        let single = view
            .elements
            .iter()
            .find(|e| view.selection.contains(e.id))
            .filter(|_| view.selection.len() == 1);
        let x = rect.center().x.clamp(80., size.x.max(80.));
        let mut safe = ctx.content_rect().shrink(8.);
        if size.x >= 540. {
            safe.min.x += 64.;
        }
        egui::Area::new(egui::Id::unique("selection"))
            .constrain_to(safe)
            .pivot(Align2::CENTER_TOP)
            .fixed_pos(egui::pos2(x, y))
            .default_size(Vec2::ZERO)
            .show(ctx, |ui| {
                surface(5).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.;
                        if let Some(e) = single
                            && !e.locked
                        {
                            crate::diagram::toolbar(ui, e, cmd, size.x < 760.);
                            ui.separator();
                        } else if !view.available.any_selected_locked && view.selection.len() > 1 {
                            let mut selected = view
                                .elements
                                .iter()
                                .filter(|e| view.selection.contains(e.id));
                            if let Some(first) = selected.next()
                                && first.can_label()
                                && selected.all(|e| e.kind == first.kind && e.can_label())
                            {
                                if first.kind == ElementKind::Sticky {
                                    crate::diagram::fill_button(ui, first, cmd);
                                }
                                crate::diagram::typography(ui, first, cmd, size.x < 760.);
                                ui.separator();
                            }
                        }
                        if size.x < 760. {
                            let more = glyph(ui, Icon::More, "More actions", false, 30.);
                            egui::Popup::menu(&more).show(|ui| {
                                if !view.available.any_selected_locked {
                                    if ui.button("Duplicate").clicked() {
                                        *cmd = HudCommand::Duplicate;
                                    }
                                    if ui.button("Delete").clicked() {
                                        *cmd = HudCommand::Delete;
                                    }
                                }
                                arrange(ui, view, cmd);
                            });
                            return;
                        }
                        ui.menu_button("Arrange", |ui| arrange(ui, view, cmd));
                        if !view.available.any_selected_locked {
                            if size.x >= 540. && ui.button("Duplicate").clicked() {
                                *cmd = HudCommand::Duplicate;
                            }
                            if ui.button("Delete").clicked() {
                                *cmd = HudCommand::Delete;
                            }
                        }
                    });
                });
            });
    }
}

fn arrange(ui: &mut Ui, view: &BoardView<'_>, cmd: &mut HudCommand) {
    use e6_editor::align::AlignMode::*;
    let a = view.available;
    ui.set_min_width(188.);
    if ui
        .button(if a.any_selected_locked {
            "Unlock"
        } else {
            "Lock"
        })
        .clicked()
    {
        *cmd = HudCommand::ToggleLock;
    }
    if a.any_selected_locked {
        return;
    }
    if a.can_group {
        if ui.button("Group").clicked() {
            *cmd = HudCommand::Group;
        }
        ui.menu_button("Align and distribute", |ui| {
            for (name, mode, n) in [
                ("Left", Left, 2),
                ("Center", CenterH, 2),
                ("Right", Right, 2),
                ("Top", Top, 2),
                ("Middle", CenterV, 2),
                ("Bottom", Bottom, 2),
                ("Distribute horizontally", DistributeH, 3),
                ("Distribute vertically", DistributeV, 3),
            ] {
                if ui
                    .add_enabled(view.hud.selected_elements >= n, egui::Button::new(name))
                    .clicked()
                {
                    *cmd = HudCommand::Align(mode);
                }
            }
        });
    }
    for (name, c) in [
        ("Ungroup", HudCommand::Ungroup),
        (
            "Rotate clockwise",
            HudCommand::Rotate(std::f32::consts::FRAC_PI_2),
        ),
        (
            "Rotate counterclockwise",
            HudCommand::Rotate(-std::f32::consts::FRAC_PI_2),
        ),
        ("Bring to front", HudCommand::BringToFront),
        ("Send to back", HudCommand::SendToBack),
    ] {
        if ui.button(name).clicked() {
            *cmd = c;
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
            if current == color || response.hovered() || response.has_focus() {
                ui.painter()
                    .circle_stroke(r.center(), 12., Stroke::new(1.7, ACCENT));
            }
            if response.clicked() {
                picked = Some(color);
            }
        }
    });
    picked
}

pub fn pen_settings(ui: &mut Ui, pen: &mut PenSettings) {
    ui.label("Stroke");
    if let Some(c) = swatches(ui, "Pen", pen.color, &PEN_COLORS) {
        pen.color = c;
    }
    ui.horizontal(|ui| {
        for (name, width) in PEN_WIDTHS {
            ui.selectable_value(&mut pen.width, width, name);
        }
    });
}

pub fn presentation(
    ctx: &Context,
    index: usize,
    frames: &[Element],
    seconds: u32,
    repeat: bool,
    overview: bool,
    playing: bool,
) -> HudCommand {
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
                if ctx.content_rect().width() > 560. {
                    let name = if overview {
                        "Overview"
                    } else if title.is_empty() {
                        "Frame"
                    } else {
                        title
                    };
                    ui.add_sized(
                        [144., 28.],
                        egui::Label::new(egui::RichText::new(name).strong()).truncate(),
                    );
                }
                ui.separator();
                if glyph(ui, Icon::Back, "Previous frame", false, 32.).clicked() {
                    cmd = HudCommand::BeginPresentation(index.saturating_sub(1));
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
                    cmd = HudCommand::BeginPresentation((index + 1).min(count.saturating_sub(1)));
                }
                ui.separator();
                if ui
                    .button(if playing { "Pause" } else { "Play" })
                    .on_hover_text(format!("Advance every {seconds} seconds"))
                    .clicked()
                {
                    cmd = HudCommand::AutoPlay;
                }
                let settings = glyph(ui, Icon::Clock, "Playback settings", repeat, 28.);
                egui::Popup::menu(&settings).show(|ui| {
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
                if ui.button("Exit").clicked() {
                    cmd = HudCommand::ExitPresentation;
                }
            });
        },
    );
    cmd
}
