//! Checked WGSL functions shared by the GPU preview and deterministic image sampler.
//! Inline calls once, scalarize vectors and patch structured branches at compile time.
use naga::{
    BinaryOperator as B, Expression as E, Handle, Literal, MathFunction as M, ScalarKind as K,
    Statement as S, TypeInner as T, UnaryOperator as U,
};

type R = usize;
type Value = Vec<R>;
const INPUTS: usize = 14;
const STEPS: usize = 16384;
const MAX_CODE: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Inst {
    Set(R, f64),
    Copy(R, R),
    Binary(R, B, R, R, K),
    Math(R, M, R, R, R),
    Select(R, R, R, R),
    Cast(R, R, K),
    Jump(usize),
    Unless(R, usize),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    code: Vec<Inst>,
    registers: usize,
    result: Value,
    pub wgsl: String,
    pub timed: bool,
}
#[derive(Default)]
struct Branches {
    exit: Vec<usize>,
    again: Vec<usize>,
}

fn width(t: &T) -> Result<usize, String> {
    let (n, s) = match t {
        T::Vector { size, scalar } => (*size as usize, scalar),
        T::Scalar(s) => (1, s),
        _ => return Err("Use scalar or vector values".into()),
    };
    if !matches!(s.kind, K::Float | K::Sint | K::Bool) {
        return Err("Use f32, i32 or bool".into());
    }
    Ok(n)
}
fn literal(l: Literal) -> Result<f64, String> {
    Ok(match l {
        Literal::F32(f) => f.into(),
        Literal::I32(i) => i.into(),
        Literal::Bool(b) => u8::from(b).into(),
        _ => return Err("Use f32, i32 or bool literals".into()),
    })
}
fn kind(t: &T) -> Result<K, String> {
    width(t)?;
    match t {
        T::Scalar(s) | T::Vector { scalar: s, .. } => Ok(s.kind),
        _ => Err("Unsupported type".into()),
    }
}
impl Program {
    fn emit(&mut self, i: Inst) -> Result<usize, String> {
        if self.code.len() >= MAX_CODE {
            return Err("Shader expansion exceeds 2048 instructions".into());
        }
        self.code.push(i);
        Ok(self.code.len() - 1)
    }
    fn alloc(&mut self, n: usize) -> Result<Value, String> {
        let start = self.registers;
        self.registers += n;
        if self.registers > 2048 {
            return Err("Too many shader registers".into());
        }
        Ok((start..self.registers).collect())
    }
    fn patch(&mut self, sites: Vec<usize>) -> Result<(), String> {
        let target = self.code.len();
        for site in sites {
            match &mut self.code[site] {
                Inst::Jump(j) | Inst::Unless(_, j) => *j = target,
                _ => return Err("Invalid shader branch".into()),
            }
        }
        Ok(())
    }
    fn copy(&mut self, dst: &[R], src: &[R]) -> Result<(), String> {
        if dst.len() != src.len() {
            return Err("Shader value size mismatch".into());
        }
        for (&d, &s) in dst.iter().zip(src) {
            self.emit(Inst::Copy(d, s))?;
        }
        Ok(())
    }
    pub fn compile(source: &str) -> Result<Self, String> {
        let source = source
            .lines()
            .map(|l| l.split_once("//").map_or(l, |(s, _)| s))
            .collect::<Vec<_>>()
            .join("\n");
        if source.contains("/*") || source.contains("e6_") || source.contains('@') {
            return Err(
                "Use line comments and ordinary functions without attributes or reserved e6_ names"
                    .into(),
            );
        }
        let source = format!("{source}\n{}", super::STANDARD_LIBRARY);
        let (m, info) = validate(&source)?;
        if !m.global_variables.is_empty() || !m.entry_points.is_empty() {
            return Err("Use shade parameters and numeric overrides for inputs".into());
        }
        let (id, shade) = m
            .functions
            .iter()
            .find(|(_, f)| f.name.as_deref() == Some("shade"))
            .ok_or("Define fn shade(...) -> vec4f")?;
        let mut p = Program {
            registers: INPUTS,
            ..Default::default()
        };
        let mut args = Vec::new();
        let mut gpu = Vec::new();
        for a in &shade.arguments {
            let name = a.name.as_deref().ok_or("Name each shader input")?;
            let (start, n, expr) = match name {
                "p" => (0, 2, "e6_p"),
                "uv" => (2, 2, "e6_uv"),
                "time" => (4, 1, "e6_params.z"),
                "progress" => (5, 1, "e6_params.w"),
                "base" | "inputColor" => (if name == "base" { 6 } else { 10 }, 4, "e6_base"),
                _ => {
                    return Err(format!(
                        "Unknown shade input {name}. Use p, uv, time, progress, base or inputColor"
                    ));
                }
            };
            let ty = &m.types[a.ty].inner;
            if width(ty)? != n || kind(ty)? != K::Float {
                return Err(format!("Wrong type for {name}"));
            }
            p.timed |= matches!(name, "time" | "progress");
            args.push((start..start + n).collect());
            gpu.push(expr);
        }
        let output = &m.types[shade.result.as_ref().ok_or("Return vec4f from shade")?.ty].inner;
        if kind(output)? != K::Float || width(output)? != 4 {
            return Err("Return vec4f from shade".into());
        }
        let mut builder = Builder {
            m: &m,
            info: &info,
            program: &mut p,
            work: 0,
        };
        p.result = builder.function(id, &args, 0)?;
        let guarded = guard(&source)?;
        p.wgsl = format!(
            "{guarded}
@group(0) @binding(0) var<uniform> e6_params: vec4f;
@group(0) @binding(1) var<uniform> e6_base: vec4f;
@fragment fn e6_fragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {{
    let e6_uv=vec2f(pos.x/e6_params.x, 1.0-pos.y/e6_params.y);
    let e6_p=(2.0*e6_uv-1.0)*vec2f(e6_params.x/e6_params.y,1.0);
    return shade({});
}}",
            gpu.join(",")
        );
        validate(&p.wgsl)?;
        Ok(p)
    }
    pub fn scratch(&self) -> Vec<f64> {
        vec![0.; self.registers]
    }
    pub fn run(
        &self,
        r: &mut [f64],
        xy: [f32; 4],
        clock: [f32; 2],
        base: [f32; 4],
        input: [f32; 4],
    ) -> Result<[f32; 4], String> {
        for (i, x) in xy
            .into_iter()
            .chain(clock)
            .chain(base)
            .chain(input)
            .enumerate()
        {
            r[i] = x.into()
        }
        let mut pc = 0;
        for _ in 0..STEPS {
            let Some(&op) = self.code.get(pc) else {
                return Ok(std::array::from_fn(|i| r[self.result[i]] as f32));
            };
            pc += 1;
            let (out, v) = match op {
                Inst::Jump(to) => {
                    pc = to;
                    continue;
                }
                Inst::Unless(c, to) => {
                    if r[c] == 0. {
                        pc = to
                    }
                    continue;
                }
                Inst::Set(d, v) => (d, v),
                Inst::Copy(d, s) => (d, r[s]),
                Inst::Select(d, c, a, b) => (d, r[if r[c] != 0. { a } else { b }]),
                Inst::Cast(d, a, k) => (
                    d,
                    if k == K::Sint {
                        f64::from(r[a] as i32)
                    } else {
                        r[a]
                    },
                ),
                Inst::Math(d, f, a, b, c) => (d, math(f, r[a], r[b], r[c])?),
                Inst::Binary(d, f, a, b, k) => (d, binary(f, r[a], r[b], k)?),
            };
            if !v.is_finite() {
                return Err(format!("Non-finite shader value at instruction {pc}"));
            }
            r[out] = v;
        }
        Err("Shader exceeded 16384 steps per pixel. Check loop termination.".into())
    }
}

