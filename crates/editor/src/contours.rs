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

pub(crate) fn rings(coverage: Coverage) -> Rings {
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

/// Normalize font winding into separate components before measuring ink.
pub fn glyph(outlines: Vec<Vec<Point>>) -> Result<(Aabb, Components), String> {
    let rings: Rings = outlines
        .into_iter()
        .map(|r| {
            r.into_iter()
                .map(|p| [f64::from(p.x), f64::from(p.y)])
                .collect()
        })
        .collect();
    let parts = rings
        .simplify_shape(FillRule::NonZero)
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

/// A round swept disk, computed once per gesture in board coordinates.
pub struct Brush {
    bounds: Aabb,
    ink: Rings,
}

fn ribbon(points: &[[f64; 2]], width: f32, closed: bool) -> Rings {
    use i_overlay::mesh::float::{
        stroke::offset::StrokeOffset,
        style::{LineCap, LineJoin, StrokeStyle},
    };
    let style = StrokeStyle::new(f64::from(width))
        .start_cap(LineCap::Round(0.2))
        .end_cap(LineCap::Round(0.2))
        .line_join(LineJoin::Round(0.2));
    points.stroke(style, closed).into_iter().flatten().collect()
}

/// Expand centerlines and arrowheads in local units before the Boolean
/// operation. The intermediate rings are independent of zoom and pixel grids.
pub fn ink_coverage(
    e: &Element,
    markers: Vec<(e6_scene::Tip, Vec<Point>)>,
    labels: Vec<Vec<Point>>,
) -> Coverage {
    let vertices = |path: &[Point]| {
        path.iter()
            .map(|p| [f64::from(p.x), f64::from(p.y)])
            .collect::<Vec<_>>()
    };
    let mut paths = Vec::new();
    if e.is_ink_path() {
        paths = ribbon(&vertices(&e.path()), e.stroke_width, false);
        for (tip, polygon) in markers {
            let points = vertices(&polygon);
            let ink = if tip == e6_scene::Tip::Open {
                ribbon(&points, e.stroke_width, false)
            } else {
                vec![points]
            };
            paths = overlay(paths, ink, BooleanOp::Union);
        }
    }
    if !labels.is_empty() {
        let glyphs = labels
            .iter()
            .map(|r| vertices(r))
            .collect::<Vec<_>>()
            .simplify_shape(FillRule::NonZero);
        paths = overlay(
            paths,
            glyphs.into_iter().flatten().collect(),
            BooleanOp::Union,
        );
    }
    let rings = paths
        .into_iter()
        .map(|r| {
            r.into_iter()
                .map(|[x, y]| unit_point(e.bounds, Point::new(x as f32, y as f32)))
                .collect()
        })
        .collect();
    Coverage::Contours(vec![rings])
}

fn padded(mut bounds: Aabb, amount: f32) -> Aabb {
    bounds.min.x -= amount;
    bounds.min.y -= amount;
    bounds.max.x += amount;
    bounds.max.y += amount;
    bounds
}

impl Brush {
    pub fn new(points: &[Point], width: f32) -> Result<Self, String> {
        let bounds = Aabb::from_points(points).ok_or("An eraser needs at least one sample")?;
        if !(0.5..=1024.).contains(&width)
            || points.len() > 65536
            || points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite())
        {
            return Err("Use a brush 0.5–1024 units wide with up to 65536 finite points".into());
        }
        let bounds = padded(bounds, width * 0.5);
        let ink = if points.iter().all(|p| *p == points[0]) {
            projected(rings(Coverage::Ellipse), |p| {
                Point::new(bounds.min.x + width * p.x, bounds.min.y + width * p.y)
            })
        } else {
            ribbon(
                &points
                    .iter()
                    .map(|p| [f64::from(p.x), f64::from(p.y)])
                    .collect::<Vec<_>>(),
                width,
                false,
            )
        };
        if ink.is_empty() {
            return Err("Brush path is too small to represent".into());
        }
        Ok(Self { bounds, ink })
    }

    pub fn near(&self, e: &Element) -> bool {
        Aabb::from_points(&e.rotated_corners())
            .is_some_and(|b| padded(b, e.stroke_width).intersects(self.bounds))
    }

    /// Keep the original local coordinate system for surviving paint, including
    /// shader coordinates, mirrored operands and a rotation around a custom pivot.
    pub fn cut(
        &self,
        e: &Element,
        coverage: Option<Coverage>,
        outline_only: bool,
    ) -> Option<(Aabb, Components)> {
        let cutter = projected(self.ink.clone(), |p| e.to_local(p));
        let ink = if let Some(c) = coverage {
            let shape = projected(rings(c), |p| e.contour_point(p));
            if outline_only {
                shape.iter().fold(Vec::new(), |a, r| {
                    overlay(a, ribbon(r, e.stroke_width, true), BooleanOp::Union)
                })
            } else {
                shape
            }
        } else {
            let path = e.path();
            let samples = path
                .iter()
                .map(|p| [f64::from(p.x), f64::from(p.y)])
                .collect::<Vec<_>>();
            ribbon(&samples, e.stroke_width, false)
        };
        if ink.is_empty()
            || ink
                .overlay(&cutter, OverlayRule::Intersect, FillRule::EvenOdd)
                .is_empty()
        {
            return None;
        }
        let bounds = if outline_only {
            padded(e.bounds, e.stroke_width * 0.5)
        } else {
            e.bounds
        };
        let parts = ink
            .overlay(&cutter, OverlayRule::Difference, FillRule::EvenOdd)
            .into_iter()
            .map(|part| {
                part.into_iter()
                    .map(|ring| {
                        ring.into_iter()
                            .map(|[x, y]| {
                                let p = unit_point(bounds, Point::new(x as f32, y as f32));
                                Point::new(p.x.clamp(0., 1.), p.y.clamp(0., 1.))
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect();
        Some((bounds, parts))
    }
}
