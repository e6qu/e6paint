//! Practice owns a private document and playhead. Only Keep inserts into the host board.
use super::*;
use e6_editor::tutorial::{Lesson, Scene as Practice, Step, lessons};
use e6_ui::{Drawing, LessonAction, LessonView, TutorialCategory, Workshop};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Home,
    Guide(TutorialCategory),
    Workshop,
}

pub(super) struct Course {
    stage: BoardApi,
    lessons: Vec<Lesson>,
    drafts: Vec<String>,
    completed: Vec<bool>,
    pub(super) current: usize,
    pub(super) open: bool,
    pub(super) page: Page,
    building: bool,
    pub(super) gallery: bool,
    tools: Workshop,
    last_run: String,
    example_target: Option<ElementId>,
    drag_history: Vec<String>,
    drag_origin: Option<egui::Pos2>,
    feedback: Option<Result<bool, String>>,
}

impl Course {
    pub(super) fn running(&self) -> bool {
        self.open && self.stage.in_motion()
    }

    fn new() -> Result<Self, String> {
        let lessons = lessons()?;
        let mut stage = BoardApi::empty();
        stage.inline_stage = true;
        Ok(Self {
            stage,
            drafts: vec![String::new(); lessons.len()],
            completed: vec![false; lessons.len()],
            lessons,
            current: 0,
            open: false,
            page: Page::Home,
            building: true,
            gallery: false,
            tools: Workshop::default(),
            last_run: String::new(),
            example_target: None,
            drag_history: Vec::new(),
            drag_origin: None,
            feedback: None,
        })
    }

    fn needs(&self) -> Option<Step> {
        self.stage
            .doc
            .with_elements(|es| Practice::inspect(es, self.lessons[self.current].goal).needs)
    }

    fn animation_count(&self) -> usize {
        self.lessons
            .partition_point(|lesson| !lesson.goal.is_shader())
    }

    pub(super) fn workshop_category(&self) -> TutorialCategory {
        if self.lessons[self.current].goal.is_shader() {
            TutorialCategory::Shaders
        } else {
            TutorialCategory::Animations
        }
    }

    fn workshop_range(&self) -> std::ops::Range<usize> {
        let boundary = self.animation_count();
        match self.workshop_category() {
            TutorialCategory::Shaders => boundary..self.lessons.len(),
            _ => 0..boundary,
        }
    }

    fn edit(&mut self, building: bool, index: usize) {
        self.gallery = false;
        self.building = building;
        self.stage.animation = None;
        self.stage.present = Some(index);
        self.feedback = None;
        self.last_run.clear();
        self.drag_history.clear();
        self.tools.selected = None;
        self.tools.drawing = match self.needs() {
            Some(Step::Label) => Some(Drawing::Label),
            Some(Step::Shape | Step::Surface | Step::Partner | Step::Artwork) => {
                Some(Drawing::Ellipse)
            }
            _ => None,
        };
    }

    fn select(&mut self, n: usize) -> Result<(), String> {
        self.lessons.get(n).ok_or("Unknown lesson number")?;
        self.current = n;
        self.open = true;
        self.page = Page::Workshop;
        let need = self.needs();
        self.edit(need.is_some(), usize::from(need == Some(Step::Artwork)));
        self.gallery = self.lessons[n].goal.is_shader() && need == Some(Step::Frame);
        Ok(())
    }

