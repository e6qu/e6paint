//! Shape picker and context-sensitive drawing controls.
use super::chrome::{glyph, rgb, swatches};
use super::icons::Icon;
use crate::{HudCommand, PEN_COLORS, PanelAction, PenSettings, STICKY_COLORS, TextChange, Tool};
use e6_scene::{
    Aabb, Diagram, Element, ElementId, ElementKind, Form, LabelPosition, Pattern, Point, Route,
    Size, Tip,
};
use egui::{Color32, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

fn tile(ui: &mut Ui, name: &str, active: bool, side: f32) -> Response {
    let (r, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if active || response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(r, 6., ui.visuals().widgets.hovered.weak_bg_fill);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(name)
}

fn symbol(p: &egui::Painter, r: Rect, form: Form, color: Color32) {
    let points = form.polygon(Aabb::from_min_size(
        Point::new(r.left(), r.top()),
        Size::new(r.width(), r.height()),
    ));
    p.add(egui::Shape::closed_line(
        points.into_iter().map(|q| pos2(q.x, q.y)).collect(),
        Stroke::new(1.65, color),
    ));
}

fn drag_id() -> egui::Id {
    egui::Id::unique("pressed placement tool")
}

pub(super) fn begin_tool_frame(ctx: &egui::Context) {
    if ctx.input(|i| i.pointer.primary_pressed() || i.key_pressed(egui::Key::Escape) || !i.focused)
    {
        ctx.data_mut(|d| d.remove::<egui::Id>(drag_id()));
    }
}

pub(super) fn dropped(ui: &Ui, button: &Response) -> Option<egui::Pos2> {
    // A quick drop can skip the frame in which egui would start a drag.
    // Remember which widget actually received the press, including in popups.
    let ctx = ui.ctx();
    let (press, release) = ctx.input(|i| {
        let sample = |down| {
            i.events.iter().rev().find_map(|e| match e {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    ..
                } if *pressed == down => Some(*pos),
                _ => None,
            })
        };
        (sample(true), sample(false))
    });
    if let Some(origin) = press
        && button.enabled()
        && button.interact_rect.contains(origin)
        && ctx.layer_id_at(origin) == Some(button.layer_id)
    {
        ctx.data_mut(|d| d.insert_temp(drag_id(), button.id));
    }
    let pos = release?;
    if ctx.data_mut(|d| d.get_temp::<egui::Id>(drag_id())) != Some(button.id) {
        return None;
    }
    ctx.data_mut(|d| d.remove::<egui::Id>(drag_id()));
    (ctx.content_rect().contains(pos)
        && ctx
            .layer_id_at(pos)
            .is_none_or(|l| l.order == egui::Order::Background))
    .then_some(pos)
}

fn preview(ui: &Ui, b: &Response, form: Form) {
    if b.dragged()
        && let Some(pos) = b.interact_pointer_pos()
    {
        let p = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("diagram_preview"),
        ));
        symbol(
            &p,
            Rect::from_min_size(pos, vec2(80., 50.)),
            form,
            ui.visuals().selection.stroke.color,
        );
    }
}

fn grid(ui: &mut Ui, current: Option<Form>, drop: &mut Option<egui::Pos2>) -> Option<Form> {
    let mut picked = None;
    let side = ((ui.available_width() - ui.spacing().item_spacing.x * 4.) / 5.).clamp(28., 45.);
    for row in Form::ALL.chunks(5) {
        ui.horizontal(|ui| {
            for &(form, name) in row {
                let active = Some(form) == current;
                let b = tile(ui, name, active, side);
                let r = b.rect.shrink2(vec2(side * 0.21, side * 0.26));
                symbol(
                    ui.painter(),
                    r,
                    form,
                    if active {
                        ui.visuals().selection.stroke.color
                    } else {
                        ui.visuals().text_color()
                    },
                );
                preview(ui, &b, form);
                let destination = dropped(ui, &b);
                if b.clicked() || destination.is_some() {
                    picked = Some(form);
                    *drop = destination;
                }
            }
        });
    }
    picked
}

fn stroke_preview(ui: &Ui, r: Rect, pattern: Pattern, stroke: Stroke) {
    let y = r.center().y;
    let (dash, gap) = match pattern {
        Pattern::Solid => (r.width(), 0.),
        Pattern::Dashed => (6., 3.),
        Pattern::Dotted => (1., 3.5),
        Pattern::DashDot => (7., 7.),
    };
    let mut x = r.left();
    while x < r.right() {
        if pattern == Pattern::Dotted {
            ui.painter()
                .circle_filled(pos2(x, y), stroke.width * 0.5, stroke.color);
        } else {
            ui.painter()
                .line_segment([pos2(x, y), pos2((x + dash).min(r.right()), y)], stroke);
            if pattern == Pattern::DashDot && x + 10. < r.right() {
                ui.painter()
                    .circle_filled(pos2(x + 10., y), stroke.width * 0.5, stroke.color);
            }
        }
        x += dash + gap;
    }
}

pub(super) fn pattern_options(ui: &mut Ui, pattern: &mut Pattern) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for (value, label) in [
            (Pattern::Solid, "Solid"),
            (Pattern::Dashed, "Dashed"),
            (Pattern::Dotted, "Dotted"),
            (Pattern::DashDot, "Dash-dot"),
        ] {
            let active = *pattern == value;
            let (r, response) = ui.allocate_exact_size(vec2(42., 30.), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if active || response.hovered() || response.has_focus() {
                ui.painter()
                    .rect_filled(r, 6., ui.visuals().widgets.hovered.weak_bg_fill);
            }
            stroke_preview(
                ui,
                r.shrink(5.),
                value,
                Stroke::new(
                    2.,
                    if active {
                        ui.visuals().selection.stroke.color
                    } else {
                        ui.visuals().text_color()
                    },
                ),
            );
            if response.on_hover_text(label).clicked() {
                *pattern = value;
            }
        }
    });
}

