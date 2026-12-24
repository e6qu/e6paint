//! Goals check what a learner built, independent of the guide's IDs and timings.
use crate::animation::{Action, Key, Mode, ShaderSkill, Timeline, Track};
use e6_scene::{Element, ElementId, ElementKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Rise,
    Zoom,
    Pan,
    Turn,
    Wait,
    Curves,
    Together,
    Group,
    Reveal,
    Timer,
    Locate,
    Variable,
    Path,
    Reverse,
    Skew,
    Dive,
    Link,
    Bend,
    Shader(ShaderSkill),
}

fn changes(track: &Track) -> impl Iterator<Item = &Key> {
    let mut previous = Key::ZERO;
    track.keys.iter().filter(move |key| {
        let changed = key.ms > previous.ms
            && (key.offset != previous.offset
                || key.scale != previous.scale
                || key.turn != previous.turn
                || key.shear != previous.shear);
        previous = **key;
        changed
    })
}

fn reveal(events: &[(u32, Action)]) -> bool {
    events.iter().enumerate().any(|(i, (start, event))| {
        let Action::Visible(id, false) = event else {
            return false;
        };
        let mut words = false;
        let mut color = false;
        for (ms, action) in &events[i + 1..] {
            match action {
                Action::Text(target, text) if target == id => words = !text.is_empty(),
                Action::Color(..) => color = true,
                Action::Visible(target, true) if target == id => {
                    return words && color && ms > start;
                }
                _ => {}
            }
        }
        false
    })
}

/// End time and upward travel in frame heights for the first rising object.
pub fn rise(clip: &Timeline) -> Option<(ElementId, u32, f32)> {
    clip.tracks.iter().find_map(|t| {
        let id = t.object?;
        let k = t.keys.last()?;
        let dy = t.sample(0).offset.y - k.offset.y;
        (k.ms > 0 && k.offset.y < 0. && dy > 0.).then_some((id, k.ms, dy))
    })
}

impl Goal {
    pub fn is_shader(self) -> bool {
        matches!(self, Self::Shader(_))
    }

    const ALL: [Self; 24] = {
        use Goal::*;
        [
            Rise,
            Zoom,
            Pan,
            Turn,
            Wait,
            Curves,
            Together,
            Group,
            Reveal,
            Timer,
            Locate,
            Variable,
            Path,
            Reverse,
            Skew,
            Dive,
            Link,
            Bend,
            Shader(ShaderSkill::Color),
            Shader(ShaderSkill::Sunset),
            Shader(ShaderSkill::Glow),
            Shader(ShaderSkill::Window),
            Shader(ShaderSkill::Wave),
            Shader(ShaderSkill::Clouds),
        ]
    };

