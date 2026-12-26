//! A bounded expression interpreter. Variables contain data only. Calls go
//! through the same command boundary and permissions as recorded operations.
use super::*;

use std::sync::Arc;

#[derive(Default, Clone)]
pub(in crate::app) struct Scope {
    values: BTreeMap<String, Value>,
    functions: BTreeMap<String, Arc<Function>>,
}

#[derive(Debug)]
struct Function {
    params: Vec<String>,
    body: Program,
}

#[derive(Debug)]
enum Expr {
    Literal(Value),
    Var(String),
    Call(String, Vec<Expr>),
    Property(Box<Expr>, String),
    Binary(char, Box<Expr>, Box<Expr>),
}
#[derive(Debug)]
enum Statement {
    Eval(Option<(String, bool)>, Expr),
    Repeat(Expr, Vec<(usize, Statement)>),
    If(Expr, Vec<(usize, Statement)>),
    Function(String, Arc<Function>),
    Return(Expr),
}
type Program = Vec<(usize, Statement)>;

struct Parser<'a> {
    tokens: Vec<(usize, &'a str)>,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Result<Self, String> {
        if source.len() > 65536 {
            return Err("Use at most 64 KiB of scene code".into());
        }
        let mut tokens = Vec::new();
        for (i, line) in source.lines().enumerate() {
            let mut s = line.trim();
            while !s.is_empty() && !s.starts_with("//") {
                let b = s.as_bytes()[0];
                // Keep command payloads declarative. Braces in control flow still
                // delimit blocks and a payload can never contain scene expressions.
                let len = if b == b'{'
                    && matches!(
                        tokens.as_slice(),
                        [.., (_, "command" | "workspace"), (_, "(")]
                    ) {
                    let mut stream =
                        serde_json::Deserializer::from_str(s).into_iter::<serde::de::IgnoredAny>();
                    stream
                        .next()
                        .ok_or("Missing board command")?
                        .map_err(|e| format!("Line {} · {e}", i + 1))?;
                    stream.byte_offset()
                } else if b == b'"' {
                    let mut escaped = false;
                    let mut end = None;
                    for (n, c) in s.char_indices().skip(1) {
                        if !escaped && c == '"' {
                            end = Some(n + 1);
                            break;
                        }
                        escaped = c == '\\' && !escaped;
                    }
                    end.ok_or_else(|| format!("Line {} · Close the string", i + 1))?
                } else if b.is_ascii_digit() {
                    let n = s.bytes().take_while(u8::is_ascii_digit).count();
                    if s[n..].starts_with('.')
                        && s.as_bytes().get(n + 1).is_some_and(u8::is_ascii_digit)
                    {
                        n + 1 + s[n + 1..].bytes().take_while(u8::is_ascii_digit).count()
                    } else {
                        n
                    }
                } else if b.is_ascii_alphabetic() || b == b'_' {
                    s.bytes()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                        .count()
                } else if b"(){}=;,.+-*/%<>".contains(&b) {
                    1
                } else {
                    return Err(format!("Line {} · Unexpected character", i + 1));
                };
                tokens.push((i + 1, &s[..len]));
                s = s[len..].trim_start();
            }
        }
        Ok(Self { tokens, pos: 0 })
    }
    fn peek(&self) -> &'a str {
        self.tokens.get(self.pos).map_or("", |t| t.1)
    }
    fn line(&self) -> usize {
        self.tokens
            .get(self.pos)
            .or(self.tokens.last())
            .map_or(1, |t| t.0)
    }
    fn take(&mut self, expected: &str) -> bool {
        if self.peek() == expected {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, s: &str) -> Result<(), String> {
        if !self.take(s) {
            return Err(format!("Expected {s}"));
        }
        Ok(())
    }
    fn name(&mut self) -> Result<String, String> {
        let s = self.peek();
        if !s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return Err("Expected a name".into());
        }
        self.pos += 1;
        Ok(s.into())
    }
    fn block(&mut self, depth: usize) -> Result<Program, String> {
        if depth > 12 {
            return Err("Too many nested blocks".into());
        }
        let mut out = Vec::new();
        while !self.peek().is_empty() && self.peek() != "}" {
            let line = self.line();
            let token = self.peek();
            let stmt = if self.take("function") {
                if depth != 0 {
                    return Err("Declare functions at the top level".into());
                }
                let name = self.name()?;
                self.need("(")?;
                let mut params = Vec::new();
                if !self.take(")") {
                    loop {
                        let param = self.name()?;
                        if params.contains(&param) || params.len() >= 16 {
                            return Err("Use up to 16 different parameters".into());
                        }
                        params.push(param);
                        if self.take(")") {
                            break;
                        }
                        self.need(",")?;
                    }
                }
                self.need("{")?;
                let body = self.block(depth + 1)?;
                self.need("}")?;
                Statement::Function(name, Arc::new(Function { params, body }))
            } else if self.take("repeat") || self.take("if") {
                self.need("(")?;
                let cond = self.expr(0, 0)?;
                self.need(")")?;
                self.need("{")?;
                let body = self.block(depth + 1)?;
                self.need("}")?;
                if token == "repeat" {
                    Statement::Repeat(cond, body)
                } else {
                    Statement::If(cond, body)
                }
            } else {
                let ret = self.take("return");
                let declare = !ret && self.take("let");
                let binding =
                    if declare || self.tokens.get(self.pos + 1).is_some_and(|t| t.1 == "=") {
                        let name = self.name()?;
                        self.need("=")?;
                        Some((name, declare))
                    } else {
                        None
                    };
                let expr = self.expr(0, 0)?;
                if self.peek() != "}"
                    && !self.peek().is_empty()
                    && !self.take(";")
                    && self.line() == self.tokens[self.pos - 1].0
                {
                    return Err("Separate statements with a semicolon or newline".into());
                }
                if ret {
                    if binding.is_some() {
                        return Err("Return a value, not an assignment".into());
                    }
                    Statement::Return(expr)
                } else {
                    Statement::Eval(binding, expr)
                }
            };
            out.push((line, stmt));
        }
        Ok(out)
    }
    fn call(&mut self, name: String, mut args: Vec<Expr>, depth: usize) -> Result<Expr, String> {
        if !self.take(")") {
            loop {
                args.push(self.expr(0, depth + 1)?);
                if self.take(")") {
                    break;
                }
                self.need(",")?;
            }
        }
        Ok(Expr::Call(name, args))
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<Expr, String> {
        if depth > 24 {
            return Err("Expression too deep".into());
        }
        let start = self.pos;
        let token = self.peek();
        let mut lhs = if self.take("-") {
            Expr::Binary(
                '-',
                Box::new(Expr::Literal(json!(0))),
                Box::new(self.expr(4, depth + 1)?),
            )
        } else if self.take("(") {
            let v = self.expr(0, depth + 1)?;
            self.need(")")?;
            v
        } else if token.starts_with(['"', '{']) || token.starts_with(|c: char| c.is_ascii_digit()) {
            self.pos += 1;
            Expr::Literal(serde_json::from_str(token).map_err(|e| e.to_string())?)
        } else {
            let name = self.name()?;
            if self.take("(") {
                self.call(name, Vec::new(), depth)?
            } else {
                Expr::Var(name)
            }
        };
        loop {
            if self.pos - start > 128 {
                return Err("Split this expression into smaller statements".into());
            }
            if self.take(".") {
                let name = self.name()?;
                lhs = if self.take("(") {
                    self.call(name, vec![lhs], depth)?
                } else {
                    Expr::Property(Box::new(lhs), name)
                };
                continue;
            }
            let prec = match self.peek() {
                "<" | ">" => 1,
                "+" | "-" => 2,
                "*" | "/" | "%" => 3,
                _ => break,
            };
            if prec < min {
                break;
            }
            let op = self.peek().as_bytes()[0] as char;
            self.pos += 1;
            let rhs = self.expr(prec + 1, depth + 1)?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }
}

fn num(v: &Value) -> Result<f64, String> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| "Expected a finite number".into())
}
fn text(v: &Value) -> Result<&str, String> {
    v.as_str()
        .ok_or_else(|| "Expected a string in double quotes".into())
}
fn color(v: &Value) -> Result<u32, String> {
    let s = text(v)?
        .strip_prefix('#')
        .ok_or("Use #RRGGBB or #AARRGGBB")?;
    let c = u32::from_str_radix(s, 16).map_err(|_| "Invalid hex color")?;
    match s.len() {
        6 => Ok(0xff000000 | c),
        8 => Ok(c),
        _ => Err("Use #RRGGBB or #AARRGGBB".into()),
    }
}

