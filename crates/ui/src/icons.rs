//! Original line icons on a 24-point grid, shared by the toolbar and flyouts.
use e6_editor::Tool;
use egui::{Color32, Painter, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Tool(Tool),
    Smooth,
    Effects,
    Flame,
    Bolt,
    Glow,
    Pulse,
    Duplicate,
    Options,
    Templates,
    Shapes,
    Triangle,
    Share,
    Project,
    Repeat,
    Work,
    Agent,
    Filter,
    Console,
    Macro(bool),
    Pivot,
    Rotate(bool),
    Flip(bool),
    Combine,
    Split,
    Boolean(e6_scene::appearance::BooleanOp),
    Grid,
    Alignment(e6_editor::align::AlignMode),
    Group,
    Ungroup,
    Align,
    TextAlign(e6_scene::TextAlign),
    Visibility(bool),
    Lock(bool),
    Up,
    Down,
    Route,
    Pause,
    Pin,
    Diagram,
    More,
    Undo,
    Redo,
    Layers,
    Map,
    Tutorial,
    Help,
    Fit,
    Leaves,
    Maximize,
    Plus,
    Minus,
    Menu,
    Play,
    Motion,
    Timeline,
    Scenes,
    Deck,
    Beside,
    Below,
    Inset,
    Infinity,
    Search,
    Close,
    Home,
    Back,
    Next,
    People,
    Sticker,
    Code,
    Logo,
    Clock,
    Moon,
    Sun,
    Trash,
}

