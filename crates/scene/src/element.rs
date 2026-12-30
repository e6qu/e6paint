//! Scene elements: the closed set of things a board can hold.

use crate::geom::{Aabb, Point};

/// Typed, client-minted element identifier; never reused within a board.
#[cfg_attr(
    not(target_arch = "wasm32"),
    derive(schemars::JsonSchema),
    schemars(with = "WireId")
)]
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(try_from = "WireId", into = "WireId")]
pub struct ElementId(u64);

// JavaScript numbers cannot round-trip the upper bits of peer-minted handles.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum WireId {
    Number(u64),
    Decimal(String),
}
impl From<ElementId> for WireId {
    fn from(id: ElementId) -> Self {
        if id.0 > 9_007_199_254_740_991 {
            Self::Decimal(id.0.to_string())
        } else {
            Self::Number(id.0)
        }
    }
}
impl TryFrom<WireId> for ElementId {
    type Error = std::num::ParseIntError;
    fn try_from(id: WireId) -> Result<Self, Self::Error> {
        match id {
            WireId::Number(n) => Ok(Self(n)),
            WireId::Decimal(s) => s.parse().map(Self),
        }
    }
}

impl ElementId {
    /// Wrap a raw handle. Opaque; minted by the document layer.
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Kind of a scene element. Closed union — adding a kind is a deliberate, compile-time event.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    /// Axis-aligned rectangle (also the LOD placeholder shape).
    Rect,
    /// Ellipse inscribed in the element bounds.
    Ellipse,
    /// Freehand stroke path (payload in `points`).
    Stroke,
    /// Text block (payload in `text`).
    Text,
    /// Sticky note (`text` on a rounded, colored card).
    Sticky,
    /// A shared text annotation pinned to the board.
    Comment,
    /// Raster image.
    Image,
    /// Named region and present-mode waypoint.
    Frame,
    /// Filled polygon (pie slices); payload in `points` (closed automatically).
    Sector,
    /// Connector between two anchors (`points[0]` → `points[1]`, arrowhead at the end).
    Connector,
}

/// The label scale is always measured from the press, even if an intermediate
/// drag sample hit a font limit. Edge drags use the geometric mean so each
/// axis contributes equally and a uniform resize preserves the type ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeOrigin {
    pub bounds: Aabb,
    pub font_size: f32,
}

impl From<&Element> for ResizeOrigin {
    fn from(e: &Element) -> Self {
        Self {
            bounds: e.bounds,
            font_size: e.font_size,
        }
    }
}

impl ResizeOrigin {
    pub fn font_at(self, bounds: Aabb, line: bool) -> f32 {
        let measure = |b: Aabb| {
            let size = b.size();
            let (w, h) = (f64::from(size.width), f64::from(size.height));
            if line { w.hypot(h) } else { (w * h).sqrt() }
        };
        let (old, new) = (measure(self.bounds), measure(bounds));
        if old <= 0. || new <= 0. || old == new {
            return self.font_size;
        }
        (f64::from(self.font_size) * new / old).clamp(1., 1024.) as f32
    }
}

/// Timing curve for a camera move. Older scripts use the smooth curve.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Easing {
    #[default]
    Smooth,
    Linear,
    EaseIn,
    EaseOut,
    Hold,
}
impl Easing {
    pub fn sample(self, t: f32) -> f32 {
        match self {
            Self::Smooth => t * t * (3. - 2. * t),
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => t * (2. - t),
            Self::Hold => {
                if t >= 1. {
                    1.
                } else {
                    0.
                }
            }
        }
    }
}

/// A declarative camera stop. Translation is in fractions of the target frame,
/// rotation is clockwise degrees and zoom is relative to fitting that frame.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraStep {
    pub target: ElementId,
    pub zoom: f32,
    pub rotation: f32,
    pub translation: Point,
    /// Horizontal displacement per vertical unit after rotation, around the view center.
    #[serde(default)]
    pub shear: f32,
    pub duration_ms: u32,
    #[serde(default)]
    pub easing: Easing,
}

impl CameraStep {
    pub fn fit(target: ElementId) -> Self {
        Self {
            target,
            zoom: 1.,
            rotation: 0.,
            translation: Point::ZERO,
            shear: 0.,
            duration_ms: 760,
            easing: Easing::Smooth,
        }
    }