fn style_popup(button: &Response) -> egui::Popup<'_> {
    egui::Popup::from_toggle_button_response(button)
        .frame(super::chrome::surface(&button.ctx, 10))
        .gap(10.)
        .align(egui::RectAlign::BOTTOM_START)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
}

fn alpha_control(ui: &mut Ui, a: u8) -> Option<u8> {
    let mut percent = f32::from(a) * 100. / 255.;
    let mut byte = a;
    ui.horizontal(|ui| {
        ui.spacing_mut().slider_width = 82.;
        let slider = ui
            .add(
                egui::Slider::new(&mut percent, 0.0..=100.)
                    .integer()
                    .suffix("%"),
            )
            .on_hover_text("Opacity · 0% transparent to 100% opaque");
        let exact = ui
            .add(egui::DragValue::new(&mut byte).range(0..=255).prefix("α "))
            .on_hover_text("Alpha channel · 0 to 255");
        if exact.changed() {
            Some(byte)
        } else if slider.changed() {
            Some((percent * 255. / 100.).round() as u8)
        } else {
            None
        }
    })
    .inner
}

pub(super) fn custom_color(ui: &mut Ui, color: u32) -> Option<u32> {
    let [a, r, g, b] = color.to_be_bytes();
    let mut rgb = [r, g, b];
    let changed = ui
        .horizontal(|ui| {
            let picked = ui
                .color_edit_button_srgb(&mut rgb)
                .on_hover_text("Custom color")
                .changed();
            ui.monospace(format!("#{:06X}", color & 0xFF_FFFF));
            picked
        })
        .inner;
    let alpha = alpha_control(ui, a);
    let [r, g, b] = rgb;
    (changed || alpha.is_some()).then(|| u32::from_be_bytes([alpha.unwrap_or(a), r, g, b]))
}

fn emphasis(ui: &mut Ui, e: &Element, cmd: &mut HudCommand) {
    let t = e.diagram.typography;
    use egui::RichText;
    for (name, letter, active, change) in [
        (
            "Bold",
            RichText::new("B").strong(),
            t.bold,
            TextChange::Bold(!t.bold),
        ),
        (
            "Italic",
            RichText::new("I").italics(),
            t.italic,
            TextChange::Italic(!t.italic),
        ),
        (
            "Underline",
            RichText::new("U").underline(),
            t.underline,
            TextChange::Underline(!t.underline),
        ),
        (
            "Strikethrough",
            RichText::new("S").strikethrough(),
            t.strike,
            TextChange::Strike(!t.strike),
        ),
    ] {
        let b = ui.add_sized(
            [30., 30.],
            egui::Button::selectable(active, letter.size(16.)).frame_when_inactive(active),
        );
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if b.on_hover_text(name).clicked() {
            *cmd = HudCommand::Format(change);
        }
    }
}

fn alignment(ui: &mut Ui, e: &Element, cmd: &mut HudCommand) {
    use e6_scene::TextAlign;
    for (value, label) in [
        (TextAlign::Left, "Align text left"),
        (TextAlign::Center, "Center text"),
        (TextAlign::Right, "Align text right"),
    ] {
        if glyph(
            ui,
            Icon::TextAlign(value),
            label,
            e.text_align() == value,
            30.,
        )
        .clicked()
        {
            *cmd = HudCommand::Format(TextChange::Align(value));
        }
    }
}

fn text_colors(ui: &mut Ui, e: &Element, cmd: &mut HudCommand) {
    ui.strong("Text color");
    if let Some(color) = swatches(ui, "Text", e.label_ink(), &PEN_COLORS) {
        *cmd = HudCommand::Format(TextChange::Color(Some(color)));
    }
    if let Some(c) = custom_color(ui, e.label_ink()) {
        *cmd = HudCommand::Format(TextChange::Color(Some(c)));
    }
    ui.horizontal(|ui| {
        if color_button(ui, "White", u32::MAX, false).clicked() {
            *cmd = HudCommand::Format(TextChange::Color(Some(0xFFFF_FFFF)));
        }
        if glyph(
            ui,
            Icon::Undo,
            "Automatic",
            e.diagram.label_color.is_none(),
            32.,
        )
        .clicked()
        {
            *cmd = HudCommand::Format(TextChange::Color(None));
        }
    });
}

fn text_ink(ui: &mut Ui, e: &Element, cmd: &mut HudCommand) {
    let (hit, r) = paint_button(ui, "Text color");
    ui.painter().text(
        r.center() - vec2(0., 2.),
        egui::Align2::CENTER_CENTER,
        "A",
        egui::FontId::proportional(17.),
        ui.visuals().text_color(),
    );
    let line = r.center() + vec2(0., 9.);
    ui.painter().line_segment(
        [line - vec2(9., 0.), line + vec2(9., 0.)],
        Stroke::new(3., rgb(e.label_ink())),
    );
    style_popup(&hit).show(|ui| {
        ui.set_width(244.);
        text_colors(ui, e, cmd);
    });
}