struct Session<'a> {
    interactive: bool,
    board: &'a mut BoardApi,
    vars: BTreeMap<String, Value>,
    functions: BTreeMap<String, Arc<Function>>,
    stack: Vec<String>,
    returned: Option<Value>,
    output: Vec<String>,
    last: Value,
    budget: usize,
    steps: usize,
}

impl Session<'_> {
    fn spend(&mut self) -> Result<(), String> {
        self.budget = self
            .budget
            .checked_sub(1)
            .ok_or("Scene exceeded the instruction limit")?;
        Ok(())
    }
    fn element(&self, id: &Value) -> Result<Element, String> {
        let target: Target =
            serde_json::from_value(id.clone()).map_err(|_| "Expected a shape ID or @name")?;
        self.board.element(target.resolve(self.board)?)
    }
    fn send(&mut self, v: Value) -> Result<Value, String> {
        let cmd: BoardCommand = serde_json::from_value(v).map_err(|e| e.to_string())?;
        if !(permitted(&cmd) || self.interactive && activity::interactive(&cmd)) {
            return Err("This command is unavailable in scene code".into());
        }
        self.steps += 1;
        if self.steps > 1024 {
            return Err("Use at most 1024 board operations per submission".into());
        }
        self.board.execute(cmd)
    }
    fn expr(&mut self, e: &Expr) -> Result<Value, String> {
        self.spend()?;
        match e {
            Expr::Literal(v) => Ok(v.clone()),
            Expr::Var(name) => self
                .vars
                .get(name)
                .cloned()
                .ok_or_else(|| format!("Unknown variable {name}")),
            Expr::Property(id, key) => {
                let id = self.expr(id)?;
                if let Value::Object(object) = &id {
                    return object
                        .get(key)
                        .cloned()
                        .ok_or_else(|| format!("Unknown field {key}"));
                }
                if let Value::Array(values) = &id
                    && key == "length"
                {
                    return Ok(json!(values.len()));
                }
                let element = self.element(&id)?;
                let b = element.bounds;
                Ok(match key.as_str() {
                    "x" => json!(b.min.x),
                    "y" => json!(b.min.y),
                    "width" => json!(b.size().width),
                    "height" => json!(b.size().height),
                    "angle" => json!(element.rotation.to_degrees()),
                    "id" => json!(element.id),
                    "text" => json!(element.text),
                    "fill" => json!(format!("#{:08X}", element.color)),
                    _ => return Err(format!("Unknown property {key}")),
                })
            }
            Expr::Binary(op, x, y) => {
                let a = self.expr(x)?;
                let b = self.expr(y)?;
                if *op == '+' && (a.is_string() || b.is_string()) {
                    let s = format!("{}{}", display(&a), display(&b));
                    if s.len() > 8192 {
                        return Err("String exceeds 8 KiB".into());
                    }
                    return Ok(json!(s));
                }
                let (a, b) = (num(&a)?, num(&b)?);
                let result = match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    '%' => a % b,
                    '<' => return Ok(json!(a < b)),
                    '>' => return Ok(json!(a > b)),
                    _ => return Err("Unknown operator".into()),
                };
                if !result.is_finite() {
                    return Err("Arithmetic result is not finite".into());
                }
                Ok(json!(result))
            }
            Expr::Call(name, args) => {
                let args = args
                    .iter()
                    .map(|a| self.expr(a))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call(name, &args)
            }
        }
    }
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        if let Some(function) = self.functions.get(name).cloned() {
            if function.params.len() != args.len() {
                return Err(format!(
                    "Expected {} arguments to {name}",
                    function.params.len()
                ));
            }
            if self.stack.len() >= 8 || self.stack.iter().any(|n| n == name) {
                return Err("Scene functions allow eight nested calls and no recursion".into());
            }
            self.stack.push(name.to_owned());
            let outer = self.vars.clone();
            self.vars
                .extend(function.params.iter().cloned().zip(args.iter().cloned()));
            self.block(&function.body)?;
            self.vars = outer;
            self.stack.pop();
            return Ok(self.returned.take().unwrap_or(Value::Null));
        }
        match (name, args) {
            ("workspace", []) if self.interactive => Ok(self.board.workspace_state()),
            ("workspace", [action]) if self.interactive => {
                self.send(json!({"op":"workspace","action":action}))
            }
            ("board", []) if self.interactive => self.send(json!({"op":"export","format":"json"})),
            ("read", []) if self.interactive => self.send(json!({"op":"read"})),
            ("at", [Value::Array(items), index]) => {
                let i = index
                    .as_u64()
                    .and_then(|i| usize::try_from(i).ok())
                    .ok_or("Expected a nonnegative array index")?;
                items
                    .get(i)
                    .cloned()
                    .ok_or_else(|| "Index outside list".to_owned())
            }
            ("rename", [s]) if self.interactive => {
                self.send(json!({"op":"rename","title":text(s)?}))
            }
            ("panel", []) if self.interactive => self.send(json!({"op":"panel","tab":null})),
            ("panel", [s]) if self.interactive => self.send(json!({"op":"panel","tab":text(s)?})),
            ("tool", [s]) => self.send(json!({"op":"toolbar","command":{"Tool":text(s)?}})),
            ("mandelbrot", []) => Ok(self.send(json!({"op":"create_mandelbrot"}))?["id"].clone()),
            ("plant", [species, rest @ ..]) if rest.len() <= 1 => {
                let mut recipe = e6_editor::botany::species(text(species)?)?.recipe();
                if let Some(mode) = rest.first() {
                    recipe.growth = match text(mode)? {
                        "growth" => true,
                        "wind" => false,
                        _ => return Err("Use growth or wind".into()),
                    };
                }
                Ok(self.send(json!({"op":"create_plant","recipe":recipe}))?["id"].clone())
            }
            ("rect" | "ellipse" | "sticky" | "frame" | "text", [x, y, w, h, rest @ ..])
                if rest.len() <= 2 =>
            {
                let (x, y, w, h) = (num(x)?, num(y)?, num(w)?, num(h)?);
                if w <= 0. || h <= 0. {
                    return Err("Use positive width and height".into());
                }
                let kind = match name {
                    "rect" => "Rect",
                    "ellipse" => "Ellipse",
                    "frame" => "Frame",
                    "text" => "Text",
                    _ => "Sticky",
                };
                let mut v = json!({"op":"create","kind":kind,"bounds":{"min":{"x":x,"y":y},"max":{"x":x+w,"y":y+h}}});
                if matches!(name, "rect" | "ellipse") {
                    v["diagram"] = json!({"form":if name=="rect"{"Rectangle"}else{"Ellipse"}});
                }
                if let Some(first) = rest.first() {
                    if matches!(name, "text" | "sticky" | "frame") {
                        v["text"] = json!(text(first)?);
                        if let Some(fill) = rest.get(1) {
                            v["fill"] = json!(color(fill)?)
                        }
                    } else {
                        v["fill"] = json!(color(first)?);
                        if let Some(label) = rest.get(1) {
                            v["text"] = json!(text(label)?)
                        }
                    }
                }
                Ok(self.send(v)?["id"].clone())
            }
            ("bezier", [x, y, ax, ay, bx, by, ex, ey, c, width]) => {
                let points =
                    [(x, y), (ax, ay), (bx, by), (ex, ey)].map(|(x, y)| -> Result<Point, String> {
                        Ok(Point::new(num(x)? as f32, num(y)? as f32))
                    });
                let points = points.into_iter().collect::<Result<Vec<_>, _>>()?;
                let mut bounds = Aabb::from_points(&points).ok_or("Missing Bézier points")?;
                bounds.max.x = bounds.max.x.max(bounds.min.x + 1.);
                bounds.max.y = bounds.max.y.max(bounds.min.y + 1.);
                Ok(self.send(json!({"op":"create","kind":"Stroke","bounds":bounds,"points":points,
                "diagram":{"stroke_curve":"Bezier"},"stroke":{"color":color(c)?,"width":num(width)?}}))?["id"].clone())
            }
            ("effect", [id, preset]) => Ok(self
                .send(json!({"op":"create_shader","id":id,"effect":text(preset)?}))?["id"]
                .clone()),
            ("smooth" | "unsmooth", [id]) => {
                let e = self.element(id)?;
                if e.kind != ElementKind::Stroke
                    || e.points.len() < 3
                    || e.diagram.stroke_curve == e6_scene::StrokeCurve::Bezier
                {
                    return Err("Choose a freehand path with three or more samples".into());
                }
                let curve = if name == "smooth" {
                    e6_scene::StrokeCurve::Smooth
                } else {
                    e6_scene::StrokeCurve::Polyline
                };
                self.send(json!({"op":"style","id":id,"stroke_curve":curve}))?;
                Ok(id.clone())
            }
            ("line", [x1, y1, x2, y2, c, width]) => {
                let (x1, y1, x2, y2) = (num(x1)?, num(y1)?, num(x2)?, num(y2)?);
                if x1 == x2 && y1 == y2 {
                    return Err("Use two distinct endpoints".into());
                }
                let min = Point::new(x1.min(x2) as f32, y1.min(y2) as f32);
                let bounds = Aabb::from_min_size(
                    min,
                    Size::new(
                        (x1 - x2).abs().max(1.) as f32,
                        (y1 - y2).abs().max(1.) as f32,
                    ),
                );
                Ok(self.send(json!({"op":"create","kind":"Stroke","bounds":bounds,
                    "points":[{"x":x1,"y":y1},{"x":x2,"y":y2}],"stroke":{"color":color(c)?,"width":num(width)?}}))?["id"].clone())
            }
            ("grid", [rows, columns, gap]) => {
                let integer = |v: &Value| -> Result<u32, String> {
                    let n = num(v)?;
                    if n.fract() != 0. || !(0. ..=65535.).contains(&n) {
                        return Err("Expected a non-negative integer up to 65535".into());
                    }
                    Ok(n as u32)
                };
                self.send(json!({"op":"toolbar","command":{"Grid":{"rows":integer(rows)?,"columns":integer(columns)?,"gap":integer(gap)?}}}))?;
                Ok(Value::Null)
            }
            ("animate", [stage, id, dx, dy, degrees, ms]) => {
                let frame = self.element(stage)?;
                if frame.kind != ElementKind::Frame {
                    return Err("Animate needs a scene frame".into());
                }
                if !frame.script.is_empty() {
                    return Err("This scene already has code. Edit it in the timeline or use script() to replace it".into());
                }
                let object = self.element(id)?;
                let duration = num(ms)?;
                if duration.fract() != 0. || !(1. ..=600000.).contains(&duration) {
                    return Err("Use 1 to 600000 milliseconds".into());
                }
                let source = format!(
                    "frame {}\nloop once\nobject {}\nat 0 1 0 0 0\nat {} 1 {} {} {} smooth",
                    frame.id.raw(),
                    object.id.raw(),
                    duration,
                    num(degrees)?,
                    num(dx)? / f64::from(frame.bounds.size().width),
                    num(dy)? / f64::from(frame.bounds.size().height)
                );
                self.send(json!({"op":"set_script","id":frame.id,"source":source}))?;
                Ok(stage.clone())
            }
            ("play", [stage]) => {
                let frame = self.element(stage)?;
                self.send(json!({"op":"preview_script","source":frame.script}))?;
                Ok(stage.clone())
            }
            ("get", [id]) => Ok(json!(self.element(id)?.id)),
            ("selected", []) => self
                .board
                .selection
                .iter()
                .next()
                .map(|id| json!(id))
                .ok_or_else(|| "Select a shape first".into()),
            ("select", ids) => {
                Ok(self.send(json!({"op":"select","ids":ids}))?["selection"].clone())
            }
            ("view", [x, y, zoom]) => {
                self.send(json!({"op":"view","center":{"x":num(x)?,"y":num(y)?},"zoom":num(zoom)?}))
            }
            ("move", [dx, dy]) => self.send(json!({"op":"move","dx":num(dx)?,"dy":num(dy)?})),
            ("rotate", [angle]) => {
                self.send(json!({"op":"toolbar","command":{"Rotate":num(angle)?.to_radians()}}))
            }
            ("fill" | "lineColor", [value]) => {
                let key = if name == "fill" {
                    "FillColor"
                } else {
                    "LineColor"
                };
                self.send(json!({"op":"toolbar","command":{(key):color(value)?}}))
            }
            ("move", [id, dx, dy]) => {
                self.send(json!({"op":"select","ids":[id]}))?;
                self.send(json!({"op":"move","dx":num(dx)?,"dy":num(dy)?}))?;
                Ok(id.clone())
            }
            ("resize", [id, width, height]) => {
                let min = self.element(id)?.bounds.min;
                self.send(json!({"op":"geometry","id":id,"bounds":{"min":min,
                    "max":{"x":f64::from(min.x)+num(width)?,"y":f64::from(min.y)+num(height)?}}}))?;
                Ok(id.clone())
            }
            ("fill", [id, c]) => {
                self.send(json!({"op":"style","id":id,"fill":color(c)?}))?;
                Ok(id.clone())
            }
            ("stroke", [id, c, width]) => {
                self.send(
                    json!({"op":"style","id":id,"stroke":{"color":color(c)?,"width":num(width)?}}),
                )?;
                Ok(id.clone())
            }
            ("label" | "script", [id, s]) => {
                let v = if name == "label" {
                    json!({"op":"label","id":id,"text":text(s)?})
                } else {
                    json!({"op":"set_script","id":id,"source":text(s)?})
                };
                self.send(v)?;
                Ok(id.clone())
            }
            ("rotate", [id, _]) | ("pivot", [id, _, _]) | ("remove", [id]) => {
                let action = match name {
                    "rotate" => json!({"Rotate":num(&args[1])?.to_radians()}),
                    "pivot" => json!({"Pivot":{"x":num(&args[1])?,"y":num(&args[2])?}}),
                    _ => json!("Delete"),
                };
                self.send(json!({"op":"select","ids":[id]}))?;
                self.send(json!({"op":"toolbar","command":action}))?;
                Ok(id.clone())
            }
            ("align", [mode]) | ("merge", [mode]) => {
                let command = if name == "align" {
                    json!({"Align":text(mode)?})
                } else {
                    json!({"MergeShapes":text(mode)?})
                };
                let result = self.send(json!({"op":"toolbar","command":command}))?;
                Ok(result["selection"][0].clone())
            }
            ("group" | "ungroup" | "split" | "flipX" | "flipY", []) => {
                let command = match name {
                    "group" => "Group",
                    "ungroup" => "Ungroup",
                    "split" => "SplitShapes",
                    "flipX" => "FlipHorizontal",
                    _ => "FlipVertical",
                };
                Ok(self.send(json!({"op":"toolbar","command":command}))?["selection"].clone())
            }
            ("print", [v]) => {
                if self.output.len() >= 100 {
                    return Err("Print at most 100 results".into());
                }
                self.output.push(display(v));
                Ok(v.clone())
            }
            ("command", [s]) => {
                let v = if s.is_object() {
                    s.clone()
                } else {
                    serde_json::from_str(text(s)?).map_err(|e| e.to_string())?
                };
                let result = self.send(v)?;
                Ok(result.get("id").cloned().unwrap_or(result))
            }
            _ => Err(format!("Unknown function or wrong arguments for {name}")),
        }
    }
    fn block(&mut self, body: &[(usize, Statement)]) -> Result<(), String> {
        for (line, stmt) in body {
            self.spend()?;
            let mut perform = || -> Result<(), String> {
                match stmt {
                    Statement::Function(name, body) => {
                        self.functions.insert(name.clone(), body.clone());
                        if self.functions.len() > 32 {
                            return Err("Use at most 32 scene functions".into());
                        }
                        self.last = json!(format!("function {name}"));
                    }
                    Statement::Return(expr) => {
                        if self.stack.is_empty() {
                            return Err("Return belongs inside a function".into());
                        }
                        self.returned = Some(self.expr(expr)?);
                    }
                    Statement::Eval(binding, expr) => {
                        let v = self.expr(expr)?;
                        if let Some((name, declare)) = binding {
                            if !declare && !self.vars.contains_key(name) {
                                return Err(format!("Use let to define {name}"));
                            }
                            self.vars.insert(name.clone(), v.clone());
                            if self.vars.len() > 128 {
                                return Err("Use at most 128 variables".into());
                            }
                        }
                        self.last = v;
                    }
                    Statement::Repeat(expr, body) => {
                        let n = num(&self.expr(expr)?)?;
                        if n.fract() != 0. || !(1. ..=256.).contains(&n) {
                            return Err("Repeat a whole number from 1 to 256".into());
                        }
                        let old = self.vars.remove("i");
                        for i in 0..n as u32 {
                            self.spend()?;
                            self.vars.insert("i".into(), json!(i));
                            self.block(body)?;
                            if self.returned.is_some() {
                                break;
                            }
                        }
                        if let Some(old) = old {
                            self.vars.insert("i".into(), old);
                        } else {
                            self.vars.remove("i");
                        }
                    }
                    Statement::If(expr, body) => {
                        if self
                            .expr(expr)?
                            .as_bool()
                            .ok_or("Use < or > for a condition")?
                        {
                            self.block(body)?
                        }
                    }
                }
                Ok(())
            };
            perform().map_err(|e| format!("Line {line} · {e}"))?;
            if self.returned.is_some() {
                break;
            }
        }
        Ok(())
    }
}

