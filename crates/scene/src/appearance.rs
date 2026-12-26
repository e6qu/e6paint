//! Fill and line paint stacks and coverage for primitive and Boolean shapes.
use crate::{Aabb, Element, ElementKind, FillStyle, Form, Pattern, Point, Side, Size};
use serde::{Deserialize, Serialize};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanOp {
    #[default]
    Union,
    Intersect,
    Subtract,
    Exclude,
}

impl BooleanOp {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Union, "Union"),
        (Self::Intersect, "Intersect"),
        (Self::Subtract, "Subtract"),
        (Self::Exclude, "Exclude (XOR)"),
    ];

    pub fn contains(self, a: bool, b: bool) -> bool {
        match self {
            Self::Union => a || b,
            Self::Intersect => a && b,
            Self::Subtract => a && !b,
            Self::Exclude => a ^ b,
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    #[default]
    Over,
    Replace,
    Mask,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaderLayer {
    pub name: String,
    pub source: String,
    pub blend: Blend,
    pub opacity: f32,
    pub enabled: bool,
    pub start_ms: u32,
    pub end_ms: u32,
}

impl ShaderLayer {
    pub fn sample_elapsed(&self, ms: u32) -> Option<u32> {
        if !self.enabled || self.opacity <= 0. {
            return None;
        }
        let duration = self.end_ms.checked_sub(self.start_ms)?;
        let elapsed = ms.checked_sub(self.start_ms)?;
        Some(shader_sample_elapsed(elapsed, duration))
    }
}

/// A shader advances in local ticks and retains its exact final sample.
pub fn shader_sample_elapsed(elapsed: u32, duration: u32) -> u32 {
    if elapsed >= duration {
        duration
    } else {
        elapsed / 40 * 40
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub layers: Vec<ShaderLayer>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub line_layers: Vec<ShaderLayer>,
    /// World-space reach beyond the stroke, sampled as an alpha falloff.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub halo: Option<f32>,
    /// Each connected component has one outer ring followed by its holes.
    /// Vertices are normalized in the element's unrotated bounds.
    /// Omitted for primitives. An explicit empty list is a path with no ink.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contours: Option<Vec<Vec<Vec<Point>>>>,
    pub compound: Option<Box<Compound>>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compound {
    pub operation: BooleanOp,
    pub operands: [Operand; 2],
}

impl Compound {
    pub fn paints(&self, index: usize) -> bool {
        self.operands
            .get(index)
            .is_some_and(|operand| operand.paint)
            && (index == 0 || self.operation != BooleanOp::Subtract)
    }

    fn painted_operands(&self) -> impl Iterator<Item = &Operand> {
        self.operands
            .iter()
            .enumerate()
            .filter_map(|(i, operand)| self.paints(i).then_some(operand))
    }
}

/// A bounded sample of an operand without an analytic form. Each run stores
/// its exclusive end pixel and straight RGBA, in row-major order.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stamp {
    pub width: u16,
    pub height: u16,
    pub runs: Vec<(u16, u32)>,
}

impl Stamp {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=192).contains(&self.width)
            || !(1..=192).contains(&self.height)
            || self.runs.first().is_none_or(|r| r.0 == 0)
            || self.runs.windows(2).any(|w| w[0].0 >= w[1].0)
            || self
                .runs
                .last()
                .is_none_or(|r| r.0 != self.width * self.height)
            || !self.runs.iter().any(|r| r.1 & 255 != 0)
        {
            return Err("Merge requires a nonempty sticker or path with valid pixels".into());
        }
        Ok(())
    }

    pub fn pixel(&self, p: Point) -> [u8; 4] {
        let axis = |v: f32, n: u16| ((v * f32::from(n)) as u16).min(n.saturating_sub(1));
        let index = u32::from(axis(p.y, self.height)) * u32::from(self.width)
            + u32::from(axis(p.x, self.width));
        let i = self.runs.partition_point(|r| u32::from(r.0) <= index);
        self.runs.get(i).map_or([0; 4], |r| r.1.to_be_bytes())
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operand {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamp: Option<Stamp>,
    pub name: String,
    pub form: Form,
    pub color: u32,
    #[serde(default)]
    pub fill_style: FillStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hatch_light: Option<bool>,
    #[serde(default)]
    pub outline: Outline,
    pub paint: bool,
    pub transform: Transform,
    pub appearance: Appearance,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Outline {
    pub color: u32,
    /// Width relative to the shorter side of the operand.
    pub width: f32,
    pub pattern: Pattern,
}

/// Maps the operand's unit square into its parent's unit square.
#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transform {
    pub origin: Point,
    pub x_axis: Point,
    pub y_axis: Point,
}

/// World-space vectors for the two axes of a shape's unit square.
#[derive(Clone, Copy)]
pub struct Basis {
    x_axis: Point,
    y_axis: Point,
}

impl From<Size> for Basis {
    fn from(size: Size) -> Self {
        Self {
            x_axis: Point::new(size.width, 0.),
            y_axis: Point::new(0., size.height),
        }
    }
}

impl Basis {
    fn vector(self, p: Point) -> Point {
        Point::new(
            p.x * self.x_axis.x + p.y * self.y_axis.x,
            p.x * self.x_axis.y + p.y * self.y_axis.y,
        )
    }

    pub fn compose(self, child: Transform) -> Self {
        Self {
            x_axis: self.vector(child.x_axis),
            y_axis: self.vector(child.y_axis),
        }
    }

    pub fn size(self) -> Size {
        Size::new(
            self.x_axis.x.hypot(self.x_axis.y),
            self.y_axis.x.hypot(self.y_axis.y),
        )
    }

    fn determinant(self) -> f64 {
        f64::from(self.x_axis.x) * f64::from(self.y_axis.y)
            - f64::from(self.x_axis.y) * f64::from(self.y_axis.x)
    }

    fn local(self, x: f64, y: f64) -> Point {
        let det = self.determinant();
        Point::new(
            ((x * f64::from(self.y_axis.y) - y * f64::from(self.y_axis.x)) / det) as f32,
            ((y * f64::from(self.x_axis.x) - x * f64::from(self.x_axis.y)) / det) as f32,
        )
    }
}

impl Transform {
    fn basis(self) -> Basis {
        Basis {
            x_axis: self.x_axis,
            y_axis: self.y_axis,
        }
    }

    pub fn parent(self, p: Point) -> Point {
        Point::new(
            self.origin.x + p.x * self.x_axis.x + p.y * self.y_axis.x,
            self.origin.y + p.x * self.x_axis.y + p.y * self.y_axis.y,
        )
    }

    fn subregion(self, bounds: Aabb) -> Self {
        let size = bounds.size();
        Self {
            origin: self.parent(bounds.min),
            x_axis: Point::new(self.x_axis.x * size.width, self.x_axis.y * size.width),
            y_axis: Point::new(self.y_axis.x * size.height, self.y_axis.y * size.height),
        }
    }

    fn in_region(self, bounds: Aabb) -> Self {
        let size = bounds.size();
        Self {
            origin: unit_point(bounds, self.origin),
            x_axis: Point::new(self.x_axis.x / size.width, self.x_axis.y / size.height),
            y_axis: Point::new(self.y_axis.x / size.width, self.y_axis.y / size.height),
        }
    }

    pub fn local(self, p: Point) -> Point {
        let x = f64::from(p.x) - f64::from(self.origin.x);
        let y = f64::from(p.y) - f64::from(self.origin.y);
        self.basis().local(x, y)
    }

    pub fn size(self, parent: Size) -> Size {
        Basis::from(parent).compose(self).size()
    }

    pub fn angle(self, parent: impl Into<Basis>) -> f32 {
        let parent = parent.into();
        let axis = parent.vector(self.x_axis);
        let delta = axis.y.atan2(axis.x) - parent.x_axis.y.atan2(parent.x_axis.x);
        delta.sin().atan2(delta.cos())
    }

    pub fn turn(&mut self, parent: impl Into<Basis>, delta: f32) {
        let parent = parent.into();
        let center = self.parent(Point::new(0.5, 0.5));
        let rotate = |axis: Point| {
            let p = parent.vector(axis);
            let (x, y) = crate::geom::rotate_vec(p.x, p.y, delta);
            parent.local(f64::from(x), f64::from(y))
        };
        self.x_axis = rotate(self.x_axis);
        self.y_axis = rotate(self.y_axis);
        self.origin = Point::new(
            center.x - (self.x_axis.x + self.y_axis.x) * 0.5,
            center.y - (self.x_axis.y + self.y_axis.y) * 0.5,
        );
    }

    fn validate(self) -> Result<(), String> {
        let points = [self.origin, self.x_axis, self.y_axis];
        if points
            .iter()
            .any(|p| !(-4.0..=4.0).contains(&p.x) || !(-4.0..=4.0).contains(&p.y))
            || self.basis().determinant() == 0.
        {
            return Err("Use a finite operand position and nonzero dimensions".into());
        }
        Ok(())
    }
}

impl Operand {
    pub fn from_element(element: &Element, parent: Aabb, name: String) -> Self {
        let a = crate::geom::rotate_about(
            element.reflect_local(element.bounds.min),
            element.bounds.center(),
            element.rotation,
        );
        let size = parent.size();
        let shape = element.bounds.size();
        let axis = |x, y| {
            let (x, y) = crate::geom::rotate_vec(x, y, element.rotation);
            // JSON clients canonicalize negative zero on a round trip.
            Point::new(x / size.width + 0., y / size.height + 0.)
        };
        Self {
            stamp: None,
            name,
            form: element.diagram.form,
            color: element.color,
            fill_style: element.diagram.fill_style,
            hatch_light: element.diagram.label_color.map(|ink| ink == u32::MAX),
            outline: Outline {
                color: element.stroke_color,
                width: element.stroke_width
                    / element
                        .bounds
                        .size()
                        .width
                        .min(element.bounds.size().height),
                pattern: element.diagram.pattern,
            },
            paint: true,
            transform: Transform {
                origin: unit_point(parent, a),
                x_axis: axis(
                    if element.diagram.flip_x {
                        -shape.width
                    } else {
                        shape.width
                    },
                    0.,
                ),
                y_axis: axis(
                    0.,
                    if element.diagram.flip_y {
                        -shape.height
                    } else {
                        shape.height
                    },
                ),
            },
            appearance: element.appearance.as_deref().cloned().unwrap_or_default(),
        }
    }
}

impl Element {
    /// A transient raster fill still belongs to the underlying shape.
    pub fn is_sampled_shape(&self) -> bool {
        self.kind == ElementKind::Image && self.appearance.is_some()
    }

    pub fn is_ink_path(&self) -> bool {
        matches!(self.kind, ElementKind::Stroke | ElementKind::Connector) && self.points.len() >= 2
    }

    pub fn has_shape_fill(&self) -> bool {
        self.appearance
            .as_deref()
            .is_some_and(|fill| !fill.is_empty())
    }

    pub fn contours(&self) -> &[Vec<Vec<Point>>] {
        self.appearance
            .as_deref()
            .and_then(|a| a.contours.as_deref())
            .unwrap_or_default()
    }

    pub fn contour_point(&self, p: Point) -> Point {
        let b = self.bounds;
        Point::new(
            b.min.x + p.x * b.size().width,
            b.min.y + p.y * b.size().height,
        )
    }

    pub fn is_compound(&self) -> bool {
        self.appearance
            .as_deref()
            .is_some_and(|appearance| appearance.has_geometry())
    }

    pub fn contains_shape_at(&self, world: Point) -> bool {
        let local = self.to_local(world);
        if !self.bounds.contains(local) {
            return false;
        }
        let size = self.bounds.size();
        let form = self.diagram.form;
        let shaped = self.is_compound()
            || (form != Form::Rectangle && (Appearance::accepts(self) || self.is_sampled_shape()));
        if !size.is_positive() || !shaped {
            return true;
        }
        let point = unit_point(self.bounds, local);
        if let Some(appearance) = &self.appearance {
            appearance.coverage(form, size).contains(point)
        } else {
            Appearance::default().coverage(form, size).contains(point)
        }
    }
}

impl Appearance {
    pub fn has_geometry(&self) -> bool {
        self.compound.is_some() || self.contours.is_some()
    }

    pub fn is_empty(&self) -> bool {
        !self.has_geometry() && self.layers.is_empty() && self.line_layers.is_empty()
    }

    /// Grow the sampling domain when edited operands extend past its edges.
    /// Rebase every child without moving it in world space.
    pub fn fit_bounds(&mut self, bounds: Aabb, rotation: f32) -> Aabb {
        let unit = unit_bounds();
        let extent = self.fit_operands(bounds.size().into());
        if extent == unit {
            return bounds;
        }
        let size = bounds.size();
        let extent_size = extent.size();
        let center = extent.center();
        let center = crate::geom::rotate_about(
            Point::new(
                bounds.min.x + center.x * size.width,
                bounds.min.y + center.y * size.height,
            ),
            bounds.center(),
            rotation,
        );
        let width = size.width * extent_size.width;
        let height = size.height * extent_size.height;
        Aabb::from_min_size(
            Point::new(center.x - width * 0.5, center.y - height * 0.5),
            Size::new(width, height),
        )
    }

    fn fit_operands(&mut self, parent: Basis) -> Aabb {
        let unit = unit_bounds();
        let Some(compound) = &mut self.compound else {
            return unit;
        };
        let mut extent = unit;
        for operand in &mut compound.operands {
            let basis = parent.compose(operand.transform);
            let child = operand.appearance.fit_operands(basis);
            if child != unit {
                let size = basis.size();
                operand.transform = operand.transform.subregion(child);
                let grown = parent.compose(operand.transform).size();
                operand.outline.width *=
                    size.width.min(size.height) / grown.width.min(grown.height);
            }
            for corner in [
                Point::ZERO,
                Point::new(1., 0.),
                unit.max,
                Point::new(0., 1.),
            ] {
                let p = operand.transform.parent(corner);
                extent.min.x = extent.min.x.min(p.x);
                extent.min.y = extent.min.y.min(p.y);
                extent.max.x = extent.max.x.max(p.x);
                extent.max.y = extent.max.y.max(p.y);
            }
        }
        if extent != unit {
            for operand in &mut compound.operands {
                operand.transform = operand.transform.in_region(extent);
            }
        }
        extent
    }
    pub fn shaders(&self) -> impl Iterator<Item = &ShaderLayer> {
        self.layers.iter().chain(&self.line_layers)
    }

    pub fn animates_ink(&self) -> bool {
        self.halo.is_some()
            && self.line_layers.iter().any(|l| {
                l.enabled
                    && l.opacity > 0.
                    && (l.source.contains("time") || l.source.contains("progress"))
            })
    }

    pub fn samples_line(&self, ms: u32) -> bool {
        self.line_layers
            .iter()
            .any(|layer| layer.sample_elapsed(ms).is_some())
    }

    pub fn last_shader_time(&self) -> u32 {
        let last = self
            .shaders()
            .filter(|layer| layer.enabled && layer.opacity > 0.)
            .map(|layer| layer.end_ms)
            .max()
            .unwrap_or(0);
        self.compound.as_deref().map_or(last, |compound| {
            compound
                .painted_operands()
                .map(|operand| operand.appearance.last_shader_time())
                .fold(last, u32::max)
        })
    }

    pub fn sample_time(&self, ms: u32) -> u32 {
        // Every layer can reproduce its current sample at the latest layer tick.
        let last = self
            .shaders()
            .filter_map(|layer| {
                layer
                    .sample_elapsed(ms)
                    .map(|elapsed| layer.start_ms + elapsed)
            })
            .max()
            .unwrap_or(0);
        self.compound.as_deref().map_or(last, |compound| {
            compound
                .painted_operands()
                .map(|operand| operand.appearance.sample_time(ms))
                .fold(last, u32::max)
        })
    }

    pub fn needs_sampling(&self, ms: u32) -> bool {
        self.compound.is_some()
            || self.samples_line(ms)
            || self
                .layers
                .iter()
                .any(|layer| layer.enabled && layer.opacity > 0. && layer.start_ms <= ms)
    }

    pub fn can_paint(element: &Element) -> bool {
        Self::accepts(element) || element.is_ink_path()
    }

    pub fn accepts(element: &Element) -> bool {
        matches!(element.kind, ElementKind::Rect | ElementKind::Ellipse)
            && element.bounds.size().is_positive()
    }

    pub fn check(&self) -> Result<(), String> {
        self.check_tree(0, &mut 0)
    }

    fn check_tree(&self, depth: u8, passes: &mut usize) -> Result<(), String> {
        if self.halo.is_some_and(|r| !(0.0..=512.0).contains(&r)) {
            return Err("Use an effect radius from 0 to 512".into());
        }
        if let Some(parts) = &self.contours
            && (self.compound.is_some()
                || parts.iter().any(|part| {
                    part.is_empty()
                        || part.iter().any(|ring| {
                            ring.len() < 3
                                || ring.iter().any(|p| {
                                    !(0.0..=1.0).contains(&p.x) || !(0.0..=1.0).contains(&p.y)
                                })
                        })
                }))
        {
            return Err("Use closed contours with at least three vertices in unit bounds and no operand tree".into());
        }
        *passes += self.layers.len() + self.line_layers.len();
        if depth > 4 || self.layers.len() > 8 || self.line_layers.len() > 8 || *passes > 16 {
            return Err("Use up to four levels of composition, eight shaders per stack and sixteen per shape".into());
        }
        for layer in self.shaders() {
            if layer.source.is_empty()
                || layer.source.len() > 4096
                || layer.name.trim().is_empty()
                || layer.name.len() > 96
                || !(0.0..=1.0).contains(&layer.opacity)
                || layer.start_ms >= layer.end_ms
                || layer.end_ms > 600000
            {
                return Err(format!(
                    "Check shader name, source, opacity and time range for {}",
                    layer.name
                ));
            }
        }
        if let Some(compound) = &self.compound {
            for operand in &compound.operands {
                operand.transform.validate()?;
                if let Some(stamp) = &operand.stamp {
                    stamp.check()?;
                    if operand.appearance.has_geometry() {
                        return Err("A sampled operand cannot also be a compound".into());
                    }
                }
                if !operand.outline.width.is_finite() || operand.outline.width < 0. {
                    return Err("Use a finite, non-negative operand outline width".into());
                }
                if operand.name.trim().is_empty() || operand.name.len() > 128 {
                    return Err("Use a short name for each operand".into());
                }
                operand.appearance.check_tree(depth + 1, passes)?;
            }
        }
        Ok(())
    }

    pub fn coverage(&self, form: Form, size: Size) -> Coverage {
        self.coverage_in(form, size.into())
    }

    fn coverage_in(&self, form: Form, basis: Basis) -> Coverage {
        if let Some(parts) = &self.contours {
            return Coverage::Contours(parts.clone());
        }
        if let Some(compound) = &self.compound {
            let children = compound.operands.each_ref().map(|operand| {
                (
                    operand.transform,
                    if let Some(stamp) = &operand.stamp {
                        Coverage::Stamp(stamp.clone())
                    } else {
                        operand
                            .appearance
                            .coverage_in(operand.form, basis.compose(operand.transform))
                    },
                )
            });
            Coverage::Boolean(compound.operation, Box::new(children))
        } else if form == Form::Ellipse {
            Coverage::Ellipse
        } else {
            let size = basis.size();
            let polygon = form.polygon(Aabb::from_min_size(Point::ZERO, size));
            Coverage::Polygon(
                polygon
                    .into_iter()
                    .map(|p| Point::new(p.x / size.width, p.y / size.height))
                    .collect(),
            )
        }
    }
}

fn unit_bounds() -> Aabb {
    Aabb {
        min: Point::ZERO,
        max: Point::new(1., 1.),
    }
}

#[derive(PartialEq)]
pub enum Coverage {
    Stamp(Stamp),
    Ellipse,
    Polygon(Vec<Point>),
    Contours(Vec<Vec<Vec<Point>>>),
    Boolean(BooleanOp, Box<[(Transform, Coverage); 2]>),
}

impl Coverage {
    pub fn contains(&self, p: Point) -> bool {
        if !(0.0..=1.).contains(&p.x) || !(0.0..=1.).contains(&p.y) {
            return false;
        }
        match self {
            Self::Contours(parts) => {
                let mut inside = false;
                for ring in parts.iter().flatten() {
                    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                        let cross = (p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x);
                        if cross.abs() <= f32::EPSILON * ((b.x - a.x).abs() + (b.y - a.y).abs())
                            && p.x >= a.x.min(b.x)
                            && p.x <= a.x.max(b.x)
                            && p.y >= a.y.min(b.y)
                            && p.y <= a.y.max(b.y)
                        {
                            return true;
                        }
                        if (a.y > p.y) != (b.y > p.y) && (cross < 0.) == (b.y > a.y) {
                            inside = !inside;
                        }
                    }
                }
                inside
            }
            Self::Stamp(s) => s.pixel(p)[3] != 0,
            Self::Ellipse => (2. * p.x - 1.).powi(2) + (2. * p.y - 1.).powi(2) <= 1.,
            Self::Polygon(points) => points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .all(|(a, b)| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) >= -0.000001),
            Self::Boolean(op, operands) => {
                let [(a, left), (b, right)] = operands.as_ref();
                op.contains(left.contains(a.local(p)), right.contains(b.local(p)))
            }
        }
    }

    pub(crate) fn attachment(&self, side: Side, size: Size) -> Option<Point> {
        let extent = self.extent()?;
        let line = |offset| match side {
            Side::North => (Point::new(offset, 0.), Point::new(offset, 1.)),
            Side::East => (Point::new(1., offset), Point::new(0., offset)),
            Side::South => (Point::new(offset, 1.), Point::new(offset, 0.)),
            Side::West => (Point::new(0., offset), Point::new(1., offset)),
        };
        let cut = |offset| {
            let (start, end) = line(offset);
            self.first_covered(start, end)
        };
        if let Some(port) = cut(0.5) {
            return Some(port);
        }
        // A disconnected shape can miss the midline. Probe the same
        // transverse sample rows as the maximum-resolution fill.
        let (across, min, max) = match side {
            Side::North | Side::South => (size.width, extent.min.x, extent.max.x),
            Side::East | Side::West => (size.height, extent.min.y, extent.max.y),
        };
        let rows = ((384. * across / size.width.max(size.height)).round() as u32).clamp(1, 384);
        let mut offsets = (0..rows)
            .map(|i| (i as f32 + 0.5) / rows as f32)
            .filter(|&p| p >= min && p <= max)
            .collect::<Vec<_>>();
        offsets.sort_by(|a, b| (a - 0.5).abs().total_cmp(&(b - 0.5).abs()));
        offsets.into_iter().filter(|&p| p != 0.5).find_map(cut)
    }

    fn extent(&self) -> Option<Aabb> {
        let intersect = |a: Aabb, b: Aabb| {
            let bounds = Aabb {
                min: Point::new(a.min.x.max(b.min.x), a.min.y.max(b.min.y)),
                max: Point::new(a.max.x.min(b.max.x), a.max.y.min(b.max.y)),
            };
            bounds.size().is_positive().then_some(bounds)
        };
        match self {
            Self::Contours(parts) if parts.is_empty() => None,
            Self::Contours(_) | Self::Ellipse | Self::Stamp(_) => Some(unit_bounds()),
            Self::Polygon(points) => Aabb::from_points(points),
            Self::Boolean(op, operands) => {
                if matches!(op, BooleanOp::Subtract | BooleanOp::Exclude)
                    && operands[0] == operands[1]
                {
                    return None;
                }
                let [a, b] = operands.each_ref().map(|(transform, child)| {
                    let bounds = child.extent()?;
                    let corners = [
                        bounds.min,
                        Point::new(bounds.max.x, bounds.min.y),
                        bounds.max,
                        Point::new(bounds.min.x, bounds.max.y),
                    ]
                    .map(|p| transform.parent(p));
                    intersect(Aabb::from_points(&corners)?, unit_bounds())
                });
                match op {
                    BooleanOp::Subtract => a,
                    BooleanOp::Intersect => intersect(a?, b?),
                    BooleanOp::Union | BooleanOp::Exclude => match (a, b) {
                        (Some(a), Some(b)) => Some(a.union(b)),
                        (a, b) => a.or(b),
                    },
                }
            }
        }
    }

    fn first_covered(&self, start: Point, end: Point) -> Option<Point> {
        let mut cuts = vec![0., 1.];
        self.add_crossings(start, end, &mut cuts);
        cuts.sort_unstable_by(f64::total_cmp);
        cuts.dedup();
        let point = |t: f64| {
            let axis = |a: f32, b: f32| (f64::from(a) + f64::from(b - a) * t) as f32;
            Point::new(axis(start.x, end.x), axis(start.y, end.y))
        };
        cuts.windows(2)
            .find(|cut| self.contains(point((cut[0] + cut[1]) * 0.5)))
            .map(|cut| point(cut[0]))
    }

    fn add_crossings(&self, start: Point, end: Point, cuts: &mut Vec<f64>) {
        let dx = f64::from(end.x) - f64::from(start.x);
        let dy = f64::from(end.y) - f64::from(start.y);
        let mut push = |t| {
            if (0. ..=1.).contains(&t) {
                cuts.push(t);
            }
        };
        match self {
            Self::Contours(parts) => {
                for ring in parts.iter().flatten() {
                    Self::Polygon(ring.clone()).add_crossings(start, end, cuts);
                }
            }
            Self::Stamp(stamp) => {
                for (n, from, d) in [(stamp.width, start.x, dx), (stamp.height, start.y, dy)] {
                    if d != 0. {
                        for i in 0..=n {
                            push((f64::from(i) / f64::from(n) - f64::from(from)) / d);
                        }
                    }
                }
            }
            Self::Ellipse => {
                let x = f64::from(start.x) - 0.5;
                let y = f64::from(start.y) - 0.5;
                let a = dx * dx + dy * dy;
                let b = x * dx + y * dy;
                let discriminant = b * b - a * (x * x + y * y - 0.25);
                if a > 0. && discriminant >= 0. {
                    let delta = discriminant.sqrt();
                    push((-b - delta) / a);
                    push((-b + delta) / a);
                }
            }
            Self::Polygon(points) => {
                for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
                    let x = f64::from(b.x) - f64::from(a.x);
                    let y = f64::from(b.y) - f64::from(a.y);
                    let rate = x * dy - y * dx;
                    if rate != 0. {
                        push(
                            (y * (f64::from(start.x) - f64::from(a.x))
                                - x * (f64::from(start.y) - f64::from(a.y)))
                                / rate,
                        );
                    }
                }
            }
            Self::Boolean(_, operands) => {
                for (transform, child) in operands.as_ref() {
                    child.add_crossings(transform.local(start), transform.local(end), cuts);
                }
            }
        }
    }
}

