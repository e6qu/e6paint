//! The pointer-gesture reducer: a pure state machine from pointer events to
//! board commands.
//!
//! The shell (egui adapter) translates frame-level input into
//! [`PointerEvent`]s, feeds them to [`step`] with a read-only element list,
//! and applies the returned [`Command`]s to the document. All decision logic
//! — hit-testing, selection changes, snapping, draft lifecycles, slop
//! thresholds — lives here, free of egui and of document mutation, so
//! interaction behavior is table-driven and property testable.
//! Handle hit testing uses the same selection frame as the shell's overlay.

use crate::{Selection, Tool, resize};
use e6_scene::{Aabb, Anchor, Element, ElementId, ElementKind, Point, ResizeOrigin, Size};
use std::collections::{BTreeMap, BTreeSet};

/// Screen-pixel movement below which a press-release counts as a click.
pub const CLICK_SLOP_PX: f32 = 4.0;
/// Screen-pixel distance before a pen sample is recorded.
pub const PEN_SAMPLE_PX: f32 = 3.0;
/// Screen-pixel reach of the alignment-snap correction.
pub const SNAP_THRESHOLD_PX: f32 = 6.0;
/// Screen-pixel radius of a resize handle's grab zone.
pub const GRAB_PX: f32 = 10.0;
/// Ink color for strokes, shape outlines, and placed text.
pub use e6_scene::paint::DEFAULT_INK as INK;
/// Sticky note fill.
pub const STICKY_FILL: u32 = 0xFFF7_E97B;
/// Default world-unit sizes for placed text and sticky notes.
pub const TEXT_PLACE_SIZE: f32 = 240.0;
pub const STICKY_SIZE: f32 = 180.0;
/// Default world-unit width for placed frames.
pub const FRAME_SIZE: f32 = 640.0;

/// One pointer transition, already converted to world coordinates.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    /// A press began at `at` (the true press origin, not a later position).
    Press { at: Point },
    /// The pointer moved while a press was held.
    Move { at: Point },
    /// The press ended; `at` is the release position.
    Release { at: Point },
    /// A rapid second press over the same spot.
    DoubleClick { at: Point },
}

/// Per-step read-only context: the viewport facts gestures need.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub zoom: f32,
    /// Shift is held: clicks add to / remove from the selection.
    pub shift: bool,
    pub free: bool,
    pub centered: bool,
    /// The pen tool's ink color and stroke width.
    pub pen_color: u32,
    pub pen_width: f32,
    pub fill: u32,
    pub sticky: u32,
}

/// In-progress gesture bookkeeping. Everything here is derivable from the
/// event history, which is what makes the reducer testable.
#[derive(Debug, Default)]
pub struct GestureState {
    pub tool: Tool,
    pub drag: Option<Drag>,
    pub resize: Option<ResizeGesture>,
    pub bezier: Option<BezierDrag>,
    pub rotate: Option<ElementId>,
    pub multi_rotation: Option<SelectionRotation>,
    pub pivot_drag: Option<(ElementId, Point)>,
    pub marquee: Option<Marquee>,
    pub draft: Option<Draft>,
    /// Raw press for placement, or the last unsnapped sample for a selection drag.
    pub press: Option<Point>,
    /// World x positions of the active vertical alignment guides.
    pub guides_x: Vec<f32>,
    /// World y positions of the active horizontal alignment guides.
    pub guides_y: Vec<f32>,
    pub snap_point: Option<Point>,
}

/// The angle is a common delta. Only actual groups have a temporary
/// center. Loose objects read their saved local pivot on every edit.
#[derive(Clone, Debug)]
pub struct SelectionRotation {
    pub members: Selection,
    pub groups: BTreeMap<String, Point>,
    pub angle: f32,
}

impl SelectionRotation {
    pub fn new(elements: &[Element], selection: &Selection) -> Self {
        let mut state = Self {
            members: selection.clone(),
            groups: BTreeMap::new(),
            angle: 0.,
        };
        state.place_groups(elements, None);
        state
    }

    pub fn place_groups(&mut self, elements: &[Element], fraction: Option<Point>) {
        let p = fraction.unwrap_or(Point::new(0.5, 0.5));
        self.groups = crate::selected_group_bounds(elements, &self.members)
            .into_iter()
            .map(|(key, b)| {
                (
                    key.to_owned(),
                    Point::new(
                        b.min.x + b.size().width * p.x,
                        b.min.y + b.size().height * p.y,
                    ),
                )
            })
            .collect();
    }

    pub fn center(&self, e: &Element) -> Point {
        let group = e
            .group
            .as_ref()
            .and_then(|key| self.groups.get(key))
            .copied();
        group.unwrap_or_else(|| e.rotation_center())
    }
}

impl GestureState {
    /// Use the same representative and location for painting, dragging and API reads.
    pub fn rotation_pivots(
        &self,
        elements: &[Element],
        selection: &Selection,
    ) -> Vec<(ElementId, Point)> {
        if self.rotation_owner(selection).is_none() {
            return vec![];
        }
        let mut groups = BTreeSet::new();
        elements
            .iter()
            .filter(|e| selection.contains(e.id) && !e.locked && !e.hidden)
            .filter(|e| e.group.as_deref().is_none_or(|key| groups.insert(key)))
            .map(|e| {
                (
                    e.id,
                    self.multi_rotation
                        .as_ref()
                        .map_or_else(|| e.rotation_center(), |m| m.center(e)),
                )
            })
            .collect()
    }

    pub fn rotation_owner(&self, selection: &Selection) -> Option<ElementId> {
        self.rotate.filter(|id| {
            selection.contains(*id)
                && match &self.multi_rotation {
                    Some(m) => m.members.iter().eq(selection.iter()),
                    None => selection.len() == 1,
                }
        })
    }

    pub fn show_rotation(&mut self, elements: &[Element], selection: &Selection) {
        self.rotate = selection.iter().next();
        self.multi_rotation =
            (selection.len() > 1).then(|| SelectionRotation::new(elements, selection));
    }

    pub fn end_rotation(&mut self) {
        self.rotate = None;
        self.multi_rotation = None;
        self.pivot_drag = None;
    }
}

/// An element move in progress.
#[derive(Debug, Clone, Copy)]
pub struct Drag {
    /// Anchor after snapping, so small pointer deltas accumulate past a guide.
    pub last: Point,
}

/// A handle resize in progress.
#[derive(Debug, Clone)]
pub struct ResizeGesture {
    pub handle: resize::ResizeHandle,
    pub start_angle: Option<f32>,
    pub original: Aabb,
    pub rotation: f32,
    pub anchor: Point,
    /// Keeps the grabbed edge at the same offset from the pointer.
    pub grab_offset: Point,
    /// Original bounds per selected element, in selection order.
    pub members: Vec<(ElementId, ResizeOrigin)>,
}

/// A rubber-band selection in progress.
#[derive(Debug, Clone, Copy)]
pub struct Marquee {
    additive: bool,
    pub start: Point,
    pub end: Point,
}

impl Marquee {
    pub fn bounds(&self) -> Aabb {
        Aabb::from_two_points(self.start, self.end)
    }
}

/// A creation gesture in progress.
#[derive(Debug, Clone)]
pub enum Draft {
    Pen {
        points: Vec<Point>,
        last: Point,
    },
    Shape {
        kind: ElementKind,
        start: Point,
        end: Point,
    },
    Connector {
        anchors: [Option<Anchor>; 2],
        editing: Option<(ElementId, bool)>,
        start: Point,
        end: Point,
    },
}

/// A pure mutation the shell applies to the document or selection.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    SetBezier {
        id: ElementId,
        points: [Point; 4],
    },
    SetPivot {
        id: ElementId,
        pivot: Point,
    },
    RotateSelection {
        delta: f32,
    },
    SetRotation {
        id: ElementId,
        angle: f32,
    },
    Translate {
        id: ElementId,
        dx: f32,
        dy: f32,
    },
    SetGeometry {
        origin: ResizeOrigin,
        id: ElementId,
        bounds: Aabb,
    },
    InsertShape {
        kind: ElementKind,
        bounds: Aabb,
        fill: u32,
        stroke: u32,
        stroke_width: f32,
    },
    InsertStroke {
        bounds: Aabb,
        points: Vec<Point>,
        color: u32,
        width: f32,
    },
    Grow(Anchor),
    Reconnect {
        id: ElementId,
        points: [Point; 2],
        anchors: [Option<Anchor>; 2],
    },
    InsertConnector {
        arrow: bool,
        anchors: [Option<Anchor>; 2],
        start: Point,
        end: Point,
    },
    InsertPlaced {
        kind: ElementKind,
        bounds: Aabb,
        fill: u32,
        font: f32,
        name: String,
        stroke: Option<(u32, f32)>,
    },
    Erase {
        points: Vec<Point>,
        width: f32,
    },
    Select(Vec<ElementId>),
    ToggleSelect(ElementId),
    ClearSelection,
    /// Select the document element the shell just inserted.
    SelectInserted,
    BeginEditing(ElementId),
    /// Open the inline editor on the just-inserted element.
    BeginEditingInserted,
    ReattachSelectionToFrames,
    Commit,
}

