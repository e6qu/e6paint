//! Practice has its own document, camera and clock. Only the host paints it,
//! so it never enters autosave, collaboration, projection or navigation history.
use super::*;
use e6_editor::tutorial::{Lesson, lessons};
use e6_ui::{LessonAction, LessonView};
use serde_json::{Value, json};

pub(super) struct Course {
    stage: BoardApi,
    lessons: Vec<Lesson>,
    drafts: Vec<String>,
    completed: Vec<bool>,
    pub(super) current: usize,
    pub(super) open: bool,
    last_run: String,
    feedback: Option<Result<bool, String>>,
}

impl Course {
    fn new() -> Result<Self, String> {
        let lessons = lessons()?;
        let mut stage = BoardApi::empty();
        stage.inline_stage = true;
        build_stage(&stage.doc)?;
        Ok(Self {
            stage,
            drafts: lessons.iter().map(|l| l.example.to_owned()).collect(),
            completed: vec![false; lessons.len()],
            lessons,
            current: 0,
            open: false,
            last_run: String::new(),
            feedback: None,
        })
    }

    fn run(&mut self, source: &str, check: bool) -> Result<(), String> {
        let clip = self
            .stage
            .validate_script(Some(ElementId::from_raw(1)), source)?;
        if clip.next == Some(clip.frame) {
            return Err("Use next 6 to visit Daybreak, or loop repeat to replay this scene".into());
        }
        let solved = clip == self.lessons[self.current].goal;
        let at = self
            .stage
            .chrome
            .reduced_motion
            .then(|| clip.mode.position(0, clip.duration()));
        self.stage.scripted_history.clear();
        self.stage.start_animation(clip, at)?;
        self.last_run = source.to_owned();
        self.feedback = check.then_some(Ok(solved));
        self.completed[self.current] |= solved && check;
        Ok(())
    }

    fn select(&mut self, n: usize) -> Result<(), String> {
        let example = self.lessons.get(n).ok_or("Unknown lesson number")?.example;
        self.current = n;
        self.open = true;
        let draft = self.drafts[n].clone();
        if let Err(message) = self.run(&draft, false) {
            // Keep an unfinished draft editable with the published example visible.
            self.run(example, false)?;
            self.stage.control_animation(None, false)?;
            self.feedback = Some(Err(message));
        }
        Ok(())
    }

    pub(super) fn close(&mut self) {
        self.open = false;
        if let Some(a) = &mut self.stage.animation {
            a.pause()
        }
    }