    pub fn validate(steps: &[Self]) -> Result<(), String> {
        if steps.len() > 32 {
            return Err("Use up to 32 camera steps".into());
        }
        if steps.iter().any(|s| {
            !(0.01..=64.).contains(&s.zoom)
                || !(-2.0..=2.).contains(&s.shear)
                || !(0..=10000).contains(&s.duration_ms)
                || !(-720.0..=720.).contains(&s.rotation)
                || !(-2.0..=2.).contains(&s.translation.x)
                || !(-2.0..=2.).contains(&s.translation.y)
        }) {
            return Err(
                "Invalid camera step. Check zoom, rotation, shear, offset and duration.".into(),
            );
        }
        Ok(())
    }
}

/// A placed element: identity, kind, world bounds, style, and kind payload.
///
/// One struct with per-kind payload fields keeps the document mapping and the renderer
/// total over a single closed type; fields a kind doesn't use stay at their defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub id: ElementId,
    pub kind: ElementKind,
    pub diagram: crate::Diagram,
    /// Ordered fill programs and the editable operand tree, when present.
    pub appearance: Option<std::sync::Arc<crate::appearance::Appearance>>,
    pub button: Vec<CameraStep>,
    pub script: String,
    pub alias: String,
    pub bounds: Aabb,
    /// Fill color, `0xAARRGGBB`.
    pub color: u32,
    /// Outline color, `0xAARRGGBB` (shapes and connectors).
    pub stroke_color: u32,
    /// Outline width in world units; `0` for filled-only shapes.
    pub stroke_width: f32,
    /// Freehand stroke polyline, or `[start, end]` for connectors, in world space.
    pub points: Vec<Point>,
    /// Text/sticky content.
    pub text: String,
    /// Font size in world units for text/sticky.
    pub font_size: f32,
    /// Group membership tag; elements sharing a tag move and select together.
    pub group: Option<String>,
    /// Frame membership tag; set when the element's center is inside a frame.
    pub frame: Option<String>,
    /// Locked elements are skipped by canvas hit-testing until unlocked.
    pub locked: bool,
    /// Hidden elements are invisible and unselectable on canvas; the layers panel
    /// toggles them.
    pub hidden: bool,
    /// Derived from the current target geometry. Saved anchors remain intact.
    pub link_pending: bool,
    /// Rotation in radians, counter-clockwise about the bounds center.
    pub rotation: f32,
    /// Decoded image payload (Arc'd so per-frame board clones stay cheap).
    pub image: Option<ImageAsset>,
    /// Generator provenance key (e.g. `mol:0:gate`), used by re-apply to match
    /// regenerated content against its source statement.
    pub provenance: Option<String>,
    /// Source and generated geometry for a managed frame.
    pub project: Option<std::sync::Arc<crate::project::Project>>,
}

/// Decoded, straight-alpha RGBA8 pixels for an [`ElementKind::Image`].
#[derive(Clone, Debug, PartialEq)]
pub struct ImageAsset {
    /// Stored PNG or JPEG, retained for copying and SVG embedding.
    pub encoded: std::sync::Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub rgba: std::sync::Arc<Vec<u8>>,
}

impl Element {
    pub fn reference(&self) -> String {
        if self.alias.is_empty() {
            let kind = match self.kind {
                ElementKind::Ellipse => "circle".to_owned(),
                ElementKind::Rect => format!("{:?}", self.diagram.form).to_ascii_lowercase(),
                _ => format!("{:?}", self.kind).to_ascii_lowercase(),
            };
            format!("@{kind}{}", self.id.raw())
        } else {
            format!("@{}", self.alias)
        }
    }

    pub fn valid_alias(name: &str) -> bool {
        name.len() <= 48
            && name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    }

    /// Story titles are path metadata. The editable heading is part of the slide.
    pub fn story_frame(&self) -> bool {
        self.kind == ElementKind::Frame
            && self
                .provenance
                .as_deref()
                .is_some_and(|s| s.starts_with("story:"))
    }

    /// A filled element without payload (rect/ellipse/frame/image defaults).
    pub fn new(id: ElementId, kind: ElementKind, bounds: Aabb, color: u32) -> Self {
        Self {
            id,
            kind,
            diagram: crate::Diagram::for_kind(kind),
            appearance: None,
            button: Vec::new(),
            script: String::new(),
            alias: String::new(),
            bounds,
            color,
            stroke_color: color,
            stroke_width: 0.0,
            points: Vec::new(),
            text: String::new(),
            font_size: 24.0,
            rotation: 0.0,
            group: None,
            frame: None,
            locked: false,
            hidden: false,
            link_pending: false,
            image: None,
            provenance: None,
            project: None,
        }
    }

