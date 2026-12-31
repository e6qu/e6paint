//! Runtime for authored clips. A single clock samples every track. Linked
//! scenes advance on a later tick, never recursively inside navigation.
//! The player keeps the authored source with the clip for in-place rehearsal.
use super::*;
use e6_editor::animation::{Mode, Timeline, compile};
use e6_scene::CameraStep;
use serde_json::{Value, json};

#[derive(Clone)]
pub(super) struct ScriptOwner {
    id: ElementId,
    saved: String,
}

#[derive(Clone)]
pub(super) struct Animation {
    #[cfg(target_arch = "wasm32")]
    pub(super) saved_slide: bool,
    pub(super) inspecting: bool,
    pub(super) clip: Timeline,
    pub(super) source: Option<String>,
    pub(super) owner: Option<ScriptOwner>,
    pub(super) bounds: Aabb,
    pub(super) fill_end: u32,
    fixed_camera: Option<CameraStep>,
    elapsed: u64,
    running: Option<Instant>,
    pub(super) ms: u32,
    pub(super) code: Option<e6_ui::PlaybackCode>,
}

pub(super) fn cues(clip: &Timeline) -> Value {
    Value::Array(
        clip.cues()
            .map(|(time_ms, label)| json!({"time_ms":time_ms,"label":label}))
            .collect(),
    )
}

impl Animation {
    pub(super) fn pause(&mut self) {
        self.running = None
    }
    pub(super) fn running(&self) -> bool {
        self.running.is_some()
    }
    pub(super) fn duration(&self) -> u32 {
        self.clip.duration().max(self.fill_end)
    }
    pub(super) fn state(&self) -> Value {
        json!({"time_ms":self.ms,"duration_ms":self.duration(),"playing":self.running(),
            "locator":self.clip.locator(self.ms),"caption":self.clip.caption(self.ms),"cues":cues(&self.clip),"cue":self.clip.cues().rfind(|(t,_)|*t<=self.ms).map(|(_,s)|s),
            "inspecting":self.inspecting,"mode":self.clip.mode.name(),"frame":self.clip.frame,"next":self.clip.next})
    }
}

impl BoardApi {
    fn fill_end(
        &self,
        frame: &Element,
        draft: Option<(ElementId, &e6_scene::appearance::Appearance)>,
    ) -> u32 {
        let frames = self.frames_in_deck(self.playback_deck(frame).as_deref());
        let scope = story::SlideScope::new(frame, &frames);
        self.doc.with_elements(|elements| {
            elements
                .iter()
                .filter(|e| !e.hidden && scope.contains(e, true))
                .filter_map(|e| {
                    if let Some((id, appearance)) = draft
                        && e.id == id
                    {
                        return Some(appearance);
                    }
                    self.preview_fills
                        .get(&e.id)
                        .or(e.appearance.as_ref())
                        .map(|value| value.as_ref())
                })
                .map(e6_scene::appearance::Appearance::last_shader_time)
                .max()
                .unwrap_or(0)
        })
    }

    pub(super) fn start_fill_clock(&mut self, frame: &Element, step: CameraStep) {
        let fill_end = self.fill_end(frame, None);
        if fill_end > 0 {
            self.animation = Some(Animation {
                #[cfg(target_arch = "wasm32")]
                saved_slide: frame.script.is_empty(),
                inspecting: false,
                clip: Timeline {
                    events: Vec::new(),
                    frame: frame.id,
                    tracks: Vec::new(),
                    mode: Mode::Once,
                    next: None,
                },
                source: None,
                owner: None,
                bounds: frame.bounds,
                fill_end,
                fixed_camera: Some(step),
                elapsed: 0,
                ms: 0,
                code: None,
                running: (!self.chrome.reduced_motion).then(Instant::now),
            });
        }
    }