/// One reducer step: fold an event into the state and return the commands it
/// implies. `elements` is the read-only board; `selection` the current
/// selection, which this function never mutates directly — it returns
/// commands instead.
pub fn step(
    state: &mut GestureState,
    elements: &[Element],
    selection: &Selection,
    view: View,
    event: PointerEvent,
) -> Vec<Command> {
    state.snap_point = None;
    if matches!(state.draft, Some(Draft::Connector { .. })) {
        return crate::connection::step(state, elements, view, event);
    }
    if state.rotation_owner(selection).is_none() {
        state.end_rotation();
    }
    if state.tool == Tool::Select
        && state.rotate.is_none()
        && let Some(commands) =
            crate::connection::start_handle(state, elements, selection, view, event)
    {
        return commands;
    }
    let mut event = event;
    let target = match (&mut event, state.tool) {
        (PointerEvent::Press { at }, Tool::Bezier | Tool::Pen)
        | (PointerEvent::Release { at }, Tool::Pen) => Some((at, false)),
        (
            PointerEvent::Press { at } | PointerEvent::Move { at } | PointerEvent::Release { at },
            Tool::Rect,
        ) if !view.shift && !view.centered => Some((at, true)),
        _ => None,
    };
    if let Some((at, paths_only)) = target
        && let Some(p) = crate::snap::point(elements, *at, view, None, paths_only)
    {
        *at = p;
        if !matches!(event, PointerEvent::Release { .. }) {
            state.snap_point = Some(p);
        }
    }
    match state.tool {
        Tool::Select => select_step(state, elements, selection, view, event),
        Tool::Pen | Tool::Eraser => pen_step(state, view, event),
        Tool::Bezier => bezier_step(state, view, event),
        Tool::Rect | Tool::Ellipse => shape_step(state, view, event),
        Tool::Connector | Tool::Line => crate::connection::step(state, elements, view, event),

        Tool::Text | Tool::Sticky | Tool::Frame | Tool::Comment => {
            place_step(state, elements, view, event)
        }
        Tool::Pan | Tool::Image => Vec::new(),
    }
}

/// Escape exits the innermost interaction before clearing the selection.
pub fn cancel(state: &mut GestureState) -> Vec<Command> {
    state.press = None;
    state.snap_point = None;
    let rotating = state.rotate.take().is_some();
    state.multi_rotation = None;
    state.guides_x.clear();
    state.guides_y.clear();
    if state.pivot_drag.take().is_some() {
        vec![Command::Commit]
    } else if state.drag.take().is_some() || state.resize.take().is_some() {
        vec![Command::ReattachSelectionToFrames, Command::Commit]
    } else if state.bezier.take().is_some()
        || state.draft.take().is_some()
        || state.marquee.take().is_some()
        || rotating
    {
        Vec::new()
    } else {
        vec![Command::ClearSelection]
    }
}

fn segment_distance(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy).max(f32::EPSILON))
        .clamp(0., 1.);
    (p.x - a.x - dx * t).hypot(p.y - a.y - dy * t)
}

/// A line can have zero height or width. Its bounding box alone is neither a
/// useful target for horizontal lines nor a good approximation for diagonals.
pub fn topmost_at_zoom(elements: &[Element], world: Point, zoom: f32) -> Option<&Element> {
    // Drawing a frame around existing objects must leave the contents selectable.
    let mut frame = None;
    let hit = elements.iter().rev().find(|e| {
        if e.locked || !e.visible_on_canvas() {
            return false;
        }
        if e.is_compound() || e.is_sampled_shape() {
            return e.contains_shape_at(world);
        }
        let p = e.to_local(world);
        match e.kind {
            ElementKind::Frame => {
                if frame.is_none() && e.bounds.contains(p) {
                    frame = Some(*e);
                }
                false
            }
            ElementKind::Stroke | ElementKind::Connector => {
                let tolerance = 5.0 / zoom + e.stroke_width / 2.0;
                if e.is_line() && !e.text.is_empty() {
                    let c = e.label_center();
                    if (p.x - c.x).abs()
                        <= e.font_size * (0.32 * e.text.chars().count() as f32 + 0.4)
                        && (p.y - c.y).abs() <= e.font_size * 0.75
                    {
                        return true;
                    }
                }
                e.path()
                    .windows(2)
                    .any(|s| segment_distance(p, s[0], s[1]) <= tolerance)
            }
            ElementKind::Rect if e.diagram.form != e6_scene::Form::Rectangle => {
                let polygon = e.diagram.form.polygon(e.bounds);
                polygon
                    .iter()
                    .zip(polygon.iter().cycle().skip(1))
                    .all(|(a, b)| (b.x - a.x) * (p.y - a.y) >= (b.y - a.y) * (p.x - a.x) - 0.001)
            }
            ElementKind::Ellipse => {
                let c = e.bounds.center();
                let size = e.bounds.size();
                ((p.x - c.x) / size.width.max(0.01)).hypot((p.y - c.y) / size.height.max(0.01))
                    <= 0.5
            }
            _ => e.bounds.contains(p),
        }
    });
    hit.or(frame)
}

