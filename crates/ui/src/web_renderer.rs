//! WebGL 2 draws the board and chrome in one egui pass. Geometry, culling,
//! lighting stops and hatch clipping are shared with the native renderer.
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Weak},
};

use e6_render::{Lod, hatch, lighting, lod_for, markers, rotated_region_aabb, rough_polygon};
use e6_scene::{Camera, Element, ElementKind, ImageAsset, Pattern, Point, Tip, geom::rotate_about};
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, pos2, vec2};

use crate::{CanvasViewport, chrome::rgb, gallery::shaded_preview};

pub struct WebStyle {
    pub sketch: bool,
    pub grid: bool,
    pub dark: bool,
    pub shear: f32,
}

type TextureCache = HashMap<usize, (Weak<Vec<u8>>, TextureHandle)>;

#[derive(Default)]
pub struct WebRenderer {
    textures: RefCell<TextureCache>,
}

impl WebRenderer {
    pub fn paint(
        &self,
        painter: &Painter,
        view: CanvasViewport,
        camera: &Camera,
        elements: &[Element],
        style: WebStyle,
    ) -> usize {
        let [r, g, b] = e6_render::paper(style.dark);
        painter.rect_filled(view.rect, 0., Color32::from_rgb(r, g, b));
        let scale = camera.zoom / view.pixels_per_point;
        if style.grid {
            grid(painter, view.rect, camera.origin, scale, style.dark);
        }
        let mut region = camera.viewport_aabb(view.size());
        let extra = style.shear.abs() * region.size().height * 0.5;
        region.min.x -= extra;
        region.max.x += extra;
        let mut count = 0;
        self.textures
            .borrow_mut()
            .retain(|_, (pixels, _)| pixels.strong_count() > 0);
        for e in elements {
            if !e.paints_on_canvas()
                || !rotated_region_aabb(e).intersects(region)
                || lod_for(camera, e.bounds) == Lod::Skip
            {
                continue;
            }
            count += 1;
            let b = e.bounds;
            let project = |p| {
                let mut q = view.project(
                    camera,
                    rotate_about(e.reflect_local(p), b.center(), e.rotation),
                );
                q.x += style.shear * (q.y - view.rect.center().y);
                q
            };
            let fill = rgb(e.color);
            let width = |w: f32| (w * scale).max(1. / view.pixels_per_point);
            let stroke = Stroke::new(
                width(if e.is_line() && e.stroke_width == 0. {
                    2.
                } else {
                    e.stroke_width
                }),
                rgb(e.stroke_color),
            );
            match e.kind {
                ElementKind::Text => continue,
                ElementKind::Ellipse
                    if style.shear == 0.
                        && e.diagram.form == e6_scene::Form::Ellipse
                        && e.diagram.fill_style == e6_scene::FillStyle::Solid
                        && e.stroke_width == 0.
                        && e.contours().is_empty()
                        && (b.size().width - b.size().height).abs() * camera.zoom < 0.01 =>
                {
                    // A plain disc is invariant under rotation. Let egui choose
                    // detail by pixel radius instead of building every ring.
                    painter.circle_filled(
                        view.project(camera, b.center()),
                        b.size().width * scale * 0.5,
                        fill,
                    );
                }
                ElementKind::Image => {
                    if let Some(asset) = &e.image {
                        let corners = [
                            b.min,
                            Point::new(b.max.x, b.min.y),
                            b.max,
                            Point::new(b.min.x, b.max.y),
                        ];
                        self.image(painter, asset, corners.map(project));
                    }
                }
                ElementKind::Stroke | ElementKind::Connector => {
                    let path = e.path();
                    line(
                        painter,
                        path.iter().copied().map(project).collect(),
                        stroke,
                        e.diagram.pattern,
                        false,
                    );
                    for (tip, polygon) in markers(e, &path) {
                        let points = polygon.into_iter().map(project).collect();
                        painter.add(if tip == Tip::Open {
                            Shape::line(points, stroke)
                        } else {
                            Shape::convex_polygon(points, stroke.color, Stroke::NONE)
                        });
                    }
                }
                ElementKind::Sector => {
                    // A slice can be larger than a semicircle. Its first point is the hub.
                    let mut mesh = Mesh::default();
                    for (i, p) in e.points.iter().enumerate() {
                        mesh.colored_vertex(project(*p), fill);
                        if i >= 2 {
                            mesh.add_triangle(0, i as u32 - 1, i as u32);
                        }
                    }
                    painter.add(mesh);
                }
                ElementKind::Sticky => {
                    let size = b.size();
                    e6_render::sticky::paint(
                        e,
                        size.width.min(size.height) * scale >= 72.,
                        |points, color| {
                            painter.add(Shape::convex_polygon(
                                points.iter().copied().map(project).collect(),
                                rgb(color),
                                Stroke::NONE,
                            ));
                        },
                    );
                }
                ElementKind::Comment if e.rotation == 0. && style.shear == 0. => {
                    let rect = Rect::from_two_pos(project(b.min), project(b.max));
                    let radius = 10.;
                    for (offset, alpha) in [(3., 12), (1., 16)] {
                        painter.rect_filled(
                            rect.translate(vec2(0., offset)),
                            radius,
                            rgb((alpha << 24) | 0x23253a),
                        );
                    }
                    painter.rect_filled(rect, radius, fill);
                }
                ElementKind::Rect | ElementKind::Ellipse if !e.contours().is_empty() => {
                    if e.color >> 24 != 0 {
                        painter.add(crate::gallery::contour_mesh(e, project, fill));
                    }
                    if e.stroke_width > 0. {
                        for ring in e.contours().iter().flatten() {
                            let points =
                                ring.iter().map(|p| project(e.contour_point(*p))).collect();
                            if e.diagram.pattern == Pattern::Solid {
                                painter.add(crate::contour::stroke_mesh(
                                    points,
                                    stroke,
                                    painter.pixels_per_point().recip(),
                                ));
                            } else {
                                line(painter, points, stroke, e.diagram.pattern, true);
                            }
                        }
                    }
                }
                _ => {
                    let polygon = e.diagram.form.polygon(b);
                    let outline = || polygon.iter().copied().map(project).collect::<Vec<_>>();
                    let mut points = None;
                    if e.color >> 24 != 0 {
                        if let Some(ramp) = lighting::ramp(e) {
                            painter.add(shaded_preview(&polygon, b, ramp, &project));
                        } else {
                            let path = outline();
                            if e.stroke_width > 0. {
                                points = Some(path.clone());
                            }
                            painter.add(Shape::convex_polygon(path, fill, Stroke::NONE));
                        }
                        for [a, b] in hatch::segments(e) {
                            painter.line_segment(
                                [project(a), project(b)],
                                Stroke::new(width(1.3), rgb(hatch::ink(e))),
                            );
                        }
                    }
                    if e.stroke_width > 0. {
                        let mut points = points.unwrap_or_else(outline);
                        if style.sketch {
                            let path = points.iter().map(|p| Point::new(p.x, p.y)).collect();
                            points = rough_polygon(path, e.id.raw(), 2.4)
                                .into_iter()
                                .map(|p| pos2(p.x, p.y))
                                .collect();
                        }
                        line(painter, points, stroke, e.diagram.pattern, true);
                    }
                }
            }
        }
        count
    }

