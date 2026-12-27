//! Sample saved fill programs on the normal edit and presentation paths.
use super::{Shader, shader};
use e6_scene::{
    Element, ElementKind, FillStyle, Form, ImageAsset, Point, Size,
    appearance::{Appearance, Basis, Blend, Coverage, Operand, Outline},
    paint::{self, Axis},
};
use std::{borrow::Cow, sync::Arc};

mod outline;

const IMAGE_BYTES: usize = 24 * 1024 * 1024;
const IMAGE_LIMIT: usize = 256;

pub fn check_fill(appearance: &Appearance) -> Result<(), String> {
    appearance.check()?;
    check_programs(appearance)
}

fn check_programs(appearance: &Appearance) -> Result<(), String> {
    for layer in appearance.shaders() {
        Shader::compile(&shader::without_comments(&layer.source))
            .map_err(|why| format!("{} · {why}", layer.name))?;
    }
    if let Some(compound) = &appearance.compound {
        for operand in &compound.operands {
            check_programs(&operand.appearance)?;
        }
    }
    Ok(())
}

#[derive(Clone, PartialEq)]
struct Key {
    appearance: Arc<Appearance>,
    ink: Option<Vec<Vec<Point>>>,
    form: Form,
    size: Size,
    brush: SurfacePaint,
    seed: Option<ImageAsset>,
    ms: u32,
    edge: u32,
}

#[derive(Clone)]
struct CachedImage {
    key: Key,
    result: Result<ImageAsset, String>,
    used: u64,
    bytes: usize,
}

#[derive(Clone, Default)]
pub struct FillCache {
    images: Vec<CachedImage>,
    generation: u64,
    bytes: usize,
    programs: shader::FillPrograms,
}

#[derive(Clone, Copy, PartialEq)]
struct SurfacePaint {
    color: u32,
    label: u32,
    style: FillStyle,
    outline: Outline,
}

impl SurfacePaint {
    fn operand(operand: &Operand, size: Size) -> Self {
        let label = operand.hatch_light.map_or_else(
            || e6_scene::diagram::shape_label_ink(operand.color),
            |light| if light { u32::MAX } else { 0xff000000 },
        );
        Self {
            color: operand.color,
            label,
            style: operand.fill_style,
            outline: Outline {
                width: operand.outline.width * size.width.min(size.height),
                ..operand.outline
            },
        }
    }

    fn colors(self, size: Size) -> impl Fn(Point) -> Pixel {
        let ramp = paint::ramp(self.style, self.color);
        let hatch = matches!(self.style, FillStyle::Hatch | FillStyle::Crosshatch);
        let ink = rgba(paint::hatch_ink(self.color, self.label));
        let spacing = (size.width + size.height) / paint::hatch_count(size) as f32;
        move |p| {
            let mut color = rgba(self.color);
            if let Some(ramp) = &ramp {
                let t = match ramp.axis {
                    Axis::Across => p.x,
                    Axis::Down => p.y,
                    Axis::Radius => 2. * (p.x - 0.5).hypot(p.y - 0.5),
                }
                .clamp(0., 1.);
                let i = ramp
                    .stops
                    .partition_point(|(at, _)| *at <= t)
                    .clamp(1, ramp.stops.len() - 1);
                let (lo, a) = ramp.stops[i - 1];
                let (hi, b) = ramp.stops[i];
                let blend = (t - lo) / (hi - lo);
                let (a, b) = (rgba(a), rgba(b));
                color = std::array::from_fn(|i| {
                    (f32::from(a[i]) * (1. - blend) + f32::from(b[i]) * blend).round() as u8
                });
            }
            if hatch && ink[3] > 0 {
                let on_rule = |y: f32| {
                    let span = p.x * size.width + y * size.height;
                    let index = (span / spacing).round();
                    index > 0.
                        && index < paint::hatch_count(size) as f32
                        && (span - spacing * index).abs()
                            <= paint::HATCH_WIDTH * std::f32::consts::FRAC_1_SQRT_2
                };
                if on_rule(p.y) || self.style == FillStyle::Crosshatch && on_rule(1. - p.y) {
                    color = compose(color, ink, 1., Blend::Over);
                }
            }
            color
        }
    }
}

impl FillCache {
    pub fn image(
        &mut self,
        element: &Element,
        ms: u32,
        edge: u32,
    ) -> Result<Option<ImageAsset>, String> {
        self.generation = self.generation.saturating_add(1);
        let ink = element
            .appearance
            .as_ref()
            .is_some_and(|a| (element.is_ink_path() || a.halo.is_some()) && a.samples_line(ms));
        if element.is_ink_path() && !ink {
            return Ok(None);
        }
        self.sample_image(element, ms, edge, ink)
    }

