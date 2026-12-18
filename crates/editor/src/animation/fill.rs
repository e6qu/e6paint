//! Sample saved fill programs on the normal edit and presentation paths.
use super::{Shader, shader};
use e6_scene::{
    Element, ElementId, ElementKind, Form, ImageAsset, Point, Size,
    appearance::{Appearance, Blend, BooleanOp, Coverage, Operand},
};
use std::{borrow::Cow, sync::Arc};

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
    color: u32,
    seed: Option<ImageAsset>,
    ms: u32,
    edge: u32,
}

#[derive(Clone, Default)]
pub struct FillCache {
    images: Vec<(Key, ImageAsset)>,
    programs: shader::FillPrograms,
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
            color: element.color,
            seed: element.image.clone(),
            ms: appearance.sample_time(ms),
            edge: edge.clamp(1, 384),
        };
        if let Some((_, image)) = self.images.iter().find(|(k, _)| *k == key) {
            return Ok(Some(image.clone()));
        }
        appearance.check()?;
        let density = key.edge as f32 / key.size.width.max(key.size.height);
        let mut sampler = Sampler {
            ms: key.ms,
            density,
            programs: &mut self.programs,
        };
        let painted = sampler
            .raster(key.form, key.size, key.color, appearance, key.seed.as_ref())
            .map_err(|why| format!("Paint on {} · {why}", element.reference()))?;
        let image = ImageAsset {
            width: painted.width as u32,
            height: painted.height as u32,
            rgba: Arc::new(painted.pixels.into_iter().flatten().collect()),
            encoded: Arc::default(),
        };
        self.images.retain(|(previous, _)| previous.id != key.id);
        if self.images.len() >= 16 {
            self.images.remove(0);
        }
        self.images.push((key, image.clone()));
        Ok(Some(image))
    }

    /// Expand only display copies. The original element still owns its label,
    /// outline, transform and selection. Its fill is supplied by the paint pass.
    pub fn layers<'a>(
        &mut self,
        elements: &'a [Element],
        ms: u32,
        edge: u32,
    ) -> Result<Cow<'a, [Element]>, String> {
        let sampled = |element: &Element| {
            !element.hidden
                && element
                    .appearance
                    .as_deref()
                    .is_some_and(|appearance| appearance.needs_sampling(ms))
        };
        if !elements.iter().any(sampled) {
            return Ok(Cow::Borrowed(elements));
        }
        let mut output = Vec::with_capacity(elements.len());
        for element in elements {
            if !sampled(element) {
                output.push(element.clone());
                continue;
            }
            let mut shape = element.clone();
            let image = self
                .image(element, ms, edge)?
                .ok_or("Missing sampled fill")?;
            let mut fill = Element::new(shape.id, ElementKind::Image, shape.bounds, shape.color);
            fill.image = Some(image);
            fill.rotation = shape.rotation;
            output.push(fill);
            shape.diagram.label_color = Some(element.label_ink());
            shape.color = 0;
            if shape.kind == ElementKind::Image {
                shape.kind = shape.diagram.form.kind();
                shape.image = None;
                shape.stroke_width = 0.;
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
        Ok(Cow::Owned(output))
    }
}

type Pixel = [u8; 4];

struct Raster {
    width: usize,
    height: usize,
    pixels: Vec<Pixel>,
    coverage: Coverage,
}

impl Raster {
    fn sample(&self, p: Point) -> (bool, Pixel) {
        if !self.coverage.contains(p) {
            return (false, [0; 4]);
        }
        let x = ((p.x * self.width as f32) as usize).min(self.width - 1);
        let y = ((p.y * self.height as f32) as usize).min(self.height - 1);
        (true, self.pixels[y * self.width + x])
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
        form: Form,
        size: Size,
        color: u32,
        appearance: &Appearance,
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
        let mut pixels = vec![rgba(color); width * height];
        if let Some(seed) = seed {
            for (i, pixel) in pixels.iter_mut().enumerate() {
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
        } else if let Some(compound) = &appearance.compound {
            let mut paint = |operand: &Operand| {
                self.raster(
                    operand.form,
                    operand.transform.size(size),
                    operand.color,
                    &operand.appearance,
                    None,
                )
            };
            let [a, b] = &compound.operands;
            let (left, right) = (paint(a)?, paint(b)?);
            for (i, pixel) in pixels.iter_mut().enumerate() {
                let p = point(i);
                let (on_a, first) = left.sample(a.transform.local(p));
                let (on_b, second) = right.sample(b.transform.local(p));
                let first = if a.paint { first } else { [0; 4] };
                let second = if b.paint { second } else { [0; 4] };
                *pixel = if compound.operation.contains(on_a, on_b) {
                    let under = if compound.operation == BooleanOp::Subtract {
                        first
                    } else {
                        compose(first, second, 1., Blend::Over)
                    };
                    compose(under, rgba(color), 1., Blend::Over)
                } else {
                    [0; 4]
                };
            }
        }
        for layer in appearance
            .layers
            .iter()
            .filter(|layer| layer.enabled && layer.start_ms <= self.ms)
        {
            let image = self
                .programs
                .sample(
                    layer,
                    self.ms,
                    [width, height],
                    color,
                    pixels.as_flattened(),
                )
                .map_err(|why| format!("{} · {why}", layer.name))?;
            for (pixel, shade) in pixels.iter_mut().zip(image.rgba.as_chunks::<4>().0) {
                *pixel = compose(*pixel, *shade, layer.opacity, layer.blend);
            }
        }
        let coverage = appearance.coverage(form, size);
        for (i, pixel) in pixels.iter_mut().enumerate() {
            if !coverage.contains(point(i)) {
                *pixel = [0; 4];
            }
        }
        Ok(Raster {
            width,
            height,
            pixels,
            coverage,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gesture::topmost_at_zoom;
    use e6_scene::{
        Aabb,
        appearance::{Compound, ShaderLayer},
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
}