    fn start_shader(&mut self, lesson: usize) -> Result<(), String> {
        let n = lesson.checked_sub(1).ok_or("Lessons start at 1")?;
        if !self.lessons.get(n).is_some_and(|l| l.goal.is_shader()) {
            return Err("Choose a shader lesson".into());
        }
        self.select(n)?;
        if self.needs() == Some(Step::Frame) {
            self.apply(LessonAction::Frame { fill: 0xff252653 })?;
        }
        if self.needs() == Some(Step::Surface) {
            self.apply(LessonAction::Draw {
                shape: Drawing::Rect,
                x: 48.,
                y: 27.,
                width: 864.,
                height: 486.,
                fill: 0xffffbd44,
                text: String::new(),
            })?;
        }
        self.edit(false, 0);
        let source = if self.drafts[n].is_empty() {
            self.stage
                .doc
                .with_elements(|es| {
                    Practice::inspect(es, self.lessons[n].goal)
                        .with_target(self.example_target)
                        .remap(self.lessons[n].example)
                })
                .ok_or("Choose a shape for the shader")?
        } else {
            // Resume edits as written, including drafts with compiler errors.
            self.drafts[n].clone()
        };
        self.apply(LessonAction::Run { source })
    }

    fn run(&mut self, source: &str) -> Result<(), String> {
        if let Some(step) = self.needs() {
            return Err(step.prompt().into());
        }
        let frames = self.stage.doc.frames();
        let first = frames.first().ok_or("Create a frame first")?;
        if self.current == 0 {
            let code: Vec<_> = source
                .lines()
                .filter_map(|line| line.split('#').next()?.split_whitespace().next())
                .collect();
            if code.is_empty() {
                return Err(format!(
                    "Start with frame id={} on the first line. Press Enter to see the next instruction.",
                    first.reference()
                ));
            }
            if code == ["frame"] {
                return Err("Now add object id=@name with your shape’s name on a new line.".into());
            }
            if code == ["frame", "object"] {
                return Err("Add a movement on line 3. Try after ms=2000 y=-0.2. Change ms for time and y for height.".into());
            }
        }
        let clip = self.stage.validate_script(Some(first.id), source)?;
        if clip.next == Some(clip.frame) {
            return Err(
                "Use next with a different frame, or loop mode=repeat to start again".into(),
            );
        }
        let solved = self.lessons[self.current].goal.achieved(&clip, source);
        let still = self.lessons[self.current].goal.is_shader()
            && clip.events.len() == 1
            && clip.tracks.iter().all(|track| track.keys.len() <= 1)
            && matches!(&clip.events[0], (0, e6_editor::animation::Action::Shader { program, .. }) if !program.uses_playhead());
        let at = (self.stage.chrome.reduced_motion || still)
            .then(|| clip.mode.position(0, clip.duration()));
        self.stage.scripted_history.clear();
        self.stage.start_animation(clip, source, at)?;
        self.gallery = false;
        self.building = false;
        self.last_run = source.into();
        self.completed[self.current] |= solved;
        self.feedback = Some(Ok(solved));
        Ok(())
    }

    pub(super) fn close(&mut self) {
        self.open = false;
        if let Some(a) = &mut self.stage.animation {
            a.pause()
        }
    }

    fn frame(&self) -> Result<Element, String> {
        self.stage
            .doc
            .frames()
            .get(self.stage.present.ok_or("Choose a frame first")?)
            .cloned()
            .ok_or_else(|| "Create a frame first".into())
    }

    fn insert(&mut self, spec: ElementSpec, index: usize) -> Result<(), String> {
        if spec.color >> 24 != 255 {
            return Err("Choose an opaque color".into());
        }
        let id = self.stage.doc.insert_element(&spec).map_err(api::error)?;
        let base = match spec.kind {
            ElementKind::Frame => "frame",
            ElementKind::Ellipse => "circle",
            ElementKind::Text => "label",
            _ if spec.diagram.form == e6_scene::Form::Triangle => "triangle",
            _ => "rectangle",
        };
        let name = self
            .stage
            .doc
            .with_elements(|es| {
                let used = es
                    .iter()
                    .filter(|e| e.id != id)
                    .map(Element::reference)
                    .collect::<std::collections::BTreeSet<_>>();
                (1..=es.len())
                    .map(|n| format!("{base}{n}"))
                    .find(|s| !used.contains(&format!("@{s}")))
            })
            .ok_or("Could not name this object")?;
        self.stage.doc.set_alias(id, &name).map_err(api::error)?;
        self.stage.doc.commit();
        self.edit(true, index);
        if spec.kind != ElementKind::Frame {
            self.tools.selected = Some(id);
            self.tools.drawing = None;
        }
        Ok(())
    }

