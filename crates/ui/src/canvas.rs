//! Coordinate mapping for the canvas shared by the GPU scene and egui overlays.

use e6_scene::{Camera, Element, Point, Size};
use egui::emath::GuiRounding as _;

/// The camera uses canvas-local physical pixels. Egui uses window-relative points.
#[derive(Clone, Copy)]
pub struct CanvasViewport {
    pub rect: egui::Rect,
    pub pixels_per_point: f32,
}

impl CanvasViewport {
    pub fn new(rect: egui::Rect, pixels_per_point: f32) -> Self {
        Self {
            // Match epaint's callback viewport by rounding each edge independently.
            rect: rect.round_to_pixels(pixels_per_point),
            pixels_per_point,
        }
    }

    pub fn size(self) -> Size {
        let size = self.rect.size() * self.pixels_per_point;
        Size::new(size.x.round(), size.y.round())
    }

    pub fn local_pixels(self, pos: egui::Pos2) -> Point {
        let local = (pos - self.rect.min) * self.pixels_per_point;
        Point::new(local.x, local.y)
    }

    pub fn project(self, camera: &Camera, world: Point) -> egui::Pos2 {
        let screen = camera.world_to_screen(world);
        self.rect.min + egui::vec2(screen.x, screen.y) / self.pixels_per_point
    }

    pub fn outline(self, camera: &Camera, element: &Element, stroke: egui::Stroke) -> egui::Shape {
        let project = |world| self.project(camera, world);
        if element.is_line() {
            let path = element.path();
            return egui::Shape::line(
                path.iter()
                    .map(|p| {
                        project(e6_scene::geom::rotate_about(
                            *p,
                            element.bounds.center(),
                            element.rotation,
                        ))
                    })
                    .collect(),
                stroke,
            );
        }
        if element.diagram.form != e6_scene::Form::Rectangle {
            let points = element
                .diagram
                .form
                .polygon(element.bounds)
                .into_iter()
                .map(|p| {
                    project(e6_scene::geom::rotate_about(
                        p,
                        element.bounds.center(),
                        element.rotation,
                    ))
                })
                .collect();
            return egui::Shape::closed_line(points, stroke);
        }
        if element.rotation == 0.0 {
            let rect =
                egui::Rect::from_two_pos(project(element.bounds.min), project(element.bounds.max));
            egui::Shape::rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle)
        } else {
            let corners = element.rotated_corners().map(project);
            egui::Shape::closed_line(corners.to_vec(), stroke)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_scene::{Aabb, ElementId, ElementKind};

    #[test]
    fn projection_matches_callback_pixels_and_pointer_at_multiple_scales() {
        let rect = egui::Rect::from_min_max(egui::pos2(52.4, 33.6), egui::pos2(752.8, 612.3));
        let camera = Camera {
            origin: Point::new(-20.0, 40.0),
            zoom: 2.5,
        };
        let world = Point::new(100.0, 140.0);
        let element = Element::new(
            ElementId::from_raw(1),
            ElementKind::Rect,
            Aabb::from_min_size(world, Size::new(60.0, 40.0)),
            0,
        );
        for scale in [1.0, 1.25, 2.0] {
            let viewport = CanvasViewport::new(rect, scale);
            let callback = egui::epaint::ViewportInPixels::from_points(&rect, scale, [2000, 2000]);
            assert_eq!(
                viewport.size(),
                Size::new(callback.width_px as f32, callback.height_px as f32)
            );
            let pos = viewport.project(&camera, world);
            assert!((pos.x * scale - (callback.left_px as f32 + 300.0)).abs() < 0.001);
            assert!((pos.y * scale - (callback.top_px as f32 + 250.0)).abs() < 0.001);
            let hit = camera.screen_to_world(viewport.local_pixels(pos));
            assert!((hit.x - world.x).abs() < 0.001 && (hit.y - world.y).abs() < 0.001);
            let shape = viewport.outline(&camera, &element, egui::Stroke::NONE);
            assert!(
                matches!(shape, egui::Shape::Rect(outline) if outline.rect.min == pos
                && outline.rect.max == viewport.project(&camera, element.bounds.max))
            );
        }
    }
}
