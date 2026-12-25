//! Bracketed L-systems expanded in parallel, interpreted into ordinary board
//! geometry. A branch saves its developmental clock as well as its turtle.
use e6_scene::{Aabb, Element, ElementId, ElementKind, Point, Size, appearance::Appearance};
use std::collections::BTreeMap;

pub struct Species {
    pub name: &'static str,
    pub seed: &'static str,
    pub angle: f32,
    pub depth: u8,
    pub petals: u8,
    pub flower: u32,
    pub leaf: u32,
    pub spread: f32,
    pub wood: bool,
}

macro_rules! species {
    ($name:literal,$rules:literal,$angle:literal,$depth:literal,$petals:literal,$flower:literal,$leaf:literal,$spread:literal,$wood:literal) => {
        Species {
            name: $name,
            seed: $rules,
            angle: $angle as f32,
            depth: $depth,
            petals: $petals,
            flower: $flower,
            leaf: $leaf,
            spread: $spread,
            wood: $wood,
        }
    };
}

pub const SPECIES: &[Species] = &[
    species!(
        "English oak",
        "start=FFX\nX=F[+FLX][-FLX]FLX",
        34,
        4,
        0,
        0,
        0x557c31,
        0.64,
        true
    ),
    species!(
        "Silver birch",
        "start=FFX\nX=F[+FLLX]F[-FLX]LX",
        22,
        4,
        0,
        0,
        0x89ad43,
        0.54,
        true
    ),
    species!(
        "Japanese maple",
        "start=FFX\nX=F[++FLX][--FLX][+FLX][-FLX]",
        32,
        3,
        0,
        0,
        0xc84624,
        0.7,
        true
    ),
    species!(
        "Weeping willow",
        "start=FFFX\nX=[+Y][-Y][++Y][--Y]F[+Y][-Y]\nY=F+FL+FL+FL+FL",
        29,
        3,
        0,
        0,
        0x83a942,
        0.21,
        true
    ),
    species!(
        "Norway spruce",
        "start=FX\nX=[++Y][--Y]F!X\nY=FN!FN!FN",
        49,
        7,
        0,
        0,
        0x23614d,
        0.18,
        true
    ),
    species!(
        "Scots pine",
        "start=FFFFX\nX=F[+FNY][-FNY]Y\nY=FN[+FN][-FN]",
        38,
        3,
        0,
        0,
        0x32685a,
        0.16,
        true
    ),
    species!(
        "Apple blossom",
        "start=FFX\nX=F[+FX][-FX]LB",
        32,
        4,
        5,
        0xffd5df,
        0x557f35,
        0.55,
        true
    ),
    species!(
        "Cherry blossom",
        "start=FFX\nX=F[+FBX][-FBX]F[+B][-B]",
        33,
        3,
        5,
        0xfa98bd,
        0x8caa60,
        0.41,
        true
    ),
    species!(
        "Southern magnolia",
        "start=FFX\nX=FL[+FLX][-FLX]B",
        41,
        3,
        8,
        0xfff4ee,
        0x2d6744,
        0.52,
        true
    ),
    species!(
        "Coconut palm",
        "start=FF-F+FFX\nX=[+Y][-Y][++Y][--Y][+++Y][---Y]\nY=FNFN+FN+FN+FN",
        25,
        3,
        0,
        0,
        0x498c43,
        0.23,
        true
    ),
    species!(
        "Sunflower",
        "start=F[+L]F[-L]F[+L]FFB",
        47,
        2,
        24,
        0xffb400,
        0x497e32,
        0.67,
        false
    ),
    species!(
        "Oxeye daisy",
        "start=F[+L]F[-L]FFB",
        38,
        2,
        18,
        0xfffdf4,
        0x417747,
        0.28,
        false
    ),
    species!(
        "Corn poppy",
        "start=FLF[+FFB]F-FB",
        23,
        2,
        4,
        0xeb3421,
        0x6a8542,
        0.39,
        false
    ),
    species!(
        "Wild rose",
        "start=F[-FLB]FL[+FLB]FB",
        35,
        2,
        5,
        0xe85285,
        0x346342,
        0.54,
        false
    ),
    species!(
        "Purple coneflower",
        "start=F[+L]F[-L][+FFB]FFF B",
        29,
        2,
        14,
        0xc45699,
        0x487944,
        0.31,
        false
    ),
    species!(
        "Buttercup",
        "start=F[-FLB]F[+FB]F-LFB",
        39,
        2,
        5,
        0xffc314,
        0x74a539,
        0.54,
        false
    ),
    species!(
        "Garden tulip",
        "start=[+L][-L]F[+L]FFB\nB=SPI",
        22,
        2,
        6,
        0xe64656,
        0x41865e,
        0.26,
        false
    ),
    species!(
        "Madonna lily",
        "start=FLF[-L]F[+FB][-FB]FB",
        43,
        2,
        6,
        0xfff4d8,
        0x407735,
        0.22,
        false
    ),
    species!(
        "Blue flax",
        "start=F[+L]F[-L]X\nX=[-FB][+FB]FFB",
        32,
        3,
        5,
        0x507be5,
        0x699653,
        0.2,
        false
    ),
    species!(
        "Cosmos",
        "start=FN[+FNB]FN[-FNB]FFB",
        31,
        2,
        8,
        0xf36ca3,
        0x52863f,
        0.22,
        false
    ),
    species!(
        "English lavender",
        "start=F[+Y][-Y]Y\nY=FL!F[+B][-B]F[+B][-B]FB",
        17,
        3,
        5,
        0x9267d0,
        0x6e9570,
        0.18,
        false
    ),
    species!(
        "Bracken fern",
        "start=X\nX=F[++Y][--Y]!X\nY=F[+L][-L]F[+L][-L]L",
        34,
        7,
        0,
        0,
        0x348951,
        0.26,
        false
    ),
    species!(
        "Common bamboo",
        "start=FX\nX=FF[+FL][-FL]X",
        42,
        5,
        0,
        0,
        0x749c29,
        0.15,
        false
    ),
    species!(
        "Garden lupine",
        "start=F[+L][-L]FX\nX=F[+B][-B]!X",
        46,
        6,
        5,
        0x725ae0,
        0x42755c,
        0.22,
        false
    ),
];

