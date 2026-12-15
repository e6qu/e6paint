//! Slide membership follows the editable canvas. Only a story's path is scoped.
use super::*;
use e6_editor::catalog::{ULTRA, inset, inside, parent_of, story_key};

impl BoardApi {
    pub(super) fn begin_path(&mut self, index: usize) {
        let frames = self.presentation_frames();
        let Some(start) = frames.get(index) else {
            return;
        };
        if self.deck.is_none() {
            self.deck = story_key(start);
        }
        let Some(index) = self
            .presentation_frames()
            .iter()
            .position(|f| f.id == start.id)
        else {
            return;
        };
        self.present_at(index, self.last_viewport);
    }

    pub(super) fn art(&self) -> bool {
        self.deck
            .as_deref()
            .is_some_and(|s| s.starts_with("story:art"))
    }
    pub(super) fn ultra(&self) -> bool {
        self.art() || self.deck.as_deref().is_some_and(|d| d.starts_with(ULTRA))
    }

    pub(super) fn portal(&self, frames: &[Element]) -> Option<Aabb> {
        if !self.ultra()
            || frames.len() < 2
            || !frames.windows(2).all(|p| inside(p[0].bounds, p[1].bounds))
        {
            return None;
        }
        let b = frames.last()?.bounds;
        Some(if self.art() {
            e6_editor::catalog::art_inset(b)
        } else {
            inset(b)
        })
    }

    pub(super) fn dive(&mut self, frames: &[Element], portal: Aabb) {
        self.show_slide(0, frames, self.last_viewport);
        let destination = if let Some(first) = frames[0].button.first() {
            self.camera_for_step(portal, self.last_viewport, *first)
        } else {
            self.slide_camera(portal, self.last_viewport)
        };
        if let Some(tween) = &mut self.camera_tween {
            // Fly through a live miniature. Swap to the full-size original at
            // the matching projection, before floating point precision erodes.
            tween.rebase = Some(tween.to);
            tween.to = destination;
        }
        self.laps = self.laps.saturating_add(1);
    }

    pub(super) fn pointed_slide(&self, frames: &[Element], at: Point) -> Option<usize> {
        let current = self.present?;
        frames
            .iter()
            .enumerate()
            .rev()
            .find(|(i, f)| {
                f.bounds.contains(at) && (self.overview || parent_of(frames, *i) == Some(current))
            })
            .map(|(i, _)| i)
    }

    pub(super) fn filter_slide(&self, elements: &mut Vec<Element>) {
        let Some(index) = self.present else { return };
        let frames = self.presentation_frames();
        let Some(selected) = frames.get(index) else {
            return;
        };
        if self.deck.is_some() {
            elements.retain(|e| {
                if e.kind == ElementKind::Frame {
                    return frames.iter().any(|f| f.id == e.id);
                }
                frames.iter().any(|f| f.bounds.contains(e.bounds.center()))
            });
        }
        if let Some(portal) = self.portal(&frames)
            && let Some(root) = frames.first()
        {
            let mut copy = elements.clone();
            project_layer(&mut copy, root.bounds, portal);
            if self.art()
                && let Some(last) = frames.last()
            {
                // Keep the outside of the aperture continuous too. The final
                // flower surrounds the first one on both sides of the rebase.
                let tag = format!("el_{}", last.id.raw());
                let mut outside: Vec<_> = elements
                    .iter()
                    .filter(|e| e.frame.as_ref() == Some(&tag))
                    .cloned()
                    .collect();
                project_layer(&mut outside, portal, root.bounds);
                if let Some(first) = elements.iter_mut().find(|e| e.id == root.id) {
                    first.bounds = first
                        .bounds
                        .union(self.camera.viewport_aabb(self.last_viewport));
                    elements.splice(1..1, outside);
                }
                copy.retain(|e| e.id != root.id);
            }
            elements.extend(copy);
        }
        if self.art() || self.overview || self.camera_tween.is_some() {
            self.animate_display(elements);
            return;
        }
        let active = selected.bounds;
        let allowed: std::collections::HashSet<_> = frames
            .iter()
            .filter(|f| f.id == selected.id || inside(active, f.bounds))
            .map(|f| format!("el_{}", f.id.raw()))
            .collect();
        elements.retain(|e| {
            if e.kind == ElementKind::Frame {
                return e.id == selected.id || inside(active, e.bounds);
            }
            active.contains(e.bounds.center())
                && e.frame.as_ref().is_none_or(|tag| allowed.contains(tag))
        });
        self.animate_display(elements);
    }
}

pub(super) struct ScriptedView {
    animation: Option<animation::Animation>,
    camera: Camera,
    angle: f32,
    deck: Option<String>,
    frame: Option<ElementId>,
    overview: bool,
    laps: u64,
}

impl BoardApi {
    pub(super) fn camera_for_step(
        &self,
        bounds: Aabb,
        viewport: Size,
        step: e6_scene::CameraStep,
    ) -> Camera {
        let mut to = self.slide_camera(bounds, viewport);
        to.zoom_at(
            Point::new(viewport.width * 0.5, viewport.height * 0.5),
            step.zoom,
        );
        to.origin.x += step.translation.x * bounds.size().width;
        to.origin.y += step.translation.y * bounds.size().height;
        to
    }

