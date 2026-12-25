//! Pose samples refer to the final, editable board. The generated clip
//! reconstructs the earlier poses without rewinding document history.
use super::*;
use e6_editor::animation::{Action, Key, Mode, Timeline, Track};
use e6_scene::Easing;

#[derive(Clone, Copy, PartialEq)]
struct Pose {
    bounds: Aabb,
    rotation: f32,
    color: u32,
    mirror: (bool, bool),
    outline: (u32, f32),
}

impl From<&Element> for Pose {
    fn from(e: &Element) -> Self {
        Self {
            bounds: e.bounds,
            rotation: e.rotation,
            color: e.color,
            mirror: (e.diagram.flip_x, e.diagram.flip_y),
            outline: (e.stroke_color, e.stroke_width),
        }
    }
}

#[derive(Default)]
pub(super) struct Motion {
    time: u32,
    samples: BTreeMap<ElementId, Vec<(u32, Pose)>>,
    extent: BTreeMap<ElementId, Aabb>,
    count: usize,
    labels: BTreeMap<ElementId, Vec<(u32, String)>>,
    label_bytes: usize,
    exceeded: bool,
}

impl Motion {
    pub fn capture(&mut self, old: &Element, new: &Element, start: u32, interval: u32) {
        if new.kind == ElementKind::Frame || new.hidden || new.locked {
            return;
        }
        let (a, b) = (Pose::from(old), Pose::from(new));
        if a == b && old.text == new.text {
            return;
        }
        if self.count >= 8192 {
            self.exceeded = true;
            return;
        }
        if old.text != new.text {
            let labels = self.labels.entry(new.id).or_default();
            if labels.is_empty() {
                self.label_bytes += old.text.len();
                labels.push((0, old.text.clone()));
            }
            self.label_bytes += new.text.len();
            if self.label_bytes > 32768 {
                self.exceeded = true;
                return;
            }
            labels.push((start + interval, new.text.clone()));
        }
        let points = self.samples.entry(new.id).or_default();
        if points.last() != Some(&(start, a)) {
            points.push((start, a));
        }
        self.time = start + interval;
        points.push((self.time, b));
        self.count += 1;
        for e in [old, new] {
            if let Some(bounds) = Aabb::from_points(&e.rotated_corners()) {
                self.extent
                    .entry(new.id)
                    .and_modify(|b| *b = b.union(bounds))
                    .or_insert(bounds);
            }
        }
    }

    pub fn now(&self) -> u32 {
        self.time
    }
    pub fn bounds(&self, id: ElementId) -> Option<Aabb> {
        self.extent.get(&id).copied()
    }

    pub fn source(&self, stage: &Element, elements: &[Element]) -> Result<String, String> {
        if self.exceeded {
            return Err(
                "Animation exceeds 8192 changes or 32 KiB of labels. The command recording remains available".into(),
            );
        }
        let mut clip = Timeline {
            frame: stage.id,
            mode: Mode::Once,
            tracks: vec![],
            events: vec![],
            next: None,
        };
        let size = stage.bounds.size();
        let participants = elements
            .iter()
            .filter(|e| !e.hidden && self.samples.contains_key(&e.id))
            .count();
        if participants > 32 {
            return Err("Use at most 32 moving objects per recording. The macro is intact".into());
        }
        let limit = 512 / participants.max(1);
        for e in elements.iter().filter(|e| !e.hidden) {
            let Some(samples) = self.samples.get(&e.id) else {
                continue;
            };
            let mut keys = Vec::new();
            let pivot = e.rotation_center();
            let base = e.bounds.size();
            let mut turn = 0.;
            let mut prior = e.rotation.to_degrees();
            if let Some(labels) = self.labels.get(&e.id) {
                clip.events.extend(
                    labels
                        .iter()
                        .map(|(ms, s)| (*ms, Action::Text(e.id, s.clone()))),
                );
            }
            let mut previous_mirror = None;
            let mut previous_outline = None;
            let has_mirrors = samples.windows(2).any(|s| s[0].1.mirror != s[1].1.mirror);
            let has_outlines = samples.windows(2).any(|s| s[0].1.outline != s[1].1.outline);
            let mut previous_color = None;
            let has_colors = samples.windows(2).any(|s| s[0].1.color != s[1].1.color);
            for (ms, pose) in samples {
                let initial = previous_color.is_none()
                    && previous_outline.is_none()
                    && previous_mirror.is_none();
                let ms = if initial { 0 } else { *ms };
                if has_mirrors && previous_mirror != Some(pose.mirror) {
                    clip.events
                        .push((ms, Action::Mirror(e.id, pose.mirror.0, pose.mirror.1)));
                    previous_mirror = Some(pose.mirror);
                }
                if has_outlines && previous_outline != Some(pose.outline) {
                    clip.events
                        .push((ms, Action::Outline(e.id, pose.outline.0, pose.outline.1)));
                    previous_outline = Some(pose.outline);
                }
                if has_colors && previous_color != Some(pose.color) {
                    clip.events.push((ms, Action::Color(e.id, pose.color)));
                    previous_color = Some(pose.color);
                }
            }
            // Keep the endpoints, distribute the remaining sample budget
            // evenly, and unwrap turns backwards from the final board angle.
            let count = samples.len().min(limit);
            for i in (0..count).rev() {
                let (ms, pose) = samples[i * (samples.len() - 1) / (count - 1)];
                let angle = pose.rotation.to_degrees();
                turn += (angle - prior + 180.).rem_euclid(360.) - 180.;
                prior = angle;
                let scale = |v, original| if original == 0. { 1. } else { v / original };
                let sx = scale(pose.bounds.size().width, base.width);
                let sy = scale(pose.bounds.size().height, base.height);
                let orbit =
                    e6_scene::geom::rotate_about(e.bounds.center(), pivot, turn.to_radians());
                let center = pose.bounds.center();
                let offset = Point::new(
                    (center.x - pivot.x - (orbit.x - pivot.x) * sx) / size.width,
                    (center.y - pivot.y - (orbit.y - pivot.y) * sy) / size.height,
                );
                let key = Key {
                    ms,
                    scale: sx,
                    scale_y: (sy != sx).then_some(sy),
                    turn,
                    offset,
                    easing: Easing::Linear,
                    ..Key::ZERO
                };
                if !key.valid() {
                    return Err(
                        "Recorded transform exceeds timeline limits. The macro is intact".into(),
                    );
                }
                keys.push(key);
            }
            keys.reverse();
            if let Some(first) = keys.first_mut() {
                // Hold an object's first pose until its own first edit.
                first.easing = Easing::Hold;
                if first.ms > 0 {
                    let initial = Key { ms: 0, ..*first };
                    if keys.len() == limit {
                        keys.remove(1);
                    }
                    keys.insert(0, initial);
                }
            }
            clip.tracks.push(Track {
                object: Some(e.id),
                members: vec![],
                keys,
            });
        }
        if clip.tracks.is_empty() {
            return Ok(String::new());
        }
        clip.events.sort_by_key(|(ms, _)| *ms);
        let source = clip.source();
        e6_editor::animation::compile(&source)?.check(Some(stage.id), elements)?;
        Ok(source)
    }
}
