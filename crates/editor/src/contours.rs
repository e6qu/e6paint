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
    if a.is_empty() || b.is_empty() {
        return match op {
            BooleanOp::Union | BooleanOp::Exclude if a.is_empty() => b,
            BooleanOp::Intersect => Vec::new(),
            _ => a,
        };
    }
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
    // Clipping can erase every vertex. Preserve the selection footprint
    // independently so an empty result still has a placement and handles.
    let mut result: Option<(Aabb, Rings)> = None;
    for (e, coverage) in items {
        let bounds = Aabb::from_points(&e.rotated_corners()).ok_or("Missing operand bounds")?;
        let path = projected(rings(coverage), |p| {
            rotate_about(
                e.reflect_local(e.contour_point(p)),
                e.bounds.center(),
                e.rotation,
            )
        });
        result = Some(match result {
            Some((area, paths)) => (area.union(bounds), overlay(paths, path, op)),
            None => (bounds, path),
        });
    }
    let (area, paths) = result.ok_or("Select shapes to merge")?;
    let parts: Components = paths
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
    fit_in(parts, Some(area))
}

pub fn fit(parts: Components) -> Result<(Aabb, Components), String> {
    fit_in(parts, None)
}

fn fit_in(mut parts: Components, selection: Option<Aabb>) -> Result<(Aabb, Components), String> {
    let ink = parts
        .iter()
        .flatten()
        .filter_map(|ring| Aabb::from_points(ring))
        .reduce(Aabb::union);
    let bounds = ink.or(selection).ok_or("Missing component vertices")?;
    if !bounds.size().is_positive() {
        return Err("Cannot fit a component without positive area".into());
    }
    for p in parts.iter_mut().flatten().flatten() {
        *p = unit_point(bounds, *p);
    }
    Ok((bounds, parts))
}
