//! Shared scene geometry, Vello display lists, standalone SVG and rasterized PNG.
//! Merged paths and hatches share an even-odd fill rule across Vello and SVG.
//! Text merges use bundled glyph outlines in local coordinates.
//! Sticky folds, shadows and paper texture share deterministic geometry across backends.
//!
//! The shell owns GPU resources and the interactive label overlay. SVG carries
//! text and uploaded images so the export worker needs no access to the board.
//! Clean viewport captures retain physical dimensions and world-space camera bounds.

use std::sync::Arc;

pub mod animated_gif;
pub mod artwork;
pub mod hatch;
pub mod label;
pub mod lcg;
pub mod lighting;
mod operand;
pub mod sticky;
pub use operand::{emoji_paths, label_paths, sample_operand};

use vello::Scene;
use vello::kurbo::{
    Affine, BezPath, Circle, Point as KurboPoint, Rect, RoundedRect, Shape, Size as KurboSize,
    Stroke,
};
use vello::peniko::{self, Brush, Color, Fill};

use e6_scene::{Aabb, Camera, Element, ElementKind, Form, Pattern, Point, Size, Tip};

use lcg::Lcg;

/// Counters from one display-list build, for the HUD and perf tests.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DisplayStats {
    pub total: usize,
    pub visible: usize,
}

/// Level-of-detail tier for one element (DESIGN §6 tier ladder, v1 subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lod {
    /// Below ~2 screen px: invisible, don't encode anything.
    Skip,
    /// Below ~12 screen px: paint a plain filled placeholder instead of geometry.
    Placeholder,
    /// Full detail.
    Full,
}

pub fn lod_for(camera: &Camera, bounds: Aabb) -> Lod {
    let size = bounds.size();
    let screen_max = (size.width.max(size.height)) * camera.zoom;
    if screen_max < 2.0 {
        Lod::Skip
    } else if screen_max < 12.0 {
        Lod::Placeholder
    } else {
        Lod::Full
    }
}

/// Screen-space floor for stroke widths so hairlines stay visible when zoomed out.
const MIN_STROKE_PX: f64 = 1.0;

/// Sketch-mode jitter amplitude in screen pixels.
const SKETCH_JITTER_PX: f64 = 2.4;

/// Append the painted form of `elements` visible through `camera` to `scene`.
///
/// Screen space is the render target's *physical pixel* space, matching the camera.
/// Off-screen elements are skipped; that culling moves behind the spatial index when the
/// quadtree lands.
/// Miro-style dotted background: world-anchored dots that pan and zoom with the
/// board. Spacing doubles whenever dots would crowd below ~28 screen px, so
/// zooming out thins the grid instead of dense-cluttering it.
fn draw_dot_grid(scene: &mut Scene, camera: &Camera, visible_region: &Aabb, dark: bool) {
    let mut spacing = 24.0_f32;
    while spacing * camera.zoom > 40.0 {
        spacing *= 0.5;
    }
    while spacing * camera.zoom < 20.0 {
        spacing *= 2.0;
    }
    // Screen-constant dot size.
    let radius = 1.0;
    let brush = brush_for(if dark { 0xFF35_394C } else { 0xFFCF_D2DD });

    let start_x = (visible_region.min.x / spacing).floor() * spacing;
    let start_y = (visible_region.min.y / spacing).floor() * spacing;
    let cols = (((visible_region.max.x - start_x) / spacing).ceil() as usize).saturating_sub(1);
    let rows = (((visible_region.max.y - start_y) / spacing).ceil() as usize).saturating_sub(1);
    if cols.saturating_mul(rows) > 12_000 {
        return; // pathological zoom-out: skip rather than choke the frame
    }
    for row in 0..=rows {
        for col in 0..=cols {
            let world = Point::new(
                start_x + col as f32 * spacing,
                start_y + row as f32 * spacing,
            );
            let screen = screen_pos(camera, world);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                &brush,
                None,
                &Circle::new((screen.x, screen.y), radius),
            );
        }
    }
}

pub fn build_display_list(
    scene: &mut Scene,
    camera: &Camera,
    viewport: Size,
    elements: &[Element],
    sketch: bool,
    show_grid: bool,
) -> DisplayStats {
    build_display_list_themed(scene, camera, viewport, elements, sketch, show_grid, false)
}

pub const fn paper(dark: bool) -> [u8; 3] {
    if dark {
        [0x18, 0x1a, 0x25]
    } else {
        [0xf7, 0xf8, 0xfb]
    }
}

/// Adapt only default ink on bare dark paper. Frame backgrounds, compound
/// operands and translucent paint belong to the artwork in both themes.
pub fn dark_palette(elements: &mut [Element]) {
    use e6_scene::paint::{DEFAULT_INK, DEFAULT_PEN};

    const LIGHT: u32 = 0xFFE9_EBF7;
    // Frame tags can be absent on imported artwork or a newly added backdrop.
    let backgrounds: Vec<_> = elements
        .iter()
        .filter(|e| {
            e.kind == ElementKind::Frame && !e.hidden && (e.color >> 24 != 0 || e.has_shape_fill())
        })
        .map(|e| (e.id, e.bounds, e.rotation))
        .collect();
    for e in elements {
        if e.has_shape_fill()
            || e.story_frame()
            || e.provenance
                .as_deref()
                .is_some_and(|p| p == "template" || p.starts_with("template:"))
        {
            continue;
        }
        let (bare_outline, bare_label) = match e.kind {
            ElementKind::Connector | ElementKind::Stroke => (true, false),
            ElementKind::Text => (false, e.color == DEFAULT_INK),
            // Frame titles sit above the frame, on the surrounding surface.
            ElementKind::Frame => (false, true),
            _ => (e.color >> 24 == 0, e.color >> 24 == 0),
        };
        let outline = bare_outline && matches!(e.stroke_color, DEFAULT_INK | DEFAULT_PEN);
        let label = bare_label && e.diagram.label_color.is_none() && !e.text.is_empty();
        if !outline && !label {
            continue;
        }
        let center = e.bounds.center();
        if backgrounds.iter().any(|(id, bounds, rotation)| {
            *id != e.id
                && bounds.contains(e6_scene::geom::unrotate_about(
                    center,
                    bounds.center(),
                    *rotation,
                ))
        }) {
            continue;
        }
        if outline {
            e.stroke_color = LIGHT;
        }
        if label {
            e.diagram.label_color = Some(LIGHT);
        }
    }
}

/// Include both wings of the inverse viewport in culling before applying the
/// camera skew to the whole vector scene, including strokes and images.
pub fn build_skewed_view(
    scene: &mut Scene,
    camera: &Camera,
    viewport: Size,
    elements: &[Element],
    sketch: bool,
    dark: bool,
    shear: f32,
) -> DisplayStats {
    let mut layer = Scene::new();
    let margin = viewport.height * 0.5 * shear.abs();
    let mut expanded = *camera;
    expanded.origin.x -= margin / camera.zoom;
    let stats = build_display_list_themed(
        &mut layer,
        &expanded,
        Size::new(viewport.width + 2. * margin, viewport.height),
        elements,
        sketch,
        false,
        dark,
    );
    scene.append(
        &layer,
        Some(Affine::new([
            1.,
            0.,
            shear.into(),
            1.,
            (-margin - shear * viewport.height * 0.5).into(),
            0.,
        ])),
    );
    stats
}

