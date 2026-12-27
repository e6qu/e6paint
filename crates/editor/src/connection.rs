//! Shared handle positions and wire gestures. All tolerances are in screen points.
use crate::{
    Selection, Tool,
    gesture::{CLICK_SLOP_PX, Command, Draft, GestureState, PointerEvent, View},
};
use e6_scene::{Anchor, Element, ElementId, Point, Side};

pub fn handle(e: &Element, side: Side, zoom: f32) -> Option<Point> {
    let d = side.direction();
    let c = e.bounds.center();
    if e.is_compound() {
        let port = e.attachment_port(side)?;
        let (dx, dy) = e6_scene::geom::rotate_vec(d.x * 19. / zoom, d.y * 19. / zoom, e.rotation);
        return Some(Point::new(port.x + dx, port.y + dy));
    }
    let p = Point::new(
        c.x + d.x * (e.bounds.size().width * 0.5 + 19. / zoom),
        c.y + d.y * (e.bounds.size().height * 0.5 + 19. / zoom),
    );
    Some(e6_scene::geom::rotate_about(p, c, e.rotation))
}

fn distance(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

pub fn snap(
    elements: &[Element],
    at: Point,
    view: View,
    exclude: Option<ElementId>,
) -> (Point, Option<Anchor>) {
    if !view.free {
        for node in elements
            .iter()
            .rev()
            .filter(|e| e.is_node() && !e.hidden && Some(e.id) != exclude)
        {
            let p = node.to_local(at);
            let margin = 14. / view.zoom;
            if p.x < node.bounds.min.x - margin
                || p.x > node.bounds.max.x + margin
                || p.y < node.bounds.min.y - margin
                || p.y > node.bounds.max.y + margin
            {
                continue;
            }
            if let Some((side, p)) = Side::ALL
                .into_iter()
                .filter_map(|side| node.attachment_port(side).map(|p| (side, p)))
                .min_by(|&(_, a), &(_, b)| distance(a, at).total_cmp(&distance(b, at)))
                && (distance(p, at) * view.zoom <= 14. || node.accepts_attachment_at(at))
            {
                return (p, Some(Anchor { id: node.id, side }));
            }
        }
    }
    (at, None)
}

pub fn start_handle(
    state: &mut GestureState,
    elements: &[Element],
    selection: &Selection,
    view: View,
    event: PointerEvent,
) -> Option<Vec<Command>> {
    if selection.len() != 1
        || state.drag.is_some()
        || state.resize.is_some()
        || state.marquee.is_some()
    {
        return None;
    }
    let e = elements
        .iter()
        .find(|e| selection.contains(e.id) && !e.locked && e.visible_on_canvas())?;
    let (at, click) = match event {
        PointerEvent::Press { at } => (at, false),
        PointerEvent::Release { at } => (at, true),
        _ => return None,
    };
    if e.is_node() {
        let side = Side::ALL.into_iter().find(|side| {
            handle(e, *side, view.zoom).is_some_and(|p| distance(at, p) * view.zoom <= 8.)
        })?;
        let source = Anchor { id: e.id, side };
        if click {
            return Some(vec![Command::Grow(source)]);
        }
        let start = e.attachment_port(side)?;
        state.draft = Some(Draft::Connector {
            start,
            end: at,
            anchors: [Some(source), None],
            editing: None,
        });
    } else if e.is_line() && !click && e.rotation == 0. {
        let index = e
            .points
            .iter()
            .position(|&p| distance(at, p) * view.zoom <= 10.)?;
        let mut anchors = e.diagram.anchors;
        if index == 0 {
            anchors.swap(0, 1);
        }
        state.draft = Some(Draft::Connector {
            start: e.points[1 - index],
            end: at,
            anchors,
            editing: Some((e.id, index == 0)),
        });
    } else {
        return None;
    }
    Some(Vec::new())
}

fn endpoint(
    elements: &[Element],
    start: Point,
    at: Point,
    view: View,
    anchor: Option<Anchor>,
    editing: Option<(ElementId, bool)>,
) -> (Point, Option<Anchor>) {
    let mut target = at;
    if view.shift {
        let dx = at.x - start.x;
        let dy = at.y - start.y;
        if dy.abs() < dx.abs() * 0.4142 {
            target.y = start.y;
        } else if dx.abs() < dy.abs() * 0.4142 {
            target.x = start.x;
        } else {
            let length = (dx.abs() + dy.abs()) * 0.5;
            target = Point::new(start.x + length.copysign(dx), start.y + length.copysign(dy));
        }
    }
    let port = snap(elements, target, view, anchor.map(|a| a.id));
    if port.1.is_none()
        && !view.shift
        && let Some(p) = crate::snap::point(elements, target, view, editing.map(|(id, _)| id), true)
    {
        return (p, None);
    }
    port
}

pub fn step(
    state: &mut GestureState,
    elements: &[Element],
    view: View,
    event: PointerEvent,
) -> Vec<Command> {
    match event {
        PointerEvent::Press { at } => {
            state.press = Some(at);
            let (start, anchor) = endpoint(elements, at, at, view, None, None);
            state.snap_point = (start != at).then_some(start);
            state.draft = Some(Draft::Connector {
                start,
                end: start,
                anchors: [anchor, None],
                editing: None,
            });
        }
        PointerEvent::Move { at } => {
            if let Some(Draft::Connector {
                start,
                end,
                anchors,
                editing,
            }) = &mut state.draft
            {
                (*end, anchors[1]) = endpoint(elements, *start, at, view, anchors[0], *editing);
                state.snap_point = (!view.shift && *end != at).then_some(*end);
            }
        }
        PointerEvent::Release { at } => {
            let press = state.press.take();
            let stamp = |p: Point| {
                (
                    p,
                    Point::new(p.x + crate::gesture::stamp_width(view.zoom), p.y),
                    [None; 2],
                    None,
                )
            };
            let (mut start, mut end, mut anchors, editing) = match state.draft.take() {
                Some(Draft::Connector {
                    start,
                    mut anchors,
                    editing,
                    ..
                }) => {
                    if let Some(p) = press
                        && distance(p, at) * view.zoom <= CLICK_SLOP_PX
                    {
                        stamp(p)
                    } else {
                        let (end, anchor) =
                            endpoint(elements, start, at, view, anchors[0], editing);
                        anchors[1] = anchor;
                        (start, end, anchors, editing)
                    }
                }
                None => stamp(at),
                _ => return Vec::new(),
            };
            if distance(start, end) * view.zoom <= CLICK_SLOP_PX {
                return Vec::new();
            }
            if let Some((id, reverse)) = editing {
                if reverse {
                    std::mem::swap(&mut start, &mut end);
                    anchors.swap(0, 1);
                }
                return vec![
                    Command::Reconnect {
                        id,
                        points: [start, end],
                        anchors,
                    },
                    Command::Commit,
                ];
            }
            let arrow = state.tool != Tool::Line;
            state.tool = Tool::Select;
            return vec![
                Command::InsertConnector {
                    start,
                    end,
                    arrow,
                    anchors,
                },
                Command::Commit,
                Command::SelectInserted,
            ];
        }
        PointerEvent::DoubleClick { .. } => {}
    }
    Vec::new()
}