pub fn typography(ui: &mut Ui, e: &Element, cmd: &mut HudCommand, compact: bool) {
    use e6_scene::Family;
    let t = e.diagram.typography;
    let auto = t.auto_fit && e.kind == ElementKind::Sticky;
    let current = match super::cached_label(ui.ctx(), e) {
        Ok(layout) => layout.size.round().clamp(1., 1024.),
        Err(message) => {
            ui.colored_label(Color32::RED, message);
            return;
        }
    };
    let step = |ui: &mut Ui, cmd: &mut HudCommand, delta: f32| {
        let (icon, label) = if delta > 0. {
            (Icon::Plus, "Increase font size")
        } else {
            (Icon::Minus, "Decrease font size")
        };
        if glyph(ui, icon, label, false, 30.).clicked() {
            *cmd = HudCommand::FontSize((current + delta).clamp(1., 1024.));
        }
    };
    if !compact {
        step(ui, cmd, -2.);
    }
    let prefix = if auto { "Auto" } else { "Aa" };
    let button = ui
        .add_sized(
            [52., 32.],
            egui::Button::new(
                egui::RichText::new(format!("{current:.0}"))
                    .size(14.)
                    .color(if auto {
                        ui.visuals().selection.stroke.color
                    } else {
                        ui.visuals().text_color()
                    }),
            )
            .fill(if auto {
                ui.visuals().widgets.hovered.weak_bg_fill
            } else {
                ui.visuals().widgets.inactive.weak_bg_fill
            })
            .corner_radius(7.),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if auto {
            "Auto fit · Font, size, alignment and text color"
        } else {
            "Font, size, alignment and text color"
        });
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{prefix}  {current}"))
    });
    style_popup(&button).show(|ui| {
        ui.set_width(244.);
        ui.spacing_mut().item_spacing = vec2(4., 5.);
        ui.spacing_mut().button_padding = vec2(8., 4.);
        ui.horizontal(|ui| {
            for (value, name) in [
                (Family::Sans, egui::RichText::new("Sans")),
                (Family::Mono, egui::RichText::new("Mono").monospace()),
            ] {
                if ui.selectable_label(t.family == value, name).clicked() {
                    *cmd = HudCommand::Format(TextChange::Family(value));
                }
            }
            if e.kind == ElementKind::Sticky
                && ui
                    .selectable_label(auto, "Auto fit")
                    .on_hover_text("Fit text to this note as you type or resize")
                    .clicked()
            {
                *cmd = if auto {
                    HudCommand::FontSize(current)
                } else {
                    HudCommand::Format(TextChange::AutoFit(true))
                };
            }
        });
        ui.horizontal(|ui| {
            let mut size = current;
            ui.label("Size");
            if glyph(ui, Icon::Minus, "Smaller text", false, 26.).clicked() {
                size = (size - 2.).max(1.);
            }
            let edited = ui
                .add(
                    egui::DragValue::new(&mut size)
                        .range(1.0..=1024.)
                        .speed(0.5)
                        .suffix(" px"),
                )
                .changed();
            if glyph(ui, Icon::Plus, "Larger text", false, 26.).clicked() {
                size = (size + 2.).min(1024.);
            }
            if edited || size != current {
                *cmd = HudCommand::FontSize(size);
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 4.;
            for n in [12, 16, 20, 24, 32, 48, 64] {
                if ui
                    .selectable_label(!auto && e.font_size == n as f32, n.to_string())
                    .clicked()
                {
                    *cmd = HudCommand::FontSize(n as f32);
                }
            }
        });
        if compact {
            ui.horizontal(|ui| emphasis(ui, e, cmd));
        }
        if compact {
            ui.horizontal(|ui| alignment(ui, e, cmd));
        }
        ui.separator();
        text_colors(ui, e, cmd);
    });
    if !compact {
        step(ui, cmd, 2.);
        ui.separator();
        emphasis(ui, e, cmd);
        ui.separator();
        alignment(ui, e, cmd);
    }
}