pub fn build_display_list_themed(
    scene: &mut Scene,
    camera: &Camera,
    viewport: Size,
    elements: &[Element],
    sketch: bool,
    show_grid: bool,
    dark: bool,
) -> DisplayStats {
    let visible_region = camera.viewport_aabb(viewport);
    if show_grid {
        draw_dot_grid(scene, camera, &visible_region, dark);
    }
    let mut stats = DisplayStats {
        total: elements.len(),
        visible: 0,
    };
    for element in elements {
        if !element.paints_on_canvas() || !rotated_region_aabb(element).intersects(visible_region) {
            continue;
        }
        let lod = lod_for(camera, element.bounds);
        if lod == Lod::Skip {
            continue;
        }
        let brush = brush_for(element.color);
        let transform = element_transform(camera, element);
        if lod == Lod::Placeholder {
            let rect = screen_rect(camera, element.bounds);
            scene.fill(Fill::NonZero, transform, &brush, None, &rect);
            stats.visible += 1;
            continue;
        }
        let transform = element_transform(camera, element);
        match element.kind {
            ElementKind::Stroke | ElementKind::Connector => {
                draw_line(scene, camera, element, transform)
            }
            ElementKind::Sector => {
                // Slice geometry arrives as a polygon in element points; fill it closed.
                let mut polygon: Vec<Point> = element
                    .points
                    .iter()
                    .map(|&p| camera.world_to_screen(p))
                    .collect();
                if let Some(first) = polygon.first().copied() {
                    polygon.push(first);
                }
                let path = closed_path(polygon);
                scene.fill(Fill::NonZero, transform, &brush, None, &path);
            }
            ElementKind::Image => draw_image(scene, camera, element, transform),
            ElementKind::Sticky => {
                let size = element.bounds.size();
                sticky::paint(
                    element,
                    size.width.min(size.height) * camera.zoom >= 72.,
                    |points, color| {
                        let path = closed_path(
                            points.iter().map(|&p| camera.world_to_screen(p)).collect(),
                        );
                        scene.fill(Fill::NonZero, transform, &brush_for(color), None, &path);
                    },
                );
            }
            ElementKind::Comment => {
                let rect = screen_rect(camera, element.bounds);
                let radius = 10.;
                for (offset, opacity) in [(3.0, 12), (1.0, 16)] {
                    let shadow =
                        RoundedRect::from_rect(rect + vello::kurbo::Vec2::new(0.0, offset), radius);
                    scene.fill(
                        Fill::NonZero,
                        transform,
                        &brush_for((opacity << 24) | 0x23253A),
                        None,
                        &shadow,
                    );
                }
                let card = RoundedRect::from_rect(rect, radius);
                scene.fill(Fill::NonZero, transform, &brush, None, &card);
            }
            ElementKind::Text => {}
            ElementKind::Rect | ElementKind::Ellipse if !element.contours().is_empty() => {
                let mut path = BezPath::new();
                for ring in element.contours().iter().flatten() {
                    for (i, p) in ring.iter().enumerate() {
                        let q = screen_pos(camera, element.contour_point(*p));
                        if i == 0 {
                            path.move_to(q)
                        } else {
                            path.line_to(q)
                        }
                    }
                    path.close_path();
                }
                paint_outline_or_fill(scene, camera, element, &brush, &path, transform);
            }
            ElementKind::Rect | ElementKind::Ellipse | ElementKind::Frame => {
                let polygon = element
                    .diagram
                    .form
                    .polygon(element.bounds)
                    .into_iter()
                    .map(|p| camera.world_to_screen(p))
                    .collect();
                paint_sketchable(
                    scene,
                    camera,
                    element,
                    &brush,
                    polygon,
                    sketch,
                    element.id.raw(),
                );
            }
        }
        stats.visible += 1;
    }
    stats
}

/// Stroke-or-fill one closed screen-space polygon, roughened in sketch mode.
fn paint_sketchable(
    scene: &mut Scene,
    camera: &Camera,
    element: &Element,
    brush: &Brush,
    polygon: Vec<Point>,
    sketch: bool,
    seed: u64,
) {
    let transform = element_transform(camera, element);
    let shape = if sketch {
        closed_path(rough_polygon(polygon, seed, SKETCH_JITTER_PX))
    } else {
        closed_path(polygon)
    };
    paint_outline_or_fill(scene, camera, element, brush, &shape, transform);
}

/// Draw a decoded image scaled into the element's screen rect.
fn draw_image(scene: &mut Scene, camera: &Camera, element: &Element, transform: Affine) {
    let Some(asset) = element.image.as_ref() else {
        return;
    };
    let rect = screen_rect(camera, element.bounds);
    if rect.width() < 0.5 || rect.height() < 0.5 || asset.width == 0 || asset.height == 0 {
        return;
    }
    let pixels: Arc<dyn AsRef<[u8]> + Send + Sync> = asset.rgba.clone();
    let data = peniko::Blob::new(pixels);
    let image_data = peniko::ImageData {
        data,
        format: peniko::ImageFormat::Rgba8,
        alpha_type: peniko::ImageAlphaType::Alpha,
        width: asset.width,
        height: asset.height,
    };
    let brush = peniko::ImageBrush::new(image_data);
    let local = Affine::translate((rect.x0, rect.y0))
        * Affine::scale_non_uniform(
            rect.width() / f64::from(asset.width),
            rect.height() / f64::from(asset.height),
        );
    scene.draw_image(&brush, transform * local);
}

/// Closed [`BezPath`] through `points`.
fn closed_path(points: Vec<Point>) -> BezPath {
    let mut path = BezPath::new();
    for (index, point) in points.iter().enumerate() {
        let kurbo = KurboPoint::new(f64::from(point.x), f64::from(point.y));
        if index == 0 {
            path.move_to(kurbo);
        } else {
            path.line_to(kurbo);
        }
    }
    path.close_path();
    path
}

