//! Diagonal ruling clipped against each convex shape in world coordinates.
//! SVG and Vello consume the same endpoints, including for rotated shapes.
use e6_scene::{Element, ElementKind, FillStyle, Point};

pub fn segments(e: &Element) -> Vec<[Point; 2]> {
    let mut result = Vec::new();
    if !matches!(
        e.diagram.fill_style,
        FillStyle::Hatch | FillStyle::Crosshatch
    ) || e.color >> 24 == 0
        || !matches!(e.kind, ElementKind::Rect | ElementKind::Ellipse)
    {
        return result;
    }
    let poly = e.diagram.form.polygon(e.bounds);
    let s = e.bounds.size();
    let span = s.width + s.height;
    // Bound the cost of very large world-space objects.
    let count = (span / 12.).ceil().clamp(2., 256.) as u32;
    for reverse in [false, true] {
        if reverse && e.diagram.fill_style != FillStyle::Crosshatch {
            break;
        }
        let project = |p: Point| {
            p.x - e.bounds.min.x
                + if reverse {
                    e.bounds.max.y - p.y
                } else {
                    p.y - e.bounds.min.y
                }
        };
        for n in 1..count {
            let d = n as f32 / count as f32 * span;
            let mut first = None;
            for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                let (u, v) = (project(a), project(b));
                if (u <= d) == (v <= d) {
                    continue;
                }
                let t = (d - u) / (v - u);
                let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                if let Some(q) = first {
                    result.push([q, p]);
                    break;
                }
                first = Some(p);
            }
        }
    }
    result
}

pub fn ink(e: &Element) -> u32 {
    let alpha = (e.color >> 24) * 44 / 255;
    (alpha << 24)
        | if e.label_ink() == 0xFFFF_FFFF {
            0xFF_FFFF
        } else {
            0x23_253A
        }
}
