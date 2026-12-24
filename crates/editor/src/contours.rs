//! Bake Boolean results into ordinary paths. Only the optional layered mode
//! keeps a tree of operands. Component boundaries survive save, edit and split.
use e6_scene::{
    Aabb, Element, Point,
    appearance::{BooleanOp, Coverage, unit_point},
    geom::rotate_about,
};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::{simplify::SimplifyShape, single::SingleFloatOverlay},
};

pub type Components = Vec<Vec<Vec<Point>>>;
type Rings = Vec<Vec<[f64; 2]>>;

fn overlay(a: Rings, b: Rings, op: BooleanOp) -> Rings {
    let rule = match op {
        BooleanOp::Union => OverlayRule::Union,
        BooleanOp::Subtract => OverlayRule::Difference,
        BooleanOp::Intersect => OverlayRule::Intersect,
        BooleanOp::Exclude => OverlayRule::Xor,
    };
    a.overlay(&b, rule, FillRule::EvenOdd)
        .into_iter()
        .flatten()
        .collect()
}

fn projected(rings: Rings, map: impl Fn(Point) -> Point) -> Rings {
    rings
        .into_iter()
        .map(|ring| {
            ring.into_iter()
                .map(|[x, y]| {
                    let p = map(Point::new(x as f32, y as f32));
                    [f64::from(p.x), f64::from(p.y)]
                })
                .collect()
        })
        .collect()
}

fn rings(coverage: Coverage) -> Rings {
    let polygon = |points: Vec<Point>| {
        points
            .into_iter()
            .map(|p| [f64::from(p.x), f64::from(p.y)])
            .collect()
    };
    match coverage {
        Coverage::Contours(parts) => parts.into_iter().flatten().map(polygon).collect(),
        Coverage::Polygon(points) => vec![polygon(points)],
        Coverage::Ellipse => vec![
            (0..128)
                .map(|i| {
                    let (s, c) = (std::f64::consts::TAU * f64::from(i) / 128.).sin_cos();
                    [0.5 + c * 0.5, 0.5 + s * 0.5]
                })
                .collect(),
        ],
        Coverage::Boolean(op, children) => {
            let [a, b] = (*children).map(|(t, c)| projected(rings(c), |p| t.parent(p)));
            overlay(a, b, op)
        }
        Coverage::Stamp(s) => {
            // Adjacent runs share an edge. Cancel those edges before transforming.
            let mut rows = Rings::new();
            let w = f64::from(s.width);
            let h = f64::from(s.height);
            for y in 0..s.height {
                let top = f64::from(y) / h;
                let bottom = f64::from(y + 1) / h;
                let mut start = None;
                for x in 0..=s.width {
                    if x < s.width
                        && s.pixel(Point::new(
                            ((f64::from(x) + 0.5) / w) as f32,
                            ((top + bottom) / 2.) as f32,
                        ))[3]
                            != 0
                    {
                        start.get_or_insert(f64::from(x) / w);
                    } else if let Some(left) = start.take() {
                        let right = f64::from(x) / w;
                        rows.push(vec![
                            [left, top],
                            [right, top],
                            [right, bottom],
                            [left, bottom],
                        ]);
                    }
                }
            }
            rows.simplify_shape(FillRule::EvenOdd)
                .into_iter()
                .flatten()
                .collect()
        }
    }
}

pub fn merge<'a>(
    items: impl IntoIterator<Item = (&'a Element, Coverage)>,
    op: BooleanOp,
) -> Result<(Aabb, Components), String> {
    let paths = items
        .into_iter()
        .map(|(e, c)| {
            projected(rings(c), |p| {
                rotate_about(
                    e.reflect_local(e.contour_point(p)),
                    e.bounds.center(),
                    e.rotation,
                )
            })
        })
        .reduce(|a, b| overlay(a, b, op))
        .ok_or("Select shapes to merge")?;
    let parts = paths
        .simplify_shape(FillRule::EvenOdd)
        .into_iter()
        .map(|part| {
            part.into_iter()
                .map(|ring| {
                    ring.into_iter()
                        .map(|[x, y]| Point::new(x as f32, y as f32))
                        .collect()
                })
                .collect()
        })
        .collect();
    fit(parts)
}

pub fn fit(mut parts: Components) -> Result<(Aabb, Components), String> {
    let points = parts
        .iter()
        .flatten()
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    let bounds = Aabb::from_points(&points)
        .filter(|b| b.size().is_positive())
        .ok_or("This operation would leave an empty shape")?;
    for p in parts.iter_mut().flatten().flatten() {
        *p = unit_point(bounds, *p);
    }
    Ok((bounds, parts))
}