pub fn species(name: &str) -> Result<&'static Species, String> {
    SPECIES
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("Unknown plant {name}"))
}

impl Species {
    pub fn rules(&self) -> String {
        if self.seed.contains('B') && !self.seed.contains("B=") {
            format!("{}\nB=SPIO", self.seed)
        } else {
            self.seed.into()
        }
    }
}

fn expand(rules: &str, depth: u8) -> Result<String, String> {
    if rules.len() > 4096 || !(1..=8).contains(&depth) {
        return Err("Use 1–8 generations and at most 4 KiB of rules".into());
    }
    let mut axiom = None;
    let mut map = BTreeMap::new();
    for (line, raw) in rules.lines().enumerate() {
        if raw.trim().is_empty() {
            continue;
        }
        let err = || {
            format!(
                "Rule {} · Use start=… or X=… with A–Z, +, -, ! and balanced brackets",
                line + 1
            )
        };
        let (key, value) = raw.split_once('=').ok_or_else(err)?;
        let rhs = value.split_whitespace().collect::<String>();
        let mut brackets = 0;
        for c in rhs.chars() {
            match c {
                '[' => brackets += 1,
                ']' => {
                    if brackets == 0 {
                        return Err(err());
                    }
                    brackets -= 1;
                }
                'A'..='Z' | '+' | '-' | '!' => {}
                _ => return Err(err()),
            }
        }
        if brackets != 0 || rhs.is_empty() {
            return Err(err());
        }
        match key.trim() {
            "start" if axiom.is_none() => axiom = Some(rhs),
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_uppercase() => {
                if map.insert(k.as_bytes()[0] as char, rhs).is_some() {
                    return Err(format!("Duplicate production {k}"));
                }
            }
            _ => return Err(err()),
        }
    }
    let mut word = axiom.ok_or("Define start=…")?;
    for _ in 0..depth {
        let mut next = String::new();
        for c in word.chars() {
            if let Some(s) = map.get(&c) {
                next.push_str(s)
            } else if "FLNPSIO+-![]".contains(c) {
                next.push(c)
            } else {
                return Err(format!("Define a production for {c}"));
            }
            if next.len() > 8192 {
                return Err("Expansion exceeds 8192 symbols. Reduce generations.".into());
            }
        }
        word = next;
    }
    Ok(word)
}

