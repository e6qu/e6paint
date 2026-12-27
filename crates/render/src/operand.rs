//! Layered combinations sample local paint directly, without linking the SVG parser and
//! export worker into the interactive web client.
use ab_glyph_rasterizer::{Point as Pixel, Rasterizer, point};
use e6_scene::{Element, ElementKind, Point, TextAlign, appearance::Stamp};

struct Canvas {
    raster: Rasterizer,
    pixels: Vec<[u8; 4]>,
    origin: Point,
    scale: Point,
}

impl Canvas {
    fn project(&self, x: f32, y: f32) -> Pixel {
        let (w, h) = self.raster.dimensions();
        point(
            ((x - self.origin.x) * self.scale.x).clamp(0., w as f32),
            ((y - self.origin.y) * self.scale.y).clamp(0., h as f32),
        )
    }
    fn paint(&mut self, color: u32) {
        let [a, r, g, b] = color.to_be_bytes();
        self.raster.for_each_pixel(|i, coverage| {
            let alpha = coverage.min(1.) * f32::from(a) / 255.;
            if alpha <= 0. {
                return;
            }
            let dst = &mut self.pixels[i];
            let bottom = f32::from(dst[3]) / 255. * (1. - alpha);
            for (c, v) in dst.iter_mut().zip([r, g, b]) {
                *c = ((f32::from(*c) * bottom + f32::from(v) * alpha) / (alpha + bottom)).round()
                    as u8;
            }
            dst[3] = ((alpha + bottom) * 255.).round() as u8;
        });
        self.raster.clear();
    }
    fn polygon(&mut self, points: &[Point]) {
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            self.raster
                .draw_line(self.project(a.x, a.y), self.project(b.x, b.y));
        }
    }
    fn stroke(&mut self, path: &[Point], width: f32) {
        for pair in path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let d = dx.hypot(dy);
            if d == 0. {
                continue;
            }
            let (x, y) = (dy * width * 0.5 / d, -dx * width * 0.5 / d);
            self.polygon(&[
                Point::new(a.x + x, a.y + y),
                Point::new(b.x + x, b.y + y),
                Point::new(b.x - x, b.y - y),
                Point::new(a.x - x, a.y - y),
            ]);
        }
    }
}

struct Glyph<'a> {
    rings: &'a mut Vec<Vec<Point>>,
    ring: Vec<Point>,
    base: Point,
    scale: f32,
}

