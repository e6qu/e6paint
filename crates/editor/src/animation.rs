//! Deterministic presentation timelines. Source expands into bounded, absolute
//! keyframes before playback. Sampling never runs the author's program.
use e6_scene::{Aabb, Easing, Element, ElementId, ElementKind, Point};
mod script;
pub use script::{compile, parse, remap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Once,
    Repeat,
    PingPong,
    Dive,
    Out,
}

impl Mode {
    pub const ALL: [Self; 5] = [
        Self::Once,
        Self::Repeat,
        Self::PingPong,
        Self::Dive,
        Self::Out,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Repeat => "repeat",
            Self::PingPong => "pingpong",
            Self::Dive => "dive",
            Self::Out => "out",
        }
    }
    pub fn recursive(self) -> bool {
        matches!(self, Self::Dive | Self::Out)
    }
    pub fn position(self, elapsed: u64, duration: u32) -> u32 {
        if duration == 0 {
            return 0;
        }
        let d = u64::from(duration);
        match self {
            Self::Once => elapsed.min(d) as u32,
            Self::PingPong if elapsed / d % 2 == 1 => duration - (elapsed % d) as u32,
            Self::Out => duration - (elapsed % d) as u32,
            _ => (elapsed % d) as u32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub ms: u32,
    pub scale: f32,
    pub turn: f32,
    pub shear: f32,
    pub offset: Point,
    pub easing: Easing,
}
impl Key {
    pub const ZERO: Self = Self {
        ms: 0,
        scale: 1.,
        turn: 0.,
        shear: 0.,
        offset: Point::ZERO,
        easing: Easing::Smooth,
    };
    pub fn valid(self) -> bool {
        self.ms <= 600_000
            && (0.01..=64.).contains(&self.scale)
            && self.shear.abs() <= 2.
            && self.turn.abs() <= 36_000.
            && self.offset.x.abs() <= 8.
            && self.offset.y.abs() <= 8.
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub object: Option<ElementId>,
    pub keys: Vec<Key>,
}
impl Track {
    pub fn sample(&self, ms: u32) -> Key {
        let n = self.keys.partition_point(|k| k.ms <= ms);
        let a = if n == 0 { Key::ZERO } else { self.keys[n - 1] };
        let Some(b) = self.keys.get(n) else {
            return Key { ms, ..a };
        };
        if a.ms == ms {
            return a;
        }
        let t = b.easing.sample((ms - a.ms) as f32 / (b.ms - a.ms) as f32);
        let mix = |x: f32, y: f32| x + (y - x) * t;
        Key {
            ms,
            scale: mix(a.scale.ln(), b.scale.ln()).exp(),
            turn: mix(a.turn, b.turn),
            shear: mix(a.shear, b.shear),
            offset: Point::new(mix(a.offset.x, b.offset.x), mix(a.offset.y, b.offset.y)),
            easing: b.easing,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub frame: ElementId,
    pub tracks: Vec<Track>,
    pub mode: Mode,
    pub next: Option<ElementId>,
}

impl Timeline {
    pub fn duration(&self) -> u32 {
        self.tracks
            .iter()
            .flat_map(|t| t.keys.last())
            .map(|k| k.ms)
            .max()
            .unwrap_or(0)
    }
    pub fn camera(&self, ms: u32) -> Key {
        self.tracks
            .iter()
            .find(|t| t.object.is_none())
            .map_or(Key::ZERO, |t| t.sample(ms))
    }
    pub fn check(&self, source: Option<ElementId>, elements: &[Element]) -> Result<(), String> {
        let find = |id| {
            elements
                .iter()
                .find(|e| e.id == id && !e.hidden)
                .ok_or_else(|| format!("Missing or hidden element {}", id.raw()))
        };
        let frame = find(self.frame)?;
        if frame.kind != ElementKind::Frame || !frame.bounds.size().is_positive() {
            return Err("Use a visible frame as the stage".into());
        }
        if let Some(id) = source {
            let owner = find(id)?;
            if owner.kind == ElementKind::Frame && id != self.frame {
                return Err("Slide scripts must use their own frame".into());
            }
            if owner.kind != ElementKind::Frame && !owner.is_node() {
                return Err("Select a slide or button".into());
            }
        }
        if let Some(id) = self.next
            && find(id)?.kind != ElementKind::Frame
        {
            return Err("Next must name a slide".into());
        }
        for track in &self.tracks {
            if let Some(id) = track.object {
                let e = find(id)?;
                if e.kind == ElementKind::Frame
                    || !frame.bounds.contains(e.bounds.center())
                    || e.diagram.anchors.iter().any(Option::is_some)
                {
                    return Err(format!(
                        "Choose an object inside this frame for track {}",
                        id.raw()
                    ));
                }
            }
        }
        Ok(())
    }
    /// Transform display copies only. Callers resolve connector ports after
    /// sampling all tracks so a link sees both endpoints at the same instant.
    pub fn transform(&self, ms: u32, stage: Aabb, elements: &mut [Element]) {
        let size = stage.size();
        for t in &self.tracks {
            let Some(id) = t.object else { continue };
            let k = t.sample(ms);
            for e in elements.iter_mut().filter(|e| e.id == id) {
                let c = e.bounds.center();
                let p = |v: Point| {
                    Point::new(
                        c.x + (v.x - c.x) * k.scale + k.offset.x * size.width,
                        c.y + (v.y - c.y) * k.scale + k.offset.y * size.height,
                    )
                };
                e.bounds = Aabb {
                    min: p(e.bounds.min),
                    max: p(e.bounds.max),
                };
                for v in &mut e.points {
                    *v = p(*v)
                }
                e.font_size *= k.scale;
                e.stroke_width *= k.scale;
                e.rotation += k.turn.to_radians();
            }
        }
    }
    pub fn portal(&self, stage: Aabb) -> Option<Aabb> {
        if !self.mode.recursive() {
            return None;
        }
        let k = self.camera(self.duration());
        let c = stage.center();
        let size = stage.size();
        let p = |v: Point| {
            Point::new(
                c.x + (v.x - c.x) / k.scale + k.offset.x * size.width,
                c.y + (v.y - c.y) / k.scale + k.offset.y * size.height,
            )
        };
        Some(Aabb {
            min: p(stage.min),
            max: p(stage.max),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    type Test = Result<(), String>;
    #[test]
    fn expressions_expand_to_independent_absolute_lanes() -> Test {
        let clip = compile(
            "frame 9\nloop pingpong\ncamera\nat 0 1 0 0 0\nlet beat 500\nrepeat 4\nafter beat (i+1)*4 (i+1)*90 sin(i*90) cos(i*90) linear\nend\nobject 10\nat 300 2 45 0.1 0 hold # arrive",
        )?;
        assert_eq!(clip.duration(), 2000);
        let half = clip.camera(250);
        assert!((half.scale - 2.).abs() < 0.0001);
        assert_eq!(half.turn, 45.);
        assert_eq!(clip.camera(1000).offset.x, 1.);
        assert_eq!(clip.tracks[1].sample(299).scale, 1.);
        assert_eq!(clip.tracks[1].sample(300).turn, 45.);
        assert_eq!(compile(&clip.source())?, clip);
        Ok(())
    }
    #[test]
    fn bounded_loops_and_rebased_zoom() -> Test {
        let clip = compile("frame 99\nloop dive\ncamera\nat 5000 4 360 0.15 0 linear")?;
        let root = Aabb::from_min_size(Point::ZERO, e6_scene::Size::new(1000., 500.));
        let p = clip.portal(root).ok_or("missing portal")?;
        assert_eq!(p.center(), Point::new(650., 250.));
        assert_eq!(p.size().width, 250.);
        for (mode, ms, expected) in [
            (Mode::Once, 9001, 5000),
            (Mode::Repeat, 9001, 4001),
            (Mode::PingPong, 9001, 999),
            (Mode::Dive, 500000001, 1),
            (Mode::Out, 500000001, 4999),
        ] {
            assert_eq!(mode.position(ms, 5000), expected);
        }
        Ok(())
    }
    #[test]
    fn invalid_source_fails_before_playback() -> Test {
        for script in [
            "at 5 1 0 0 0",
            "camera\nat 0 NaN 0 0 0",
            "camera\nat 0 1 0 0 0\nat 0 2 0 0 0",
            "camera\nafter 5 1/0 0 0 0",
            "camera\nrepeat 300\nafter 100 1 0 0 0\nend",
            "loop repeat\ncamera\nat 0 1 0 0 0",
            "loop dive\ncamera\nat 1000 2 90 0 0",
            "repeat 1\ncamera\nat 0 1 0 0 0",
            "camera\nat 1 1 0 0 0\nend",
            "camera\nat 2 1 0 0 0\nobject 2\nat 1 1 0 0 0\nobject 2\nat 1 1 0 0 0",
        ] {
            assert!(compile(&format!("frame 1\n{script}")).is_err(), "{script}");
        }
        Ok(())
    }
    #[test]
    fn duplicate_handles_remap_without_changing_program_or_comments() -> Test {
        let text = "frame 1 # 1\nobject 2\nat 500 1 2 0 0\nnext 3";
        let result = remap(text, |id| {
            if id.raw() < 3 {
                Some(ElementId::from_raw(id.raw() + 10))
            } else {
                None
            }
        });
        assert_eq!(result, "frame 11 # 1\nobject 12\nat 500 1 2 0 0\nnext 3");
        Ok(())
    }
}