fn validate(source: &str) -> Result<(naga::Module, naga::valid::ModuleInfo), String> {
    use naga::valid::*;
    let m = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&m)
        .map_err(|e| e.emit_to_string(source))?;
    Ok((m, info))
}

// Source has passed WGSL parsing, with comments and attributes excluded. Charge
// the same counter across nested calls, including paths through continue.
fn guard(source: &str) -> Result<String, String> {
    let mut out = String::from("var<private> e6_fuel: i32 = 512;\n");
    let mut pending = false;
    for s in source.split_inclusive(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        let word = s.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
        match word {
            "for" | "while" => pending = true,
            "loop" => return Err("Use for or while".into()),
            _ => {}
        }
        out.push_str(s);
        if pending && s.ends_with('{') {
            out.push_str("if e6_fuel<=0 {break;} e6_fuel-=1;");
            pending = false
        }
    }
    Ok(out)
}

struct Builder<'a> {
    m: &'a naga::Module,
    info: &'a naga::valid::ModuleInfo,
    program: &'a mut Program,
    work: usize,
}
struct Frame<'a> {
    fun: &'a naga::Function,
    info: &'a naga::valid::FunctionInfo,
    regs: Vec<Value>,
    out: Value,
    returns: Vec<usize>,
    depth: usize,
}
impl Builder<'_> {
    fn function(
        &mut self,
        id: Handle<naga::Function>,
        args: &[Value],
        depth: usize,
    ) -> Result<Value, String> {
        let f = &self.m.functions[id];
        self.work += 1 + f.expressions.len();
        if depth > 16 || self.work > 2048 {
            return Err("Shader call expansion exceeds budget".into());
        }
        let mut locals = Vec::new();
        let p = &mut self.program;
        for (_, l) in f.local_variables.iter() {
            locals.push(p.alloc(width(&self.m.types[l.ty].inner)?)?)
        }
        let mut frame = Frame {
            fun: f,
            info: &self.info[id],
            regs: vec![],
            out: p.alloc(width(
                &self.m.types[f.result.as_ref().ok_or("Functions must return a value")?.ty].inner,
            )?)?,
            returns: vec![],
            depth,
        };
        for (h, e) in f.expressions.iter() {
            let val = match *e {
                E::FunctionArgument(i) => args[i as usize].clone(),
                E::LocalVariable(l) => locals[l.index()].clone(),
                E::AccessIndex { base, index } => vec![
                    *frame.regs[base.index()]
                        .get(index as usize)
                        .ok_or("Invalid shader component")?,
                ],
                E::Swizzle {
                    size,
                    vector,
                    pattern,
                } => pattern[..size as usize]
                    .iter()
                    .map(|c| frame.regs[vector.index()][*c as usize])
                    .collect(),
                E::Splat { size, value } => vec![frame.regs[value.index()][0]; size as usize],
                E::Compose { ref components, .. } => components
                    .iter()
                    .flat_map(|x| frame.regs[x.index()].iter().copied())
                    .collect(),
                _ => {
                    let ty = frame.info[h].ty.inner_with(&self.m.types);
                    let dst = p.alloc(width(ty)?)?;
                    match *e {
                        E::Literal(l) => {
                            p.emit(Inst::Set(dst[0], literal(l)?))?;
                        }
                        E::Constant(_) | E::Override(_) => {
                            let v = match *e {
                                E::Constant(c) => self.m.constants[c].init,
                                E::Override(o) => self.m.overrides[o]
                                    .init
                                    .ok_or("Set a default uniform value")?,
                                _ => return Err("Unknown constant".into()),
                            };
                            let E::Literal(l) = self.m.global_expressions[v] else {
                                return Err(
                                    "Use a scalar literal for constants and overrides".into()
                                );
                            };
                            p.emit(Inst::Set(dst[0], literal(l)?))?;
                        }
                        E::ZeroValue(_) => {
                            for &d in &dst {
                                p.emit(Inst::Set(d, 0.))?;
                            }
                        }
                        E::CallResult(_)
                        | E::Load { .. }
                        | E::Unary { .. }
                        | E::Binary { .. }
                        | E::Math { .. }
                        | E::Select { .. }
                        | E::As { .. } => {}
                        _ => return Err(format!("Unsupported shader expression {e:?}")),
                    }
                    dst
                }
            };
            frame.regs.push(val);
        }
        for (h, l) in f.local_variables.iter() {
            if let Some(init) = l.init {
                p.copy(&locals[h.index()], &frame.regs[init.index()])?;
            } else {
                for &d in &locals[h.index()] {
                    p.emit(Inst::Set(d, 0.))?;
                }
            }
        }
        self.block(&mut frame, &f.body, &mut Branches::default())?;
        self.program.patch(frame.returns)?;
        Ok(frame.out)
    }
    fn block(
        &mut self,
        f: &mut Frame<'_>,
        block: &naga::Block,
        jumps: &mut Branches,
    ) -> Result<(), String> {
        for s in block.iter() {
            let r = |h: &Handle<E>| &f.regs[h.index()];
            match s {
                S::Emit(range) => {
                    for h in range.clone() {
                        self.expression(f, h)?
                    }
                }
                S::Store { pointer, value } => self.program.copy(r(pointer), r(value))?,
                S::Block(b) => self.block(f, b, jumps)?,
                S::If {
                    condition,
                    accept,
                    reject,
                } => {
                    let no = self.program.emit(Inst::Unless(r(condition)[0], 0))?;
                    self.block(f, accept, jumps)?;
                    let end = self.program.emit(Inst::Jump(0))?;
                    self.program.patch(vec![no])?;
                    self.block(f, reject, jumps)?;
                    self.program.patch(vec![end])?;
                }
                S::Loop {
                    body,
                    continuing,
                    break_if: None,
                    ..
                } => {
                    let start = self.program.code.len();
                    let mut paths = Branches::default();
                    self.block(f, body, &mut paths)?;
                    self.program.patch(std::mem::take(&mut paths.again))?;
                    self.block(f, continuing, &mut paths)?;
                    self.program.emit(Inst::Jump(start))?;
                    self.program.patch(paths.exit)?;
                }
                S::Break => jumps.exit.push(self.program.emit(Inst::Jump(0))?),
                S::Continue => jumps.again.push(self.program.emit(Inst::Jump(0))?),
                S::Return { value: Some(v) } => {
                    self.program.copy(&f.out, r(v))?;
                    f.returns.push(self.program.emit(Inst::Jump(0))?);
                }
                S::Call {
                    function,
                    arguments,
                    result: Some(dst),
                } => {
                    let args = arguments.iter().map(|a| r(a).clone()).collect::<Vec<_>>();
                    let out = self.function(*function, &args, f.depth + 1)?;
                    self.program.copy(r(dst), &out)?;
                }
                _ => {
                    return Err("Use if, for, while, break, continue, assignment and return".into());
                }
            }
        }
        Ok(())
    }
    fn expression(&mut self, f: &Frame<'_>, h: Handle<E>) -> Result<(), String> {
        let r = |a: Handle<E>| &f.regs[a.index()];
        let p = &mut self.program;
        for (i, &dst) in r(h).iter().enumerate() {
            let at = |a: Handle<E>| r(a)[if r(a).len() == 1 { 0 } else { i }];
            let inst = match f.fun.expressions[h] {
                E::Load { pointer } => Inst::Copy(dst, at(pointer)),
                E::Binary { op, left, right } => {
                    if !matches!(
                        op,
                        B::Add
                            | B::Subtract
                            | B::Multiply
                            | B::Divide
                            | B::Modulo
                            | B::Equal
                            | B::NotEqual
                            | B::Greater
                            | B::GreaterEqual
                            | B::Less
                            | B::LessEqual
                            | B::LogicalAnd
                            | B::LogicalOr
                    ) {
                        return Err("Unsupported binary operator".into());
                    }
                    Inst::Binary(
                        dst,
                        op,
                        at(left),
                        at(right),
                        kind(f.info[h].ty.inner_with(&self.m.types))?,
                    )
                }
                E::Unary { op, expr } => {
                    let zero = p.alloc(1)?[0];
                    p.emit(Inst::Set(zero, 0.))?;
                    let op = match op {
                        U::Negate => B::Subtract,
                        U::LogicalNot => B::Equal,
                        _ => return Err("Unsupported unary operation".into()),
                    };
                    Inst::Binary(
                        dst,
                        op,
                        zero,
                        at(expr),
                        kind(f.info[h].ty.inner_with(&self.m.types))?,
                    )
                }
                E::Select {
                    condition,
                    accept,
                    reject,
                } => Inst::Select(dst, at(condition), at(accept), at(reject)),
                E::As {
                    expr,
                    kind,
                    convert: Some(_),
                } => Inst::Cast(dst, at(expr), kind),
                E::Math {
                    fun: fun @ (M::Dot | M::Length),
                    arg,
                    arg1,
                    ..
                } => {
                    let tmp = p.alloc(1)?[0];
                    p.emit(Inst::Set(dst, 0.))?;
                    for (&a, &b) in r(arg).iter().zip(r(arg1.unwrap_or(arg))) {
                        p.emit(Inst::Binary(tmp, B::Multiply, a, b, K::Float))?;
                        p.emit(Inst::Binary(dst, B::Add, dst, tmp, K::Float))?;
                    }
                    if fun == M::Dot {
                        continue;
                    }
                    Inst::Math(dst, M::Sqrt, dst, 0, 0)
                }
                E::Math {
                    fun,
                    arg,
                    arg1,
                    arg2,
                    ..
                } => {
                    math(fun, 1., 2., 3.)?;
                    Inst::Math(dst, fun, at(arg), arg1.map_or(0, at), arg2.map_or(0, at))
                }
                E::AccessIndex { .. } | E::Compose { .. } | E::Swizzle { .. } | E::Splat { .. } => {
                    continue;
                }
                _ => return Err("Unsupported shader instruction".into()),
            };
            p.emit(inst)?;
        }
        Ok(())
    }
}
fn binary(op: B, a: f64, b: f64, k: K) -> Result<f64, String> {
    let flag = |x: bool| f64::from(u8::from(x));
    if k == K::Sint {
        let (a, b) = (a as i32, b as i32);
        return Ok(match op {
            B::Add => a.wrapping_add(b),
            B::Subtract => a.wrapping_sub(b),
            B::Multiply => a.wrapping_mul(b),
            B::Divide if b != 0 => a.wrapping_div(b),
            B::Modulo if b != 0 => a.wrapping_rem(b),
            _ => return Err("Invalid integer operation".into()),
        }
        .into());
    }
    Ok(match op {
        B::Add => a + b,
        B::Subtract => a - b,
        B::Multiply => a * b,
        B::Divide => a / b,
        B::Modulo => a % b,
        B::Equal => flag(a == b),
        B::NotEqual => flag(a != b),
        B::Greater => flag(a > b),
        B::GreaterEqual => flag(a >= b),
        B::Less => flag(a < b),
        B::LessEqual => flag(a <= b),
        B::LogicalAnd => flag(a != 0. && b != 0.),
        B::LogicalOr => flag(a != 0. || b != 0.),
        _ => return Err("Invalid binary operation".into()),
    })
}
fn math(op: M, a: f64, b: f64, c: f64) -> Result<f64, String> {
    Ok(match op {
        M::Cos => a.cos(),
        M::Sin => a.sin(),
        M::Tan => a.tan(),
        M::Atan2 => a.atan2(b),
        M::Abs => a.abs(),
        M::Sqrt => a.sqrt(),
        M::Log => a.ln(),
        M::Log2 => a.log2(),
        M::Exp => a.exp(),
        M::Exp2 => a.exp2(),
        M::Pow => a.powf(b),
        M::Floor => a.floor(),
        M::Ceil => a.ceil(),
        M::Fract => a - a.floor(),
        M::Min => a.min(b),
        M::Max => a.max(b),
        M::Clamp => a.max(b).min(c),
        M::Mix => a + (b - a) * c,
        M::Step => {
            if b < a {
                0.
            } else {
                1.
            }
        }
        M::SmoothStep => {
            let t = ((c - a) / (b - a)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        }
        _ => return Err(format!("Unsupported shader function {op:?}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(p: &Program, x: f32, t: f32) -> Result<[f32; 4], String> {
        p.run(&mut p.scratch(), [x, 0., 0., 0.], [0., t], [1.; 4], [0.; 4])
    }
    #[test]
    fn editable_fractal() -> Result<(), String> {
        let raw = crate::animation::mandelbrot::SOURCE;
        let p = Program::compile(raw)?;
        assert!(p.wgsl.contains("fn mandelbrot("));
        assert_eq!(sample(&p, 0., 0.)?, [0.035, 0.055, 0.15, 1.]);
        assert_ne!(sample(&p, 1.5, 0.)?, sample(&p, 0., 0.)?);
        assert_eq!(sample(&p, 1., 0.)?, sample(&p, 1., 1.)?);
        for i in 0..50 {
            sample(&p, 0.1, i as f32 / 50.)?;
        }
        assert!(super::super::Shader::compile("return vec3(mandelbrot(1,2,3),0,1);").is_err());
        Ok(())
    }
    #[test]
    fn control_flow_and_limits() -> Result<(), String> {
        let p = Program::compile(
            "fn sum(n:i32)->f32{
      var s = 0; var i = 0;
      while i < n { i++; if i==2 {continue;} if i==5 {break;} s+=i; }
      return f32(s);
    }
    fn shade(p:vec2f)->vec4f{let hot = p.x>0.0;
       if hot {return vec4f(p.yx, sum(10), 1.0);} else {return vec4f(0.0);}
    }",
        )?;
        assert_eq!(sample(&p, 3., 0.)?, [0., 3., 8., 1.]);
        assert_eq!(sample(&p, -1., 0.)?, [0.; 4]);
        let bad = Program::compile("fn shade()->vec4f{while true {continue;} return vec4f(0.0);}")?;
        assert!(sample(&bad, 0., 0.).is_err());
        assert!(Program::compile("fn shade()->vec4f{return shade();}").is_err());
        Ok(())
    }
}