    fn apply(&mut self, action: LessonAction) -> Result<(), String> {
        use LessonAction::*;
        match action {
            Open => self.select(self.current),
            Select { lesson } => self.select(lesson.checked_sub(1).ok_or("Lessons start at 1")?),
            Read => Ok(()),
            Close => {
                self.close();
                Ok(())
            }
            _ if !self.open => Err("Open the tutorial first".into()),
            Run { source } => {
                if source.len() > 32768 {
                    return Err("Keep scripts under 32 KiB".into());
                }
                self.drafts[self.current] = source.clone();
                self.run(&source, true)
            }
            Reset | Answer => {
                let lesson = &self.lessons[self.current];
                self.drafts[self.current] = if matches!(action, Reset) {
                    lesson.example.to_owned()
                } else {
                    lesson.answer.clone()
                };
                self.select(self.current)
            }
            Seek { time_ms } => self.stage.control_animation(Some(time_ms), false),
            Pause => self.stage.control_animation(None, false),
            Play => self.stage.control_animation(None, true),
            Replay => self.run(&self.last_run.clone(), false),
            Follow => {
                let id = self
                    .stage
                    .animation
                    .as_ref()
                    .and_then(|a| a.clip.next)
                    .ok_or("No linked scene")?;
                let e = self.stage.element(id)?;
                let clip = self.stage.validate_script(Some(id), &e.script)?;
                self.stage
                    .start_animation(clip, self.stage.chrome.reduced_motion.then_some(0))
            }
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
        json!({"open":self.open,"lesson":self.current+1,"section":l.section,"title":l.title,
            "intro":l.intro,"task":l.task,"source":self.drafts[self.current],"example":l.example,
            "solved":self.feedback.as_ref().and_then(|r|r.as_ref().ok()),"error":self.feedback.as_ref().and_then(|r|r.as_ref().err()),
            "completed":self.completed,"animation":self.stage.animation.as_ref().map(animation::Animation::state),
            "lessons":self.lessons.iter().map(|l|json!({"section":l.section,"title":l.title})).collect::<Vec<_>>()})
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, renderer: &Renderer) {
        let Some(a) = &self.stage.animation else {
            return;
        };
        let view = LessonView {
            lessons: &self.lessons,
            current: self.current,
            completed: &self.completed,
            draft: &mut self.drafts[self.current],
            last_run: &self.last_run,
            feedback: self.feedback.as_ref(),
            clip: &a.clip,
            ms: a.ms,
            playing: a.running(),
            reduced: self.stage.chrome.reduced_motion,
        };
        let (rect, action) = view.show(ui);
        if matches!(action, Some(LessonAction::Pause)) && self.drafts[self.current] != self.last_run
        {
            self.feedback = None;
        }
        let stage = &mut self.stage;
        let viewport = CanvasViewport::new(rect, ui.ctx().pixels_per_point());
        if viewport.rect.is_positive() {
            stage.pixels_per_point = viewport.pixels_per_point;
            stage.last_viewport = viewport.size();
            stage.sample_pose();
            let mut objects = stage.doc.elements();
            stage.filter_slide(&mut objects);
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
        if let Some(action) = action
            && let Err(message) = self.apply(action)
        {
            self.feedback = Some(Err(message));
        }
    }
}

impl BoardApi {
    pub(super) fn tutorial(&mut self, action: LessonAction) -> Result<Value, String> {
        if self.tutorial.is_none() {
            self.tutorial = Some(Box::new(Course::new()?));
        }
        let course = self.tutorial.as_mut().ok_or("Tutorial unavailable")?;
        course.stage.chrome.reduced_motion = self.chrome.reduced_motion;
        if let Err(message) = course.apply(action) {
            course.feedback = Some(Err(message.clone()));
            return Err(message);
        }
        Ok(course.state())
    }
}

fn build_stage(doc: &BoardDoc) -> Result<(), String> {
    use ElementKind::{Ellipse, Frame, Rect, Text};
    let shape = |kind, x, y, w, h, ink| {
        ElementSpec::simple(
            kind,
            Aabb::from_min_size(Point::new(x, y), Size::new(w, h)),
            ink,
        )
    };
    let insert = |spec: ElementSpec| doc.insert_element(&spec).map_err(api::error);
    let label = |x, y, w, text: &str, size| {
        let mut spec = shape(Text, x, y, w, size * 1.6, 0xfffcf4da).with_text(text.into(), size);
        spec.diagram.typography.family = e6_scene::Family::Mono;
        spec
    };
    // These local IDs are the printed exercises' vocabulary.
    let first = insert(shape(Frame, 0., 0., 960., 540., 0xff202656))?;
    let sun = insert(shape(Ellipse, 376., 166., 208., 208., 0xffffbc54))?;
    let moon = insert(shape(Ellipse, 690., 159., 60., 60., 0xff8ce6d7))?;
    let title = insert(label(44., 37., 400., "Afterglow", 34.))?;
    let clock = insert(label(742., 39., 190., "+00:00", 30.))?;
    let second = insert(shape(Frame, 1200., 0., 960., 540., 0xff733e78))?;
    if [first, sun, moon, title, clock, second].map(ElementId::raw) != [1, 2, 3, 4, 5, 6] {
        return Err("Tutorial stage IDs do not match the guide".into());
    }
    insert(shape(Ellipse, 1540., 88., 280., 280., 0xffffde8e))?;
    insert(label(1244., 37., 600., "Daybreak", 34.))?;
    for offset in [0., 1200.] {
        for i in 0..44 {
            let x = (i * 173 % 918 + 20) as f32;
            let y = (i * 71 % 214 + 94) as f32;
            if (x - 480.).abs() < 115. || (x - 720.).abs() < 40. {
                continue;
            }
            let d = if i % 6 == 0 { 5. } else { 2.5 };
            insert(shape(Ellipse, offset + x, y, d, d, 0xffc7cdef))?;
        }
        for r in [151., 190., 231.] {
            insert(
                shape(Ellipse, offset + 480. - r, 270. - r, 2. * r, 2. * r, 0)
                    .outlined(0x4562ccec, 1.3),
            )?;
        }
        for (x, y, w, ink) in [
            (0., 176., 340., 0xff5753a4),
            (600., 212., 360., 0xff5753a4),
            (116., 235., 296., 0xff8070c5),
            (686., 168., 270., 0xff8070c5),
            (0., 240., 240., 0xff373b82),
            (512., 274., 360., 0xff373b82),
        ] {
            let mut peak = shape(Rect, offset + x, y, w, 396. - y, ink);
            peak.diagram.form = Form::Triangle;
            insert(peak)?;
        }
        insert(shape(Rect, offset, 372., 960., 168., 0xff101938))?;
        for i in 0..15 {
            let w = (178 - i * 9) as f32;
            let x = offset + 480. - w / 2. + (i * 31 % 37) as f32 - 18.;
            insert(shape(
                Rect,
                x,
                374. + i as f32 * 10.,
                w,
                4.,
                if i % 2 == 0 { 0xffffb85f } else { 0xfffe8270 },
            ))?;
        }
        for i in 0..27 {
            let x = (i * 157 % 875 + 10) as f32;
            if (x - 470.).abs() > 140. {
                insert(shape(
                    Rect,
                    offset + x,
                    (i * 71 % 143 + 383) as f32,
                    54.,
                    2.,
                    0xff46539c,
                ))?;
            }
        }
    }
    doc.set_script(second,"frame 6\ncamera\nat 0 1.8 0 0 0\nafter 2500 1 0 0 0 out\ncaption 0 A new scene\ncaption 2500").map_err(api::error)?;
    doc.commit();
    Ok(())
}
