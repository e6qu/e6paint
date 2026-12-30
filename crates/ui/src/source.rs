//! Read-only listing kept separate from single-owner animation drafts.
use crate::{
    chrome::{glyph, surface},
    icons::Icon,
};
use egui::{Color32, Context, RichText};

#[derive(Default)]
pub struct SourceView {
    pub slides: Vec<(String, String)>,
    pub selected: Option<usize>,
}

impl SourceView {
    pub fn show(&mut self, ctx: &Context) -> bool {
        let mut close = false;
        let size = ctx.content_rect().size();
        let response = egui::Modal::new(egui::Id::unique("complete source"))
            .frame(surface(ctx, 14))
            .show(ctx, |ui| {
                ui.set_width((size.x - 56.).clamp(210., 1024.));
                ui.horizontal_wrapped(|ui| {
                    ui.heading("Source");
                    let title = self.selected.and_then(|i| self.slides.get(i)).map_or_else(
                        || format!("All slides ({})", self.slides.len()),
                        |(name, _)| name.clone(),
                    );
                    egui::ComboBox::from_id_salt("source section")
                        .width((size.x - 236.).clamp(100., 410.))
                        .selected_text(title)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.selected, None, "All slides");
                            for (i, (name, _)) in self.slides.iter().enumerate() {
                                ui.selectable_value(&mut self.selected, Some(i), name);
                            }
                        });
                    if glyph(ui, Icon::Duplicate, "Copy displayed source", false, 30.).clicked() {
                        ui.ctx()
                            .copy_text(self.visible().collect::<Vec<_>>().join("\n"));
                    }
                    close = glyph(ui, Icon::Close, "Return to editing or playback", false, 30.)
                        .clicked();
                });
                ui.weak("Read only · Slide scripts, camera steps and objects in paint order");
                let lines: Vec<_> = self.visible().flat_map(str::lines).collect();
                egui::Frame::new()
                    .fill(super::timeline::CODE_BACKGROUND)
                    .inner_margin(10.)
                    .corner_radius(8.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        egui::ScrollArea::both()
                            .id_salt(("source lines", self.selected))
                            .auto_shrink([false, false])
                            .max_height((size.y - 175.).clamp(90., 740.))
                            .show_rows(ui, 18., lines.len(), |ui, range| {
                                for line in &lines[range] {
                                    let color = if line.starts_with("## ") {
                                        Color32::from_rgb(146, 229, 204)
                                    } else if line.starts_with("# ") {
                                        Color32::from_rgb(191, 185, 255)
                                    } else {
                                        Color32::WHITE
                                    };
                                    ui.label(RichText::new(*line).monospace().color(color));
                                }
                            });
                    });
            });
        close || response.should_close()
    }

    fn visible(&self) -> impl Iterator<Item = &str> {
        self.slides
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected.is_none_or(|s| s == *i))
            .map(|(_, (_, body))| body.as_str())
    }
}
