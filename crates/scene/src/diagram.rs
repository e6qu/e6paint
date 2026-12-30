//! Shared paths for painting, picking, label layout, minimaps and exports.
//! A connection stores two endpoints. Intermediate points are derived from
//! its route, so moving a bound node never leaves stale bends in the document.
use crate::{Aabb, Element, ElementId, ElementKind, Point, geom::rotate_about};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Form {
    #[default]
    Rectangle,
    Rounded,
    Ellipse,
    Diamond,
    Triangle,
    Hexagon,
    Parallelogram,
    Trapezoid,
    Pentagon,
    Octagon,
}

impl Form {
    pub const ALL: [(Self, &'static str); 10] = [
        (Self::Rectangle, "Rectangle"),
        (Self::Rounded, "Rounded rectangle"),
        (Self::Ellipse, "Ellipse"),
        (Self::Diamond, "Diamond"),
        (Self::Triangle, "Triangle"),
        (Self::Hexagon, "Hexagon"),
        (Self::Parallelogram, "Parallelogram"),
        (Self::Trapezoid, "Trapezoid"),
        (Self::Pentagon, "Pentagon"),
        (Self::Octagon, "Octagon"),
    ];

    pub fn kind(self) -> ElementKind {
        if self == Self::Ellipse {
            ElementKind::Ellipse
        } else {
            ElementKind::Rect
        }
    }

    pub fn polygon(self, bounds: Aabb) -> Vec<Point> {
        let s = bounds.size();
        let p =
            |x: f32, y: f32| Point::new(bounds.min.x + s.width * x, bounds.min.y + s.height * y);
        let vertices: &[(f32, f32)] = match self {
            Self::Rectangle => &[(0., 0.), (1., 0.), (1., 1.), (0., 1.)],
            Self::Diamond => &[(0.5, 0.), (1., 0.5), (0.5, 1.), (0., 0.5)],
            Self::Triangle => &[(0.5, 0.), (1., 1.), (0., 1.)],
            Self::Hexagon => &[
                (0.22, 0.),
                (0.78, 0.),
                (1., 0.5),
                (0.78, 1.),
                (0.22, 1.),
                (0., 0.5),
            ],
            Self::Parallelogram => &[(0.2, 0.), (1., 0.), (0.8, 1.), (0., 1.)],
            Self::Trapezoid => &[(0.18, 0.), (0.82, 0.), (1., 1.), (0., 1.)],
            Self::Pentagon => &[(0.5, 0.), (1., 0.4), (0.8, 1.), (0.2, 1.), (0., 0.4)],
            Self::Octagon => &[
                (0.28, 0.),
                (0.72, 0.),
                (1., 0.28),
                (1., 0.72),
                (0.72, 1.),
                (0.28, 1.),
                (0., 0.72),
                (0., 0.28),
            ],
            Self::Ellipse => {
                // A closed path connects its last vertex to the first. Repeating
                // quadrant endpoints creates near-zero edges and unstable joins
                // when the same ring is projected at different zoom levels.
                let center = bounds.center();
                return (0..48)
                    .map(|i| {
                        let (sin, cos) = (i as f32 * std::f32::consts::TAU / 48.).sin_cos();
                        Point::new(
                            center.x + s.width * 0.5 * cos,
                            center.y + s.height * 0.5 * sin,
                        )
                    })
                    .collect();
            }
            Self::Rounded => {
                let r = s.width.min(s.height) * 0.18;
                let mut points = Vec::with_capacity(52);
                for (i, (x, y)) in [(1., 1.), (0., 1.), (0., 0.), (1., 0.)]
                    .into_iter()
                    .enumerate()
                {
                    let corner = p(x, y);
                    for j in 0..=12 {
                        let angle = (i * 12 + j) as f32 * std::f32::consts::TAU / 48.;
                        points.push(Point::new(
                            corner.x + r * (angle.cos() + 1. - 2. * x),
                            corner.y + r * (angle.sin() + 1. - 2. * y),
                        ));
                    }
                }
                return points;
            }
        };
        vertices.iter().map(|&(x, y)| p(x, y)).collect()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FillStyle {
    #[default]
    Solid,
    Hatch,
    Crosshatch,
    Cylinder,
    Shade,
    Glow,
    Fade,
}

impl FillStyle {
    pub const ALL: [(Self, &'static str); 7] = [
        (Self::Solid, "Solid"),
        (Self::Hatch, "Hatch"),
        (Self::Crosshatch, "Crosshatch"),
        (Self::Cylinder, "Cylinder"),
        (Self::Shade, "Shade"),
        (Self::Glow, "Glow"),
        (Self::Fade, "Fade"),
    ];
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
}
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    #[default]
    Straight,
    Elbow,
    Curve,
}
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tip {
    #[default]
    None,
    Arrow,
    Open,
    Circle,
    Diamond,
}
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    North,
    East,
    South,
    West,
}
impl Side {
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];
    pub fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }
    pub fn direction(self) -> Point {
        match self {
            Self::North => Point::new(0., -1.),
            Self::East => Point::new(1., 0.),
            Self::South => Point::new(0., 1.),
            Self::West => Point::new(-1., 0.),
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    pub id: ElementId,
    pub side: Side,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diagram {
    /// Reflect local paint before applying the world-space rotation.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flip_x: bool,
    /// Freehand smoothing retains its samples. An explicit cubic stores two control points.
    #[serde(skip_serializing_if = "StrokeCurve::is_polyline")]
    pub stroke_curve: StrokeCurve,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flip_y: bool,
    /// Local fractions of width and height, measured from the unrotated top left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot: Option<Point>,
    /// Manual route offset relative to the midpoint of the two live ports.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bend: Option<Point>,
    pub order: Option<u32>,
    /// A frame path authored on the board, separate from generator provenance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presentation: Option<ElementId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playback: Option<PresentationPlayback>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counter_for: Option<ElementId>,
    pub form: Form,
    pub pattern: Pattern,
    pub fill_style: FillStyle,
    pub route: Route,
    pub tips: [Tip; 2],
    pub anchors: [Option<Anchor>; 2],
    pub label_color: Option<u32>,
    pub label_position: LabelPosition,
    pub typography: Typography,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortalScene {
    #[default]
    Framed,
    Nested,
    Immersive,
}

/// Authoring options carried by the frame that owns a presentation path.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresentationPlayback {
    pub portal_center: Point,
    pub portal_scale: f32,
    pub portal_scene: PortalScene,
    pub continuous: bool,
    pub caption_space: bool,
}

impl Default for PresentationPlayback {
    fn default() -> Self {
        Self {
            portal_center: Point::new(0.76, 0.5),
            portal_scale: 0.36,
            portal_scene: PortalScene::Framed,
            continuous: false,
            caption_space: false,
        }
    }
}

impl PresentationPlayback {
    pub fn check(self) -> Result<(), String> {
        if !(0.05..=0.9).contains(&self.portal_scale)
            || !(0.0..=1.).contains(&self.portal_center.x)
            || !(0.0..=1.).contains(&self.portal_center.y)
        {
            return Err("Use a portal scale of 5–90% and a center within the slide".into());
        }
        Ok(())
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Typography {
    pub family: Family,
    pub align: TextAlign,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// New stickies opt in. Older boards keep their explicit point sizes.
    pub auto_fit: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Family {
    #[default]
    Sans,
    Mono,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Auto,
    Left,
    Center,
    Right,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LabelPosition {
    Start,
    #[default]
    Middle,
    End,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrokeCurve {
    #[default]
    Polyline,
    Smooth,
    Bezier,
}

impl StrokeCurve {
    fn is_polyline(&self) -> bool {
        *self == Self::Polyline
    }

    /// Interpolate freehand samples with cubic segments whose shared tangents
    /// agree at every interior knot. Keep the unmodified samples for toggling.
    pub fn path<'a>(self, samples: &'a [Point]) -> Cow<'a, [Point]> {
        match (self, samples) {
            (Self::Bezier, &[start, a, b, end]) => {
                let mut out = vec![start];
                cubic(&mut out, start, a, b, end, 64);
                Cow::Owned(out)
            }
            (Self::Smooth, [_, _, _, ..]) => {
                let mut out = vec![samples[0]];
                let control = |a: Point, b: Point, c: Point| {
                    Point::new(a.x + (b.x - c.x) / 6., a.y + (b.y - c.y) / 6.)
                };
                for (i, pair) in samples.windows(2).enumerate() {
                    let (a, b) = (pair[0], pair[1]);
                    let before = samples[i.saturating_sub(1)];
                    let after = samples[(i + 2).min(samples.len() - 1)];
                    cubic(
                        &mut out,
                        a,
                        control(a, b, before),
                        control(b, a, after),
                        b,
                        8,
                    );
                }
                Cow::Owned(out)
            }
            _ => Cow::Borrowed(samples),
        }
    }
}

/// Append a cubic polyline after its start point. Font outlines and
/// drawing paths use the same local-coordinate construction.
pub fn cubic(out: &mut Vec<Point>, a: Point, p: Point, q: Point, b: Point, steps: usize) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1. - t;
        let interp =
            |a, p, q, b| u * u * u * a + 3. * u * u * t * p + 3. * u * t * t * q + t * t * t * b;
        out.push(Point::new(
            interp(a.x, p.x, q.x, b.x),
            interp(a.y, p.y, q.y, b.y),
        ));
    }
}

impl Diagram {
    pub fn for_kind(kind: ElementKind) -> Self {
        let mut style = Self::default();
        match kind {
            ElementKind::Ellipse => style.form = Form::Ellipse,
            ElementKind::Connector => style.tips[1] = Tip::Arrow,
            _ => {}
        }
        style
    }

    pub fn path<'a>(&self, points: &'a [Point]) -> Cow<'a, [Point]> {
        let [a, b] = points else {
            return Cow::Borrowed(points);
        };
        if let Some(bend) = self.bend {
            let mid = Aabb::from_two_points(*a, *b).center();
            return Cow::Owned(vec![*a, Point::new(mid.x + bend.x, mid.y + bend.y), *b]);
        }
        if self.route == Route::Straight || a.x == b.x || a.y == b.y {
            return Cow::Borrowed(points);
        }
        let vertical = self.anchors[0].map_or_else(
            || (b.y - a.y).abs() > (b.x - a.x).abs(),
            |anchor| matches!(anchor.side, Side::North | Side::South),
        );
        let c = Aabb::from_two_points(*a, *b).center();
        let (p, q) = if vertical {
            (Point::new(a.x, c.y), Point::new(b.x, c.y))
        } else {
            (Point::new(c.x, a.y), Point::new(c.x, b.y))
        };
        if self.route == Route::Elbow {
            if self.anchors[1]
                .is_some_and(|end| matches!(end.side, Side::North | Side::South) != vertical)
            {
                let corner = if vertical {
                    Point::new(a.x, b.y)
                } else {
                    Point::new(b.x, a.y)
                };
                return Cow::Owned(vec![*a, corner, *b]);
            }
            return Cow::Owned(vec![*a, p, q, *b]);
        }
        let mut path = vec![*a];
        cubic(&mut path, *a, p, q, *b, 32);
        Cow::Owned(path)
    }
}

/// Resolve endpoints from the current geometry without modifying saved anchor identities.
pub fn resolve_connector_ports(
    elements: &mut [Element],
    changed: Option<ElementId>,
    is_node: impl Fn(&Element) -> bool,
) {
    let update = |e: &Element| {
        e.is_line()
            && changed.is_none_or(|id| e.diagram.anchors.iter().flatten().any(|a| a.id == id))
    };
    let mut requested = std::collections::BTreeMap::<_, u8>::new();
    for anchor in elements
        .iter()
        .filter(|e| update(e))
        .flat_map(|e| e.diagram.anchors.into_iter().flatten())
    {
        *requested.entry(anchor.id).or_default() |= 1 << (anchor.side as u8);
    }
    let mut ports = std::collections::BTreeMap::new();
    for e in elements.iter().filter(|e| is_node(e)) {
        if let Some(&sides) = requested.get(&e.id) {
            for side in Side::ALL {
                if sides & (1 << side as u8) != 0 {
                    ports.insert((e.id, side as u8), e.attachment_port(side));
                }
            }
        }
    }
    for line in elements.iter_mut().filter(|e| update(e)) {
        let mut pending = false;
        for (i, anchor) in line.diagram.anchors.iter().enumerate() {
            if let Some(anchor) = anchor {
                match ports.get(&(anchor.id, anchor.side as u8)) {
                    Some(Some(point)) => line.points[i] = *point,
                    Some(None) => pending = true,
                    None => pending |= line.link_pending,
                }
            }
        }
        line.link_pending = pending;
        if line.diagram.anchors != [None; 2]
            && let Some(bounds) = Aabb::from_points(&line.path())
        {
            line.bounds = bounds;
        }
    }
}

impl Element {
    pub fn visible_on_canvas(&self) -> bool {
        !self.hidden && !self.link_pending
    }

    /// An empty path still has selectable bounds, but no paint or label.
    pub fn paints_on_canvas(&self) -> bool {
        self.visible_on_canvas()
            && !self
                .appearance
                .as_deref()
                .and_then(|a| a.contours.as_ref())
                .is_some_and(Vec::is_empty)
    }

    pub fn is_line(&self) -> bool {
        matches!(self.kind, ElementKind::Connector | ElementKind::Stroke) && self.points.len() == 2
    }
    pub fn is_node(&self) -> bool {
        self.is_sampled_shape()
            || matches!(
                self.kind,
                ElementKind::Rect
                    | ElementKind::Ellipse
                    | ElementKind::Sticky
                    | ElementKind::Text
                    | ElementKind::Comment
            )
    }
    pub fn can_label(&self) -> bool {
        self.is_node() || self.is_line() || self.kind == ElementKind::Frame
    }
    pub fn bezier_points(&self) -> Option<[Point; 4]> {
        if self.kind != ElementKind::Stroke || self.diagram.stroke_curve != StrokeCurve::Bezier {
            return None;
        }
        self.points.as_slice().try_into().ok()
    }

    pub fn path(&self) -> Cow<'_, [Point]> {
        if self.kind == ElementKind::Stroke && self.diagram.stroke_curve != StrokeCurve::Polyline {
            self.diagram.stroke_curve.path(&self.points)
        } else {
            self.diagram.path(&self.points)
        }
    }
    pub fn port(&self, side: Side) -> Point {
        let d = side.direction();
        let c = self.bounds.center();
        let s = self.bounds.size();
        let half = match self.diagram.form {
            Form::Triangle => 0.25,
            Form::Parallelogram => 0.4,
            Form::Trapezoid => 0.41,
            Form::Pentagon => 0.5 - 0.2 / 6.,
            _ => 0.5,
        };
        rotate_about(
            self.reflect_local(Point::new(
                c.x + d.x * s.width * half,
                c.y + d.y * s.height * 0.5,
            )),
            c,
            self.rotation,
        )
    }

    pub fn attachment_port(&self, side: Side) -> Option<Point> {
        if let Some(appearance) = self.appearance.as_deref().filter(|a| a.has_geometry()) {
            let size = self.bounds.size();
            let p = appearance
                .coverage(self.diagram.form, size)
                .attachment(side, size)?;
            let p = Point::new(
                self.bounds.min.x + size.width * p.x,
                self.bounds.min.y + size.height * p.y,
            );
            Some(rotate_about(
                self.reflect_local(p),
                self.bounds.center(),
                self.rotation,
            ))
        } else {
            Some(self.port(side))
        }
    }

    pub fn accepts_attachment_at(&self, world: Point) -> bool {
        let point = self.to_local(world);
        if !self.bounds.contains(point) {
            return false;
        }
        self.appearance
            .as_deref()
            .filter(|a| a.has_geometry())
            .is_none_or(|a| {
                a.coverage(self.diagram.form, self.bounds.size())
                    .contains(crate::appearance::unit_point(self.bounds, point))
            })
    }
    pub fn label_center(&self) -> Point {
        let c = self.bounds.center();
        if self.diagram.form == Form::Triangle {
            return Point::new(c.x, c.y + self.bounds.size().height * 0.14);
        }
        if !self.is_line() {
            return c;
        }
        let path = self.path();
        let len = |p: &[Point]| (p[1].x - p[0].x).hypot(p[1].y - p[0].y);
        let mut remaining = path.windows(2).map(len).sum::<f32>()
            * match self.diagram.label_position {
                LabelPosition::Start => 0.25,
                LabelPosition::Middle => 0.5,
                LabelPosition::End => 0.75,
            };
        for segment in path.windows(2) {
            let distance = len(segment);
            if distance > 0. && remaining <= distance {
                let t = remaining / distance;
                return Point::new(
                    segment[0].x + (segment[1].x - segment[0].x) * t,
                    segment[0].y + (segment[1].y - segment[0].y) * t,
                );
            }
            remaining -= distance;
        }
        c
    }
    pub fn text_align(&self) -> TextAlign {
        match self.diagram.typography.align {
            TextAlign::Auto if matches!(self.kind, ElementKind::Text | ElementKind::Frame) => {
                TextAlign::Left
            }
            TextAlign::Auto => TextAlign::Center,
            a => a,
        }
    }

    pub fn label_ink(&self) -> u32 {
        if let Some(color) = self.diagram.label_color {
            return color;
        }
        if self.kind == ElementKind::Text {
            return self.color;
        }
        if self.kind == ElementKind::Frame {
            return 0xFF53_576B;
        }
        if self.is_line() {
            0xFF23_253A
        } else {
            shape_label_ink(self.color)
        }
    }
}

pub fn shape_label_ink(color: u32) -> u32 {
    let [alpha, r, g, b] = color.to_be_bytes();
    let over_white = |v| 255 - (255 - u32::from(v)) * u32::from(alpha) / 255;
    if 299 * over_white(r) + 587 * over_white(g) + 114 * over_white(b) < 135000 {
        0xFFFF_FFFF
    } else {
        0xFF23_253A
    }
}