pub fn paint(p: &Painter, r: Rect, icon: Icon, color: Color32) {
    let s = (r.height() * 0.62).min(24.) / 24.;
    let pt = |x: f32, y: f32| r.center() + egui::vec2(x - 12., y - 12.) * s;
    let stroke = Stroke::new(1.7 * s, color);
    let path = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            stroke,
        ));
    };
    let circle = |x, y, d| {
        p.circle_stroke(pt(x, y), d * s, stroke);
    };
    let rect = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_min_max(pt(x, y), pt(x + w, y + h)),
            2.,
            stroke,
            StrokeKind::Middle,
        );
    };
    let fill = |pts: &[(f32, f32)], ink| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            ink,
            Stroke::NONE,
        ));
    };
    match icon {
        Icon::Leaves => {
            path(&[(12., 22.), (12., 13.), (18., 7.)]);
            path(&[
                (12., 14.),
                (12., 9.),
                (15., 5.),
                (22., 3.),
                (21., 9.),
                (18., 13.),
                (12., 14.),
            ]);
            path(&[
                (12., 18.),
                (6., 17.),
                (3., 14.),
                (2., 9.),
                (7., 10.),
                (10., 12.),
                (12., 18.),
            ]);
        }
        Icon::Maximize => rect(3., 3., 18., 18.),
        Icon::Work => {
            rect(2., 2., 8., 8.);
            rect(14., 2., 8., 8.);
            rect(2., 14., 8., 8.);
            path(&[(14., 18.), (22., 18.)]);
            path(&[(18., 14.), (18., 22.)]);
        }
        Icon::Agent => {
            rect(3., 6., 18., 15.);
            path(&[(12., 3.), (12., 6.)]);
            p.circle_filled(pt(12., 2.), 1.8 * s, color);
            for x in [8., 16.] {
                p.circle_filled(pt(x, 12.), 1.65 * s, color);
            }
            for x in [0.8, 23.2] {
                path(&[(x, 11.), (x, 16.)]);
            }
            path(&[(9., 16.), (10., 17.), (14., 17.), (15., 16.)]);
        }
        Icon::Filter => {
            path(&[
                (2., 4.),
                (22., 4.),
                (14., 13.),
                (14., 19.),
                (10., 21.),
                (10., 13.),
                (2., 4.),
            ]);
        }
        Icon::Console => {
            rect(1., 3., 22., 18.);
            path(&[(5., 8.), (9., 12.), (5., 16.)]);
            path(&[(12., 16.), (18., 16.)]);
        }
        Icon::Macro(recording) => {
            path(&[(6., 3.), (2., 3.), (2., 21.), (6., 21.)]);
            path(&[(18., 3.), (22., 3.), (22., 21.), (18., 21.)]);
            if recording {
                p.rect_filled(Rect::from_min_max(pt(7., 7.), pt(17., 17.)), 2., color);
            } else {
                p.circle_filled(pt(12., 12.), 5. * s, Color32::from_rgb(227, 67, 87));
            }
        }
        Icon::Pivot => {
            circle(12., 12., 7.);
            path(&[(12., 1.), (12., 23.)]);
            path(&[(1., 12.), (23., 12.)]);
        }
        Icon::Rotate(right) => {
            let x = |x| if right { x } else { 24. - x };
            path(&[(x(21.), 4.), (x(21.), 10.), (x(15.), 10.)]);
            path(&[
                (x(21.), 10.),
                (x(18.), 5.),
                (x(12.), 3.),
                (x(6.), 5.),
                (x(3.), 11.),
                (x(5.), 18.),
                (x(11.), 21.),
                (x(17.), 20.),
                (x(20.), 16.),
            ]);
        }
        Icon::Flip(vertical) => {
            let at = |x, y| if vertical { pt(y, x) } else { pt(x, y) };
            for x in [2., 22.] {
                let edge = if x < 12. { 9. } else { 15. };
                p.add(Shape::convex_polygon(
                    vec![at(x, 19.), at(edge, 5.), at(edge, 19.)],
                    if x < 12. { color } else { Color32::TRANSPARENT },
                    stroke,
                ));
            }
            for y in [2., 8., 14., 20.] {
                p.line_segment([at(12., y), at(12., y + 2.)], stroke);
            }
        }
        Icon::Split => {
            rect(1., 9., 8., 12.);
            rect(15., 9., 8., 12.);
            for (x, d) in [(2., 1.), (22., -1.)] {
                p.line_segment([pt(x, 5.), pt(x + 7. * d, 5.)], stroke);
                p.line_segment([pt(x, 5.), pt(x + 3. * d, 2.)], stroke);
            }
        }
        Icon::Combine => {
            rect(2., 2., 13., 13.);
            p.circle_filled(pt(15., 15.), 7. * s, color);
        }
        Icon::Boolean(op) => {
            use e6_scene::appearance::BooleanOp::*;
            let shade = |x, y, w, h| {
                p.rect_filled(Rect::from_min_max(pt(x, y), pt(x + w, y + h)), 0., color);
            };
            if matches!(op, Union | Exclude | Subtract) {
                shade(2., 2., 13., 7.);
                shade(2., 9., 7., 6.);
            }
            if matches!(op, Union | Exclude) {
                shade(15., 9., 7., 13.);
                shade(9., 15., 6., 7.);
            }
            if matches!(op, Union | Intersect) {
                shade(9., 9., 6., 6.);
            }
            rect(2., 2., 13., 13.);
            rect(9., 9., 13., 13.);
        }
        Icon::Grid => {
            for x in [2., 13.] {
                for y in [2., 13.] {
                    rect(x, y, 9., 9.);
                }
            }
        }
        Icon::Alignment(mode) => {
            use e6_editor::align::AlignMode::*;
            let vertical = matches!(mode, Top | CenterV | Bottom | DistributeV | EqualGapsV);
            let xy = |x, y| if vertical { pt(y, x) } else { pt(x, y) };
            let bar = |x, y, w, h| {
                p.rect_filled(Rect::from_two_pos(xy(x, y), xy(x + w, y + h)), 1., color);
            };
            if matches!(mode, EqualGapsH | EqualGapsV) {
                for (x, w) in [(1., 3.), (8., 7.), (19., 4.)] {
                    bar(x, 5., w, 14.);
                }
                for x in [5., 16.] {
                    p.line_segment([xy(x, 12.), xy(x + 2., 12.)], stroke);
                }
            } else if matches!(mode, DistributeH | DistributeV) {
                for x in [2., 10., 18.] {
                    bar(x, 5., 4., 14.);
                }
            } else {
                let t = match mode {
                    Left | Top => 0.,
                    Right | Bottom => 1.,
                    _ => 0.5,
                };
                let x = 2. + 20. * t;
                p.line_segment([xy(x, 2.), xy(x, 22.)], stroke);
                for (y, width) in [(5., 16.), (14., 10.)] {
                    bar(x - width * t, y, width, 5.);
                }
            }
        }
        Icon::Triangle => path(&[(12., 3.), (22., 20.), (2., 20.), (12., 3.)]),
        Icon::Tutorial => {
            path(&[(1., 9.), (12., 4.), (23., 9.), (12., 14.), (1., 9.)]);
            path(&[
                (5., 11.),
                (5., 16.),
                (8., 18.),
                (12., 19.),
                (16., 18.),
                (19., 16.),
                (19., 11.),
            ]);
            path(&[(22., 10.), (22., 16.)]);
        }
        Icon::Lock(on) => {
            rect(5., 10., 14., 11.);
            path(&[
                (8., 10.),
                (8., 6.),
                (10., 3.),
                (14., 3.),
                (16., 6.),
                (16., if on { 10. } else { 6. }),
            ]);
            path(&[(12., 14.), (12., 17.)]);
        }
        Icon::Deck => {
            rect(2., 3., 20., 14.);
            path(&[(12., 17.), (12., 21.)]);
            path(&[(7., 21.), (17., 21.)]);
            fill(&[(10., 7.), (15., 10.), (10., 13.)], color);
        }
        Icon::Beside => {
            rect(1., 6., 10., 12.);
            rect(14., 6., 9., 12.);
            path(&[(16., 12.), (21., 12.)]);
            path(&[(18.5, 9.5), (18.5, 14.5)]);
        }
        Icon::Below => {
            rect(4., 1., 16., 9.);
            rect(4., 13., 16., 10.);
            path(&[(9., 18.), (15., 18.)]);
            path(&[(12., 15.), (12., 21.)]);
        }
        Icon::Inset => {
            rect(1., 4., 22., 16.);
            rect(10., 9., 10., 8.);
        }
        Icon::Infinity => {
            path(&[
                (12., 12.),
                (8., 7.5),
                (5., 7.),
                (2., 9.),
                (1., 12.),
                (2., 15.),
                (5., 17.),
                (8., 16.5),
                (16., 7.5),
                (19., 7.),
                (22., 9.),
                (23., 12.),
                (22., 15.),
                (19., 17.),
                (16., 16.5),
                (12., 12.),
            ]);
        }
        Icon::Search => {
            circle(10., 10., 7.);
            path(&[(15., 15.), (21., 21.)]);
        }
        Icon::Scenes => {
            rect(2., 8., 20., 13.);
            path(&[(2., 8.), (1., 4.), (20., 1.), (21., 5.), (2., 8.)]);
            for x in [6., 12., 18.] {
                let y = 4. - (x - 1.) * 3. / 19.;
                path(&[(x - 2., y + 0.3), (x + 1., y + 3.6)]);
            }
            fill(&[(10., 11.), (16., 14.5), (10., 18.)], color);
        }
        Icon::Timeline => {
            for (x, y) in [(7., 6.), (16., 12.), (10., 18.)] {
                path(&[(2., y), (x - 3., y)]);
                path(&[(x + 3., y), (22., y)]);
                fill(&[(x - 3., y), (x, y - 3.), (x + 3., y), (x, y + 3.)], color);
            }
        }
        Icon::Project => {
            path(&[(2., 8.), (2., 4.), (22., 4.), (22., 19.), (14., 19.)]);
            for r in [5., 9.] {
                path(&[
                    (2., 20. - r),
                    (2. + r * 0.38, 20. - r * 0.92),
                    (2. + r * 0.71, 20. - r * 0.71),
                    (2. + r * 0.92, 20. - r * 0.38),
                    (2. + r, 20.),
                ]);
            }
            p.circle_filled(pt(2.5, 19.5), 1.65 * s, color);
        }
        Icon::Share => {
            circle(5., 12., 3.);
            for y in [5., 19.] {
                circle(19., y, 3.);
                let dy = (y - 12.) * 0.2;
                path(&[(8., 12. + dy), (16., y - dy)]);
            }
        }
        Icon::Repeat => {
            path(&[(3., 11.), (3., 7.), (5., 5.), (20., 5.), (17., 2.)]);
            path(&[(20., 5.), (17., 8.)]);
            path(&[(21., 13.), (21., 17.), (19., 19.), (4., 19.), (7., 22.)]);
            path(&[(4., 19.), (7., 16.)]);
        }
        Icon::Group | Icon::Ungroup => {
            rect(6., 6., 7., 7.);
            rect(11., 11., 7., 7.);
            if icon == Icon::Group {
                rect(2., 2., 20., 20.);
            } else {
                path(&[(2., 7.), (2., 2.), (7., 2.)]);
                path(&[(22., 17.), (22., 22.), (17., 22.)]);
            }
        }
        Icon::Visibility(visible) => {
            path(&[
                (1., 12.),
                (5., 7.),
                (9., 5.),
                (15., 5.),
                (19., 7.),
                (23., 12.),
                (19., 17.),
                (15., 19.),
                (9., 19.),
                (5., 17.),
                (1., 12.),
            ]);
            circle(12., 12., 3.);
            if !visible {
                path(&[(3., 3.), (21., 21.)]);
            }
        }
        Icon::Up | Icon::Down => {
            let y = |v: f32| if icon == Icon::Up { v } else { 24. - v };
            path(&[(5., y(11.)), (12., y(4.)), (19., y(11.))]);
            path(&[(12., y(4.)), (12., y(20.))]);
        }
        Icon::TextAlign(align) => {
            for y in [4., 14.] {
                path(&[(3., y), (21., y)]);
            }
            let x = match align {
                e6_scene::TextAlign::Center => 6.,
                e6_scene::TextAlign::Right => 9.,
                _ => 3.,
            };
            for y in [9., 19.] {
                path(&[(x, y), (x + 12., y)]);
            }
        }
        Icon::Align => {
            path(&[(3., 2.), (3., 22.)]);
            rect(7., 5., 14., 5.);
            rect(7., 14., 9., 5.);
        }
        Icon::Route => {
            circle(4., 18., 2.);
            path(&[(6., 18.), (12., 18.), (12., 6.), (22., 6.), (18., 2.)]);
            path(&[(22., 6.), (18., 10.)]);
        }
        Icon::Pause => {
            for x in [8., 16.] {
                p.line_segment([pt(x, 4.), pt(x, 20.)], Stroke::new(4. * s, color));
            }
        }
        Icon::Pin => {
            path(&[
                (7., 3.),
                (17., 3.),
                (15., 5.),
                (15., 11.),
                (18., 14.),
                (6., 14.),
                (9., 11.),
                (9., 5.),
                (7., 3.),
            ]);
            path(&[(12., 14.), (12., 22.)]);
        }
        Icon::Diagram => {
            rect(9., 2., 6., 6.);
            path(&[(12., 8.), (12., 12.), (5., 12.), (5., 16.)]);
            path(&[(12., 12.), (19., 12.), (19., 16.)]);
            rect(2., 16., 6., 6.);
            rect(16., 16., 6., 6.);
        }
        Icon::Duplicate => {
            rect(8., 8., 13., 13.);
            path(&[(5., 16.), (3., 16.), (3., 3.), (16., 3.), (16., 5.)]);
        }
        Icon::Options => {
            for x in [5., 12., 19.] {
                p.circle_filled(pt(x, 12.), 1.8 * s, color);
            }
        }
        Icon::Map => {
            path(&[
                (2., 5.),
                (9., 2.),
                (15., 5.),
                (22., 2.),
                (22., 19.),
                (15., 22.),
                (9., 19.),
                (2., 22.),
                (2., 5.),
            ]);
            path(&[(9., 2.), (9., 19.)]);
            path(&[(15., 5.), (15., 22.)]);
        }
        Icon::Logo => {
            for (shift, ink) in [(6., Color32::from_rgb(179, 171, 255)), (0., color)] {
                fill(
                    &[
                        (1., 7. + shift),
                        (12., 1. + shift),
                        (23., 7. + shift),
                        (12., 13. + shift),
                    ],
                    ink,
                );
            }
            p.line_segment([pt(8., 7.), pt(15., 7.)], Stroke::new(2., Color32::WHITE));
        }
        Icon::Flame => {
            path(&[
                (12., 22.),
                (7., 20.),
                (5., 16.),
                (5., 12.),
                (8., 7.),
                (9., 12.),
                (12., 8.),
                (12., 2.),
                (18., 9.),
                (20., 15.),
                (18., 20.),
                (12., 22.),
            ]);
            path(&[(10., 21.), (10., 17.), (13., 13.), (15., 18.), (14., 21.)]);
        }
        Icon::Bolt => path(&[
            (14., 2.),
            (4., 14.),
            (11., 14.),
            (9., 22.),
            (20., 9.),
            (13., 9.),
            (14., 2.),
        ]),
        Icon::Glow => {
            circle(12., 12., 4.);
            circle(12., 12., 7.);
            circle(12., 12., 10.);
        }
        Icon::Pulse => path(&[
            (1., 12.),
            (6., 12.),
            (9., 4.),
            (13., 20.),
            (17., 8.),
            (19., 12.),
            (23., 12.),
        ]),
        Icon::Effects => {
            path(&[
                (10., 3.),
                (12., 10.),
                (19., 12.),
                (12., 14.),
                (10., 21.),
                (8., 14.),
                (2., 12.),
                (8., 10.),
                (10., 3.),
            ]);
            path(&[(19., 2.), (19., 8.)]);
            path(&[(16., 5.), (22., 5.)]);
        }
        Icon::Smooth => {
            path(&[
                (2., 16.),
                (5., 17.),
                (8., 16.),
                (10., 13.),
                (13., 7.),
                (16., 5.),
                (19., 5.),
                (22., 7.),
            ]);
            path(&[(3., 10.), (6., 6.), (9., 10.)]);
            path(&[(15., 14.), (18., 18.), (21., 14.)]);
        }
        Icon::Tool(t) => match t {
            Tool::Select => {
                fill(&[(4., 2.), (21., 11.), (12., 13.), (8., 21.)], color);
                path(&[(10., 11.), (17., 20.)]);
            }
            Tool::Pan => path(&[
                (6., 12.),
                (6., 5.),
                (8., 4.),
                (9., 5.),
                (9., 11.),
                (9., 3.),
                (11., 2.),
                (12., 3.),
                (12., 11.),
                (12., 4.),
                (14., 3.),
                (15., 4.),
                (15., 11.),
                (15., 6.),
                (17., 5.),
                (18., 7.),
                (18., 16.),
                (15., 21.),
                (9., 21.),
                (2., 13.),
                (3., 11.),
                (6., 13.),
            ]),
            Tool::Bezier => {
                path(&[
                    (3., 17.),
                    (4., 12.),
                    (7., 8.),
                    (12., 6.),
                    (17., 8.),
                    (20., 12.),
                    (21., 17.),
                ]);
                path(&[(4., 5.), (20., 5.)]);
                for (x, y) in [(3., 17.), (21., 17.), (4., 5.), (20., 5.)] {
                    circle(x, y, 1.6);
                }
            }
            Tool::Pen => {
                path(&[
                    (3., 21.),
                    (4., 15.),
                    (16., 3.),
                    (18., 3.),
                    (21., 6.),
                    (21., 8.),
                    (9., 20.),
                    (3., 21.),
                ]);
                path(&[(13., 6.), (18., 11.)]);
            }
            Tool::Rect => rect(3., 4., 18., 16.),
            Tool::Ellipse => circle(12., 12., 9.),
            Tool::Connector | Tool::Line => {
                path(&[(3., 20.), (21., 4.)]);
                if t == Tool::Connector {
                    path(&[(11., 4.), (21., 4.), (21., 14.)]);
                }
            }
            Tool::Text => {
                path(&[(4., 8.), (4., 4.), (20., 4.), (20., 8.)]);
                path(&[(12., 4.), (12., 20.)]);
                path(&[(8., 20.), (16., 20.)]);
            }
            Tool::Sticky => {
                path(&[
                    (4., 3.),
                    (21., 3.),
                    (21., 14.),
                    (14., 21.),
                    (3., 21.),
                    (3., 3.),
                    (4., 3.),
                ]);
                path(&[(14., 21.), (14., 14.), (21., 14.)]);
            }
            Tool::Frame => {
                for v in [6., 18.] {
                    path(&[(v, 2.), (v, 22.)]);
                    path(&[(2., v), (22., v)]);
                }
            }
            Tool::Image => {
                rect(3., 3., 18., 18.);
                circle(9., 9., 2.);
                path(&[(4., 19.), (11., 14.), (14., 16.), (20., 10.)]);
            }
            Tool::Eraser => {
                path(&[
                    (3., 14.),
                    (14., 3.),
                    (21., 10.),
                    (10., 21.),
                    (8., 21.),
                    (3., 16.),
                    (3., 14.),
                ]);
                path(&[(8., 9.), (15., 16.)]);
                path(&[(9., 21.), (21., 21.)]);
            }
            Tool::Comment => {
                path(&[
                    (5., 3.),
                    (19., 3.),
                    (21., 5.),
                    (21., 16.),
                    (19., 18.),
                    (11., 18.),
                    (5., 22.),
                    (5., 18.),
                    (3., 16.),
                    (3., 5.),
                    (5., 3.),
                ]);
                path(&[(7., 9.), (17., 9.)]);
                path(&[(7., 13.), (14., 13.)]);
            }
        },
        Icon::Templates => {
            for x in [3., 14.] {
                for y in [3., 14.] {
                    rect(x, y, 7., 7.);
                }
            }
        }
        Icon::Shapes => {
            rect(3., 3., 13., 13.);
            p.circle_filled(
                pt(15., 15.),
                6.5 * s,
                if color == Color32::WHITE {
                    crate::ACCENT
                } else {
                    p.ctx().global_style().visuals.window_fill
                },
            );
            circle(15., 15., 6.5);
        }
        Icon::Undo | Icon::Redo => {
            let x = |a: f32| if icon == Icon::Undo { a } else { 24. - a };
            path(&[(x(9.), 4.), (x(3.), 10.), (x(9.), 16.)]);
            path(&[
                (x(4.), 10.),
                (x(14.), 10.),
                (x(18.), 11.),
                (x(20.), 14.),
                (x(20.), 19.),
            ]);
        }
        Icon::Layers => {
            path(&[(2., 8.), (12., 3.), (22., 8.), (12., 13.), (2., 8.)]);
            for y in [12., 16.] {
                path(&[(2., y), (12., y + 5.), (22., y)]);
            }
        }
        Icon::Help => {
            p.circle_filled(r.center(), 12. * s, color);
            let ink = if color == Color32::WHITE {
                super::chrome::ACCENT
            } else {
                Color32::WHITE
            };
            p.add(Shape::line(
                [
                    (8.6, 9.),
                    (9., 7.6),
                    (10.3, 6.5),
                    (12., 6.2),
                    (13.8, 6.5),
                    (15., 7.5),
                    (15.4, 8.9),
                    (15., 10.4),
                    (12.6, 12.4),
                    (12., 13.3),
                    (12., 14.1),
                ]
                .into_iter()
                .map(|(x, y)| pt(x, y))
                .collect(),
                Stroke::new(2.2 * s, ink),
            ));
            p.circle_filled(pt(12., 17.8), 1.35 * s, ink);
        }
        Icon::Fit => {
            for (x, y) in [(3., 3.), (21., 3.), (3., 21.), (21., 21.)] {
                path(&[((x + 12.) * 0.5, y), (x, y), (x, (y + 12.) * 0.5)]);
            }
        }
        Icon::Plus | Icon::More | Icon::Minus => {
            path(&[(4., 12.), (20., 12.)]);
            if icon != Icon::Minus {
                path(&[(12., 4.), (12., 20.)]);
            }
        }
        Icon::Menu => {
            for y in [5., 12., 19.] {
                p.circle_filled(pt(12., y), 1.75 * s, color);
            }
        }
        Icon::Play => fill(&[(6., 3.), (21., 12.), (6., 21.)], color),
        Icon::Close => {
            path(&[(5., 5.), (19., 19.)]);
            path(&[(5., 19.), (19., 5.)]);
        }
        Icon::Motion => {
            path(&[(3., 7.), (3., 3.), (7., 3.)]);
            path(&[(17., 3.), (21., 3.), (21., 7.)]);
            path(&[(3., 17.), (3., 21.), (7., 21.)]);
            path(&[(17., 21.), (21., 21.), (21., 17.)]);
            fill(&[(9., 6.5), (18., 12.), (9., 17.5)], color);
        }
        Icon::Home => {
            path(&[(2., 11.), (12., 2.5), (22., 11.)]);
            path(&[
                (5., 8.5),
                (5., 21.),
                (10., 21.),
                (10., 14.),
                (14., 14.),
                (14., 21.),
                (19., 21.),
                (19., 8.5),
            ]);
        }
        Icon::Back => path(&[(15., 5.), (8., 12.), (15., 19.)]),
        Icon::Next => path(&[(9., 5.), (16., 12.), (9., 19.)]),
        Icon::People => {
            circle(12., 8., 4.);
            path(&[
                (4., 21.),
                (5., 17.),
                (9., 15.),
                (15., 15.),
                (19., 17.),
                (20., 21.),
            ]);
        }
        Icon::Sticker => {
            circle(12., 12., 9.5);
            path(&[(7., 14.), (9., 16.5), (12., 17.), (15., 16.5), (17., 14.)]);
            for x in [9., 15.] {
                p.circle_filled(pt(x, 9.), 1.2 * s, color);
            }
        }
        Icon::Code => {
            path(&[(7., 6.), (1., 12.), (7., 18.)]);
            path(&[(17., 6.), (23., 12.), (17., 18.)]);
            path(&[(14., 3.), (10., 21.)]);
        }
        Icon::Trash => {
            path(&[(3., 6.), (21., 6.)]);
            path(&[(9., 6.), (9., 3.), (15., 3.), (15., 6.)]);
            path(&[(5., 6.), (6.5, 21.), (17.5, 21.), (19., 6.)]);
            for x in [10., 14.] {
                path(&[(x, 10.), (x, 17.)]);
            }
        }
        Icon::Sun => {
            circle(12., 12., 4.5);
            for i in 0..8 {
                let (y, x) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                path(&[
                    (12. + 7.5 * x, 12. + 7.5 * y),
                    (12. + 10. * x, 12. + 10. * y),
                ]);
            }
        }
        Icon::Moon => path(&[
            (10., 3.),
            (9., 5.),
            (9., 8.),
            (10., 11.),
            (13., 14.),
            (16., 15.),
            (19., 15.),
            (21., 14.),
            (20., 17.),
            (17., 20.),
            (14., 21.),
            (10., 21.),
            (6., 19.),
            (4., 16.),
            (3., 13.),
            (3., 10.),
            (4., 7.),
            (7., 4.),
            (10., 3.),
        ]),
        Icon::Clock => {
            circle(12., 13., 8.5);
            path(&[(12., 7.), (12., 13.), (16., 15.)]);
            path(&[(9., 1.5), (15., 1.5)]);
        }
    }
}
