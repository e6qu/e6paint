//! Sample saved fill programs on the normal edit and presentation paths.
use super::{Shader, shader};
use e6_scene::{
    Element, ElementId, ElementKind, FillStyle, Form, ImageAsset, Point, Size,
    appearance::{Appearance, Blend, Coverage, Operand, Outline},
    paint::{self, Axis},
};
use std::{borrow::Cow, sync::Arc};

mod outline;

pub fn check_fill(appearance: &Appearance) -> Result<(), String> {
    appearance.check()?;
    check_programs(appearance)
}

fn check_programs(appearance: &Appearance) -> Result<(), String> {
    for layer in &appearance.layers {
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
    id: ElementId,
    appearance: Arc<Appearance>,
    form: Form,
    size: Size,
    brush: SurfacePaint,
    seed: Option<ImageAsset>,
    ms: u32,
    edge: u32,
}

#[derive(Clone, Default)]
pub struct FillCache {
    images: Vec<(Key, Result<ImageAsset, String>)>,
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
        let label = e6_scene::diagram::shape_label_ink(operand.color);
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
        let Some(appearance) = &element.appearance else {
            return Ok(None);
        };
        if !Appearance::accepts(element)
            && !(element.kind == ElementKind::Image
                && element.bounds.size().is_positive()
                && element.image.is_some())
        {
            return Err(format!("{} cannot use a shader fill", element.reference()));
        }
        let key = Key {
            id: element.id,
            appearance: appearance.clone(),
            form: element.diagram.form,
            size: element.bounds.size(),
            brush: SurfacePaint {
                color: element.color,
                label: element.label_ink(),
                style: element.diagram.fill_style,
                outline: Outline {
                    color: element.stroke_color,
                    width: if appearance.compound.is_some() {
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
        if let Some((_, image)) = self.images.iter().find(|(k, _)| *k == key) {
            return image.clone().map(Some);
        }
        appearance.check()?;
        let density = key.edge as f32 / key.size.width.max(key.size.height);
        let mut sampler = Sampler {
            ms: key.ms,
            density,
            programs: &mut self.programs,
        };
        let coverage = appearance.coverage(key.form, key.size);
        let image = sampler
            .raster(
                key.size,
                key.brush,
                appearance,
                &coverage,
                key.seed.as_ref(),
            )
            .map(|painted| ImageAsset {
                width: painted.width as u32,
                height: painted.height as u32,
                rgba: Arc::new(painted.pixels.into_iter().flatten().collect()),
                encoded: Arc::default(),
            })
            .map_err(|why| format!("Paint on {} · {why}", element.reference()));
        self.images
            .retain(|(previous, _)| previous.ms == key.ms || previous.id != key.id);
        if self.images.len() >= 16 {
            drop(self.images.remove(0));
        }
        self.images.push((key, image.clone()));
        image.map(Some)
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
        let sampled = |element: &Element| {
            !element.hidden
                && element
                    .appearance
                    .as_deref()
                    .is_some_and(|appearance| appearance.needs_sampling(ms))
                && visible(element)
        };
        if !elements.iter().any(sampled) {
            return (Cow::Borrowed(elements), Vec::new());
        }
        let mut output = Vec::with_capacity(elements.len());
        let mut errors = Vec::new();
        for element in elements {
            if !sampled(element) {
                output.push(element.clone());
                continue;
            }
            let mut shape = element.clone();
            match self.image(element, ms, edge) {
                Ok(Some(image)) => {
                    let mut fill =
                        Element::new(shape.id, ElementKind::Image, shape.bounds, shape.color);
                    fill.image = Some(image);
                    fill.rotation = shape.rotation;
                    output.push(fill);
                }
                Ok(None) => errors.push(format!("Missing sampled fill on {}", element.reference())),
                Err(error) => errors.push(error),
            }
            shape.diagram.label_color = Some(element.label_ink());
            shape.color = 0;
            if shape.kind == ElementKind::Image {
                shape.kind = shape.diagram.form.kind();
                shape.image = None;
            }
            if shape
                .appearance
                .as_deref()
                .is_some_and(|a| a.compound.is_some())
            {
                shape.stroke_width = 0.;
            }
            output.push(shape);
        }
        (Cow::Owned(output), errors)
    }
}

type Pixel = [u8; 4];

struct Raster {
    width: usize,
    height: usize,
    pixels: Vec<Pixel>,
    mask: Vec<bool>,
}

impl Raster {
    fn sample(&self, p: Point) -> Pixel {
        let x = ((p.x * self.width as f32) as usize).min(self.width - 1);
        let y = ((p.y * self.height as f32) as usize).min(self.height - 1);
        let i = y * self.width + x;
        if self.mask[i] {
            return self.pixels[i];
        }
        // A parent can hit the true edge between two child texels. Sample
        // nearby covered texels so resampling doesn't carve gaps at the edge.
        let u = p.x * self.width as f32 - 0.5;
        let v = p.y * self.height as f32 - 0.5;
        (y.saturating_sub(1)..=(y + 1).min(self.height - 1))
            .flat_map(|j| (x.saturating_sub(1)..=(x + 1).min(self.width - 1)).map(move |k| (k, j)))
            .filter(|&(k, j)| self.mask[j * self.width + k])
            .min_by(|&(a, b), &(c, d)| {
                let dist = |x: usize, y: usize| (u - x as f32).powi(2) + (v - y as f32).powi(2);
                dist(a, b).total_cmp(&dist(c, d))
            })
            .map_or([0; 4], |(k, j)| self.pixels[j * self.width + k])
    }
}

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

struct Sampler<'a> {
    ms: u32,
    density: f32,
    programs: &'a mut shader::FillPrograms,
}

impl Sampler<'_> {
    fn raster(
        &mut self,
        size: Size,
        brush: SurfacePaint,
        appearance: &Appearance,
        coverage: &Coverage,
        seed: Option<&ImageAsset>,
    ) -> Result<Raster, String> {
        let dimension = |n: f32| ((n * self.density).round() as usize).clamp(1, 384);
        let (width, height) = (dimension(size.width), dimension(size.height));
        let point = |i: usize| {
            Point::new(
                (i % width) as f32 / width as f32 + 0.5 / width as f32,
                (i / width) as f32 / height as f32 + 0.5 / height as f32,
            )
        };
        let mask: Vec<bool> = (0..width * height)
            .map(|i| coverage.contains(point(i)))
            .collect();
        let mut pixels = vec![[0; 4]; mask.len()];
        if !mask.contains(&true) {
            return Ok(Raster {
                width,
                height,
                pixels,
                mask,
            });
        }
        let base = brush.colors(size);
        let mut covered = pixels.iter_mut().enumerate().filter(|(i, _)| mask[*i]);
        if let Some(seed) = seed {
            for (i, pixel) in covered {
                let p = point(i);
                let x = (p.x * seed.width as f32) as usize;
                let y = (p.y * seed.height as f32) as usize;
                *pixel = *seed
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .get(y * seed.width as usize + x)
                    .ok_or("The animated image has invalid fill pixels")?;
            }
        } else if let (Some(compound), Coverage::Boolean(_, children)) =
            (&appearance.compound, coverage)
        {
            let paint = |index: usize, sampler: &mut Self| {
                let operand = &compound.operands[index];
                let (transform, coverage) = &children[index];
                if !compound.paints(index) {
                    return Ok(None);
                }
                let size = transform.size(size);
                sampler
                    .raster(
                        size,
                        SurfacePaint::operand(operand, size),
                        &operand.appearance,
                        coverage,
                        None,
                    )
                    .map(Some)
            };
            let (left, right) = (paint(0, self)?, paint(1, self)?);
            let ink = |p: Point, index: usize, raster: &Option<Raster>| {
                let (transform, coverage) = &children[index];
                let local = transform.local(p);
                raster
                    .as_ref()
                    .filter(|_| coverage.contains(local))
                    .map_or([0; 4], |raster| raster.sample(local))
            };
            for (i, pixel) in covered {
                let p = point(i);
                let under = compose(ink(p, 0, &left), ink(p, 1, &right), 1., Blend::Over);
                *pixel = compose(under, base(p), 1., Blend::Over);
            }
        } else {
            for (i, pixel) in &mut covered {
                *pixel = base(point(i));
            }
        }

        for layer in appearance
            .layers
            .iter()
            .filter(|layer| layer.enabled && layer.opacity > 0. && layer.start_ms <= self.ms)
        {
            let image = self
                .programs
                .sample(
                    layer,
                    self.ms,
                    [width, height],
                    brush.color,
                    pixels.as_flattened(),
                    &mask,
                )
                .map_err(|why| format!("{} · {why}", layer.name))?;
            for ((pixel, shade), &inside) in pixels
                .iter_mut()
                .zip(image.rgba.as_chunks::<4>().0)
                .zip(&mask)
            {
                if inside {
                    *pixel = compose(*pixel, *shade, layer.opacity, layer.blend);
                }
            }
        }
        if brush.outline.width > 0. && brush.outline.color >> 24 > 0 {
            let border = outline::opacity(
                &mask,
                [width, height],
                brush.outline.width * self.density,
                brush.outline.pattern,
            );
            for (pixel, opacity) in pixels.iter_mut().zip(border) {
                *pixel = compose(*pixel, rgba(brush.outline.color), opacity, Blend::Over);
            }
        }
        Ok(Raster {
            width,
            height,
            pixels,
            mask,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gesture::topmost_at_zoom;
    use e6_scene::{
        Aabb,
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
}