    pub fn achieved(self, clip: &Timeline, source: &str) -> bool {
        let camera = clip.tracks.iter().find(|t| t.object.is_none());
        let camera_moves = camera.is_some_and(|t| changes(t).next().is_some());
        let mut objects = clip.tracks.iter().filter(|t| t.object.is_some());
        let moves = objects.clone().any(|t| changes(t).next().is_some());
        let lines = || {
            source
                .lines()
                .map(|line| line.split('#').next().unwrap_or_default().trim())
        };
        let uses = |op| lines().any(|line| line.split_whitespace().next() == Some(op));
        let end = clip.camera(clip.duration());
        use Goal::*;
        match self {
            Rise => rise(clip).is_some(),
            Zoom => camera.is_some_and(|t| {
                t.keys.len() >= 2 && t.keys[0].ms == 0 && end.scale > t.keys[0].scale
            }),
            Pan => camera_moves && end.offset != clip.camera(0).offset,
            Turn => {
                camera_moves && end.turn != clip.camera(0).turn && end.scale > clip.camera(0).scale
            }
            Wait => {
                uses("wait")
                    && clip.tracks.iter().any(|t| {
                        let mut keys = changes(t);
                        keys.next().is_some_and(|first| {
                            keys.any(|last| {
                                t.keys.iter().any(|k| {
                                    k.ms > first.ms
                                        && k.ms < last.ms
                                        && k.offset == first.offset
                                        && k.scale == first.scale
                                        && k.turn == first.turn
                                        && k.shear == first.shear
                                })
                            })
                        })
                    })
            }
            Curves => clip.tracks.iter().any(|t| {
                let mut keys = changes(t);
                keys.next()
                    .is_some_and(|first| keys.any(|k| k.easing != first.easing))
            }),
            Together => camera_moves && moves,
            Group => objects
                .any(|t| !t.members.is_empty() && changes(t).any(|k| k.turn != t.sample(0).turn)),
            Reveal => reveal(&clip.events),
            Timer => {
                clip.events
                    .iter()
                    .any(|(_, a)| matches!(a,Action::Timer{from,to,..} if from!=to))
                    && clip
                        .events
                        .iter()
                        .any(|(_, a)| matches!(a,Action::Caption(s) if !s.is_empty()))
            }
            Locate => {
                camera_moves
                    && clip.cues().next().is_some()
                    && clip
                        .events
                        .iter()
                        .any(|(_, a)| matches!(a, Action::Locator(true)))
            }
            Variable => {
                (camera_moves || moves)
                    && lines().any(|line| {
                        let mut words = line.split_whitespace();
                        if words.next() != Some("let") {
                            return false;
                        }
                        let Some(name) = words
                            .clone()
                            .find_map(|s| s.strip_prefix("name="))
                            .or_else(|| words.next())
                        else {
                            return false;
                        };
                        lines().any(|l| {
                            let mut parts = l.split_whitespace();
                            matches!(parts.next(), Some("after" | "wait" | "at"))
                                && parts
                                    .clone()
                                    .find_map(|s| s.strip_prefix("ms="))
                                    .or_else(|| parts.next())
                                    .is_some_and(|v| {
                                        v.contains(['+', '-', '*', '/'])
                                            && v.split(|c: char| !c.is_alphanumeric() && c != '_')
                                                .any(|w| w == name)
                                    })
                        })
                    })
            }
            Path => {
                uses("repeat")
                    && lines().any(|l| l.contains("sin(") || l.contains("cos("))
                    && objects.any(|t| changes(t).count() >= 2)
            }
            Reverse => moves && clip.mode == Mode::PingPong,
            Shader(skill) => clip.events.iter().any(|(_, action)| {
                matches!(action, Action::Shader { program, .. } if program.demonstrates(skill))
            }),
            Skew => {
                end.shear == 0.
                    && camera.is_some_and(|t| t.keys.iter().any(|k| k.shear != 0. && k.scale > 1.))
            }
            Dive => clip.mode.recursive(),
            Bend => {
                uses("position")
                    && objects.any(|t| {
                        t.keys
                            .iter()
                            .any(|k| k.ms > 0 && k.ms < clip.duration() && k.offset.y != 0.)
                    })
            }
            Link => {
                moves
                    && camera_moves
                    && clip.cues().next().is_some()
                    && clip.next.is_some_and(|n| n != clip.frame)
            }
        }
    }
}

/// Keep the author's program intact. Repeated edits at the same playhead
/// replace our last generated key rather than building up duplicate keys.
pub fn set_position(
    source: &str,
    name: &str,
    ms: u32,
    offset: e6_scene::Point,
) -> Result<String, String> {
    if !(Key {
        offset,
        ..Key::ZERO
    })
    .valid()
    {
        return Err("Use offsets from -8 to 8".into());
    }
    let prefix = format!("position id={name} ms={ms} ");
    let mut out = source.to_owned();
    let line = format!("{prefix}x={} y={}", offset.x, offset.y);
    if let Some((start, old)) = source.rfind(&prefix).and_then(|i| {
        let old = source[i..].lines().next()?;
        let mut parts = old[prefix.len()..].split_whitespace();
        let x = parts.next()?.strip_prefix("x=")?.parse::<f32>().ok()?;
        let y = parts.next()?.strip_prefix("y=")?.parse::<f32>().ok()?;
        ((i == 0 || source[..i].ends_with('\n')) && old == format!("{prefix}x={x} y={y}"))
            .then_some((i, old))
    }) {
        out.replace_range(start..start + old.len(), &line);
    } else {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&line);
    }
    if out.len() > 32768 {
        return Err("Keep scripts under 32 KiB".into());
    }
    Ok(out)
}

