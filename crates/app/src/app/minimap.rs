//! Navigation uses a fixed world extent during each drag so the map cannot
//! rescale under the pointer as the visible viewport moves beyond the board.
use super::*;
use egui::{Color32, Rect, Stroke, StrokeKind, vec2};

impl BoardApi {
    pub(super) fn draw_minimap(
        &mut self,
        ui: &mut egui::Ui,
        viewport: CanvasViewport,
        elements: &[Element],
    ) {
        let view = self.camera.viewport_aabb(viewport.size());
        let visible = elements.iter().filter(|e| !e.hidden);
        let bounds = self
            .map_drag
            .map(|(b, _)| b)
            .unwrap_or_else(|| visible.clone().fold(view, |b, e| b.union(e.bounds)));
        let width = (viewport.rect.width() - 108.).clamp(128., 232.);
        let height = (viewport.rect.height() * 0.22).clamp(70., 136.);
        egui::Area::new(egui::Id::unique("board_map"))
            .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16., -72.))
            .default_size(egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .inner_margin(8)
                    .fill(Color32::WHITE)
                    .corner_radius(12.)
                    .stroke(Stroke::new(1., Color32::from_gray(216)))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 3],
                        blur: 14,
                        spread: 0,
                        color: Color32::from_black_alpha(30),
                    })
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.horizontal(|ui| {
                            ui.strong("Minimap");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button("×")
                                        .on_hover_text("Close minimap")
                                        .clicked()
                                    {
                                        self.run_hud_command(HudCommand::ToggleMinimap);
                                    }
                                    if ui
                                        .small_button("Fit")
                                        .on_hover_text("Show entire board")
                                        .clicked()
                                    {
                                        self.run_hud_command(HudCommand::Fit);
                                    }
                                },
                            );
                        });
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(width, height),
                            egui::Sense::click_and_drag(),
                        );
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(rect, 6., Color32::from_rgb(246, 247, 250));
                        let scale = ((width - 16.) / bounds.size().width.max(1.))
                            .min((height - 16.) / bounds.size().height.max(1.));
                        let center = bounds.center();
                        let project =
                            |p: Point| rect.center() + vec2(p.x - center.x, p.y - center.y) * scale;
                        let highlight = Color32::from_rgb(47, 94, 225);
                        for e in visible.take(3000) {
                            let color = if self.selection.contains(e.id) {
                                highlight
                            } else {
                                Color32::from_rgb(135, 148, 177)
                            };
                            let stroke = Stroke::new(1., color);
                            let pos = |p| {
                                project(e6_scene::geom::rotate_about(
                                    p,
                                    e.bounds.center(),
                                    e.rotation,
                                ))
                            };
                            if e.points.len() > 1 {
                                painter.add(egui::Shape::line(
                                    e.path().iter().copied().map(pos).collect(),
                                    stroke,
                                ));
                            } else if e.kind == ElementKind::Frame {
                                painter.rect_stroke(
                                    Rect::from_two_pos(
                                        project(e.bounds.min),
                                        project(e.bounds.max),
                                    ),
                                    1.,
                                    stroke,
                                    StrokeKind::Middle,
                                );
                            } else {
                                let fill = if e.color >> 24 == 0 {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(
                                        (e.color >> 16) as u8,
                                        (e.color >> 8) as u8,
                                        e.color as u8,
                                    )
                                };
                                painter.add(egui::Shape::convex_polygon(
                                    e.diagram
                                        .form
                                        .polygon(e.bounds)
                                        .into_iter()
                                        .map(pos)
                                        .collect(),
                                    fill,
                                    stroke,
                                ));
                            }
                        }
                        let window = Rect::from_two_pos(project(view.min), project(view.max));
                        painter.rect_filled(window, 2., highlight.gamma_multiply(0.08));
                        painter.rect_stroke(
                            window,
                            2.,
                            Stroke::new(1.6, highlight),
                            StrokeKind::Inside,
                        );
                        let world = |p: egui::Pos2| {
                            Point::new(
                                center.x + (p.x - rect.center().x) / scale,
                                center.y + (p.y - rect.center().y) / scale,
                            )
                        };
                        if response.drag_started()
                            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
                        {
                            let p = world(origin);
                            let offset = if window.contains(origin) {
                                Point::new(view.center().x - p.x, view.center().y - p.y)
                            } else {
                                Point::new(0., 0.)
                            };
                            self.map_drag = Some((bounds, offset));
                        }
                        if (response.clicked() || response.dragged() || response.drag_stopped())
                            && let Some(pos) = response.interact_pointer_pos()
                        {
                            let mut center = world(pos);
                            if let Some((_, offset)) = self.map_drag {
                                center.x += offset.x;
                                center.y += offset.y;
                            }
                            self.send(BoardCommand::View {
                                center,
                                zoom: self.camera.zoom,
                            });
                        }
                        if response.drag_stopped() {
                            self.map_drag = None;
                        }
                        response.on_hover_cursor(if self.map_drag.is_some() {
                            egui::CursorIcon::Grabbing
                        } else {
                            egui::CursorIcon::Grab
                        });
                    });
            });
    }
}