    pub(super) fn fill_rehearsal_time(
        &self,
        id: ElementId,
        draft: &e6_scene::appearance::Appearance,
    ) -> Result<u32, String> {
        let index = self.present.ok_or("Open a slide to run its fill shaders")?;
        let frames = self.presentation_frames();
        let frame = frames.get(index).ok_or("The active slide is unavailable")?;
        let end = self.fill_end(frame, Some((id, draft)));
        Ok(self
            .animation
            .as_ref()
            .map_or(0, |a| a.ms.min(a.clip.duration().max(end))))
    }

    pub(super) fn refresh_fill_clock(&mut self) -> Result<(), String> {
        let index = self.present.ok_or("Open a slide to run its fill shaders")?;
        let frames = self.presentation_frames();
        let frame = frames.get(index).ok_or("The active slide is unavailable")?;
        let fill_end = self.fill_end(frame, None);
        if fill_end == 0 && self.animation.as_ref().is_some_and(|a| a.source.is_none()) {
            self.animation = None;
        } else if let Some(a) = &mut self.animation {
            let before = a.duration();
            a.fill_end = fill_end;
            let duration = a.duration();
            if before != duration {
                let reverse = a.clip.mode == Mode::PingPong
                    && before > 0
                    && a.elapsed / u64::from(before) % 2 == 1;
                let previous = a.ms;
                a.ms = a.ms.min(duration);
                a.elapsed = match a.clip.mode {
                    Mode::Out => u64::from(duration - a.ms),
                    Mode::PingPong if reverse => 2 * u64::from(duration) - u64::from(a.ms),
                    _ => u64::from(a.ms),
                };
                if a.ms != previous && !a.inspecting {
                    self.sample_pose();
                }
            }
        } else if fill_end > 0 {
            let step = self.default_camera_step(index, frame);
            self.start_fill_clock(frame, step);
            if let Some(a) = &mut self.animation {
                a.pause();
            }
        }
        Ok(())
    }

    pub(super) fn validate_script(
        &self,
        owner: Option<ElementId>,
        source: &str,
    ) -> Result<Timeline, String> {
        self.doc.with_elements(|es| {
            let clip = compile(&e6_editor::animation::resolve(source, es)?)?;
            clip.check(owner, es)?;
            Ok(clip)
        })
    }

    pub(super) fn start_animation(
        &mut self,
        clip: Timeline,
        source: &str,
        at: Option<u32>,
    ) -> Result<(), String> {
        let frame = self.element(clip.frame)?;
        let key = self.playback_deck(&frame);
        let index = self
            .frames_in_deck(key.as_deref())
            .iter()
            .position(|f| f.id == frame.id)
            .ok_or("Animation frame unavailable")?;
        let fill_end = self.fill_end(&frame, None);
        let d = clip.duration().max(fill_end);
        if at.is_some_and(|t| t > d) {
            return Err("Time exceeds clip duration".into());
        }
        let start = if self.chrome.reduced_motion {
            if clip.mode == Mode::Out || clip.cues().next().is_some() {
                0
            } else {
                d
            }
        } else {
            clip.mode.position(0, d)
        };
        let ms = at.unwrap_or(start);
        let play = at.is_none() && !self.chrome.reduced_motion && d > 0;
        self.end_editing();
        self.fill_editor = None;
        self.previous_view.get_or_insert(self.camera);
        self.steps.clear();
        self.camera_tween = None;
        self.overview = false;
        self.context_at = None;
        self.deck = key;
        self.present = Some(index);
        self.animation = Some(Animation {
            #[cfg(target_arch = "wasm32")]
            saved_slide: !frame.script.is_empty()
                && compile(&frame.script).is_ok_and(|s| s == clip),
            inspecting: false,
            elapsed: u64::from(if clip.mode == Mode::Out { d - ms } else { ms }),
            clip,
            source: Some(source.to_owned()),
            owner: None,
            bounds: frame.bounds,
            fill_end,
            fixed_camera: None,
            ms,
            code: None,
            running: play.then(Instant::now),
        });
        self.sample_pose();
        Ok(())
    }