fn routes(ui: &mut Ui, d: &mut Diagram) {
    ui.horizontal(|ui| {
        for (value, label) in [
            (Route::Straight, "Straight"),
            (Route::Elbow, "Elbow"),
            (Route::Curve, "Curve"),
        ] {
            ui.selectable_value(&mut d.route, value, label);
        }
    });
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Shortcut {
    Shape(Form),
    Line,
    Arrow,
    Elbow,
    Curve,
}

const LINES: [Shortcut; 4] = [
    Shortcut::Line,
    Shortcut::Arrow,
    Shortcut::Elbow,
    Shortcut::Curve,
];

/// The wire format names each tool. The bit mask only exists for the frame-local
/// copy of the controls, and is never persisted as a numeric tool ID.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "Vec<Shortcut>", into = "Vec<Shortcut>")]
pub struct Pins(u16);

impl Pins {
    pub(super) fn tools(self) -> impl Iterator<Item = Shortcut> {
        Form::ALL
            .into_iter()
            .map(|(f, _)| Shortcut::Shape(f))
            .chain(LINES)
            .filter(move |t| self.contains(*t))
    }
    pub fn set(&mut self, tool: Shortcut, pinned: bool) {
        if pinned {
            self.0 |= tool.bit();
        } else {
            self.0 &= !tool.bit();
        }
    }
    fn contains(self, tool: Shortcut) -> bool {
        self.0 & tool.bit() != 0
    }
}

impl TryFrom<Vec<Shortcut>> for Pins {
    type Error = &'static str;
    fn try_from(tools: Vec<Shortcut>) -> Result<Self, Self::Error> {
        let mut pins = Self::default();
        for t in tools {
            if pins.contains(t) {
                return Err("Duplicate pinned tool");
            }
            pins.0 |= t.bit();
        }
        Ok(pins)
    }
}

impl From<Pins> for Vec<Shortcut> {
    fn from(pins: Pins) -> Self {
        pins.tools().collect()
    }
}

impl Shortcut {
    fn bit(self) -> u16 {
        1 << match self {
            Self::Shape(f) => f as u32,
            Self::Line => 10,
            Self::Arrow => 11,
            Self::Elbow => 12,
            Self::Curve => 13,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Shape(f) => Form::ALL[f as usize].1,
            Self::Line => "Line",
            Self::Arrow => "Arrow",
            Self::Elbow => "Elbow connector",
            Self::Curve => "Curved connector",
        }
    }

    fn route(self) -> Route {
        match self {
            Self::Elbow => Route::Elbow,
            Self::Curve => Route::Curve,
            _ => Route::Straight,
        }
    }

    fn current(chrome: &crate::Chrome, active: Tool) -> Option<Self> {
        match active {
            Tool::Rect | Tool::Ellipse => Some(Self::Shape(chrome.form)),
            Tool::Line => Some(Self::Line),
            Tool::Connector => Some(match chrome.drawing.route {
                Route::Straight => Self::Arrow,
                Route::Elbow => Self::Elbow,
                Route::Curve => Self::Curve,
            }),
            _ => None,
        }
    }

    fn choose(self, chrome: &mut crate::Chrome, cmd: &mut HudCommand) {
        *cmd = HudCommand::Tool(self.activate(chrome));
    }

    pub fn activate(self, chrome: &mut crate::Chrome) -> Tool {
        chrome.panel = None;
        match self {
            Self::Shape(form) => {
                chrome.form = form;
                if form == Form::Ellipse {
                    Tool::Ellipse
                } else {
                    Tool::Rect
                }
            }
            _ => {
                chrome.drawing.route = self.route();
                if self == Self::Line {
                    Tool::Line
                } else {
                    if self == Self::Arrow && chrome.drawing.tips == [Tip::None; 2] {
                        chrome.drawing.tips[1] = Tip::Arrow;
                    }
                    Tool::Connector
                }
            }
        }
    }

    pub(super) fn button(
        self,
        ui: &mut Ui,
        chrome: &mut crate::Chrome,
        active: Tool,
        cmd: &mut HudCommand,
        side: f32,
        rail: bool,
    ) {
        let on = Self::current(chrome, active) == Some(self);
        let label = if rail {
            format!("Pinned · {}", self.name())
        } else {
            self.name().to_owned()
        };
        let b = tile(ui, &label, on, side);
        let color = if on {
            ui.visuals().selection.stroke.color
        } else {
            ui.visuals().text_color()
        };
        if let Self::Shape(form) = self {
            symbol(
                ui.painter(),
                b.rect.shrink2(vec2(side * 0.21, side * 0.26)),
                form,
                color,
            );
            preview(ui, &b, form);
        } else {
            let route = self.route();
            let c = b.rect.center();
            let pt = |x, y| c + vec2(x, y);
            let ink = Stroke::new(1.6, color);
            let path = match route {
                Route::Straight => vec![pt(-11., 8.), pt(11., -8.)],
                Route::Elbow => vec![pt(-11., 8.), pt(0., 8.), pt(0., -8.), pt(11., -8.)],
                Route::Curve => vec![
                    pt(-11., 8.),
                    pt(-6., 7.),
                    pt(-3., 4.),
                    pt(1., -4.),
                    pt(5., -7.),
                    pt(11., -8.),
                ],
            };
            ui.painter().add(egui::Shape::line(path, ink));
            if self != Self::Line {
                let (a, b) = if route == Route::Straight {
                    (pt(4., -8.), pt(9., -1.))
                } else {
                    (pt(6., -13.), pt(6., -3.))
                };
                ui.painter()
                    .add(egui::Shape::line(vec![a, pt(11., -8.), b], ink));
            }
        }
        if rail || chrome.drawing.pins.contains(self) {
            ui.painter().circle_filled(
                b.rect.right_top() + vec2(-4., 4.),
                2.3,
                ui.visuals().selection.stroke.color,
            );
        }
        let drop = dropped(ui, &b);
        if b.clicked() || drop.is_some() {
            chrome.dropped_at = drop;
            if rail && on && drop.is_none() {
                *cmd = HudCommand::Tool(Tool::Select);
            } else {
                self.choose(chrome, cmd);
            }
        }
        b.context_menu(|ui| {
            if ui.button(self.pin_label(chrome)).clicked() {
                let pinned = chrome.drawing.pins.contains(self);
                chrome.drawing.pins.set(self, !pinned);
                ui.close();
            }
        });
    }

    fn pin_label(self, chrome: &crate::Chrome) -> String {
        if chrome.drawing.pins.contains(self) {
            format!("Unpin {}", self.name())
        } else {
            format!("Pin {} to toolbar", self.name())
        }
    }
}

fn options(ui: &mut Ui, chrome: &mut crate::Chrome) {
    if !chrome.drawing.shape_visible() {
        ui.colored_label(ui.visuals().warn_fg_color, "No fill or outline");
        if ui.button("Restore outline").clicked() {
            chrome.drawing.borderless = false;
            let pen = &mut chrome.drawing.pen;
            if pen.width == 0. {
                pen.width = PenSettings::default().width;
            }
            if pen.color >> 24 == 0 {
                pen.color = PenSettings::default().color;
            }
            ui.close();
        }
    }
    let previous = chrome.drawing.pen;
    crate::pen_settings(ui, &mut chrome.drawing.pen);
    if previous != chrome.drawing.pen {
        chrome.drawing.borderless = false;
    }
    pattern_options(ui, &mut chrome.drawing.pattern);
    ui.label("Fill");
    if let Some(color) = swatches(ui, "Fill", chrome.drawing.fill, &STICKY_COLORS) {
        chrome.drawing.fill = color;
    }
    if ui
        .selectable_label(chrome.drawing.fill == 0, "No fill")
        .clicked()
    {
        chrome.drawing.fill = 0;
    }
}

pub fn picker(ui: &mut Ui, chrome: &mut crate::Chrome, active: Tool, cmd: &mut HudCommand) {
    ui.label("Basic shapes");
    if let Some(form) = grid(
        ui,
        matches!(active, Tool::Rect | Tool::Ellipse).then_some(chrome.form),
        &mut chrome.dropped_at,
    ) {
        Shortcut::Shape(form).choose(chrome, cmd);
    }
    ui.separator();
    ui.label("Lines & connectors");
    ui.horizontal(|ui| {
        for t in LINES {
            t.button(ui, chrome, active, cmd, 38., false);
        }
    });
    ui.separator();
    ui.checkbox(&mut chrome.repeat, "Keep drawing");
    options(ui, chrome);
}

pub(super) fn ribbon(
    ui: &mut Ui,
    chrome: &mut crate::Chrome,
    active: Tool,
    cmd: &mut HudCommand,
    sketch: bool,
) {
    let width = ui.ctx().content_rect().width();
    let Some(current) = Shortcut::current(chrome, active) else {
        return;
    };
    let count = if width >= 900. {
        10
    } else if width >= 670. {
        5
    } else if width >= 550. {
        3
    } else {
        1
    };
    for (form, _) in Form::ALL
        .into_iter()
        .take(if width < 390. { 0 } else { count })
    {
        Shortcut::Shape(form).button(ui, chrome, active, cmd, 34., false);
    }
    if count < Form::ALL.len() {
        let more = glyph(ui, Icon::Shapes, "All shapes", false, 32.);
        egui::Popup::menu(&more).show(|ui| {
            ui.set_width(215.);
            if let Some(form) = grid(ui, Some(chrome.form), &mut chrome.dropped_at) {
                Shortcut::Shape(form).choose(chrome, cmd);
            }
        });
    }
    ui.separator();
    for t in LINES {
        if width >= 550. || (width >= 420. && matches!(t, Shortcut::Arrow | Shortcut::Line)) {
            t.button(ui, chrome, active, cmd, 34., false);
        }
    }
    ui.separator();
    // Keep the tools and pin in place when switching from a shape to a line.
    ui.add_enabled_ui(matches!(active, Tool::Rect | Tool::Ellipse), |ui| {
        if let Some(c) = colors(ui, chrome.drawing.fill, false, true) {
            chrome.drawing.fill = c;
        }
        fill_style(ui, &mut chrome.drawing.fill_style, None, cmd);
    });
    if let Some(c) = colors(ui, chrome.drawing.pen.color, true, false) {
        chrome.drawing.pen.color = c;
        chrome.drawing.borderless = false;
        if chrome.drawing.pen.width == 0. {
            chrome.drawing.pen.width = PenSettings::default().width;
        }
    }
    let style = line_button(ui, chrome.drawing.pattern, chrome.drawing.pen);
    if matches!(active, Tool::Rect | Tool::Ellipse) && !chrome.drawing.shape_visible() {
        let r = Rect::from_center_size(style.rect.left_center() + vec2(16., 0.), Vec2::splat(21.));
        ui.painter().line_segment(
            [r.left_bottom(), r.right_top()],
            Stroke::new(2., ui.visuals().error_fg_color),
        );
    }
    style_popup(&style).show(|ui| {
        ui.set_width(230.);
        options(ui, chrome);
        if ui.selectable_label(sketch, "Sketch outlines").clicked() {
            *cmd = HudCommand::ToggleSketch;
        }
        if width < 550. {
            ui.horizontal(|ui| {
                for t in LINES {
                    t.button(ui, chrome, active, cmd, 34., false);
                }
            });
        }
    });
    if glyph(
        ui,
        Icon::Repeat,
        "Keep drawing until Escape",
        chrome.repeat,
        32.,
    )
    .clicked()
    {
        chrome.repeat = !chrome.repeat;
    }
    ui.separator();
    let pinned = chrome.drawing.pins.contains(current);
    if glyph(ui, Icon::Pin, &current.pin_label(chrome), pinned, 32.).clicked() {
        chrome.drawing.pins.set(current, !pinned);
    }
}

fn paint_button(ui: &mut Ui, label: &str) -> (Response, Rect) {
    let (r, hit) = ui.allocate_exact_size(vec2(32., 32.), Sense::click());
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let visuals = ui.style().interact(&hit);
    ui.painter().rect_filled(r, 6., visuals.weak_bg_fill);
    if hit.has_focus() {
        ui.painter()
            .rect_stroke(r, 6., visuals.fg_stroke, egui::StrokeKind::Inside);
    }
    (
        hit.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label),
        Rect::from_center_size(r.left_center() + vec2(16., 0.), Vec2::splat(21.)),
    )
}

