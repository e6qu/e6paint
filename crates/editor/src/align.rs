//! Alignment and distribution math over a multi-selection.
//!
//! Pure: callers hand in `(id, bounds)` pairs and get back per-id translation deltas to
//! apply (the document's `translate` moves point payloads together with bounds).

use e6_scene::{Aabb, ElementId, Point};

/// Selections store member IDs. A group occupies one layout cell and each
/// member receives the same translation, even when its own axes are rotated.
#[derive(Debug)]
pub struct Item {
    pub bounds: Aabb,
    pub members: Vec<ElementId>,
}

pub fn align_items(
    items: &[Item],
    mode: AlignMode,
) -> Result<Vec<(ElementId, Point)>, &'static str> {
    if items.len() < min_selection(mode) {
        return Err(if min_selection(mode) == 3 {
            "Select at least three separate objects or groups to distribute"
        } else {
            "Select at least two separate objects or groups to align"
        });
    }
    let bounds = items
        .iter()
        .map(|item| (item, item.bounds))
        .collect::<Vec<_>>();
    Ok(compute_deltas(&bounds, mode)
        .into_iter()
        .flat_map(|(item, delta)| item.members.iter().map(move |&id| (id, delta)))
        .collect())
}

pub fn items<'a>(selected: impl Iterator<Item = &'a e6_scene::Element>) -> Vec<Item> {
    let mut groups = std::collections::BTreeMap::new();
    let mut items: Vec<Item> = Vec::new();
    for e in selected {
        let corners = e.rotated_corners();
        let bounds = corners.iter().fold(
            Aabb {
                min: corners[0],
                max: corners[0],
            },
            |b, p| b.union(Aabb { min: *p, max: *p }),
        );
        if let Some(tag) = &e.group {
            let slot = *groups.entry(tag).or_insert(items.len());
            if let Some(item) = items.get_mut(slot) {
                item.bounds = item.bounds.union(bounds);
                item.members.push(e.id);
                continue;
            }
        }
        items.push(Item {
            bounds,
            members: vec![e.id],
        });
    }
    items
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub rows: usize,
    pub columns: usize,
    pub gap: u32,
}

impl Grid {
    /// Fill left to right, reserving at least one object for each remaining row.
    pub fn row_lengths(self, count: usize) -> impl Iterator<Item = usize> {
        let mut left = count;
        (0..self.rows).map(move |row| {
            let n = self.columns.min(left.saturating_sub(self.rows - row - 1));
            left -= n;
            n
        })
    }

    pub fn deltas(self, items: &[Item]) -> Result<Vec<(ElementId, Point)>, &'static str> {
        let count = items.len();
        if count < 2 {
            return Err("Select at least two separate objects or groups");
        }
        if !(1..=count).contains(&self.columns)
            || !(1..=count).contains(&self.rows)
            || self.rows < count.div_ceil(self.columns)
        {
            return Err("Choose enough rows and columns for the selection");
        }
        let bounds = items
            .iter()
            .map(|item| item.bounds)
            .reduce(Aabb::union)
            .ok_or("Empty grid")?;
        let (width, height) = items.iter().fold((0_f32, 0_f32), |(w, h), item| {
            let size = item.bounds.size();
            (w.max(size.width), h.max(size.height))
        });
        let mut sorted: Vec<_> = items.iter().collect();
        sorted.sort_by(|a, b| a.bounds.center().y.total_cmp(&b.bounds.center().y));
        let mut rest = sorted.as_mut_slice();
        let mut deltas = Vec::new();
        let gap = self.gap as f32;
        for (row, len) in self.row_lengths(count).enumerate() {
            let (line, tail) = rest.split_at_mut(len);
            rest = tail;
            line.sort_by(|a, b| a.bounds.center().x.total_cmp(&b.bounds.center().x));
            for (col, item) in line.iter().enumerate() {
                let c = item.bounds.center();
                let delta = Point::new(
                    bounds.min.x + width * 0.5 + col as f32 * (width + gap) - c.x,
                    bounds.min.y + height * 0.5 + row as f32 * (height + gap) - c.y,
                );
                deltas.extend(item.members.iter().map(|&id| (id, delta)));
            }
        }
        Ok(deltas)
    }
}

/// How to arrange the selection inside its union bounds.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignMode {
    Left,
    CenterH,
    Right,
    Top,
    CenterV,
    Bottom,
    DistributeH,
    DistributeV,
    EqualGapsH,
    EqualGapsV,
}