fn edit_range(location: &str, count: usize) -> Result<std::ops::Range<usize>, String> {
    let number = |s: &str| {
        s.parse::<usize>()
            .map_err(|_| format!("Invalid edit location {location}"))
    };
    let (start, end) = if let Some(row) = location.strip_prefix("Add after line ") {
        let after = number(row)?;
        (after, after)
    } else {
        let (first, last) = if let Some(row) = location.strip_prefix("Replace line ") {
            (row, row)
        } else {
            location
                .strip_prefix("Replace lines ")
                .and_then(|s| s.split_once('–'))
                .ok_or("Missing edit range")?
        };
        let first = number(first)?;
        let last = number(last)?;
        if first == 0 || last < first {
            return Err(format!("Invalid range {location}"));
        }
        (first - 1, last)
    };
    if end == 0 || end > count {
        return Err(format!("Edit outside example at {location}"));
    }
    Ok(start..end)
}

pub struct Lesson {
    pub section: &'static str,
    pub title: &'static str,
    pub intro: &'static str,
    pub task: &'static str,
    pub steps: Vec<(&'static str, &'static str)>,
    pub example: &'static str,
    pub syntax: String,
    pub location: &'static str,
    /// Zero-based source lines to replace. An empty range marks an insertion.
    pub target: std::ops::Range<usize>,
    pub edit: &'static str,
    pub watch: &'static str,
    pub goal: Goal,
}

impl Lesson {
    pub fn suggested_source(&self) -> String {
        let mut lines: Vec<_> = self.example.lines().collect();
        lines.splice(self.target.clone(), self.edit.lines());
        lines.join("\n")
    }

    /// The card shows the result of the same edit the learner will make.
    pub fn shader_preview(&self) -> Result<e6_scene::ImageAsset, String> {
        use crate::animation::{ShaderCache, compile, rewrite_refs};
        use e6_scene::{Aabb, Point, Size};
        let source = rewrite_refs(&self.suggested_source(), |name, _| match name {
            "@frame1" => Some("1".into()),
            "@circle1" => Some("2".into()),
            _ => None,
        });
        let clip = compile(&source)?;
        let bounds = Aabb::from_min_size(Point::ZERO, Size::new(192., 108.));
        let mut shape = Element::new(
            ElementId::from_raw(2),
            ElementKind::Rect,
            bounds,
            0xffffbd44,
        );
        clip.transform_cached(
            clip.duration() * 3 / 5,
            bounds,
            std::slice::from_mut(&mut shape),
            &mut ShaderCache::default(),
            192,
        )?;
        shape
            .image
            .ok_or_else(|| format!("No shader preview for {}", self.title))
    }
}