    /// Wrap a rotation to [0, 2pi), snapping near-zero values to exactly 0 so
    /// full-turn round trips stay byte-identical to an unrotated element.
    pub fn normalize_rotation(rotation: f32) -> f32 {
        let tau = core::f32::consts::TAU;
        let wrapped = rotation.rem_euclid(tau);
        if wrapped < 1e-5 || tau - wrapped < 1e-5 {
            0.0
        } else {
            wrapped
        }
    }

    /// Free pen samples follow the local frame. Connected endpoints instead
    /// belong to their anchors in world space.
    pub fn is_free_stroke(&self) -> bool {
        self.kind == ElementKind::Stroke
            && self.points.len() >= 2
            && self.diagram.anchors.iter().all(Option::is_none)
    }

    pub fn supports_local_pivot(&self) -> bool {
        self.points.is_empty() || self.is_free_stroke()
    }

    /// A straight stroke still needs a finite axis for pivot fractions and
    /// handles. Keep this padding out of the stored samples and their bounds.
    pub fn rotation_bounds(&self) -> Aabb {
        let mut b = self.bounds;
        if self.is_free_stroke() {
            if b.min.x == b.max.x {
                b.min.x -= 4.;
                b.max.x += 4.;
            }
            if b.min.y == b.max.y {
                b.min.y -= 4.;
                b.max.y += 4.;
            }
        }
        b
    }

    /// The stored bounds still describe center-based rendering. Orbit their
    /// center around this point to rotate without changing the renderer.
    pub fn rotation_center(&self) -> Point {
        let c = self.bounds.center();
        let Some(p) = self.diagram.pivot else {
            return c;
        };
        if !self.supports_local_pivot() {
            return c;
        }
        let size = self.rotation_bounds().size();
        let p = Point::new(
            if self.diagram.flip_x { 1. - p.x } else { p.x },
            if self.diagram.flip_y { 1. - p.y } else { p.y },
        );
        let (x, y) = crate::geom::rotate_vec(
            (p.x - 0.5) * size.width,
            (p.y - 0.5) * size.height,
            self.rotation,
        );
        Point::new(c.x + x, c.y + y)
    }

    pub fn bounds_at_rotation(&self, rotation: f32) -> Aabb {
        if self.diagram.pivot.is_none() || self.rotation == rotation {
            return self.bounds;
        }
        let c = self.bounds.center();
        let next = crate::geom::rotate_about(c, self.rotation_center(), rotation - self.rotation);
        Aabb::from_min_size(
            Point::new(
                self.bounds.min.x + (next.x - c.x),
                self.bounds.min.y + (next.y - c.y),
            ),
            self.bounds.size(),
        )
    }

    /// A reflection is its own inverse, so paint and hit tests share this map.
    pub fn reflect_local(&self, mut p: Point) -> Point {
        if self.diagram.flip_x {
            p.x = self.bounds.min.x + (self.bounds.max.x - p.x);
        }
        if self.diagram.flip_y {
            p.y = self.bounds.min.y + (self.bounds.max.y - p.y);
        }
        p
    }

    /// Map a world point into this element's local (unrotated) frame: the inverse
    /// of the rotation about the bounds center.
    pub fn to_local(&self, world: Point) -> Point {
        self.reflect_local(crate::geom::unrotate_about(
            world,
            self.bounds.center(),
            self.rotation,
        ))
    }

    /// The four bounds corners rotated about the bounds center (the outline a
    /// rotated element paints).
    pub fn rotated_corners(&self) -> [Point; 4] {
        let center = self.bounds.center();
        [
            self.bounds.min,
            Point::new(self.bounds.max.x, self.bounds.min.y),
            self.bounds.max,
            Point::new(self.bounds.min.x, self.bounds.max.y),
        ]
        .map(|corner| crate::geom::rotate_about(corner, center, self.rotation))
    }

    /// Builder: outline style (shapes drawn stroked, not filled).
    pub fn outlined(mut self, stroke_color: u32, stroke_width: f32) -> Self {
        self.stroke_color = stroke_color;
        self.stroke_width = stroke_width;
        self
    }