    fn update_drafts(&mut self, before: &[Element]) {
        let after = self.stage.doc.elements();
        for draft in &mut self.drafts {
            *draft = e6_editor::animation::rewrite_refs(draft, |token, _| {
                let old = before.iter().find(|e| e.reference() == token)?;
                after
                    .iter()
                    .find(|e| e.id == old.id)
                    .map(Element::reference)
            });
        }
    }

    fn paused_edit(&mut self, edit: Option<(ElementId, Point)>) -> Result<(), String> {
        let a = self
            .stage
            .animation
            .as_ref()
            .ok_or("Run your script first")?;
        if a.running() || self.drafts[self.current] != self.last_run {
            return Err("Run your current draft and pause before dragging".into());
        }
        let ms = a.ms;
        let source = if let Some((id, offset)) = edit {
            let item = self.stage.element(id)?;
            let target = a
                .clip
                .tracks
                .iter()
                .find(|t| t.objects().any(|o| o == item.id))
                .and_then(|t| t.object)
                .unwrap_or(item.id);
            let name = self.stage.element(target)?.reference();
            e6_editor::tutorial::set_position(&self.last_run, &name, ms, offset)?
        } else {
            self.drag_history.last().ok_or("No drag to undo")?.clone()
        };
        let clip = self.stage.validate_script(Some(a.clip.frame), &source)?;
        let solved = self.lessons[self.current].goal.achieved(&clip, &source);
        self.stage.start_animation(clip, &source, Some(ms))?;
        if edit.is_some() {
            if self.drag_history.len() >= 32 {
                self.drag_history.remove(0);
            }
            self.drag_history.push(std::mem::take(&mut self.last_run));
        } else {
            self.drag_history.pop();
        }
        self.drafts[self.current] = source.clone();
        self.last_run = source;
        self.completed[self.current] |= solved;
        self.feedback = Some(Ok(solved));
        Ok(())
    }

