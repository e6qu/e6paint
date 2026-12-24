//! A practice desk over the canvas. The stage stays in view while the lesson scrolls.
use super::{
    HudCommand,
    chrome::{ACCENT, glyph},
    icons::Icon,
    timeline::{CODE_BACKGROUND, script_editor},
};
use e6_editor::{
    animation::Timeline,
    tutorial::{Lesson, Scene, Step},
};
use e6_scene::{Element, ElementId, ElementKind};
mod hub;
mod shaders;
pub(super) mod tour;
mod workshop;
use egui::{
    Align, Align2, Color32, FontId, Key, Layout, Rect, RichText, Stroke, Ui, UiBuilder, vec2,
};
pub use hub::{TutorialCategory, tutorial_hub};
pub use shaders::shader_inspector;
pub use workshop::{Drawing, Workshop, name};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LessonAction {
    Read,
    Open,
    Home,
    Close,
    Category {
        category: TutorialCategory,
    },
    Tour,
    /// Lesson numbers start at one.
    Select {
        lesson: usize,
    },
    /// Open a shader lesson using the practice artwork, creating a rectangle if needed.
    StartShader {
        lesson: usize,
    },
    Run {
        source: String,
    },
    Reset,
    Frame {
        fill: u32,
    },
    Build {
        frame: usize,
    },
    Draw {
        shape: Drawing,
        fill: u32,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        #[serde(default)]
        text: String,
    },
    Move {
        id: ElementId,
        x: f32,
        y: f32,
    },
    /// Set frame-relative offsets at the paused playhead. A group shares its pivot.
    Position {
        id: ElementId,
        x: f32,
        y: f32,
    },
    UndoDrag,
    /// Choose the primary shape in the guide without overwriting a draft.
    ExampleTarget {
        id: ElementId,
    },
    Rename {
        id: ElementId,
        name: String,
    },
    Undo,
    Write,
    #[serde(skip)]
    Edited,
    Keep,
    Play,
    Pause,
    Replay,
    Seek {
        time_ms: u32,
    },
    Follow,
}

pub(super) fn launch(ui: &mut Ui, cmd: &mut HudCommand) {
    if glyph(ui, Icon::Tutorial, "Tutorial", false, 32.).clicked() {
        *cmd = HudCommand::Tutorial;
    }
}