    pub(super) fn start_authored_animation(
        &mut self,
        clip: Timeline,
        owner: &Element,
    ) -> Result<(), String> {
        self.start_animation(clip, &owner.script, None)?;
        self.track_animation_owner(owner);
        Ok(())
    }

    pub(super) fn track_animation_owner(&mut self, owner: &Element) {
        if let Some(animation) = &mut self.animation {
            animation.owner = Some(ScriptOwner {
                id: owner.id,
                saved: owner.script.clone(),
            });
        }
    }

    pub(super) fn rehearsal_owner(&self) -> Option<ElementId> {
        self.animation
            .as_ref()?
            .owner
            .as_ref()
            .map(|owner| owner.id)
    }

    pub(super) fn rehearse_code(
        &mut self,
        source: String,
        elements: &[Element],
    ) -> Result<(), String> {
        let mut candidate = self.animation.clone().ok_or("No active animation")?;
        let clip = self.validate_script(candidate.owner.as_ref().map(|owner| owner.id), &source)?;
        if clip.frame != candidate.clip.frame {
            return Err("Keep the current slide as the frame for this preview".into());
        }
        let ms = candidate.ms.min(clip.duration().max(candidate.fill_end));
        #[cfg(target_arch = "wasm32")]
        {
            candidate.saved_slide = elements.iter().any(|e| {
                e.id == clip.frame
                    && !e.script.is_empty()
                    && compile(&e.script).is_ok_and(|saved| saved == clip)
            });
        }
        if let Some(code) = &mut candidate.code {
            code.draft.clone_from(&source);
            code.error = None;
        }
        candidate.source = Some(source);
        candidate.clip = clip;
        candidate.fixed_camera = None;

        // Validate the same composition the canvas will use, including live fill drafts.
        let previous = self.animation.replace(candidate);
        let view = (self.camera, self.angle, self.shear, self.auto_play);
        let result = self
            .control_animation(Some(ms), false)
            .and_then(|()| self.painted_viewport(elements.to_vec()).map(|_| ()));
        if result.is_err() {
            self.animation = previous;
            (self.camera, self.angle, self.shear, self.auto_play) = view;
        }
        result
    }

    pub(super) fn inspecting_code(&self) -> bool {
        self.animation
            .as_ref()
            .is_some_and(|a| a.source.is_some() && a.code.is_some())
    }

    pub(super) fn draw_playback_code(
        &mut self,
        ctx: &egui::Context,
        elements: &[Element],
        preview: Result<&[Element], &str>,
    ) {
        let owner = self.animation.as_ref().and_then(|a| {
            let owner = a.owner.as_ref()?;
            let element = elements
                .iter()
                .find(|e| e.id == owner.id && !e.locked && !e.hidden)?;
            Some((owner.id, element.script == owner.saved))
        });
        let can_save = self.can_author() && owner.is_some();
        let Some(a) = &mut self.animation else {
            return;
        };
        let duration = a.duration();
        let (Some(source), Some(code)) = (&a.source, &mut a.code) else {
            return;
        };
        let action = code.show(
            ctx,
            e6_ui::PlaybackCodeView {
                source,
                can_save,
                clip: &a.clip,
                ms: a.ms,
                duration,
                preview,
                bounds: self.camera.viewport_aabb(self.last_viewport),
                shear: self.shear,
                dark: self.chrome.dark,
                elements,
            },
        );
        if action.full {
            self.perform_toolbar(HudCommand::ViewSource(None));
            return;
        }
        let outcome = if action.edit_on_board {
            let draft = code.draft.clone();
            match owner {
                Some((id, true)) => self.edit_presentation(Some(id), PresentationEditor::Code, Some(&draft)).map(|_| ()),
                Some((_, false)) => Err("The saved action changed. Copy your draft and reopen the editor to review the current action.".into()),
                None => Err("The animation owner is no longer available.".into()),
            }
        } else if action.run {
            let draft = code.draft.clone();
            self.rehearse_code(draft, elements)
        } else if let Some(time) = action.seek {
            self.control_animation(Some(time), false)
        } else {
            Ok(())
        };
        if let Some(a) = &mut self.animation {
            if action.close {
                a.code = None;
            } else if (action.run || action.seek.is_some() || action.edit_on_board)
                && let Some(code) = &mut a.code
            {
                code.error = outcome.err();
            }
        }
        if action.close || action.run || action.seek.is_some() || action.edit_on_board {
            ctx.request_repaint();
        }
    }

