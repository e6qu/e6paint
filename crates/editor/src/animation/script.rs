//! Each instruction is one line. The only control flow is a bounded repeat.
//! IDs are parsed as integers separately from numeric expressions.
use super::*;
use std::collections::BTreeMap;

pub const CURVES: [(&str, Easing); 5] = [
    ("smooth", Easing::Smooth),
    ("linear", Easing::Linear),
    ("in", Easing::EaseIn),
    ("out", Easing::EaseOut),
    ("hold", Easing::Hold),
];

impl Timeline {
    pub fn source(&self) -> String {
        let mut out = format!("frame {}\nloop {}\n", self.frame.raw(), self.mode.name());
        if let Some(id) = self.next {
            out.push_str(&format!("next {}\n", id.raw()))
        }
        for t in &self.tracks {
            out.push_str(&t.object.map_or_else(
                || "\ncamera\n".into(),
                |id| format!("\nobject {}\n", id.raw()),
            ));
            for k in &t.keys {
                let curve = match k.easing {
                    Easing::Linear => "linear",
                    Easing::Smooth => "smooth",
                    Easing::EaseIn => "in",
                    Easing::EaseOut => "out",
                    Easing::Hold => "hold",
                };
                let skew = if k.shear == 0. {
                    String::new()
                } else {
                    format!(" shear {}", k.shear)
                };
                out.push_str(&format!(
                    "at {} {} {} {} {} {curve}{skew}\n",
                    k.ms, k.scale, k.turn, k.offset.x, k.offset.y
                ));
            }
        }
        out
    }
}

pub fn remap(source: &str, lookup: impl Fn(ElementId) -> Option<ElementId>) -> String {
    let mut out = String::new();
    for line in source.split_inclusive('\n') {
        let mut words = line
            .split('#')
            .next()
            .into_iter()
            .flat_map(str::split_whitespace);
        if matches!(words.next(), Some("frame" | "object" | "next"))
            && let Some(number) = words.next()
            && let Ok(id) = number.parse::<u64>()
            && let Some(new) = lookup(ElementId::from_raw(id))
        {
            out.push_str(&line.replacen(number, &new.raw().to_string(), 1));
        } else {
            out.push_str(line)
        }
    }
    out
}

pub fn parse(source: &str) -> Result<Timeline, String> {
    if source.len() > 32768 {
        return Err("Keep scripts under 32 KiB".into());
    }
    let mut stage = None;
    let mut tracks: Vec<Track> = Vec::new();
    let mut mode = Mode::Once;
    let mut next = None;
    let mut vars = BTreeMap::new();
    let mut repeat = None;
    let mut count = 0;
    let id = |s: &str| {
        s.parse::<u64>()
            .map(ElementId::from_raw)
            .map_err(|_| "Expected an element ID".to_string())
    };
    let lines = source.lines().collect::<Vec<_>>();
    let mut pc = 0;
    let mut budget = 4096;
    while let Some(line) = lines.get(pc) {
        pc += 1;
        if budget == 0 {
            return Err("Program exceeds 4096 instructions".into());
        }
        budget -= 1;
        let line_num = pc;
        let words = line
            .split('#')
            .next()
            .into_iter()
            .flat_map(str::split_whitespace)
            .collect::<Vec<_>>();
        let mut run = || -> Result<(), String> {
            let value = |s: &str| eval(s, &vars, 0);
            let time = |s: &str| -> Result<u32, String> {
                let n = value(s)?;
                if !(0.0..=600000.).contains(&n) || n.fract() != 0. {
                    return Err("Use whole milliseconds from 0 to 600000".into());
                }
                Ok(n as u32)
            };
            match words.as_slice() {
                [] => {}
                ["frame", n] if stage.is_none() => stage = Some(id(n)?),
                ["loop", name] => {
                    mode = Mode::ALL
                        .into_iter()
                        .find(|m| m.name() == *name)
                        .ok_or("Use once, repeat, pingpong, dive or out")?
                }
                ["next", n] => next = Some(id(n)?),
                ["camera"] | ["object", _] => {
                    let object = words.get(1).map(|s| id(s)).transpose()?;
                    if tracks.len() >= 32 {
                        return Err("Use at most 32 tracks".into());
                    }
                    if tracks.iter().any(|t| t.object == object) {
                        return Err("Track already defined".into());
                    }
                    tracks.push(Track {
                        object,
                        keys: vec![],
                    });
                }
                ["let", name, expr]
                    if *name != "i"
                        && name.starts_with(|c: char| c.is_ascii_alphabetic())
                        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') =>
                {
                    let v = value(expr)?;
                    vars.insert(*name, v);
                }
                ["repeat", n] if repeat.is_none() => {
                    let n = time(n)?;
                    if !(1..=256).contains(&n) {
                        return Err("Repeat count must be 1–256".into());
                    }
                    vars.insert("i", 0.);
                    repeat = Some((pc, n, 0));
                }
                ["end"] => {
                    let (start, n, i) = repeat.take().ok_or("Unexpected end")?;
                    if i + 1 < n {
                        pc = start;
                        repeat = Some((start, n, i + 1));
                        vars.insert("i", (i + 1) as f32);
                    } else {
                        vars.remove("i");
                    }
                }
                [op @ ("at" | "after"), ms, scale, turn, x, y, tail @ ..] => {
                    let t = tracks
                        .last_mut()
                        .ok_or("Start a camera or object track first")?;
                    let (tail, shear) = match tail {
                        [prefix @ .., "shear", n] => {
                            if t.object.is_some() {
                                return Err("Shear is a camera action".into());
                            }
                            (prefix, value(n)?)
                        }
                        _ => (tail, 0.),
                    };
                    let easing = match tail {
                        [] => Easing::Smooth,
                        [curve] => {
                            CURVES
                                .into_iter()
                                .find(|(name, _)| name == curve)
                                .ok_or("Use smooth, linear, in, out or hold")?
                                .1
                        }
                        _ => return Err("Only one curve per key".into()),
                    };
                    let prior = t.keys.last().map_or(0, |k| k.ms);
                    let ms = time(ms)? + if *op == "after" { prior } else { 0 };
                    if !t.keys.is_empty() && ms <= prior {
                        return Err("Key times must increase on each track".into());
                    }
                    let k = Key {
                        ms,
                        scale: value(scale)?,
                        turn: value(turn)?,
                        shear,
                        offset: Point::new(value(x)?, value(y)?),
                        easing,
                    };
                    if !k.valid() {
                        return Err(
                            "Check time, scale (0.01–64), turn (±36000°) offsets (±8) and shear (±2)".into(),
                        );
                    }
                    count += 1;
                    if count > 512 {
                        return Err("Use at most 512 keys".into());
                    }
                    t.keys.push(k);
                }
                _ => {
                    return Err(
                        "Expected frame, loop, next, camera, object, at, after, let, repeat or end"
                            .into(),
                    );
                }
            }
            Ok(())
        };

        run().map_err(|e| format!("Line {line_num} · {e}"))?;
    }
    if repeat.is_some() {
        return Err("Close repeat with end".into());
    }
    if tracks.is_empty() || tracks.iter().any(|t| t.keys.is_empty()) {
        return Err("Add a key on every track".into());
    }
    let clip = Timeline {
        frame: stage.ok_or("Specify a frame ID")?,
        tracks,
        mode,
        next,
    };
    Ok(clip)
}