fn color_button(ui: &mut Ui, label: &str, color: u32, line: bool) -> Response {
    let (b, r) = paint_button(ui, label);
    paint_chip(ui.painter(), ui.visuals().weak_text_color(), r, color, line);
    b
}

fn paint_chip(p: &egui::Painter, edge: Color32, r: Rect, color: u32, line: bool) {
    if !line && (1..255).contains(&(color >> 24)) {
        let start = r.center() - vec2(6., 6.);
        for i in 0..4 {
            for j in 0..4 {
                let gray = if (i + j) % 2 == 0 { 215 } else { 145 };
                p.rect_filled(
                    Rect::from_min_size(start + vec2(i as f32, j as f32) * 3., Vec2::splat(3.)),
                    0.,
                    Color32::from_gray(gray),
                );
            }
        }
    }
    p.circle_stroke(r.center(), 10., Stroke::new(1., edge));
    if color >> 24 == 0 {
        p.line_segment(
            [
                r.left_bottom() + vec2(3., -3.),
                r.right_top() + vec2(-3., 3.),
            ],
            Stroke::new(1.7, Color32::RED),
        );
    } else if line {
        p.circle_stroke(r.center(), 7.5, Stroke::new(4., rgb(color)));
        p.circle_stroke(r.center(), 5., Stroke::new(1., edge));
    } else {
        p.circle_filled(r.center(), 9., rgb(color));
    }
}