    /// Inspecting a detail suspends both clocks while retaining the sampled
    /// object poses. A seek or resume returns to the authored camera path.
    pub(super) fn inspect_view(&mut self) {
        self.auto_play = None;
        self.camera_tween = None;
        self.steps.clear();
        if let Some(a) = &mut self.animation {
            a.pause();
            a.inspecting = true;
        }
    }

    pub(super) fn sample_pose(&mut self) {
        if let Some(a) = &self.animation {
            if let Some(step) = a.fixed_camera {
                if self.camera_tween.is_none() {
                    self.camera = self.camera_for_step(a.bounds, self.last_viewport, step);
                    self.angle = step.rotation.to_radians();
                    self.shear = step.shear;
                }
                return;
            }
            let k = a.clip.camera(a.ms);
            let mut s = e6_scene::CameraStep::fit(a.clip.frame);
            s.zoom = k.scale;
            s.translation = k.offset;
            self.camera = self.camera_for_step(a.bounds, self.last_viewport, s);
            if a.clip.mode.recursive() {
                self.camera.origin.y = a.bounds.center().y + a.bounds.size().height * k.offset.y
                    - self.last_viewport.height * 0.5 / self.camera.zoom;
            }
            self.angle = k.turn.to_radians();
            self.shear = k.shear;
        }
    }

    pub(super) fn control_animation(
        &mut self,
        time: Option<u32>,
        play: bool,
    ) -> Result<(), String> {
        let a = self.animation.as_mut().ok_or("No active animation")?;
        let d = a.duration();
        if time.is_some_and(|v| v > d) {
            return Err("Time exceeds clip duration".into());
        }
        if play && self.chrome.reduced_motion {
            return Err("Turn off Reduce motion to play. Seeking is still available.".into());
        }
        if let Some(t) = time {
            a.ms = t;
            a.elapsed = u64::from(if a.clip.mode == Mode::Out { d - t } else { t });
        }
        if play && a.ms == d && a.clip.mode == Mode::Once {
            a.ms = 0;
            a.elapsed = 0;
        }
        a.inspecting = false;
        a.running = (play && d > 0).then(Instant::now);
        self.auto_play = None;
        self.sample_pose();
        Ok(())
    }