    fn sample_image(
        &mut self,
        element: &Element,
        ms: u32,
        edge: u32,
        ink: bool,
    ) -> Result<Option<ImageAsset>, String> {
        let Some(appearance) = &element.appearance else {
            return Ok(None);
        };
        if !Appearance::can_paint(element)
            && !(element.kind == ElementKind::Image
                && element.bounds.size().is_positive()
                && element.image.is_some())
        {
            return Err(format!("{} cannot use a shader fill", element.reference()));
        }
        let key = Key {
            appearance: appearance.clone(),
            form: element.diagram.form,
            ink: ink.then(|| super::ink::paths(element)),
            size: if ink {
                super::ink::bounds(element)
            } else {
                element.bounds
            }
            .size(),
            brush: SurfacePaint {
                color: element.color,
                label: element.label_ink(),
                style: element.diagram.fill_style,
                outline: Outline {
                    color: element.stroke_color,
                    width: if appearance.has_geometry() || appearance.samples_line(ms) {
                        element.stroke_width
                    } else {
                        0.
                    },
                    pattern: element.diagram.pattern,
                },
            },
            seed: element.image.clone(),
            ms: appearance.sample_time(ms),
            edge: edge.clamp(1, 384),
        };
        let result_for = |result: Result<ImageAsset, String>| {
            result
                .map(Some)
                .map_err(|why| format!("Paint on {} · {why}", element.reference()))
        };
        if let Some(entry) = self.images.iter_mut().find(|entry| entry.key == key) {
            entry.used = self.generation;
            return result_for(entry.result.clone());
        }
        appearance.check()?;
        let density = key.edge as f32 / key.size.width.max(key.size.height);
        let pixels = |extent: f32| ((extent * density).round() as usize).clamp(1, 384);
        let dims = [pixels(key.size.width), pixels(key.size.height)];
        let [width, height] = dims;
        let points = (0..width * height)
            .map(|i| {
                Point::new(
                    (i % width) as f32 / width as f32 + 0.5 / width as f32,
                    (i / width) as f32 / height as f32 + 0.5 / height as f32,
                )
            })
            .collect::<Vec<_>>();
        let mut sampler = Sampler {
            ms: key.ms,
            dims,
            density,
            programs: &mut self.programs,
        };
        let coverage = appearance.coverage(key.form, key.size);
        let region = Region {
            basis: key.size.into(),
            appearance,
            coverage: &coverage,
            points: &points,
            clip: None,
        };
        let samples = if let Some(paths) = &key.ink {
            let alpha = super::ink::mask(
                paths,
                dims,
                key.size,
                element.stroke_width,
                appearance.halo.unwrap_or(0.),
            );
            let mask = alpha.iter().map(|&a| a > 0).collect::<Vec<_>>();
            let mut ink = vec![rgba(element.stroke_color); alpha.len()];
            for (p, &a) in ink.iter_mut().zip(&alpha) {
                p[3] = a;
            }
            sampler
                .stack(
                    &appearance.line_layers,
                    &points,
                    &mask,
                    key.size,
                    element.stroke_color,
                    &mut ink,
                )
                .map(|()| {
                    // Apply stroke opacity once, after compositing all passes.
                    let opacity = if element.stroke_width > 0. {
                        (element.stroke_color >> 24) as u16
                    } else {
                        255
                    };
                    for (p, a) in ink.iter_mut().zip(alpha) {
                        p[3] = ((u16::from(p[3].min(a)) * opacity + 127) / 255) as u8;
                    }
                    ink
                })
        } else {
            sampler.paint(region, key.brush, key.seed.as_ref())
        };
        let image = samples.map(|rgba| ImageAsset {
            width: width as u32,
            height: height as u32,
            rgba: Arc::new(rgba.into_iter().flatten().collect()),
            encoded: Arc::default(),
        });
        let bytes = key.ink.as_ref().map_or(0, |paths| {
            paths
                .iter()
                .map(|path| std::mem::size_of_val(path.as_slice()))
                .sum::<usize>()
        }) + image
            .as_ref()
            .map_or_else(String::len, |asset| asset.rgba.len())
            + key
                .seed
                .as_ref()
                .map_or(0, |seed| seed.rgba.len() + seed.encoded.len());
        if bytes > IMAGE_BYTES {
            return result_for(image);
        }
        while self.bytes + bytes > IMAGE_BYTES || self.images.len() >= IMAGE_LIMIT {
            // Protect the most recent display pass from being evicted one
            // element at a time when its visible rasters exceed the budget.
            let Some((index, _)) = self
                .images
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.used < self.generation.saturating_sub(1))
                .min_by_key(|(_, entry)| entry.used)
            else {
                return result_for(image);
            };
            self.bytes -= self.images.swap_remove(index).bytes;
        }
        self.bytes += bytes;
        self.images.push(CachedImage {
            key,
            result: image.clone(),
            used: self.generation,
            bytes,
        });
        result_for(image)
    }

    /// Expand only display copies. The original element still owns its label,
    /// outline, transform and selection. Its fill is supplied by the paint pass.
    pub fn layers<'a>(
        &mut self,
        elements: &'a [Element],
        ms: u32,
        edge: u32,
    ) -> Result<Cow<'a, [Element]>, String> {
        let (display, errors) = self.display(elements, ms, edge);
        if errors.is_empty() {
            Ok(display)
        } else {
            Err(errors.join("\n"))
        }
    }

    /// SVG and Vello can clip ordinary gradients and hatching to vector paths.
    /// Only procedural paint needs a texture for these backends.
    pub fn export_layers<'a>(
        &mut self,
        elements: &'a [Element],
        ms: u32,
        edge: u32,
    ) -> Result<Cow<'a, [Element]>, String> {
        let (display, errors) = self.expand(elements, ms, ms, edge, &|_| true, false);
        if errors.is_empty() {
            Ok(display)
        } else {
            Err(errors.join("\n"))
        }
    }

    pub fn display<'a>(
        &mut self,
        elements: &'a [Element],
        ms: u32,
        edge: u32,
    ) -> (Cow<'a, [Element]>, Vec<String>) {
        self.display_where(elements, ms, edge, |_| true)
    }

    pub fn display_where<'a>(
        &mut self,
        elements: &'a [Element],
        ms: u32,
        edge: u32,
        visible: impl Fn(&Element) -> bool,
    ) -> (Cow<'a, [Element]>, Vec<String>) {
        self.display_with_ink_clock(elements, ms, ms, edge, visible)
    }

    /// The canvas can animate effects independently of a paused document.
    pub fn display_with_ink_clock<'a>(
        &mut self,
        elements: &'a [Element],
        ms: u32,
        ink_ms: u32,
        edge: u32,
        visible: impl Fn(&Element) -> bool,
    ) -> (Cow<'a, [Element]>, Vec<String>) {
        self.expand(elements, ms, ink_ms, edge, &visible, true)
    }

    fn expand<'a>(
        &mut self,
        elements: &'a [Element],
        ms: u32,
        ink_ms: u32,
        edge: u32,
        visible: &dyn Fn(&Element) -> bool,
        sample_contour_styles: bool,
    ) -> (Cow<'a, [Element]>, Vec<String>) {
        self.generation = self.generation.saturating_add(1);
        let mut output = None;
        let mut errors = Vec::new();
        for (index, element) in elements.iter().enumerate() {
            let effect_ms = if element
                .appearance
                .as_ref()
                .is_some_and(|a| a.animates_ink())
            {
                ink_ms
            } else {
                ms
            };
            // Emit the effect beside its owner, never as a global overlay.
            let mut base;
            let element = if element.paints_on_canvas()
                && element.appearance.as_ref().is_some_and(|a| {
                    (element.is_ink_path() || a.halo.is_some()) && a.samples_line(effect_ms)
                }) {
                let mut effect = Element::new(
                    element.id,
                    ElementKind::Image,
                    super::ink::bounds(element),
                    0,
                );
                effect.rotation = element.rotation;
                effect.diagram.flip_x = element.diagram.flip_x;
                effect.diagram.flip_y = element.diagram.flip_y;
                if visible(&effect) {
                    let display = output.get_or_insert_with(|| elements[..index].to_vec());
                    match self.sample_image(element, effect_ms, edge, true) {
                        Ok(Some(asset)) => {
                            effect.image = Some(asset);
                            display.push(effect);
                        }
                        Ok(None) => {
                            errors.push(format!("Missing effect for {}", element.reference()))
                        }
                        Err(error) => errors.push(error),
                    }
                    if element.is_ink_path() && element.text.is_empty() {
                        continue;
                    }
                }
                base = element.clone();
                base.stroke_width = 0.;
                if let Some(a) = &mut base.appearance {
                    Arc::make_mut(a).line_layers.clear();
                }
                &base
            } else {
                element
            };
            let wants_fill = element.appearance.as_deref().is_some_and(|appearance| {
                appearance.needs_sampling(ms)
                    || (sample_contour_styles
                        && appearance.contours.is_some()
                        && element.diagram.fill_style != FillStyle::Solid)
            });
            let wants_outline = element.is_sampled_shape()
                && element.stroke_width > 0.
                && element.stroke_color >> 24 > 0;
            if !element.paints_on_canvas() || !(wants_fill || wants_outline) || !visible(element) {
                if let Some(output) = &mut output {
                    Vec::push(output, element.clone());
                }
                continue;
            }
            let output = output.get_or_insert_with(|| elements[..index].to_vec());
            if wants_fill {
                match self.sample_image(element, ms, edge, false) {
                    Ok(Some(image)) => {
                        let mut fill = Element::new(
                            element.id,
                            ElementKind::Image,
                            element.bounds,
                            element.color,
                        );
                        fill.image = Some(image);
                        fill.rotation = element.rotation;
                        fill.diagram.flip_x = element.diagram.flip_x;
                        fill.diagram.flip_y = element.diagram.flip_y;
                        output.push(fill);
                    }
                    Ok(None) => {
                        errors.push(format!("Missing sampled fill on {}", element.reference()))
                    }
                    Err(error) => errors.push(error),
                }
            } else {
                output.push(element.clone());
            }
            let mut shape = element.clone();
            shape.diagram.label_color = Some(element.label_ink());
            shape.color = 0;
            if shape.kind == ElementKind::Image {
                shape.kind = shape.diagram.form.kind();
                shape.image = None;
            }
            if shape.is_compound()
                || shape
                    .appearance
                    .as_ref()
                    .is_some_and(|a| a.samples_line(ms))
            {
                shape.stroke_width = 0.;
            }
            output.push(shape);
        }
        (output.map_or(Cow::Borrowed(elements), Cow::Owned), errors)
    }
}

