//! Tools, selection, and the pointer-gesture reducer.
//! Drawing and dragging snap in screen space to transformed paths, endpoints and contours.
//! Bézier handles preview point edits until release and share hit testing with the canvas.
//! Brush gestures subtract a swept vector area. The paint cache composites path shaders in layer order.
//! Bracketed L-systems produce editable vector parts with seekable growth and wind.
//! Animation keys can stretch height separately and replay timed outline and mirror events.
//! Alignment uses the rotated extents of each independent item.
//! Each group turns as one unit. Independent objects turn about their own pivots.
//! The contours module clips shapes and fits connected components in local coordinates.
//! Grouped members share one layout cell. Border clicks toggle the movable pivot controls.
//!
//! [`gesture`] is the pure interaction state machine: pointer events in,
//! board commands out. The shell adapts egui input to events and applies the
//! commands to the document.
//! Selected shapes switch between scaling and rotation on a stationary click.
//! The animation sampler evaluates gradient and custom shaders on fills and lines.
//! [Tutorials](tutorial) use the same timeline and shader programs for previews and goal checks.

pub mod align;
pub mod animation;
pub mod botany;
pub mod catalog;
pub mod connection;
pub mod contours;
pub mod decks;
pub mod gesture;
pub mod resize;
pub mod scenes;
pub mod shortcut;
mod snap;
pub mod templates;
pub mod tutorial;

use std::collections::BTreeSet;

use e6_scene::{Aabb, ElementId};

/// Board tools.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Pan,
    Pen,
    Bezier,
    Line,
    Eraser,
    Comment,
    Rect,
    Ellipse,
    Connector,
    Text,
    Sticky,
    Image,
    Frame,
}

/// A selection hit on any visible group member includes its siblings.
pub fn group_selection(elements: &[e6_scene::Element], ids: &[ElementId]) -> Vec<ElementId> {
    if ids.is_empty() {
        return Vec::new();
    }
    let ids = ids.iter().copied().collect::<BTreeSet<_>>();
    let groups = elements
        .iter()
        .filter(|e| ids.contains(&e.id))
        .filter_map(|e| e.group.as_deref())
        .collect::<BTreeSet<_>>();
    elements
        .iter()
        .filter(|e| {
            !e.hidden
                && (ids.contains(&e.id) || e.group.as_deref().is_some_and(|g| groups.contains(g)))
        })
        .map(|e| e.id)
        .collect()
}

pub fn selected_group_bounds<'a>(
    elements: &'a [e6_scene::Element],
    selection: &Selection,
) -> std::collections::BTreeMap<&'a str, Aabb> {
    let mut groups = std::collections::BTreeMap::new();
    for member in elements
        .iter()
        .filter(|e| !e.hidden && selection.contains(e.id))
    {
        if let Some(group) = member.group.as_deref()
            && let Some(bounds) = Aabb::from_points(&member.rotated_corners())
        {
            groups
                .entry(group)
                .and_modify(|b: &mut Aabb| *b = b.union(bounds))
                .or_insert(bounds);
        }
    }
    groups
}

pub fn group_bounds(elements: &[e6_scene::Element], member: &e6_scene::Element) -> Option<Aabb> {
    let group = member.group.as_deref()?;
    elements
        .iter()
        .filter(|e| !e.hidden && e.group.as_deref() == Some(group))
        .filter_map(|e| Aabb::from_points(&e.rotated_corners()))
        .reduce(Aabb::union)
}

/// The current selection: a set of element ids with stable ordering.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    ids: BTreeSet<ElementId>,
}

impl Selection {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add `id` if absent, remove it if present.
    pub fn toggle(&mut self, id: ElementId) {
        if !self.ids.remove(&id) {
            self.ids.insert(id);
        }
    }

    pub fn set(&mut self, ids: impl IntoIterator<Item = ElementId>) {
        self.ids.clear();
        self.ids.extend(ids);
    }

    pub fn clear(&mut self) {
        self.ids.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = ElementId> + '_ {
        self.ids.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn contains(&self, id: ElementId) -> bool {
        self.ids.contains(&id)
    }

    /// Union of member bounds, resolved through `bounds_of`. `None` while empty or when any
    /// member fails to resolve (a stale selection is surfaced, not silently shrunk).
    pub fn bounds(&self, bounds_of: impl Fn(ElementId) -> Option<Aabb>) -> Option<Aabb> {
        let mut acc: Option<Aabb> = None;
        for id in self.ids.iter().copied() {
            let b = bounds_of(id)?;
            acc = Some(match acc {
                Some(a) => a.union(b),
                None => b,
            });
        }
        acc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_scene::{Point, Size};

    fn id(raw: u64) -> ElementId {
        ElementId::from_raw(raw)
    }

    fn resolve(id: ElementId) -> Option<Aabb> {
        match id.raw() {
            1 => Some(Aabb::from_min_size(
                Point::new(0.0, 0.0),
                Size::new(10.0, 10.0),
            )),
            2 => Some(Aabb::from_min_size(
                Point::new(20.0, 5.0),
                Size::new(10.0, 10.0),
            )),
            _ => None,
        }
    }

    #[test]
    fn toggle_and_clear() {
        let mut sel = Selection::new();
        assert!(sel.is_empty());
        sel.toggle(id(1));
        sel.toggle(id(2));
        assert_eq!(sel.len(), 2);
        sel.toggle(id(2));
        assert_eq!(sel.iter().collect::<Vec<_>>(), vec![id(1)]);
        sel.clear();
        assert!(sel.is_empty());
    }

    #[test]
    fn bounds_unions_members_and_surfaces_stale_ids() {
        let mut sel = Selection::new();
        sel.set([id(1), id(2)]);
        let b = sel.bounds(resolve);
        assert_eq!(
            b,
            Some(Aabb::from_min_size(
                Point::new(0.0, 0.0),
                Size::new(30.0, 15.0)
            ))
        );

        sel.set([id(1), id(99)]);
        assert_eq!(
            sel.bounds(resolve),
            None,
            "stale selection must not silently shrink"
        );
    }
}