    pub(super) fn animation_back(&mut self) -> Result<bool, String> {
        if let Some(a) = &self.animation
            && a.ms > 0
        {
            let t = if let Some((t, _)) = a.clip.cues().rfind(|(t, _)| *t < a.ms) {
                t
            } else {
                a.clip
                    .tracks
                    .iter()
                    .flat_map(|t| &t.keys)
                    .map(|k| k.ms)
                    .filter(|v| *v < a.ms)
                    .max()
                    .unwrap_or(0)
            };
            self.control_animation(Some(t), false)?;
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn tick_animation(&mut self, now: Instant) -> Result<(), String> {
        let Some(a) = &mut self.animation else {
            return Ok(());
        };
        let Some(start) = a.running else {
            return Ok(());
        };
        let d = a.duration();
        let delta = now.saturating_duration_since(start).as_millis() as u64;
        let elapsed = a.elapsed + delta;
        a.ms = a.clip.mode.position(elapsed, d);
        let mut next = None;
        if self.chrome.reduced_motion || (a.ms == d && a.clip.mode == Mode::Once) {
            a.elapsed = elapsed;
            a.running = None;
            if !self.chrome.reduced_motion {
                next = a.clip.next;
            }
        } else {
            // Keep the sub-millisecond part of the clock across paints.
            a.elapsed = elapsed;
            a.running = Some(start + Duration::from_millis(delta));
        }
        self.sample_pose();
        if let Some(id) = next {
            let frame = self.element(id)?;
            let deck = self.playback_deck(&frame);
            let frames = self.frames_in_deck(deck.as_deref());
            let i = frames
                .iter()
                .position(|f| f.id == id)
                .ok_or("Linked slide unavailable")?;
            self.record_animation();
            self.deck = deck;
            self.show_slide(i, &frames, self.last_viewport);
            // Carry frame-time overshoot through links without recursively
            // walking a cycle after a tab wakes up.
            if let Some(next) = &mut self.animation
                && next.running()
            {
                let carry = (elapsed - u64::from(d)).min(u64::from(next.duration()));
                next.elapsed = carry;
                next.ms = next.clip.mode.position(carry, next.duration());
                next.running = Some(now);
                self.sample_pose();
            }
        }
        Ok(())
    }

    pub(super) fn record_animation(&mut self) {
        if self.scripted_history.len() >= 32 {
            self.scripted_history
                .drain(..self.scripted_history.len() - 31);
        }
        self.scripted_history
            .push(self.scripted_view(&self.presentation_frames()));
    }

    pub(super) fn sample_display(&self, elements: &mut [Element]) -> Result<(), String> {
        let ms = self.animation.as_ref().map_or(0, |a| a.ms);
        self.sample_display_at(elements, ms)
    }

    pub(super) fn sample_display_at(
        &self,
        elements: &mut [Element],
        ms: u32,
    ) -> Result<(), String> {
        let nodes = elements
            .iter()
            .any(|e| e.diagram.anchors != [None; 2])
            .then(|| {
                elements
                    .iter()
                    .filter(|e| e.is_node())
                    .map(|e| e.id)
                    .collect()
            });
        self.sample_animation(elements, ms)?;
        if let Some(nodes) = nodes {
            e6_doc::resolve_display_links(elements, &nodes);
        }
        Ok(())
    }

    fn sample_animation(&self, elements: &mut [Element], ms: u32) -> Result<(), String> {
        let Some(a) = &self.animation else {
            return Ok(());
        };
        // Iterative fragments can take thousands of operations per pixel.
        // Restore full sampling on pause, inspection and exact seeks.
        let edge=if a.running() && a.clip.events.iter().any(|(_,action)| matches!(action,e6_editor::animation::Action::Shader{program,..} if program.gpu_source().is_some())){
            144
        }else{384};
        a.clip
            .transform_cached(ms, a.bounds, elements, &mut self.shaders.borrow_mut(), edge)?;
        if a.clip.has_instruments() {
            self.survey
                .borrow_mut()
                .sample_clip(&a.clip, ms, elements, |bytes| {
                    e6_doc::decode_image(bytes).map_err(api::error)
                })?;
        } else if !self.overview
            && self
                .deck
                .as_deref()
                .is_some_and(|key| key.starts_with("story:planets:"))
        {
            // Camera transitions retain neighbouring frames for context.
            // Only the active slide follows this clip's clock.
            let active = elements
                .iter_mut()
                .filter(|e| a.bounds.contains(e.bounds.center()));
            self.survey.borrow_mut().sample(active, ms, |bytes| {
                e6_doc::decode_image(bytes).map_err(api::error)
            })?;
        }
        Ok(())
    }

    pub(super) fn expand_animation_portal(&self, elements: &mut Vec<Element>) {
        if let Some(a) = &self.animation
            && let Some(mut portal) = a.clip.portal(a.bounds)
        {
            // Project the same composition at bounded scales. At the wrap the
            // first inset occupies exactly the old frame's screen footprint.
            let layer = elements.clone();
            if layer.len() <= 4000 {
                let mut outside = layer.clone();
                story::project_layer(&mut outside, portal, a.bounds);
                elements.splice(0..0, outside);
            }
            for _ in 0..8 {
                if portal.size().width * self.camera.zoom < 1.
                    || elements.len() + layer.len() > 12000
                {
                    break;
                }
                let mut copy = layer.clone();
                story::project_layer(&mut copy, a.bounds, portal);
                elements.extend(copy);
                let Some(smaller) = a.clip.portal(portal) else {
                    break;
                };
                portal = smaller;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_scene::appearance::{Appearance, Blend, BooleanOp, Compound, Operand, ShaderLayer};
    use std::sync::Arc;

    #[test]
    fn rehearsing_code_uses_draft_coverage_and_keeps_the_last_working_playback()
    -> Result<(), String> {
        let mut app = BoardApi::empty();
        app.last_viewport = Size::new(800., 600.);
        app.chrome.reduced_motion = true;
        let bounds = |width| Aabb::from_min_size(Point::ZERO, Size::new(width, 100.));
        let frame = app
            .doc
            .insert_element(&ElementSpec::simple(ElementKind::Frame, bounds(200.), 0))
            .map_err(api::error)?;
        let mut shape = ElementSpec::simple(ElementKind::Rect, bounds(100.), 0);
        let a = Element::new(ElementId::from_raw(1), ElementKind::Rect, shape.bounds, 0);
        let b = Element::new(
            ElementId::from_raw(2),
            ElementKind::Rect,
            Aabb::from_min_size(Point::new(50., 0.), Size::new(50., 100.)),
            0,
        );
        let mut appearance = Appearance {
            contours: None,
            line_layers: vec![],
            halo: None,
            layers: vec![ShaderLayer {
                name: "Needs blue".into(),
                source: "return vec3(sqrt(input.b - 0.5), 0.0, 1.0);".into(),
                blend: Blend::Replace,
                opacity: 1.,
                enabled: true,
                start_ms: 0,
                end_ms: 1000,
            }],
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Union,
                operands: [
                    Operand::from_element(&a, shape.bounds, "Shape".into()),
                    Operand::from_element(&b, shape.bounds, "Right half".into()),
                ],
            })),
        };
        shape.appearance = Some(Arc::new(appearance.clone()));
        let id = app.doc.insert_element(&shape).map_err(api::error)?;
        app.doc.commit();
        let script = |color| {
            format!(
                "frame {}\nshader {} 0 1000\nreturn vec3({color});\nend",
                frame.raw(),
                id.raw()
            )
        };
        let initial = script("0.0, 0.0, 1.0");
        app.start_animation(app.validate_script(None, &initial)?, &initial, Some(250))?;
        appearance
            .compound
            .as_mut()
            .ok_or("Missing compound")?
            .operation = BooleanOp::Subtract;
        app.preview_fills.insert(id, Arc::new(appearance));
        let elements = app.doc.elements();

        let good = script("sqrt(0.5 - uv.x), 0.0, 1.0");
        app.rehearse_code(good.clone(), &elements)?;
        let view = (app.camera.origin, app.camera.zoom, app.angle, app.shear);
        let rejected = script("1.0, 0.0, 0.0") + "\ncamera\nat ms=0 scale=1.5 turn=25";
        let error = app.rehearse_code(rejected, &elements);
        assert!(matches!(error, Err(message) if message.contains("Needs blue")));
        let animation = app.animation.as_ref().ok_or("Missing animation")?;
        assert_eq!(animation.source.as_deref(), Some(good.as_str()));
        assert_eq!(animation.ms, 250);
        assert_eq!(
            (app.camera.origin, app.camera.zoom, app.angle, app.shear),
            view
        );
        Ok(())
    }
}