/// Subdivide every edge and jitter interior vertices perpendicular to it — the
/// hand-drawn look. Deterministic per seed; corners stay anchored.
pub fn rough_polygon(points: Vec<Point>, seed: u64, amplitude: f64) -> Vec<Point> {
    let count = points.len();
    if count < 2 {
        return points;
    }
    let mut out: Vec<Point> = Vec::new();
    for index in 0..count {
        let a = points[index];
        let b = points[(index + 1) % count];
        out.push(a);
        let (dx, dy) = (f64::from(b.x - a.x), f64::from(b.y - a.y));
        let length = (dx * dx + dy * dy).sqrt();
        if length < 1.0 {
            continue;
        }
        // Extreme zoom can put the opposite corner millions of pixels offscreen.
        let steps = (length / 26.0).ceil().clamp(1.0, 1024.0) as usize;
        let mut rng = Lcg::from_seed(seed ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let (nx, ny) = (-dy / length, dx / length);
        for step in 1..steps {
            let t = step as f64 / steps as f64;
            let offset = (rng.next_unit() - 0.5) * 2.0 * amplitude;
            out.push(Point::new(
                (f64::from(a.x) + dx * t + nx * offset) as f32,
                (f64::from(a.y) + dy * t + ny * offset) as f32,
            ));
        }
    }
    out
}

fn paint_outline_or_fill(
    scene: &mut Scene,
    camera: &Camera,
    element: &Element,
    brush: &Brush,
    shape: &impl Shape,
    transform: Affine,
) {
    let rule = if element.contours().is_empty() {
        Fill::NonZero
    } else {
        Fill::EvenOdd
    };
    if element.color >> 24 != 0 {
        if let Some(ramp) = lighting::ramp(element) {
            let bounds = screen_rect(camera, element.bounds);
            let shader = Affine::translate((bounds.x0, bounds.y0))
                * Affine::scale_non_uniform(bounds.width(), bounds.height());
            scene.fill(
                rule,
                transform,
                &lighting::gradient(&ramp),
                Some(shader),
                shape,
            );
        } else {
            scene.fill(rule, transform, brush, None, shape);
        }
        let segments = hatch::segments(element);
        if !segments.is_empty() {
            let mut path = BezPath::new();
            for [a, b] in segments {
                path.move_to(screen_pos(camera, a));
                path.line_to(screen_pos(camera, b));
            }
            scene.stroke(
                &Stroke::new(screen_width(camera, e6_scene::paint::HATCH_WIDTH)),
                transform,
                &brush_for(hatch::ink(element)),
                None,
                &path,
            );
        }
    }
    if element.stroke_width > 0.0 {
        let style = line_stroke(
            element.diagram.pattern,
            screen_width(camera, element.stroke_width),
        );
        let outline = brush_for(element.stroke_color);
        scene.stroke(&style, transform, &outline, None, shape);
    }
}

fn line_stroke(pattern: Pattern, width: f64) -> Stroke {
    let stroke = Stroke::new(width).with_join(vello::kurbo::Join::Round);
    match pattern {
        Pattern::Solid => stroke,
        Pattern::DashDot => stroke.with_dashes(0., [4. * width, 2. * width, width, 2. * width]),
        Pattern::Dashed => stroke.with_dashes(0., [4. * width, 2.5 * width]),
        Pattern::Dotted => stroke
            .with_caps(vello::kurbo::Cap::Round)
            .with_dashes(0., [0.05 * width, 2.5 * width]),
    }
}

pub fn markers(element: &Element, path: &[Point]) -> Vec<(Tip, Vec<Point>)> {
    let mut shapes = Vec::new();
    if path.len() < 2 {
        return shapes;
    }
    let last = path.len() - 1;
    let length = (path[last].x - path[0].x).hypot(path[last].y - path[0].y);
    let head = (element.stroke_width * 5. + 4.).min(length * 0.42);
    for (tip, a, b) in [
        (element.diagram.tips[0], path[1], path[0]),
        (element.diagram.tips[1], path[last - 1], path[last]),
    ] {
        if tip == Tip::None {
            continue;
        }
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        if len < f32::EPSILON {
            continue;
        }
        let pt = |x: f32, y: f32| {
            Point::new(
                b.x + head * (x * dx - y * dy) / len,
                b.y + head * (x * dy + y * dx) / len,
            )
        };
        let points = match tip {
            Tip::Open | Tip::Arrow => vec![pt(-1., -0.4), b, pt(-1., 0.4)],
            Tip::Circle => (0..24)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 24.;
                    pt(0.35 * (a.cos() - 1.), 0.35 * a.sin())
                })
                .collect(),
            Tip::Diamond => vec![b, pt(-0.5, -0.38), pt(-1., 0.), pt(-0.5, 0.38)],
            Tip::None => continue,
        };
        shapes.push((tip, points));
    }
    shapes
}

fn draw_line(scene: &mut Scene, camera: &Camera, element: &Element, transform: Affine) {
    let points = element.path();
    if points.len() < 2 {
        return;
    }
    let path_for = |points: &[Point]| {
        let mut path = BezPath::new();
        for (i, p) in points.iter().enumerate() {
            let q = screen_pos(camera, *p);
            if i == 0 {
                path.move_to(q)
            } else {
                path.line_to(q)
            }
        }
        path
    };
    let width = screen_width(
        camera,
        if element.stroke_width > 0. {
            element.stroke_width
        } else {
            2.
        },
    )
    .max(MIN_STROKE_PX);
    let brush = brush_for(element.stroke_color);
    scene.stroke(
        &line_stroke(element.diagram.pattern, width),
        transform,
        &brush,
        None,
        &path_for(&points),
    );
    for (tip, polygon) in markers(element, &points) {
        let mut marker = path_for(&polygon);
        if tip == Tip::Open {
            scene.stroke(&Stroke::new(width), transform, &brush, None, &marker);
        } else {
            marker.close_path();
            scene.fill(Fill::NonZero, transform, &brush, None, &marker);
        }
    }
}

/// Map a world point to canvas-local screen pixels (vello draws in that space).
fn screen_pos(camera: &Camera, world: Point) -> KurboPoint {
    let screen = camera.world_to_screen(world);
    KurboPoint::new(f64::from(screen.x), f64::from(screen.y))
}

/// Reflect local artwork before rotating it. Text stays readable.
fn element_transform(camera: &Camera, element: &Element) -> Affine {
    if element.rotation == 0. && !element.diagram.flip_x && !element.diagram.flip_y {
        return Affine::IDENTITY;
    }
    let c = camera.world_to_screen(element.bounds.center());
    let center = KurboPoint::new(f64::from(c.x), f64::from(c.y));
    let rotate = Affine::rotate_about(f64::from(element.rotation), center);
    if !element.diagram.flip_x && !element.diagram.flip_y {
        return rotate;
    }
    let sx = if element.diagram.flip_x { -1. } else { 1. };
    let sy = if element.diagram.flip_y { -1. } else { 1. };
    rotate
        * Affine::translate(center.to_vec2())
        * Affine::scale_non_uniform(sx, sy)
        * Affine::translate(-center.to_vec2())
}

/// World-space AABB of the rotated bounds (for culling and hover).
pub fn rotated_region_aabb(element: &Element) -> Aabb {
    if element.rotation == 0.0 {
        return element.bounds;
    }
    let center = element.bounds.center();
    let angle = f64::from(element.rotation);
    let (sin, cos) = angle.sin_cos();
    let half_w = f64::from(element.bounds.size().width) / 2.0;
    let half_h = f64::from(element.bounds.size().height) / 2.0;
    // Corner offsets rotated about the center, in world units.
    let corners = [
        (-half_w, -half_h),
        (half_w, -half_h),
        (-half_w, half_h),
        (half_w, half_h),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (dx, dy) in corners {
        let rx = dx * cos - dy * sin;
        let ry = dx * sin + dy * cos;
        min_x = min_x.min(f64::from(center.x) + rx);
        min_y = min_y.min(f64::from(center.y) + ry);
        max_x = max_x.max(f64::from(center.x) + rx);
        max_y = max_y.max(f64::from(center.y) + ry);
    }
    Aabb::from_min_size(
        Point::new(min_x as f32, min_y as f32),
        Size::new((max_x - min_x) as f32, (max_y - min_y) as f32),
    )
}

/// Test the transformed surface in the horizontal strip visible to the camera.
pub fn bounds_intersect_view(element: &Element, view: Aabb, shear: f32) -> bool {
    if shear == 0. && element.rotation == 0. {
        return element.bounds.intersects(view);
    }
    let mid_y = view.center().y;
    let corners = element
        .rotated_corners()
        .map(|p| Point::new(p.x + shear * (p.y - mid_y), p.y));
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut include = |x: f32| {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
    };
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        if a.y >= view.min.y && a.y <= view.max.y {
            include(a.x);
        }
        for y in [view.min.y, view.max.y] {
            if y > a.y.min(b.y) && y < a.y.max(b.y) {
                include(a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y)));
            }
        }
    }
    min_x <= view.max.x && max_x >= view.min.x
}