fn display(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

pub(super) fn evaluate(
    board: &mut BoardApi,
    source: &str,
    vars: Scope,
    interactive: bool,
    run: bool,
) -> Result<(Scope, Value), String> {
    let mut parser = Parser::new(source)?;
    let program = parser
        .block(0)
        .map_err(|e| format!("Line {} · {e}", parser.line()))?;
    if program.is_empty() || !parser.peek().is_empty() {
        return Err(format!("Line {} · Expected a statement", parser.line()));
    }
    let mut session = Session {
        interactive,
        board,
        vars: vars.values,
        functions: vars.functions,
        stack: Vec::new(),
        returned: None,
        output: vec![],
        last: Value::Null,
        budget: 16384,
        steps: 0,
    };
    // A snapshot has no local undo stack. Explicit REPL history operations
    // are boundaries: preflight each following block against its actual input.
    let mut start = 0;
    for end in 0..=program.len() {
        let history = match program.get(end) {
            Some((_, Statement::Eval(None, Expr::Call(name, args))))
                if interactive && args.is_empty() && name == "undo" =>
            {
                Some(HudCommand::Undo)
            }
            Some((_, Statement::Eval(None, Expr::Call(name, args))))
                if interactive && args.is_empty() && name == "redo" =>
            {
                Some(HudCommand::Redo)
            }
            None => None,
            _ => continue,
        };
        if end > start {
            let block = &program[start..end];
            let mut board = session.board.trial()?;
            let mut trial = Session {
                board: &mut board,
                interactive,
                vars: session.vars.clone(),
                functions: session.functions.clone(),
                output: session.output.clone(),
                last: Value::Null,
                stack: Vec::new(),
                returned: None,
                budget: session.budget,
                steps: session.steps,
            };
            trial.block(block)?;
            if run {
                session.block(block)?;
            } else {
                session.last = trial.last;
                session.output = trial.output;
                session.steps = trial.steps;
            }
        }
        if let Some(command) = history {
            session.spend()?;
            session.steps += 1;
            if session.steps > 1024 {
                return Err("Use at most 1024 board operations per submission".into());
            }
            session.last = session.board.execute(BoardCommand::Toolbar { command })?;
        }
        start = end + 1;
    }
    Ok((
        Scope {
            values: session.vars,
            functions: session.functions,
        },
        json!({"value":session.last,"output":session.output,"steps":session.steps}),
    ))
}
