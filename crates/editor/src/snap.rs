//! Contact snapping in screen points. A path's endpoints are stronger
//! targets than its interior. Projection uses the same segments as picking.
use crate::{
    Selection,
    gesture::{SNAP_THRESHOLD_PX, View},
};
use e6_scene::{Element, ElementId, ElementKind, Point, geom::rotate_about};

#[derive(Clone, Copy)]
struct Contact {
    endpoint: bool,
    distance: f32,
    point: Point,
    delta: Point,
}

fn world(e: &Element, p: Point) -> Point {
    rotate_about(e.reflect_local(p), e.bounds.center(), e.rotation)
}

fn nearest(
    elements: &[Element],
    from: &[Point],
    radius: f32,
    paths_only: bool,
    exclude: Option<ElementId>,
) -> Option<Contact> {
    let mut best: Option<Contact> = None;
    for e in elements.iter().rev() {
        let path = e.is_ink_path();
        if !e.paints_on_canvas()
            || exclude == Some(e.id)
            || (!path
                && (paths_only && e.contours().is_empty()
                    || !matches!(
                        e.kind,
                        ElementKind::Rect
                            | ElementKind::Ellipse
                            | ElementKind::Sector
                            | ElementKind::Sticky
                            | ElementKind::Comment
                    )))
        {
            continue;
        }
        let mut line = None;
        for &origin in from {
            let at = e.to_local(origin);
            let b = e.bounds;
            // The smooth interpolator's two controls can overshoot the
            // sample box by at most one sixth of its extent on either axis.
            let margin = if e.diagram.stroke_curve == e6_scene::StrokeCurve::Smooth {
                radius + b.size().width.max(b.size().height) / 6.
            } else {
                radius
            };
            if e.diagram.bend.is_none()
                && (at.x < b.min.x - margin
                    || at.x > b.max.x + margin
                    || at.y < b.min.y - margin
                    || at.y > b.max.y + margin)
            {
                continue;
            }
            let mut consider = |p: Point, endpoint: bool| {
                let distance = (at.x - p.x).hypot(at.y - p.y);
                if distance <= radius
                    && best.is_none_or(|old| {
                        (endpoint && !old.endpoint)
                            || (endpoint == old.endpoint && distance < old.distance)
                    })
                {
                    let point = world(e, p);
                    best = Some(Contact {
                        endpoint,
                        distance,
                        point,
                        delta: Point::new(point.x - origin.x, point.y - origin.y),
                    });
                }
            };
            let mut segment = |a: Point, b: Point| {
                let (x, y) = (b.x - a.x, b.y - a.y);
                let len = x * x + y * y;
                let t = (((at.x - a.x) * x + (at.y - a.y) * y) / len.max(f32::MIN_POSITIVE))
                    .clamp(0., 1.);
                consider(Point::new(a.x + t * x, a.y + t * y), false);
            };
            if path {
                let points = line.get_or_insert_with(|| e.path());
                for pair in points.windows(2) {
                    segment(pair[0], pair[1]);
                }
                if let (Some(a), Some(b)) = (points.first(), points.last()) {
                    consider(*a, true);
                    consider(*b, true);
                }
            } else if e.is_compound() {
                for ring in e.contours().iter().flatten() {
                    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                        segment(e.contour_point(*a), e.contour_point(*b));
                    }
                }
            } else {
                let polygon;
                let points = if e.kind == ElementKind::Sector {
                    &e.points
                } else {
                    polygon = e.diagram.form.polygon(e.bounds);
                    &polygon
                };
                for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
                    segment(*a, *b);
                }
            }
        }
    }
    best
}

pub(crate) fn point(
    elements: &[Element],
    at: Point,
    view: View,
    exclude: Option<ElementId>,
    paths_only: bool,
) -> Option<Point> {
    if view.free {
        return None;
    }
    nearest(
        elements,
        &[at],
        SNAP_THRESHOLD_PX / view.zoom.max(0.01),
        paths_only,
        exclude,
    )
    .map(|s| s.point)
}

/// Retain the rigid translation of a selection. Never move individual
/// members or alter control points to satisfy competing snap targets.
pub(crate) fn translation(
    elements: &[Element],
    selection: &Selection,
    delta: Point,
    zoom: f32,
) -> Option<(Point, Point)> {
    if selection.len() != 1 {
        return None;
    }
    let e = elements.iter().find(|e| selection.contains(e.id))?;
    let path = e.is_ink_path();
    let mut probes = Vec::new();
    if path {
        let points = e.path();
        probes.extend([world(e, *points.first()?), world(e, *points.last()?)]);
    } else if matches!(
        e.kind,
        ElementKind::Rect | ElementKind::Ellipse | ElementKind::Sticky
    ) {
        let corners = e.rotated_corners();
        if e.diagram.form == e6_scene::Form::Rectangle && !e.is_compound() {
            probes.extend(corners);
        }
        for side in e6_scene::Side::ALL {
            if let Some(p) = e.attachment_port(side) {
                probes.push(p);
            }
        }
    }
    if probes.is_empty() {
        return None;
    }
    for p in &mut probes {
        p.x += delta.x;
        p.y += delta.y;
    }
    let hit = nearest(
        elements,
        &probes,
        SNAP_THRESHOLD_PX / zoom.max(0.01),
        !path,
        Some(e.id),
    )?;
    Some((hit.delta, hit.point))
}
