//! Preview the same row lengths used when laying out the selection.
use crate::{
    BoardView, HudCommand,
    chrome::{ACCENT, surface},
};
use e6_editor::align::{self, Grid};
use e6_scene::ElementId;
use egui::{Color32, Context, Rect, Sense, Ui, vec2};

pub(super) struct Editor {
    selection: Vec<ElementId>,
    count: usize,
    grid: Grid,
}

impl Editor {
    pub fn new(view: &BoardView<'_>) -> Self {
        let count = align::items(
            view.elements
                .iter()
                .filter(|e| view.selection.contains(e.id)),
        )
        .len();
        let columns = (count as f32).sqrt().ceil() as usize;
        Self {
            selection: view.selection.iter().collect(),
            count,
            grid: Grid {
                rows: count.div_ceil(columns.max(1)),
                columns,
                gap: 24,
            },
        }
    }

    pub fn show(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) -> bool {
        if view.read_only
            || self.count < 2
            || view.selection.iter().ne(self.selection.iter().copied())
        {
            return true;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("arrange grid"))
            .frame(surface(ctx, 16))
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 56.).clamp(230., 308.));
                ui.heading("Arrange in a grid");
                ui.label(format!("{} objects · Groups move together", self.count));
                ui.add_space(6.);
                let grid = &mut self.grid;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label("Columns");
                        if control(ui, &mut grid.columns, self.count) {
                            grid.rows = self.count.div_ceil(grid.columns);
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.label("Rows");
                        if control(ui, &mut grid.rows, self.count) {
                            grid.columns = self.count.div_ceil(grid.rows);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Cell gap");
                    ui.add(
                        egui::DragValue::new(&mut grid.gap)
                            .range(0..=10000)
                            .suffix(" px"),
                    );
                });
                let size = vec2(
                    ui.available_width(),
                    (ctx.content_rect().height() - 252.).clamp(36., 114.),
                );
                let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(r, 8., ui.visuals().faint_bg_color);
                let area = r.shrink(8.);
                let cell = (area.width() / grid.columns as f32)
                    .min(area.height() / grid.rows as f32)
                    .min(44.);
                let start = r.center() - vec2(grid.columns as f32, grid.rows as f32) * cell * 0.5;
                let block = cell * (0.95 - 0.42 * grid.gap as f32 / (grid.gap as f32 + 36.));
                for (row, n) in grid.row_lengths(self.count).enumerate() {
                    for col in 0..n {
                        let center = start + vec2(col as f32 + 0.5, row as f32 + 0.5) * cell;
                        ui.painter().rect_filled(
                            Rect::from_center_size(center, vec2(block, block)),
                            4.,
                            ACCENT,
                        );
                    }
                }
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Apply grid")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT)
                            .min_size(vec2(112., 34.)),
                        )
                        .clicked()
                    {
                        *cmd = HudCommand::Grid(*grid);
                        close = true;
                    }
                    close |= ui.button("Cancel").clicked();
                });
            });
        close || modal.should_close()
    }
}

fn control(ui: &mut Ui, n: &mut usize, max: usize) -> bool {
    let old = *n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        if ui
            .add_enabled(*n > 1, egui::Button::new("−").min_size(vec2(28., 30.)))
            .clicked()
        {
            *n -= 1;
        }
        ui.add_sized([42., 30.], egui::DragValue::new(n).range(1..=max));
        if ui
            .add_enabled(*n < max, egui::Button::new("+").min_size(vec2(28., 30.)))
            .clicked()
        {
            *n += 1;
        }
    });
    *n != old
}