/// Minimum selection size for a mode to be meaningful.
pub fn min_selection(mode: AlignMode) -> usize {
    match mode {
        AlignMode::DistributeH
        | AlignMode::DistributeV
        | AlignMode::EqualGapsH
        | AlignMode::EqualGapsV => 3,
        _ => 2,
    }
}

/// Translation deltas realizing `mode` over `items`.
///
/// Align against the selection bounds. Distribute centers between the two
/// outer centers, or leave equal clear gaps between adjacent edges. In gap
/// mode overlapping items may require expanding the span from its start.
pub fn compute_deltas<T: Copy>(items: &[(T, Aabb)], mode: AlignMode) -> Vec<(T, Point)> {
    if items.len() < min_selection(mode) {
        return Vec::new();
    }
    let mut bounds_iter = items.iter().map(|(_, bounds)| *bounds);
    let Some(first) = bounds_iter.next() else {
        return Vec::new();
    };
    let union = bounds_iter.fold(first, Aabb::union);
    match mode {
        AlignMode::Left => shift_each(items, |b| Point::new(union.min.x - b.min.x, 0.0)),
        AlignMode::Right => shift_each(items, |b| Point::new(union.max.x - b.max.x, 0.0)),
        AlignMode::CenterH => shift_each(items, |b| {
            Point::new(
                (union.min.x + union.max.x) * 0.5 - (b.min.x + b.max.x) * 0.5,
                0.0,
            )
        }),
        AlignMode::Top => shift_each(items, |b| Point::new(0.0, union.min.y - b.min.y)),
        AlignMode::Bottom => shift_each(items, |b| Point::new(0.0, union.max.y - b.max.y)),
        AlignMode::CenterV => shift_each(items, |b| {
            Point::new(
                0.0,
                (union.min.y + union.max.y) * 0.5 - (b.min.y + b.max.y) * 0.5,
            )
        }),
        AlignMode::DistributeH => distribute(items, true, false),
        AlignMode::DistributeV => distribute(items, false, false),
        AlignMode::EqualGapsH => distribute(items, true, true),
        AlignMode::EqualGapsV => distribute(items, false, true),
    }
}

fn shift_each<T: Copy>(items: &[(T, Aabb)], delta: impl Fn(&Aabb) -> Point) -> Vec<(T, Point)> {
    items
        .iter()
        .map(|(id, bounds)| (*id, delta(bounds)))
        .collect()
}