pub fn unit_point(bounds: Aabb, p: Point) -> Point {
    let size = bounds.size();
    Point::new(
        (p.x - bounds.min.x) / size.width,
        (p.y - bounds.min.y) / size.height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElementId;

    #[test]
    fn attachments_reach_disconnected_regions_and_follow_rotation() -> Result<(), String> {
        let frame = Aabb::from_min_size(Point::ZERO, Size::new(100., 100.));
        let bounds = |x, y| Aabb::from_min_size(Point::new(x, y), Size::new(20., 20.));
        let a = Element::new(
            ElementId::from_raw(1),
            ElementKind::Ellipse,
            bounds(10., 10.),
            0,
        );
        let b = Element::new(
            ElementId::from_raw(2),
            ElementKind::Ellipse,
            bounds(70., 70.),
            0,
        );
        let mut shape = Element::new(ElementId::from_raw(3), ElementKind::Rect, frame, 0);
        shape.appearance = Some(std::sync::Arc::new(Appearance {
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Union,
                operands: [
                    Operand::from_element(&a, frame, "First".into()),
                    Operand::from_element(&b, frame, "Second".into()),
                ],
            })),
            ..Default::default()
        }));
        let port = shape
            .attachment_port(Side::East)
            .ok_or("Missing attachment")?;
        assert!(port.x >= 10. && (port.y < 30. || port.y > 70.));
        assert!(!shape.accepts_attachment_at(Point::new(50., 50.)));
        shape.rotation = std::f32::consts::FRAC_PI_2;
        let rotated = shape
            .attachment_port(Side::East)
            .ok_or("Missing rotated attachment")?;
        assert_eq!(
            rotated,
            crate::geom::rotate_about(port, shape.bounds.center(), shape.rotation)
        );
        Ok(())
    }

    #[test]
    fn extending_a_nested_domain_keeps_the_existing_outline_width() -> Result<(), String> {
        let frame = Aabb::from_min_size(Point::ZERO, Size::new(100., 100.));
        let mut shape = Element::new(ElementId::from_raw(1), ElementKind::Rect, frame, 0);
        shape.stroke_width = 5.;
        let inner = Operand::from_element(&shape, frame, "Inner".into());
        let mut moved = inner.clone();
        moved.transform.origin = Point::new(1.5, 1.5);
        let mut nested = inner.clone();
        nested.appearance.compound = Some(Box::new(Compound {
            operation: BooleanOp::Union,
            operands: [inner.clone(), moved],
        }));
        let mut appearance = Appearance {
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Union,
                operands: [nested, inner],
            })),
            ..Default::default()
        };
        let bounds = appearance.fit_bounds(frame, 0.);
        appearance.check()?;
        assert_eq!(bounds.size(), Size::new(250., 250.));
        let nested = &appearance
            .compound
            .as_ref()
            .ok_or("Missing compound")?
            .operands[0];
        let size = nested.transform.size(bounds.size());
        assert!((nested.outline.width * size.width.min(size.height) - 5.).abs() < 0.001);
        assert!(
            appearance
                .coverage(Form::Rectangle, bounds.size())
                .contains(Point::new(0.7, 0.7))
        );
        assert!(
            !appearance
                .coverage(Form::Rectangle, bounds.size())
                .contains(Point::new(0.5, 0.5))
        );
        Ok(())
    }

    #[test]
    fn turning_under_a_sheared_parent_keeps_both_physical_dimensions() {
        let parent = Basis::from(Size::new(150., 50.)).compose(Transform {
            origin: Point::ZERO,
            x_axis: Point::new(0.7, 0.1),
            y_axis: Point::new(0.3, 0.6),
        });
        let mut operand = Transform {
            origin: Point::new(0.2, 0.3),
            x_axis: Point::new(0.5, 0.1),
            y_axis: Point::new(-0.2, 0.4),
        };
        let center = operand.parent(Point::new(0.5, 0.5));
        let size = parent.compose(operand).size();
        let angle = operand.angle(parent);
        operand.turn(parent, 0.35);
        let turned = parent.compose(operand).size();
        let new_center = operand.parent(Point::new(0.5, 0.5));
        assert!((turned.width - size.width).abs() < 0.001);
        assert!((turned.height - size.height).abs() < 0.001);
        assert!((new_center.x - center.x).abs() < 0.001 && (new_center.y - center.y).abs() < 0.001);
        assert!((operand.angle(parent) - angle - 0.35).abs() < 0.001);
    }
}