pub fn lessons() -> Result<Vec<Lesson>, String> {
    let mut list = Vec::new();
    for section in include_str!("../../../TUTORIAL.md").split("\n## ").skip(1) {
        let (heading, body) = section.split_once('\n').ok_or("Missing section title")?;
        for entry in body.split("### ").skip(1) {
            let (title, body) = entry.split_once('\n').ok_or("Missing lesson title")?;
            let (intro, body) = body
                .split_once("**Syntax** ")
                .ok_or("Explain the syntax before the example")?;
            let (syntax, body) = body.split_once("```text\n").ok_or("Missing example")?;
            let (example, body) = body.split_once("\n```").ok_or("Unclosed example")?;
            if example.trim().is_empty() {
                return Err(format!("Missing instructions in {title}"));
            }
            let (task, body) = body
                .trim()
                .strip_prefix("**Your turn** ")
                .and_then(|b| b.split_once("\n\n**"))
                .ok_or("Missing exercise or syntax")?;
            let (location, body) = body
                .split_once("**\n\n```text\n")
                .ok_or("Missing edit example")?;
            let (edit, body) = body.split_once("\n```").ok_or("Unclosed edit")?;
            let watch = body
                .trim()
                .strip_prefix("**Watch** ")
                .ok_or("Missing observation")?;
            if task.trim().is_empty()
                || syntax.trim().is_empty()
                || edit.trim().is_empty()
                || watch.is_empty()
            {
                return Err(format!("Incomplete tutorial instructions in {title}"));
            }
            let goal = *Goal::ALL.get(list.len()).ok_or("Missing goal")?;
            let (intro, steps) = if goal.is_shader() {
                let (intro, guide) = intro
                    .split_once("**Steps**")
                    .ok_or_else(|| format!("Missing steps in {title}"))?;
                let mut steps = Vec::new();
                for (i, line) in guide.trim().lines().enumerate() {
                    let step = line
                        .strip_prefix(&format!("{}. `", i + 1))
                        .and_then(|line| line.split_once("` "))
                        .filter(|(code, explanation)| {
                            !code.is_empty() && !explanation.trim().is_empty()
                        })
                        .ok_or_else(|| format!("Invalid step in {title}"))?;
                    steps.push(step);
                }
                if steps.is_empty() {
                    return Err(format!("Missing steps in {title}"));
                }
                (intro, steps)
            } else {
                (intro, Vec::new())
            };
            list.push(Lesson {
                steps,
                section: heading,
                title,
                intro: intro.trim(),
                task: task.trim(),
                example,
                syntax: syntax.trim().replace("` / `", "\n").replace('`', ""),
                location,
                target: edit_range(location, example.lines().count())?,
                edit,
                watch,
                goal,
            });
        }
    }
    if list.len() != Goal::ALL.len() {
        return Err("Missing tutorial lessons".into());
    }
    Ok(list)
}

/// A lesson's example uses roles, so undo, extra objects and different creation
/// orders never make a printed handle point to the wrong artwork.
pub struct Scene<'a> {
    pub frames: Vec<&'a Element>,
    pub shapes: Vec<&'a Element>,
    pub label: Option<&'a Element>,
    pub needs: Option<Step>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Frame,
    Shape,
    Surface,
    Partner,
    Label,
    Destination,
    Artwork,
}

impl Step {
    pub fn prompt(self) -> &'static str {
        match self {
            Self::Frame => "Create your first frame",
            Self::Shape => "Draw your first shape",
            Self::Surface => "Draw an unlabelled rectangle or ellipse",
            Self::Partner => "Draw a second shape beside the first",
            Self::Label => "Add a text label",
            Self::Destination => "Create a second frame",
            Self::Artwork => "Draw something in the second frame",
        }
    }
}

impl<'a> Scene<'a> {
    pub fn inspect(elements: &'a [Element], goal: Goal) -> Self {
        let frames = elements
            .iter()
            .filter(|e| e.kind == ElementKind::Frame)
            .collect::<Vec<_>>();
        let artwork = |i: usize| {
            let frame = frames.get(i).copied();
            elements.iter().filter(move |e| {
                e.kind != ElementKind::Frame
                    && frame.is_some_and(|f| f.bounds.contains(e.bounds.center()))
            })
        };
        let shapes = artwork(0)
            .filter(|e| {
                if goal.is_shader() {
                    crate::animation::Shader::accepts(e)
                } else {
                    e.kind != ElementKind::Text
                }
            })
            .collect::<Vec<_>>();
        let label = artwork(0).find(|e| e.kind == ElementKind::Text);
        let needs = if frames.is_empty() {
            Some(Step::Frame)
        } else if shapes.is_empty() {
            Some(if goal.is_shader() {
                Step::Surface
            } else {
                Step::Shape
            })
        } else if goal == Goal::Group && shapes.len() < 2 {
            Some(Step::Partner)
        } else if matches!(goal, Goal::Reveal | Goal::Timer) && label.is_none() {
            Some(Step::Label)
        } else if goal == Goal::Link && frames.len() < 2 {
            Some(Step::Destination)
        } else if goal == Goal::Link && artwork(1).next().is_none() {
            Some(Step::Artwork)
        } else {
            None
        };
        Self {
            frames,
            shapes,
            label,
            needs,
        }
    }