    /// Builder: polyline payload (strokes, connectors).
    pub fn with_points(mut self, points: Vec<Point>) -> Self {
        self.points = points;
        self
    }

    /// Builder: text payload.
    pub fn with_text(mut self, text: String, font_size: f32) -> Self {
        self.text = text;
        self.font_size = font_size;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Size;

    #[test]
    fn rotation_normalizes_full_turns_to_zero() {
        use core::f32::consts::{FRAC_PI_2, TAU};
        assert_eq!(Element::normalize_rotation(0.0), 0.0);
        assert_eq!(Element::normalize_rotation(TAU), 0.0);
        assert_eq!(Element::normalize_rotation(-TAU), 0.0);
        assert_eq!(
            Element::normalize_rotation(24.0 * (core::f32::consts::PI / 12.0)),
            0.0
        );
        let quarter = Element::normalize_rotation(FRAC_PI_2);
        assert!((quarter - FRAC_PI_2).abs() < 1e-6);
        let three_quarter = Element::normalize_rotation(-FRAC_PI_2);
        assert!((three_quarter - 3.0 * FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn to_local_inverts_the_rotation_about_the_center() {
        use core::f32::consts::FRAC_PI_2;
        let bounds = Aabb::from_min_size(Point::new(100.0, 200.0), Size::new(80.0, 40.0));
        let element = Element {
            rotation: FRAC_PI_2,
            ..Element::new(
                ElementId::from_raw(1),
                ElementKind::Rect,
                bounds,
                0xFF00_00FF,
            )
        };
        let center = bounds.center();
        // A point on the painted top edge maps back onto the local top edge.
        let painted_top = Point::new(center.x - 10.0, center.y - 40.0);
        let local = element.to_local(painted_top);
        assert!(
            bounds.contains(local),
            "painted point {painted_top:?} maps into local bounds, got {local:?}"
        );
        // The center is its own image.
        let local_center = element.to_local(center);
        assert!((local_center.x - center.x).abs() < 1e-4);
        assert!((local_center.y - center.y).abs() < 1e-4);
    }

    #[test]
    fn rotated_corners_swap_extents_for_a_quarter_turn() {
        use core::f32::consts::FRAC_PI_2;
        let bounds = Aabb::from_min_size(Point::new(0.0, 0.0), Size::new(100.0, 50.0));
        let element = Element {
            rotation: FRAC_PI_2,
            ..Element::new(
                ElementId::from_raw(1),
                ElementKind::Rect,
                bounds,
                0xFF00_00FF,
            )
        };
        let corners = element.rotated_corners();
        let center = bounds.center();
        // Quarter turn: the 100x50 shape paints 50 wide by 100 tall, so corner
        // offsets from the center are 25 across and 50 up/down.
        for corner in corners {
            assert!((corner.x - center.x).abs() - 25.0 < 1e-4);
            assert!((corner.y - center.y).abs() - 50.0 < 1e-4);
        }
        // Unrotated elements return their axis-aligned corners unchanged.
        let flat = Element::new(
            ElementId::from_raw(2),
            ElementKind::Rect,
            bounds,
            0xFF00_00FF,
        );
        let corners = flat.rotated_corners();
        assert_eq!(corners[0], bounds.min);
        assert_eq!(corners[2], bounds.max);
    }

    #[test]
    fn defaults_are_filled_and_payload_free() {
        let element = Element::new(
            ElementId::from_raw(1),
            ElementKind::Rect,
            Aabb::from_min_size(Point::ZERO, Size::new(10.0, 10.0)),
            0xFF00_00FF,
        );
        assert_eq!(element.stroke_color, element.color);
        assert_eq!(element.stroke_width, 0.0);
        assert!(element.points.is_empty());
        assert!(element.text.is_empty());
    }

    #[test]
    fn builders_stack() {
        let element = Element::new(
            ElementId::from_raw(1),
            ElementKind::Connector,
            Aabb::from_min_size(Point::ZERO, Size::new(10.0, 10.0)),
            0xFF00_00FF,
        )
        .with_points(vec![Point::new(0.0, 0.0), Point::new(10.0, 10.0)])
        .outlined(0xFFFF_0000, 2.0);
        assert_eq!(element.points.len(), 2);
        assert_eq!(element.stroke_width, 2.0);
    }
}