fn colors(ui: &mut Ui, current: u32, line: bool, clear: bool) -> Option<u32> {
    let label = if line { "Line color" } else { "Fill color" };
    let b = color_button(ui, label, current, line);
    style_popup(&b)
        .show(|ui| {
            ui.set_width(190.);
            color_palette(
                ui,
                PaintSample {
                    first: current,
                    other: None,
                },
                line,
                clear,
            )
            .map(|edit| match edit {
                PaintEdit::Color(c) => c,
                PaintEdit::Alpha(a) => current & 0x00ffffff | u32::from(a) << 24,
            })
        })
        .and_then(|r| r.inner)
}

#[derive(Clone, Copy)]
struct PaintSample {
    first: u32,
    other: Option<u32>,
}

impl PaintSample {
    fn from_selection(mut colors: impl Iterator<Item = u32>) -> Option<Self> {
        let first = colors.next()?;
        Some(Self {
            first,
            other: colors.find(|c| *c != first),
        })
    }

    fn draw(self, ui: &Ui, r: Rect, line: bool) {
        if let Some(other) = self.other {
            let (left, right) = r.split_left_right_at_fraction(0.5);
            for (color, half) in [(self.first, left), (other, right)] {
                paint_chip(
                    &ui.painter().with_clip_rect(half),
                    ui.visuals().weak_text_color(),
                    r,
                    color,
                    line,
                );
            }
        } else {
            paint_chip(
                ui.painter(),
                ui.visuals().weak_text_color(),
                r,
                self.first,
                line,
            );
        }
    }
}

enum PaintEdit {
    Color(u32),
    Alpha(u8),
}

fn color_palette(ui: &mut Ui, current: PaintSample, line: bool, clear: bool) -> Option<PaintEdit> {
    let mut picked = None;
    for (name, palette) in [("Sticky", &STICKY_COLORS), ("Ink", &PEN_COLORS)] {
        if let Some(c) = swatches(
            ui,
            name,
            if current.other.is_some() {
                0
            } else {
                current.first
            },
            palette,
        ) {
            picked = Some(c);
        }
    }
    ui.horizontal(|ui| {
        if color_button(ui, "White", u32::MAX, line).clicked() {
            picked = Some(u32::MAX);
        }
        if clear && color_button(ui, "No fill", 0, false).clicked() {
            picked = Some(0);
        }
        let [_, r, g, b] = current.first.to_be_bytes();
        let mut rgb = [r, g, b];
        if ui
            .color_edit_button_srgb(&mut rgb)
            .on_hover_text("Custom color")
            .changed()
        {
            let [r, g, b] = rgb;
            picked = Some(u32::from_be_bytes([255, r, g, b]));
        }
    });
    let a = (current.first >> 24) as u8;
    if let Some(alpha) = alpha_control(ui, a) {
        return Some(PaintEdit::Alpha(alpha));
    }
    picked.map(|c| {
        if c == 0 {
            PaintEdit::Alpha(0)
        } else if a == 0 || current.other.is_some() {
            PaintEdit::Color(c)
        } else {
            PaintEdit::Color(c & 0x00ffffff | u32::from(a) << 24)
        }
    })
}

fn selection_palette(
    ui: &mut Ui,
    fill: Option<PaintSample>,
    line: Option<PaintSample>,
    cmd: &mut HudCommand,
) {
    let both = fill.is_some() && line.is_some();
    let width = if both {
        64. + ui.spacing().item_spacing.x
    } else {
        32.
    };
    let (r, hit) = ui.allocate_exact_size(vec2(width, 32.), Sense::click());
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Color"));
    let visuals = ui.style().interact(&hit);
    ui.painter().rect_filled(r, 7., visuals.weak_bg_fill);
    if hit.has_focus() {
        ui.painter()
            .rect_stroke(r, 7., visuals.fg_stroke, egui::StrokeKind::Inside);
    }
    for (sample, outline, x) in [(fill, false, r.left() + 16.), (line, true, r.right() - 16.)] {
        if let Some(sample) = sample {
            sample.draw(
                ui,
                Rect::from_center_size(pos2(x, r.center().y), Vec2::splat(21.)),
                outline,
            );
        }
    }
    let hit = hit
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Color");
    let key = hit.id.with("outline");
    let mut outline = line.is_some()
        && (fill.is_none()
            || if hit.clicked() {
                hit.interact_pointer_pos()
                    .is_some_and(|p| p.x > r.center().x)
            } else {
                ui.data(|data| data.get_temp::<bool>(key) == Some(true))
            });
    style_popup(&hit).show(|ui| {
        ui.set_width(190.);
        ui.horizontal(|ui| {
            for (sample, is_line, name) in [(fill, false, "Fill color"), (line, true, "Line color")]
            {
                if let Some(sample) = sample {
                    let b = tile(ui, name, outline == is_line, 36.);
                    sample.draw(
                        ui,
                        Rect::from_center_size(b.rect.center(), Vec2::splat(21.)),
                        is_line,
                    );
                    if b.clicked() {
                        outline = is_line;
                    }
                    if outline == is_line {
                        ui.painter().hline(
                            b.rect.x_range(),
                            b.rect.bottom(),
                            Stroke::new(2., super::chrome::ACCENT),
                        );
                    }
                }
            }
        });
        ui.separator();
        if let Some(sample) = if outline { line } else { fill }
            && let Some(color) = ui
                .push_id(outline, |ui| color_palette(ui, sample, outline, !outline))
                .inner
        {
            *cmd = match (outline, color) {
                (true, PaintEdit::Color(c)) => HudCommand::LineColor(c),
                (false, PaintEdit::Color(c)) => HudCommand::FillColor(c),
                (true, PaintEdit::Alpha(a)) => HudCommand::LineAlpha(a),
                (false, PaintEdit::Alpha(a)) => HudCommand::FillAlpha(a),
            };
        }
    });
    ui.data_mut(|data| data.insert_temp(key, outline));
}

