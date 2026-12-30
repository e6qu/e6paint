//! Slide membership follows the editable canvas. Only a story's path is scoped.
use super::*;
use e6_editor::{
    catalog::{inside, parent_of, story_key},
    decks::legacy_playback,
};
use e6_scene::{CameraStep, PortalScene, PresentationPlayback};
use std::collections::BTreeSet;

pub(super) struct SlideScope {
    id: ElementId,
    bounds: Aabb,
    tags: BTreeSet<String>,
}

impl SlideScope {
    pub(super) fn new(frame: &Element, frames: &[Element]) -> Self {
        Self {
            id: frame.id,
            bounds: frame.bounds,
            tags: frames
                .iter()
                .filter(|f| f.id == frame.id || inside(frame.bounds, f.bounds))
                .map(|f| format!("el_{}", f.id.raw()))
                .collect(),
        }
    }

    pub(super) fn contains(&self, e: &Element, shaped: bool) -> bool {
        if e.kind == ElementKind::Frame {
            return e.id == self.id || inside(self.bounds, e.bounds);
        }
        match &e.frame {
            Some(tag) => {
                self.tags.contains(tag) && (shaped || self.bounds.contains(e.bounds.center()))
            }
            None => self.bounds.contains(e.bounds.center()),
        }
    }
}

impl BoardApi {
    /// An active presentation with no deck is the whole-board path. A slide
    /// on that path may itself belong to a deck or start an animation.
    pub(super) fn playback_deck(&self, frame: &Element) -> Option<String> {
        if self.present.is_some() && self.deck.is_none() {
            None
        } else {
            story_key(frame)
        }
    }

    pub(super) fn begin_path(&mut self, index: usize) {
        if self.present.is_some() {
            self.present_at(index, self.last_viewport);
            return;
        }
        let frames = self.presentation_frames();
        let Some(start) = frames.get(index) else {
            return;
        };
        self.deck = story_key(start);
        let Some(index) = self
            .presentation_frames()
            .iter()
            .position(|f| f.id == start.id)
        else {
            return;
        };
        self.present_at(index, self.last_viewport);
    }

    pub(super) fn stored_playback(&self, key: &str) -> Option<PresentationPlayback> {
        self.doc.with_elements(|elements| {
            elements.iter().find_map(|frame| {
                frame
                    .diagram
                    .playback
                    .filter(|_| story_key(frame).as_deref() == Some(key))
            })
        })
    }

    pub(super) fn presentation_settings(&self) -> PresentationPlayback {
        self.deck
            .as_deref()
            .map_or_else(PresentationPlayback::default, |key| {
                self.stored_playback(key)
                    .unwrap_or_else(|| legacy_playback(key))
            })
    }

    pub(super) fn deck_infinite(&self, key: &str) -> bool {
        self.doc
            .deck_infinite_setting(key)
            .unwrap_or_else(|| key.starts_with("story:ultra:") || key.starts_with("story:art:"))
    }

    pub(super) fn immersive(&self) -> bool {
        self.presentation_settings().portal_scene == PortalScene::Immersive
    }

    pub(super) fn ultra(&self) -> bool {
        self.deck
            .as_deref()
            .is_some_and(|key| self.deck_infinite(key))
    }

    pub(super) fn default_camera_step(&self, index: usize, frame: &Element) -> CameraStep {
        self.camera_step_for_path(self.deck.as_deref(), index, frame)
    }

    pub(super) fn camera_step_for_path(
        &self,
        deck: Option<&str>,
        index: usize,
        frame: &Element,
    ) -> CameraStep {
        if let Some(step) = frame.button.last().filter(|s| s.target == frame.id) {
            return *step;
        }
        if let Some(key) = deck
            && self.stored_playback(key).is_none()
        {
            let style = legacy_playback(key).portal_scene;
            if style != PortalScene::Framed {
                return e6_editor::catalog::looping_camera_step(
                    index,
                    frame.id,
                    style == PortalScene::Immersive,
                );
            }
        }
        CameraStep::fit(frame.id)
    }

    pub(super) fn portal(&self, frames: &[Element]) -> Option<Aabb> {
        let settings = self.presentation_settings();
        if !self.ultra()
            || frames.len() < 2
            || (settings.portal_scene != PortalScene::Framed
                && !frames.windows(2).all(|p| inside(p[0].bounds, p[1].bounds)))
        {
            return None;
        }
        let b = frames.last()?.bounds;
        let size = frames.first()?.bounds.size();
        let scale = settings.portal_scale
            * (b.size().width / size.width).min(b.size().height / size.height);
        Some(Aabb::from_min_size(
            Point::new(
                b.min.x + b.size().width * settings.portal_center.x - size.width * scale * 0.5,
                b.min.y + b.size().height * settings.portal_center.y - size.height * scale * 0.5,
            ),
            Size::new(size.width * scale, size.height * scale),
        ))
    }

