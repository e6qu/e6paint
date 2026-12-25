//! An editable transcript of the same commands consumed by automation clients.
mod console;
use super::chrome::{ACCENT, bar, surface};
use egui::{Align2, Button, Color32, Context, RichText, TextEdit, vec2};
use std::collections::BTreeMap;

pub enum Action {
    Eval(String),
    ClearConsole,
    Preview,
    EditAnimation,
    Open,
    Record,
    Stop,
    Check,
    Run,
    Save,
}

#[derive(Default)]
pub struct Editor {
    pub console: console::Console,
    pub animation: String,
    pub recording: bool,
    pub open: bool,
    pub steps: usize,
    pub source: String,
    pub name: String,
    pub saved: BTreeMap<String, String>,
    pub feedback: Option<Result<String, String>>,
    pub action: Option<Action>,
    replace: bool,
}

impl Editor {
    pub(super) fn show(&mut self, ctx: &Context, read_only: bool) {
        if read_only {
            return;
        }
        let size = ctx.content_rect().size();
        let narrow = size.x < 600.;
        if !narrow || self.recording {
            let at = if narrow {
                vec2(12., -66.)
            } else {
                vec2(110., -12.)
            };
            bar(ctx, "macro controls", Align2::LEFT_BOTTOM, at, |ui| {
                let label = if self.recording {
                    format!("Stop · {}", self.steps)
                } else {
                    "Macros".into()
                };
                if super::chrome::glyph(
                    ui,
                    super::icons::Icon::Macro(self.recording),
                    &label,
                    self.recording,
                    36.,
                )
                .on_hover_text("Record board actions and edit the generated code")
                .clicked()
                {
                    self.action = Some(if self.recording {
                        Action::Stop
                    } else {
                        Action::Open
                    });
                }
            });
        }
        if !narrow && size.y >= 470. {
            bar(
                ctx,
                "scene console button",
                Align2::LEFT_BOTTOM,
                vec2(160., -12.),
                |ui| {
                    if super::chrome::glyph(
                        ui,
                        super::icons::Icon::Console,
                        if self.console.window.minimized {
                            "Restore console"
                        } else {
                            "Scene console"
                        },
                        self.console.open || self.console.window.minimized,
                        36.,
                    )
                    .clicked()
                    {
                        self.console.toggle();
                    }
                },
            );
        }
        if !self.open {
            self.console.show(ctx, &mut self.action);
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("macro editor"))
            .frame(surface(ctx, 16))
            .show(ctx, |ui| self.contents(ui, size));
        if modal.should_close() {
            self.open = false;
        }
        if !self.open {
            self.replace = false;
        }
    }

    fn contents(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        ui.set_width((size.x - 56.).clamp(236., 740.));
        ui.horizontal(|ui| {
            ui.heading("Board macros");
            if super::chrome::glyph(ui, super::icons::Icon::Console, "Scene console", false, 24.)
                .clicked()
            {
                self.open = false;
                if !self.console.open {
                    self.console.toggle();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.open = false;
                }
            });
        });
        egui::ScrollArea::vertical()
            .max_height((size.y - 115.).max(105.))
            .show(ui, |ui| self.edit_fields(ui, size));
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    Button::new(RichText::new("Run macro").strong().color(Color32::WHITE))
                        .fill(ACCENT)
                        .min_size(vec2(100., 34.)),
                )
                .clicked()
            {
                self.action = Some(Action::Run);
            }
            if ui.button("Check code").clicked() {
                self.action = Some(Action::Check);
            }
            if !self.animation.is_empty() {
                if super::chrome::glyph(
                    ui,
                    super::icons::Icon::Play,
                    "Preview recorded animation",
                    false,
                    32.,
                )
                .clicked()
                {
                    self.action = Some(Action::Preview);
                }
                if super::chrome::glyph(
                    ui,
                    super::icons::Icon::Motion,
                    "Edit recorded animation",
                    false,
                    32.,
                )
                .clicked()
                {
                    self.action = Some(Action::EditAnimation);
                }
                if super::chrome::glyph(
                    ui,
                    super::icons::Icon::Duplicate,
                    "Copy animation code",
                    false,
                    32.,
                )
                .clicked()
                {
                    ui.ctx().copy_text(self.animation.clone());
                }
            }
        });
    }

    fn edit_fields(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        ui.label("Record edits, or enter scene code. Check it on a copy before running it.");
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui|{
                    let record = if self.replace { "Replace draft and record" } else { "Record" };
                    if ui.add(Button::new(RichText::new(record).strong().color(Color32::WHITE)).fill(ACCENT).min_size(vec2(86.,34.))).clicked(){
                        if self.source.is_empty() || self.replace {
                            self.action = Some(Action::Record);
                            self.replace = false;
                        } else { self.replace = true; }
                    }
                    if self.replace && ui.button("Cancel").clicked(){self.replace=false;}
                    if self.source.is_empty() && ui.button("Try an example").clicked() {
                        self.source = concat!(
                            r#"{"op":"create","kind":"Ellipse","bounds":{"min":{"x":80,"y":80},"max":{"x":230,"y":230}}}"#, "\n",
                            r#"{"op":"move","dx":60,"dy":40}"#, "\n",
                            r#"{"op":"toolbar","command":{"Rotate":0.4}}"#, "\n"
                        ).into();
                    }
                    if !self.saved.is_empty(){
                        egui::ComboBox::from_id_salt("saved macros").selected_text("Saved macros").show_ui(ui,|ui|{
                            for (name,code) in &self.saved {
                                if ui.button(name).clicked() {
                                    self.name.clone_from(name);
                                    self.source.clone_from(code);
                                    self.feedback = None;
                                    ui.close();
                                }
                            }
                        });
                    }
                });
        ui.add_space(6.);
        let height = (size.y - 380.).clamp(130., 310.);
        egui::Frame::new()
            .inner_margin(10.)
            .corner_radius(8.)
            .fill(Color32::from_rgb(35, 37, 58))
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("macro source")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if ui
                            .add(
                                TextEdit::multiline(&mut self.source)
                                    .code_editor()
                                    .text_color(Color32::from_rgb(200, 245, 237))
                                    .frame(egui::Frame::NONE)
                                    .hint_text("Record actions or paste commands here")
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(9),
                            )
                            .changed()
                        {
                            self.feedback = None;
                        }
                    });
            });
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.name)
                    .hint_text("Macro name")
                    .desired_width(152.),
            );
            let save = if self.saved.contains_key(self.name.trim()) {
                "Update local copy"
            } else {
                "Save locally"
            };
            if ui
                .add_enabled(
                    !self.source.trim().is_empty() && !self.name.trim().is_empty(),
                    Button::new(save),
                )
                .clicked()
            {
                self.action = Some(Action::Save);
            }
            if ui.button("Copy code").clicked() {
                ui.ctx().copy_text(self.source.clone());
            }
        });
        ui.collapsing("How to edit commands", |ui| {
                    ui.monospace("let box = rect(200, 200, 100, 64); box.rotate(30)");
                    ui.label("Use one JSON object per line. Start a comment with #. Change coordinates in board units. Keep bind lists to reconnect later commands to newly created objects.");
                    ui.monospace(r#"{"op":"move","dx":40,"dy":0}"#);
                    ui.monospace(r#"{"op":"create_animation","name":"Bounce"}"#);
                    ui.label("Check runs on a private copy. Run applies edits to the current board. Undo follows the original steps.");
                });
        if let Some(result) = &self.feedback {
            match result {
                Ok(message) => ui.label(message),
                Err(message) => ui.colored_label(ui.visuals().error_fg_color, message),
            };
        }
    }
}