fn screen_rect(camera: &Camera, bounds: Aabb) -> Rect {
    let min = camera.world_to_screen(bounds.min);
    let size = bounds.size();
    Rect::from_origin_size(
        KurboPoint::new(f64::from(min.x), f64::from(min.y)),
        KurboSize::new(
            f64::from(size.width * camera.zoom),
            f64::from(size.height * camera.zoom),
        ),
    )
}

fn screen_width(camera: &Camera, world_width: f32) -> f64 {
    f64::from(world_width * camera.zoom)
}

fn brush_for(color: u32) -> Brush {
    Color::from_rgba8(
        ((color >> 16) & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        (color & 0xFF) as u8,
        (color >> 24) as u8,
    )
    .into()
}

/// XML-escape attribute/text content.
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn svg_color(color: u32) -> String {
    if color >> 24 == 0 {
        "none".into()
    } else if color >> 24 < 255 {
        format!(
            "rgba({},{},{},{:.4})",
            (color >> 16) & 255,
            (color >> 8) & 255,
            color & 255,
            (color >> 24) as f32 / 255.
        )
    } else {
        format!("#{:06x}", color & 0xFF_FFFF)
    }
}

/// SVG text export: `<text>` elements at element positions (no glyph outlines).
fn svg_text_lines(e: &Element) -> Result<Vec<String>, String> {
    use e6_scene::{Family, TextAlign};
    if e.story_frame() || e.text.is_empty() {
        return Ok(Vec::new());
    }
    let layout = label::layout(e)?;
    let t = e.diagram.typography;
    let mut style = String::new();
    if t.family == Family::Mono {
        style.push_str(r#" font-family="Hack, monospace""#);
    }
    if t.bold {
        style.push_str(r#" font-weight="bold""#);
    }
    if t.italic {
        style.push_str(r#" font-style="italic""#);
    }
    match (t.underline, t.strike) {
        (true, true) => style.push_str(r#" text-decoration="underline line-through""#),
        (true, false) => style.push_str(r#" text-decoration="underline""#),
        (false, true) => style.push_str(r#" text-decoration="line-through""#),
        _ => {}
    }
    let size = layout.size;
    let mut lines = Vec::new();
    let count = layout.text.split('\n').count() as f32;
    let center = e.label_center();
    let standalone = matches!(e.kind, ElementKind::Text | ElementKind::Frame);
    let left = if standalone {
        e.bounds.min.x + if e.kind == ElementKind::Frame { 0. } else { 6. }
    } else {
        center.x - layout.width * 0.5
    };
    let (x, anchor) = match layout.align {
        TextAlign::Right => (left + layout.width, r#" text-anchor="end""#),
        TextAlign::Center => (left + layout.width * 0.5, r#" text-anchor="middle""#),
        _ => (left, ""),
    };
    let ink = svg_color(e.label_ink());
    for (i, line) in layout.text.split('\n').enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let y = match e.kind {
            ElementKind::Text => e.bounds.min.y + size + i as f32 * size * label::LEADING,
            ElementKind::Frame => {
                e.bounds.min.y - 6. - (count - 1. - i as f32) * size * label::LEADING
            }
            _ => center.y + (i as f32 - (count - 1.) * 0.5) * size * label::LEADING + size * 0.35,
        };
        if e.is_line() {
            let bg = if e.label_ink() == 0xFFFF_FFFF {
                "#23253a"
            } else {
                "white"
            };
            let w = layout.width + 0.65 * size;
            lines.push(format!(
                r#"<rect x="{}" y="{}" width="{w}" height="{}" rx="3" fill="{bg}"/>"#,
                center.x - w * 0.5,
                y - size,
                size * 1.3
            ));
        }
        lines.push(format!(
            r#"<text x="{x}" y="{y}"{anchor} font-size="{size}" fill="{ink}"{style}>{}</text>"#,
            xml_escape(line)
        ));
    }
    Ok(lines)
}

/// Export the board (world-space elements, full detail) as a standalone SVG document
/// sized to the content bounds. Vector-faithful to the display list: rects, ellipses,
/// polylines, sectors, connectors; text as real `<text>` runs. Hidden elements skip;
/// locked ones still export (visibility is a view concern, lock is an edit concern).
pub fn export_svg(elements: &[Element], title: &str) -> Result<String, String> {
    let Some(bounds) = elements
        .iter()
        .filter(|e| e.visible_on_canvas())
        .map(|e| {
            let bounds = rotated_region_aabb(e);
            Aabb::from_points(&e.points).map_or(bounds, |p| bounds.union(p))
        })
        .reduce(Aabb::union)
    else {
        return Ok("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"0\" height=\"0\"/>".into());
    };
    let pad = 40.0;
    let view = Aabb::from_min_size(
        Point::new(bounds.min.x - pad, bounds.min.y - pad),
        Size::new(
            bounds.size().width + pad * 2.0,
            bounds.size().height + pad * 2.0,
        ),
    );
    svg_document(elements, title, view, None, false, 0.)
}

/// ViewBox units are world coordinates. Output dimensions are physical pixels,
/// even when the camera is zoomed or the board is empty.
pub fn viewport_svg(
    elements: &[Element],
    camera: &Camera,
    viewport: Size,
) -> Result<String, String> {
    themed_viewport_svg(elements, camera, viewport, false)
}

pub fn themed_viewport_svg(
    elements: &[Element],
    camera: &Camera,
    viewport: Size,
    dark: bool,
) -> Result<String, String> {
    skewed_viewport_svg(elements, camera, viewport, dark, 0.)
}
pub fn skewed_viewport_svg(
    elements: &[Element],
    camera: &Camera,
    viewport: Size,
    dark: bool,
    shear: f32,
) -> Result<String, String> {
    let view = camera.viewport_aabb(viewport);
    if !view.size().is_positive() || !viewport.is_positive() {
        return Err("The viewport is too small to represent at this position".into());
    }
    svg_document(elements, "e6paint view", view, Some(viewport), dark, shear)
}

/// `M x y L x y …` for a point list; `None` when fewer than two points can form
/// a path. The single builder for every SVG polyline (strokes, connectors, sectors).
fn svg_polyline_path(points: &[Point]) -> Option<String> {
    if points.len() < 2 {
        return None;
    }
    let mut path = String::new();
    for (index, point) in points.iter().enumerate() {
        let command = if index == 0 { "M" } else { "L" };
        path.push_str(&format!(
            "{command} {} {}",
            f64::from(point.x),
            f64::from(point.y)
        ));
    }
    Some(path)
}

fn svg_document(
    elements: &[Element],
    title: &str,
    view: Aabb,
    viewport: Option<Size>,
    dark: bool,
    shear: f32,
) -> Result<String, String> {
    let size = viewport.unwrap_or_else(|| view.size());
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\">\n<title>{}</title>\n",
        f64::from(size.width),
        f64::from(size.height),
        f64::from(view.min.x),
        f64::from(view.min.y),
        f64::from(view.size().width),
        f64::from(view.size().height),
        xml_escape(title),
    );
    if viewport.is_some() {
        let [r, g, b] = paper(dark);
        out.push_str(&format!(
            r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#{r:02X}{g:02X}{b:02X}"/>"##,
            view.min.x,
            view.min.y,
            view.size().width,
            view.size().height
        ));
    }

    if shear != 0. {
        out.push_str(&format!(
            r#"<g transform="matrix(1 0 {shear} 1 {} 0)">"#,
            -shear * view.center().y
        ));
    }
    // Projection samples the viewport repeatedly. Avoid encoding distant
    // images and gradients. Lines and labels can extend beyond their bounds.
    let skew_margin = shear.abs() * view.size().height * 0.5;
    for element in elements {
        if !element.paints_on_canvas() {
            continue;
        }
        if viewport.is_some()
            && element.text.is_empty()
            && element.points.is_empty()
            && !element.is_line()
        {
            let pad = element.stroke_width * 2.;
            let region = Aabb {
                min: Point::new(view.min.x - pad - skew_margin, view.min.y - pad),
                max: Point::new(view.max.x + pad + skew_margin, view.max.y + pad),
            };
            if !rotated_region_aabb(element).intersects(region) {
                continue;
            }
        }
        let fill = if let Some(ramp) = lighting::ramp(element) {
            lighting::svg(&ramp, &mut out)
        } else {
            svg_color(element.color)
        };
        let stroke = svg_color(element.stroke_color);
        let stroke_width = f64::from(element.stroke_width);
        let dash = match element.diagram.pattern {
            Pattern::Solid => String::new(),
            Pattern::DashDot => format!(
                r#" stroke-dasharray="{} {} {} {}""#,
                stroke_width * 4.,
                stroke_width * 2.,
                stroke_width,
                stroke_width * 2.
            ),
            Pattern::Dashed => format!(
                r#" stroke-dasharray="{} {}""#,
                stroke_width * 4.,
                stroke_width * 2.5
            ),
            Pattern::Dotted => format!(
                r#" stroke-dasharray="{} {}" stroke-linecap="round""#,
                stroke_width * 0.05,
                stroke_width * 2.5
            ),
        };
        if element.rotation != 0.0 {
            let c = element.bounds.center();
            out.push_str(&format!(
                "<g transform=\"rotate({} {} {})\">",
                element.rotation.to_degrees(),
                c.x,
                c.y
            ));
        }
        let reflected = element.diagram.flip_x || element.diagram.flip_y;
        if reflected {
            let c = element.bounds.center();
            let sx = if element.diagram.flip_x { -1 } else { 1 };
            let sy = if element.diagram.flip_y { -1 } else { 1 };
            out.push_str(&format!(
                r#"<g transform="translate({} {}) scale({sx} {sy}) translate({} {})">"#,
                c.x, c.y, -c.x, -c.y
            ));
        }
        match element.kind {
            ElementKind::Rect | ElementKind::Ellipse if !element.contours().is_empty() => {
                let mut path = String::new();
                for ring in element.contours().iter().flatten() {
                    let points = ring.iter().map(|p|element.contour_point(*p)).collect::<Vec<_>>();
                    if let Some(d) = svg_polyline_path(&points) {
                        path.push_str(&d);
                        path.push_str(" Z ");
                    }
                }
                out.push_str(&format!(r#"<path fill-rule="evenodd" d="{path}" fill="{fill}" stroke="{stroke}" stroke-linejoin="round" stroke-width="{stroke_width}"{dash}/>"#));
            }
            ElementKind::Rect if element.diagram.form!=Form::Rectangle => {
                if let Some(path)=svg_polyline_path(&element.diagram.form.polygon(element.bounds)){
                    out.push_str(&format!(r#"<path d="{path} Z" fill="{fill}" stroke="{stroke}" stroke-width="{stroke_width}"{dash}/>"#));
                }
            }
            ElementKind::Rect => out.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}/>\n",
                f64::from(element.bounds.min.x),
                f64::from(element.bounds.min.y),
                f64::from(element.bounds.size().width),
                f64::from(element.bounds.size().height),
                fill, stroke, stroke_width
            )),
            ElementKind::Ellipse => {
                let center = element.bounds.center();
                out.push_str(&format!(
                    "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash}/>\n",
                    f64::from(center.x),
                    f64::from(center.y),
                    f64::from(element.bounds.size().width * 0.5),
                    f64::from(element.bounds.size().height * 0.5),
                    fill, stroke, stroke_width
                ));
            }
            ElementKind::Sticky => sticky::paint(element,true,|points,color| {
                if let Some(path)=svg_polyline_path(points) {
                    out.push_str(&format!(r#"<path d="{path} Z" fill="{}"/>"#,svg_color(color)));
                }
            }),
            ElementKind::Comment => out.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"2\" fill=\"{}\"/>\n",
                f64::from(element.bounds.min.x),
                f64::from(element.bounds.min.y),
                f64::from(element.bounds.size().width),
                f64::from(element.bounds.size().height),
                fill
            )),
            ElementKind::Stroke | ElementKind::Connector => {
                let points=element.path();
                if let Some(path)=svg_polyline_path(&points) {
                    out.push_str(&format!(r#"<path d="{path}" fill="none" stroke="{stroke}" stroke-width="{stroke_width}"{dash}/>"#));
                    for (tip,polygon) in markers(element,&points) {
                        if let Some(d)=svg_polyline_path(&polygon){
                            if tip==Tip::Open {
                                out.push_str(&format!(r#"<path d="{d}" fill="none" stroke="{stroke}" stroke-width="{stroke_width}"/>"#));
                            } else {
                                out.push_str(&format!(r#"<path d="{d} Z" fill="{stroke}"/>"#));
                            }
                        }
                    }
                    out.push('\n');
                }
            }
            ElementKind::Sector => {
                if let Some(mut path) = svg_polyline_path(&element.points) {
                    path.push_str(" Z");
                    out.push_str(&format!(
                        "<path d=\"{path}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1\"/>\n"
                    ));
                }
            }
            ElementKind::Image => {
                if let Some(asset) = &element.image {
                    use base64::Engine as _;
                    let mime = if asset.encoded.starts_with(&[0xFF, 0xD8]) {
                        "image/jpeg"
                    } else {
                        "image/png"
                    };
                    let size = element.bounds.size();
                    out.push_str(&format!(
                        "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"data:{mime};base64,",
                        element.bounds.min.x, element.bounds.min.y, size.width, size.height
                    ));
                    base64::engine::general_purpose::STANDARD
                        .encode_string(asset.encoded.as_ref(), &mut out);
                    out.push_str("\"/>\n");
                }
            }
            ElementKind::Frame => out.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"{stroke_width}\"{dash}/>\n",
                f64::from(element.bounds.min.x),
                f64::from(element.bounds.min.y),
                f64::from(element.bounds.size().width),
                f64::from(element.bounds.size().height),
                stroke
            )),
            ElementKind::Text => {}
        }
        let segments = hatch::segments(element);
        if !segments.is_empty() {
            use std::fmt::Write as _;
            let color = svg_color(hatch::ink(element));
            let mut path = String::new();
            for [a, b] in segments {
                write!(path, "M {} {}L {} {}", a.x, a.y, b.x, b.y)
                    .map_err(|err| err.to_string())?;
            }
            let width = e6_scene::paint::HATCH_WIDTH;
            out.push_str(&format!(
                r#"<path d="{path}" fill="none" stroke="{color}" stroke-width="{width}"/>"#
            ));
        }
        if reflected {
            out.push_str("</g>");
        }
        for line in svg_text_lines(element)? {
            out.push_str(&line);
            out.push('\n');
        }
        if element.rotation != 0.0 {
            out.push_str("</g>");
        }
    }

    if shear != 0. {
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    Ok(out)
}

// A widely scattered board can require more memory than the entire wasm
// address space. Leave room for the SVG tree, images and PNG encoder.
fn raster_buffer(width: u32, height: u32) -> Result<resvg::tiny_skia::Pixmap, String> {
    if cfg!(target_arch = "wasm32") && u64::from(width) * u64::from(height) > 64 * 1024 * 1024 {
        return Err(format!(
            "Raster size {width} × {height} exceeds the 256 MiB web buffer. Export as SVG."
        ));
    }
    resvg::tiny_skia::Pixmap::new(width, height).ok_or_else(|| "pixmap allocation failed".into())
}

/// Use the same embedded fonts on the desktop and in the web worker, which
/// has no access to the operating system font database.
fn raster_tree(svg: &str) -> Result<resvg::usvg::Tree, String> {
    use resvg::usvg;
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_font_data(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
    let font_family = fonts
        .faces()
        .next()
        .and_then(|face| face.families.first())
        .ok_or("Board font has no family")?
        .0
        .clone();
    fonts.load_font_data(epaint_default_fonts::HACK_REGULAR.to_vec());
    let options = usvg::Options {
        font_family,
        ..usvg::Options::default()
    };
    let font = usvg::FontdbResolver::new(move || fonts);
    let resolvers = usvg::Resolvers {
        font: &font,
        ..usvg::Resolvers::default()
    };
    usvg::Tree::from_str(svg, &options, &resolvers).map_err(|err| err.to_string())
}

/// Rasterized RGBA pixels (straight alpha) of a rendered view.
pub struct Raster {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// CPU-render the visible world region into RGBA pixels — the view-only fallback for
/// environments without a GPU, and the same path PNG export uses. Deterministic.
pub fn rasterize_view(
    elements: &[Element],
    camera: &Camera,
    viewport: Size,
    _title: &str,
) -> Result<Raster, String> {
    let view = viewport_svg(elements, camera, viewport)?;
    let tree = raster_tree(&view)?;
    let width = (viewport.width.max(1.0)) as u32;
    let height = (viewport.height.max(1.0)) as u32;
    let mut pixmap = raster_buffer(width, height)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    // resvg pixels are premultiplied; consumers (egui) want straight alpha.
    let mut rgba = pixmap.take();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = u8::try_from((u16::from(*channel) * 255) / u16::from(alpha).max(1))
                    .unwrap_or(255);
            }
        }
    }
    Ok(Raster {
        width: width as usize,
        height: height as usize,
        rgba,
    })
}

#[cfg(test)]
mod raster_tests {
    use super::*;
    use e6_scene::{ElementId, ElementKind, Point, Size};

    #[test]
    fn both_embedded_fonts_render_in_view_and_png() -> Result<(), Box<dyn std::error::Error>> {
        let mut text = Element::new(
            ElementId::from_raw(1),
            ElementKind::Text,
            Aabb::from_min_size(Point::ZERO, Size::new(150., 50.)),
            0xFF00_0000,
        )
        .with_text("WiWi".into(), 24.);
        let render = |element: &Element| -> Result<_, String> {
            let elements = std::slice::from_ref(element);
            let raster = rasterize_view(elements, &Camera::default(), Size::new(150., 50.), "t")?;
            let png = resvg::tiny_skia::Pixmap::decode_png(&export_png(elements, "t", 1)?)
                .map_err(|err| err.to_string())?;
            assert!(raster.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
            assert!(png.pixels().iter().any(|p| p.alpha() > 0));
            Ok((raster.rgba, png.take()))
        };
        let (sans_view, sans_png) = render(&text)?;
        text.diagram.typography.family = e6_scene::Family::Mono;
        let (mono_view, mono_png) = render(&text)?;
        assert!(sans_view != mono_view);
        assert!(sans_png != mono_png);
        Ok(())
    }

    #[test]
    fn raster_view_renders_opaque_pixels_over_the_viewport()
    -> Result<(), Box<dyn std::error::Error>> {
        let rect = Element::new(
            ElementId::from_raw(1),
            ElementKind::Rect,
            Aabb::from_min_size(Point::new(0.0, 0.0), Size::new(400.0, 300.0)),
            0xFFFF_0000,
        );
        let camera = Camera::default();
        let raster = rasterize_view(&[rect], &camera, Size::new(200.0, 150.0), "t")
            .map_err(|err| err.to_string())?;
        assert_eq!(raster.width, 200);
        assert_eq!(raster.height, 150);
        assert!(
            raster.rgba.as_chunks::<4>().0.contains(&[255, 0, 0, 255]),
            "red rect pixels are opaque in the raster"
        );
        Ok(())
    }
}

#[cfg(test)]
mod svg_tests {
    use super::*;
    use e6_scene::{Aabb, ElementId, ElementKind, Point, Size};

    fn element(id: u64, kind: ElementKind) -> Element {
        Element::new(
            ElementId::from_raw(id),
            kind,
            Aabb::from_min_size(Point::new(10.0, 10.0), Size::new(50.0, 40.0)),
            0xFF22_4488,
        )
    }

    #[test]
    fn dark_paper_preserves_artwork_and_only_adapts_default_ink() {
        use e6_scene::paint::{DEFAULT_INK, DEFAULT_PEN};
        let mut frame = element(1, ElementKind::Frame);
        frame.color = 0xFFFF_FFFF;
        let arrow = element(2, ElementKind::Connector)
            .outlined(DEFAULT_PEN, 3.)
            .with_points(vec![frame.bounds.min, frame.bounds.max]);
        let mut label = element(3, ElementKind::Text).with_text("Plan".into(), 18.);
        label.color = DEFAULT_INK;
        let mut slide = [frame, arrow.clone(), label.clone()];
        let original = slide.clone();
        dark_palette(&mut slide);
        assert_eq!(slide, original);

        let mut paper = [arrow, label];
        dark_palette(&mut paper);
        assert_eq!(paper[0].stroke_color, 0xFFE9_EBF7);
        assert_eq!(paper[1].label_ink(), 0xFFE9_EBF7);

        let mut shape = element(4, ElementKind::Ellipse).outlined(DEFAULT_PEN, 3.);
        shape.color = 0xFFFF_D700;
        let mut translucent = element(5, ElementKind::Rect).outlined(0x401B_1E36, 3.);
        translucent.color = 0;
        translucent.diagram.label_color = Some(0x801B_1E36);
        let line = element(6, ElementKind::Stroke).outlined(0xFF1B_1E36, 5.);
        let mut artwork = [shape, translucent.with_text("Build".into(), 16.), line];
        let original = artwork.clone();
        dark_palette(&mut artwork);
        assert_eq!(artwork, original);
    }

    #[test]
    fn aligned_labels_keep_their_box_and_route_anchor() -> Result<(), String> {
        use e6_scene::TextAlign;
        for kind in [
            ElementKind::Rect,
            ElementKind::Text,
            ElementKind::Sticky,
            ElementKind::Connector,
        ] {
            let mut e = element(1, kind).with_text("Hi\nA".into(), 12.);
            if kind == ElementKind::Connector {
                e.points = vec![e.bounds.min, e.bounds.max];
            }
            let center = e.label_center();
            let width = label::layout(&e)?.width;
            if e.is_line() {
                assert!(width < 30.);
            }
            for (align, anchor) in [
                (TextAlign::Left, ""),
                (TextAlign::Center, "middle"),
                (TextAlign::Right, "end"),
            ] {
                e.diagram.typography.align = align;
                let layout = label::layout(&e)?;
                assert_eq!(layout.width, width);
                assert_eq!(layout.align, align);
                assert_eq!(center, e.label_center());
                let lines = svg_text_lines(&e)?;
                let rows = lines
                    .iter()
                    .filter(|l| l.starts_with("<text"))
                    .collect::<Vec<_>>();
                assert_eq!(rows.len(), 2);
                for row in rows {
                    if anchor.is_empty() {
                        assert!(!row.contains("text-anchor"));
                    } else {
                        assert!(row.contains(&format!("text-anchor=\"{anchor}\"")));
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn svg_export_shapes_labels_and_bounds() -> Result<(), String> {
        let elements = vec![element(1, ElementKind::Rect), {
            let mut text = element(2, ElementKind::Text);
            text.text = "hello <board>".into();
            text.font_size = 24.0;
            text
        }];
        let svg = export_svg(&elements, "Test board")?;
        assert!(svg.starts_with("<svg"), "svg root");
        assert!(svg.contains("<title>Test board</title>"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("hello &lt;board&gt;"), "text is XML-escaped");
        Ok(())
    }

    #[test]
    fn patterned_shapes_keep_color_and_alpha_in_rasters() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut shape = element(1, ElementKind::Rect);
        shape.color = 0x8099_4433;
        let pix = resvg::tiny_skia::Pixmap::decode_png(&export_png(&[shape.clone()], "t", 1)?)?;
        assert_eq!(pix.pixel(50, 50).ok_or("missing pixel")?.alpha(), 128);
        shape.diagram.fill_style = e6_scene::FillStyle::Crosshatch;
        shape.diagram.pattern = Pattern::DashDot;
        shape.stroke_width = 2.;
        let svg = export_svg(&[shape], "t")?;
        assert!(svg.contains("stroke-dasharray=\"8 4 2 4\""));
        assert!(svg.contains("stroke-width=\"1.3\""));
        Ok(())
    }

    #[test]
    fn object_lighting_survives_svg_and_png() -> Result<(), Box<dyn std::error::Error>> {
        use e6_scene::FillStyle::*;
        for style in [Cylinder, Shade, Fade, Glow] {
            let mut shape = element(1, ElementKind::Rect);
            shape.color = 0x8099_4433;
            shape.diagram.fill_style = style;
            assert!(super::hatch::segments(&shape).is_empty());
            let elements = [shape];
            let svg = export_svg(&elements, "object")?;
            assert!(svg.contains(if style == Glow {
                "<radialGradient"
            } else {
                "<linearGradient"
            }));
            let pixels =
                resvg::tiny_skia::Pixmap::decode_png(&export_png(&elements, "object", 1)?)?;
            let mid = pixels.pixel(65, 60).ok_or("missing center")?;
            let left = pixels.pixel(43, 60).ok_or("missing left edge")?;
            let top = pixels.pixel(65, 43).ok_or("missing top")?;
            let bottom = pixels.pixel(65, 76).ok_or("missing bottom")?;
            if style == Cylinder {
                assert!(left.red() < mid.red());
                assert_eq!(left.alpha(), 128);
            }
            if style == Shade {
                assert!(top.red() < bottom.red());
                assert_eq!(top.alpha(), 128);
            }
            if style == Fade {
                assert!(top.alpha() > mid.alpha() && mid.alpha() > bottom.alpha());
            }
            if style == Glow {
                assert!(mid.alpha() > 120 && left.alpha() < 32 && bottom.alpha() < 32);
            }
        }
        Ok(())
    }

    #[test]
    fn viewport_culls_distant_art_but_keeps_skewed_edges() -> Result<(), String> {
        let mut shape = element(1, ElementKind::Rect);
        shape.bounds = Aabb::from_min_size(Point::new(109., 0.), Size::new(10., 10.));
        shape.color = 0xff12_3456;
        shape.stroke_width = 0.;
        let mut far = shape.clone();
        far.bounds = Aabb::from_min_size(Point::new(900., 0.), Size::new(10., 10.));
        far.color = 0xff65_4321;
        let art = [shape, far];
        let size = Size::new(100., 100.);
        let camera = Camera::default();
        assert!(!viewport_svg(&art, &camera, size)?.contains("#123456"));
        let skew = skewed_viewport_svg(&art, &camera, size, false, 0.5)?;
        assert!(skew.contains("#123456") && !skew.contains("#654321"));
        assert!(export_svg(&art, "all")?.contains("#654321"));
        Ok(())
    }

    #[test]
    fn hidden_elements_skip_export() -> Result<(), String> {
        let mut hidden = element(1, ElementKind::Rect);
        hidden.hidden = true;
        let svg = export_svg(&[hidden], "t")?;
        assert!(!svg.contains("<rect"), "hidden rect must not export");
        Ok(())
    }

    #[test]
    fn png_export_rasterizes_to_png_bytes() -> Result<(), Box<dyn std::error::Error>> {
        let elements = vec![element(1, ElementKind::Rect)];
        let png = export_png(&elements, "t", 2)?;
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "PNG magic bytes");
        Ok(())
    }

    #[test]
    fn uploaded_pixels_survive_svg_and_png_export() -> Result<(), Box<dyn std::error::Error>> {
        use resvg::tiny_skia::{Color, Pixmap};
        let mut pixels = Pixmap::new(4, 4).ok_or("pixmap allocation failed")?;
        pixels.fill(Color::from_rgba8(255, 0, 0, 255));
        let mut image = element(1, ElementKind::Image);
        image.image = Some(e6_scene::ImageAsset {
            width: 4,
            height: 4,
            encoded: Arc::new(pixels.encode_png()?),
            rgba: Arc::new(pixels.take()),
        });
        let svg = export_svg(&[image], "t")?;
        assert!(svg.contains("data:image/png;base64,"));
        let png = Pixmap::decode_png(&rasterize_svg_png(&svg, 1)?)?;
        assert!(png.data().as_chunks::<4>().0.contains(&[255, 0, 0, 255]));
        Ok(())
    }

    #[test]
    fn connectors_export_as_paths() -> Result<(), String> {
        let mut connector = element(1, ElementKind::Connector);
        connector.points = vec![Point::new(0.0, 0.0), Point::new(80.0, 60.0)];
        connector.stroke_width = 2.0;
        let svg = export_svg(&[connector], "t")?;
        assert!(svg.contains("<path"), "connector renders as a path");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_scene::{ElementId, Point};

    fn element(id: u64, x: f32, y: f32, kind: ElementKind) -> Element {
        Element::new(
            ElementId::from_raw(id),
            kind,
            Aabb::from_min_size(Point::new(x, y), Size::new(50.0, 40.0)),
            0xFF22_4488,
        )
    }

    #[test]
    fn culls_offscreen_elements_and_counts_visibility() {
        let camera = Camera::default();
        let viewport = Size::new(100.0, 100.0);
        let elements = [
            element(1, 10.0, 10.0, ElementKind::Rect),
            element(2, 500.0, 500.0, ElementKind::Rect),
            element(3, 80.0, 80.0, ElementKind::Ellipse),
        ];

        let mut scene = Scene::new();
        let stats = build_display_list(&mut scene, &camera, viewport, &elements, false, true);

        assert_eq!(stats.total, 3);
        assert_eq!(stats.visible, 2);
    }

    #[test]
    fn zooming_out_reveals_more_elements() {
        let mut camera = Camera::default();
        let elements = [element(1, 400.0, 400.0, ElementKind::Rect)];

        let mut scene = Scene::new();
        let zoomed_in = build_display_list(
            &mut scene,
            &camera,
            Size::new(100.0, 100.0),
            &elements,
            false,
            true,
        );
        camera.zoom_at(Point::ZERO, 0.05);
        let zoomed_out = build_display_list(
            &mut scene,
            &camera,
            Size::new(100.0, 100.0),
            &elements,
            false,
            true,
        );

        assert_eq!(zoomed_in.visible, 0);
        assert_eq!(zoomed_out.visible, 1);
    }

    #[test]
    fn strokes_and_connectors_paint_without_panicking() -> Result<(), Box<dyn std::error::Error>> {
        let camera = Camera::default();
        let mut stroke = element(1, 0.0, 0.0, ElementKind::Stroke).outlined(0xFF00_00FF, 3.0);
        stroke.bounds = Aabb::from_points(&[Point::new(0.0, 0.0), Point::new(80.0, 60.0)])
            .ok_or("two points have bounds")?;
        stroke.points = vec![
            Point::new(0.0, 0.0),
            Point::new(40.0, 30.0),
            Point::new(80.0, 60.0),
        ];
        let mut connector = element(2, 0.0, 0.0, ElementKind::Connector).outlined(0xFF00_00FF, 2.0);
        connector.bounds = stroke.bounds;
        connector.points = vec![Point::new(0.0, 0.0), Point::new(80.0, 60.0)];
        let sticky = element(3, 10.0, 10.0, ElementKind::Sticky);

        let mut scene = Scene::new();
        let stats = build_display_list(
            &mut scene,
            &camera,
            Size::new(400.0, 400.0),
            &[stroke, connector, sticky],
            false,
            true,
        );
        assert_eq!(stats.visible, 3);
        Ok(())
    }

    #[test]
    fn sketch_roughening_is_deterministic_and_subdivides() {
        let square = vec![
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
            Point::new(0.0, 100.0),
        ];
        let rough = rough_polygon(square.clone(), 42, 2.4);
        assert_eq!(
            rough,
            rough_polygon(square.clone(), 42, 2.4),
            "same seed, same output"
        );
        assert!(rough.len() > square.len(), "edges are subdivided");
        assert_eq!(rough[0], square[0], "corners stay anchored");
    }

    #[test]
    fn sketch_mode_builds_a_display_list() {
        let camera = Camera::default();
        let elements = [element(1, 10.0, 10.0, ElementKind::Rect)];
        let mut scene = Scene::new();
        let stats = build_display_list(
            &mut scene,
            &camera,
            Size::new(400.0, 400.0),
            &elements,
            true,
            true,
        );
        assert_eq!(stats.visible, 1);
    }

    #[test]
    fn image_elements_paint_via_draw_image() -> Result<(), Box<dyn std::error::Error>> {
        let camera = Camera::default();
        let mut image = element(1, 10.0, 10.0, ElementKind::Image);
        image.bounds = Aabb::from_min_size(Point::new(10.0, 10.0), Size::new(40.0, 30.0));
        image.image = Some(e6_scene::ImageAsset {
            encoded: Arc::new(vec![0xFF, 0xD8, 0xFF]),
            width: 4,
            height: 3,
            rgba: std::sync::Arc::new(vec![255; 4 * 3 * 4]),
        });

        let mut scene = Scene::new();
        let stats = build_display_list(
            &mut scene,
            &camera,
            Size::new(400.0, 400.0),
            &[image],
            false,
            true,
        );
        assert_eq!(stats.visible, 1);
        Ok(())
    }

    #[test]
    fn image_elements_without_payload_are_skipped() {
        let camera = Camera::default();
        let image = element(1, 10.0, 10.0, ElementKind::Image);
        let mut scene = Scene::new();
        let stats = build_display_list(
            &mut scene,
            &camera,
            Size::new(400.0, 400.0),
            &[image],
            false,
            true,
        );
        assert_eq!(stats.visible, 1, "counted, but drawing early-returns");
    }

    #[test]
    fn degenerate_connectors_are_skipped() -> Result<(), Box<dyn std::error::Error>> {
        let camera = Camera::default();
        let mut connector = element(1, 0.0, 0.0, ElementKind::Connector).outlined(0xFF00_00FF, 2.0);
        connector.points = vec![Point::new(5.0, 5.0)];
        let mut scene = Scene::new();
        let stats = build_display_list(
            &mut scene,
            &camera,
            Size::new(100.0, 100.0),
            &[connector],
            false,
            true,
        );
        assert_eq!(stats.visible, 1, "counted, but drawing early-returns");
        Ok(())
    }
}

/// PNG export: rasterize the exported SVG at `scale` (1 = world units -> px) via
/// `resvg`. Returns encoded PNG bytes.
pub fn export_png(elements: &[Element], title: &str, scale: u32) -> Result<Vec<u8>, String> {
    let svg = export_svg(elements, title)?;
    rasterize_svg_png(&svg, scale)
}

/// Rasterize an exported-board SVG into PNG bytes. Pure and synchronous: the
/// wasm shell runs this inside a dedicated worker so dense boards never
/// freeze the page.
pub fn rasterize_svg_png(svg: &str, scale: u32) -> Result<Vec<u8>, String> {
    let tree = raster_tree(svg)?;
    let size = tree.size();
    let scale_f = scale as f32;
    let width = ((size.width() * scale_f) as u32).max(1);
    let height = ((size.height() * scale_f) as u32).max(1);
    let mut pixmap = raster_buffer(width, height)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale_f, scale_f),
        &mut pixmap.as_mut(),
    );

    pixmap.encode_png().map_err(|err| err.to_string())
}