pub(super) fn button(ui: &mut Ui) -> bool {
    let ink = Color32::from_rgb(25, 45, 50);
    let (rect, response) = ui.allocate_exact_size(vec2(92., 32.), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tutorial"));
    let fill = if response.hovered() || response.has_focus() {
        Color32::from_rgb(166, 248, 219)
    } else {
        Color32::from_rgb(126, 226, 198)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 9., fill);
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            9.,
            Stroke::new(2., super::chrome::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    super::icons::paint(
        painter,
        Rect::from_center_size(rect.left_center() + vec2(17., 0.), vec2(27., 27.)),
        Icon::Tutorial,
        ink,
    );
    painter.text(
        rect.left_center() + vec2(34., 0.),
        Align2::LEFT_CENTER,
        "Tutorial",
        FontId::proportional(14.),
        ink,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Open tutorials and the board tour")
        .clicked()
}

pub struct LessonView<'a> {
    pub lessons: &'a [Lesson],
    pub current: usize,
    pub range: std::ops::Range<usize>,
    pub category: TutorialCategory,
    pub completed: &'a [bool],
    pub draft: &'a mut String,
    pub last_run: &'a str,
    pub feedback: Option<&'a Result<bool, String>>,
    pub clip: Option<&'a Timeline>,
    pub scene: Scene<'a>,
    pub elements: &'a [Element],
    pub tools: &'a mut Workshop,
    pub building: bool,
    pub gallery: bool,
    pub index: usize,
    pub ms: u32,
    pub playing: bool,
    pub can_undo_drag: bool,
    pub reduced: bool,
}

fn region(ui: &mut Ui, id: &str, r: Rect) -> Ui {
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    child
}

impl LessonView<'_> {
    pub fn show(mut self, ui: &mut Ui) -> (Rect, Option<LessonAction>) {
        use LessonAction::*;
        let bounds = ui.available_rect_before_wrap();
        let landscape = super::compact_landscape(bounds.size());
        let narrow = bounds.width() < 820. || landscape;
        let mut action = None;
        let popup = egui::Popup::is_any_open(ui.ctx());
        let editor_id = ui.scope_id().with(("lesson source", self.current));
        let typing = ui
            .memory(|m| m.has_focus(editor_id) || m.has_focus(egui::Id::unique("practice label")));
        let key =
            |key| ui.input(|i| i.key_pressed(key) && i.modifiers.is_none()) && !typing && !popup;
        let back = key(Key::ArrowLeft);
        let forward = key(Key::ArrowRight);
        let play = key(Key::Space);
        let escape = key(Key::Escape);
        let run = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Enter));
        let count = self.range.len();
        let number = self.current - self.range.start + 1;
        let dark = ui.visuals().dark_mode;
        let paper = ui.visuals().panel_fill;
        let tint = if dark {
            Color32::from_rgb(172, 159, 255)
        } else {
            ACCENT
        };
        let desk = if dark {
            Color32::from_rgb(23, 26, 44)
        } else {
            Color32::from_rgb(238, 240, 250)
        };
        ui.painter().rect_filled(bounds, 0., paper);
        let mut header = bounds;
        header.set_height(56.);
        let header_ui = &mut region(ui, "course header", header.shrink2(vec2(10., 9.)));
        header_ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if glyph(ui, Icon::Home, "Tutorial categories", false, 36.).clicked() {
                action = Some(Home);
            }
            if !narrow {
                ui.label(RichText::new(self.category.label()).size(17.).strong());
                ui.add_space(10.);
            }
            let w = (ui.available_width() - 126.).clamp(78., 280.);
            ui.spacing_mut().interact_size.y = 34.;
            egui::ComboBox::from_id_salt("course contents")
                .width(w)
                .truncate()
                .selected_text(if count == 1 {
                    self.lessons[self.current].title.to_owned()
                } else if bounds.width() < 510. {
                    format!("{number} of {count}")
                } else {
                    format!(
                        "{:02} / {}   {}",
                        number,
                        count,
                        if self.category == TutorialCategory::Shaders {
                            self.lessons[self.current].title
                        } else {
                            self.lessons[self.current].section
                        }
                    )
                })
                .height((bounds.height() - 90.).clamp(140., 660.))
                .show_ui(ui, |ui| {
                    ui.set_min_width(239.);
                    let mut group = "";
                    for n in self.range.clone() {
                        let item = &self.lessons[n];
                        if item.section != group {
                            group = item.section;
                            ui.add_space(5.);
                            ui.label(RichText::new(group).strong().color(tint));
                        }
                        let mark = if self.completed[n] {
                            "✓".to_owned()
                        } else {
                            format!("{:02}", n + 1 - self.range.start)
                        };
                        if ui
                            .selectable_label(n == self.current, format!("{mark}   {}", item.title))
                            .clicked()
                        {
                            action = Some(Select { lesson: n + 1 });
                        }
                    }
                });
            if !narrow {
                let done = self.completed[self.range.clone()]
                    .iter()
                    .filter(|v| **v)
                    .count();
                ui.weak(format!("{done} of {count} solved"));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if glyph(ui, Icon::Close, "Return to board   Esc", false, 36.).clicked() || escape {
                    action = Some(Close);
                }
                if self.current + 1 < self.range.end
                    && (glyph(ui, Icon::Next, "Next lesson   →", true, 36.).clicked() || forward)
                {
                    action = Some(Select {
                        lesson: self.current + 2,
                    });
                }
                if (ui
                    .add_enabled_ui(self.current > self.range.start, |ui| {
                        glyph(ui, Icon::Back, "Previous lesson   ←", false, 36.)
                    })
                    .inner
                    .clicked()
                    || back)
                    && self.current > self.range.start
                {
                    action = Some(Select {
                        lesson: self.current,
                    });
                }
            });
        });
        let mut panel = bounds;
        panel.min.y = header.bottom();
        if let Some(Select { lesson }) = action
            && self.category == TutorialCategory::Shaders
            && (self.gallery || !self.building)
        {
            action = Some(StartShader { lesson });
        }
        if self.gallery {
            let edit = self.shader_gallery(ui, panel, tint);
            return (Rect::NOTHING, action.or(edit));
        }
        let mut stage = panel;
        if narrow && !landscape {
            let mut height = (bounds.width() * 0.5625 + 54.).min(panel.height() * 0.47);
            if !self.building {
                // Leave room for the first example, its edit and Run on a phone.
                height = height.min((panel.height() - 462.).max(145.));
            }
            stage.set_height(height);
            panel.min.y = stage.bottom();
        } else {
            let width = if landscape {
                (bounds.width() * 0.47).clamp(248., 390.)
            } else {
                (bounds.width() * 0.36).clamp(380., 530.)
            };
            panel.min.x = panel.right() - width;
            stage.max.x = panel.left();
        }
        ui.painter().rect_filled(stage, 0., desk);
        let pad = if narrow { 8. } else { 24. };
        let mut area = stage.shrink2(vec2(pad, 0.));
        let caption_only = narrow && !self.building && self.clip.is_none() && self.index == 0;
        area.max.y -= if caption_only { 0. } else { 54. };
        let tracks = self.clip.map_or(0, |c| c.tracks.len().min(3));
        let lanes = self.category != TutorialCategory::Shaders
            && tracks > 0
            && !narrow
            && area.height() > 360.;
        if lanes {
            area.max.y -= tracks as f32 * 36. + 16.;
        }
        let w = area.width().min(area.height() * 16. / 9.).max(1.);
        let screen = Rect::from_center_size(area.center(), vec2(w, w * 9. / 16.));
        let control = Rect::from_center_size(
            egui::pos2(stage.center().x, screen.bottom() + 27.),
            vec2(area.width().min(w.max(260.)), 42.),
        );
        if self.building {
            let edit = self.build(ui, stage, screen, panel, tint);
            return (screen, action.or(edit));
        }
        let controls = &mut region(ui, "play lesson", control);
        if let Some(clip) = self.clip {
            let clicked = self.playing
                && ui
                    .interact(
                        screen,
                        ui.scope_id().with("stage toggle"),
                        egui::Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked();
            controls.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                let duration = clip.duration();
                if glyph(ui, Icon::Undo, "Replay from the first frame", false, 30.).clicked() {
                    action = Some(Replay);
                }
                if !self.reduced
                    && (glyph(
                        ui,
                        if self.playing {
                            Icon::Pause
                        } else {
                            Icon::Play
                        },
                        "Play or pause   Space",
                        false,
                        32.,
                    )
                    .clicked()
                        || play
                        || clicked)
                {
                    action = Some(if self.playing { Pause } else { Play });
                }
                if clip.next.is_some()
                    && glyph(ui, Icon::Next, "Go to linked scene", false, 30.).clicked()
                {
                    action = Some(Follow);
                }
                if clip.cues().next().is_some() {
                    let menu = glyph(ui, Icon::Pin, "Jump to cue", false, 30.);
                    egui::Popup::menu(&menu).show(|ui| {
                        for (t, label) in clip.cues() {
                            if ui
                                .button(format!("{:.2}s   {label}", t as f32 / 1000.))
                                .clicked()
                            {
                                action = Some(Seek { time_ms: t });
                                ui.close();
                            }
                        }
                    });
                }
                let mut time = self.ms;
                ui.spacing_mut().slider_width =
                    (ui.available_width() - if w < 430. { 60. } else { 128. }).max(32.);
                if ui
                    .add(
                        egui::Slider::new(&mut time, 0..=duration)
                            .show_value(false)
                            .trailing_fill(true),
                    )
                    .changed()
                {
                    action = Some(Seek { time_ms: time });
                }
                let seconds = self.ms as f32 / 1000.;
                ui.monospace(if w < 430. {
                    format!("{seconds:.2}s")
                } else {
                    format!("{seconds:.2} / {:.2}s", duration as f32 / 1000.)
                });
            });
            if lanes {
                for (index, track) in clip.tracks.iter().take(tracks).enumerate() {
                    let row = Rect::from_min_size(
                        control.left_bottom() + vec2(0., 6. + 36. * index as f32),
                        vec2(w, 34.),
                    );
                    let lane = &mut region(ui, &format!("track {index}"), row);
                    lane.horizontal_centered(|ui| {
                        let name = match track.object {
                            None if !clip.events.is_empty() && track.keys.len() == 1 => "Events",
                            None => "Camera",
                            Some(_) if !track.members.is_empty() => "Group",
                            Some(id) => &self.reference(id),
                        };
                        ui.add_sized(
                            vec2(64., 24.),
                            egui::Label::new(RichText::new(name).strong()),
                        );
                        let key = track.sample(self.ms);
                        let readout = if name == "Events" {
                            format!("{} events", clip.events.len())
                        } else if w > 540. {
                            format!(
                                "{:.2}×  {:.0}°   X {:.2}   Y {:.2}",
                                key.scale, key.turn, key.offset.x, key.offset.y
                            )
                        } else {
                            format!("{:.2}×  {:.0}°", key.scale, key.turn)
                        };
                        let width =
                            (ui.available_width() - if w > 540. { 249. } else { 108. }).max(40.);
                        let (r, hit) =
                            ui.allocate_exact_size(vec2(width, 28.), egui::Sense::click());
                        let d = clip.duration().max(1);
                        let x = |t| r.left() + 7. + (width - 14.) * t as f32 / d as f32;
                        let p = ui.painter();
                        let y = r.center().y;
                        p.line_segment(
                            [egui::pos2(x(0), y), egui::pos2(x(d), y)],
                            egui::Stroke::new(1.5, ui.visuals().weak_text_color()),
                        );
                        let mut nearest = None;
                        let pointer = hit.interact_pointer_pos().or(hit.hover_pos());
                        for t in track
                            .keys
                            .iter()
                            .map(|k| k.ms)
                            .chain(clip.events.iter().filter(|_| index == 0).map(|e| e.0))
                        {
                            let center = egui::pos2(x(t), y);
                            p.add(egui::Shape::convex_polygon(
                                [vec2(-5., 0.), vec2(0., -5.), vec2(5., 0.), vec2(0., 5.)]
                                    .map(|v| center + v)
                                    .to_vec(),
                                tint,
                                egui::Stroke::NONE,
                            ));
                            if let Some(pos) = pointer {
                                let dx = (pos.x - center.x).abs();
                                if nearest.is_none_or(|(distance, _)| dx < distance) {
                                    nearest = Some((dx, t));
                                }
                            }
                        }
                        p.vline(x(self.ms), r.y_range(), egui::Stroke::new(2., tint));
                        if let Some((_, t)) = nearest {
                            if hit.clicked() {
                                action = Some(Seek { time_ms: t });
                            }
                            hit.on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(format!("Jump to {t} ms"));
                        }
                        ui.monospace(readout);
                    });
                }
            }
            if let Some(caption) = clip.caption(self.ms) {
                let painter = ui
                    .ctx()
                    .layer_painter(egui::LayerId::new(
                        egui::Order::Middle,
                        ui.scope_id().with("lesson subtitles"),
                    ))
                    .with_clip_rect(screen);
                let text = painter.layout(
                    caption.into(),
                    egui::FontId::proportional(17.),
                    Color32::WHITE,
                    (w - 32.).max(1.),
                );
                let pos = screen.center_bottom() - vec2(text.size().x / 2., text.size().y + 15.);
                painter.rect_filled(
                    Rect::from_min_size(pos, text.size()).expand(6.),
                    5.,
                    Color32::from_black_alpha(205),
                );
                painter.galley(pos, text, Color32::WHITE);
            }
        } else if !caption_only {
            controls.horizontal_centered(|ui| {
                if self.index == 1 {
                    if ui.button("Replay from start").clicked() {
                        action = Some(Replay);
                    }
                } else {
                    ui.weak(if self.category == TutorialCategory::Shaders {
                        "Run the shader to preview your colors."
                    } else {
                        "Your scene  ·  Run your script to preview motion."
                    });
                }
            });
        }
        if narrow && self.category == TutorialCategory::Shaders {
            // Keep the action that checks the edit reachable below a scrolling phone lesson.
            let mut bottom = panel;
            bottom.min.y = panel.max.y - 48.;
            panel.max.y = bottom.min.y;
            let controls = &mut region(ui, "shader actions", bottom.shrink2(vec2(12., 5.)));
            if let Some(command) = self.shader_actions(controls, run) {
                action = Some(command);
            }
        }
        let body = &mut region(
            ui,
            "exercise",
            panel.shrink2(vec2(if narrow { 14. } else { 23. }, 12.)),
        );
        let room = body.available_height();
        egui::ScrollArea::vertical()
            .id_salt(("lesson", self.current))
            .show(body, |ui| {
                if let Some(edit) = self.exercise(ui, room, editor_id, run) {
                    action = Some(edit);
                }
            });
        (screen, action)
    }

    fn exercise(
        self,
        ui: &mut Ui,
        room: f32,
        editor_id: egui::Id,
        run: bool,
    ) -> Option<LessonAction> {
        let narrow = ui.ctx().content_rect().width() < 820.
            || super::compact_landscape(ui.ctx().content_rect().size());
        let tint = if ui.visuals().dark_mode {
            Color32::from_rgb(172, 159, 255)
        } else {
            ACCENT
        };
        if self.category == TutorialCategory::Shaders {
            return self.shader_exercise(ui, editor_id, run, tint, narrow);
        }
        let mut action = None;
        use LessonAction::*;
        let lesson = &self.lessons[self.current];
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = if narrow { 4. } else { 7. };
        ui.label(
            RichText::new(lesson.title)
                .strong()
                .size(if narrow { 21. } else { 26. }),
        );
        let example = self.scene.remap(lesson.example)?;
        let edit = self.scene.remap(lesson.edit)?;
        ui.label(RichText::new(lesson.intro).size(if narrow { 14. } else { 15. }));
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Syntax").color(tint).strong());
            if lesson.syntax.contains('[') {
                ui.weak("Brackets mark optional settings.");
            }
        });
        ui.add(egui::Label::new(RichText::new(&lesson.syntax).monospace().size(14.)).wrap());
        ui.horizontal_wrapped(|ui| {
            for e in self.elements {
                let (r, _) = ui.allocate_exact_size(vec2(12., 12.), egui::Sense::hover());
                ui.painter().rect_filled(r, 3., crate::chrome::rgb(e.color));
                ui.monospace(e.reference()).on_hover_text(name(e));
            }
        });
        if self.scene.shapes.len() > 1
            && (lesson.example.contains("@circle1") || lesson.edit.contains("@circle1"))
        {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Example shape");
                for (i, e) in self.scene.shapes.iter().enumerate() {
                    if ui
                        .selectable_label(i == 0, e.reference())
                        .on_hover_text("Change the example and suggestion. Keep your draft.")
                        .clicked()
                    {
                        action = Some(ExampleTarget { id: e.id });
                    }
                }
            });
        }
        ui.separator();
        let width = ui.available_width();
        ui.horizontal(|ui| {
            ui.strong("Example");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.draft.is_empty()
                    && ui
                        .button("Copy example")
                        .on_hover_text("Copy the starting code without changing your draft")
                        .clicked()
                {
                    ui.ctx().copy_text(example.clone());
                }
                if self.draft.is_empty()
                    && ui
                        .button("Try example")
                        .on_hover_text(
                            "Put this starting script in the empty editor and preview it",
                        )
                        .clicked()
                {
                    action = Some(Run {
                        source: example.clone(),
                    });
                }
            });
        });
        let paper = if ui.visuals().dark_mode {
            Color32::from_rgb(39, 44, 64)
        } else {
            Color32::from_rgb(241, 243, 251)
        };
        egui::Frame::new()
            .fill(paper)
            .corner_radius(8.)
            .inner_margin(9.)
            .show(ui, |ui| {
                ui.set_width(width - 18.);
                ui.spacing_mut().item_spacing.y = 1.;
                ui.spacing_mut().interact_size.y = 16.;
                egui::ScrollArea::both()
                    .id_salt(("sample", self.current))
                    .max_height(if narrow { 115. } else { 180. })
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, line) in example.lines().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    vec2(17., 16.),
                                    egui::Label::new(
                                        RichText::new((i + 1).to_string()).monospace().weak(),
                                    ),
                                );
                                let highlight = lesson.target.contains(&i)
                                    || (lesson.target.is_empty() && lesson.target.start == i + 1);
                                let code = RichText::new(line).monospace().size(14.);
                                ui.label(if highlight {
                                    code.strong().color(tint)
                                } else {
                                    code
                                });
                            });
                        }
                    });
            });
        ui.spacing_mut().interact_size.y = 18.;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Your turn").color(tint).strong());
            ui.strong(lesson.location);
        });
        ui.label(RichText::new(lesson.task).size(15.));
        ui.add(
            egui::Label::new(RichText::new(edit.trim()).monospace().size(14.).color(tint)).wrap(),
        );
        if self.clip.is_some() {
            if self.draft != self.last_run {
                ui.weak("Run your changes before dragging a shape.");
            } else if self.playing {
                ui.weak("Pause or scrub to a moment to drag a shape.");
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("{} ms", self.ms));
                    ui.label("Drag a shape to set its position.");
                    if self.can_undo_drag && ui.button("Undo drag").clicked() {
                        action = Some(UndoDrag);
                    }
                });
            }
        }
        ui.spacing_mut().interact_size.y = 32.;
        egui::Frame::new()
            .fill(CODE_BACKGROUND)
            .corner_radius(9.)
            .show(ui, |ui| {
                ui.set_width(width);
                egui::ScrollArea::vertical()
                    .max_height((room - 525.).clamp(115., 245.))
                    .id_salt(("code", self.current))
                    .show(ui, |ui| {
                        let rows = ((room - 500.) / 18.).clamp(
                            if narrow { 3. } else { 4. },
                            example.lines().count().clamp(5, 9) as f32,
                        ) as usize;
                        if script_editor(
                            ui,
                            self.draft,
                            self.elements,
                            Some(editor_id),
                            width,
                            rows,
                        )
                        .changed()
                        {
                            action = Some(Edited);
                        }
                    });
            });
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "Run script")
                .on_hover_text("Ctrl/Cmd + Enter")
                .clicked()
                || run
            {
                action = Some(Run {
                    source: self.draft.clone(),
                });
            }
            if ui.button("Edit scene").clicked() {
                action = Some(Build { frame: 1 })
            }
            if !self.last_run.is_empty()
                && *self.draft == self.last_run
                && ui
                    .button("Keep on board")
                    .on_hover_text(
                        "Copy this scene and script to your board. Shared rooms see the edit.",
                    )
                    .clicked()
            {
                action = Some(Keep);
            }
        });
        if self.last_run.is_empty() && self.feedback.is_none() {
            self.guide_line(ui, &example, tint);
        }
        if let Some(Err(message)) = self.feedback {
            ui.colored_label(ui.visuals().error_fg_color, message);
        } else if let Some(Ok(solved)) = self.feedback {
            if *solved {
                ui.label(RichText::new("✓ Goal reached").strong().color(tint));
                if self.current + 1 < self.range.end
                    && ui
                        .button(format!(
                            "Next   →   {}",
                            self.lessons[self.current + 1].title
                        ))
                        .clicked()
                {
                    action = Some(Select {
                        lesson: self.current + 2,
                    });
                }
            } else {
                ui.label(if *self.draft == example {
                    "Example ready. Make the change above, then run your script."
                } else {
                    lesson.task
                });
            }
            if self.current == 0
                && *solved
                && let Some(clip) = self.clip
                && let Some((id, ms, dy)) = e6_editor::tutorial::rise(clip)
            {
                ui.label(format!("Object {} rises {:.1}% of the frame height in {:.2} seconds. Try doubling the time and run again.",self.reference(id),100.*dy, ms as f32/1000.));
            } else if *solved {
                ui.label(lesson.watch);
            }
        }
        if self.reduced {
            ui.label("Reduced motion is on. Drag the slider to explore.");
        }
        ui.separator();
        ui.collapsing("Language reference", |ui| {
                ui.label("Use whole milliseconds. Scale 1 keeps the original size. Positive turns are clockwise. X and Y are fractions of the frame.");
                ui.label("Curves · smooth, linear, in, out, hold");
                for (syntax,help) in reference() {
                    ui.monospace(syntax);
                    ui.label(help);
                    ui.separator();
                }
            });
        action
    }

    fn reference(&self, id: ElementId) -> String {
        self.elements
            .iter()
            .find(|e| e.id == id)
            .map_or_else(|| format!("Missing {}", id.raw()), Element::reference)
    }

    fn guide_line(&self, ui: &mut Ui, example: &str, tint: Color32) {
        let lines: Vec<_> = example.lines().collect();
        let completed = self.draft.rsplit_once('\n').map_or("", |(lines, _)| lines);
        let mut correction = None;
        let mut i = 0;
        for typed in completed.lines().map(str::trim).filter(|s| !s.is_empty()) {
            if self.current == 0 && i < 2 {
                let mut words = typed
                    .split('#')
                    .next()
                    .unwrap_or_default()
                    .split_whitespace();
                let Some(op) = words.next() else { continue };
                let id = words.next().and_then(|s| {
                    let s = s.strip_prefix("id=").unwrap_or(s);
                    self.elements
                        .iter()
                        .find(|e| e.reference() == s || s.parse::<u64>() == Ok(e.id.raw()))
                        .map(|e| e.id.raw())
                });
                if i == 0
                    && (op != "frame"
                        || id != self.scene.frames.first().map(|f| f.id.raw())
                        || words.next().is_some())
                {
                    correction =
                        Some("Check the first line. Use frame id= followed by your frame name.");
                    break;
                }
                if i == 1
                    && (op != "object"
                        || !self.scene.shapes.iter().any(|e| Some(e.id.raw()) == id)
                        || words.next().is_some())
                {
                    correction = Some(
                        "Check the second line. Use object id= followed by a shape name from the list above.",
                    );
                    break;
                }
            }
            if i + 1 == lines.len() {
                break;
            }
            i += 1;
        }
        let line = lines[i].trim();
        let op = line.split_whitespace().next();
        let help = match op {
            Some("frame") => {
                "Type this line, then press Enter. The word frame picks the scene. Type @ to choose its name."
            }
            Some("object") => {
                "Type this line and press Enter. Use the name of the shape you want to move."
            }
            Some("camera") => {
                "Choose the camera. The keys below it will change the view of the entire frame."
            }
            Some("group") => "List two or more object names. They turn around the first object.",
            Some("wait") => "Hold this pose. The number is how many milliseconds to wait.",
            Some("at") => {
                "Set a pose at a time measured from the start. Set ms for the time, then add the settings you want to change."
            }
            Some("after") if self.current == 0 => {
                "The example moves right. Replace x=0.2 with y=-0.2 to move up."
            }
            Some("after") => {
                "Use ms for time since the previous key. Add scale, turn, x, y or curve in any order."
            }
            Some("position") => {
                "Drag a shape while paused or edit x and y to set its position at ms."
            }
            Some("let") => "Name a number or calculation. Later instructions can use that name.",
            Some("repeat") => "Start a block. The number or variable sets the number of copies.",
            Some("end") => "End the repeated instructions here.",
            Some("loop") => "Choose how playback behaves when it reaches the end.",
            Some("hide" | "show") => {
                "Set visibility. Write the object name followed by the time in milliseconds."
            }
            Some("text") => "Write the label name, the time and your own replacement words.",
            Some("timer") => {
                "Write the label name, start and end times, then the two clock readings in seconds."
            }
            Some("cue") => "Give this moment a name. You can jump to it during playback.",
            Some("locator") => "Set the time, then turn the overview on or off.",
            Some("caption") => {
                "Give a time and the words to display. Leave the words blank to clear the caption."
            }
            Some("color") => {
                "Pick an object, give a time and enter six digits for red, green and blue in hexadecimal."
            }
            Some("next") => {
                "Link to the name of your second frame. Run the script to see the transition."
            }
            Some("#") => "Comments help you read a script. Playback ignores them.",
            _ => self.lessons[self.current].task,
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Guide   {} / {}  ", i + 1, lines.len()))
                    .strong()
                    .color(tint),
            );
            ui.label(RichText::new(line).monospace().size(16.).strong());
        });
        ui.label(RichText::new(correction.unwrap_or(help)).size(15.));
    }
}

