//! Each instruction is one line. The only control flow is a bounded repeat.
//! IDs are parsed as integers separately from numeric expressions.
use super::*;
use crate::catalog::planets::{FlightSettings, Readout, SurveyView, World};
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
        for (ms, event) in &self.events {
            out.push_str(&match event {
                Action::Locator(on) => format!("locator {ms} {}\n", if *on { "on" } else { "off" }),
                Action::Caption(label) => format!("caption {ms} {label}\n"),
                Action::Cue(label) => format!("cue {ms} {label}\n"),
                Action::Text(id,text) if text.is_empty() => format!("cleartext {} {ms}\n", id.raw()),
                Action::Text(id,text) if text.contains('#') || text.split_whitespace().collect::<Vec<_>>().join(" ")!=*text =>
                    format!("texthex {} {ms} {}\n",id.raw(),hex::encode(text)),
                Action::Text(id, text) => format!("text {} {ms} {text}\n", id.raw()),
                Action::Outline(id,c,width)=>format!("outline {} {ms} {c:08X} {width}\n",id.raw()),
                Action::Grow(id,birth,duration,wind)=>format!("grow {} {birth} {duration} {wind}\n",id.raw()),
                Action::Mirror(id,x,y)=>format!("mirror {} {ms} {} {}\n",id.raw(),u8::from(*x),u8::from(*y)),
                Action::Visible(id, v) => {
                    format!("{} {} {ms}\n", if *v { "show" } else { "hide" }, id.raw())
                }
                Action::Timer {
                    target,
                    end,
                    from,
                    to,
                } => format!("timer {} {ms} {end} {from} {to}\n", target.raw()),
                Action::Shader {
                    target,
                    end,
                    program,
                } => format!(
                    "shader {} {ms} {end}\n{}\nend\n",
                    target.raw(),
                    program.source
                ),
                Action::Color(id, c) => format!("color {} {ms} {c:08X}\n", id.raw()),
                Action::Instrument {target, end, from, to, instrument} => match instrument {
                    Instrument::Survey {world, view, settings} => format!(
                        "survey id={} world={} view={} start={ms} end={end} from={from} to={to} payload={} dry={} power={} exhaust={}\n",
                        target.raw(), world.name(), view.name(), settings.payload_kg,
                        settings.dry_fraction, settings.power_kw, settings.exhaust_kms),
                    Instrument::Flight {world, readout, settings} => format!(
                        "flight id={} world={} field={} start={ms} end={end} from={from} to={to} payload={} dry={} power={} exhaust={}\n",
                        target.raw(), world.name(), readout.name(), settings.payload_kg,
                        settings.dry_fraction, settings.power_kw, settings.exhaust_kms),
                },
            });
        }
        for t in &self.tracks {
            match t.object {
                None => out.push_str("\ncamera\n"),
                Some(id) if t.members.is_empty() => {
                    out.push_str(&format!("\nobject {}\n", id.raw()))
                }
                Some(_) => {
                    out.push_str("\ngroup");
                    for id in t.objects() {
                        out.push_str(&format!(" {}", id.raw()));
                    }
                    out.push('\n');
                }
            }
            for k in &t.keys {
                let curve = match k.easing {
                    Easing::Linear => "linear",
                    Easing::Smooth => "smooth",
                    Easing::EaseIn => "in",
                    Easing::EaseOut => "out",
                    Easing::Hold => "hold",
                };
                let skew = if let Some(y) = k.scale_y {
                    format!(" height {y}")
                } else if k.shear == 0. {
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
    rewrite_refs(source, |token, _| {
        let id = ElementId::from_raw(token.parse().ok()?);
        lookup(id).map(|id| id.raw().to_string())
    })
}

/// Translate only reference operands. Keep the author's comments, literal labels,
/// spacing and numeric expressions byte-for-byte, even in unfinished drafts.
pub fn rewrite_refs(source: &str, mut lookup: impl FnMut(&str, usize) -> Option<String>) -> String {
    let mut out = String::new();
    for (index, line) in source.split_inclusive('\n').enumerate() {
        let (code, comment) = line.split_at(line.find('#').unwrap_or(line.len()));
        let mut parts = code.split_whitespace();
        let op = parts.next().unwrap_or_default();
        let named = parts.next().is_some_and(|w| w.contains('='));
        let targets = matches!(
            op,
            "frame"
                | "object"
                | "next"
                | "text"
                | "hide"
                | "show"
                | "color"
                | "outline"
                | "grow"
                | "mirror"
                | "cleartext"
                | "texthex"
                | "shader"
                | "survey"
                | "flight"
                | "timer"
                | "group"
                | "position"
        );
        let mut ordinal = 0;
        let mut literal = false;
        for word in code.split_inclusive(char::is_whitespace) {
            let token = word.trim_end();
            if token.is_empty() {
                out.push_str(word);
                continue;
            }
            ordinal += 1;
            literal |= named && token.starts_with("words=");
            let operand = if !targets || literal || ordinal == 1 {
                None
            } else if named {
                token.strip_prefix(if op == "group" { "ids=" } else { "id=" })
            } else {
                (ordinal == 2 || op == "group").then_some(token)
            };
            if let Some(value) = operand {
                out.push_str(&token[..token.len() - value.len()]);
                for (i, part) in value.split(',').enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    if let Some(new) = lookup(part, index + 1) {
                        out.push_str(&new);
                    } else {
                        out.push_str(part);
                    }
                }
                out.push_str(&word[token.len()..]);
            } else {
                out.push_str(word);
            }
        }
        out.push_str(comment);
    }
    out
}

/// Bind names before validation and storage. Duplicate names can arrive
/// concurrently from peers and must never select an arbitrary object.
pub fn resolve(source: &str, elements: &[Element]) -> Result<String, String> {
    if source.len() > 32768 {
        return Err("Keep scripts under 32 KiB".into());
    }
    if !source.contains('@') {
        return Ok(source.to_owned());
    }
    let mut names = BTreeMap::new();
    for e in elements {
        names
            .entry(e.reference())
            .and_modify(|v| *v = None)
            .or_insert(Some(e.id));
    }
    let mut error = None;
    let bound = rewrite_refs(source, |word, line| {
        if !word.starts_with('@') || error.is_some() {
            return None;
        }
        match names.get(word) {
            Some(Some(id)) => return Some(id.raw().to_string()),
            Some(None) => {
                error = Some(format!(
                    "Line {line}: {word} matches multiple objects. Rename one in Layers."
                ))
            }
            None => {
                error = Some(format!(
                    "Line {line}: Unknown name {word}. Type @ to choose an object."
                ))
            }
        }
        None
    });
    error.map_or(Ok(bound), Err)
}

pub fn named(source: &str, elements: &[Element]) -> String {
    rewrite_refs(source, |token, _| {
        let raw = token.parse::<u64>().ok()?;
        elements
            .iter()
            .find(|e| e.id.raw() == raw)
            .map(Element::reference)
    })
}

pub fn parse(source: &str) -> Result<Timeline, String> {
    if source.len() > 32768 {
        return Err("Keep scripts under 32 KiB".into());
    }
    let mut stage = None;
    let mut events = Vec::new();
    let mut positions = Vec::new();
    let mut actors = std::collections::BTreeSet::new();
    let mut tracks: Vec<Track> = Vec::new();
    let mut mode = Mode::Once;
    let mut next = None;
    let mut vars = BTreeMap::new();
    let mut repeat = None;
    let mut count = 0;
    let id = |s: &str| {
        s.parse::<u64>()
            .map(ElementId::from_raw)
            .map_err(|_| "Expected an @name or element ID".to_string())
    };
    let lines = source.lines().collect::<Vec<_>>();
    let mut pc = 0;
    let mut budget = 4096;
    let mut labels = 0;
    let mut surfaces = std::collections::BTreeSet::new();
    let mut shader_count = 0;
    let mut instruments = std::collections::BTreeSet::new();
    while let Some(line) = lines.get(pc) {
        pc += 1;
        if budget == 0 {
            return Err("Program exceeds 4096 instructions".into());
        }
        budget -= 1;
        let line_num = pc;
        let tokens = line
            .split('#')
            .next()
            .into_iter()
            .flat_map(str::split_whitespace)
            .collect::<Vec<_>>();
        let words =
            super::parameters::operands(&tokens).map_err(|e| format!("Line {line_num} · {e}"))?;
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
                ["locator", ms, state @ ("on" | "off")] => {
                    events.push((time(ms)?, Action::Locator(*state == "on")))
                }
                ["caption", ms, words @ ..] => {
                    events.push((time(ms)?, Action::Caption(words.join(" "))))
                }
                ["cue", ms, label @ ..] if !label.is_empty() => {
                    let ms = time(ms)?;
                    if events
                        .iter()
                        .any(|(t, a)| *t == ms && matches!(a, Action::Cue(_)))
                    {
                        return Err("Use one cue per timestamp".into());
                    }
                    events.push((ms, Action::Cue(label.join(" "))));
                }
                ["texthex", target, ms, encoded] => {
                    let bytes = hex::decode(encoded).map_err(|_| "Invalid encoded label")?;
                    let label = String::from_utf8(bytes).map_err(|_| "Invalid UTF-8 label")?;
                    events.push((time(ms)?, Action::Text(id(target)?, label)));
                }
                ["grow", target, birth, duration, wind] => {
                    let (id, birth, duration, wind) =
                        (id(target)?, time(birth)?, time(duration)?, value(wind)?);
                    if !(0.0..=1.).contains(&wind)
                        || birth + duration > 600000
                        || (duration == 0 && birth != 0)
                    {
                        return Err("Grow needs wind 0–1 and a valid time span. Use 0 0 for a mature plant.".into());
                    }
                    if events
                        .iter()
                        .any(|(_, a)| matches!(a, Action::Grow(other,..) if *other==id))
                    {
                        return Err("Use one growth event per part".into());
                    }
                    events.push((0, Action::Grow(id, birth, duration, wind)));
                }
                ["mirror", target, ms, x @ ("0" | "1"), y @ ("0" | "1")] => {
                    events.push((time(ms)?, Action::Mirror(id(target)?, *x == "1", *y == "1")));
                }
                ["outline", target, ms, hex, width] => {
                    let width = value(width)?;
                    if !(0. ..=1024.).contains(&width)
                        || hex.len() != 8
                        || !hex.bytes().all(|c| c.is_ascii_hexdigit())
                    {
                        return Err("Use AARRGGBB and a line width from 0 to 1024".into());
                    }
                    let color = u32::from_str_radix(hex, 16).map_err(|_| "Invalid line color")?;
                    events.push((time(ms)?, Action::Outline(id(target)?, color, width)));
                }
                ["cleartext", target, ms] => {
                    events.push((time(ms)?, Action::Text(id(target)?, String::new())));
                }
                ["text", target, ms, label @ ..] if !label.is_empty() => {
                    events.push((time(ms)?, Action::Text(id(target)?, label.join(" "))));
                }
                [op @ ("show" | "hide"), target, ms] => {
                    events.push((time(ms)?, Action::Visible(id(target)?, *op == "show")));
                }
                ["shader", target, start, end] => {
                    let target = id(target)?;
                    let (start, end) = (time(start)?, time(end)?);
                    if start >= end {
                        return Err("Shader end must follow start".into());
                    }
                    surfaces.insert(target);
                    shader_count += 1;
                    if surfaces.len() > 2 || shader_count > 8 {
                        return Err(
                            "Use at most two shader surfaces and eight shader blocks per clip"
                                .into(),
                        );
                    }
                    if events.iter().any(|(t, a)| {
                        *t == start
                            && matches!(a, Action::Shader { target: other, .. } if *other == target)
                    }) {
                        return Err("Use one shader per object at a start time".into());
                    }
                    let mut source = String::new();
                    loop {
                        let line = lines.get(pc).ok_or("Close shader with end")?;
                        pc += 1;
                        let raw = line.split_once('#').map_or(*line, |(s, _)| s);
                        let code = raw.trim();
                        if code == "end" {
                            break;
                        }
                        if !code.is_empty() {
                            source.push_str(raw.trim_end());
                            source.push('\n');
                        }
                    }
                    // Upgrade only the original shipped demo. No function names are reserved.
                    let body = if source.trim() == super::mandelbrot::LEGACY {
                        super::mandelbrot::SOURCE.trim()
                    } else {
                        source.trim()
                    };
                    let program = Shader::compile(body)?;
                    events.push((
                        start,
                        Action::Shader {
                            target,
                            end,
                            program: std::sync::Arc::new(program),
                        },
                    ));
                }
                ["timer", target, start, end, from, to] => {
                    let (start, end) = (time(start)?, time(end)?);
                    let seconds = |n: &str| -> Result<i32, String> {
                        let value = value(n)?;
                        if value.fract() != 0. || value.abs() > 86400. {
                            return Err("Use whole seconds within one day".into());
                        }
                        Ok(value as i32)
                    };
                    if end <= start {
                        return Err("Timer end must follow start".into());
                    }
                    events.push((
                        start,
                        Action::Timer {
                            target: id(target)?,
                            end,
                            from: seconds(from)?,
                            to: seconds(to)?,
                        },
                    ));
                }
                [
                    op @ ("survey" | "flight"),
                    target,
                    world,
                    field,
                    start,
                    end,
                    from,
                    to,
                    payload,
                    dry,
                    power,
                    exhaust,
                ] => {
                    let target = id(target)?;
                    let (start, end) = (time(start)?, time(end)?);
                    if start >= end {
                        return Err("Instrument end must follow start".into());
                    }
                    let world = world.parse::<World>()?;
                    let settings = FlightSettings {
                        payload_kg: value(payload)?,
                        dry_fraction: value(dry)?,
                        power_kw: value(power)?,
                        exhaust_kms: value(exhaust)?,
                    };
                    settings.check(world)?;
                    let instrument = if *op == "survey" {
                        instruments.insert(target);
                        if instruments.len() > 2 {
                            return Err("Use at most two survey surfaces per clip".into());
                        }
                        let view = field.parse::<SurveyView>()?;
                        view.check(world)?;
                        Instrument::Survey {
                            world,
                            view,
                            settings,
                        }
                    } else {
                        Instrument::Flight {
                            world,
                            readout: field.parse::<Readout>()?,
                            settings,
                        }
                    };
                    events.push((
                        start,
                        Action::Instrument {
                            target,
                            end,
                            from: time(from)?,
                            to: time(to)?,
                            instrument,
                        },
                    ));
                }
                ["color", target, ms, hex] => {
                    if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
                        return Err("Use hexadecimal digits".into());
                    }
                    let color =
                        u32::from_str_radix(hex, 16).map_err(|_| "Use RRGGBB or AARRGGBB hex")?;
                    let color = match hex.len() {
                        6 => color | 0xff000000,
                        8 => color,
                        _ => return Err("Use RRGGBB or AARRGGBB hex".into()),
                    };
                    events.push((time(ms)?, Action::Color(id(target)?, color)));
                }
                ["camera"] | ["object", _] | ["group", _, _, ..] => {
                    let object = words.get(1).map(|s| id(s)).transpose()?;
                    if tracks.len() >= 32 {
                        return Err("Use at most 32 tracks".into());
                    }
                    if tracks.iter().any(|t| t.object == object) {
                        return Err("Track already defined".into());
                    }
                    let members = words
                        .iter()
                        .skip(2)
                        .map(|s| id(s))
                        .collect::<Result<Vec<_>, _>>()?;
                    for actor in object.iter().chain(&members) {
                        if !actors.insert(*actor) {
                            return Err(format!(
                                "Object {} already belongs to a track",
                                actor.raw()
                            ));
                        }
                        if actors.len() > 1024 {
                            return Err("Use at most 1024 moving objects".into());
                        }
                    }
                    tracks.push(Track {
                        object,
                        members,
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
                ["position", target, ms, x, y] => {
                    let offset = Point::new(value(x)?, value(y)?);
                    if !(Key {
                        offset,
                        ..Key::ZERO
                    })
                    .valid()
                    {
                        return Err("Position offsets must be between -8 and 8".into());
                    }
                    positions.push((id(target)?, time(ms)?, offset));
                    count += 1;
                }
                ["wait", delay] => {
                    let t = tracks.last_mut().ok_or("Start a track before wait")?;
                    let mut key = t.keys.last().copied().unwrap_or(Key::ZERO);
                    let delay = time(delay)?;
                    key.ms += delay;
                    if delay == 0 || !key.valid() {
                        return Err("Wait must advance the track within 600000 ms".into());
                    }
                    key.easing = Easing::Hold;
                    t.keys.push(key);
                    count += 1;
                }
                [op @ ("at" | "after"), ms, scale, turn, x, y, tail @ ..] => {
                    let t = tracks
                        .last_mut()
                        .ok_or("Start a camera or object track first")?;
                    let (tail, scale_y) = match tail {
                        [prefix @ .., "height", n] if t.object.is_some() => {
                            (prefix, Some(value(n)?))
                        }
                        _ => (tail, None),
                    };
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
                        scale_y,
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
                    t.keys.push(k);
                }
                _ => {
                    return Err("Check track, key, cue or action syntax".into());
                }
            }
            Ok(())
        };

        run().map_err(|e| format!("Line {line_num} · {e}"))?;
        if matches!(
            words.first(),
            Some(&"text" | &"texthex" | &"cue" | &"caption")
        ) {
            labels += line.len();
            if labels > 32768 {
                return Err(format!("Line {line_num} · Expanded labels exceed 32 KiB"));
            }
        }
        if count > 512 || events.len() > 512 {
            return Err(format!(
                "Line {line_num} · Use at most 512 keys and 512 events"
            ));
        }
    }
    if repeat.is_some() {
        return Err("Close repeat with end".into());
    }
    // A paused edit changes a sampled pose after repeat expansion. It never
    // shifts later relative keys or rewrites the author's expressions.
    for (id, ms, offset) in positions {
        let index = if let Some(i) = tracks.iter().position(|t| t.objects().any(|o| o == id)) {
            i
        } else {
            if tracks.len() >= 32 || actors.len() >= 1024 {
                return Err("Use at most 32 tracks and 1024 moving objects".into());
            }
            actors.insert(id);
            tracks.push(Track {
                object: Some(id),
                members: vec![],
                keys: vec![],
            });
            tracks.len() - 1
        };
        let track = &mut tracks[index];
        let key = Key {
            offset,
            ..track.sample(ms)
        };
        match track.keys.binary_search_by_key(&ms, |k| k.ms) {
            Ok(i) => track.keys[i].offset = offset,
            Err(i) => track.keys.insert(i, key),
        }
    }
    // Event-only programs have a stationary camera lane in the visual editor.
    if tracks.is_empty() && !events.is_empty() {
        tracks.push(Track {
            object: None,
            members: Vec::new(),
            keys: vec![Key::ZERO],
        });
    }
    if tracks.is_empty() || tracks.iter().any(|t| t.keys.is_empty()) {
        return Err("Add a key on every track".into());
    }
    events.sort_by_key(|e| e.0);
    let clip = Timeline {
        events,
        frame: stage.ok_or("Start with frame and its @name")?,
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