fn fill_style(
    ui: &mut Ui,
    style: &mut e6_scene::FillStyle,
    owner: Option<ElementId>,
    cmd: &mut HudCommand,
) {
    let (b, r) = paint_button(ui, "Fill style");
    let ink = ui.visuals().text_color();
    ui.painter().rect_stroke(
        r.shrink(1.),
        3.,
        Stroke::new(1.5, ink),
        egui::StrokeKind::Inside,
    );
    for i in [5., 10., 15.] {
        ui.painter().line_segment(
            [
                r.left_bottom() + vec2(2., -i),
                r.left_bottom() + vec2(i, -2.),
            ],
            Stroke::new(1.3, ink),
        );
    }
    style_popup(&b).show(|ui| {
        ui.set_width(216.);
        ui.strong("Fill style");
        ui.horizontal_wrapped(|ui| {
            for (value, label) in e6_scene::FillStyle::ALL {
                ui.selectable_value(style, value, label);
            }
        });
        if let Some(id) = owner
            && ui.button("Gradients & shaders…").clicked()
        {
            *cmd = HudCommand::EditFill(id);
            ui.close();
        }
    });
}

fn line_button(ui: &mut Ui, pattern: Pattern, pen: PenSettings) -> Response {
    let (b, r) = paint_button(ui, "Line style");
    stroke_preview(
        ui,
        r,
        pattern,
        Stroke::new(
            pen.width.clamp(1.5, 4.),
            super::chrome::preview_ink(ui, pen.color),
        ),
    );
    b
}

