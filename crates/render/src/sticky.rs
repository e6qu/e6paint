//! Shared paper geometry for the board and exports. All noise is in local
//! coordinates so moving, rotating or repainting a note never re-rolls it.
use crate::lcg::Lcg;
use e6_scene::{Element, Point};

/// The paper edge excludes the translucent shadow and crease decoration.
pub fn outline(e: &Element) -> [Point; 5] {
    let mut rng = paper_rng(e);
    paper_geometry(e, &mut || rng.next_unit() as f32).0
}

fn paper_rng(e: &Element) -> Lcg {
    Lcg::from_seed(e.id.raw().wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

fn paper_geometry(e: &Element, sample: &mut impl FnMut() -> f32) -> ([Point; 5], f32) {
    let b = e.bounds;
    let side = b.size().width.min(b.size().height);
    let fold = (0.105 + 0.052 * sample()) * side;
    let (left, top, right, bottom) = (b.min.x, b.min.y, b.max.x, b.max.y);
    let jitter = side * 0.012;
    let start = Point::new(right - fold, top + sample() * jitter);
    let end = Point::new(right - sample() * jitter, top + fold);
    let paper = [
        Point::new(left + sample() * jitter, top + sample() * jitter),
        start,
        end,
        Point::new(right - sample() * jitter, bottom - sample() * jitter),
        Point::new(left + sample() * jitter, bottom - sample() * jitter),
    ];
    (paper, fold)
}

pub fn paint(e: &Element, detailed: bool, mut fill: impl FnMut(&[Point], u32)) {
    let b = e.bounds;
    let size = b.size();
    let side = size.width.min(size.height);
    if side <= 0. || e.color >> 24 == 0 {
        return;
    }
    let mut rng = paper_rng(e);
    let mut sample = || rng.next_unit() as f32;
    let ink = |color: u32| ((color >> 24) * (e.color >> 24) / 255) << 24 | (color & 0xffffff);
    let (paper, fold) = paper_geometry(e, &mut sample);
    let [_, start, end, _, _] = paper;
    let (left, top, right) = (b.min.x, b.min.y, b.max.x);
    for (dx, dy, shade) in [
        (0.007, 0.032, 0x0b16162e),
        (0.004, 0.019, 0x1016162e),
        (0.002, 0.009, 0x1216162e),
    ] {
        let shadow = paper.map(|p| Point::new(p.x + side * dx, p.y + side * dy));
        fill(&shadow, ink(shade));
    }
    fill(&paper, e.color);
    let [a, _, _, d, f] = paper;
    if detailed {
        fill(
            &[
                a,
                start,
                Point::new(right - fold, top + side * 0.05),
                Point::new(a.x, top + side * 0.047),
            ],
            ink(0x18ffffff),
        );
        fill(
            &[f, d, Point::new(d.x, b.max.y - side * 0.015)],
            ink(0x0e372511),
        );
        // Two facets meet along each crease, one catching light, one in shade.
        for _ in 0..18 {
            let x = left + side * 0.12 + sample() * (size.width - side * 0.24);
            let y = top + side * 0.12 + sample() * (size.height - side * 0.24);
            if right - x + y - top < fold + side * 0.15 {
                continue;
            }
            let (sin, cos) = (sample() * std::f32::consts::TAU).sin_cos();
            let len = side * (0.035 + sample() * 0.07);
            let half = side * (0.006 + sample() * 0.026);
            let u = Point::new(x - len * cos, y - len * sin);
            let v = Point::new(x + len * cos, y + len * sin);
            fill(
                &[u, v, Point::new(x - half * sin, y + half * cos)],
                ink(0x0effffff),
            );
            fill(
                &[u, v, Point::new(x + half * sin, y - half * cos)],
                ink(0x06331c10),
            );
        }
    }
    let tip = Point::new(
        right - fold * (0.87 + sample() * 0.1),
        top + fold * (0.86 + sample() * 0.13),
    );
    fill(
        &[
            start,
            end,
            Point::new(tip.x - fold * 0.052, tip.y + fold * 0.1),
        ],
        ink(0x24251c12),
    );
    fill(&[start, end, tip], ink(0x37372b1e));
    fill(
        &[
            start,
            end,
            Point::new(tip.x + fold * 0.08, tip.y - fold * 0.10),
        ],
        ink(0x36ffffff),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_scene::{Aabb, ElementId, ElementKind, Size};
    #[test]
    fn folds_are_repeatable_and_vary_across_consecutive_ids() {
        let layers = |id| {
            let e = Element::new(
                ElementId::from_raw(id),
                ElementKind::Sticky,
                Aabb::from_min_size(Point::ZERO, Size::new(150., 160.)),
                0xfffffa85,
            );
            let mut list = Vec::new();
            paint(&e, true, |pts, color| list.push((pts.to_vec(), color)));
            list
        };
        assert_eq!(layers(2), layers(2));
        assert_ne!(layers(2), layers(3));
    }
}