#[derive(Clone, Copy, PartialEq)]
enum Organ {
    Stem,
    Leaf,
    Petal,
    Disc,
    Stamen,
    Sepal,
}

#[derive(Clone, Copy)]
struct Turtle {
    base: Point,
    angle: f32,
    length: f32,
    thickness: f32,
    age: f32,
}
struct Part {
    turtle: Turtle,
    kind: Organ,
    color: u32,
}

fn advance(base: Point, angle: f32, len: f32) -> Point {
    Point::new(base.x + len * angle.sin(), base.y - len * angle.cos())
}

fn draw(p: &Species, word: &str, angle: f32) -> Result<Vec<Part>, String> {
    let mut t = Turtle {
        base: Point::ZERO,
        angle: 0.,
        length: 60.,
        thickness: if p.wood { 15. } else { 5. },
        age: 0.,
    };
    let mut stack = vec![];
    let mut parts = vec![];
    let mut side = 1.;
    let turn = angle.to_radians();
    let mut seed = 17_u32;
    for c in word.chars() {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let jitter = seed as f32 / u32::MAX as f32 - 0.5;
        let mut add = |kind, angle, length, thickness, color, delay: f32| {
            parts.push(Part {
                kind,
                color: color | 0xff000000,
                turtle: Turtle {
                    base: t.base,
                    angle,
                    length,
                    thickness,
                    age: t.age + delay,
                },
            });
        };
        let petal = if p.wood {
            t.length * 0.42
        } else {
            t.length * 0.95
        };
        match c {
            '[' => {
                stack.push(t);
                t.length *= 0.76;
                t.thickness *= 0.71;
            }
            ']' => t = stack.pop().ok_or("Missing opening bracket")?,
            '+' => t.angle += turn * (1. + jitter * 0.19),
            '-' => t.angle -= turn * (1. + jitter * 0.19),
            '!' => {
                t.length *= 0.82;
                t.thickness *= 0.85;
            }
            'F' => {
                t.angle += jitter * 0.074;
                let length = t.length * (1. + jitter * 0.13);
                add(
                    Organ::Stem,
                    t.angle,
                    length,
                    t.thickness,
                    if p.wood {
                        if p.name == "Silver birch" {
                            0xb2a58b
                        } else {
                            0x785038
                        }
                    } else {
                        0x44733b
                    },
                    0.,
                );
                t.base = advance(t.base, t.angle, length);
                t.age += 1.;
                t.thickness *= 0.92;
            }
            'L' => {
                let len = t.length * (1.12 + jitter * 0.32);
                add(
                    Organ::Leaf,
                    t.angle + side * 0.62,
                    len,
                    len * p.spread,
                    p.leaf,
                    0.,
                );
                side *= -1.;
            }
            'N' => {
                for j in 0..5 {
                    for sign in [-1., 1.] {
                        add(
                            Organ::Leaf,
                            t.angle + sign * (0.35 + j as f32 * 0.26),
                            t.length * 0.75,
                            t.length * 0.09,
                            p.leaf,
                            j as f32 * 0.05,
                        );
                    }
                }
            }
            'S' => {
                for sign in [-1., 1.] {
                    add(
                        Organ::Sepal,
                        t.angle + sign * 1.65,
                        petal * 0.52,
                        petal * 0.18,
                        p.leaf,
                        0.,
                    );
                }
            }
            'P' => {
                let count = p.petals.max(3);
                for i in 0..count {
                    let f = i as f32 / count as f32;
                    let a = if p.name == "Garden tulip" {
                        (f - 0.42) * 1.3
                    } else {
                        f * std::f32::consts::TAU
                    };
                    let len = petal * (1. + 0.065 * (i as f32 * 3.1).cos());
                    let width = len * (6.4 / count as f32).clamp(0.18, 1.05);
                    add(
                        Organ::Petal,
                        t.angle + a,
                        len,
                        width,
                        p.flower,
                        0.35 + 0.35 * f,
                    );
                }
            }
            'I' => {
                for j in 0..7 {
                    add(
                        Organ::Stamen,
                        t.angle + j as f32 * 0.898,
                        petal * 0.31,
                        petal * 0.065,
                        0xe19324,
                        1.05,
                    );
                }
            }
            'O' => add(
                Organ::Disc,
                t.angle,
                petal * 0.47,
                petal * 0.47,
                match p.name {
                    "Sunflower" | "Corn poppy" => 0x502e24,
                    _ => 0xffb326,
                },
                1.2,
            ),
            _ => {}
        }
        if parts.len() > 450 || stack.len() > 32 || t.length < 0.01 {
            return Err("Use fewer branches or generations (450 parts, 32 levels)".into());
        }
    }
    if parts.is_empty() {
        return Err("Draw with F, L, N, S, P, I or O".into());
    }
    Ok(parts)
}