    fn apply(&mut self, action: LessonAction) -> Result<(), String> {
        use LessonAction::*;
        match action {
            Open => {
                self.open = true;
                self.page = Page::Workshop;
                Ok(())
            }
            Home => {
                self.close();
                self.open = true;
                self.page = Page::Home;
                Ok(())
            }
            Category { category } => match category {
                TutorialCategory::Animations | TutorialCategory::Shaders => {
                    let lesson = if category == self.workshop_category() {
                        self.current
                    } else if category == TutorialCategory::Shaders {
                        self.animation_count()
                    } else {
                        0
                    };
                    self.select(lesson)?;
                    self.gallery = category == TutorialCategory::Shaders;
                    Ok(())
                }
                _ => {
                    self.close();
                    self.open = true;
                    self.page = Page::Guide(category);
                    Ok(())
                }
            },
            Tour => Err("The board tour requires an editor window".into()),
            StartShader { lesson } => self.start_shader(lesson),
            Select { lesson } => self.select(lesson.checked_sub(1).ok_or("Lessons start at 1")?),
            Read => Ok(()),
            Close => {
                self.close();
                Ok(())
            }
            _ if !self.open || self.page != Page::Workshop => {
                Err("Select a workshop lesson first".into())
            }
            Frame { fill } => {
                let index = self.stage.doc.frames().len();
                if index >= 2 {
                    return Err("The workshop fits two frames".into());
                }
                let bounds = Aabb::from_min_size(
                    Point::new(index as f32 * 1200., 0.),
                    Size::new(960., 540.),
                );
                self.insert(ElementSpec::simple(ElementKind::Frame, bounds, fill), index)?;
                if self.tools.fill == fill {
                    self.tools.fill = if fill == 0xff252653 {
                        0xffffbd44
                    } else {
                        0xff252653
                    };
                }
                Ok(())
            }
            Build { frame } => {
                if frame == 0 || frame > self.stage.doc.frames().len() {
                    return Err("Choose an existing frame number".into());
                }
                self.edit(true, frame - 1);
                Ok(())
            }
            Draw {
                shape,
                fill,
                x,
                y,
                width,
                height,
                text,
            } => {
                let frame = self.frame()?;
                let bounds = placed(&frame, x, y, Size::new(width, height))?;
                let kind = match shape {
                    Drawing::Rect | Drawing::Triangle => ElementKind::Rect,
                    Drawing::Ellipse => ElementKind::Ellipse,
                    Drawing::Label => ElementKind::Text,
                };
                let mut spec = ElementSpec::simple(kind, bounds, fill);
                if shape == Drawing::Triangle {
                    spec.diagram.form = Form::Triangle;
                }
                if shape == Drawing::Label {
                    let words = text.trim();
                    if words.is_empty() || words.chars().count() > 60 {
                        return Err("Type a label of 1 to 60 characters".into());
                    }
                    spec = spec.with_text(words.into(), (height * 0.52).min(42.));
                }
                self.insert(spec, self.stage.present.ok_or("Choose a frame first")?)
            }
            Move { id, x, y } => {
                let frame = self.frame()?;
                let item = self.stage.element(id)?;
                if item.kind == ElementKind::Frame || !frame.bounds.contains(item.bounds.center()) {
                    return Err("Choose an object in this frame".into());
                }
                let bounds = placed(&frame, x, y, item.bounds.size())?;
                self.stage
                    .doc
                    .set_geometry(id, bounds)
                    .map_err(api::error)?;
                self.stage.doc.commit();
                self.edit(true, self.stage.present.ok_or("Choose a frame first")?);
                self.tools.selected = Some(id);
                Ok(())
            }
            Position { id, x, y } => self.paused_edit(Some((id, Point::new(x, y)))),
            UndoDrag => self.paused_edit(None),
            ExampleTarget { id } => {
                let allowed = self.stage.doc.with_elements(|es| {
                    Practice::inspect(es, self.lessons[self.current].goal)
                        .shapes
                        .iter()
                        .any(|e| e.id == id)
                });
                if !allowed {
                    return Err("Choose a shape in the first frame".into());
                }
                self.example_target = Some(id);
                Ok(())
            }
            Rename { id, name } => {
                let before = self.stage.doc.elements();
                self.stage.execute(BoardCommand::NameElement {
                    id: id.into(),
                    name,
                })?;
                self.update_drafts(&before);
                self.edit(true, self.stage.present.unwrap_or_default());
                Ok(())
            }
            Undo => {
                let before = self.stage.doc.elements();
                if !self.stage.doc.undo().map_err(api::error)? {
                    return Err("Nothing to undo".into());
                }
                self.update_drafts(&before);
                let index = self
                    .stage
                    .present
                    .unwrap_or_default()
                    .min(self.stage.doc.frames().len().saturating_sub(1));
                self.edit(true, index);
                Ok(())
            }
            Write => {
                if let Some(step) = self.needs() {
                    return Err(step.prompt().into());
                }
                self.edit(false, 0);
                Ok(())
            }
            Run { source } => {
                if source.len() > 32768 {
                    return Err("Keep scripts under 32 KiB".into());
                }
                if source != self.last_run {
                    self.drag_history.clear();
                }
                self.drafts[self.current] = source.clone();
                self.run(&source)
            }
            Reset => {
                self.drafts[self.current].clear();
                self.select(self.current)
            }
            Edited => {
                self.drag_history.clear();
                self.feedback = None;
                if let Some(a) = &mut self.stage.animation {
                    a.pause()
                }
                Ok(())
            }
            Seek { time_ms } => self.stage.control_animation(Some(time_ms), false),
            Pause => self.stage.control_animation(None, false),
            Play => self.stage.control_animation(None, true),
            Replay => {
                if self.last_run.is_empty() {
                    return Err("Run a script before replaying".into());
                }
                self.run(&self.last_run.clone())?;
                if self.last_run != self.drafts[self.current] {
                    self.feedback = None
                }
                Ok(())
            }
            Follow => {
                let id = self
                    .stage
                    .animation
                    .as_ref()
                    .and_then(|a| a.clip.next)
                    .ok_or("No linked scene")?;
                let index = self
                    .stage
                    .doc
                    .frames()
                    .iter()
                    .position(|e| e.id == id)
                    .ok_or("Missing destination")?;
                self.stage.animation = None;
                self.stage.present = Some(index);
                Ok(())
            }
            Keep => Err("Keep requires a host board".into()),
        }
    }