type Pixel = [u8; 4];

fn rgba(color: u32) -> Pixel {
    let [a, r, g, b] = color.to_be_bytes();
    [r, g, b, a]
}

fn compose(base: Pixel, shade: Pixel, opacity: f32, blend: Blend) -> Pixel {
    let a = base[3] as f32 / 255.;
    let b = shade[3] as f32 / 255.;
    if blend == Blend::Mask {
        return [
            base[0],
            base[1],
            base[2],
            (255. * a * (1. - opacity + b * opacity)).round() as u8,
        ];
    }
    let front = b * opacity;
    let back = a
        * (1.
            - if blend == Blend::Replace {
                opacity
            } else {
                front
            });
    let alpha = (front + back).clamp(0., 1.);
    if alpha == 0. {
        return [0; 4];
    }
    std::array::from_fn(|i| {
        if i == 3 {
            (alpha * 255.).round() as u8
        } else {
            ((base[i] as f32 * back + shade[i] as f32 * front) / alpha).round() as u8
        }
    })
}

struct Region<'a> {
    basis: Basis,
    appearance: &'a Appearance,
    coverage: &'a Coverage,
    points: &'a [Point],
    clip: Option<&'a [bool]>,
}

struct Sampler<'a> {
    ms: u32,
    dims: [usize; 2],
    density: f32,
    programs: &'a mut shader::FillPrograms,
}