    fn image(&self, painter: &Painter, asset: &ImageAsset, corners: [Pos2; 4]) {
        // A weak reference prevents address reuse without retaining deleted pixels.
        let mut textures = self.textures.borrow_mut();
        let (_, texture) = textures
            .entry(Arc::as_ptr(&asset.rgba) as usize)
            .or_insert_with(|| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [asset.width as usize, asset.height as usize],
                    &asset.rgba,
                );
                (
                    Arc::downgrade(&asset.rgba),
                    painter
                        .ctx()
                        .load_texture("Board image", image, egui::TextureOptions::LINEAR),
                )
            });
        let mut mesh = Mesh::with_texture(texture.id());
        mesh.add_rect_with_uv(
            Rect::from_two_pos(corners[0], corners[2]),
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        for (v, p) in mesh
            .vertices
            .iter_mut()
            .zip([corners[0], corners[1], corners[3], corners[2]])
        {
            v.pos = p;
        }
        painter.add(mesh);
    }
}

fn line(painter: &Painter, mut points: Vec<Pos2>, stroke: Stroke, pattern: Pattern, closed: bool) {
    if points.len() < 2 {
        return;
    }
    let w = stroke.width;
    let (dash, gap) = match pattern {
        Pattern::Solid => {
            painter.add(if closed {
                Shape::closed_line(points, stroke)
            } else {
                Shape::line(points, stroke)
            });
            return;
        }
        Pattern::Dotted => ([0.05 * w; 2], [2.5 * w; 2]),
        Pattern::Dashed => ([4. * w; 2], [2.5 * w; 2]),
        Pattern::DashDot => ([4. * w, w], [2. * w; 2]),
    };
    if closed {
        points.push(points[0]);
    }
    // Clip before expanding dashes. A single edge in a nested slide can
    // extend far beyond the viewport at the deepest zoom.
    let clip = painter.clip_rect().expand(w);
    let mut shapes = vec![];
    let period = dash.iter().sum::<f32>() + gap.iter().sum::<f32>();
    let mut offset = 0.;
    for segment in points.windows(2) {
        let (a, b) = (segment[0], segment[1]);
        let length = a.distance(b);
        if length > 0.
            && let Some([start, end]) = clip_segment(clip, a, b)
        {
            // Carry the phase through bends and clipped portions of the path.
            let span = start.distance(end);
            let dir = (end - start) / span;
            let mut cursor = -((offset + a.distance(start)) % period);
            let mut part = 0;
            while cursor < span {
                let stop = (cursor + dash[part]).min(span);
                if stop > 0. {
                    shapes.push(Shape::line_segment(
                        [start + dir * cursor.max(0.), start + dir * stop],
                        stroke,
                    ));
                }
                cursor += dash[part] + gap[part];
                part = (part + 1) % dash.len();
            }
        }
        offset = (offset + length) % period;
    }
    painter.extend(shapes);
}