    pub(super) fn tick(&mut self, now: Instant, reduced: bool) {
        self.stage.chrome.reduced_motion = reduced;
        if let Err(message) = self.stage.tick_animation(now) {
            self.feedback = Some(Err(message));
        }
    }

    fn state(&self) -> Value {
        let l = &self.lessons[self.current];
        let elements = self.stage.doc.elements();
        let scene = Practice::inspect(&elements, l.goal).with_target(self.example_target);
        let category = match self.page {
            Page::Home => None,
            Page::Guide(category) => Some(category),
            Page::Workshop => Some(self.workshop_category()),
        };
        json!({"open":self.open,"category":category,"categories":TutorialCategory::ALL,
            "gallery":self.gallery && self.page == Page::Workshop,
            "steps":l.steps.iter().map(|(code, explanation)|json!({"code":code,"explanation":explanation})).collect::<Vec<_>>(),
            "lesson":self.current+1,"section":l.section,"title":l.title,
            "intro":l.intro,"task":l.task,"watch":l.watch,"source":self.drafts[self.current],"example":scene.remap(l.example),
            "syntax":l.syntax,"location":l.location,"replace": [l.target.start,l.target.end],"edit":scene.remap(l.edit),
            "example_target":scene.shapes.first().map(|e|e.id),
            "can_undo_drag":!self.drag_history.is_empty(),
            "building":self.building,"required":scene.needs.map(Step::prompt),"frame":self.stage.present.and_then(|i|scene.frames.get(i)).map(|f|f.id),
            "elements":elements.iter().map(|e|json!({"id":e.id,"reference":e.reference(),"name":e6_ui::tutorial::name(e),"bounds":e.bounds,"fill":e.color,"text":e.text})).collect::<Vec<_>>(),
            "solved":self.feedback.as_ref().and_then(|r|r.as_ref().ok()),"error":self.feedback.as_ref().and_then(|r|r.as_ref().err()),
            "completed":self.completed,"animation":self.stage.animation.as_ref().map(animation::Animation::state),
            "lessons":self.workshop_range().map(|n|json!({"lesson":n+1,"section":self.lessons[n].section,"title":self.lessons[n].title})).collect::<Vec<_>>()})
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, renderer: &Renderer) -> Option<LessonAction> {
        match self.page {
            Page::Home => return e6_ui::tutorial_hub(ui, None),
            Page::Guide(category) => return e6_ui::tutorial_hub(ui, Some(category)),
            Page::Workshop => {}
        }
        let mut objects = self.stage.doc.elements();
        let a = self.stage.animation.as_ref();
        let view = LessonView {
            lessons: &self.lessons,
            current: self.current,
            range: self.workshop_range(),
            category: self.workshop_category(),
            completed: &self.completed,
            draft: &mut self.drafts[self.current],
            last_run: &self.last_run,
            feedback: self.feedback.as_ref(),
            clip: a.map(|a| &a.clip),
            ms: a.map_or(0, |a| a.ms),
            can_undo_drag: !self.drag_history.is_empty(),
            playing: a.is_some_and(|a| a.running()),
            reduced: self.stage.chrome.reduced_motion,
            scene: Practice::inspect(&objects, self.lessons[self.current].goal)
                .with_target(self.example_target),
            elements: &objects,
            building: self.building,
            gallery: self.gallery,
            tools: &mut self.tools,
            index: self.stage.present.unwrap_or_default(),
        };
        let (rect, mut action) = view.show(ui);
        if self.gallery {
            return action;
        }
        let stage = &mut self.stage;
        let viewport = CanvasViewport::new(rect, ui.ctx().pixels_per_point());
        if viewport.rect.is_positive() && !objects.is_empty() {
            stage.pixels_per_point = viewport.pixels_per_point;
            stage.last_viewport = viewport.size();
            if stage.animation.is_none() {
                if let Some(index) = stage.present
                    && let Some(frame) = stage.doc.frames().get(index)
                {
                    stage.camera = stage.slide_camera(frame.bounds, viewport.size());
                }
                stage.angle = 0.;
                stage.shear = 0.;
                stage.camera_tween = None;
            }
            stage.sample_pose();
            if let Err(message) = stage.filter_slide(&mut objects) {
                self.feedback = Some(Err(message));
                return None;
            }
            if self.lessons[self.current].goal.is_shader() && stage.animation.is_some() {
                let point = ui
                    .input(|i| i.pointer.hover_pos())
                    .filter(|pos| rect.contains(*pos))
                    .map(|pos| {
                        stage.unturn(stage.camera.screen_to_world(viewport.local_pixels(pos)))
                    });
                e6_ui::tutorial::shader_inspector(ui, rect, &objects, point);
            }
            if action.is_none()
                && self.drafts[self.current] == self.last_run
                && stage.animation.as_ref().is_some_and(|a| !a.running())
            {
                action = drag_pose(ui, stage, viewport, &mut objects, &mut self.drag_origin);
            }
            if let Some(a) = &stage.animation
                && a.clip.locator(a.ms)
                && let Some(frame) = objects.iter().find(|e| e.id == a.clip.frame)
            {
                let bounds = stage.camera.viewport_aabb(viewport.size());
                let (lo, hi) = (bounds.min, bounds.max);
                let corners = [lo, Point::new(hi.x, lo.y), hi, Point::new(lo.x, hi.y)]
                    .map(|p| stage.unturn(p));
                e6_ui::inset_in(ui.ctx(), rect, frame.bounds, &objects, corners);
            }
            stage.turn_scene(&mut objects);
            stage.paint(renderer, ui, viewport, &objects, None);
            if let Some(message) = stage.command_error.take() {
                self.feedback = Some(Err(message));
            }
        }
        action
    }
}

