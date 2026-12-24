//! The stage and object list share document handles with the script editor.
use super::*;
use crate::{
    Tool,
    chrome::{rgb, swatches},
};
use egui::{Pos2, Sense, Stroke, StrokeKind};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drawing {
    Ellipse,
    Rect,
    Triangle,
    Label,
}

pub struct Workshop {
    background: u32,
    pub fill: u32,
    pub drawing: Option<Drawing>,
    pub selected: Option<ElementId>,
    label: String,
    start: Option<Pos2>,
}

impl Default for Workshop {
    fn default() -> Self {
        Self {
            background: 0xff252653,
            fill: 0xffffbd44,
            drawing: None,
            selected: None,
            label: String::new(),
            start: None,
        }
    }
}

pub fn name(e: &Element) -> &'static str {
    match e.kind {
        ElementKind::Frame => "Frame",
        ElementKind::Text => "Label",
        ElementKind::Ellipse => "Ellipse",
        _ if e.diagram.form == e6_scene::Form::Triangle => "Triangle",
        _ => "Rectangle",
    }
}

const COLORS: [u32; 9] = [
    0xff252653, 0xff3361cc, 0xff8261dc, 0xff138d86, 0xff52e4d1, 0xffffbd44, 0xffff755d, 0xffffa3c6,
    0xfffaf7ed,
];

