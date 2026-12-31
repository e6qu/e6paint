//! A bounded scalar fragment language shared by native, web and exports.
//! Compile expressions once into a straight-line register program. Evaluate
//! across a strip of pixels per instruction to amortize interpreter dispatch.
mod fluid;
pub(crate) mod program;

use e6_scene::{
    Element, ElementId, ElementKind, Form, ImageAsset, Point, Size,
    appearance::{Appearance, shader_sample_elapsed},
};
use std::sync::Arc;

pub const STANDARD_LIBRARY: &str = include_str!("shader/library.wgsl");
const LIMIT: usize = 96;
const LANES: usize = 64;
type Reg = usize;
type Row = [f32; LANES];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Constant(f32),
    Input(Input),
    Unary(Unary, Reg),
    Binary(Binary, Reg, Reg),
    Fluid(usize, Reg, Reg),
    Ternary(Ternary, Reg, Reg, Reg),
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Input {
    U,
    V,
    X,
    Y,
    Time,
    Progress,
    Color(usize),
    Previous(usize),
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Unary {
    Neg,
    Sin,
    Cos,
    Abs,
    Sqrt,
    Floor,
    Fract,
    Exp,
    Log,
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Binary {
    Add,
    Sub,
    Mul,
    Div,
    Min,
    Max,
    Pow,
    Atan,
    Length,
    Step,
    Mod,
    Noise,
    Fbm,
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ternary {
    Mix,
    Clamp,
    Smooth,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShaderSkill {
    Color,
    Sunset,
    Glow,
    Window,
    Wave,
    Clouds,
}

/// Only the source and element references are persisted.
#[derive(Debug, Clone, PartialEq)]
pub struct Shader {
    pub(super) source: String,
    code: Vec<Op>,
    channels: [Reg; 4],
    program: Option<program::Program>,
}

#[derive(Default)]
struct Compiler {
    code: Vec<Op>,
    locals: std::collections::BTreeMap<String, Reg>,
}

impl Compiler {
    fn emit(&mut self, op: Op) -> Result<Reg, String> {
        if let Some(i) = self.code.iter().position(|k| *k == op) {
            return Ok(i);
        }
        if self.code.len() >= LIMIT {
            return Err(format!("Shader exceeds {LIMIT} operations"));
        }
        self.code.push(op);
        Ok(self.code.len() - 1)
    }
    fn value(&mut self, name: &str) -> Result<Reg, String> {
        if let Some(&v) = self.locals.get(name) {
            return Ok(v);
        }
        if let Some(op) = builtin(name) {
            return self.emit(op);
        }
        Err(format!("Unknown shader value {name}"))
    }
}

fn builtin(name: &str) -> Option<Op> {
    Some(Op::Input(match name {
        "uv.x" => Input::U,
        "uv.y" => Input::V,
        "p.x" => Input::X,
        "p.y" => Input::Y,
        "time" => Input::Time,
        "progress" => Input::Progress,
        "base.r" => Input::Color(0),
        "base.g" => Input::Color(1),
        "base.b" => Input::Color(2),
        "base.a" => Input::Color(3),
        "input.r" => Input::Previous(0),
        "input.g" => Input::Previous(1),
        "input.b" => Input::Previous(2),
        "input.a" => Input::Previous(3),
        "pi" => return Some(Op::Constant(std::f32::consts::PI)),
        _ => return None,
    }))
}

struct Expr<'a, 'b> {
    rest: &'a str,
    compiler: &'b mut Compiler,
}
impl<'a> Expr<'a, '_> {
    fn take(&mut self, s: &str) -> bool {
        if let Some(t) = self.rest.trim_start().strip_prefix(s) {
            self.rest = t.trim_start();
            true
        } else {
            false
        }
    }
    fn require(&mut self, s: &str) -> Result<(), String> {
        if self.take(s) {
            Ok(())
        } else {
            Err(format!("Expected {s} in shader"))
        }
    }
    fn word(&mut self) -> Result<&'a str, String> {
        let s = self.rest.trim_start();
        let n = s
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
            .count();
        if n == 0 {
            return Err("Expected a shader number or name".into());
        }
        self.rest = s[n..].trim_start();
        Ok(&s[..n])
    }
    fn arguments(&mut self, depth: u8) -> Result<Vec<Reg>, String> {
        self.require("(")?;
        let mut args = vec![];
        loop {
            if args.len() == 4 {
                return Err("Too many shader arguments".into());
            }
            args.push(self.expr(0, depth + 1)?);
            if !self.take(",") {
                break;
            }
        }
        self.require(")")?;
        Ok(args)
    }
    fn expr(&mut self, minimum: u8, depth: u8) -> Result<Reg, String> {
        if depth > 20 {
            return Err("Shader expression nesting exceeds 20".into());
        }
        let mut left = if self.take("-") {
            let a = self.expr(3, depth + 1)?;
            self.compiler.emit(Op::Unary(Unary::Neg, a))?
        } else if self.take("(") {
            let a = self.expr(0, depth + 1)?;
            self.require(")")?;
            a
        } else {
            let name = self.word()?;
            if self.rest.starts_with('(') {
                let args = self.arguments(depth)?;
                let op = match *args.as_slice() {
                    [a] => Op::Unary(
                        match name {
                            "sin" => Unary::Sin,
                            "cos" => Unary::Cos,
                            "abs" => Unary::Abs,
                            "sqrt" => Unary::Sqrt,
                            "floor" => Unary::Floor,
                            "fract" => Unary::Fract,
                            "exp" => Unary::Exp,
                            "log" => Unary::Log,
                            _ => return Err(format!("Unknown single-argument function {name}")),
                        },
                        a,
                    ),
                    [a, b] if name == "flowX" => Op::Fluid(0, a, b),
                    [a, b] if name == "flowY" => Op::Fluid(1, a, b),
                    [a, b] if name == "dyeA" => Op::Fluid(2, a, b),
                    [a, b] if name == "dyeB" => Op::Fluid(3, a, b),
                    [a, b] => Op::Binary(
                        match name {
                            "min" => Binary::Min,
                            "max" => Binary::Max,
                            "pow" => Binary::Pow,
                            "atan" => Binary::Atan,
                            "length" => Binary::Length,
                            "step" => Binary::Step,
                            "mod" => Binary::Mod,
                            "noise" => Binary::Noise,
                            "fbm" => Binary::Fbm,
                            _ => return Err(format!("Unknown two-argument function {name}")),
                        },
                        a,
                        b,
                    ),
                    [a, b, c] => Op::Ternary(
                        match name {
                            "clamp" => Ternary::Clamp,
                            "mix" => Ternary::Mix,
                            "smoothstep" => Ternary::Smooth,
                            _ => return Err(format!("Unknown three-argument function {name}")),
                        },
                        a,
                        b,
                        c,
                    ),
                    _ => return Err(format!("Check argument count for {name}")),
                };
                self.compiler.emit(op)?
            } else if let Ok(n) = name.parse::<f32>() {
                if !n.is_finite() {
                    return Err("Use finite shader numbers".into());
                }
                self.compiler.emit(Op::Constant(n))?
            } else {
                self.compiler.value(name)?
            }
        };
        loop {
            let (prec, op) = match self.rest.as_bytes().first() {
                Some(b'+') => (1, Binary::Add),
                Some(b'-') => (1, Binary::Sub),
                Some(b'*') => (2, Binary::Mul),
                Some(b'/') => (2, Binary::Div),
                _ => break,
            };
            if prec < minimum {
                break;
            }
            self.rest = &self.rest[1..];
            let right = self.expr(prec + 1, depth + 1)?;
            left = self.compiler.emit(Op::Binary(op, left, right))?;
        }
        Ok(left)
    }
}

impl Shader {
    pub fn body(&self) -> &str {
        &self.source
    }
    pub fn gpu_source(&self) -> Option<&str> {
        self.program.as_ref().map(|p| p.wgsl.as_str())
    }
    pub fn compile(source: &str) -> Result<Self, String> {
        if source.len() > 4096 || !source.is_ascii() {
            return Err("Use at most 4096 ASCII bytes in a shader".into());
        }
        if source.contains('{') {
            return Ok(Self {
                source: source.to_owned(),
                program: Some(program::Program::compile(source)?),
                channels: [0; 4],
                code: vec![],
            });
        }
        let mut compiler = Compiler::default();
        let normalized = source.replace(['\n', '\r', '\t'], " ");
        let mut expr = Expr {
            rest: normalized.trim(),
            compiler: &mut compiler,
        };
        while expr.rest.starts_with("float ") {
            expr.require("float ")?;
            let name = expr.word()?;
            if name.contains('.')
                || !name.starts_with(|c: char| c.is_ascii_alphabetic())
                || name.parse::<f32>().is_ok()
                || builtin(name).is_some()
                || expr.compiler.locals.contains_key(name)
                || matches!(name, "float" | "return" | "end")
            {
                return Err(format!(
                    "Choose a new shader variable name instead of {name}"
                ));
            }
            expr.require("=")?;
            let value = expr.expr(0, 0)?;
            expr.require(";")?;
            expr.compiler.locals.insert(name.to_owned(), value);
        }
        expr.require("return ")?;
        let kind = expr.word()?;
        let args = expr.arguments(0)?;
        let channels = match (kind, args.as_slice()) {
            ("vec3", &[r, g, b]) => [r, g, b, expr.compiler.emit(Op::Constant(1.))?],
            ("vec4", &[r, g, b, a]) => [r, g, b, a],
            _ => {
                return Err(
                    "Return vec3(red, green, blue) or vec4(red, green, blue, alpha)".into(),
                );
            }
        };
        expr.require(";")?;
        if !expr.rest.is_empty() {
            return Err("Unexpected shader code after return".into());
        }
        let samples: usize = compiler
            .code
            .iter()
            .map(|op| match op {
                Op::Binary(Binary::Fbm, ..) => 4,
                Op::Binary(Binary::Noise, ..) | Op::Fluid(..) => 1,
                _ => 0,
            })
            .sum();
        if samples > 16 {
            return Err("Use at most 16 field samples per pixel. Each fbm uses four.".into());
        }
        Ok(Self {
            source: source.into(),
            code: compiler.code,
            program: None,
            channels,
        })
    }

    pub(crate) fn swatch(body: &str, color: u32) -> Result<ImageAsset, String> {
        Sample {
            program: Arc::new(Self::compile(body)?),
            elapsed: 2600,
            duration: 10000,
            width: 96,
            height: 80,
            size: Size::new(96., 80.),
            clip: None,
            form: Form::Rectangle,
            color,
        }
        .image(&mut fluid::Tank::default(), None)
    }

    pub fn accepts(e: &Element) -> bool {
        e.text.is_empty() && Appearance::accepts(e)
    }

    /// Trace dependencies through compiled registers. Unused locals never
    /// contribute to a channel, even if they contain the requested operation.
    fn depends(&self, matches: impl Fn(Op) -> bool) -> [bool; LIMIT] {
        let mut found = [false; LIMIT];
        for (reg, &op) in self.code.iter().enumerate() {
            found[reg] = matches(op)
                || match op {
                    Op::Unary(_, a) => found[a],
                    Op::Binary(_, a, b) | Op::Fluid(_, a, b) => found[a] || found[b],
                    Op::Ternary(_, a, b, c) => found[a] || found[b] || found[c],
                    Op::Constant(_) | Op::Input(_) => false,
                };
        }
        found
    }

    fn clock(&self) -> [bool; LIMIT] {
        self.depends(|op| matches!(op, Op::Input(Input::Time | Input::Progress) | Op::Fluid(..)))
    }

    pub fn uses_playhead(&self) -> bool {
        if let Some(p) = &self.program {
            return p.timed;
        }
        let timed = self.clock();
        self.channels.iter().any(|&reg| timed[reg])
    }

    pub(crate) fn demonstrates(&self, skill: ShaderSkill) -> bool {
        use ShaderSkill::*;
        let x = self.depends(|op| matches!(op, Op::Input(Input::U | Input::X)));
        let y = self.depends(|op| matches!(op, Op::Input(Input::V | Input::Y)));
        let time = self.clock();
        if skill == Color {
            return time[self.channels[2]];
        }
        if skill == Window {
            let a = self.channels[3];
            return x[a] && y[a];
        }
        let feature = self.depends(|op| match (skill, op) {
            (Sunset, Op::Ternary(Ternary::Mix, _, _, t)) => y[t] && !x[t],
            (Glow, Op::Binary(Binary::Length, a, b))
            | (Clouds, Op::Binary(Binary::Noise | Binary::Fbm, a, b)) => {
                (x[a] && y[b]) || (x[b] && y[a])
            }
            (Wave, Op::Unary(Unary::Sin | Unary::Cos, phase)) => {
                time[phase] && (x[phase] || y[phase])
            }
            _ => false,
        });
        self.channels[..3].iter().any(|&reg| feature[reg])
    }
}

#[derive(Clone, PartialEq)]
struct Sample {
    program: Arc<Shader>,
    elapsed: u32,
    duration: u32,
    width: usize,
    height: usize,
    size: Size,
    clip: Option<Arc<Appearance>>,
    form: Form,
    color: u32,
}

/// The caller owns the cache. An arbitrary seek only needs the current
/// picture for each of the two allowed shader surfaces.
#[derive(Clone, Default)]
pub struct ShaderCache {
    images: Vec<(ElementId, Sample, ImageAsset)>,
    tank: fluid::Tank,
}

impl ShaderCache {
    pub(super) fn paint(
        &mut self,
        e: &mut Element,
        shader: &Arc<Shader>,
        elapsed: u32,
        duration: u32,
        edge: usize,
    ) -> Result<(), String> {
        let size = e.bounds.size();
        let form = if e.kind == ElementKind::Ellipse {
            Form::Ellipse
        } else {
            e.diagram.form
        };
        let k = edge.clamp(1, 384) as f32 / size.width.max(size.height);
        let sample = Sample {
            program: shader.clone(),
            elapsed: shader_sample_elapsed(elapsed, duration),
            duration,
            width: ((size.width * k).round() as usize).clamp(1, 384),
            height: ((size.height * k).round() as usize).clamp(1, 384),
            size,
            clip: e.appearance.as_ref().filter(|a| a.has_geometry()).cloned(),
            form,
            color: e.color,
        };
        let asset = if let Some((_, _, image)) = self
            .images
            .iter()
            .find(|(id, key, _)| *id == e.id && *key == sample)
        {
            image.clone()
        } else {
            let image = sample.image(&mut self.tank, None).map_err(|why| {
                format!(
                    "Shader on {} at {} ms · {why}",
                    e.reference(),
                    sample.elapsed
                )
            })?;
            self.images.retain(|(id, _, _)| *id != e.id);
            if self.images.len() == 2 {
                self.images.remove(0);
            }
            self.images.push((e.id, sample, image.clone()));
            image
        };
        e.kind = ElementKind::Image;
        e.image = Some(asset);
        e.diagram.form = form;
        // The image is transient paint on a shape and retains the shape's geometry.
        e.appearance.get_or_insert_with(Arc::default);
        Ok(())
    }
}

// Hash integer lattice points with wrapping arithmetic. Smooth interpolation
// across negative coordinates must use floor, not truncation toward zero.
fn noise(x: f32, y: f32) -> f32 {
    let (a, b) = (x.floor(), y.floor());
    let (i, j) = (a as i32 as u32, b as i32 as u32);
    let hash = |x: u32, y: u32| {
        let n = x.wrapping_mul(0x9e3779b9) ^ y.wrapping_mul(0x85ebca6b);
        let n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        let n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
        ((n ^ (n >> 16)) >> 8) as f32 / 16777215.
    };
    let smooth = |t: f32| t * t * (3. - 2. * t);
    let dx = smooth(x - a);
    let dy = smooth(y - b);
    let row = |k| {
        let v = hash(i, k);
        v + (hash(i.wrapping_add(1), k) - v) * dx
    };
    let bottom = row(j);
    bottom + dy * (row(j.wrapping_add(1)) - bottom)
}

fn fbm(mut x: f32, mut y: f32) -> f32 {
    let mut value = 0.;
    let mut weight = 8.;
    for _ in 0..4 {
        value += weight * noise(x, y);
        // Rotate between octaves to break up horizontal grid lines.
        (x, y) = (1.6 * x - 1.2 * y + 13.7, 1.2 * x + 1.6 * y + 5.3);
        weight *= 0.5;
    }
    value / 15.
}

#[derive(Clone, Copy)]
pub(super) struct FillInput<'a> {
    pub points: &'a [e6_scene::Point],
    pub pixels: &'a [u8],
    pub mask: &'a [bool],
}

impl Sample {
    fn image(
        &self,
        tank: &mut fluid::Tank,
        input: Option<FillInput<'_>>,
    ) -> Result<ImageAsset, String> {
        let mut grid = None;
        let (w, h) = (self.width, self.height);
        let aspect = self.size.width / self.size.height;
        let coverage = if input.is_some() {
            None
        } else if let Some(appearance) = &self.clip {
            Some(appearance.coverage(self.form, self.size))
        } else if self.form != Form::Rectangle {
            Some(Appearance::default().coverage(self.form, self.size))
        } else {
            None
        };
        let [a, r, g, b] = self.color.to_be_bytes();
        let base = [r, g, b, a].map(|n| n as f32 / 255.);
        let mut pixels = vec![0; 4 * w * h];
        let mut rows: Vec<Row> = vec![[0.; LANES]; self.program.code.len()];
        let mut scratch = self.program.program.as_ref().map(program::Program::scratch);
        for y in 0..h {
            let v = 1. - (y as f32 + 0.5) / h as f32;
            for x in (0..w).step_by(LANES) {
                let n = (w - x).min(LANES);
                let at = y * w + x;
                let point = |i: usize| {
                    let lane = i.min(n - 1);
                    input.map_or_else(
                        || (((x + lane) as f32 + 0.5) / w as f32, v),
                        |input| {
                            let p = input.points[at + lane];
                            (p.x, 1. - p.y)
                        },
                    )
                };
                let active = |i: usize| {
                    if let Some(input) = input {
                        input.mask[at + i]
                    } else {
                        coverage.as_ref().is_none_or(|coverage| {
                            coverage.contains(Point::new(point(i).0, (y as f32 + 0.5) / h as f32))
                        })
                    }
                };
                if !(0..n).any(active) {
                    continue;
                }
                if let (Some(program), Some(r)) = (&self.program.program, &mut scratch) {
                    for i in (0..n).filter(|i| active(*i)) {
                        let (u, v) = point(i);
                        let offset = (at + i) * 4;
                        let previous = input.map_or(base, |img| {
                            std::array::from_fn(|c| img.pixels[offset + c] as f32 / 255.)
                        });
                        let rgba = program.run(
                            r,
                            [(2. * u - 1.) * aspect, 2. * v - 1., u, v],
                            [
                                self.elapsed as f32 / 1000.,
                                self.elapsed as f32 / self.duration as f32,
                            ],
                            base,
                            previous,
                        )?;
                        pixels[offset..offset + 4]
                            .copy_from_slice(&rgba.map(|v| (v.clamp(0., 1.) * 255.).round() as u8));
                    }
                    continue;
                }
                for (j, &op) in self.program.code.iter().enumerate() {
                    let row: Row = match op {
                        Op::Constant(c) => [c; LANES],
                        Op::Input(variable) => match variable {
                            Input::U => std::array::from_fn(|i| point(i).0),
                            Input::V => std::array::from_fn(|i| point(i).1),
                            Input::X => std::array::from_fn(|i| (2. * point(i).0 - 1.) * aspect),
                            Input::Y => std::array::from_fn(|i| 2. * point(i).1 - 1.),
                            Input::Time => [self.elapsed as f32 / 1000.; LANES],
                            Input::Progress => [self.elapsed as f32 / self.duration as f32; LANES],
                            Input::Color(channel) => [base[channel]; LANES],
                            Input::Previous(channel) => match input {
                                Some(input) => std::array::from_fn(|i| {
                                    input.pixels[(at + i.min(n - 1)) * 4 + channel] as f32 / 255.
                                }),
                                None => [base[channel]; LANES],
                            },
                        },
                        Op::Unary(op, a) => std::array::from_fn(|i| {
                            let a = rows[a][i];
                            match op {
                                Unary::Neg => -a,
                                Unary::Sin => a.sin(),
                                Unary::Cos => a.cos(),
                                Unary::Abs => a.abs(),
                                Unary::Sqrt => a.sqrt(),
                                Unary::Floor => a.floor(),
                                Unary::Fract => a - a.floor(),
                                Unary::Exp => a.exp(),
                                Unary::Log => a.ln(),
                            }
                        }),
                        Op::Binary(op, a, b) => std::array::from_fn(|i| {
                            let (a, b) = (rows[a][i], rows[b][i]);
                            match op {
                                Binary::Add => a + b,
                                Binary::Sub => a - b,
                                Binary::Mul => a * b,
                                Binary::Div => a / b,
                                Binary::Min => a.min(b),
                                Binary::Max => a.max(b),
                                Binary::Pow => a.powf(b),
                                Binary::Atan => a.atan2(b),
                                Binary::Length => (a * a + b * b).sqrt(),
                                Binary::Step => {
                                    if b < a {
                                        0.
                                    } else {
                                        1.
                                    }
                                }
                                Binary::Mod => a - b * (a / b).floor(),
                                Binary::Noise => noise(a, b),
                                Binary::Fbm => fbm(a, b),
                            }
                        }),
                        Op::Fluid(channel, a, b) => {
                            let cells =
                                grid.get_or_insert_with(|| tank.seek(self.elapsed, self.duration));
                            std::array::from_fn(|i| {
                                fluid::sample(cells, rows[a][i], rows[b][i], channel)
                            })
                        }
                        Op::Ternary(op, a, b, c) => std::array::from_fn(|i| {
                            let (a, b, c) = (rows[a][i], rows[b][i], rows[c][i]);
                            match op {
                                Ternary::Mix => a * (1. - c) + b * c,
                                Ternary::Clamp => a.max(b).min(c),
                                Ternary::Smooth => {
                                    let t = ((c - a) / (b - a)).clamp(0., 1.);
                                    t * t * (3. - 2. * t)
                                }
                            }
                        }),
                    };
                    if (0..n).any(|i| !row[i].is_finite() && active(i)) {
                        return Err(format!("Non-finite result at operation {} ({op:?})", j + 1));
                    }
                    rows[j] = row;
                }
                let at = at * 4;
                for (i, pixel) in pixels[at..at + n * 4]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .enumerate()
                {
                    if !active(i) {
                        continue;
                    }
                    let rgba = self
                        .program
                        .channels
                        .map(|reg| (rows[reg][i].clamp(0., 1.) * 255.).round() as u8);
                    pixel.copy_from_slice(&rgba);
                }
            }
        }
        Ok(ImageAsset {
            width: w as u32,
            height: h as u32,
            rgba: Arc::new(pixels),
            encoded: Arc::default(),
        })
    }
}

#[derive(Clone, Default)]
pub(super) struct FillPrograms {
    tank: fluid::Tank,
    compiled: Vec<(String, Arc<Shader>)>,
}

impl FillPrograms {
    pub(super) fn sample(
        &mut self,
        layer: &e6_scene::appearance::ShaderLayer,
        elapsed: u32,
        size: [usize; 2],
        surface: Size,
        color: u32,
        input: FillInput<'_>,
    ) -> Result<ImageAsset, String> {
        let duration = layer.end_ms - layer.start_ms;
        let program = if let Some((_, program)) = self
            .compiled
            .iter()
            .find(|(source, _)| *source == layer.source)
        {
            program.clone()
        } else {
            let program = Arc::new(Shader::compile(&without_comments(&layer.source))?);
            if self.compiled.len() >= 32 {
                self.compiled.remove(0);
            }
            self.compiled.push((layer.source.clone(), program.clone()));
            program
        };
        Sample {
            program,
            elapsed,
            duration,
            width: size[0],
            height: size[1],
            size: surface,
            clip: None,
            form: Form::Rectangle,
            color,
        }
        .image(&mut self.tank, Some(input))
    }
}

pub(super) fn without_comments(source: &str) -> String {
    source
        .lines()
        .map(|line| line.split_once('#').map_or(line, |(code, _)| code))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{compile, named, remap, resolve};
    use e6_scene::{Aabb, Point, Size};
    type Test = Result<(), String>;
    fn scene() -> [Element; 2] {
        let b = Aabb::from_min_size(Point::ZERO, Size::new(200., 100.));
        let frame = Element::new(ElementId::from_raw(1), ElementKind::Frame, b, 0);
        let mut panel = Element::new(ElementId::from_raw(2), ElementKind::Rect, b, 0xff804020);
        panel.alias = "field".into();
        [frame, panel]
    }
    const SAMPLE: &str = "frame id=1\nshader id=@field end=1200 start=200\nfloat m = 1.0 - 2.0 * 0.25;\nreturn vec4(progress, m, base.b, uv.y);\nend";

    #[test]
    fn named_fragment_survives_expansion_and_remaps_only_surface() -> Test {
        let board = scene();
        let source = resolve(SAMPLE, &board)?;
        let clip = compile(&source)?;
        clip.check(None, &board)?;
        assert_eq!(clip.duration(), 1200);
        assert_eq!(compile(&clip.source())?, clip);
        assert!(named(&clip.source(), &board).contains("shader @field 200 1200"));
        let moved = remap(&source, |id| Some(ElementId::from_raw(id.raw() + 6)));
        assert!(moved.contains("shader id=8 end=1200 start=200"));
        assert!(moved.contains("2.0 * 0.25"));
        Ok(())
    }

    #[test]
    fn seek_uses_local_time_and_cache_without_touching_the_document() -> Test {
        let board = scene();
        let clip = compile(&resolve(SAMPLE, &board)?)?;
        let mut cache = ShaderCache::default();
        let mut sample = |ms| -> Result<Element, String> {
            let mut display = board.clone();
            clip.transform_cached(ms, board[0].bounds, &mut display, &mut cache, 4)?;
            Ok(display[1].clone())
        };
        assert_eq!(sample(199)?, board[1]);
        let mid = sample(720)?.image.ok_or("missing shader")?;
        assert_eq!((mid.width, mid.height), (4, 2));
        assert_eq!(&mid.rgba[..4], &[133, 128, 32, 191]);
        assert_eq!(mid.rgba[19], 64);
        let still = sample(721)?.image.ok_or("missing cached shader")?;
        assert!(Arc::ptr_eq(&mid.rgba, &still.rgba));
        assert_eq!(
            sample(1400)?.image.ok_or("missing held frame")?.rgba[0],
            255
        );
        assert_eq!(sample(720)?.image, Some(mid));
        assert!(board[1].image.is_none());
        Ok(())
    }

    #[test]
    fn ellipse_mask_and_latest_block_follow_colour_and_visibility() -> Test {
        let mut board = scene();
        board[1].kind = ElementKind::Ellipse;
        let clip = compile(
            "frame 1\nshader 2 200 400\nreturn vec3(base.r, progress, 1);\nend\nshader 2 0 100\nreturn vec3(1,0,0);\nend\ncolor 2 200 0088FF\nhide 2 300",
        )?;
        clip.check(None, &board)?;
        let sample = |ms| -> Result<Element, String> {
            let mut display = board.clone();
            clip.transform_cached(
                ms,
                board[0].bounds,
                &mut display,
                &mut ShaderCache::default(),
                8,
            )?;
            Ok(display[1].clone())
        };
        let red = sample(150)?.image.ok_or("no first sample")?;
        assert_eq!(&red.rgba[..4], &[0; 4]);
        assert_eq!(&red.rgba[16..20], &[255, 0, 0, 255]);
        let blue = sample(280)?.image.ok_or("no second sample")?;
        assert_eq!(&blue.rgba[16..20], &[0, 102, 255, 255]);
        assert!(sample(300)?.image.is_none());
        Ok(())
    }

    #[test]
    fn changing_the_form_keeps_a_timed_shader_clipped_to_its_shape() -> Test {
        let mut board = scene();
        board[1].stroke_width = 3.;
        let clip = compile("frame 1\nshader 2 0 100\nreturn vec3(1,0,0);\nend")?;
        let mut cache = ShaderCache::default();
        let mut sample = |board: &[Element; 2]| -> Result<Element, String> {
            clip.check(None, board)?;
            let mut display = board.clone();
            clip.transform_cached(50, board[0].bounds, &mut display, &mut cache, 16)?;
            let [_, shape] = display;
            Ok(shape)
        };
        let rect = sample(&board)?;
        assert_eq!(
            &rect.image.ok_or("Missing rectangle shader")?.rgba[..4],
            &[255, 0, 0, 255]
        );

        board[1].diagram.form = Form::Triangle;
        let triangle = sample(&board)?;
        assert!(!triangle.has_shape_fill());
        let image = triangle.image.as_ref().ok_or("Missing triangle shader")?;
        assert_eq!(&image.rgba[..4], &[0; 4]);
        assert_eq!(image.rgba.as_chunks::<4>().0[4 * 16 + 8], [255, 0, 0, 255]);
        let elements = [triangle];
        let hit = |p| crate::gesture::topmost_at_zoom(&elements, p, 1.).map(|e| e.id);
        assert_eq!(hit(Point::new(1., 1.)), None);
        assert_eq!(hit(Point::new(100., 50.)), Some(board[1].id));
        let mut fills = crate::animation::FillCache::default();
        let display = fills.layers(&elements, 50, 16)?;
        assert_eq!(display.len(), 2);
        assert_eq!(display[1].diagram.form, Form::Triangle);
        assert_eq!(display[1].stroke_width, 3.);
        assert_eq!(display[1].color, 0);
        Ok(())
    }

    #[test]
    fn picker_swatches_have_unique_names_and_visible_detail() -> Test {
        let mut names = std::collections::BTreeSet::new();
        for example in crate::catalog::SHADERS {
            assert!(names.insert(example.title), "duplicate thumbnail key");
            let image = example.swatch()?;
            assert_eq!(image.rgba.len(), (image.width * image.height * 4) as usize);
            let colors = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| pixel[3] > 0)
                .collect::<std::collections::BTreeSet<_>>();
            assert!(colors.len() > 16, "empty preview for {}", example.title);
        }
        Ok(())
    }

    #[test]
    fn catalog_shaders_animate_finite_colours() -> Test {
        for example in crate::catalog::SHADERS {
            let (title, body) = (example.title, example.body);
            let shader = Shader::compile(body).map_err(|why| format!("{title} · {why}"))?;
            let mut cache = ShaderCache::default();
            let shader = Arc::new(shader);
            let mut images = Vec::new();
            for ms in [0, 3800, 7600, 10000] {
                let mut surface = scene()[1].clone();
                cache.paint(&mut surface, &shader, ms, 10000, 32)?;
                images.push(surface.image.ok_or("missing shader sample")?);
            }
            assert_ne!(images[1].rgba, images[2].rgba, "static {title}");
        }
        Ok(())
    }

    #[test]
    fn noise_is_continuous_across_negative_cells_and_charges_per_octave() {
        for x in [-4., -1., 0., 2.] {
            assert!((noise(x - 0.001, -1.5) - noise(x + 0.001, -1.5)).abs() < 0.0001);
            assert!((0.0..=1.0).contains(&fbm(x, -0.75)));
        }
        let program = "return vec3(fbm(1,1) + fbm(2,2), fbm(3,3), fbm(4,4) + dyeA(0,0));";
        assert!(Shader::compile(program).is_err());
    }

    #[test]
    fn invalid_shaders_fail_with_context_and_have_bounded_cost() -> Test {
        for body in [
            "return vec3(1,2);",
            "return vec3(t,0,0);",
            "float time = 0; return vec3(0,0,0);",
            "return vec3(sin(1,2),0,0);",
            "return vec3(0,0,0); extra",
            "while (true) {}",
        ] {
            let err = compile(&format!("frame 1\nshader 2 0 900\n{body}\nend"))
                .err()
                .ok_or("accepted invalid shader")?;
            assert!(err.contains("Line 2"));
        }
        let block = "return vec3(uv.x,uv.y,0);\nend";
        assert!(compile(&format!("frame 1\nshader 2 0 0\n{block}")).is_err());
        assert!(
            compile(&format!(
                "frame 1\nshader 2 0 20\n{block}\nshader 3 0 20\n{block}\nshader 4 0 20\n{block}"
            ))
            .is_err()
        );
        assert!(Shader::compile(&format!("return vec3({}0,0,0);", "1+".repeat(200))).is_err());
        assert!(Shader::compile(&format!("return vec3({}0,0,0);", "-".repeat(100))).is_err());
        let mut board = scene();
        let bad = compile("frame 1\nshader 2 0 900\nreturn vec3(1/time,0,0);\nend")?;
        let err = bad
            .transform(0, board[0].bounds, &mut board)
            .err()
            .ok_or("non-finite sample passed")?;
        assert!(err.contains("@field") && err.contains("0 ms"));
        board[1].text = "label".into();
        assert!(bad.check(None, &board).is_err());
        Ok(())
    }
}
