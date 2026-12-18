//! Rehearse the source of the active slide alongside its sampled preview.
use super::{chrome::surface, gallery::paint_stage, timeline::script_editor};
use e6_editor::animation::Timeline;
use e6_scene::{Aabb, Element};
use egui::{Color32, Context, Ui, vec2};

#[derive(Clone)]
pub struct PlaybackCode {
    pub draft: String,
    pub error: Option<String>,
}

pub struct PlaybackCodeView<'a> {
    pub source: &'a str,
    pub clip: &'a Timeline,
    pub ms: u32,
    pub duration: u32,
    pub bounds: Aabb,
    pub elements: &'a [Element],
}

#[derive(Default)]
pub struct PlaybackCodeAction {
    pub close: bool,
    pub run: bool,
    pub seek: Option<u32>,
}

impl PlaybackCode {
    pub fn new(source: &str) -> Self {
        Self {
            draft: source.to_owned(),
            error: None,
        }
    }

    pub fn show(&mut self, ctx: &Context, view: PlaybackCodeView<'_>) -> PlaybackCodeAction {
        let size = ctx.content_rect().size();
        let width = (size.x - 42.).clamp(230., 940.);
        let split = width >= 585.;
        let mut action = PlaybackCodeAction::default();
        let modal = egui::Modal::new(egui::Id::unique("presentation slide code"))
            .frame(surface(ctx, 14))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.heading(if view.clip.has_shaders() {
                        "Shader code"
                    } else {
                        "Slide code"
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        action.close = ui.button("Done").clicked();
                    });
                });
                ui.label(if view.clip.has_shaders() {
                    "Change a formula between shader and end, then run the code. \
                     Edits apply to this playback session."
                } else {
                    "Run your edits on the slide. Edits apply to this playback session."
                });
                ui.separator();
                let preview_width = if split {
                    (width * 0.39).min(350.)
                } else {
                    width
                };
                let code_width = if split {
                    width - preview_width - 12.
                } else {
                    width
                };
                let preview_height = (preview_width * 0.5625).min(size.y * 0.29);
                let mut preview = |ui: &mut Ui| {
                    ui.set_width(preview_width);
                    let mut time = view.ms;
                    ui.horizontal(|ui| {
                        ui.strong("Slide preview");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.monospace(format!("{:.2} s", time as f32 / 1000.));
                        });
                    });
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(preview_width, preview_height),
                        egui::Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(rect, 5., ui.visuals().extreme_bg_color);
                    paint_stage(
                        ui,
                        ui.scope_id(),
                        rect,
                        view.bounds,
                        view.elements,
                        Some((view.clip, time)),
                    );
                    ui.spacing_mut().slider_width = preview_width - 4.;
                    if ui
                        .add(
                            egui::Slider::new(&mut time, 0..=view.duration)
                                .show_value(false)
                                .trailing_fill(true),
                        )
                        .changed()
                    {
                        action.seek = Some(time);
                    }
                };
                let body_margin = if split { 170. } else { preview_height + 247. };
                let code_height = (size.y - body_margin).clamp(68., 540.);
                let rows = ((code_height - 24.) / 17.).floor() as usize;
                let mut editor = |ui: &mut Ui| {
                    ui.set_width(code_width);
                    let changed = egui::ScrollArea::vertical()
                        .id_salt("playback source")
                        .max_height(code_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            script_editor(
                                ui,
                                &mut self.draft,
                                view.elements,
                                None,
                                code_width - 12.,
                                rows,
                            )
                            .changed()
                        })
                        .inner;
                    if changed {
                        self.error = None;
                    }
                };
                if split {
                    ui.spacing_mut().item_spacing.x = 12.;
                    ui.horizontal_top(|ui| {
                        ui.vertical(&mut editor);
                        ui.vertical(&mut preview);
                    });
                } else {
                    ui.vertical(&mut preview);
                    editor(ui);
                }
                ui.horizontal_wrapped(|ui| {
                    let run = egui::Button::new(
                        egui::RichText::new("Run code")
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .min_size(vec2(102., 32.))
                    .fill(super::ACCENT);
                    action.run = ui.add(run).clicked();
                    if let Some(message) = &self.error {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    } else if self.draft != view.source {
                        ui.weak("Draft changes");
                    } else {
                        ui.weak("Source in use");
                    }
                });
            });
        action.close |= modal.should_close();
        action
    }
}
