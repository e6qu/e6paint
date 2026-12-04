//! Coordinate mapping for the canvas shared by the GPU scene and egui overlays.

use e6_scene::{Camera, Point, Size};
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_matches_callback_pixels_and_pointer_at_multiple_scales() {
        let rect = egui::Rect::from_min_max(egui::pos2(52.4, 33.6), egui::pos2(752.8, 612.3));
        let camera = Camera {
            origin: Point::new(-20.0, 40.0),
            zoom: 2.5,
        };
        let world = Point::new(100.0, 140.0);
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
        }
    }
}
