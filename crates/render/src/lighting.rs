//! Object-space lighting. The GPU, gallery and SVG rasterizer share stops
//! so a rotated or scaled object keeps the light attached to its surface.
pub use e6_scene::paint::{Axis, Ramp};
use e6_scene::{Element, ElementKind};
use vello::peniko::{Color, Gradient};

pub fn ramp(element: &Element) -> Option<Ramp> {
    if matches!(element.kind, ElementKind::Rect | ElementKind::Ellipse) && element.color >> 24 != 0
    {
        e6_scene::paint::ramp(element.diagram.fill_style, element.color)
    } else {
        None
    }
}

pub(super) fn gradient(ramp: &Ramp) -> Gradient {
    let gradient = match ramp.axis {
        Axis::Across => Gradient::new_linear((0., 0.), (1., 0.)),
        Axis::Down => Gradient::new_linear((0., 0.), (0., 1.)),
        Axis::Radius => Gradient::new_radial((0.5, 0.5), 0.5),
    };
    gradient.with_stops(ramp.stops.map(|(offset, c)| {
        let [a, r, g, b] = c.to_be_bytes();
        (offset, Color::from_rgba8(r, g, b, a))
    }))
}
pub(super) fn svg(ramp: &Ramp, out: &mut String) -> String {
    // Projected copies can share an element ID in recursive presentations.
    let id = out.len();
    let (tag, attrs) = match ramp.axis {
        Axis::Across => ("linearGradient", r#"x2="100%" y2="0%""#),
        Axis::Down => ("linearGradient", r#"x2="0%" y2="100%""#),
        Axis::Radius => ("radialGradient", r#"cx="50%" cy="50%" r="50%""#),
    };
    out.push_str(&format!("<defs><{tag} id=\"g{id}\" {attrs}>"));
    for (t, c) in ramp.stops {
        out.push_str(&format!(
            "<stop offset=\"{t}\" stop-color=\"#{:06x}\" stop-opacity=\"{}\"/>",
            c & 0xffffff,
            (c >> 24) as f32 / 255.
        ));
    }
    out.push_str(&format!("</{tag}></defs>"));
    format!("url(#g{id})")
}