    pub(super) fn rewind_scripted_move(&mut self) -> bool {
        let Some(view) = self.scripted_history.pop() else {
            return false;
        };
        self.animation = view.animation;
        self.steps.clear();
        self.auto_play = None;
        self.deck = view.deck;
        self.present = view
            .frame
            .and_then(|id| self.presentation_frames().iter().position(|f| f.id == id));
        self.overview = view.overview && self.present.is_some();
        self.laps = view.laps;
        self.context_at = None;
        if self.present.is_none() {
            self.previous_view = None;
            self.deck = None;
        }
        if self.animation.is_some() {
            self.camera_tween = None;
            self.camera = view.camera;
            self.angle = view.angle;
        } else {
            self.fly_to_pose(view.camera, view.angle, PRESENT_TWEEN);
        }
        true
    }

    pub(super) fn check_steps(&self, steps: &[e6_scene::CameraStep]) -> Result<(), String> {
        e6_scene::CameraStep::validate(steps)?;
        for s in steps {
            let frame = self.element(s.target)?;
            if frame.kind != ElementKind::Frame || frame.hidden {
                return Err("Each camera target must be a visible frame".into());
            }
        }
        Ok(())
    }
    pub(super) fn scripted_view(&self, frames: &[Element]) -> ScriptedView {
        ScriptedView {
            animation: self.animation.clone().map(|mut a| {
                a.pause();
                a
            }),
            camera: self.camera,
            angle: self.angle,
            deck: self.deck.clone(),
            frame: self.present.and_then(|i| frames.get(i).map(|f| f.id)),
            overview: self.overview,
            laps: self.laps,
        }
    }
    pub(super) fn play_button(&mut self, steps: Vec<e6_scene::CameraStep>) -> Result<(), String> {
        self.steps.clear();
        // Follow a plain last-to-first link through the nested portal.
        if self.ultra()
            && let [step] = steps.as_slice()
            && *step == e6_scene::CameraStep::fit(step.target)
        {
            let frames = self.presentation_frames();
            if self.present == frames.len().checked_sub(1)
                && frames.first().is_some_and(|f| f.id == step.target)
                && let Some(portal) = self.portal(&frames)
            {
                self.scripted_history.push(self.scripted_view(&frames));
                self.dive(&frames, portal);
                return Ok(());
            }
        }
        self.steps = steps.into();
        self.run_steps()
    }
    pub(super) fn run_steps(&mut self) -> Result<(), String> {
        while let Some(step) = self.steps.pop_front() {
            let frames = self.presentation_frames();
            let start = self.scripted_view(&frames);
            self.animation = None;
            let frame = self.element(step.target)?;
            let key = story_key(&frame);
            let index = self
                .frames_in_deck(key.as_deref())
                .iter()
                .position(|f| f.id == step.target)
                .ok_or("Button target is no longer visible")?;
            if key != self.deck {
                self.laps = 0;
            }
            self.deck = key;
            self.scripted_history.push(start);
            self.present = Some(index);
            self.overview = false;
            self.context_at = None;
            let to = self.camera_for_step(frame.bounds, self.last_viewport, step);
            self.fly_to_pose(
                to,
                step.rotation.to_radians(),
                Duration::from_millis(step.duration_ms.into()),
            );
            if let Some(tween) = &mut self.camera_tween {
                tween.easing = step.easing;
                break;
            }
        }
        Ok(())
    }
    pub(super) fn unturn(&self, p: Point) -> Point {
        e6_scene::geom::unrotate_about(p, self.viewport_center_world(), self.angle)
    }
    pub(super) fn turn_scene(&self, elements: &mut [Element]) {
        if self.angle == 0. {
            return;
        }
        let pivot = self.viewport_center_world();
        for e in elements {
            let c = e.bounds.center();
            let target = e6_scene::geom::rotate_about(c, pivot, self.angle);
            let shift = |p: Point| Point::new(p.x + (target.x - c.x), p.y + (target.y - c.y));
            e.bounds = Aabb {
                min: shift(e.bounds.min),
                max: shift(e.bounds.max),
            };
            for p in &mut e.points {
                *p = shift(*p);
            }
            e.rotation += self.angle;
        }
    }
}

pub(super) fn project_layer(elements: &mut [Element], source: Aabb, dest: Aabb) {
    let k = dest.size().width / source.size().width;
    let project = |p: Point| {
        Point::new(
            dest.min.x + (p.x - source.min.x) * k,
            dest.min.y + (p.y - source.min.y) * k,
        )
    };
    for e in elements {
        e.bounds = Aabb {
            min: project(e.bounds.min),
            max: project(e.bounds.max),
        };
        for p in &mut e.points {
            *p = project(*p);
        }
        e.font_size *= k;
        e.stroke_width *= k;
        e.frame = None;
    }
}