pub const STAGE: Size = Size::new(860., 720.);
pub const CYCLE: u32 = 12000;

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub species: String,
    pub rules: String,
    pub generations: u8,
    pub angle: f32,
    pub growth: bool,
    pub wind: f32,
}

impl Species {
    pub fn recipe(&self) -> Recipe {
        Recipe {
            species: self.name.into(),
            rules: self.rules(),
            generations: self.depth,
            angle: self.angle,
            growth: true,
            wind: 0.48,
        }
    }
}

fn blade(kind: Organ, name: &str) -> std::sync::Arc<Appearance> {
    let edge: &[(f32, f32)] = match kind {
        Organ::Stem => &[(0., 1.), (0.08, 0.), (0.92, 0.), (1., 1.)],
        Organ::Leaf if name == "Japanese maple" => &[
            (0.5, 1.),
            (0.06, 0.83),
            (0.27, 0.74),
            (0., 0.35),
            (0.37, 0.57),
            (0.5, 0.),
            (0.63, 0.57),
            (1., 0.35),
            (0.73, 0.74),
            (0.94, 0.83),
        ],
        Organ::Leaf if name == "English oak" => &[
            (0.5, 1.),
            (0.28, 0.9),
            (0.12, 0.75),
            (0.2, 0.68),
            (0.29, 0.66),
            (0.06, 0.55),
            (0., 0.43),
            (0.14, 0.39),
            (0.24, 0.4),
            (0.11, 0.25),
            (0.18, 0.18),
            (0.33, 0.19),
            (0.29, 0.08),
            (0.4, 0.),
            (0.56, 0.),
            (0.71, 0.06),
            (0.67, 0.18),
            (0.83, 0.17),
            (0.89, 0.25),
            (0.76, 0.38),
            (0.96, 0.35),
            (1., 0.48),
            (0.76, 0.64),
            (0.87, 0.74),
            (0.67, 0.88),
        ],
        Organ::Leaf | Organ::Sepal => &[
            (0.5, 1.),
            (0.21, 0.84),
            (0.06, 0.65),
            (0., 0.46),
            (0.16, 0.24),
            (0.56, 0.),
            (0.8, 0.22),
            (1., 0.46),
            (0.91, 0.69),
            (0.75, 0.86),
        ],
        _ => &[
            (0.5, 1.),
            (0.22, 0.68),
            (0.05, 0.44),
            (0., 0.23),
            (0.09, 0.08),
            (0.31, 0.),
            (0.52, 0.06),
            (0.7, 0.),
            (0.91, 0.09),
            (1., 0.27),
            (0.9, 0.51),
        ],
    };
    Appearance {
        contours: Some(vec![vec![
            edge.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        ]]),
        ..Default::default()
    }
    .into()
}