impl Glyph<'_> {
    fn at(&self, x: f32, y: f32) -> Point {
        Point::new(self.base.x + x * self.scale, self.base.y - y * self.scale)
    }
}
impl ttf_parser::OutlineBuilder for Glyph<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.line_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.ring.push(self.at(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let q = self.at(x1, y1);
        let b = self.at(x, y);
        if let Some(&a) = self.ring.last() {
            // Elevate the quadratic to a cubic without changing its locus.
            let handle = |p: Point| Point::new((p.x + 2. * q.x) / 3., (p.y + 2. * q.y) / 3.);
            e6_scene::diagram::cubic(&mut self.ring, a, handle(a), handle(b), b, 8);
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (p, q, b) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        if let Some(&a) = self.ring.last() {
            e6_scene::diagram::cubic(&mut self.ring, a, p, q, b, 16);
        }
    }
    fn close(&mut self) {
        if self.ring.len() >= 3 {
            self.rings.push(std::mem::take(&mut self.ring));
        }
        self.ring.clear();
    }
}

/// Return actual glyph ink, excluding advance width and line spacing.
pub fn emoji_paths(font: &[u8], symbol: char) -> Result<Vec<Vec<Point>>, String> {
    let face = ttf_parser::Face::parse(font, 0).map_err(|e| e.to_string())?;
    let id = face
        .glyph_index(symbol)
        .ok_or_else(|| format!("Unsupported emoji {symbol}"))?;
    let mut rings = Vec::new();
    let mut glyph = Glyph {
        rings: &mut rings,
        ring: Vec::new(),
        base: Point::ZERO,
        scale: 1.,
    };
    face.outline_glyph(id, &mut glyph)
        .ok_or("Missing emoji outline")?;
    Ok(rings)
}

/// Trace the bundled font in the label's own coordinates. Merge consumes
/// these outlines directly, before any optional layered paint is sampled.
pub fn label_paths(e: &Element) -> Result<Vec<Vec<Point>>, String> {
    if e.text.is_empty() || e.label_ink() >> 24 == 0 {
        return Ok(Vec::new());
    }
    let layout = crate::label::layout(e)?;
    let c = e.label_center();
    // Library stamps are independent of platform emoji font coverage.
    let symbol: &[(f32, f32)] = match e.text.as_str() {
        "★" => &[
            (0., -1.),
            (0.28, -0.34),
            (1., -0.31),
            (0.45, 0.16),
            (0.62, 0.87),
            (0., 0.48),
            (-0.62, 0.87),
            (-0.45, 0.16),
            (-1., -0.31),
            (-0.28, -0.34),
        ],
        "♥" => &[
            (0., -0.48),
            (0.3, -0.81),
            (0.7, -0.81),
            (0.97, -0.53),
            (0.97, -0.12),
            (0.77, 0.23),
            (0., 0.94),
            (-0.77, 0.23),
            (-0.97, -0.12),
            (-0.97, -0.53),
            (-0.7, -0.81),
            (-0.3, -0.81),
        ],
        "✓" => &[
            (-1., 0.02),
            (-0.79, -0.2),
            (-0.29, 0.28),
            (0.83, -0.84),
            (1., -0.65),
            (-0.28, 0.83),
        ],
        _ => &[],
    };
    if !symbol.is_empty() {
        let radius = layout.size * 0.46;
        return Ok(vec![
            symbol
                .iter()
                .map(|(x, y)| Point::new(c.x + x * radius, c.y + y * radius))
                .collect(),
        ]);
    }
    let mut rings = Vec::new();
    let face = crate::label::face(e.diagram.typography.family)?;
    let scale = layout.size / f32::from(face.units_per_em());
    let advance = |g| f32::from(face.glyph_hor_advance(g).unwrap_or(face.units_per_em())) * scale;
    let rows = layout.text.lines().count();
    for (row, line) in layout.text.lines().enumerate() {
        let ids = line
            .chars()
            .map(|ch| {
                face.glyph_index(ch)
                    .ok_or_else(|| format!("Missing merge glyph {ch}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let width = ids.iter().copied().map(advance).sum::<f32>();
        let mut x = match layout.align {
            TextAlign::Center => c.x - width * 0.5,
            TextAlign::Right => c.x + layout.width * 0.5 - width,
            _ => c.x - layout.width * 0.5,
        };
        let y = if e.kind == ElementKind::Text {
            e.bounds.min.y + layout.size * (1. + row as f32 * crate::label::LEADING)
        } else {
            c.y + layout.size
                * (0.35 + (row as f32 - (rows as f32 - 1.) * 0.5) * crate::label::LEADING)
        };
        for g in ids {
            let mut glyph = Glyph {
                rings: &mut rings,
                ring: Vec::new(),
                base: Point::new(x, y),
                scale,
            };
            face.outline_glyph(g, &mut glyph);
            x += advance(g);
        }
    }
    Ok(rings)
}

fn draw(canvas: &mut Canvas, e: &Element) -> Result<(), String> {
    let fill = |points: &[Point], color| {
        canvas.polygon(points);
        canvas.paint(color);
    };
    match e.kind {
        ElementKind::Sticky => crate::sticky::paint(e, true, fill),
        ElementKind::Comment => {
            canvas.polygon(&e.diagram.form.polygon(e.bounds));
            canvas.paint(e.color);
        }
        ElementKind::Sector => {
            canvas.polygon(&e.points);
            canvas.paint(e.color);
        }
        ElementKind::Stroke | ElementKind::Connector => {
            let points = e.path();
            canvas.stroke(&points, e.stroke_width);
            canvas.paint(e.stroke_color);
            for (tip, points) in crate::markers(e, &points) {
                if tip == e6_scene::Tip::Open {
                    canvas.stroke(&points, e.stroke_width);
                } else {
                    canvas.polygon(&points);
                }
                canvas.paint(e.stroke_color);
            }
        }
        ElementKind::Image => {
            let image = e.image.as_ref().ok_or("Missing image in merge")?;
            let (w, h) = canvas.raster.dimensions();
            for (i, pixel) in canvas.pixels.iter_mut().enumerate() {
                let x = (i % w) * image.width as usize / w;
                let y = (i / w) * image.height as usize / h;
                *pixel = *image
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .get(y * image.width as usize + x)
                    .ok_or("Invalid image in merge")?;
            }
        }
        ElementKind::Text => {}
        _ => return Err("Use vector operands for ordinary shapes".into()),
    }
    if !e.text.is_empty() {
        for ring in label_paths(e)? {
            canvas.polygon(&ring);
        }
        canvas.paint(e.label_ink());
    }
    Ok(())
}

/// Rotation and reflection stay on the operand, so sample its local paint.
pub fn sample_operand(element: &Element, edge: u16) -> Result<Stamp, String> {
    let size = element.bounds.size();
    if !size.is_positive() || !(1..=192).contains(&edge) {
        return Err("Invalid merge sample dimensions".into());
    }
    let scale = f32::from(edge) / size.width.max(size.height);
    let width = (size.width * scale).ceil().clamp(1., 192.) as u16;
    let height = (size.height * scale).ceil().clamp(1., 192.) as u16;
    let mut canvas = Canvas {
        raster: Rasterizer::new(width.into(), height.into()),
        pixels: vec![[0; 4]; usize::from(width * height)],
        origin: element.bounds.min,
        scale: Point::new(
            f32::from(width) / size.width,
            f32::from(height) / size.height,
        ),
    };
    draw(&mut canvas, element)?;
    let mut runs: Vec<(u16, u32)> = Vec::new();
    for (i, pixel) in canvas.pixels.into_iter().enumerate() {
        let value = u32::from_be_bytes(pixel);
        if let Some(last) = runs.last_mut()
            && last.1 == value
        {
            last.0 += 1;
        } else {
            runs.push((i as u16 + 1, value));
        }
    }
    let stamp = Stamp {
        width,
        height,
        runs,
    };
    stamp.check()?;
    Ok(stamp)
}