pub fn compile(source: &str) -> Result<Timeline, String> {
    let clip = parse(source)?;
    let mode = clip.mode;
    let d = clip.duration();
    if d < 100 && (mode != Mode::Once || clip.next.is_some()) {
        return Err("Loops and links need at least 100 ms".into());
    }
    if clip.next.is_some() && mode != Mode::Once {
        return Err("Use loop once before linking to another slide".into());
    }
    if mode.recursive() {
        let a = clip.camera(0);
        let b = clip.camera(d);
        if a.shear != 0.
            || b.shear != 0.
            || a.scale != 1.
            || a.offset != Point::ZERO
            || a.turn != 0.
            || b.scale < 2.
            || b.turn % 360. != 0.
            || b.offset.x.abs().max(b.offset.y.abs()) > 0.5 - 0.5 / b.scale
        {
            return Err(
                "Dive and out start at fit and end inside the frame at 2× or more with whole turns and zero end shear"
                    .into(),
            );
        }
    }
    Ok(clip)
}

// Arithmetic is deliberately small. Bound recursion and token width even for
// malformed expressions arriving via collaboration.
fn eval(s: &str, vars: &BTreeMap<&str, f32>, depth: u8) -> Result<f32, String> {
    if depth > 16 || s.len() > 128 || s.is_empty() || !s.is_ascii() {
        return Err("Invalid or overly complex expression".into());
    }
    let sub = |e: &str| eval(e, vars, depth + 1);
    let checked = |x: f32| {
        if x.is_finite() {
            Ok(x)
        } else {
            Err("Expected a finite number".to_owned())
        }
    };
    if let Ok(v) = s.parse::<f32>() {
        return checked(v);
    }
    if let Some(v) = vars.get(s) {
        return Ok(*v);
    }
    for ops in [b"+-", b"*/"] {
        let mut nesting = 0;
        for (i, &c) in s.as_bytes().iter().enumerate().rev() {
            if c == b')' {
                nesting += 1
            }
            if c == b'(' {
                nesting -= 1
            }
            if nesting == 0 && ops.contains(&c) && i > 0 && !b"+-*/".contains(&s.as_bytes()[i - 1])
            {
                let (a, b) = (sub(&s[..i])?, sub(&s[i + 1..])?);
                return checked(match c {
                    b'+' => a + b,
                    b'-' => a - b,
                    b'*' => a * b,
                    _ => a / b,
                });
            }
        }
    }
    if let Some(n) = s.strip_prefix('-') {
        return Ok(-sub(n)?);
    }
    if let Some((fun, arg)) = s.strip_suffix(')').and_then(|v| v.split_once('(')) {
        let x = sub(arg)?;
        return match fun {
            "" => Ok(x),
            "sin" => Ok(x.to_radians().sin()),
            "cos" => Ok(x.to_radians().cos()),
            _ => Err(format!("Unknown function {fun}")),
        };
    }
    Err(format!("Unknown number or variable {s}"))
}