    pub fn with_target(mut self, id: Option<ElementId>) -> Self {
        if let Some(i) = self.shapes.iter().position(|e| Some(e.id) == id) {
            self.shapes.swap(0, i);
        }
        self
    }

    pub fn remap(&self, source: &str) -> Option<String> {
        if self.needs.is_some() {
            return None;
        }
        Some(crate::animation::rewrite_refs(source, |word, _| {
            match word {
                "@frame1" => self.frames.first().copied(),
                "@circle1" => self.shapes.first().copied(),
                "@circle2" => self.shapes.get(1).copied(),
                "@label1" => self.label,
                "@frame2" => self.frames.get(1).copied(),
                _ => None,
            }
            .map(Element::reference)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn compile(source: &str) -> Result<Timeline, String> {
        let bound = crate::animation::rewrite_refs(source, |word, _| {
            ["@frame1", "@circle1", "@circle2", "@label1", "@frame2"]
                .iter()
                .position(|role| word == *role)
                .map(|i| (i + 1).to_string())
        });
        crate::animation::compile(&bound)
    }
    #[test]
    fn only_the_edited_examples_meet_the_goals() -> Result<(), String> {
        for lesson in lessons()? {
            assert!(
                !lesson
                    .goal
                    .achieved(&compile(lesson.example)?, lesson.example),
                "{}",
                lesson.title
            );
            assert!(!lesson.syntax.is_empty() && !lesson.task.is_empty());
            let mut lines: Vec<_> = lesson.example.lines().collect();
            lines.splice(lesson.target.clone(), lesson.edit.lines());
            let changed = lines.join("\n");
            assert!(
                lesson.goal.achieved(&compile(&changed)?, &changed),
                "{}",
                lesson.title
            );
            let still = "frame 1\ncamera\nwait 500";
            assert!(
                !lesson.goal.achieved(&compile(still)?, still),
                "{}",
                lesson.title
            );
        }
        Ok(())
    }

    #[test]
    fn shader_goals_check_returned_channels_and_render_every_thumbnail() -> Result<(), String> {
        for lesson in lessons()?.iter().filter(|l| l.goal.is_shader()) {
            let pixels = lesson.shader_preview()?;
            assert!(
                pixels
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel != &pixels.rgba[..4]),
                "{}",
                lesson.title
            );
            let unused = "frame 1\nshader 2 0 4000\nfloat unused = sin(time + length(p.x, p.y)) + mix(0, 1, uv.y) + fbm(p.x, p.y);\nreturn vec3(0, 1, 0);\nend";
            assert!(!lesson.goal.achieved(&compile(unused)?, unused));
        }
        let custom = "frame 1\nshader 2 0 2000\nfloat sky = noise(uv.y, uv.x);\nreturn vec3(0, sky, 1);\nend";
        let clip = compile(custom)?;
        assert!(Goal::Shader(ShaderSkill::Clouds).achieved(&clip, custom));
        assert!(!Goal::Shader(ShaderSkill::Window).achieved(&clip, custom));
        Ok(())
    }

    #[test]
    fn different_rises_are_valid() -> Result<(), String> {
        for (key, valid) in [
            ("after 550 2 15 0.1 -0.5", true),
            ("at 0 1 0 0 -0.1", false),
            ("after 550 1 0 0 0.1", false),
        ] {
            let s = format!("frame 42\nobject 78\n{key}");
            assert_eq!(Goal::Rise.achieved(&compile(&s)?, &s), valid);
        }
        Ok(())
    }
}
