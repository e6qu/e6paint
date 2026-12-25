//! Closed Boolean contours can reverse direction within a fraction of a degree.
//! Limit joins in screen space, after rotation and rounding to display precision.
use egui::{Mesh, Pos2, Stroke, epaint::tessellator::Path};

pub(super) fn stroke_mesh(mut points: Vec<Pos2>, stroke: Stroke, feather: f32) -> Mesh {
    points.dedup();
    if points.first() == points.last() {
        points.pop();
    }
    let mut mesh = Mesh::default();
    let n = points.len();
    if n < 2 {
        return mesh;
    }
    let mut path = Path::default();
    path.reserve(n);
    let mut incoming = (points[0] - points[n - 1]).normalized().rot90();
    for (i, &p) in points.iter().enumerate() {
        let outgoing = (points[(i + 1) % n] - p).normalized().rot90();
        let bisector = (incoming + outgoing) * 0.5;
        let length_sq = bisector.length_sq();
        // Keep ordinary miters up to twice the half-width. A bevel at tighter
        // turns cannot shoot past the tip, even when the normals cancel.
        if length_sq >= 0.25 {
            path.add_point(p, bisector / length_sq);
        } else {
            path.add_point(p, incoming);
            path.add_point(p, outgoing);
        }
        incoming = outgoing;
    }
    path.stroke_closed(feather, &stroke.into(), &mut mesh);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, pos2, vec2};

    #[test]
    fn narrow_rotated_tips_and_repeated_points_have_bounded_joins() {
        for dy in [0., 0.0001, 0.2, 1.] {
            let origin = pos2(430., 280.);
            let tip = origin + vec2(150., 70.);
            let points = vec![origin, tip, tip, origin + vec2(0., dy), origin];
            let mesh = stroke_mesh(points.clone(), Stroke::new(10., Color32::RED), 1.);
            assert!(!mesh.indices.is_empty());
            for v in mesh.vertices {
                assert!(points.iter().any(|p| p.distance(v.pos) <= 11.));
            }
        }
        assert!(
            stroke_mesh(vec![Pos2::ZERO; 4], Stroke::NONE, 1.)
                .vertices
                .is_empty()
        );
    }
}
