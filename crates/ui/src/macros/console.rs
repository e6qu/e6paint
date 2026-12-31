//! An editor-local transcript. The application owns evaluation and board bindings.
use super::Action;
use crate::{chrome::glyph, icons::Icon};
use egui::{Color32, Context, Key, RichText, TextEdit};
use std::collections::VecDeque;

const EXAMPLE: &str =
    "let dot = ellipse(260, 200, 96, 96, \"#6256de\")\ndot.move(80, 20).label(\"Hello\")";
#[derive(Default)]
pub struct Console {
    pub open: bool,
    pub window: crate::floating::Floating,
    pub tabs: crate::Tabs,
    sessions: std::collections::BTreeMap<u64, Transcript>,
}

#[derive(Default)]
struct Transcript {
    input: String,
    history: VecDeque<(String, Result<String, String>)>,
    cursor: Option<usize>,
    draft: String,
    focus: bool,
}

impl Console {
    pub(crate) fn button(&mut self, ui: &mut egui::Ui, size: f32) -> bool {
        if glyph(
            ui,
            Icon::Console,
            if self.window.minimized {
                "Restore scene REPL"
            } else {
                "Scene REPL · Run scene code"
            },
            self.open || self.window.minimized,
            size,
        )
        .clicked()
        {
            self.toggle();
            return true;
        }
        false
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.window.minimized = false;
        self.active().focus = self.open;
    }
    pub fn minimize(&mut self) {
        self.open = false;
        self.window.minimized = true;
    }
    fn active(&mut self) -> &mut Transcript {
        self.sessions.entry(self.tabs.active()).or_default()
    }
    pub fn clear(&mut self) {
        self.sessions.remove(&self.tabs.active());
        self.active().focus = true;
    }
    pub fn complete(&mut self, origin: u64, source: String, result: Result<String, String>) {
        if self.tabs.contains(origin) {
            self.sessions
                .entry(origin)
                .or_default()
                .complete(source, result);
        }
    }
    pub fn show(&mut self, ctx: &Context, action: &mut Option<Action>) {
        if !self.open {
            return;
        }
        let size = ctx.content_rect().size();
        let initial = egui::Rect::from_min_size(
            egui::pos2((size.x - 510.).max(10.), (size.y - 490.).max(12.)),
            egui::vec2(490., 400.),
        );
        let result = self
            .window
            .window(ctx, "Scene console", initial)
            .show(ctx, |ui| {
                ui.set_min_size(ui.available_size());
                self.window.header(ui, "Scene REPL", &mut self.open);
                let id = self.tabs.active();
                let width = ui.available_width();
                ui.horizontal(|ui| self.tabs.strip(ui, width, None));
                self.sessions.retain(|id, _| self.tabs.contains(*id));
                if id != self.tabs.active() {
                    self.active().focus = true;
                }
                let height = ui.available_height();
                ui.push_id(self.tabs.active(), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("console body")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.active().body(ui, action, height));
                });
            });
        self.window.capture(result);
    }
}

impl Transcript {
    fn complete(&mut self, source: String, result: Result<String, String>) {
        if result.is_ok() {
            self.input.clear()
        }
        self.history.push_back((source, result));
        if self.history.len() > 60 {
            self.history.pop_front();
        }
        self.cursor = None;
        self.focus = true;
    }
    fn recall(&mut self, prev: bool) {
        if self.history.is_empty() {
            return;
        }
        let n = self.history.len();
        if self.cursor.is_none() {
            self.draft.clone_from(&self.input)
        }
        let pos = self.cursor.unwrap_or(n);
        let next = if prev {
            pos.saturating_sub(1)
        } else {
            (pos + 1).min(n)
        };
        self.cursor = (next < n).then_some(next);
        self.input
            .clone_from(self.history.get(next).map_or(&self.draft, |item| &item.0));
        self.focus = true;
    }
    fn body(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>, available: f32) {
        let width = ui.available_width();
        let height = (available - 138.).max(62.);
        let ink = Color32::from_rgb(201, 238, 238);
        egui::Frame::new()
            .fill(Color32::from_rgb(31, 34, 52))
            .corner_radius(8.)
            .inner_margin(10.)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("scene output")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.history.is_empty() {
                            ui.label(
                                RichText::new("Create a shape, then change it by name.").color(ink),
                            );
                            ui.label(RichText::new(EXAMPLE).monospace().color(Color32::WHITE));
                            ui.label(
                                RichText::new("Use the code icon below to load the example.")
                                    .color(ink),
                            );
                        }
                        for (code, reply) in &self.history {
                            ui.label(
                                RichText::new(format!("› {code}"))
                                    .monospace()
                                    .color(Color32::WHITE),
                            );
                            let (value, color) = match reply {
                                Ok(s) => (s, ink),
                                Err(s) => (s, Color32::from_rgb(255, 169, 143)),
                            };
                            ui.label(RichText::new(value).monospace().color(color));
                        }
                        ui.visuals_mut().override_text_color = Some(ink);
                        ui.collapsing("Scene commands", |ui| {
                    ui.label("Use board coordinates and degrees. Colors are #RRGGBB or #AARRGGBB.");
                    for s in [
                        "undo()",
                        "redo()",
                        "print(board().title)",
                        "print(workspace().canvas.active)",
                        "let a = selected()",
                        "a.move(20, 0).rotate(15)",
                        "a.resize(140, 80).fill(\"#fdab41\")",
                        "print(a.width)",
                        "repeat(4) { rect(120 + i * 70, 200, 50, 50) }",
                        "select(1, 2, 3); align(\"EqualGapsH\")",
                    ] {
                        ui.monospace(s);
                    }
                });
                    });
            });
        let id = ui.make_persistent_id("scene input");
        let focused = ui.memory(|m| m.has_focus(id));
        let key = |key| focused && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        let mut run = key(Key::Enter);
        if !self.input.contains('\n') && key(Key::ArrowUp) {
            self.recall(true)
        }
        if !self.input.contains('\n') && key(Key::ArrowDown) {
            self.recall(false)
        }
        let response = egui::ScrollArea::vertical()
            .id_salt("input scroll")
            .max_height(68.)
            .min_scrolled_height(48.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.input)
                        .id(id)
                        .code_editor()
                        .layouter(&mut crate::syntax::editor)
                        .desired_rows(3)
                        .desired_width(width)
                        .char_limit(65536)
                        .hint_text("Type scene code · Shift + Enter for a new line"),
                )
            })
            .inner;
        if self.focus {
            response.request_focus();
            self.focus = false
        }
        ui.horizontal(|ui| {
            run |= glyph(ui, Icon::Play, "Run scene code (Enter)", false, 32.).clicked();
            if glyph(ui, Icon::Up, "Previous input", false, 30.).clicked() {
                self.recall(true)
            }
            if glyph(ui, Icon::Down, "Next input", false, 30.).clicked() {
                self.recall(false)
            }
            if glyph(ui, Icon::Code, "Load example", false, 30.).clicked() {
                self.input = EXAMPLE.into();
                self.focus = true;
            }
            if glyph(ui, Icon::Trash, "Clear console and variables", false, 30.).clicked() {
                *action = Some(Action::ClearConsole);
            }
            if glyph(ui, Icon::Duplicate, "Copy input", false, 30.).clicked()
                && !self.input.is_empty()
            {
                ui.ctx().copy_text(self.input.clone());
            }
        });
        if run && !self.input.trim().is_empty() {
            *action = Some(Action::Eval(self.input.clone()));
        }
    }
}