impl Recipe {
    pub fn build(&self) -> Result<Vec<Element>, String> {
        if !(1.0..=115.).contains(&self.angle) || !(0.0..=1.).contains(&self.wind) {
            return Err("Choose an angle from 1 to 115 degrees and wind from 0 to 1".into());
        }
        let p = species(&self.species)?;
        let word = expand(&self.rules, self.generations)?;
        let parts = draw(p, &word, self.angle)?;
        let mut extent = Aabb::from_min_size(Point::ZERO, Size::new(1., 1.));
        let mut last = 0_f32;
        for part in &parts {
            let t = part.turtle;
            let tip = advance(t.base, t.angle, t.length);
            let d = t.thickness * 0.5;
            for a in [t.base, tip] {
                extent = extent.union(Aabb::from_min_size(
                    Point::new(a.x - d, a.y - d),
                    Size::new(2. * d, 2. * d),
                ));
            }
            last = last.max(t.age + 1.);
        }
        let k = (670. / extent.size().width).min(590. / extent.size().height);
        let x = STAGE.width * 0.5 - extent.center().x * k;
        let y = STAGE.height * 0.92 - extent.max.y * k;
        let stage = Aabb::from_min_size(Point::ZERO, STAGE);
        let frame = Element::new(ElementId::from_raw(1), ElementKind::Frame, stage, 0).with_text(
            format!(
                "{} · {}",
                p.name,
                if self.growth { "Growth" } else { "Wind" }
            ),
            19.,
        );
        let mut elements = vec![
            frame,
            Element::new(ElementId::from_raw(2), ElementKind::Rect, stage, 0xfff2efdf),
        ];
        let mut script = format!(
            "frame 1\nloop {}\n# {} · generations {} · turn {}\n",
            if self.growth { "once" } else { "repeat" },
            p.name,
            self.generations,
            self.angle
        );
        for line in self.rules.lines() {
            script.push_str(&format!("# {line}\n"));
        }
        let tick = 9900. / last;
        for (i, part) in parts.iter().enumerate() {
            let t = part.turtle;
            let base = Point::new(x + t.base.x * k, y + t.base.y * k);
            let disc = part.kind == Organ::Disc;
            let h = (t.length * k).max(0.1);
            let w = (t.thickness * k).max(0.1);
            let c = if disc {
                base
            } else {
                advance(base, t.angle, h * 0.5)
            };
            let b = Aabb::from_min_size(Point::new(c.x - w * 0.5, c.y - h * 0.5), Size::new(w, h));
            let id = ElementId::from_raw(i as u64 + 3);
            let light = if part.kind == Organ::Stem {
                1.
            } else {
                0.87 + 0.13 * ((i as f32 * 2.39).sin() + 1.)
            };
            let [_, r, g, b8] = part.color.to_be_bytes();
            let shade = |v: u8| (v as f32 * light) as u8;
            let color = u32::from_be_bytes([255, shade(r), shade(g), shade(b8)]);
            let mut element = Element::new(
                id,
                if disc {
                    ElementKind::Ellipse
                } else {
                    ElementKind::Rect
                },
                b,
                color,
            );
            if disc {
                element.diagram.form = e6_scene::Form::Ellipse;
            } else {
                element.rotation = t.angle.rem_euclid(std::f32::consts::TAU);
                element.appearance = Some(blade(part.kind, p.name));
            }
            elements.push(element);
            let (start, duration) = if self.growth {
                ((t.age * tick).round() as u32, tick.round().max(1.) as u32)
            } else {
                (0, 0)
            };
            script.push_str(&format!(
                "grow {} {start} {duration} {}\n",
                id.raw(),
                self.wind
            ));
        }
        script.push_str("cue 12000 Canopy\n");
        let clip = crate::animation::compile(&script)?;
        clip.check(Some(elements[0].id), &elements)?;
        elements[0].script = script;
        Ok(elements)
    }
}

