//! A practice desk over the canvas. The stage stays in view while the lesson scrolls.
use super::{
    HudCommand,
    chrome::{ACCENT, glyph},
    icons::Icon,
    timeline::code_layout,
};
use e6_editor::{animation::Timeline, tutorial::Lesson};
use egui::{Align, Color32, Key, Layout, Rect, RichText, Ui, UiBuilder, vec2};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LessonAction {
    Read,
    Open,
    Close,
    /// Lesson numbers start at one.
    Select {
        lesson: usize,
    },
    Run {
        source: String,
    },
    Reset,
    Answer,
    Play,
    Pause,
    Replay,
    Seek {
        time_ms: u32,
    },
    Follow,
}

pub(super) fn launch(ui: &mut Ui, cmd: &mut HudCommand) {
    if glyph(ui, Icon::Book, "Interactive animation tutorial", false, 32.).clicked() {
        *cmd = HudCommand::Tutorial;
    }
}

pub struct LessonView<'a> {
    pub lessons: &'a [Lesson],
    pub current: usize,
    pub completed: &'a [bool],
    pub draft: &'a mut String,
    pub last_run: &'a str,
    pub feedback: Option<&'a Result<bool, String>>,
    pub clip: &'a Timeline,
    pub ms: u32,
    pub playing: bool,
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
    pub fn show(self, ui: &mut Ui) -> (Rect, Option<LessonAction>) {
        use LessonAction::*;
        let bounds = ui.available_rect_before_wrap();
        let narrow = bounds.width() < 820.;
        let mut action = None;
        let popup = egui::Popup::is_any_open(ui.ctx());
        let editor_id = ui.scope_id().with(("lesson source", self.current));
        let typing = ui.memory(|m| m.has_focus(editor_id));
        let key =
            |key| ui.input(|i| i.key_pressed(key) && i.modifiers.is_none()) && !typing && !popup;
        let back = key(Key::ArrowLeft);
        let forward = key(Key::ArrowRight);
        let play = key(Key::Space);
        let escape = key(Key::Escape);
        let run = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Enter));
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
            if !narrow {
                let r = ui.allocate_space(vec2(34., 34.)).1;
                super::icons::paint(ui.painter(), r, Icon::Book, tint);
                ui.label(RichText::new("Animation tutorial").size(17.).strong());
                ui.add_space(16.);
            }
            let w = (ui.available_width() - 134.).clamp(90., 280.);
            ui.spacing_mut().interact_size.y = 34.;
            egui::ComboBox::from_id_salt("course contents")
                .width(w)
                .truncate()
                .selected_text(if bounds.width() < 510. {
                    format!("Lesson {} of {}", self.current + 1, self.lessons.len())
                } else {
                    format!(
                        "{:02} / {}   {}",
                        self.current + 1,
                        self.lessons.len(),
                        self.lessons[self.current].section
                    )
                })
                .height((bounds.height() - 90.).clamp(140., 660.))
                .show_ui(ui, |ui| {
                    ui.set_min_width(239.);
                    let mut group = "";
                    for (n, item) in self.lessons.iter().enumerate() {
                        if item.section != group {
                            group = item.section;
                            ui.add_space(5.);
                            ui.label(RichText::new(group).strong().color(tint));
                        }
                        let mark = if self.completed[n] {
                            "✓".to_owned()
                        } else {
                            format!("{:02}", n + 1)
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
                let done = self.completed.iter().filter(|v| **v).count();
                ui.weak(format!("  {done} of {} solved", self.lessons.len()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if glyph(ui, Icon::Close, "Return to board   Esc", false, 36.).clicked() || escape {
                    action = Some(Close);
                }
                let last = self.current + 1 == self.lessons.len();
                if glyph(
                    ui,
                    if last { Icon::Home } else { Icon::Next },
                    if last {
                        "Finish tutorial"
                    } else {
                        "Next lesson   →"
                    },
                    true,
                    36.,
                )
                .clicked()
                    || (forward && !last)
                {
                    action = Some(if last {
                        Close
                    } else {
                        Select {
                            lesson: self.current + 2,
                        }
                    });
                }
                if (ui
                    .add_enabled_ui(self.current > 0, |ui| {
                        glyph(ui, Icon::Back, "Previous lesson   ←", false, 36.)
                    })
                    .inner
                    .clicked()
                    || back)
                    && self.current > 0
                {
                    action = Some(Select {
                        lesson: self.current,
                    });
                }
            });
        });
        let mut panel = bounds;
        panel.min.y = header.bottom();
        let mut stage = panel;
        if narrow {
            stage.set_height((bounds.width() * 0.5625 + 54.).min(panel.height() * 0.47));
            panel.min.y = stage.bottom();
        } else {
            panel.min.x = panel.right() - (bounds.width() * 0.36).clamp(380., 530.);
            stage.max.x = panel.left();
        }
        ui.painter().rect_filled(stage, 0., desk);
        let pad = if narrow { 8. } else { 24. };
        let mut area = stage.shrink2(vec2(pad, 0.));
        area.max.y -= 54.;
        let tracks = self.clip.tracks.len().min(3);
        let lanes = !narrow && area.height() > 360.;
        if lanes {
            area.max.y -= tracks as f32 * 36. + 16.;
        }
        let w = area.width().min(area.height() * 16. / 9.).max(1.);
        let screen = Rect::from_center_size(area.center(), vec2(w, w * 9. / 16.));
        let control = Rect::from_min_size(screen.left_bottom() + vec2(0., 6.), vec2(w, 42.));
        let controls = &mut region(ui, "play lesson", control);
        let clicked = ui
            .interact(
                screen,
                ui.scope_id().with("stage toggle"),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked();
        controls.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            let duration = self.clip.duration();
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
            if self.clip.next.is_some()
                && glyph(ui, Icon::Next, "Go to linked scene", false, 30.).clicked()
            {
                action = Some(Follow);
            }
            if self.clip.cues().next().is_some() {
                let menu = glyph(ui, Icon::Pin, "Jump to cue", false, 30.);
                egui::Popup::menu(&menu).show(|ui| {
                    for (t, label) in self.clip.cues() {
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
            for (index, track) in self.clip.tracks.iter().take(tracks).enumerate() {
                let row = Rect::from_min_size(
                    control.left_bottom() + vec2(0., 6. + 36. * index as f32),
                    vec2(w, 34.),
                );
                let lane = &mut region(ui, &format!("track {index}"), row);
                lane.horizontal_centered(|ui| {
                    let name = match track.object {
                        None if !self.clip.events.is_empty() && track.keys.len() == 1 => "Events",
                        None => "Camera",
                        Some(_) if !track.members.is_empty() => "Group",
                        Some(id) => match id.raw() {
                            2 => "Sun",
                            3 => "Moon",
                            4 => "Title",
                            5 => "Clock",
                            _ => "Object",
                        },
                    };
                    ui.add_sized(
                        vec2(64., 24.),
                        egui::Label::new(RichText::new(name).strong()),
                    );
                    let key = track.sample(self.ms);
                    let readout = if name == "Events" {
                        format!("{} events", self.clip.events.len())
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
                    let (r, hit) = ui.allocate_exact_size(vec2(width, 28.), egui::Sense::click());
                    let d = self.clip.duration().max(1);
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
                        .chain(self.clip.events.iter().filter(|_| index == 0).map(|e| e.0))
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
        if let Some(caption) = self.clip.caption(self.ms) {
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
        let narrow = ui.ctx().content_rect().width() < 820.;
        let tint = if ui.visuals().dark_mode {
            Color32::from_rgb(172, 159, 255)
        } else {
            ACCENT
        };
        let mut action = None;
        use LessonAction::*;
        let lesson = &self.lessons[self.current];
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 7.;
        ui.label(
            RichText::new(lesson.title)
                .strong()
                .size(if narrow { 21. } else { 26. }),
        );
        ui.label(RichText::new(lesson.intro).size(15.));
        ui.add_space(3.);
        ui.label(RichText::new("TRY IT").monospace().strong().color(tint));
        ui.label(RichText::new(lesson.task).size(15.));
        ui.horizontal(|ui| {
            let start = glyph(
                ui,
                Icon::Play,
                "Run and check   Ctrl/Cmd + Enter",
                true,
                34.,
            );
            let check = ui
                .add(
                    egui::Label::new(RichText::new("Run & check").strong())
                        .sense(egui::Sense::click()),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if start.clicked() || check.clicked() || run {
                action = Some(Run {
                    source: self.draft.clone(),
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if glyph(ui, Icon::Undo, "Restore example", false, 32.).clicked() {
                    action = Some(Reset);
                }
                if glyph(ui, Icon::Bulb, "Load answer into editor", false, 32.).clicked() {
                    action = Some(Answer);
                }
            });
        });
        let ink = Color32::from_rgb(35, 37, 58);
        let width = ui.available_width();
        egui::Frame::new()
            .fill(ink)
            .corner_radius(9.)
            .show(ui, |ui| {
                ui.set_width(width);
                egui::ScrollArea::horizontal()
                    .id_salt(("code", self.current))
                    .show(ui, |ui| {
                        let rows = ((room - 410.) / 18.).clamp(4., 12.) as usize;
                        if ui
                            .add(
                                egui::TextEdit::multiline(self.draft)
                                    .id(editor_id)
                                    .code_editor()
                                    .font(egui::FontId::monospace(15.))
                                    .desired_rows(rows)
                                    .desired_width(width - 26.)
                                    .margin(12)
                                    .background_color(ink)
                                    .text_color(Color32::WHITE)
                                    .layouter(&mut code_layout)
                                    .char_limit(32768),
                            )
                            .changed()
                        {
                            action = Some(Pause);
                        }
                    });
            });
        if let Some(Err(message)) = self.feedback {
            ui.colored_label(ui.visuals().error_fg_color, message);
        } else if self.draft != self.last_run {
            ui.label("Changes ready. Run to update the canvas.");
        } else if let Some(Ok(solved)) = self.feedback {
            if *solved {
                ui.label(RichText::new("✓ Exercise solved").strong().color(tint));
            } else {
                ui.label("Valid animation. The timeline differs from the target. Check the edit above or load the answer.");
            }
        } else {
            ui.weak("Edit the script above. The bulb loads the answer.");
        }
        if self.reduced {
            ui.label("Reduced motion is on. Drag the slider to explore.");
        }
        ui.separator();
        ui.weak("1  Stage     2  Sun     3  Moon     4  Title     5  Clock     6  Daybreak");
        ui.weak("Practice is private. Changes last until reload.");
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
            "frame", "camera", "object", "group", "at", "after", "wait", "let", "repeat", "end",
            "loop", "next", "show", "hide", "text", "color", "timer", "caption", "cue", "locator",
        ] {
            assert!(
                table.split_whitespace().any(|w| w == keyword),
                "{keyword} missing from reference"
            );
            assert!(
                lessons.iter().any(|l| l
                    .answer
                    .lines()
                    .any(|line| line.split_whitespace().next() == Some(keyword))),
                "{keyword} missing from lessons"
            );
        }
        Ok(())
    }
}