impl Sampler<'_> {
    fn paint(
        &mut self,
        region: Region<'_>,
        brush: SurfacePaint,
        seed: Option<&ImageAsset>,
    ) -> Result<Vec<Pixel>, String> {
        let Region {
            basis,
            appearance,
            coverage,
            points,
            clip,
        } = region;
        let inside = points
            .iter()
            .map(|&p| coverage.contains(p))
            .collect::<Vec<_>>();
        let mask: Cow<'_, [bool]> = if let Some(clip) = clip {
            Cow::Owned(inside.iter().zip(clip).map(|(&a, &b)| a && b).collect())
        } else {
            Cow::Borrowed(&inside)
        };
        let mut pixels = vec![[0; 4]; mask.len()];
        if !mask.contains(&true) {
            return Ok(pixels);
        }
        let size = basis.size();
        let base = brush.colors(size);
        let visible = || (0..mask.len()).filter(|&i| mask[i]);
        if let Some(seed) = seed {
            for i in visible() {
                let p = points[i];
                let x = (p.x * seed.width as f32) as usize;
                let y = (p.y * seed.height as f32) as usize;
                pixels[i] = *seed
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .get(y * seed.width as usize + x)
                    .ok_or("The animated image has invalid fill pixels")?;
            }
        } else if let Coverage::Stamp(stamp) = coverage {
            for i in visible() {
                pixels[i] = stamp.pixel(points[i]);
            }
        } else {
            if let (Some(compound), Coverage::Boolean(_, children)) =
                (&appearance.compound, coverage)
            {
                for (i, operand) in compound.operands.iter().enumerate() {
                    if !compound.paints(i) {
                        continue;
                    }
                    let (transform, coverage) = &children[i];
                    let local = points
                        .iter()
                        .map(|&p| transform.local(p))
                        .collect::<Vec<_>>();
                    let basis = basis.compose(*transform);
                    let child = Region {
                        basis,
                        appearance: &operand.appearance,
                        coverage,
                        points: &local,
                        clip: Some(&mask),
                    };
                    let paint = self
                        .paint(child, SurfacePaint::operand(operand, basis.size()), None)
                        .map_err(|why| format!("{} · {why}", operand.name))?;
                    for i in visible() {
                        pixels[i] = compose(pixels[i], paint[i], 1., Blend::Over);
                    }
                }
            }
            for i in visible() {
                pixels[i] = compose(pixels[i], base(points[i]), 1., Blend::Over);
            }
        }

        self.stack(
            &appearance.layers,
            points,
            &mask,
            size,
            brush.color,
            &mut pixels,
        )?;
        let line = brush.outline;
        if line.width > 0. && (line.color >> 24 > 0 || appearance.samples_line(self.ms)) {
            let border =
                outline::opacity(&inside, self.dims, line.width * self.density, line.pattern);
            if appearance.samples_line(self.ms) {
                let mut ink = vec![rgba(line.color); mask.len()];
                let edge = (0..mask.len())
                    .map(|i| mask[i] && border[i] > 0.)
                    .collect::<Vec<_>>();
                self.stack(
                    &appearance.line_layers,
                    points,
                    &edge,
                    size,
                    line.color,
                    &mut ink,
                )?;
                for i in visible() {
                    pixels[i] = compose(pixels[i], ink[i], border[i], Blend::Over);
                }
            } else {
                for i in visible() {
                    pixels[i] = compose(pixels[i], rgba(line.color), border[i], Blend::Over);
                }
            }
        }
        Ok(pixels)
    }

    fn stack(
        &mut self,
        layers: &[e6_scene::appearance::ShaderLayer],
        points: &[Point],
        mask: &[bool],
        size: Size,
        color: u32,
        pixels: &mut [Pixel],
    ) -> Result<(), String> {
        for (layer, elapsed) in layers.iter().filter_map(|layer| {
            layer
                .sample_elapsed(self.ms)
                .map(|elapsed| (layer, elapsed))
        }) {
            let input = shader::FillInput {
                points,
                pixels: pixels.as_flattened(),
                mask,
            };
            let image = self
                .programs
                .sample(layer, elapsed, self.dims, size, color, input)
                .map_err(|why| format!("{} · {why}", layer.name))?;
            let shade = image.rgba.as_chunks::<4>().0;
            for i in (0..mask.len()).filter(|&i| mask[i]) {
                pixels[i] = compose(pixels[i], shade[i], layer.opacity, layer.blend);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gesture::topmost_at_zoom;
    use e6_scene::{
        Aabb, ElementId,
        appearance::{BooleanOp, Compound, ShaderLayer},
    };

    fn shape(id: u64, x: f32, width: f32, color: u32) -> Element {
        Element::new(
            ElementId::from_raw(id),
            ElementKind::Rect,
            Aabb::from_min_size(Point::new(x, 0.), Size::new(width, 10.)),
            color,
        )
    }

    fn shader(name: &str, source: &str, blend: Blend) -> ShaderLayer {
        ShaderLayer {
            name: name.into(),
            source: source.into(),
            blend,
            opacity: 1.,
            enabled: true,
            start_ms: 0,
            end_ms: 10000,
        }
    }

    #[test]
    fn gradient_conversion_keeps_fill_and_line_pixels() -> Result<(), String> {
        use crate::animation::gradient::{Direction, Gradient};
        for direction in [
            Direction::Across,
            Direction::Down,
            Direction::Diagonal,
            Direction::Radial,
        ] {
            let gradient = Gradient {
                direction,
                ..Default::default()
            };
            assert_eq!(Gradient::read(&gradient.source()), Some(gradient));
            assert_eq!(Gradient::read(&gradient.shader()), None);
            assert_eq!(Gradient::read(&(gradient.source() + " ")), None);
            let mut cache = FillCache::default();
            let mut rect = shape(1, 0., 10., 0).outlined(0xff00ff00, 2.);
            let mut paint = Appearance {
                layers: vec![shader("Ramp", &gradient.source(), Blend::Replace)],
                line_layers: vec![shader(
                    "Edge",
                    "return vec3(1.0, 0.0, 0.0);",
                    Blend::Replace,
                )],
                ..Default::default()
            };
            rect.appearance = Some(Arc::new(paint.clone()));
            let original = cache.image(&rect, 0, 10)?.ok_or("Missing gradient")?;
            assert_eq!(pixel(&original, 0, 5)?, [255, 0, 0, 255]);
            let center = pixel(&original, 5, 5)?;
            let corner = pixel(&original, 3, 3)?;
            if direction == Direction::Radial {
                assert!(center[1] < corner[1]);
            } else {
                assert!(center[1] > corner[1]);
            }
            paint.layers[0].source = gradient.shader();
            rect.appearance = Some(Arc::new(paint.clone()));
            let converted = cache.image(&rect, 0, 10)?.ok_or("Missing shader")?;
            assert_eq!(original.rgba, converted.rgba);
            for enabled in [true, false] {
                paint.line_layers[0].enabled = enabled;
                rect.appearance = Some(Arc::new(paint.clone()));
                let (display, errors) = cache.display(std::slice::from_ref(&rect), 0, 10);
                assert!(errors.is_empty());
                assert_eq!(
                    display.last().ok_or("Missing shape")?.stroke_width,
                    if enabled { 0. } else { 2. }
                );
            }
        }
        Ok(())
    }

    #[test]
    fn fill_layers_keep_their_own_sample_cadence() -> Result<(), String> {
        let mut shape = shape(26, 0., 20., 0);
        let mut clock = shader("Clock", "return vec3(progress, 0.0, 0.0);", Blend::Replace);
        clock.start_ms = 13;
        clock.end_ms = 213;
        let mut transparent = shader("Overlay", "return vec4(0.0, 0.0, 0.0, 0.0);", Blend::Over);
        transparent.start_ms = 44;
        transparent.end_ms = 171;
        shape.appearance = Some(Arc::new(Appearance {
            layers: vec![clock, transparent],
            ..Default::default()
        }));
        let mut cache = FillCache::default();
        let mut at = |ms| -> Result<Pixel, String> {
            let image = cache.image(&shape, ms, 20)?.ok_or("Missing fill")?;
            pixel(&image, 10, 5)
        };
        for ms in [13, 40, 44, 52] {
            assert_eq!(at(ms)?, [0, 0, 0, 255], "at {ms} ms");
        }
        assert_eq!(at(53)?, [51, 0, 0, 255]);
        assert_eq!(at(212)?, [204, 0, 0, 255]);
        assert_eq!(at(213)?, [255, 0, 0, 255]);
        assert_eq!(at(240)?, at(213)?);
        Ok(())
    }

    #[test]
    fn nested_and_flattened_operands_sample_the_same_shader_coordinates() -> Result<(), String> {
        use e6_scene::appearance::Transform;

        let bounds = Aabb::from_min_size(Point::ZERO, Size::new(100., 40.));
        let mut shape = Element::new(ElementId::from_raw(1), ElementKind::Rect, bounds, 0);
        let pair = |operand: Operand| {
            let mut hidden = operand.clone();
            hidden.paint = false;
            Some(Box::new(Compound {
                operation: BooleanOp::Union,
                operands: [operand, hidden],
            }))
        };
        let mut leaf = Operand::from_element(&shape, bounds, "Leaf".into());
        leaf.transform = Transform {
            origin: Point::new(0.25, 0.20),
            x_axis: Point::new(0.50, 0.25),
            y_axis: Point::new(-0.25, 0.50),
        };
        leaf.appearance.layers.push(shader(
            "Aspect",
            "return vec3(0.5 + 0.1 * p.x, uv.y, 0.0);",
            Blend::Replace,
        ));
        let mut parent = Operand::from_element(&shape, bounds, "Parent".into());
        parent.transform = Transform {
            origin: Point::new(0.05, 0.05),
            x_axis: Point::new(0.60, 0.20),
            y_axis: Point::new(0.30, 0.60),
        };
        parent.appearance.compound = pair(leaf.clone());
        let mut cache = FillCache::default();
        let mut sample = |shape: &mut Element, operand| -> Result<ImageAsset, String> {
            shape.appearance = Some(Arc::new(Appearance {
                compound: pair(operand),
                ..Default::default()
            }));
            cache.image(shape, 0, 100)?.ok_or("Missing fill".into())
        };
        let nested = sample(&mut shape, parent)?;

        leaf.transform = Transform {
            origin: Point::new(0.26, 0.22),
            x_axis: Point::new(0.375, 0.25),
            y_axis: Point::new(0., 0.25),
        };
        let flat = sample(&mut shape, leaf)?;
        let pixel = 19 * 100 + 50;
        let read = |asset: &ImageAsset| asset.rgba.as_chunks::<4>().0[pixel];
        let expected = read(&flat);
        let actual = read(&nested);
        assert_eq!(actual[3], 255);
        assert_eq!(expected[3], 255);
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(&a, b)| a.abs_diff(b) <= 1),
            "{actual:?} differs from {expected:?}"
        );
        Ok(())
    }

    fn pixel(image: &ImageAsset, x: u32, y: u32) -> Result<Pixel, String> {
        image
            .rgba
            .as_chunks::<4>()
            .0
            .get((y * image.width + x) as usize)
            .copied()
            .ok_or_else(|| "Missing sample".into())
    }

    #[test]
    fn boolean_shapes_pick_and_paint_the_same_regions() -> Result<(), String> {
        let mut a = shape(1, 0., 20., 0xff000000);
        a.appearance = Some(Arc::new(Appearance {
            layers: vec![shader("Red", "return vec3(1.0, 0.0, 0.0);", Blend::Replace)],
            ..Default::default()
        }));
        let mut b = shape(2, 10., 20., 0xff000000);
        b.appearance = Some(Arc::new(Appearance {
            layers: vec![shader(
                "Blue",
                "return vec3(0.0, 0.0, 1.0);",
                Blend::Replace,
            )],
            ..Default::default()
        }));
        let mut result = shape(3, 0., 30., 0);
        let mut cache = FillCache::default();
        let (red, blue, hole) = ([255, 0, 0, 255], [0, 0, 255, 255], [0; 4]);
        for (operation, expected) in [
            (BooleanOp::Union, [red, blue, blue]),
            (BooleanOp::Intersect, [hole, blue, hole]),
            (BooleanOp::Subtract, [red, hole, hole]),
            (BooleanOp::Exclude, [red, hole, blue]),
        ] {
            result.appearance = Some(Arc::new(Appearance {
                compound: Some(Box::new(Compound {
                    operation,
                    operands: [
                        Operand::from_element(&a, result.bounds, "A".into()),
                        Operand::from_element(&b, result.bounds, "B".into()),
                    ],
                })),
                ..Default::default()
            }));
            let image = cache.image(&result, 1000, 30)?.ok_or("Missing fill")?;
            for (x, expected) in [5, 15, 25].into_iter().zip(expected) {
                assert_eq!(pixel(&image, x, 5)?, expected, "{operation:?} at {x}");
                assert_eq!(
                    topmost_at_zoom(std::slice::from_ref(&result), Point::new(x as f32, 5.), 1.)
                        .is_some(),
                    expected[3] != 0
                );
            }
        }
        Ok(())
    }

    #[test]
    fn compound_stack_reads_operand_paint_and_leaves_the_hole_clear() -> Result<(), String> {
        let a = shape(4, 0., 30., 0xffff0000);
        let b = shape(5, 10., 10., 0xff0000ff);
        let mut result = shape(6, 0., 30., 0);
        let mut tint = shader(
            "Green tint",
            "return vec4(0.0, input.r, input.b, input.a);",
            Blend::Replace,
        );
        tint.start_ms = 1013;
        result.appearance = Some(Arc::new(Appearance {
            contours: None,
            line_layers: vec![],
            halo: None,
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Subtract,
                operands: [
                    Operand::from_element(&a, result.bounds, "Paint".into()),
                    Operand::from_element(&b, result.bounds, "Cut".into()),
                ],
            })),
            layers: vec![
                tint,
                shader(
                    "Half alpha",
                    "return vec4(0.0, 0.0, 0.0, 0.5);",
                    Blend::Mask,
                ),
            ],
        }));
        let mut cache = FillCache::default();
        let first = cache
            .image(&result, 1012, 30)?
            .ok_or("Missing first fill")?;
        let after = cache
            .image(&result, 1013, 30)?
            .ok_or("Missing edited fill")?;
        assert_eq!(pixel(&first, 5, 5)?, [255, 0, 0, 128]);
        assert_eq!(pixel(&after, 5, 5)?, [0, 255, 0, 128]);
        assert_eq!(pixel(&after, 15, 5)?, [0; 4]);
        Ok(())
    }

    #[test]
    fn styled_operands_keep_their_paint_and_the_cut_has_an_outline() -> Result<(), String> {
        let mut a = shape(7, 0., 30., 0xff808080);
        a.diagram.fill_style = FillStyle::Shade;
        a.stroke_width = 1.;
        a.stroke_color = 0xff00ff00;
        let mut b = shape(8, 10., 10., 0);
        b.appearance = Some(Arc::new(Appearance {
            layers: vec![shader(
                "Stencil",
                "return vec3(sqrt(-1.0), 0.0, 0.0);",
                Blend::Replace,
            )],
            ..Default::default()
        }));
        let mut result = shape(9, 0., 30., 0);
        result.stroke_width = 0.5;
        result.stroke_color = 0xffff0000;
        result.appearance = Some(Arc::new(Appearance {
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Subtract,
                operands: [
                    Operand::from_element(&a, result.bounds, "Paint".into()),
                    Operand::from_element(&b, result.bounds, "Cut".into()),
                ],
            })),
            ..Default::default()
        }));
        let mut cache = FillCache::default();
        let image = cache
            .image(&result, 1000, 60)?
            .ok_or("Missing styled shape")?;
        assert_eq!(pixel(&image, 1, 10)?, [0, 255, 0, 255]);
        assert!(pixel(&image, 10, 4)?[0] < pixel(&image, 10, 15)?[0]);
        assert_eq!(pixel(&image, 19, 10)?, [255, 0, 0, 255]);
        assert_eq!(pixel(&image, 20, 10)?, [0; 4]);
        Ok(())
    }

    #[test]
    fn programs_only_run_inside_coverage_and_errors_leave_other_shapes_visible()
    -> Result<(), String> {
        let mut ellipse = shape(10, 0., 10., 0);
        ellipse.kind = ElementKind::Ellipse;
        ellipse.diagram.form = Form::Ellipse;
        ellipse.appearance = Some(Arc::new(Appearance {
            layers: vec![shader(
                "Hemisphere",
                "return vec3(sqrt(1.0 - p.x * p.x - p.y * p.y), 0.0, 0.0);",
                Blend::Replace,
            )],
            ..Default::default()
        }));
        let mut cache = FillCache::default();
        let image = cache.image(&ellipse, 0, 60)?.ok_or("Missing ellipse")?;
        assert_eq!(pixel(&image, 0, 0)?, [0; 4]);
        assert!(pixel(&image, 30, 30)?[0] > 240);
        let mut broken = shape(11, 12., 10., 0);
        broken.appearance = Some(Arc::new(Appearance {
            layers: vec![shader(
                "Broken",
                "return vec3(1.0 / time, 0.0, 0.0);",
                Blend::Replace,
            )],
            ..Default::default()
        }));
        let shapes = [broken, ellipse];
        let (display, errors) = cache.display(&shapes, 0, 60);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("Broken"));
        assert!(
            display
                .iter()
                .any(|e| e.id == shapes[1].id && e.image.is_some())
        );
        assert!(cache.layers(&shapes, 0, 60).is_err());
        Ok(())
    }

    #[test]
    fn nested_programs_run_only_where_the_final_geometry_survives() -> Result<(), String> {
        let mut a = shape(20, 0., 30., 0);
        a.appearance = Some(Arc::new(Appearance {
            layers: vec![shader(
                "Left hemisphere",
                "return vec3(1.0, sqrt(0.5 - uv.x), 0.0);",
                Blend::Replace,
            )],
            ..Default::default()
        }));
        let b = shape(21, 0., 30., 0);
        let mut inner = shape(22, 0., 30., 0);
        inner.appearance = Some(Arc::new(Appearance {
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Union,
                operands: [
                    Operand::from_element(&a, inner.bounds, "Paint".into()),
                    Operand::from_element(&b, inner.bounds, "Backdrop".into()),
                ],
            })),
            ..Default::default()
        }));
        let left_half = shape(23, 0., 15., 0);
        let mut result = shape(24, 0., 30., 0);
        let mut stencil = Operand::from_element(&left_half, result.bounds, "Left half".into());
        stencil.paint = false;
        result.appearance = Some(Arc::new(Appearance {
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Intersect,
                operands: [
                    Operand::from_element(&inner, result.bounds, "Inner union".into()),
                    stencil,
                ],
            })),
            ..Default::default()
        }));
        let mut cache = FillCache::default();
        let image = cache.image(&result, 0, 30)?.ok_or("Missing paint")?;
        assert_eq!(pixel(&image, 5, 5)?, [255, 143, 0, 255]);
        assert_eq!(pixel(&image, 20, 5)?, [0; 4]);
        let program = Arc::new(Shader::compile("return vec3(sqrt(0.5 - uv.x), 0.0, 1.0);")?);
        shader::ShaderCache::default().paint(&mut result, &program, 0, 2000, 30)?;
        let legacy = result.image.as_ref().ok_or("Missing timeline paint")?;
        assert_eq!(pixel(legacy, 5, 5)?, [143, 0, 255, 255]);
        assert_eq!(pixel(legacy, 20, 5)?, [0; 4]);
        Ok(())
    }

    #[test]
    fn narrow_shapes_keep_world_aspect_at_small_raster_resolutions() -> Result<(), String> {
        let mut narrow = shape(25, 0., 40., 0);
        narrow.bounds.max.y = 1.;
        narrow.appearance = Some(Arc::new(Appearance {
            layers: vec![shader(
                "Aspect",
                "return vec3(0.5 + p.x / 80.0, uv.y, 0.0);",
                Blend::Replace,
            )],
            ..Default::default()
        }));
        let image = FillCache::default()
            .image(&narrow, 0, 10)?
            .ok_or("Missing paint")?;
        assert_eq!((image.width, image.height), (10, 1));
        assert_eq!(pixel(&image, 0, 0)?, [13, 128, 0, 255]);
        Ok(())
    }

    #[test]
    fn identical_fills_on_different_shapes_share_raster_pixels() -> Result<(), String> {
        let appearance = Arc::new(Appearance {
            layers: vec![shader(
                "Solid",
                "return vec3(1.0, 0.0, 0.0);",
                Blend::Replace,
            )],
            ..Default::default()
        });
        let shapes = (0..24)
            .map(|i| {
                let mut element = shape(i as u64 + 30, 0., 10., 0);
                element.appearance = Some(appearance.clone());
                element
            })
            .collect::<Vec<_>>();
        let mut cache = FillCache::default();
        let layers = cache.layers(&shapes, 0, 384)?;
        let mut rasters = layers.iter().filter_map(|element| element.image.as_ref());
        assert_eq!(rasters.clone().count(), shapes.len());
        let first = rasters.next().ok_or("Missing cached paint")?;
        assert!(rasters.all(|raster| Arc::ptr_eq(&first.rgba, &raster.rgba)));
        assert_eq!(cache.images.len(), 1);
        Ok(())
    }
}
