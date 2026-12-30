//! The preview samples the same timeline that gets inserted into the board.
use crate::{
    WorkAction,
    chrome::{glyph, surface},
    icons::Icon,
};
use e6_editor::{
    animation::{Timeline, compile, mandelbrot},
    botany::{Recipe, SPECIES},
};
use egui::{Context, Ui, vec2};

struct Preview {
    recipe: Option<Recipe>,
    stage: Result<(Timeline, Vec<e6_scene::Element>), String>,
}

pub(super) struct Studio {
    preview: Option<Preview>,
    recipe: Recipe,
    fractal: bool,
    playing: bool,
    ms: f32,
}

impl Studio {
    pub fn new(fractal: bool, reduced: bool) -> Self {
        Self {
            preview: None,
            recipe: SPECIES[10].recipe(),
            fractal,
            playing: !reduced,
            ms: if fractal { 0. } else { 10400. },
        }
    }

    pub fn show(&mut self, ctx: &Context, insert: &mut Option<WorkAction>) -> bool {
        let size = ctx.content_rect().size();
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("nature scenes"))
            .frame(surface(ctx, 14))
            .show(ctx, |ui| {
                let width = (size.x - 52.).clamp(230., 908.);
                ui.set_width(width);
                ui.horizontal(|ui| {
                    if glyph(
                        ui,
                        Icon::Leaves,
                        "Plant growth and wind",
                        !self.fractal,
                        32.,
                    )
                    .clicked()
                    {
                        self.fractal = false;
                        self.ms = 10500.;
                    }
                    if glyph(ui, Icon::Infinity, "Mandelbrot zoom", self.fractal, 32.).clicked() {
                        self.fractal = true;
                        self.ms = 0.;
                    }
                    ui.heading(if self.fractal {
                        "Mandelbrot"
                    } else {
                        "Plant studio"
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = glyph(ui, Icon::Close, "Close preview", false, 30.).clicked();
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height((size.y - 150.).max(122.))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        if width >= 680. {
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(width - 336.);
                                    self.preview(ui);
                                });
                                ui.add_space(8.);
                                ui.vertical(|ui| {
                                    ui.set_width(300.);
                                    self.controls(ui);
                                });
                            });
                        } else {
                            self.preview(ui);
                            self.controls(ui);
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    let ok = self.preview.as_ref().is_some_and(|p| {
                        p.stage.is_ok() && p.recipe.as_ref() == self.current_recipe()
                    });
                    if ui
                        .add_enabled_ui(ok, |ui| {
                            glyph(ui, Icon::Plus, "Insert editable scene", true, 34.)
                        })
                        .inner
                        .clicked()
                    {
                        *insert = Some(if self.fractal {
                            WorkAction::Mandelbrot
                        } else {
                            WorkAction::Plant(self.recipe.clone())
                        });
                        close = true;
                    }
                    ui.label("Insert as a new scene");
                });
            });
        close || modal.should_close()
    }

    fn current_recipe(&self) -> Option<&Recipe> {
        (!self.fractal).then_some(&self.recipe)
    }

    fn preview(&mut self, ui: &mut Ui) {
        if self
            .preview
            .as_ref()
            .is_some_and(|p| p.recipe.as_ref() != self.current_recipe())
        {
            self.preview = None;
        }
        let preview = self.preview.get_or_insert_with(|| {
            let recipe = (!self.fractal).then(|| self.recipe.clone());
            let built = match &recipe {
                None => Ok(mandelbrot::scene()),
                Some(r) => r.build(),
            };
            let stage = built.and_then(|board| {
                let frame = board.first().ok_or("Missing preview frame")?;
                Ok((compile(&frame.script)?, board))
            });
            Preview { recipe, stage }
        });
        let (clip, board) = match &preview.stage {
            Ok(data) => data,
            Err(error) => {
                ui.colored_label(ui.visuals().error_fg_color, error);
                return;
            }
        };
        let duration = clip.duration() as f32;
        if self.playing {
            self.ms = (self.ms + ui.input(|i| i.stable_dt.min(0.1)) * 1000.) % duration;
            ui.ctx()
                .request_repaint_after(web_time::Duration::from_millis(32));
        }
        let w = ui.available_width();
        let (rect, _) =
            ui.allocate_exact_size(vec2(w, (w * 0.815).min(454.)), egui::Sense::hover());
        crate::gallery::paint_stage(
            ui,
            ui.scope_id().with("specimen"),
            rect,
            board[0].bounds,
            &board[1..],
            Some((clip, self.ms as u32)),
        );
        ui.horizontal(|ui| {
            let (icon, label) = if self.playing {
                (Icon::Pause, "Pause preview")
            } else {
                (Icon::Play, "Play preview")
            };
            if glyph(ui, icon, label, false, 30.).clicked() {
                self.playing = !self.playing;
            }
            ui.spacing_mut().slider_width = (w - 108.).max(96.);
            if ui
                .add(egui::Slider::new(&mut self.ms, 0.0..=duration).show_value(false))
                .changed()
            {
                self.playing = false;
            }
            ui.monospace(format!("{:.1} s", self.ms / 1000.));
        });
        if !self.fractal {
            ui.weak(format!(
                "{} · {} vector parts",
                self.recipe.species,
                board.len() - 2
            ));
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        if self.fractal {
            ui.heading("Seahorse Valley");
            ui.label("Follow the boundary at 16,384×. Each pass dissolves into a wider view to keep moving inward.");
            ui.separator();
            ui.label("Each pixel starts at zero and repeats z² + c. The color follows how quickly the orbit escapes.");
            ui.add_space(8.);
            ui.monospace(mandelbrot::SOURCE);
            ui.label("Insert the scene and open its script to edit the orbit, depth, palette or zoom timing.");
            return;
        }
        egui::ComboBox::from_id_salt("species")
            .width(ui.available_width() - 12.)
            .selected_text(&self.recipe.species)
            .show_ui(ui, |ui| {
                for p in SPECIES {
                    if ui
                        .selectable_label(p.name == self.recipe.species, p.name)
                        .clicked()
                    {
                        self.recipe = p.recipe();
                        self.ms = 10400.;
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.recipe.growth, true, "Growth");
            ui.selectable_value(&mut self.recipe.growth, false, "Wind loop");
            if glyph(ui, Icon::Undo, "Restore species rules", false, 26.).clicked()
                && let Some(p) = SPECIES.iter().find(|p| p.name == self.recipe.species)
            {
                self.recipe = p.recipe();
            }
        });
        ui.add(egui::Slider::new(&mut self.recipe.generations, 1..=8).text("Generations"));
        ui.add(
            egui::Slider::new(&mut self.recipe.angle, 1.0..=115.)
                .suffix("°")
                .text("Branch angle"),
        );
        ui.add(egui::Slider::new(&mut self.recipe.wind, 0.0..=1.).text("Wind"));
        ui.separator();
        ui.strong("L-system rules");
        ui.add(
            egui::TextEdit::multiline(&mut self.recipe.rules)
                .desired_width(f32::INFINITY)
                .desired_rows(5)
                .code_editor()
                .char_limit(4096),
        );
        ui.label("Each generation replaces all symbols at once. Try X=F[+XL][-XL] and start=X.");
        ui.monospace("F  stem     L  leaf    N  needles\n+  right    -  left    !  taper\n[  branch   ]  return\nS  sepals   P  petals\nI  stamens  O  flower center");
        ui.weak("Wind loop starts fully grown. Growth extends stems before opening the flowers.");
    }
}
