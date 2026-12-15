//! Object-space lighting. The GPU, gallery and SVG rasterizer share stops
//! so a rotated or scaled object keeps the light attached to its surface.
use e6_scene::{Element, ElementKind, FillStyle};
use vello::peniko::{Color, Gradient};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Across,
    Down,
    Radius,
}

pub struct Ramp {
    pub axis: Axis,
    pub stops: [(f32, u32); 5],
}

pub fn ramp(element: &Element) -> Option<Ramp> {
    if !matches!(element.kind, ElementKind::Rect | ElementKind::Ellipse) || element.color >> 24 == 0
    {
        return None;
    }
    let c = element.color;
    let [a, r, g, b] = c.to_be_bytes();
    let shade = |mix: f32| {
        let tint = |v: u8| {
            if mix < 0. {
                v as f32 * (1. + mix)
            } else {
                v as f32 + (255 - v) as f32 * mix
            }
        };
        u32::from_be_bytes([a, tint(r) as u8, tint(g) as u8, tint(b) as u8])
    };
    let opacity = |k: f32| u32::from_be_bytes([(a as f32 * k) as u8, r, g, b]);
    let (axis, stops) = match element.diagram.fill_style {
        FillStyle::Cylinder => (
            Axis::Across,
            [
                (0., shade(-0.49)),
                (0.13, shade(-0.29)),
                (0.46, c),
                (0.69, shade(0.29)),
                (1., shade(-0.27)),
            ],
        ),
        FillStyle::Shade => (
            Axis::Down,
            [
                (0., shade(-0.55)),
                (0.32, shade(-0.29)),
                (0.56, c),
                (0.85, shade(0.29)),
                (1., shade(0.52)),
            ],
        ),
        FillStyle::Fade => (
            Axis::Down,
            [
                (0., c),
                (0.22, opacity(0.83)),
                (0.54, opacity(0.38)),
                (0.8, opacity(0.1)),
                (1., opacity(0.)),
            ],
        ),
        FillStyle::Glow => (
            Axis::Radius,
            [
                (0., c),
                (0.24, opacity(0.85)),
                (0.51, opacity(0.49)),
                (0.8, opacity(0.11)),
                (1., opacity(0.)),
            ],
        ),
        _ => return None,
    };
    Some(Ramp { axis, stops })
}

impl Ramp {
    pub(super) fn gradient(&self) -> Gradient {
        let gradient = match self.axis {
            Axis::Across => Gradient::new_linear((0., 0.), (1., 0.)),
            Axis::Down => Gradient::new_linear((0., 0.), (0., 1.)),
            Axis::Radius => Gradient::new_radial((0.5, 0.5), 0.5),
        };
        gradient.with_stops(self.stops.map(|(offset, c)| {
            let [a, r, g, b] = c.to_be_bytes();
            (offset, Color::from_rgba8(r, g, b, a))
        }))
    }
    pub(super) fn svg(&self, out: &mut String) -> String {
        // Projected copies can share an element ID in recursive presentations.
        let id = out.len();
        let (tag, attrs) = match self.axis {
            Axis::Across => ("linearGradient", r#"x2="100%" y2="0%""#),
            Axis::Down => ("linearGradient", r#"x2="0%" y2="100%""#),
            Axis::Radius => ("radialGradient", r#"cx="50%" cy="50%" r="50%""#),
        };
        out.push_str(&format!("<defs><{tag} id=\"g{id}\" {attrs}>"));
        for (t, c) in self.stops {
            out.push_str(&format!(
                "<stop offset=\"{t}\" stop-color=\"#{:06x}\" stop-opacity=\"{}\"/>",
                c & 0xffffff,
                (c >> 24) as f32 / 255.
            ));
        }
        out.push_str(&format!("</{tag}></defs>"));
        format!("url(#g{id})")
    }
}