fn primary(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
            .fill(ACCENT)
            .corner_radius(7.)
            .min_size(vec2(118., 36.)),
    )
}

/// Read the same instruction table that ships with the authoring guide.
fn reference() -> impl Iterator<Item = (String, &'static str)> {
    include_str!("../../../ANIMATION.md")
        .lines()
        .skip_while(|line| *line != "| Instruction | Meaning |")
        .skip(2)
        .take_while(|line| line.starts_with("| "))
        .filter_map(|line| line.trim_matches('|').split_once(" | "))
        .map(|(op, detail)| (op.trim().replace('`', ""), detail.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lessons_and_reference_cover_the_same_language() -> Result<(), String> {
        let table = reference().map(|(op, _)| op).collect::<Vec<_>>().join(" ");
        let lessons = e6_editor::tutorial::lessons()?;
        for keyword in [
            "frame", "camera", "object", "group", "position", "at", "after", "wait", "let",
            "repeat", "end", "loop", "next", "show", "hide", "text", "color", "timer", "caption",
            "cue", "locator",
        ] {
            assert!(
                table.split_whitespace().any(|w| w == keyword),
                "{keyword} missing from reference"
            );
            assert!(
                lessons.iter().any(|l| l
                    .example
                    .lines()
                    .chain(l.edit.lines())
                    .any(|line| line.split_whitespace().next() == Some(keyword))),
                "{keyword} missing from lessons"
            );
        }
        Ok(())
    }
}