fn distribute<T: Copy>(items: &[(T, Aabb)], horizontal: bool, gaps: bool) -> Vec<(T, Point)> {
    let axis = |p: Point| f64::from(if horizontal { p.x } else { p.y });
    let midpoint = |b: Aabb| (axis(b.min) + axis(b.max)) * 0.5;
    let length = |b: Aabb| axis(b.max) - axis(b.min);
    let mut sorted = items.to_vec();
    // Stable order breaks ties between coincident objects by layer order.
    sorted.sort_by(|a, b| midpoint(a.1).total_cmp(&midpoint(b.1)));
    let last = sorted.len() - 1;
    let start = sorted[0].1;
    let end = sorted[last].1;
    let (mut cursor, step) = if gaps {
        let occupied = sorted.iter().map(|(_, b)| length(*b)).sum::<f64>();
        let free = axis(end.max) - axis(start.min) - occupied;
        (axis(start.min), free.max(0.) / last as f64)
    } else {
        (
            midpoint(start),
            (midpoint(end) - midpoint(start)) / last as f64,
        )
    };
    sorted
        .into_iter()
        .enumerate()
        .map(|(i, (id, b))| {
            let delta = if gaps {
                let d = cursor - axis(b.min);
                cursor += length(b) + step;
                d
            } else if i == 0 || i == last {
                0.
            } else {
                cursor + step * i as f64 - midpoint(b)
            } as f32;
            (
                id,
                if horizontal {
                    Point::new(delta, 0.)
                } else {
                    Point::new(0., delta)
                },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: u64) -> ElementId {
        ElementId::from_raw(raw)
    }

    fn box_at(x: f32, y: f32) -> Aabb {
        use e6_scene::Size;
        Aabb::from_min_size(Point::new(x, y), Size::new(10.0, 10.0))
    }

    fn items() -> Vec<(ElementId, Aabb)> {
        vec![
            (id(1), box_at(0.0, 0.0)),
            (id(2), box_at(50.0, 20.0)),
            (id(3), box_at(100.0, 5.0)),
        ]
    }

    fn delta_for(
        deltas: &[(ElementId, Point)],
        raw: u64,
    ) -> Result<Point, Box<dyn std::error::Error>> {
        Ok(deltas
            .iter()
            .find(|(candidate, _)| candidate.raw() == raw)
            .map(|(_, delta)| *delta)
            .ok_or("id present in deltas")?)
    }

    #[test]
    fn too_few_items_yield_no_deltas() {
        let two = &items()[..2];
        assert!(compute_deltas(two, AlignMode::DistributeH).is_empty());
        assert!(compute_deltas::<ElementId>(&[], AlignMode::Left).is_empty());
    }

    #[test]
    fn align_left_moves_every_min_to_the_union_left() -> Result<(), Box<dyn std::error::Error>> {
        let deltas = compute_deltas(&items(), AlignMode::Left);
        assert_eq!(delta_for(&deltas, 1)?, Point::ZERO);
        assert_eq!(delta_for(&deltas, 2)?, Point::new(-50.0, 0.0));
        assert_eq!(delta_for(&deltas, 3)?, Point::new(-100.0, 0.0));
        Ok(())
    }

    #[test]
    fn align_top_moves_every_min_to_the_union_top() -> Result<(), Box<dyn std::error::Error>> {
        let deltas = compute_deltas(&items(), AlignMode::Top);
        assert_eq!(delta_for(&deltas, 2)?, Point::new(0.0, -20.0));
        assert_eq!(delta_for(&deltas, 3)?, Point::new(0.0, -5.0));
        Ok(())
    }

    #[test]
    fn distribute_h_spreads_centers_evenly() -> Result<(), Box<dyn std::error::Error>> {
        let deltas = compute_deltas(&items(), AlignMode::DistributeH);
        // Sorted by center: id1 @5, id2 @55, id3 @105 — already even, so only zero moves.
        assert_eq!(delta_for(&deltas, 1)?, Point::ZERO);
        assert_eq!(delta_for(&deltas, 2)?, Point::ZERO);
        assert_eq!(delta_for(&deltas, 3)?, Point::ZERO);

        // Bunched middle: centers 5, 25, 105 → middle target 55 → +30.
        let bunched = vec![
            (id(1), box_at(0.0, 0.0)),
            (id(2), box_at(20.0, 0.0)),
            (id(3), box_at(100.0, 0.0)),
        ];
        let deltas = compute_deltas(&bunched, AlignMode::DistributeH);
        assert_eq!(delta_for(&deltas, 2)?, Point::new(30.0, 0.0));
        Ok(())
    }

    #[test]
    fn equal_gaps_expand_an_overlapping_stack_in_stable_order() {
        let stack = [
            (id(2), box_at(5., 7.)),
            (id(1), box_at(5., 7.)),
            (id(3), box_at(5., 7.)),
        ];
        assert_eq!(
            compute_deltas(&stack, AlignMode::EqualGapsV),
            [
                (id(2), Point::ZERO),
                (id(1), Point::new(0., 10.)),
                (id(3), Point::new(0., 20.))
            ]
        );
    }

    #[test]
    fn distribute_v_orders_by_center() -> Result<(), Box<dyn std::error::Error>> {
        // Vertical centers: id1 @5, id3 @10, id2 @25 — id3 is the middle, moved to 15.
        let deltas = compute_deltas(&items(), AlignMode::DistributeV);
        assert_eq!(delta_for(&deltas, 1)?, Point::ZERO);
        assert_eq!(delta_for(&deltas, 3)?, Point::new(0.0, 5.0));
        assert_eq!(delta_for(&deltas, 2)?, Point::ZERO);
        Ok(())
    }
}

/// The outcome of one alignment-snap pass: the snap **corrections** to add to
/// the drag delta (zero when nothing snapped) plus the world coordinates of
/// the guide lines to draw (vertical guides are x values).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SnapResult {
    pub dx: f32,
    pub dy: f32,
    pub guides_x: Vec<f32>,
    pub guides_y: Vec<f32>,
}

/// Miro-style snapping: while dragging `moving` by `(dx, dy)`, align its center
/// or edges to any other bounds' center/edges within `threshold` (screen px
/// converted to world units by the caller). One guide per axis — the nearest.
/// Returns only the corrections: the caller applies them with `dx += result.dx`.
pub fn snap_delta(moving: Aabb, others: &[Aabb], dx: f32, dy: f32, threshold: f32) -> SnapResult {
    let mut result = SnapResult::default();

    let moving_center_x = moving.center().x + dx;
    let moving_center_y = moving.center().y + dy;
    let moving_left = moving.min.x + dx;
    let moving_right = moving.max.x + dx;
    let moving_top = moving.min.y + dy;
    let moving_bottom = moving.max.y + dy;

    let mut best_x: Option<(f32, f32, f32)> = None; // (|delta|, snap_dx, guide_x)
    let mut best_y: Option<(f32, f32, f32)> = None;

    for other in others {
        let center_x = other.center().x;
        for (moving_edge, other_edge) in [
            (moving_center_x, center_x),
            (moving_left, other.min.x),
            (moving_right, other.max.x),
            (moving_center_x, other.min.x),
            (moving_center_x, other.max.x),
            // Adjacent edges: the classic "snap flush against" case.
            (moving_right, other.min.x),
            (moving_left, other.max.x),
        ] {
            let delta = other_edge - moving_edge;
            if delta.abs() <= threshold && best_x.is_none_or(|(best, _, _)| delta.abs() < best) {
                best_x = Some((delta.abs(), delta, other_edge));
            }
        }

        let center_y = other.center().y;
        for (moving_edge, other_edge) in [
            (moving_center_y, center_y),
            (moving_top, other.min.y),
            (moving_bottom, other.max.y),
            (moving_center_y, other.min.y),
            (moving_center_y, other.max.y),
            (moving_bottom, other.min.y),
            (moving_top, other.max.y),
        ] {
            let delta = other_edge - moving_edge;
            if delta.abs() <= threshold && best_y.is_none_or(|(best, _, _)| delta.abs() < best) {
                best_y = Some((delta.abs(), delta, other_edge));
            }
        }
    }

    if let Some((_, snap, guide)) = best_x {
        result.dx += snap;
        result.guides_x.push(guide);
    }
    if let Some((_, snap, guide)) = best_y {
        result.dy += snap;
        result.guides_y.push(guide);
    }
    result
}

#[cfg(test)]
mod snap_tests {
    use super::*;

    fn rect(x: f32, y: f32) -> Aabb {
        Aabb::from_min_size(Point::new(x, y), e6_scene::Size::new(100.0, 80.0))
    }

    #[test]
    fn centers_snap_within_threshold() {
        // dx=4 lands the moving center at 54; the other's center is at 54:
        // already aligned, so the correction is zero.
        let moving = rect(0.0, 0.0);
        let others = [rect(4.0, 30.0)];
        let result = snap_delta(moving, &others, 4.0, 0.0, 6.0);
        assert_eq!(result.dx, 0.0, "already aligned: no extra snap");
        assert_eq!(result.guides_x, vec![54.0]);
        assert!(result.guides_y.is_empty());
    }

    #[test]
    fn beyond_threshold_no_snap() {
        let moving = rect(0.0, 0.0);
        let others = [rect(120.0, 0.0)];
        let result = snap_delta(moving, &others, 4.0, 0.0, 6.0);
        assert_eq!(result.dx, 0.0);
        assert!(result.guides_x.is_empty());
    }

    #[test]
    fn edges_snap_and_both_axes_independent() {
        // dx=0 puts the moving right edge at 100; the other's left edge is at 96
        // (4 px away): snaps so the edges touch.
        let moving = rect(0.0, 0.0);
        let others = [rect(96.0, 500.0)];
        let result = snap_delta(moving, &others, 0.0, 0.0, 6.0);
        assert_eq!(result.dx, -4.0);
        assert_eq!(result.guides_x, vec![96.0]);
    }

    #[test]
    fn nearest_candidate_wins() {
        // dx=3 lands the moving center at 53; candidates at 54 and 56: 54 wins
        // with a +1 correction.
        let moving = rect(0.0, 0.0);
        let others = [rect(4.0, 0.0), rect(6.0, 0.0)];
        let result = snap_delta(moving, &others, 3.0, 0.0, 6.0);
        assert_eq!(result.dx, 1.0);
        assert_eq!(result.guides_x, vec![54.0]);
    }

    #[test]
    fn corrections_never_exceed_the_threshold() {
        // The correction must stay bounded even when the candidate list is
        // dense — a snap can never overtake the drag.
        let moving = rect(0.0, 0.0);
        let others = [rect(4.0, 0.0), rect(8.0, 0.0), rect(2.0, 0.0)];
        let result = snap_delta(moving, &others, 5.0, 0.0, 6.0);
        assert!(
            result.dx.abs() <= 6.0,
            "correction {} exceeds threshold",
            result.dx
        );
    }
}
