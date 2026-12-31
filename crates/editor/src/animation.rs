//! Deterministic presentation timelines. Source expands into bounded, absolute
//! keys and bounded fragment expressions before playback.
use crate::catalog::planets::Instrument;
use e6_scene::{Aabb, Easing, Element, ElementId, ElementKind, Point};
mod fill;
pub mod gradient;
pub mod ink;
pub mod mandelbrot;
mod parameters;
mod script;
pub(crate) mod shader;
pub use fill::{FillCache, check_fill};
pub use script::{compile, named, parse, remap, resolve, rewrite_refs};
pub use shader::{STANDARD_LIBRARY, Shader, ShaderCache, ShaderSkill};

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
    /// Object keys may animate height independently of width.
    pub scale_y: Option<f32>,
    pub turn: f32,
    pub shear: f32,
    pub offset: Point,
    pub easing: Easing,
}
impl Key {
    pub const ZERO: Self = Self {
        ms: 0,
        scale: 1.,
        scale_y: None,
        turn: 0.,
        shear: 0.,
        offset: Point::ZERO,
        easing: Easing::Smooth,
    };
    pub fn valid(self) -> bool {
        self.ms <= 600_000
            && (0.01..=64.).contains(&self.scale)
            && self.scale_y.is_none_or(|v| (0.01..=64.).contains(&v))
            && self.shear.abs() <= 2.
            && self.turn.abs() <= 36_000.
            && self.offset.x.abs() <= 8.
            && self.offset.y.abs() <= 8.
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub object: Option<ElementId>,
    pub members: Vec<ElementId>,
    pub keys: Vec<Key>,
}
impl Track {
    pub fn objects(&self) -> impl Iterator<Item = ElementId> + '_ {
        self.object.into_iter().chain(self.members.iter().copied())
    }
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
            scale_y: (a.scale_y.is_some() || b.scale_y.is_some()).then(|| {
                mix(
                    a.scale_y.unwrap_or(a.scale).ln(),
                    b.scale_y.unwrap_or(b.scale).ln(),
                )
                .exp()
            }),
            turn: mix(a.turn, b.turn),
            shear: mix(a.shear, b.shear),
            offset: Point::new(mix(a.offset.x, b.offset.x), mix(a.offset.y, b.offset.y)),
            easing: b.easing,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Cue(String),
    Caption(String),
    Locator(bool),
    Text(ElementId, String),
    Visible(ElementId, bool),
    Color(ElementId, u32),
    Outline(ElementId, u32, f32),
    Mirror(ElementId, bool, bool),
    Grow(ElementId, u32, u32, f32),
    Shader {
        target: ElementId,
        end: u32,
        program: std::sync::Arc<Shader>,
    },
    Timer {
        target: ElementId,
        end: u32,
        from: i32,
        to: i32,
    },
    Instrument {
        target: ElementId,
        end: u32,
        from: u32,
        to: u32,
        instrument: Instrument,
    },
}
impl Action {
    /// Events on the same property replace one another at the playhead.
    pub fn same_channel(&self, other: &Self) -> bool {
        self.target() == other.target()
            && (std::mem::discriminant(self) == std::mem::discriminant(other)
                || matches!(
                    (self, other),
                    (Self::Text(..), Self::Timer { .. }) | (Self::Timer { .. }, Self::Text(..))
                ))
    }

