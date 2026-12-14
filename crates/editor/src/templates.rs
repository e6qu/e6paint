//! One geometry source for template previews and editable board objects.
use e6_scene::{Aabb, Form, Point, Side, Size};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
pub enum Template {
    Flowchart,
    MindMap,
    OrgChart,
}

pub struct Node {
    pub form: Form,
    pub text: &'static str,
    pub color: u32,
    pub bounds: Aabb,
}

pub struct Edge {
    pub from: usize,
    pub start: Side,
    pub to: usize,
    pub end: Side,
    pub text: &'static str,
}

pub struct DiagramTemplate {
    pub title: &'static str,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

impl Template {
    pub fn build(self) -> DiagramTemplate {
        use Form::{Diamond, Rectangle, Rounded};
        use Side::{East, North, South, West};
        let node = |text, color, form, x, y| {
            let (w, h) = if form == Diamond {
                (184., 144.)
            } else {
                (156., 72.)
            };
            Node {
                text,
                color,
                form,
                bounds: Aabb::from_min_size(Point::new(x - w * 0.5, y - h * 0.5), Size::new(w, h)),
            }
        };
        let edge = |from, start, to, end, text| Edge {
            from,
            start,
            to,
            end,
            text,
        };
        let (iris, mint, sun, sky, peach) = (
            0xFFDE_DAFF,
            0xFFAE_EED6,
            0xFFFF_E59C,
            0xFFCC_DEFF,
            0xFFFF_D3C0,
        );
        match self {
            Self::Flowchart => DiagramTemplate {
                title: "Flowchart",
                nodes: vec![
                    node("Draft", sky, Rounded, 130., 196.),
                    node("Ready?", sun, Diamond, 386., 196.),
                    node("Publish", mint, Rounded, 654., 92.),
                    node("Revise", peach, Rectangle, 654., 300.),
                ],
                edges: vec![
                    edge(0, East, 1, West, ""),
                    edge(1, North, 2, West, "Yes"),
                    edge(1, South, 3, West, "No"),
                ],
            },
            Self::MindMap => DiagramTemplate {
                title: "Mind map",
                nodes: vec![
                    node("Launch", iris, Rounded, 390., 196.),
                    node("Audience", sky, Rounded, 132., 92.),
                    node("Channels", mint, Rounded, 132., 300.),
                    node("Message", sun, Rounded, 648., 92.),
                    node("Measures", peach, Rounded, 648., 300.),
                ],
                edges: vec![
                    edge(0, West, 1, East, ""),
                    edge(0, West, 2, East, ""),
                    edge(0, East, 3, West, ""),
                    edge(0, East, 4, West, ""),
                ],
            },
            Self::OrgChart => DiagramTemplate {
                title: "Org chart",
                nodes: vec![
                    node("Team lead", iris, Rounded, 390., 92.),
                    node("Design", sky, Rectangle, 146., 300.),
                    node("Product", sun, Rectangle, 390., 300.),
                    node("Engineering", mint, Rectangle, 634., 300.),
                ],
                edges: vec![
                    edge(0, South, 1, North, ""),
                    edge(0, South, 2, North, ""),
                    edge(0, South, 3, North, ""),
                ],
            },
        }
    }
}

pub const SIZE: Size = Size::new(780., 392.);