/// Pick in the sampled scene, before the camera transform. Preview the displacement
/// on display copies and commit one source edit only when the pointer is released.
fn drag_pose(
    ui: &mut egui::Ui,
    stage: &BoardApi,
    viewport: CanvasViewport,
    objects: &mut [Element],
    origin: &mut Option<egui::Pos2>,
) -> Option<LessonAction> {
    let a = stage.animation.as_ref()?;
    let response = ui.interact(
        viewport.rect,
        ui.scope_id().with("pose drag"),
        egui::Sense::click_and_drag(),
    );
    let world = |p| stage.unturn(stage.camera.screen_to_world(viewport.local_pixels(p)));
    let pick = |p| {
        gesture::topmost_at_zoom(objects, world(p), stage.camera.zoom)
            .filter(|e| e.kind != ElementKind::Frame)
            .map(|e| e.id)
    };
    if response.clicked() && !stage.chrome.reduced_motion {
        return Some(LessonAction::Play);
    }
    if !response.dragged() && !response.drag_stopped() {
        if response.hover_pos().and_then(pick).is_some() {
            response
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text("Drag to set a position key here");
        }
        return None;
    }
    if response.drag_started() {
        *origin = ui.input(|i| i.pointer.press_origin());
    }
    let from = if response.drag_stopped() {
        origin.take()?
    } else {
        (*origin)?
    };
    let id = pick(from)?;
    let start = world(from);
    let end = world(response.interact_pointer_pos()?);
    let delta = Point::new(end.x - start.x, end.y - start.y);
    let size = objects.iter().find(|e| e.id == a.clip.frame)?.bounds.size();
    let track = a.clip.tracks.iter().find(|t| t.objects().any(|o| o == id));
    let offset = track.map_or(Point::ZERO, |t| t.sample(a.ms).offset);
    for e in objects
        .iter_mut()
        .filter(|e| e.id == id || track.is_some_and(|t| t.objects().any(|o| o == e.id)))
    {
        for v in [&mut e.bounds.min, &mut e.bounds.max]
            .into_iter()
            .chain(&mut e.points)
        {
            v.x += delta.x;
            v.y += delta.y;
        }
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    // A thousandth of a practice frame is less than one drawing unit.
    let rounded = |v: f32| (v * 1000.).round() / 1000.;
    response.drag_stopped().then_some(LessonAction::Position {
        id,
        x: rounded(offset.x + delta.x / size.width),
        y: rounded(offset.y + delta.y / size.height),
    })
}

fn placed(frame: &Element, x: f32, y: f32, size: Size) -> Result<Aabb, String> {
    let bounds = Aabb::checked_from_min_size(
        Point::new(frame.bounds.min.x + x, frame.bounds.min.y + y),
        size,
    )
    .ok_or("Use a positive width and height")?;
    if !(size.width >= 8.
        && size.height >= 8.
        && frame.bounds.contains(bounds.min)
        && frame.bounds.contains(bounds.max))
    {
        return Err(
            "Keep the whole object inside the frame and at least 8 units wide and tall".into(),
        );
    }
    Ok(bounds)
}

impl BoardApi {
    pub(super) fn tutorial(&mut self, action: LessonAction) -> Result<Value, String> {
        self.apply_lesson(action)?;
        self.tutorial
            .as_ref()
            .map(|course| course.state())
            .ok_or_else(|| "Tutorial unavailable".into())
    }

    pub(super) fn apply_lesson(&mut self, action: LessonAction) -> Result<(), String> {
        let result = self.lesson_action(action);
        if let Err(message) = &result
            && let Some(course) = &mut self.tutorial
        {
            course.feedback = Some(Err(message.clone()));
        }
        result
    }

    fn lesson_action(&mut self, action: LessonAction) -> Result<(), String> {
        if self.tutorial.is_none() {
            self.tutorial = Some(Box::new(Course::new()?));
        }
        if matches!(action, LessonAction::Tour) {
            if self.inline_stage {
                return Err("The board tour requires an editor window".into());
            }
            if let Some(course) = self.tutorial.as_mut() {
                course.close();
            }
            if self.present.is_some() {
                self.exit_present();
            }
            self.chrome.start_tour();
            return Ok(());
        }
        let course = self.tutorial.as_mut().ok_or("Tutorial unavailable")?;
        course.stage.chrome.reduced_motion = self.chrome.reduced_motion;
        if matches!(action, LessonAction::Keep) {
            #[cfg(target_arch = "wasm32")]
            if self.collab.as_ref().is_some_and(|s| s.read_only) {
                return Err("Viewers cannot add a scene to the board".into());
            }
            if !course.open
                || course.page != Page::Workshop
                || course.building
                || course.last_run.is_empty()
                || course.last_run != course.drafts[course.current]
            {
                return Err("Run your current draft before keeping it".into());
            }
            let mut elements = course.stage.doc.elements();
            let source = e6_editor::animation::resolve(&course.last_run, &elements)?;
            let first = elements.first_mut().ok_or("Missing workshop frame")?;
            first.script = source;
            let size = elements
                .iter()
                .map(|e| e.bounds)
                .reduce(Aabb::union)
                .ok_or("Missing artwork")?
                .size();
            self.insert_layout(elements, size, None, self.chrome.scheme, false)?;
            self.tutorial
                .as_mut()
                .ok_or("Tutorial unavailable")?
                .close();
            return Ok(());
        }
        course.apply(action)
    }
}
