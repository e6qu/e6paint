//! Shared handle positions and wire gestures. All tolerances are in screen points.
use crate::{
    Selection, Tool,
    gesture::{CLICK_SLOP_PX, Command, Draft, GestureState, PointerEvent, View},
};
use e6_scene::{Anchor, Element, ElementId, Point, Side};

pub fn handle(e: &Element, side: Side, zoom: f32) -> Point {
    let d = side.direction();
    let c = e.bounds.center();
    let p = Point::new(
        c.x + d.x * (e.bounds.size().width * 0.5 + 19. / zoom),
        c.y + d.y * (e.bounds.size().height * 0.5 + 19. / zoom),
    );
    e6_scene::geom::rotate_about(p, c, e.rotation)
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
            if let Some(side) = Side::ALL
                .into_iter()
                .min_by(|&a, &b| distance(node.port(a), at).total_cmp(&distance(node.port(b), at)))
            {
                let p = node.port(side);
                if distance(p, at) * view.zoom <= 14. || node.bounds.contains(node.to_local(at)) {
                    return (p, Some(Anchor { id: node.id, side }));
                }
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
        .find(|e| selection.contains(e.id) && !e.locked && !e.hidden)?;
    let (at, click) = match event {
        PointerEvent::Press { at } => (at, false),
        PointerEvent::Release { at } => (at, true),
        _ => return None,
    };
    if e.is_node() {
        let side = Side::ALL
            .into_iter()
            .find(|side| distance(at, handle(e, *side, view.zoom)) * view.zoom <= 8.)?;
        let source = Anchor { id: e.id, side };
        if click {
            return Some(vec![Command::Grow(source)]);
        }
        let start = e.port(side);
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

pub fn step(
    state: &mut GestureState,
    elements: &[Element],
    view: View,
    event: PointerEvent,
) -> Vec<Command> {
    match event {
        PointerEvent::Press { at } => {
            let (start, anchor) = snap(elements, at, view, None);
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
                ..
            }) = &mut state.draft
            {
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
                        target = Point::new(
                            start.x + length.copysign(dx),
                            start.y + length.copysign(dy),
                        );
                    }
                }
                (*end, anchors[1]) = snap(elements, target, view, anchors[0].map(|a| a.id));
            }
        }
        PointerEvent::Release { at } => {
            let (mut start, mut end, mut anchors, editing) = match state.draft.take() {
                Some(Draft::Connector {
                    start,
                    end,
                    anchors,
                    editing,
                }) => (start, end, anchors, editing),
                None => (at, Point::new(at.x + 160., at.y), [None; 2], None),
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