fn clip_segment(rect: Rect, a: Pos2, b: Pos2) -> Option<[Pos2; 2]> {
    let delta = b - a;
    let (mut lo, mut hi) = (0_f32, 1_f32);
    for axis in 0..2 {
        let d = delta[axis];
        if d == 0. {
            if a[axis] < rect.min[axis] || a[axis] > rect.max[axis] {
                return None;
            }
        } else {
            let u = (rect.min[axis] - a[axis]) / d;
            let v = (rect.max[axis] - a[axis]) / d;
            lo = lo.max(u.min(v));
            hi = hi.min(u.max(v));
        }
    }
    (lo < hi).then(|| [a + delta * lo, a + delta * hi])
}

fn grid(painter: &Painter, rect: Rect, origin: Point, scale: f32, dark: bool) {
    let mut step = 24. * scale;
    while step > 40. {
        step *= 0.5;
    }
    while step < 20. {
        step *= 2.;
    }
    let mut mesh = Mesh::default();
    let ink = rgb(if dark { 0xff35394c } else { 0xffcfd2dd });
    let left = rect.left() + (-origin.x * scale).rem_euclid(step);
    let mut y = rect.top() + (-origin.y * scale).rem_euclid(step);
    while y <= rect.bottom() {
        let mut x = left;
        while x <= rect.right() {
            mesh.add_colored_rect(Rect::from_center_size(pos2(x, y), vec2(1.6, 1.6)), ink);
            x += step;
        }
        y += step;
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_dashes_at_extreme_zoom_in_both_directions() -> Result<(), String> {
        let rect = Rect::from_min_max(pos2(0., 0.), pos2(512., 384.));
        let (a, b) = (pos2(-1_048_576., 30.), pos2(1_048_576., 30.));
        let edge = clip_segment(rect, a, b).ok_or("lost horizontal line")?;
        assert_eq!(edge, [pos2(0., 30.), pos2(512., 30.)]);
        assert_eq!(clip_segment(rect, b, a), Some([edge[1], edge[0]]));
        assert_eq!(
            clip_segment(rect, pos2(10., -50.), pos2(10., 100.)),
            Some([pos2(10., 0.), pos2(10., 100.)])
        );
        assert!(clip_segment(rect, pos2(-2., 10.), pos2(-2., 70.)).is_none());
        Ok(())
    }
}