    fn target(&self) -> Option<ElementId> {
        match self {
            Self::Cue(_) | Self::Caption(_) | Self::Locator(_) => None,
            Self::Timer { target, .. }
            | Self::Shader { target, .. }
            | Self::Instrument { target, .. } => Some(*target),
            Self::Text(id, _)
            | Self::Visible(id, _)
            | Self::Color(id, _)
            | Self::Outline(id, ..)
            | Self::Grow(id, ..)
            | Self::Mirror(id, ..) => Some(*id),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub events: Vec<(u32, Action)>,
    pub frame: ElementId,
    pub tracks: Vec<Track>,
    pub mode: Mode,
    pub next: Option<ElementId>,
}

impl Timeline {
    pub fn locator(&self, ms: u32) -> bool {
        self.events
            .iter()
            .rev()
            .find_map(|(t, a)| match a {
                Action::Locator(on) if *t <= ms => Some(*on),
                _ => None,
            })
            .unwrap_or(false)
    }
    pub fn caption(&self, ms: u32) -> Option<&str> {
        self.events
            .iter()
            .rev()
            .find_map(|(t, a)| match a {
                Action::Caption(text) if *t <= ms => Some(text.as_str()),
                _ => None,
            })
            .filter(|s| !s.is_empty())
    }
    pub fn cues(&self) -> impl DoubleEndedIterator<Item = (u32, &str)> {
        self.events.iter().filter_map(|(ms, a)| match a {
            Action::Cue(label) => Some((*ms, label.as_str())),
            _ => None,
        })
    }
    pub fn objects(&self) -> impl Iterator<Item = ElementId> + '_ {
        self.tracks
            .iter()
            .flat_map(Track::objects)
            .chain(self.events.iter().filter_map(|(_, a)| a.target()))
    }
    pub fn has_shaders(&self) -> bool {
        self.events
            .iter()
            .any(|(_, action)| matches!(action, Action::Shader { .. }))
    }
    pub fn has_instruments(&self) -> bool {
        self.events
            .iter()
            .any(|(_, a)| matches!(a, Action::Instrument { .. }))
    }
    pub fn duration(&self) -> u32 {
        self.tracks
            .iter()
            .flat_map(|t| t.keys.last())
            .map(|k| k.ms)
            .chain(self.events.iter().map(|(ms, a)| match a {
                Action::Grow(_, birth, duration, _) => (birth + duration).max(crate::botany::CYCLE),
                Action::Timer { end, .. }
                | Action::Shader { end, .. }
                | Action::Instrument { end, .. } => *end,
                _ => *ms,
            }))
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
        for (_, event) in &self.events {
            if let Action::Instrument {
                target, instrument, ..
            } = event
            {
                let element = find(*target)?;
                match instrument {
                    Instrument::Survey { .. } if !Instrument::accepts_survey(element) => {
                        return Err(format!(
                            "Use an unlabelled rectangle or ellipse for survey {}",
                            element.reference()
                        ));
                    }
                    Instrument::Flight { .. } if !element.can_label() => {
                        return Err(format!(
                            "Use a label or shape for flight readout {}",
                            element.reference()
                        ));
                    }
                    _ => {}
                }
            }
            if let Action::Grow(id, ..) = event
                && !matches!(find(*id)?.kind, ElementKind::Rect | ElementKind::Ellipse)
            {
                return Err("Grow needs a rectangle, path or ellipse".into());
            }
            if let Action::Shader { target, .. } = event {
                let surface = find(*target)?;
                let has_text = self.events.iter().any(|(_, action)| {
                    matches!(action, Action::Text(id, _) | Action::Timer { target: id, .. } if id == target)
                });
                if !Shader::accepts(surface) || has_text {
                    return Err(format!(
                        "Use an unlabelled shape for shader {}",
                        surface.reference()
                    ));
                }
            }
        }
        for id in self.objects().collect::<std::collections::BTreeSet<_>>() {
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
        Ok(())
    }
    /// Transform display copies only. Callers resolve connector ports after
    /// sampling all tracks so a link sees both endpoints at the same instant.
    pub fn transform(&self, ms: u32, stage: Aabb, elements: &mut [Element]) -> Result<(), String> {
        self.transform_cached(ms, stage, elements, &mut ShaderCache::default(), 384)
    }
    pub fn transform_cached(
        &self,
        ms: u32,
        stage: Aabb,
        elements: &mut [Element],
        cache: &mut ShaderCache,
        edge: usize,
    ) -> Result<(), String> {
        if self.events.is_empty() && self.tracks.iter().all(|t| t.object.is_none()) {
            return Ok(());
        }
        let index = elements
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id, i))
            .collect::<std::collections::BTreeMap<_, _>>();
        let size = stage.size();
        for t in &self.tracks {
            let Some(&leader) = t.object.as_ref().and_then(|id| index.get(id)) else {
                continue;
            };
            let pivot = elements[leader].rotation_center();
            let k = t.sample(ms);
            let radians = k.turn.to_radians();
            for id in t.objects() {
                let Some(&i) = index.get(&id) else { continue };
                let e = &mut elements[i];
                let c = e.bounds.center();
                // Geometry stays local. The renderer applies each member's
                // rotation about its own center after the group orbit.
                let orbit = e6_scene::geom::rotate_about(c, pivot, radians);
                let p = |v: Point| {
                    Point::new(
                        pivot.x
                            + ((orbit.x - pivot.x) + (v.x - c.x)) * k.scale
                            + k.offset.x * size.width,
                        pivot.y
                            + ((orbit.y - pivot.y) + (v.y - c.y)) * k.scale_y.unwrap_or(k.scale)
                            + k.offset.y * size.height,
                    )
                };
                e.bounds = Aabb {
                    min: p(e.bounds.min),
                    max: p(e.bounds.max),
                };
                for v in &mut e.points {
                    *v = p(*v)
                }
                let uniform = k.scale_y.map_or(k.scale, |height| height.min(k.scale));
                e.font_size *= uniform;
                e.stroke_width *= uniform;
                e.rotation += radians;
            }
        }
        // A seek starts with the original display list, even in reverse.
        for (start, action) in self.events.iter().take_while(|(at, _)| *at <= ms) {
            let Some(&i) = action.target().and_then(|id| index.get(&id)) else {
                continue;
            };
            let e = &mut elements[i];
            match action {
                Action::Text(_, text) => e.text.clone_from(text),
                Action::Visible(_, visible) => e.hidden = !*visible,
                Action::Color(_, color) => e.color = *color,
                Action::Grow(_, birth, duration, wind) => {
                    crate::botany::pose(e, stage, ms, *birth, *duration, *wind)
                }
                Action::Mirror(_, x, y) => {
                    e.diagram.flip_x = *x;
                    e.diagram.flip_y = *y;
                }
                Action::Outline(_, color, width) => {
                    e.stroke_color = *color;
                    e.stroke_width = *width;
                }
                Action::Timer { end, from, to, .. } => {
                    let elapsed = ms.min(*end) - start;
                    let delta = i64::from(to - from) * i64::from(elapsed);
                    let seconds = i64::from(*from) + delta.div_euclid(i64::from(end - start));
                    let sign = if seconds < 0 { "−" } else { "+" };
                    e.text = format!("{sign}{:02}:{:02}", seconds.abs() / 60, seconds.abs() % 60);
                }
                Action::Cue(_)
                | Action::Caption(_)
                | Action::Locator(_)
                | Action::Shader { .. }
                | Action::Instrument { .. } => {}
            }
        }
        for (start, action) in &self.events {
            if let Action::Instrument {
                target,
                end,
                from,
                to,
                instrument: instrument @ Instrument::Flight { .. },
            } = action
                && let Some(&i) = index.get(target)
                && !elements[i].hidden
                && let Some(time) = instrument_time(ms, *start, *end, *from, *to)
                && let Some(text) = instrument.read(time)
            {
                elements[i].text = text;
            }
        }
        // Resolve colour and visibility first, even if written later in source.
        let mut painted = std::collections::BTreeSet::new();
        for (start, action) in self.events.iter().rev() {
            if let Action::Shader {
                target,
                end,
                program,
            } = action
                && *start <= ms
                && painted.insert(*target)
                && let Some(&i) = index.get(target)
                && !elements[i].hidden
            {
                cache.paint(&mut elements[i], program, ms - start, end - start, edge)?;
            }
        }
        Ok(())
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

/// Survey and flight tracks use the clip clock, including reverse and paused seeks.
pub fn instrument_time(ms: u32, start: u32, end: u32, from: u32, to: u32) -> Option<u32> {
    if ms < start || ms > end || start >= end {
        return None;
    }
    let delta = (i64::from(to) - i64::from(from)) * i64::from(ms - start);
    u32::try_from(i64::from(from) + delta / i64::from(end - start)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    type Test = Result<(), String>;
    #[test]
    fn named_parameters_preserve_expressions_labels_and_old_programs() -> Test {
        let named = "frame id=1\nlet value=500 name=beat\ngroup ids=2,3\nafter y=-0.3 ms=beat*2 curve=out\ncamera\nat ms=0\nat turn=30 shear=-0.3 scale=2 ms=1200\ntext ms=400 id=3 words=look id=@here\ncaption words=Check ms=400";
        assert!(compile(named).is_err());
        let valid = named.replace("caption words=Check ms=400", "caption ms=400 words=Check");
        let old = "frame 1\nlet beat 500\ngroup 2 3\nafter beat*2 1 0 0 -0.3 out\ncamera\nat 0 1 0 0 0\nat 1200 2 30 0 0 smooth shear -0.3\ntext 3 400 look id=@here\ncaption 400 Check";
        assert_eq!(compile(&valid)?, compile(old)?);
        let rewritten = remap(&valid, |id| Some(ElementId::from_raw(id.raw() + 10)));
        assert!(rewritten.contains("group ids=12,13"));
        assert!(rewritten.contains("id=13 words=look id=@here"));
        for bad in [
            "ms=1 ms=2",
            "x=0.1",
            "ms=1 angle=3",
            "ms=10 1",
            "ms=10 y=",
            "ms=10 y=0 shear=1",
        ] {
            let error = compile(&format!("frame id=1\nobject id=2\nafter {bad}"))
                .err()
                .ok_or("Malformed parameters accepted")?;
            assert!(error.starts_with("Line 3"), "{error}");
        }
        Ok(())
    }

    #[test]
    fn paused_positions_preserve_group_keys_and_relative_timing() -> Test {
        let script = "frame id=1\ngroup ids=2,3\nrepeat count=2\nafter ms=1000 x=(i+1)*0.1 scale=2 turn=40\nend";
        let before = compile(script)?;
        let after = compile(&format!(
            "{script}\nposition id=3 ms=500 x=0 y=-0.2\nposition id=2 ms=1000 x=0.2 y=0"
        ))?;
        assert_eq!(after.duration(), 2000);
        assert_eq!(after.tracks.len(), 1);
        assert_eq!(after.tracks[0].keys.len(), 3);
        assert_eq!(
            after.tracks[0].sample(500).turn,
            before.tracks[0].sample(500).turn
        );
        assert_eq!(after.tracks[0].sample(500).offset.y, -0.2);
        assert_eq!(after.tracks[0].sample(1000).offset.x, 0.2);
        assert_eq!(after.tracks[0].sample(2000), before.tracks[0].sample(2000));
        assert_eq!(compile(&after.source())?, after);
        Ok(())
    }

    #[test]
    fn assembled_motion_and_events_seek_from_the_board() -> Test {
        let clip = compile(
            "frame 1\ngroup 2 3\nwait 500\nafter 500 2 90 0.1 0\ncue 1000 Arrive here\ncue 0 Start\nhide 3 0\nshow 3 1000\ntext 3 1000 Docked\ncolor 3 1000 FFC046\ntimer 2 0 2000 -2 2",
        )?;
        assert_eq!(
            clip.cues().collect::<Vec<_>>(),
            [(0, "Start"), (1000, "Arrive here")]
        );
        assert_eq!(clip.duration(), 2000);
        assert_eq!(compile(&clip.source())?, clip);
        let stage = Aabb::from_min_size(Point::ZERO, e6_scene::Size::new(500., 300.));
        let element = |id, x| {
            Element::new(
                ElementId::from_raw(id),
                ElementKind::Rect,
                Aabb::from_min_size(Point::new(x, 95.), e6_scene::Size::new(10., 10.)),
                0,
            )
        };
        let base = [
            Element::new(clip.frame, ElementKind::Frame, stage, 0),
            element(2, 95.),
            element(3, 115.),
        ];
        clip.check(Some(clip.frame), &base)?;
        let sample = |ms| -> Result<_, String> {
            let mut items = base.clone();
            clip.transform(ms, stage, &mut items)?;
            Ok(items)
        };
        let at = sample(1000)?;
        assert_eq!(at[1].text, "+00:00");
        assert_eq!(at[2].bounds.center(), Point::new(150., 140.));
        assert_eq!(at[2].text, "Docked");
        assert_eq!(at[2].color, 0xffffc046);
        assert!(!at[2].hidden);
        let early = sample(499)?;
        assert_eq!(early[1].text, "−00:02");
        assert_eq!(early[2].bounds, base[2].bounds);
        assert!(early[2].hidden);
        assert!(early[2].text.is_empty());
        assert_eq!(sample(2000)?[1].text, "+00:02");
        assert!(compile("frame 1\nhide 33 0")?.check(None, &base).is_err());
        Ok(())
    }
    #[test]
    fn actions_can_stand_alone_and_rebind_only_handles() -> Test {
        let text = " frame 1\n  group  2\t3 4#3\nwait 300\ntext 4 200 4 3\nshow 3 3\nhide 2 4\ncolor 3 2 123456\ntimer 2 0 500 3 4";
        let new = remap(text, |id| Some(ElementId::from_raw(id.raw() + 10)));
        assert_eq!(
            new,
            " frame 11\n  group  12\t13 14#3\nwait 300\ntext 14 200 4 3\nshow 13 3\nhide 12 4\ncolor 13 2 123456\ntimer 12 0 500 3 4"
        );
        let clip = compile("frame 1\nlet beat 300\nrepeat 3\ncolor 2 i*beat ff0000\nend")?;
        assert_eq!(clip.duration(), 600);
        assert_eq!(clip, compile(&clip.source())?);
        Ok(())
    }
    #[test]
    fn explicit_label_clear_survives_export_and_rebinding() -> Test {
        let clip = compile("frame 1\ntext 2 0 Hello\ncleartext id=2 ms=100")?;
        assert_eq!(clip, compile(&clip.source())?);
        let rebound = remap(&clip.source(), |id| {
            Some(ElementId::from_raw(id.raw() + 10))
        });
        assert!(rebound.contains("cleartext 12 100\n"));
        Ok(())
    }

    #[test]
    fn malformed_events_and_duplicate_members_are_rejected() -> Test {
        for action in [
            "group 2 2\nwait 1",
            "group 2 3\nwait 1\nobject 3\nwait 3",
            "hide 2 -1",
            "timer 2 500 500 0 4",
            "timer 2 0 1000 0 86401",
            "cue 5 X\ncue 5 Y",
            "text 2 100",
            "color 2 500 +FFFFF",
            "camera\nwait 0",
            "repeat 256\nshow 3 i\nhide 3 i+1\nend\ntext 3 0 Hello",
        ] {
            assert!(compile(&format!("frame 1\n{action}")).is_err(), "{action}");
        }
        Ok(())
    }

    #[test]
    fn locator_seeks_backwards_and_roundtrips() -> Test {
        let clip = compile("frame 9\nlocator 300 off\nlocator 100 on")?;
        let restored = compile(&clip.source())?;
        assert!(!restored.locator(300));
        assert!(restored.locator(299));
        assert!(restored.locator(100));
        assert!(!restored.locator(99));
        assert!(compile("frame 9\nlocator 100 toggle").is_err());
        Ok(())
    }

    #[test]
    fn captions_are_camera_independent_and_seekable() -> Test {
        let clip =
            compile("frame 9\ncaption 300\ncaption 100 Follow the arm\ncaption 200 Second angle")?;
        assert_eq!(clip.caption(300), None);
        assert_eq!(clip.caption(225), Some("Second angle"));
        assert_eq!(clip.caption(100), Some("Follow the arm"));
        assert_eq!(clip.caption(0), None);
        assert_eq!(clip, compile(&clip.source())?);
        Ok(())
    }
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