pub fn toolbar(ui: &mut Ui, e: &Element, cmd: &mut HudCommand, compact: bool) {
    let mut diagram = e.diagram;
    let before = diagram;
    let shape = matches!(e.kind, ElementKind::Rect | ElementKind::Ellipse);
    if (e.contours().len() > 1
        || e.appearance
            .as_deref()
            .is_some_and(|a| a.compound.is_some()))
        && e.group.is_none()
        && glyph(ui, Icon::Split, "Split disconnected pieces", false, 32.).clicked()
    {
        *cmd = HudCommand::SplitShapes;
    }
    if shape && !e.is_compound() {
        let b = tile(ui, "Change shape", false, 32.);
        symbol(
            ui.painter(),
            b.rect.shrink2(vec2(6., 8.)),
            diagram.form,
            ui.visuals().text_color(),
        );
        egui::Popup::menu(&b).show(|ui| {
            ui.set_width(218.);
            if let Some(form) = grid(ui, Some(diagram.form), &mut None) {
                diagram.form = form;
            }
        });
    }
    if shape
        || matches!(
            e.kind,
            ElementKind::Sticky | ElementKind::Frame | ElementKind::Comment
        )
    {
        fill_button(ui, e, cmd);
        if e.kind == ElementKind::Sticky {
            text_ink(ui, e, cmd);
        }
    }
    if shape {
        fill_style(ui, &mut diagram.fill_style, Some(e.id), cmd);
    }
    if shape
        || matches!(
            e.kind,
            ElementKind::Stroke | ElementKind::Connector | ElementKind::Frame
        )
    {
        let mut pen = PenSettings {
            color: e.stroke_color,
            width: e.stroke_width,
        };
        if let Some(color) = colors(ui, e.stroke_color, true, false) {
            *cmd = HudCommand::Outline(PenSettings {
                color,
                width: if pen.width == 0. {
                    PenSettings::default().width
                } else {
                    pen.width
                },
            });
        }
        let b = line_button(ui, diagram.pattern, pen);
        style_popup(&b).show(|ui| {
            ui.set_width(230.);
            ui.strong("Line style");
            let original = pen;
            crate::pen_settings(ui, &mut pen);
            if let Some(c) = custom_color(ui, pen.color) {
                pen.color = c;
            }
            ui.add(
                egui::Slider::new(&mut pen.width, 0.5..=24.)
                    .clamping(egui::SliderClamping::Edits)
                    .step_by(0.5)
                    .suffix(" px")
                    .text("Width"),
            );
            if pen != original {
                *cmd = HudCommand::Outline(PenSettings {
                    width: if pen.width == 0. {
                        PenSettings::default().width
                    } else {
                        pen.width
                    },
                    ..pen
                });
            }
            pattern_options(ui, &mut diagram.pattern);
            if (shape || e.is_ink_path())
                && ui
                    .add_enabled(pen.width > 0., egui::Button::new("Gradients & shaders…"))
                    .on_disabled_hover_text("Choose a line width first")
                    .clicked()
            {
                *cmd = HudCommand::EditLinePaint(e.id);
                ui.close();
            }
            if shape && ui.button("No border").clicked() {
                *cmd = HudCommand::Outline(PenSettings { width: 0., ..pen });
            }
        });
    }
    if (shape || e.is_ink_path())
        && glyph(
            ui,
            Icon::Effects,
            "Stroke shaders · Fire writing, glow and more",
            false,
            32.,
        )
        .clicked()
    {
        *cmd = HudCommand::EditLinePaint(e.id);
    }
    if e.kind == ElementKind::Stroke
        && e.points.len() > 2
        && diagram.stroke_curve != e6_scene::StrokeCurve::Bezier
    {
        let smooth = diagram.stroke_curve == e6_scene::StrokeCurve::Smooth;
        if glyph(
            ui,
            Icon::Smooth,
            if smooth {
                "Restore hand-drawn path"
            } else {
                "Snap path to smooth Bézier curves"
            },
            smooth,
            32.,
        )
        .clicked()
        {
            diagram.stroke_curve = if smooth {
                e6_scene::StrokeCurve::Polyline
            } else {
                e6_scene::StrokeCurve::Smooth
            };
        }
    }
    if e.is_line() {
        let line = glyph(
            ui,
            Icon::Route,
            "Routing, arrowheads and label position",
            false,
            32.,
        );
        style_popup(&line).show(|ui| {
            routes(ui, &mut diagram);
            ui.label("Label position");
            ui.horizontal(|ui| {
                for (pos, name) in [
                    (LabelPosition::Start, "Start"),
                    (LabelPosition::Middle, "Middle"),
                    (LabelPosition::End, "End"),
                ] {
                    ui.selectable_value(&mut diagram.label_position, pos, name);
                }
            });
            for (i, label) in ["Start", "End"].into_iter().enumerate() {
                ui.label(label);
                ui.horizontal(|ui| {
                    for (tip, name) in [
                        (Tip::None, "None"),
                        (Tip::Arrow, "Arrow"),
                        (Tip::Open, "Open"),
                        (Tip::Circle, "Dot"),
                        (Tip::Diamond, "Diamond"),
                    ] {
                        ui.selectable_value(&mut diagram.tips[i], tip, name);
                    }
                });
            }
            if ui.button("Reverse arrowheads").clicked() {
                diagram.tips.swap(0, 1);
            }
        });
    }
    if e.can_label() {
        if glyph(
            ui,
            Icon::Tool(Tool::Text),
            if e.text.is_empty() {
                "Add label"
            } else {
                "Edit text"
            },
            false,
            32.,
        )
        .on_hover_text("Enter")
        .clicked()
        {
            *cmd = HudCommand::EditLabel(e.id);
        }
        typography(ui, e, cmd, compact);
    }
    if diagram != before {
        *cmd = HudCommand::Diagram(diagram);
    }
}

pub fn selection_colors<'a>(
    ui: &mut Ui,
    selected: impl Iterator<Item = &'a Element> + Clone,
    cmd: &mut HudCommand,
) {
    let fill = PaintSample::from_selection(
        selected
            .clone()
            .filter(|e| crate::accepts_fill(e.kind))
            .map(|e| e.color),
    );
    let line = PaintSample::from_selection(
        selected
            .clone()
            .filter(|e| crate::accepts_outline(e.kind))
            .map(|e| e.stroke_color),
    );
    if fill.is_some() || line.is_some() {
        selection_palette(ui, fill, line, cmd);
    }
    if selected.clone().all(|e| e.can_label())
        && let Some(note) = selected.clone().find(|e| e.kind == ElementKind::Sticky)
    {
        text_ink(ui, note, cmd);
    }
}

pub fn fill_button(ui: &mut Ui, e: &Element, cmd: &mut HudCommand) {
    let shape = matches!(e.kind, ElementKind::Rect | ElementKind::Ellipse);
    if let Some(c) = colors(ui, e.color, false, shape || e.kind == ElementKind::Frame) {
        *cmd = HudCommand::Panel(PanelAction::SetColor(c));
    }
}

pub fn starters(ui: &mut Ui) -> Option<e6_editor::templates::Template> {
    use e6_editor::templates::{SIZE, Template};
    let mut choice = None;
    for kind in [Template::Flowchart, Template::MindMap, Template::OrgChart] {
        let d = kind.build();
        let (r, b) = ui.allocate_exact_size(vec2(ui.available_width(), 58.), Sense::click());
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, d.title));
        let p = ui.painter();
        if b.hovered() || b.has_focus() {
            p.rect_filled(r, 6., ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let map =
            |a: Point| r.left_center() + vec2(4. + a.x * 0.106, (a.y - SIZE.height * 0.5) * 0.106);
        let ink = Stroke::new(1., ui.visuals().text_color());
        for edge in d.edges {
            p.line_segment(
                [
                    map(d.nodes[edge.from].bounds.center()),
                    map(d.nodes[edge.to].bounds.center()),
                ],
                ink,
            );
        }
        for n in d.nodes {
            p.add(egui::Shape::convex_polygon(
                n.form.polygon(n.bounds).into_iter().map(map).collect(),
                rgb(n.color),
                ink,
            ));
        }
        p.text(
            r.left_center() + vec2(96., 0.),
            egui::Align2::LEFT_CENTER,
            d.title,
            egui::FontId::proportional(14.),
            ui.visuals().text_color(),
        );
        if b.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            choice = Some(kind);
        }
    }
    choice
}