    pub(super) fn dive(&mut self, frames: &[Element], portal: Aabb) {
        self.fill_editor = None;
        // The script clock starts after the dive, so a first key or a linked
        // animation cannot replace the portal transition mid-flight.
        let enter = !frames[0].script.is_empty() && !self.chrome.reduced_motion;
        if enter {
            self.animation = None;
            self.steps.clear();
            self.present = Some(0);
            self.fly_to(self.slide_camera(frames[0].bounds, self.last_viewport));
        } else {
            self.show_slide(0, frames, self.last_viewport);
        }
        let destination = if let Some(first) = frames[0].button.first() {
            self.camera_for_step(portal, self.last_viewport, *first)
        } else {
            self.slide_camera(portal, self.last_viewport)
        };
        if let Some(tween) = &mut self.camera_tween {
            // Fly through a live miniature. Swap to the full-size original at
            // the matching projection, before floating point precision erodes.
            tween.enter = enter.then_some(frames[0].id);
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
            .filter(|(i, f)| {
                f.bounds.contains(at) && (self.overview || parent_of(frames, *i) == Some(current))
            })
            .min_by(|(_, a), (_, b)| {
                let area = |e: &Element| e.bounds.size().width * e.bounds.size().height;
                area(a).total_cmp(&area(b))
            })
            .map(|(i, _)| i)
    }

    pub(super) fn slide_scope(
        &self,
        elements: &mut Vec<Element>,
        frames: &[Element],
        selected: &Element,
    ) -> Option<SlideScope> {
        if self.deck.is_some() {
            let tags: BTreeSet<_> = frames
                .iter()
                .map(|f| format!("el_{}", f.id.raw()))
                .collect();
            elements.retain(|e| {
                if e.kind == ElementKind::Frame {
                    return frames.iter().any(|f| f.id == e.id);
                }
                if let Some(tag) = &e.frame {
                    return tags.contains(tag);
                }
                frames.iter().any(|f| f.bounds.contains(e.bounds.center()))
            });
        }
        (!self.immersive() && !self.overview && self.camera_tween.is_none())
            .then(|| SlideScope::new(selected, frames))
    }

    pub(super) fn filter_slide(&self, elements: &mut Vec<Element>) -> Result<(), String> {
        let Some(index) = self.present else {
            return Ok(());
        };
        let frames = self.presentation_frames();
        let selected = frames.get(index).ok_or("The active slide is unavailable")?;
        let scope = self.slide_scope(elements, &frames, selected);
        let portal = self.portal(&frames);
        if portal.is_none()
            && let Some(scope) = &scope
        {
            elements.retain(|e| scope.contains(e, self.stage_has_fill(e)));
        }
        Self::apply_preview_fills(&self.preview_fills, elements.iter_mut())?;
        if let Some(portal) = portal
            && let Some(root) = frames.first()
        {
            // Membership comes from authored positions. Sample each element
            // once before projection gives multiple copies the same identity.
            let active = scope.as_ref().map(|scope| {
                elements
                    .iter()
                    .filter(|e| scope.contains(e, e.has_shape_fill()))
                    .map(|e| e.id)
                    .collect::<BTreeSet<_>>()
            });
            let framed = self.presentation_settings().portal_scene == PortalScene::Framed;
            let aperture = framed.then(|| {
                elements
                    .iter()
                    .filter(|e| e.id == root.id || inside(root.bounds, e.bounds))
                    .map(|e| e.id)
                    .collect::<BTreeSet<_>>()
            });
            self.sample_display(elements)?;
            let mut copy = elements
                .iter()
                .filter(|e| aperture.as_ref().is_none_or(|ids| ids.contains(&e.id)))
                .cloned()
                .collect::<Vec<_>>();
            project_layer(&mut copy, root.bounds, portal);
            if self.immersive()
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
            if let (Some(active), Some(scope)) = (active, &scope) {
                elements.retain(|e| active.contains(&e.id));
                copy.retain(|e| scope.contains(e, e.has_shape_fill()));
            }
            elements.extend(copy);
        } else {
            self.sample_display(elements)?;
        }
        self.expand_animation_portal(elements);
        Ok(())
    }
}

pub(super) struct ScriptedView {
    animation: Option<animation::Animation>,
    camera: Camera,
    angle: f32,
    shear: f32,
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
        self.fill_editor = None;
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
        } else if !self.overview
            && let Err(error) = self.refresh_fill_clock()
        {
            self.fail(error);
        }
        if self.animation.is_some() {
            self.camera_tween = None;
            self.camera = view.camera;
            self.angle = view.angle;
            self.shear = view.shear;
        } else {
            self.fly_affine(view.camera, view.angle, view.shear, PRESENT_TWEEN);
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
                a.code = None;
                a
            }),
            camera: self.camera,
            angle: self.angle,
            shear: self.shear,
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
        if let [step] = steps.as_slice()
            && *step == CameraStep::fit(step.target)
        {
            let target = self.element(step.target)?;
            if !target.script.is_empty() {
                let clip = self.validate_script(Some(target.id), &target.script)?;
                self.record_animation();
                return self.start_authored_animation(clip, &target);
            }
        }
        self.steps = steps.into();
        self.run_steps()
    }
    pub(super) fn run_steps(&mut self) -> Result<(), String> {
        while let Some(step) = self.steps.pop_front() {
            self.fill_editor = None;
            let frames = self.presentation_frames();
            let start = self.scripted_view(&frames);
            self.animation = None;
            let frame = self.element(step.target)?;
            let key = self.playback_deck(&frame);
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
            self.start_fill_clock(&frame, step);
            let to = self.camera_for_step(frame.bounds, self.last_viewport, step);
            self.fly_affine(
                to,
                step.rotation.to_radians(),
                step.shear,
                Duration::from_millis(step.duration_ms.into()),
            );
            if let Some(tween) = &mut self.camera_tween {
                tween.easing = step.easing;
                break;
            }
        }
        Ok(())
    }
    pub(super) fn unskew(&self, p: Point, pivot: Point) -> Point {
        Point::new(p.x - self.shear * (p.y - pivot.y), p.y)
    }
    pub(super) fn display_point(&self, p: Point) -> Point {
        let pivot = self.viewport_center_world();
        let q = e6_scene::geom::rotate_about(p, pivot, self.angle);
        Point::new(q.x + self.shear * (q.y - pivot.y), q.y)
    }
    pub(super) fn unturn(&self, p: Point) -> Point {
        let pivot = self.viewport_center_world();
        e6_scene::geom::unrotate_about(self.unskew(p, pivot), pivot, self.angle)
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
