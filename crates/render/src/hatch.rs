//! Diagonal ruling clipped against even-odd contours in world coordinates.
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
    let rings = if e.contours().is_empty() {
        vec![e.diagram.form.polygon(e.bounds)]
    } else {
        e.contours()
            .iter()
            .flatten()
            .map(|ring| ring.iter().map(|p| e.contour_point(*p)).collect())
            .collect()
    };
    let mut crossings = Vec::new();
    let s = e.bounds.size();
    let span = s.width + s.height;
    // Bound the cost of very large world-space objects.
    let count = e6_scene::paint::hatch_count(s);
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
            crossings.clear();
            for poly in &rings {
                for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                    let (u, v) = (project(a), project(b));
                    if (u <= d) == (v <= d) {
                        continue;
                    }
                    let t = (d - u) / (v - u);
                    let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    crossings.push(p);
                }
            }
            // Pair crossings across all rings so holes and gaps stay clear.
            crossings.sort_unstable_by(|a, b| a.x.total_cmp(&b.x));
            result.extend_from_slice(crossings.as_chunks::<2>().0);
        }
    }
    result
}

pub fn ink(e: &Element) -> u32 {
    e6_scene::paint::hatch_ink(e.color, e.label_ink())
}