fn bezier_step(state: &mut GestureState, view: View, event: PointerEvent) -> Vec<Command> {
    match event {
        PointerEvent::Press { at } => {
            state.press = Some(at);
            if let Some(Draft::Pen { points, .. }) = &mut state.draft {
                points.truncate(2);
                points.extend([at, at]);
            } else {
                state.draft = Some(Draft::Pen {
                    points: vec![at, at],
                    last: at,
                });
            }
        }
        PointerEvent::Move { at } | PointerEvent::Release { at } if state.press.is_some() => {
            let release = matches!(event, PointerEvent::Release { .. });
            if release {
                state.press = None;
            }
            if let Some(Draft::Pen { points, .. }) = &mut state.draft {
                match points.as_mut_slice() {
                    [_, handle] => *handle = at,
                    [_, _, handle, _] => {
                        *handle = at;
                        if release && let Some(bounds) = Aabb::from_points(points) {
                            let points = std::mem::take(points);
                            state.draft = None;
                            if bounds.size().width > 0. || bounds.size().height > 0. {
                                return vec![
                                    Command::InsertStroke {
                                        bounds,
                                        points,
                                        color: view.pen_color,
                                        width: view.pen_width,
                                    },
                                    Command::SelectInserted,
                                    Command::Commit,
                                ];
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    Vec::new()
}

/// Move nested slides with their parent, keeping each slide's own attachment tags.
fn frame_members(elements: &[Element], frame_id: ElementId) -> Vec<ElementId> {
    let Some(parent) = elements.iter().find(|e| e.id == frame_id) else {
        return Vec::new();
    };
    let children: std::collections::HashSet<_> = elements
        .iter()
        .filter(|e| {
            e.kind == ElementKind::Frame
                && (e.id == frame_id
                    || (crate::catalog::story_key(parent) == crate::catalog::story_key(e)
                        && crate::catalog::inside(parent.bounds, e.bounds)))
        })
        .map(|e| e.id)
        .collect();
    let tags: std::collections::HashSet<_> = children
        .iter()
        .map(|id| format!("el_{}", id.raw()))
        .collect();
    elements
        .iter()
        .filter(|e| {
            e.id != frame_id
                && (children.contains(&e.id)
                    || e.frame.as_ref().is_some_and(|tag| tags.contains(tag)))
        })
        .map(|e| e.id)
        .collect()
}

/// Elements sharing `id`'s group tag (empty when `id` is ungrouped).
fn group_members(elements: &[Element], id: ElementId) -> Vec<ElementId> {
    let tag = elements
        .iter()
        .find(|e| e.id == id)
        .and_then(|e| e.group.clone());
    match tag {
        Some(key) => elements
            .iter()
            .filter(|e| e.group.as_deref() == Some(key.as_str()))
            .map(|e| e.id)
            .collect(),
        None => vec![id],
    }
}

/// Union bounds of the selected elements.
fn selection_bounds(elements: &[Element], selection: &Selection) -> Option<Aabb> {
    let mut bounds: Option<Aabb> = None;
    for element in elements {
        if selection.contains(element.id) && !element.hidden && !element.locked {
            let painted = Aabb::from_points(&element.rotated_corners())?;
            bounds = Some(match bounds {
                Some(b) => b.union(painted),
                None => painted,
            });
        }
    }
    bounds
}

/// Snap `delta` against visible non-selected elements and return the corrected delta
/// plus the guide positions that fired.
fn snapped_delta(
    elements: &[Element],
    selection: &Selection,
    moving: Aabb,
    dx: f32,
    dy: f32,
    zoom: f32,
) -> (f32, f32, Vec<f32>, Vec<f32>) {
    let candidates: Vec<Aabb> = elements
        .iter()
        .filter(|e| e.paints_on_canvas() && !selection.contains(e.id))
        .filter_map(|e| Aabb::from_points(&e.rotated_corners()))
        .collect();
    let snap = crate::align::snap_delta(
        moving,
        &candidates,
        dx,
        dy,
        SNAP_THRESHOLD_PX / zoom.max(0.01),
    );
    (snap.dx, snap.dy, snap.guides_x, snap.guides_y)
}

fn toggle_rotation(state: &mut GestureState, e: &Element) {
    state.multi_rotation = None;
    state.rotate = (state.rotate != Some(e.id)).then_some(e.id);
}

pub fn can_show_rotation(elements: &[Element], selection: &Selection) -> bool {
    let members = elements.iter().filter(|e| selection.contains(e.id));
    members
        .clone()
        .all(|e| !e.locked && !e.hidden && (selection.len() > 1 || rotatable(e)))
        && resize::ResizeFrame::for_selection(members, true).is_some()
}

fn rotatable(e: &Element) -> bool {
    (e.is_free_stroke()
        || matches!(
            e.kind,
            ElementKind::Rect | ElementKind::Ellipse | ElementKind::Sticky | ElementKind::Image
        ))
        && e.group.is_none()
}

fn edge_distance(b: Aabb, p: Point) -> f32 {
    let horizontal = (p.x - b.center().x).abs() - b.size().width * 0.5;
    let vertical = (p.y - b.center().y).abs() - b.size().height * 0.5;
    horizontal.max(vertical)
}

/// A painted edge straddles the geometry. Only clicks get this extra reach,
/// so erasing, dragging and connector attachment keep their exact targets.
fn click_target<'a>(
    elements: &'a [Element],
    selection: &Selection,
    at: Point,
    zoom: f32,
) -> Option<&'a Element> {
    let hit = topmost_at_zoom(elements, at, zoom);
    if hit.is_some_and(|e| e.kind != ElementKind::Frame) {
        return hit;
    }
    let slop = CLICK_SLOP_PX / zoom.max(0.01);
    elements
        .iter()
        .rev()
        .find(|e| {
            if e.locked || !e.visible_on_canvas() || (!rotatable(e) && e.group.is_none()) {
                return false;
            }
            let p = e.to_local(at);
            let b = e.rotation_bounds();
            let edge = edge_distance(b, p);
            if selection.len() == 1 && selection.contains(e.id) && edge.abs() <= slop {
                return true;
            }
            // Unselected ink is hit by path distance above, never by its empty box.
            if e.kind == ElementKind::Stroke {
                return false;
            }
            let reach = slop + e.stroke_width * 0.5;
            if edge > reach {
                return false;
            }
            if e.is_compound() {
                return e.contours().iter().flatten().any(|ring| {
                    ring.iter().zip(ring.iter().cycle().skip(1)).any(|(a, b)| {
                        segment_distance(p, e.contour_point(*a), e.contour_point(*b)) <= reach
                    })
                });
            }
            let points = e.diagram.form.polygon(b);
            points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .any(|(a, b)| segment_distance(p, *a, *b) <= reach)
        })
        .or(hit)
}

fn angle(center: Point, at: Point) -> f32 {
    (at.y - center.y).atan2(at.x - center.x)
}

/// Control points take priority when a zero-length tangent coincides with its endpoint.
pub fn bezier_handles(e: &Element) -> Option<[Point; 4]> {
    if e.locked || !e.visible_on_canvas() || e.group.is_some() {
        return None;
    }
    Some(
        e.bezier_points()?.map(|p| {
            e6_scene::geom::rotate_about(e.reflect_local(p), e.bounds.center(), e.rotation)
        }),
    )
}

pub fn bezier_handle_at(handles: [Point; 4], at: Point, zoom: f32) -> Option<usize> {
    let distance = |i: usize| (handles[i].x - at.x).hypot(handles[i].y - at.y) * zoom;
    [1, 2, 0, 3]
        .into_iter()
        .filter(|&i| distance(i) <= GRAB_PX)
        .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
}

#[derive(Clone, Copy, Debug)]
pub struct BezierDrag {
    pub id: ElementId,
    pub index: usize,
    offset: Point,
    press: Point,
    at: Point,
}

impl BezierDrag {
    /// Recenter the local frame after a bounds change so transformed curves
    /// retain the other three handles at their original world positions.
    pub fn preview(self, e: &Element) -> Option<[Point; 4]> {
        if e.id != self.id || e.locked || !e.visible_on_canvas() || e.group.is_some() {
            return None;
        }
        let mut points = e.bezier_points()?;
        points[self.index] = e.to_local(Point::new(
            self.at.x - self.offset.x,
            self.at.y - self.offset.y,
        ));
        if e.rotation != 0. || e.diagram.flip_x || e.diagram.flip_y {
            let center = Aabb::from_points(&points)?.center();
            let world = e6_scene::geom::rotate_about(
                e.reflect_local(center),
                e.bounds.center(),
                e.rotation,
            );
            for p in &mut points {
                p.x += world.x - center.x;
                p.y += world.y - center.y;
            }
        }
        Some(points)
    }
}

fn select_step(
    state: &mut GestureState,
    elements: &[Element],
    selection: &Selection,
    view: View,
    event: PointerEvent,
) -> Vec<Command> {
    if let Some(mut drag) = state.bezier.take() {
        if let PointerEvent::Move { at } | PointerEvent::Release { at } = event {
            drag.at = at;
            if at == drag.press && matches!(event, PointerEvent::Release { .. }) {
                return Vec::new();
            }
            if at != drag.press && matches!(drag.index, 0 | 3) {
                let endpoint = Point::new(at.x - drag.offset.x, at.y - drag.offset.y);
                if let Some(p) = crate::snap::point(elements, endpoint, view, Some(drag.id), false)
                {
                    drag.at = Point::new(p.x + drag.offset.x, p.y + drag.offset.y);
                    if matches!(event, PointerEvent::Move { .. }) {
                        state.snap_point = Some(p);
                    }
                }
            }
        }
        match event {
            PointerEvent::Move { .. } => {
                state.bezier = Some(drag);
                return Vec::new();
            }
            PointerEvent::Release { .. } => {
                if selection.len() == 1
                    && selection.contains(drag.id)
                    && let Some(e) = elements.iter().find(|e| e.id == drag.id)
                    && let Some(points) = drag.preview(e)
                    && points.as_slice() != e.points
                {
                    return vec![
                        Command::SetBezier {
                            id: drag.id,
                            points,
                        },
                        Command::Commit,
                    ];
                }
                return Vec::new();
            }
            _ => {}
        }
    }
    if !view.shift
        && selection.len() == 1
        && state.rotate.is_none()
        && state.drag.is_none()
        && state.resize.is_none()
        && state.marquee.is_none()
        && let PointerEvent::Press { at }
        | PointerEvent::Release { at }
        | PointerEvent::DoubleClick { at } = event
        && let Some(e) = elements.iter().find(|e| selection.contains(e.id))
        && let Some(handles) = bezier_handles(e)
        && let Some(index) = bezier_handle_at(handles, at, view.zoom)
    {
        if matches!(event, PointerEvent::Press { .. }) {
            state.bezier = Some(BezierDrag {
                id: e.id,
                index,
                at,
                press: at,
                offset: Point::new(at.x - handles[index].x, at.y - handles[index].y),
            });
        }
        return Vec::new();
    }
    if let Some((id, offset)) = state.pivot_drag {
        if let PointerEvent::Move { at } | PointerEvent::Release { at } = event {
            let mut edits = Vec::new();
            if state.rotation_owner(selection).is_some()
                && selection.contains(id)
                && let Some(e) = elements
                    .iter()
                    .find(|e| e.id == id && !e.locked && !e.hidden)
            {
                let world = Point::new(at.x - offset.x, at.y - offset.y);
                if let Some(group) = &e.group
                    && let Some(m) = &mut state.multi_rotation
                {
                    m.groups.insert(group.clone(), world);
                } else if e.supports_local_pivot() && e.rotation_bounds().size().is_positive() {
                    edits.push(Command::SetPivot {
                        id,
                        pivot: e6_scene::appearance::unit_point(
                            e.rotation_bounds(),
                            e.to_local(world),
                        ),
                    });
                }
            }
            if matches!(event, PointerEvent::Release { .. }) {
                state.pivot_drag = None;
                edits.push(Command::Commit);
            }
            return edits;
        }
        state.pivot_drag = None;
    }
    if let PointerEvent::Press { at } = event
        && !view.shift
        && state.rotate.is_some()
    {
        for (id, p) in state.rotation_pivots(elements, selection).into_iter().rev() {
            let offset = Point::new(at.x - p.x, at.y - p.y);
            if offset.x.hypot(offset.y) * view.zoom <= 9.
                && elements
                    .iter()
                    .any(|e| e.id == id && (e.group.is_some() || e.supports_local_pivot()))
            {
                state.pivot_drag = Some((id, offset));
                return Vec::new();
            }
        }
    }
    if let PointerEvent::DoubleClick { at } | PointerEvent::Release { at } = event
        && !view.shift
        && selection.len() > 1
        && state.press.is_none()
        && state.drag.is_none()
        && state.resize.is_none()
        && state.marquee.is_none()
    {
        let members = elements.iter().filter(|e| selection.contains(e.id));
        if members.clone().all(|e| !e.locked && !e.hidden)
            && let Some(frame) = resize::ResizeFrame::from_members(members)
            && (edge_distance(frame.bounds, at).abs() <= CLICK_SLOP_PX / view.zoom.max(0.01)
                || click_target(elements, selection, at, view.zoom)
                    .is_some_and(|e| selection.contains(e.id)))
        {
            if state.multi_rotation.is_some() {
                state.end_rotation();
            } else {
                state.show_rotation(elements, selection);
            }
            return Vec::new();
        }
    }
    let mut commands = Vec::new();
    match event {
        PointerEvent::DoubleClick { at } => {
            match click_target(elements, selection, at, view.zoom) {
                Some(element) if view.shift => {
                    state.end_rotation();
                    commands.push(Command::ToggleSelect(element.id));
                }
                Some(element) if element.group.is_some() => {
                    state.end_rotation();
                    commands.push(Command::Select(group_members(elements, element.id)));
                }
                Some(element) if rotatable(element) && element.kind != ElementKind::Sticky => {
                    toggle_rotation(state, element);
                    commands.push(Command::Select(vec![element.id]));
                }
                Some(element) if element.can_label() => {
                    commands.push(Command::Select(vec![element.id]));
                    commands.push(Command::BeginEditing(element.id));
                }
                None => {
                    state.tool = Tool::Sticky;
                    return place_step(state, elements, view, event);
                }
                Some(element) => {
                    if !selection.contains(element.id) {
                        commands.push(Command::Select(vec![element.id]));
                    }
                }
            }
        }
        PointerEvent::Press { at } => {
            commands.extend(select_press(state, elements, selection, view, at));
            state.press = Some(at);
        }
        PointerEvent::Move { at } => {
            if state.press.is_some() {
                state.press = Some(at);
            }
            if let Some(resize) = state.resize.as_ref() {
                if let Some(start) = resize.start_angle {
                    let center = resize.anchor;
                    if at != center
                        && let Some((id, _)) = resize.members.first()
                        && state.rotation_owner(selection).is_some()
                        && selection.contains(*id)
                        && elements
                            .iter()
                            .any(|e| e.id == *id && !e.locked && !e.hidden)
                    {
                        let mut rotation = resize.rotation + angle(center, at) - start;
                        if view.shift {
                            let step = 15_f32.to_radians();
                            rotation = (rotation / step).round() * step;
                        }
                        if let Some(m) = &state.multi_rotation {
                            commands.push(Command::RotateSelection {
                                delta: rotation - m.angle,
                            });
                        } else {
                            commands.push(Command::SetRotation {
                                id: *id,
                                angle: rotation,
                            });
                        }
                    }
                    return commands;
                }
                let at = Point::new(at.x - resize.grab_offset.x, at.y - resize.grab_offset.y);
                let mut target = if resize.rotation == 0. {
                    resize::resize_bounds(resize.original, resize.handle, at)
                } else {
                    resize::resize_bounds_rotated(
                        resize.original,
                        resize.handle,
                        resize.rotation,
                        at,
                        resize.anchor,
                    )
                };
                if view.shift {
                    let s = resize.original.size();
                    let t = target.size();
                    let (x, y) = (t.width / s.width, t.height / s.height);
                    let scale = if (x - 1.).abs() > (y - 1.).abs() {
                        x
                    } else {
                        y
                    };
                    // Uniform scale commutes with rotation about the center.
                    // Keep the painted opposite handle fixed in world space.
                    let scaled = |p: Point| {
                        Point::new(
                            resize.anchor.x + (p.x - resize.anchor.x) * scale,
                            resize.anchor.y + (p.y - resize.anchor.y) * scale,
                        )
                    };
                    target = Aabb::from_two_points(
                        scaled(resize.original.min),
                        scaled(resize.original.max),
                    );
                }
                for (id, origin) in &resize.members {
                    let Some(member) = elements
                        .iter()
                        .find(|e| e.id == *id && !e.locked && !e.hidden)
                    else {
                        continue;
                    };
                    let bounds = if resize.members.len() == 1 {
                        target
                    } else {
                        resize::scale_bounds_into(
                            origin.bounds,
                            resize.original,
                            target,
                            member.rotation,
                        )
                    };
                    commands.push(Command::SetGeometry {
                        id: *id,
                        bounds,
                        origin: *origin,
                    });
                }
                return commands;
            }
            if let Some(drag) = state.drag.as_mut() {
                let dx = at.x - drag.last.x;
                let dy = at.y - drag.last.y;
                if let Some(moving) = selection_bounds(elements, selection) {
                    let (sdx, sdy, gx, gy) = if view.free {
                        (0., 0., Vec::new(), Vec::new())
                    } else if let Some((correction, mark)) =
                        crate::snap::translation(elements, selection, Point::new(dx, dy), view.zoom)
                    {
                        state.snap_point = Some(mark);
                        (correction.x, correction.y, Vec::new(), Vec::new())
                    } else {
                        snapped_delta(elements, selection, moving, dx, dy, view.zoom)
                    };
                    state.guides_x = gx;
                    state.guides_y = gy;
                    let dx = dx + sdx;
                    let dy = dy + sdy;
                    drag.last = Point::new(drag.last.x + dx, drag.last.y + dy);
                    for element in elements
                        .iter()
                        .filter(|e| selection.contains(e.id) && !e.locked && !e.hidden)
                    {
                        commands.push(Command::Translate {
                            id: element.id,
                            dx,
                            dy,
                        });
                    }
                }
            } else if let Some(marquee) = state.marquee.as_mut() {
                marquee.end = at;
            }
        }
        PointerEvent::Release { at } => {
            if let Some(last) = state.press.take() {
                // A Shift press already toggled membership. Releasing it must
                // not toggle the same element back or act on a different one.
                if state.drag.is_none() && state.resize.is_none() && state.marquee.is_none() {
                    return commands;
                }
                if last != at {
                    commands.extend(select_step(
                        state,
                        elements,
                        selection,
                        view,
                        PointerEvent::Move { at },
                    ));
                }
            }
            state.guides_x.clear();
            state.guides_y.clear();
            // A stationary click arrives as a bare release (egui reports
            // clicked, never drag_started): select what is under the pointer.
            if state.drag.is_none() && state.resize.is_none() && state.marquee.is_none() {
                match click_target(elements, selection, at, view.zoom) {
                    Some(e)
                        if !view.shift
                            && rotatable(e)
                            && selection.len() == 1
                            && selection.contains(e.id) =>
                    {
                        toggle_rotation(state, e)
                    }
                    Some(element) => {
                        state.end_rotation();
                        if view.shift {
                            commands.push(Command::ToggleSelect(element.id));
                        } else {
                            commands.push(Command::Select(group_members(elements, element.id)));
                        }
                    }
                    None => {
                        state.end_rotation();
                        commands.push(Command::ClearSelection);
                    }
                }
                return commands;
            }
            if let Some(marquee) = state.marquee.take() {
                let region = marquee.bounds();
                let clicked_without_drag = region.size().width * view.zoom < CLICK_SLOP_PX
                    && region.size().height * view.zoom < CLICK_SLOP_PX;
                if !clicked_without_drag {
                    let hits: Vec<ElementId> = elements
                        .iter()
                        .filter(|e| {
                            e.visible_on_canvas()
                                && ((marquee.additive && selection.contains(e.id))
                                    || (!e.locked && marquee_overlaps(e, region)))
                        })
                        .map(|e| e.id)
                        .collect();
                    commands.push(Command::Select(hits));
                }
            } else if state.drag.take().is_some() || state.resize.take().is_some() {
                commands.push(Command::ReattachSelectionToFrames);
                commands.push(Command::Commit);
            }
        }
    }
    commands
}

// Test both rectangles' axes. A world envelope alone would select the
// empty corners beside a tilted shape.
fn marquee_overlaps(e: &Element, region: Aabb) -> bool {
    if e.rotation == 0. {
        return e.bounds.intersects(region);
    }
    let corners = [
        region.min,
        Point::new(region.max.x, region.min.y),
        region.max,
        Point::new(region.min.x, region.max.y),
    ];
    Aabb::from_points(&e.rotated_corners()).is_some_and(|b| b.intersects(region))
        && Aabb::from_points(&corners.map(|p| e.to_local(p)))
            .is_some_and(|b| b.intersects(e.bounds))
}

/// The press half of the select tool: resize handles first, then element
/// selection (shift toggles), then an empty-canvas marquee.
fn select_press(
    state: &mut GestureState,
    elements: &[Element],
    selection: &Selection,
    view: View,
    at: Point,
) -> Vec<Command> {
    let mut commands = Vec::new();
    let members = elements
        .iter()
        .filter(|e| selection.contains(e.id) && !e.hidden);
    let rotating = state.rotation_owner(selection).is_some();
    if let Some(frame) = resize::ResizeFrame::for_selection(members.clone(), rotating)
        && let Some(handle) = frame.handle_at(at, GRAB_PX / view.zoom)
    {
        let handle_point = frame.to_world(resize::handle_point(handle, frame.bounds));
        // A shared handle measures a delta about the selection frame.
        // Each separate object applies that delta about its own center.
        let pivot = if rotating {
            match state.rotation_pivots(elements, selection).as_slice() {
                [(_, point)] => Some(*point),
                _ => Some(frame.bounds.center()),
            }
        } else {
            None
        };
        state.resize = Some(ResizeGesture {
            handle,
            start_angle: pivot.map(|p| angle(p, at)),
            original: frame.bounds,
            rotation: state
                .multi_rotation
                .as_ref()
                .map_or(frame.rotation, |m| m.angle),
            anchor: pivot
                .unwrap_or_else(|| frame.to_world(resize::anchor_point(handle, frame.bounds))),
            grab_offset: Point::new(at.x - handle_point.x, at.y - handle_point.y),
            members: members.map(|e| (e.id, ResizeOrigin::from(e))).collect(),
        });
        return commands;
    }
    let hit = topmost_at_zoom(elements, at, view.zoom);
    // A selected empty path has only its editing frame. Allow dragging
    // inside it without changing hit tests for unselected paths or artwork.
    if !view.shift
        && hit.is_none_or(|e| e.kind == ElementKind::Frame)
        && members.clone().any(|e| {
            !e.locked
                && e.visible_on_canvas()
                && !e.paints_on_canvas()
                && e.bounds.contains(e.to_local(at))
        })
    {
        state.drag = Some(Drag { last: at });
        return commands;
    }
    match hit {
        Some(element) => {
            if view.shift {
                commands.push(Command::ToggleSelect(element.id));
            } else {
                if !selection.contains(element.id) || element.kind == ElementKind::Frame {
                    let mut members = match element.kind {
                        ElementKind::Frame => frame_members(elements, element.id),
                        _ => group_members(elements, element.id),
                    };
                    members.push(element.id);
                    commands.push(Command::Select(members));
                }
                state.drag = Some(Drag { last: at });
            }
        }
        None => {
            if !view.shift {
                commands.push(Command::ClearSelection);
            }
            state.marquee = Some(Marquee {
                start: at,
                end: at,
                additive: view.shift,
            });
        }
    }
    commands
}

fn pen_step(state: &mut GestureState, view: View, event: PointerEvent) -> Vec<Command> {
    let mut commands = Vec::new();
    match event {
        PointerEvent::Press { at } => {
            if state.draft.is_none() {
                state.draft = Some(Draft::Pen {
                    points: vec![at],
                    last: at,
                });
            }
        }
        PointerEvent::Move { at } | PointerEvent::Release { at } => {
            if let Some(Draft::Pen { points, last }) = state.draft.as_mut() {
                let moved = (at.x - last.x).hypot(at.y - last.y) * view.zoom;
                if moved > PEN_SAMPLE_PX {
                    points.push(at);
                    *last = at;
                }
            }
            if matches!(event, PointerEvent::Release { .. }) {
                let mut points = match state.draft.take() {
                    Some(Draft::Pen { points, .. }) => points,
                    _ if state.tool == Tool::Eraser => vec![at],
                    _ => return commands,
                };
                if points.last() != Some(&at) {
                    points.push(at);
                }
                if state.tool == Tool::Eraser {
                    commands.push(Command::Erase {
                        points,
                        width: view.pen_width,
                    });
                } else if points.len() >= 2
                    && let Some(bounds) = Aabb::from_points(&points)
                {
                    commands.push(Command::InsertStroke {
                        bounds,
                        points,
                        color: view.pen_color,
                        width: view.pen_width,
                    });
                    commands.push(Command::Commit);
                }
            }
        }
        PointerEvent::DoubleClick { .. } => {}
    }
    commands
}

fn shape_corner(start: Point, at: Point, shift: bool) -> Point {
    if !shift {
        return at;
    }
    let (dx, dy) = (at.x - start.x, at.y - start.y);
    let side = dx.abs().max(dy.abs());
    Point::new(start.x + side.copysign(dx), start.y + side.copysign(dy))
}

// Click placement stays reachable at the extremes of the infinite canvas.
// Between 25% and 200% a click keeps the normal world-unit size.
pub(crate) fn stamp_width(zoom: f32) -> f32 {
    160. * zoom.clamp(0.25, 2.) / zoom
}

fn shape_step(state: &mut GestureState, view: View, event: PointerEvent) -> Vec<Command> {
    let kind = match state.tool {
        Tool::Rect => ElementKind::Rect,
        Tool::Ellipse => ElementKind::Ellipse,
        _ => return Vec::new(),
    };
    match event {
        PointerEvent::Press { at } => {
            state.draft = Some(Draft::Shape {
                kind,
                start: at,
                end: at,
            });
        }
        PointerEvent::Move { at } => {
            if let Some(Draft::Shape { start, end, .. }) = state.draft.as_mut() {
                *end = shape_corner(*start, at, view.shift);
            }
        }
        PointerEvent::Release { at } => {
            // A release can be the only sample after the press. The last
            // preview position is not necessarily the final pointer position.
            let start = match state.draft.take() {
                Some(Draft::Shape { start, .. }) => start,
                None => at,
                _ => return Vec::new(),
            };
            let bounds = if (at.x - start.x).hypot(at.y - start.y) * view.zoom <= CLICK_SLOP_PX {
                let w = stamp_width(view.zoom);
                let h = if view.shift { w } else { w * 0.625 };
                let corner = if view.centered {
                    Point::new(start.x - w * 0.5, start.y - h * 0.5)
                } else {
                    start
                };
                Aabb::from_min_size(corner, Size::new(w, h))
            } else {
                let end = shape_corner(start, at, view.shift);
                let corner = if view.centered {
                    Point::new(2. * start.x - end.x, 2. * start.y - end.y)
                } else {
                    start
                };
                Aabb::from_two_points(corner, end)
            };
            if bounds.size().width.min(bounds.size().height) * view.zoom < 1. {
                return Vec::new();
            }
            state.tool = Tool::Select;
            return vec![
                Command::InsertShape {
                    kind,
                    bounds,
                    fill: view.fill,
                    stroke: view.pen_color,
                    stroke_width: view.pen_width,
                },
                Command::Commit,
                Command::SelectInserted,
            ];
        }
        PointerEvent::DoubleClick { .. } => {}
    }
    Vec::new()
}

fn place_step(
    state: &mut GestureState,
    elements: &[Element],
    view: View,
    event: PointerEvent,
) -> Vec<Command> {
    let (kind, size, fill, font) = match state.tool {
        Tool::Text => (ElementKind::Text, TEXT_PLACE_SIZE, INK, 28.0),
        Tool::Frame => (ElementKind::Frame, FRAME_SIZE, 0x0000_0000, 20.0),
        Tool::Comment => (ElementKind::Comment, 210.0, 0xFFFF_FFFF, 17.0),
        _ => (ElementKind::Sticky, STICKY_SIZE, view.sticky, 24.0),
    };
    let mut commands = Vec::new();
    let (at, drawn) = match event {
        PointerEvent::Press { at } => {
            state.draft = Some(Draft::Shape {
                kind,
                start: at,
                end: at,
            });
            return commands;
        }
        PointerEvent::Move { at } => {
            if let Some(Draft::Shape { end, .. }) = &mut state.draft {
                *end = at;
            }
            return commands;
        }
        PointerEvent::Release { at } | PointerEvent::DoubleClick { at } => {
            let start = match state.draft.take() {
                Some(Draft::Shape { start, .. }) => start,
                _ => at,
            };
            let bounds = Aabb::from_two_points(start, at);
            let extent = bounds.size();
            let drawn =
                (extent.width.min(extent.height) * view.zoom > CLICK_SLOP_PX).then_some(bounds);
            (at, drawn)
        }
    };
    let short_side = match kind {
        ElementKind::Frame => size * 0.75,
        ElementKind::Sticky => size,
        ElementKind::Comment => 80.0,
        _ => 48.0,
    };
    let frame_count = elements
        .iter()
        .filter(|e| e.kind == ElementKind::Frame)
        .count();
    let name = if kind == ElementKind::Frame {
        format!("Frame {}", frame_count + 1)
    } else {
        String::new()
    };
    let stroke = (kind == ElementKind::Frame).then_some((0xFF7C_7CE8, 2.0));
    let bounds = drawn.unwrap_or_else(|| Aabb::from_min_size(at, Size::new(size, short_side)));
    commands.push(Command::InsertPlaced {
        kind,
        bounds,
        fill,
        font,
        name,
        stroke,
    });
    commands.push(Command::Commit);
    commands.push(Command::SelectInserted);
    if matches!(kind, ElementKind::Text | ElementKind::Comment) {
        commands.push(Command::BeginEditingInserted);
    }
    state.tool = Tool::Select;
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resize::ResizeHandle;

    fn rect(id: u64, x: f32, y: f32, w: f32, h: f32) -> Element {
        Element::new(
            ElementId::from_raw(id),
            ElementKind::Rect,
            Aabb::from_min_size(Point::new(x, y), Size::new(w, h)),
            0xFF00_00FF,
        )
    }

    fn view() -> View {
        View {
            zoom: 1.0,
            shift: false,
            free: false,
            centered: false,
            pen_color: 0xFF00_00FF,
            pen_width: 2.0,
            fill: 0,
            sticky: STICKY_FILL,
        }
    }

    fn at(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    fn press(x: f32, y: f32) -> PointerEvent {
        PointerEvent::Press { at: at(x, y) }
    }

    fn move_to(x: f32, y: f32) -> PointerEvent {
        PointerEvent::Move { at: at(x, y) }
    }

    fn release(x: f32, y: f32) -> PointerEvent {
        PointerEvent::Release { at: at(x, y) }
    }

    /// The test-side model: applies commands the way the production shell
    /// does — Select/Toggle/Clear update the selection, Translate/SetGeometry
    /// move the element, Insert is recorded.
    struct Harness {
        state: GestureState,
        elements: Vec<Element>,
        selection: Selection,
        commands: Vec<Command>,
    }

    impl Harness {
        fn new(tool: Tool, elements: Vec<Element>) -> Self {
            Self {
                state: GestureState {
                    tool,
                    ..GestureState::default()
                },
                elements,
                selection: Selection::new(),
                commands: Vec::new(),
            }
        }

        fn feed(&mut self, event: PointerEvent) {
            self.feed_view(event, view());
        }

        fn feed_view(&mut self, event: PointerEvent, v: View) {
            for command in step(&mut self.state, &self.elements, &self.selection, v, event) {
                match command {
                    Command::Select(ids) => self.selection.set(ids),
                    Command::ToggleSelect(id) => self.selection.toggle(id),
                    Command::ClearSelection => self.selection.clear(),
                    Command::Translate { id, dx, dy } => {
                        if let Some(element) = self.elements.iter_mut().find(|e| e.id == id) {
                            element.bounds = Aabb::from_min_size(
                                Point::new(element.bounds.min.x + dx, element.bounds.min.y + dy),
                                element.bounds.size(),
                            );
                        }
                        self.commands.push(Command::Translate { id, dx, dy });
                    }
                    Command::SetGeometry { id, bounds, origin } => {
                        if let Some(e) = self.elements.iter_mut().find(|e| e.id == id) {
                            e.bounds = bounds;
                            e.font_size = origin.font_at(bounds, e.is_line());
                        }
                        self.commands
                            .push(Command::SetGeometry { id, bounds, origin });
                    }
                    command => self.commands.push(command),
                }
            }
        }

        fn translates(&self) -> Vec<(f32, f32)> {
            self.commands
                .iter()
                .filter_map(|c| match c {
                    Command::Translate { dx, dy, .. } => Some((*dx, *dy)),
                    _ => None,
                })
                .collect()
        }
    }

    #[test]
    fn pen_clicks_toggle_rotation_without_claiming_unpainted_edges() {
        let mut stroke =
            rect(1, 0., 0., 200., 100.).with_points(vec![at(0., 0.), at(100., 100.), at(200., 0.)]);
        stroke.kind = ElementKind::Stroke;
        let mut h = Harness::new(Tool::Select, vec![stroke]);
        h.feed(release(100., 0.));
        assert_eq!(h.selection.len(), 0);
        h.feed(release(50., 50.));
        assert_eq!(h.selection.len(), 1);
        assert!(can_show_rotation(&h.elements, &h.selection));
        h.feed(release(100., 0.));
        assert_eq!(h.state.rotation_owner(&h.selection), Some(h.elements[0].id));
        h.feed(release(50., 50.));
        assert_eq!(h.state.rotation_owner(&h.selection), None);
        h.elements[0].locked = true;
        assert!(!can_show_rotation(&h.elements, &h.selection));
    }

    #[test]
    fn axis_aligned_pen_handles_rotate_even_with_only_two_samples() {
        for end in [at(200., 0.), at(0., 200.)] {
            let mut stroke = rect(1, 0., 0., end.x, end.y).with_points(vec![Point::ZERO, end]);
            stroke.kind = ElementKind::Stroke;
            let mut h = Harness::new(Tool::Select, vec![stroke]);
            h.feed(release(end.x * 0.5, end.y * 0.5));
            h.feed(release(end.x * 0.5, end.y * 0.5));
            assert!(can_show_rotation(&h.elements, &h.selection));
            h.feed(press(end.x, end.y));
            h.feed(release((end.x - end.y) * 0.5, (end.x + end.y) * 0.5));
            assert!(
                h.commands
                    .iter()
                    .any(|c| matches!(c, Command::SetRotation { angle, .. }
                if (*angle - std::f32::consts::FRAC_PI_2).abs() < 0.001))
            );
        }
    }

    #[test]
    fn snap_tracks_curve_interiors_endpoints_and_screen_tolerance() -> Result<(), String> {
        let mut curve = rect(1, 0., 0., 100., 100.).with_points(vec![
            at(0., 100.),
            at(0., 0.),
            at(100., 0.),
            at(100., 100.),
        ]);
        curve.kind = ElementKind::Stroke;
        curve.diagram.stroke_curve = e6_scene::StrokeCurve::Bezier;
        let mut h = Harness::new(Tool::Bezier, vec![curve.clone()]);
        h.feed(press(2., 96.));
        assert_eq!(h.state.snap_point, Some(at(0., 100.)));
        h.feed(release(3., 97.));
        h.feed(press(50., 21.));
        assert_eq!(h.state.snap_point, Some(at(50., 25.)));
        h.feed(release(50., 23.));
        assert_eq!(h.state.snap_point, None);
        let Some(Command::InsertStroke { points, .. }) = h.commands.first() else {
            return Err("Missing snapped curve".into());
        };
        assert_eq!(
            points,
            &[at(0., 100.), at(3., 97.), at(50., 23.), at(50., 25.)]
        );
        for v in [
            View {
                free: true,
                ..view()
            },
            View { zoom: 2., ..view() },
        ] {
            assert_eq!(
                crate::snap::point(&h.elements, at(50., 21.), v, None, false),
                None
            );
        }
        assert_eq!(
            crate::snap::point(&h.elements, at(50., 21.), view(), Some(curve.id), false),
            None
        );
        curve.hidden = true;
        assert_eq!(
            crate::snap::point(&[curve], at(50., 21.), view(), None, false),
            None
        );
        Ok(())
    }

    #[test]
    fn clicking_a_curve_endpoint_beside_an_edge_does_not_move_it() -> Result<(), String> {
        let mut curve = rect(1, 0., 0., 100., 100.).with_points(vec![
            at(0., 100.),
            at(0., 0.),
            at(100., 0.),
            at(100., 100.),
        ]);
        curve.kind = ElementKind::Stroke;
        curve.diagram.stroke_curve = e6_scene::StrokeCurve::Bezier;
        let mut h = Harness::new(Tool::Select, vec![curve, rect(2, 104., 80., 30., 50.)]);
        h.selection.set([ElementId::from_raw(1)]);
        h.feed(press(101., 100.));
        h.feed(release(101., 100.));
        assert!(h.commands.is_empty());
        h.feed(press(101., 100.));
        h.feed(move_to(103., 110.));
        assert_eq!(h.state.snap_point, Some(at(104., 110.)));
        h.feed(release(103., 110.));
        let Some(Command::SetBezier { points, .. }) = h.commands.first() else {
            return Err("Missing endpoint edit".into());
        };
        assert_eq!(points[3], at(104., 110.));
        Ok(())
    }

    #[test]
    fn snap_moves_the_whole_object_to_a_transformed_spline() -> Result<(), String> {
        let mut curve = rect(1, 0., 0., 100., 100.).with_points(vec![
            at(0., 100.),
            at(50., 0.),
            at(100., 100.),
        ]);
        curve.kind = ElementKind::Stroke;
        curve.diagram.stroke_curve = e6_scene::StrokeCurve::Smooth;
        curve.rotation = std::f32::consts::FRAC_PI_2;
        let shape = rect(2, 150., 40., 20., 20.);
        let mut h = Harness::new(Tool::Select, vec![curve, shape]);
        h.feed(press(160., 50.));
        h.feed(move_to(113., 50.));
        let p = h.state.snap_point.ok_or("Missing contact")?;
        assert!((p.x - 100.).abs() < 0.001 && (p.y - 50.).abs() < 0.001);
        assert!((h.elements[1].bounds.min.x - 100.).abs() < 0.001);
        h.feed(release(113., 50.));
        assert_eq!(h.state.snap_point, None);
        Ok(())
    }

    #[test]
    fn cubic_tangents_use_screen_slop_and_cancel_without_writing() -> Result<(), String> {
        let mut e = rect(1, 0., 0., 100., 100.).with_points(vec![
            at(0., 100.),
            at(0., 100.),
            at(100., 0.),
            at(100., 100.),
        ]);
        e.kind = ElementKind::Stroke;
        e.diagram.stroke_curve = e6_scene::StrokeCurve::Bezier;
        let points = bezier_handles(&e).ok_or("Missing handles")?;
        assert_eq!(bezier_handle_at(points, at(4., 100.), 2.), Some(1));
        assert_eq!(bezier_handle_at(points, at(6., 100.), 2.), None);
        let mut h = Harness::new(Tool::Select, vec![e.clone()]);
        h.selection.set([e.id]);
        h.feed(press(0., 100.));
        h.feed(move_to(55., 40.));
        let preview = h
            .state
            .bezier
            .ok_or("Missing drag")?
            .preview(&e)
            .ok_or("Missing preview")?;
        assert_eq!(preview[1], at(55., 40.));
        assert!(h.commands.is_empty());
        assert!(cancel(&mut h.state).is_empty());
        assert!(h.state.bezier.is_none());
        e.locked = true;
        assert!(bezier_handles(&e).is_none());
        e.locked = false;
        e.group = Some("group".into());
        assert!(bezier_handles(&e).is_none());
        Ok(())
    }

    #[test]
    fn cubic_drag_keeps_other_world_handles_fixed_after_reflection_and_rotation()
    -> Result<(), String> {
        let mut e = rect(1, 0., 0., 100., 100.).with_points(vec![
            at(0., 100.),
            at(0., 0.),
            at(100., 0.),
            at(100., 100.),
        ]);
        e.kind = ElementKind::Stroke;
        e.diagram.stroke_curve = e6_scene::StrokeCurve::Bezier;
        e.diagram.flip_x = true;
        e.rotation = 0.6;
        let mut expected = bezier_handles(&e).ok_or("Missing handles")?;
        expected[2] = at(-40., -35.);
        let drag = BezierDrag {
            id: e.id,
            index: 2,
            press: Point::ZERO,
            offset: Point::ZERO,
            at: expected[2],
        };
        e.points = drag.preview(&e).ok_or("Missing preview")?.to_vec();
        e.bounds = Aabb::from_points(&e.points).ok_or("Missing bounds")?;
        let actual = bezier_handles(&e).ok_or("Missing handles")?;
        for (a, b) in actual.into_iter().zip(expected) {
            assert!((a.x - b.x).hypot(a.y - b.y) < 0.001);
        }
        Ok(())
    }

    #[test]
    fn press_move_release_translates_by_the_pointer_delta_exactly_once() {
        let mut h = Harness::new(Tool::Select, vec![rect(1, 100.0, 100.0, 50.0, 50.0)]);

        h.feed(press(110.0, 110.0));
        h.feed(move_to(120.0, 118.0));
        h.feed(move_to(160.0, 140.0));
        h.feed(release(160.0, 140.0));

        // The element moves by the pointer delta exactly once per movement —
        // never doubled, never accumulated from a stale origin.
        assert_eq!(h.translates(), vec![(10.0, 8.0), (40.0, 22.0)]);
        let element = &h.elements[0];
        assert_eq!(element.bounds.min, Point::new(150.0, 130.0));
    }

    /// Model property: however the driver chops a drag into events, the
    /// element ends exactly at press + pointer delta, and idle frames
    /// (repeated positions) contribute nothing.
    #[test]
    fn translate_total_equals_the_pointer_delta_for_any_event_chopping() {
        let mut h = Harness::new(Tool::Select, vec![rect(1, 0.0, 0.0, 80.0, 80.0)]);

        h.feed(press(10.0, 10.0));
        let path = [
            (25.0, 20.0),
            (40.0, 30.0),
            (55.0, 30.0),
            (55.0, 30.0), // idle frame: no movement
            (70.0, 60.0),
            (70.0, 60.0), // idle frame
        ];
        for at in path {
            h.feed(move_to(at.0, at.1));
        }
        h.feed(release(70.0, 60.0));

        let moving = h
            .translates()
            .into_iter()
            .filter(|(dx, dy)| *dx != 0.0 || *dy != 0.0)
            .count();
        assert_eq!(moving, 4, "idle frames contribute nothing");
        assert_eq!(h.elements[0].bounds.min, Point::new(60.0, 50.0));
    }

    #[test]
    fn shift_marquee_adds_rotated_extents_and_ignores_empty_corners() {
        let mut tall = rect(2, 300., 200., 200., 30.);
        tall.rotation = std::f32::consts::FRAC_PI_2;
        let mut h = Harness::new(Tool::Select, vec![rect(1, 0., 0., 50., 50.), tall]);
        h.feed(release(25., 25.));
        h.feed_view(
            press(370., 90.),
            View {
                shift: true,
                ..view()
            },
        );
        h.feed(release(410., 140.));
        assert_eq!(h.selection.len(), 2);
        h.elements[1].rotation = std::f32::consts::FRAC_PI_4;
        h.feed(press(310., 260.));
        h.feed(release(350., 290.));
        assert_eq!(h.selection.len(), 0);
    }

    #[test]
    fn drag_over_empty_canvas_selects_by_marquee() {
        let mut h = Harness::new(Tool::Select, vec![rect(1, 400.0, 400.0, 50.0, 50.0)]);

        h.feed(press(0.0, 0.0));
        h.feed(move_to(500.0, 500.0));
        h.feed(release(500.0, 500.0));

        assert!(h.selection.contains(ElementId::from_raw(1)));
    }

    #[test]
    fn a_stationary_release_over_empty_canvas_clears_but_selects_nothing() {
        let mut h = Harness::new(Tool::Select, vec![rect(1, 400.0, 400.0, 50.0, 50.0)]);

        h.feed(press(10.0, 10.0));
        assert!(h.selection.is_empty(), "empty press clears the selection");

        h.feed(release(10.0, 10.0));
        assert!(h.selection.is_empty());
    }

    #[test]
    fn snapping_never_adds_correction_without_candidates() {
        // With a single element on the board there are no candidates, so the
        // movement must be exactly the pointer delta — the regression that
        // doubled every drag.
        let mut h = Harness::new(Tool::Select, vec![rect(1, 100.0, 100.0, 50.0, 50.0)]);

        h.feed(press(110.0, 110.0));
        h.feed(move_to(150.0, 140.0));

        assert_eq!(h.translates(), vec![(40.0, 30.0)]);
    }

    #[test]
    fn snapping_pulls_the_delta_toward_a_candidates_edge_within_the_threshold() {
        // The moving element's right edge lands 3 world units left of the
        // candidate's left edge: the correction adds exactly those 3 units,
        // once.
        let mut h = Harness::new(
            Tool::Select,
            vec![
                rect(1, 100.0, 100.0, 50.0, 50.0),
                rect(2, 200.0, 100.0, 50.0, 50.0),
            ],
        );

        h.feed(press(110.0, 110.0));
        h.feed(move_to(157.0, 115.0));

        let moves = h.translates();
        assert_eq!(moves.len(), 1);
        let (dx, _) = moves[0];
        // Raw delta 47 leaves a 3-unit gap to the candidate's edge: the
        // correction closes it, once.
        assert!((dx - 50.0).abs() < 1e-4);
    }

    #[test]
    fn locked_selected_elements_do_not_translate() {
        let mut locked = rect(1, 100.0, 100.0, 50.0, 50.0);
        locked.locked = true;
        let mut h = Harness::new(Tool::Select, vec![locked]);
        h.selection.set([ElementId::from_raw(1)]);

        h.feed(press(110.0, 110.0));
        h.feed(move_to(150.0, 140.0));

        assert!(h.translates().is_empty());
    }

    #[test]
    fn resize_press_on_a_handle_then_move_emits_geometry() {
        let mut h = Harness::new(Tool::Select, vec![rect(1, 100.0, 100.0, 100.0, 100.0)]);
        h.selection.set([ElementId::from_raw(1)]);

        h.feed(press(197.0, 198.0));
        h.feed(move_to(257.0, 238.0));

        match h.commands.first() {
            Some(Command::SetGeometry { id, bounds, .. }) => {
                assert_eq!(*id, ElementId::from_raw(1));
                assert_eq!(bounds.max, Point::new(260.0, 240.0));
                assert_eq!(bounds.min, Point::new(100.0, 100.0));
            }
            other => assert!(
                matches!(other, Some(Command::SetGeometry { .. })),
                "expected SetGeometry, got {other:?}"
            ),
        }
        let _ = ResizeHandle::SouthEast;
    }

    #[test]
    fn multi_selection_corner_drag_scales_both_members_keeping_the_anchor() {
        let mut h = Harness::new(
            Tool::Select,
            vec![
                rect(1, 0.0, 0.0, 50.0, 50.0),
                rect(2, 100.0, 100.0, 50.0, 50.0),
            ],
        );
        h.selection
            .set([ElementId::from_raw(1), ElementId::from_raw(2)]);

        // SE handle of the union (150,150): press exactly on it, drag out.
        h.feed(press(150.0, 150.0));
        h.feed(move_to(200.0, 200.0));

        let geometries: Vec<(u64, f64, f64, f64, f64)> = h
            .commands
            .iter()
            .filter_map(|c| match c {
                Command::SetGeometry { id, bounds, .. } => Some((
                    id.raw(),
                    bounds.min.x as f64,
                    bounds.min.y as f64,
                    bounds.size().width as f64,
                    bounds.size().height as f64,
                )),
                _ => None,
            })
            .collect();

        // The union doubled (150 -> 300 per axis, ratio 2). Member A anchored
        // at the union's NW corner scales in place; member B's min lands at
        // the drag point.
        assert_eq!(geometries.len(), 2, "both members resized: {geometries:?}");
        for geometry in &geometries {
            let (_, _, _, w, h) = *geometry;
            assert!((w - 66.66667).abs() < 1e-4, "width {w}");
            assert!((h - 66.66667).abs() < 1e-4, "height {h}");
        }
        // Member A anchored at the union origin; member B's min at the drag
        // point minus its scaled size.
        assert!((geometries[0].2 - 0.0).abs() < 1e-4);
        assert!((geometries[1].2 - 133.333_34).abs() < 1e-4);
    }

    #[test]
    fn multi_selection_edge_drag_scales_widths_and_keeps_heights() {
        let mut h = Harness::new(
            Tool::Select,
            vec![
                rect(1, 0.0, 0.0, 50.0, 50.0),
                rect(2, 100.0, 100.0, 50.0, 50.0),
            ],
        );
        h.selection
            .set([ElementId::from_raw(1), ElementId::from_raw(2)]);

        // East handle of the union: press on (150, 75), drag right to (225, any).
        h.feed(press(150.0, 75.0));
        h.feed(move_to(225.0, 75.0));

        let widths: Vec<(u64, f64, f64)> = h
            .commands
            .iter()
            .filter_map(|c| match c {
                Command::SetGeometry { id, bounds, .. } => {
                    Some((id.raw(), bounds.size().width as f64, bounds.min.y as f64))
                }
                _ => None,
            })
            .collect();

        // Both widths scale by 1.5; both y positions and heights untouched.
        assert_eq!(widths, vec![(1, 75.0, 0.0), (2, 75.0, 100.0)]);
    }

    #[test]
    fn tilted_selection_scales_each_axis_and_shift_locks_proportions() -> Result<(), &'static str> {
        let mut a = rect(1, 0., 0., 60., 40.);
        a.rotation = std::f32::consts::FRAC_PI_2;
        let b = rect(2, 100., 100., 50., 50.);
        let mut h = Harness::new(Tool::Select, vec![a, b]);
        h.selection
            .set([ElementId::from_raw(1), ElementId::from_raw(2)]);
        let frame = resize::ResizeFrame::from_members(&h.elements).ok_or("missing handles")?;
        h.feed(press(150., 150.));
        h.feed(move_to(290., 150.));
        assert_eq!(h.elements[0].bounds.size(), Size::new(60., 80.));
        assert_eq!(h.elements[1].bounds.size(), Size::new(100., 50.));
        let next = resize::ResizeFrame::from_members(&h.elements).ok_or("lost handles")?;
        assert!((next.bounds.min.x - frame.bounds.min.x).abs() < 0.001);
        assert_eq!(next.bounds.max, Point::new(290., 150.));
        let edits = step(
            &mut h.state,
            &h.elements,
            &h.selection,
            View {
                shift: true,
                ..view()
            },
            move_to(290., 150.),
        );
        let sizes = edits
            .iter()
            .filter_map(|c| match c {
                Command::SetGeometry { bounds, .. } => Some(bounds.size()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(sizes, vec![Size::new(120., 80.), Size::new(100., 100.)]);
        Ok(())
    }

    #[test]
    fn drag_inside_a_tilted_group_moves_without_resizing() {
        let mut rotated = rect(1, 0.0, 0.0, 50.0, 50.0);
        rotated.rotation = 1.2;
        let mut h = Harness::new(
            Tool::Select,
            vec![rotated, rect(2, 100.0, 100.0, 50.0, 50.0)],
        );
        h.selection
            .set([ElementId::from_raw(1), ElementId::from_raw(2)]);

        h.feed(press(125.0, 125.0));
        h.feed(move_to(150.0, 155.0));

        assert!(h.state.resize.is_none());
        assert_eq!(
            h.commands
                .iter()
                .filter(|command| matches!(command, Command::Translate { .. }))
                .count(),
            2
        );
    }

    #[test]
    fn stale_selection_ids_do_not_intercept_a_canvas_press() {
        let mut h = Harness::new(Tool::Select, Vec::new());
        h.selection
            .set([ElementId::from_raw(1), ElementId::from_raw(2)]);

        h.feed(press(125.0, 125.0));

        assert!(h.state.marquee.is_some());
        assert!(h.selection.is_empty());
    }

    #[test]
    fn connector_keeps_the_order_of_its_endpoints() {
        let mut h = Harness::new(Tool::Connector, Vec::new());
        h.feed(press(150.0, 100.0));
        h.feed(move_to(60.0, 40.0));
        h.feed(PointerEvent::Release {
            at: Point::new(60.0, 40.0),
        });

        assert!(h.commands.iter().any(|command| matches!(
            command, Command::InsertConnector {start, end, ..}
                if *start == Point::new(150.0, 100.0) && *end == Point::new(60.0, 40.0)
        )));
    }

    #[test]
    fn locked_members_are_skipped_by_multi_resize() {
        let mut locked = rect(1, 0.0, 0.0, 50.0, 50.0);
        locked.locked = true;
        let mut h = Harness::new(
            Tool::Select,
            vec![locked, rect(2, 100.0, 100.0, 50.0, 50.0)],
        );
        h.selection
            .set([ElementId::from_raw(1), ElementId::from_raw(2)]);

        h.feed(press(150.0, 150.0));
        h.feed(move_to(225.0, 75.0));

        // Only the unlocked member is resized; the locked one stays put.
        let touched: Vec<u64> = h
            .commands
            .iter()
            .filter_map(|c| match c {
                Command::SetGeometry { id, .. } => Some(id.raw()),
                _ => None,
            })
            .collect();
        assert_eq!(touched, vec![2]);
    }

    #[test]
    fn click_and_empty_canvas_double_click_place_the_same_blank_sticky() {
        let point = at(300., 300.);
        // A stationary click can arrive as just a release.
        for (tool, event) in [
            (Tool::Sticky, PointerEvent::Release { at: point }),
            (Tool::Select, PointerEvent::DoubleClick { at: point }),
        ] {
            let mut h = Harness::new(tool, Vec::new());
            h.feed(event);
            assert!(matches!(
                h.commands.as_slice(),
                [
                    Command::InsertPlaced { kind: ElementKind::Sticky, name, bounds, .. },
                    Command::Commit,
                    Command::SelectInserted
                ] if name.is_empty() && *bounds == Aabb::from_min_size(point, Size::new(180., 180.))
            ));
            assert_eq!(h.state.tool, Tool::Select);
        }
    }

    #[test]
    fn double_click_on_text_opens_the_editor_without_placing() {
        let mut text = rect(1, 100.0, 100.0, 80.0, 40.0);
        text.kind = ElementKind::Text;
        let mut h = Harness::new(Tool::Select, vec![text]);

        h.feed(PointerEvent::DoubleClick {
            at: at(120.0, 120.0),
        });

        assert!(
            h.commands
                .contains(&Command::BeginEditing(ElementId::from_raw(1)))
        );
        assert!(
            !h.commands
                .iter()
                .any(|c| matches!(c, Command::InsertPlaced { .. }))
        );
    }

    #[test]
    fn placing_a_frame_names_it_after_the_existing_frame_count() {
        let mut h = Harness::new(Tool::Frame, vec![rect(1, 0.0, 0.0, 40.0, 40.0)]);

        h.feed(press(300.0, 300.0));
        h.feed(release(300.0, 300.0));

        match h.commands.first() {
            Some(Command::InsertPlaced { name, bounds, .. }) => {
                assert_eq!(name, "Frame 1");
                assert_eq!(bounds.min, Point::new(300.0, 300.0));
            }
            other => assert!(
                matches!(other, Some(Command::InsertPlaced { .. })),
                "expected InsertPlaced, got {other:?}"
            ),
        }
    }

    #[test]
    fn drag_keeps_custom_bounds_and_only_edits_text_and_comments() {
        for tool in [Tool::Sticky, Tool::Text, Tool::Comment] {
            let mut h = Harness::new(tool, Vec::new());
            h.feed(press(280., 190.));
            h.feed(release(10., 40.));
            assert!(
                matches!(h.commands.first(), Some(Command::InsertPlaced {bounds,..})
                if bounds.min == at(10.,40.) && bounds.size() == Size::new(270.,150.))
            );
            assert!(h.commands.contains(&Command::SelectInserted));
            assert_eq!(
                h.commands.contains(&Command::BeginEditingInserted),
                tool != Tool::Sticky
            );
            assert_eq!(h.state.tool, Tool::Select);
        }
    }

    #[test]
    fn fast_selection_gestures_apply_the_release_exactly_once() {
        let mut h = Harness::new(Tool::Select, vec![rect(1, 100., 100., 100., 100.)]);
        h.feed(press(130., 130.));
        h.feed(release(230., 300.));
        assert_eq!(h.translates(), vec![(100., 170.)]);
        h.feed(press(300., 370.));
        h.feed(release(350., 420.));
        assert!(
            h.commands
                .iter()
                .any(|c| matches!(c,Command::SetGeometry{bounds,..}
            if bounds.max == at(350.,420.)))
        );
    }

    #[test]
    fn a_bare_click_with_the_select_tool_selects_the_element_under_it() {
        let mut h = Harness::new(Tool::Select, vec![rect(1, 100.0, 100.0, 50.0, 50.0)]);

        h.feed(release(120.0, 120.0));

        assert!(h.selection.contains(ElementId::from_raw(1)));
    }

    #[test]
    fn a_bare_click_over_empty_canvas_clears_the_selection() {
        let mut h = Harness::new(Tool::Select, vec![rect(1, 100.0, 100.0, 50.0, 50.0)]);
        h.selection.set([ElementId::from_raw(1)]);

        h.feed(release(400.0, 400.0));

        assert!(h.selection.is_empty());
    }

    /// A tiny deterministic PRNG (LCG): model-based sequences stay stable
    /// across runs without a property-test dependency.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 33) as f32 / (u32::MAX as f32)) * 600.0 + 20.0
        }

        fn flip(&mut self) -> bool {
            self.next() > 320.0
        }
    }

    /// Model-based property: for random press/move/release sequences (with
    /// idle frames and re-pressed points mixed in), the moved element always
    /// ends exactly at press + pointer delta — tracking is exact regardless
    /// of how the driver chops the gesture.
    #[test]
    fn random_event_sequences_always_track_the_pointer_exactly() {
        let mut seed = Lcg(0x5EED_1234_ABCD_0001);
        for round in 0..64u64 {
            let mut h = Harness::new(Tool::Select, vec![rect(1, 200.0, 200.0, 60.0, 60.0)]);
            // The press must land inside the element for the move to start.
            let press_at = (200.0 + seed.next() % 55.0, 200.0 + seed.next() % 55.0);
            h.feed(press(press_at.0, press_at.1));

            let waypoints = 1 + (round % 7) as usize;
            // A release can be a new sample or repeat the final waypoint.
            let mut last_waypoint = press_at;
            for _ in 0..waypoints {
                let at = (seed.next(), seed.next());
                h.feed(move_to(at.0, at.1));
                if seed.flip() {
                    // An idle frame: the driver re-delivered the same point.
                    h.feed(move_to(at.0, at.1));
                }
                last_waypoint = at;
            }
            if seed.flip() {
                last_waypoint = (seed.next(), seed.next());
            }
            h.feed(release(last_waypoint.0, last_waypoint.1));

            let element = &h.elements[0];
            let expected_min = (
                200.0 + (last_waypoint.0 - press_at.0),
                200.0 + (last_waypoint.1 - press_at.1),
            );
            let actual = element.bounds.min;
            assert!(
                (actual.x - expected_min.0).abs() < 1e-3
                    && (actual.y - expected_min.1).abs() < 1e-3,
                "round {round}: element at ({:.3},{:.3}), expected ({:.3},{:.3})",
                actual.x,
                actual.y,
                expected_min.0,
                expected_min.1
            );
        }
    }

    #[test]
    fn release_finishes_a_fast_drag_even_when_the_preview_lags()
    -> Result<(), Box<dyn std::error::Error>> {
        for tool in [
            Tool::Rect,
            Tool::Ellipse,
            Tool::Line,
            Tool::Connector,
            Tool::Pen,
        ] {
            for preview in [false, true] {
                let mut h = Harness::new(tool, vec![]);
                h.feed(press(300., 200.));
                if preview {
                    h.feed(move_to(270., 150.));
                }
                h.feed(release(50., 70.));
                match h.commands.first().ok_or("missing drawing")? {
                    Command::InsertShape { bounds, .. } | Command::InsertStroke { bounds, .. } => {
                        assert_eq!(*bounds, Aabb::from_two_points(at(50., 70.), at(300., 200.)));
                    }
                    Command::InsertConnector { start, end, .. } => {
                        assert_eq!([*start, *end], [at(300., 200.), at(50., 70.)]);
                    }
                    other => return Err(format!("unexpected {other:?}").into()),
                }
                assert!(h.state.draft.is_none() && h.state.press.is_none());
            }
        }
        Ok(())
    }

    #[test]
    fn clicks_tolerate_jitter_and_keep_a_usable_size_at_extreme_zoom()
    -> Result<(), Box<dyn std::error::Error>> {
        for (zoom, width) in [(1. / 1024., 40.), (1., 160.), (1024., 320.)] {
            let v = View {
                zoom,
                centered: true,
                shift: true,
                ..view()
            };
            let mut s = GestureState {
                tool: Tool::Ellipse,
                ..Default::default()
            };
            let selection = Selection::new();
            step(&mut s, &[], &selection, v, press(0., 0.));
            let commands = step(&mut s, &[], &selection, v, release(2. / zoom, 0.));
            let Some(Command::InsertShape { bounds, .. }) = commands.first() else {
                return Err("missing ellipse".into());
            };
            let radius = width * 0.5 / zoom;
            assert_eq!(bounds.min, at(-radius, -radius));
            assert_eq!(bounds.max, at(radius, radius));
        }
        Ok(())
    }

    #[test]
    fn constrained_tools_match_their_previews() -> Result<(), Box<dyn std::error::Error>> {
        let mut v = view();
        v.shift = true;
        v.fill = 0xFFAA_EEEE;
        for tool in [Tool::Rect, Tool::Ellipse, Tool::Line] {
            let mut state = GestureState {
                tool,
                ..Default::default()
            };
            let selection = Selection::new();
            for event in [press(100., 100.), move_to(35., 80.)] {
                assert!(step(&mut state, &[], &selection, v, event).is_empty());
            }
            let commands = step(&mut state, &[], &selection, v, release(35., 80.));
            match commands.first().ok_or("missing drawing")? {
                Command::InsertShape {
                    bounds,
                    fill,
                    stroke,
                    ..
                } => {
                    assert_eq!(bounds.size(), Size::new(65., 65.));
                    assert_eq!((*fill, *stroke), (v.fill, v.pen_color));
                }
                Command::InsertConnector {
                    start,
                    end,
                    arrow: false,
                    ..
                } => {
                    assert_eq!([*start, *end], [at(100., 100.), at(35., 100.)])
                }
                other => return Err(format!("unexpected {other:?}").into()),
            }
            assert_eq!(state.tool, Tool::Select);
        }
        Ok(())
    }

    #[test]
    fn erasing_hits_the_line_in_screen_space_and_respects_locks()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut line = rect(1, 0., 0., 100., 100.).with_points(vec![at(0., 0.), at(100., 100.)]);
        line.kind = ElementKind::Stroke;
        assert!(topmost_at_zoom(std::slice::from_ref(&line), at(10., 80.), 1.).is_none());
        assert!(topmost_at_zoom(std::slice::from_ref(&line), at(10., 14.), 1.).is_some());
        assert!(topmost_at_zoom(std::slice::from_ref(&line), at(10., 14.), 4.).is_none());
        let mut h = Harness::new(Tool::Eraser, vec![line]);
        h.feed(release(50., 50.));
        assert!(
            matches!(h.commands.as_slice(), [Command::Erase {points,..}] if points == &[at(50.,50.)])
        );
        h.elements[0].locked = true;
        assert!(topmost_at_zoom(&h.elements, at(50., 50.), 1.).is_none());
        Ok(())
    }

    #[test]
    fn framing_a_drawing_keeps_it_selectable() -> Result<(), Box<dyn std::error::Error>> {
        let mut frame = rect(2, 0., 0., 100., 100.);
        frame.kind = ElementKind::Frame;
        let objects = [rect(1, 10., 10., 40., 40.), frame];
        for (x, index) in [(25., 0), (80., 1)] {
            let hit = topmost_at_zoom(&objects, Point::new(x, x), 1.).ok_or("no hit")?;
            assert_eq!(hit.id, objects[index].id);
        }
        Ok(())
    }

    #[test]
    fn dragged_frame_uses_the_drawn_bounds() -> Result<(), Box<dyn std::error::Error>> {
        let mut h = Harness::new(Tool::Frame, vec![]);
        h.feed(press(120., 200.));
        h.feed(move_to(20., 40.));
        h.feed(release(20., 40.));
        assert!(
            matches!(h.commands.first(),Some(Command::InsertPlaced{kind:ElementKind::Frame,bounds,..}) if bounds.min==at(20.,40.) && bounds.size()==Size::new(100.,160.))
        );
        assert!(h.state.draft.is_none());
        Ok(())
    }

    #[test]
    fn escape_drops_the_draft_and_then_clears_the_selection() {
        let mut h = Harness::new(Tool::Select, Vec::new());
        h.feed(press(10.0, 10.0));
        h.feed(move_to(40.0, 40.0));

        let commands = cancel(&mut h.state);
        assert!(commands.is_empty(), "the marquee is consumed first");

        let commands = cancel(&mut h.state);
        assert_eq!(commands, vec![Command::ClearSelection]);
    }
}