/// A shared displacement field maps both ends of each branch. Sampling the
/// same joint at the same instant keeps the limb and its children together.
pub(crate) fn pose(e: &mut Element, stage: Aabb, ms: u32, birth: u32, duration: u32, wind: f32) {
    let u = if duration == 0 {
        1.
    } else {
        (ms.saturating_sub(birth) as f32 / duration as f32).min(1.)
    };
    if u == 0. {
        e.hidden = true;
        return;
    }
    let growth = u * u * (3. - 2. * u);
    let wave = std::f32::consts::TAU * (ms % CYCLE) as f32 / CYCLE as f32;
    let bend = |p: Point| {
        let z = (0.92 - (p.y - stage.min.y) / stage.size().height).clamp(0., 1.);
        let r = (p.x - stage.center().x) / stage.size().width;
        let breeze = 0.07 * (2. * wave - z * 3. + r).sin()
            + 0.023 * (5. * wave + z * 6. + r * 5.).sin()
            + 0.009 * (9. * wave - r * 9.).sin();
        Point::new(p.x + stage.size().width * z * z * wind * breeze, p.y)
    };
    let size = e.bounds.size();
    let center = e.bounds.center();
    let (c, h) = if e.kind == ElementKind::Ellipse {
        (bend(center), size.height * growth)
    } else {
        let a = bend(advance(center, e.rotation, -size.height / 2.));
        let b = bend(advance(center, e.rotation, size.height / 2.));
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        e.rotation = dx.atan2(-dy);
        (
            Point::new(a.x + dx * growth * 0.5, a.y + dy * growth * 0.5),
            dx.hypot(dy) * growth,
        )
    };
    let w = size.width * growth.sqrt();
    e.bounds = Aabb::from_min_size(Point::new(c.x - w * 0.5, c.y - h * 0.5), Size::new(w, h));
    e.stroke_width *= growth;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_species_develops_and_loops_in_the_wind() -> Result<(), String> {
        assert!(SPECIES.len() >= 20);
        for p in SPECIES {
            for growth in [true, false] {
                let mut recipe = p.recipe();
                recipe.growth = growth;
                let board = recipe
                    .build()
                    .map_err(|why| format!("{} · {why}", p.name))?;
                let clip = crate::animation::compile(&board[0].script)?;
                assert_eq!(clip, crate::animation::compile(&clip.source())?);
                let sample = |ms| -> Result<Vec<Element>, String> {
                    let mut display = board.clone();
                    clip.transform(ms, board[0].bounds, &mut display)?;
                    Ok(display)
                };
                let (early, mid, end) = (sample(0)?, sample(4000)?, sample(CYCLE)?);
                assert!(end.iter().all(|e| !e.hidden));
                assert!(mid.iter().zip(&end).any(|(a, b)| a.bounds != b.bounds));
                if growth {
                    assert!(early[2..].iter().all(|e| e.hidden));
                    assert!(mid[2..].iter().any(|e| !e.hidden));
                } else {
                    assert!(early.iter().zip(&end).all(|(a, b)| a.bounds == b.bounds));
                }
            }
        }
        Ok(())
    }
    #[test]
    fn malformed_or_oversized_grammars_are_rejected() {
        for grammar in [
            "start=]F[",
            "start=Z",
            "start=F\nF=FFFFF",
            "X=F",
            "start=F\nF=F\nF=FF",
        ] {
            assert!(expand(grammar, 8).is_err());
        }
    }
}