impl LessonView<'_> {
    pub(super) fn build(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        screen: Rect,
        panel: Rect,
        tint: Color32,
    ) -> Option<LessonAction> {
        use LessonAction::*;
        let mut action = None;
        let small = ui.ctx().content_rect().width() < 820.
            || super::super::compact_landscape(ui.ctx().content_rect().size());
        let p = ui.painter().with_clip_rect(area);
        let dot = ui.visuals().weak_text_color().gamma_multiply(0.26);
        for x in (10..area.width() as usize).step_by(20) {
            for y in (10..area.height() as usize).step_by(20) {
                p.circle_filled(area.min + vec2(x as f32, y as f32), 1., dot);
            }
        }
        let frame = self.scene.frames.get(self.index).copied();
        let creating = frame.is_none() || self.scene.needs == Some(Step::Destination);
        if frame.is_none() {
            p.rect_filled(screen, 8., ui.visuals().panel_fill);
            p.rect_stroke(
                screen,
                8.,
                Stroke::new(1.5, tint.gamma_multiply(0.55)),
                StrokeKind::Inside,
            );
            let center = screen.center();
            crate::icons::paint(
                &p,
                Rect::from_center_size(center - vec2(0., 20.), vec2(48., 48.)),
                Icon::Tool(Tool::Frame),
                tint,
            );
            p.text(
                center + vec2(0., 17.),
                egui::Align2::CENTER_CENTER,
                "Create frame",
                egui::FontId::proportional(18.),
                tint,
            );
            p.text(
                center + vec2(0., 42.),
                egui::Align2::CENTER_CENTER,
                "960 × 540",
                egui::FontId::monospace(13.),
                ui.visuals().weak_text_color(),
            );
            if ui
                .interact(screen, ui.scope_id().with("new frame"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                action = Some(Frame {
                    fill: self.tools.background,
                });
            }
        } else if let Some(frame) = frame {
            action = self.canvas(ui, screen, frame);
            let bar = &mut region(
                ui,
                "workshop tools",
                Rect::from_min_size(
                    screen.left_bottom() + vec2(0., 5.),
                    vec2(screen.width(), 44.),
                ),
            );
            bar.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                for (tool, icon, title) in [
                    (None, Icon::Tool(Tool::Select), "Select and move"),
                    (
                        Some(Drawing::Ellipse),
                        Icon::Tool(Tool::Ellipse),
                        "Circle or ellipse",
                    ),
                    (Some(Drawing::Rect), Icon::Tool(Tool::Rect), "Rectangle"),
                    (Some(Drawing::Triangle), Icon::Triangle, "Triangle"),
                    (Some(Drawing::Label), Icon::Tool(Tool::Text), "Text label"),
                ] {
                    if glyph(ui, icon, title, self.tools.drawing == tool, 36.).clicked() {
                        self.tools.drawing = tool;
                        self.tools.selected = None;
                    }
                }
                ui.separator();
                if glyph(ui, Icon::Undo, "Undo last scene edit", false, 36.).clicked() {
                    action = Some(Undo)
                }
                if !small {
                    ui.weak(if self.tools.drawing.is_some() {
                        "Drag to draw or click to place"
                    } else {
                        "Drag an object to move it"
                    });
                }
            });
        }
        let body = &mut region(
            ui,
            "build panel",
            panel.shrink2(vec2(
                if small { 14. } else { 26. },
                if small { 8. } else { 26. },
            )),
        );
        let scroll = egui::ScrollArea::vertical().id_salt((
            "build",
            self.current,
            self.scene.needs.map(Step::prompt),
        ));
        scroll.show(body, |ui| {
            self.instructions(ui, tint, small, frame, creating, &mut action)
        });
        action
    }

    fn instructions(
        &mut self,
        ui: &mut Ui,
        tint: Color32,
        small: bool,
        frame: Option<&Element>,
        creating: bool,
        action: &mut Option<LessonAction>,
    ) {
        use LessonAction::*;
        ui.set_width(ui.available_width());
        let short = ui.ctx().content_rect().height() < 480.;
        ui.spacing_mut().item_spacing.y = if short { 4. } else { 9. };
        let step = self.scene.needs;
        let phase = match step {
            Some(Step::Frame) => "1   /   FRAME",
            Some(Step::Shape | Step::Surface) => "2   /   OBJECT",
            Some(_) => "BUILD THE SCENE",
            None => "3   /   SCRIPT",
        };
        ui.label(RichText::new(phase).monospace().color(tint).strong());
        ui.label(
            RichText::new(step.map_or("Your scene is ready", Step::prompt))
                .size(if small { 21. } else { 26. })
                .strong(),
        );
        if creating {
            if frame.is_none() {
                ui.label(RichText::new("A scene is a frame and the objects inside it. You can move each object separately.").size(if short {14.} else {16.}));
                ui.label("Choose a background for your first frame.");
            } else {
                ui.label("Your first scene is ready. Make a destination for the camera, then draw what the audience will see there.");
            }
            ui.add_space(6.);
            ui.strong("Frame background");
            if let Some(color) = swatches(ui, "Background", self.tools.background, &COLORS) {
                self.tools.background = color;
            }
            ui.add_space(4.);
            if primary(
                ui,
                if frame.is_none() {
                    "Create frame"
                } else {
                    "Create second frame"
                },
            )
            .clicked()
            {
                *action = Some(Frame {
                    fill: self.tools.background,
                });
            }
            if frame.is_none() {
                ui.weak(
                    "Private practice · Your board stays untouched until you choose Keep on board.",
                );
            }
        } else if let Some(frame) = frame {
            if step.is_none() {
                ui.label("Each shape has its own @name. Two circles get @circle1 and @circle2. Click a name to change it.");
                if self.category == TutorialCategory::Shaders {
                    if primary(ui, "Open shader").clicked() {
                        *action = Some(StartShader {
                            lesson: self.current + 1,
                        });
                    }
                } else if primary(ui, "Write a script").clicked() {
                    *action = Some(Write);
                }
            } else if step == Some(Step::Label) {
                ui.label("Select T below the frame, type your words here and tap inside the frame to place them.");
            } else {
                ui.label(RichText::new("Pick a tool below the frame and a color here. Drag inside the frame to draw, or tap once to place a shape.").size(15.));
                if step == Some(Step::Surface) {
                    ui.label("Use a wide rectangle to see the full pattern, or draw an ellipse to clip it.");
                    if primary(ui, "Use a rectangle").clicked() {
                        *action = Some(StartShader {
                            lesson: self.current + 1,
                        });
                    }
                }
                if step == Some(Step::Shape) {
                    ui.label("Leave room above it. You’ll make it move up.");
                }
            }
            if self.scene.frames.len() > 1 {
                ui.horizontal(|ui| {
                    for (i, f) in self.scene.frames.iter().enumerate() {
                        if ui
                            .selectable_label(i == self.index, f.reference())
                            .clicked()
                        {
                            *action = Some(Build { frame: i + 1 });
                        }
                    }
                });
            }
            ui.separator();
            if self.tools.drawing == Some(Drawing::Label) {
                ui.add(
                    egui::TextEdit::singleline(&mut self.tools.label)
                        .id(egui::Id::unique("practice label"))
                        .hint_text("Type your label")
                        .char_limit(60),
                );
            }
            ui.strong("New object color");
            if let Some(color) = swatches(ui, "Object", self.tools.fill, &COLORS) {
                self.tools.fill = color;
            }
            if self.tools.fill == frame.color {
                ui.label(
                    "This matches the background. Pick a different color so the object is visible.",
                );
            }
            if let Some(Err(message)) = self.feedback {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            ui.add_space(6.);
            ui.strong("Objects in this scene");
            for e in self
                .elements
                .iter()
                .filter(|e| frame.bounds.contains(e.bounds.center()))
            {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14., 14.), Sense::hover());
                    ui.painter().rect_filled(r, 3., rgb(e.color));
                    let title = name(e);
                    if e.id == frame.id {
                        ui.label(title);
                    } else if ui
                        .selectable_label(self.tools.selected == Some(e.id), title)
                        .clicked()
                    {
                        self.tools.selected = Some(e.id);
                        self.tools.drawing = None;
                    }
                    let rename = ui.button(e.reference()).on_hover_text("Rename in scripts");
                    egui::Popup::menu(&rename)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            if let Some(name) = crate::reference_editor(ui, e) {
                                *action = Some(Rename { id: e.id, name });
                            }
                        });
                    if !e.text.is_empty() {
                        ui.add(egui::Label::new(&e.text).truncate());
                    }
                });
            }
            if step.is_none() {
                ui.weak("Select an object to find it. Drag to move it, or pick another tool to draw more.");
            }
        }
        if creating && let Some(Err(message)) = self.feedback {
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
    }

    fn canvas(&mut self, ui: &mut Ui, screen: Rect, frame: &Element) -> Option<LessonAction> {
        let hit = ui
            .interact(
                screen,
                ui.scope_id().with("practice drawing"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(if self.tools.drawing.is_some() {
                egui::CursorIcon::Crosshair
            } else {
                egui::CursorIcon::Grab
            });
        let scale = screen.width() / frame.bounds.size().width;
        let bounds = |e: &Element| {
            let b = e.bounds;
            Rect::from_min_size(
                screen.min + vec2(b.min.x - frame.bounds.min.x, b.min.y) * scale,
                vec2(b.size().width, b.size().height) * scale,
            )
        };
        let p = ui
            .ctx()
            .layer_painter(egui::LayerId::new(
                egui::Order::Middle,
                ui.scope_id().with("selection"),
            ))
            .with_clip_rect(screen);
        if hit.drag_started() || hit.clicked() {
            self.tools.start = ui
                .input(|i| i.pointer.press_origin())
                .or(hit.interact_pointer_pos());
            self.tools.selected = None;
            if self.tools.drawing.is_none()
                && let Some(pos) = self.tools.start
            {
                self.tools.selected = self
                    .elements
                    .iter()
                    .rev()
                    .find(|e| e.kind != ElementKind::Frame && bounds(e).contains(pos))
                    .map(|e| e.id);
            }
        }
        let select = |r: Rect| {
            p.rect_stroke(
                r.expand(3.),
                3.,
                Stroke::new(3., Color32::WHITE),
                StrokeKind::Middle,
            );
            p.rect_stroke(
                r.expand(3.),
                3.,
                Stroke::new(1.5, ACCENT),
                StrokeKind::Middle,
            );
        };
        let local = |pos: Pos2| (pos - screen.min) / scale;
        let fit = |pos: egui::Vec2, size: egui::Vec2| {
            pos.min(vec2(960., 540.) - size).max(egui::Vec2::ZERO)
        };
        if let Some(e) = self
            .elements
            .iter()
            .find(|e| Some(e.id) == self.tools.selected)
        {
            let r = bounds(e);
            let size = vec2(e.bounds.size().width, e.bounds.size().height);
            let pos = fit(
                local(
                    r.min
                        + if hit.dragged() || hit.drag_stopped() {
                            hit.interact_pointer_pos()? - self.tools.start?
                        } else {
                            egui::Vec2::ZERO
                        },
                ),
                size,
            );
            select(Rect::from_min_size(screen.min + pos * scale, r.size()));
            if hit.drag_stopped() {
                return Some(LessonAction::Move {
                    id: e.id,
                    x: pos.x,
                    y: pos.y,
                });
            }
        }
        if !(hit.clicked() || hit.dragged() || hit.drag_stopped()) {
            return None;
        }
        let shape = self.tools.drawing?;
        let start = local(self.tools.start?);
        let end = local(screen.clamp(hit.interact_pointer_pos()?));
        let dragged = (end - start).abs();
        let (pos, size) = if hit.clicked() || dragged.min_elem() < 8. {
            let size = if shape == Drawing::Label {
                vec2(320., 72.)
            } else {
                vec2(128., 128.)
            };
            (fit(start - size * 0.5, size), size)
        } else {
            (start.min(end), dragged)
        };
        let r = Rect::from_min_size(screen.min + pos * scale, size * scale);
        let fill = rgb(self.tools.fill);
        match shape {
            Drawing::Ellipse => {
                p.add(egui::Shape::ellipse_filled(
                    r.center(),
                    r.size() * 0.5,
                    fill,
                ));
            }
            Drawing::Triangle => {
                p.add(egui::Shape::convex_polygon(
                    vec![r.center_top(), r.right_bottom(), r.left_bottom()],
                    fill,
                    Stroke::NONE,
                ));
            }
            Drawing::Rect => {
                p.rect_filled(r, 0., fill);
            }
            Drawing::Label => select(r),
        }
        (hit.clicked() || hit.drag_stopped()).then(|| LessonAction::Draw {
            shape,
            fill: self.tools.fill,
            x: pos.x,
            y: pos.y,
            width: size.x,
            height: size.y,
            text: self.tools.label.clone(),
        })
    }
}
