//! A macro is a sequence of typed board operations. Host, sharing and storage
//! commands are deliberately outside the replay language.
mod activity;
pub(super) use activity::Gesture;
mod language;
pub(super) use language::Scope;
mod motion;
use super::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_STEPS: usize = 10_000;

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Start,
    Stop,
    Read,
    Check { source: String },
    Run { source: String },
    Eval { source: String },
    ClearConsole,
}

#[derive(Default)]
pub(super) struct Recorder {
    active: bool,
    nested: bool,
    source: String,
    steps: usize,
    seen: BTreeSet<ElementId>,
    changed: BTreeSet<ElementId>,
    scene: Option<ElementId>,
    motion: motion::Motion,
    animation: String,
    attached: bool,
}

fn permitted(command: &BoardCommand) -> bool {
    use BoardCommand::*;
    use HudCommand as H;
    use e6_editor::shortcut::ShortcutAction as S;
    match command {
        Project { .. }
        | DeleteProject { .. }
        | Create { .. }
        | Connect { .. }
        | Style { .. }
        | Label { .. }
        | Geometry { .. }
        | SetBezier { .. }
        | Move { .. }
        | Select { .. }
        | Grow { .. }
        | Reconnect { .. }
        | Place { .. }
        | Erase { .. }
        | Pointer { .. }
        | Pick { .. }
        | Settings { .. }
        | NameElement { .. }
        | FinishEditing {}
        | View { .. }
        | Zoom { .. }
        | Pan { .. }
        | Code { .. }
        | InsertTemplate { .. }
        | CreatePresentation { .. }
        | CreateAnimation { .. }
        | CreatePlant { .. }
        | CreateMandelbrot {}
        | CreateShader { .. }
        | ConvertToShader { .. }
        | SetAppearance { .. }
        | SetScript { .. }
        | SetButton { .. }
        | Deck { .. }
        | PreviewMoves { .. }
        | PreviewScript { .. }
        | ActivateButton { .. }
        | Navigate { .. }
        | RehearseScript { .. }
        | RehearseAppearance { .. } => true,
        Shortcut { action } => matches!(
            action,
            S::SelectAll
                | S::Group
                | S::Ungroup
                | S::BringToFront
                | S::SendToBack
                | S::RotateSelection
                | S::DuplicateSelection
                | S::NudgeSelection { .. }
                | S::ApplyTool(_)
                | S::CancelGesture
                | S::DeleteSelection
        ),
        Toolbar { command } => matches!(
            command,
            H::Tool(_)
                | H::CombineShapes(_)
                | H::Grid(_)
                | H::Group
                | H::Ungroup
                | H::Align(_)
                | H::Rotate(_)
                | H::RotationHandles
                | H::FlipHorizontal
                | H::FlipVertical
                | H::Pivot(_)
                | H::Delete
                | H::Duplicate
                | H::AddStickyCounter(_)
                | H::BringToFront
                | H::SendToBack
                | H::ToggleLock
                | H::Panel(_)
                | H::Format(_)
                | H::FontSize(_)
                | H::Diagram(_)
                | H::Outline(_)
                | H::FillColor(_)
                | H::FillAlpha(_)
                | H::LineAlpha(_)
                | H::MergeShapes(_)
                | H::SplitShapes
                | H::LineColor(_)
                | H::OrderFrame(..)
                | H::UseTemplate { .. }
                | H::CreatePresentation
                | H::ReleasePresentation
                | H::Present
                | H::BeginPresentation(_)
                | H::PlayButton(_)
                | H::Animation { .. }
                | H::Playback { .. }
                | H::ExitPresentation
                | H::NextSlide
                | H::PreviousSlide
                | H::ParentSlide
                | H::BackToMain
                | H::Overview
                | H::AutoPlay
                | H::Fit
                | H::Zoom(_)
                | H::Focus(_)
                | H::ActualSize
        ),
        _ => false,
    }
}

fn ids(board: &BoardDoc) -> BTreeSet<ElementId> {
    board.with_elements(|es| es.iter().map(|e| e.id).collect())
}

fn compact(command: &BoardCommand) -> Result<Value, String> {
    let mut line = serde_json::to_value(command).map_err(|e| e.to_string())?;
    if let Some(fields) = line.as_object_mut() {
        fields.retain(|_, v| !v.is_null());
    }
    Ok(line)
}

impl Recorder {
    fn push(&mut self, command: BoardCommand, board: &BoardDoc) -> Result<(), String> {
        let mut line = compact(&command)?;
        // Only a completed gesture can insert an object, except Alt-drag.
        if !matches!(&command, BoardCommand::Pointer { events, centered: false, .. }
            if events.iter().all(|e| matches!(e, gesture::PointerEvent::Move {..} | gesture::PointerEvent::Press {..})))
        {
            let created = board.with_elements(|es| {
                es.iter()
                    .filter(|e| self.changed.contains(&e.id) && self.seen.insert(e.id))
                    .map(|e| e.id)
                    .collect::<Vec<_>>()
            });
            if !created.is_empty() {
                line["bind"] = json!(created);
            }
        }
        let text = serde_json::to_string(&line).map_err(|e| e.to_string())?;
        if self.steps >= MAX_STEPS || self.source.len() + text.len() + 1 > MAX_BYTES {
            return Err("Recording stopped at the macro limit of 10,000 steps or 2 MiB".into());
        }
        self.source.push_str(&text);
        self.source.push('\n');
        self.steps += 1;
        Ok(())
    }
}

impl BoardApi {
    pub(super) fn record_dispatch(&mut self, command: BoardCommand) -> Result<Value, String> {
        let tracing = self.logging_actions();
        if self.recorder.nested
            || (!self.recorder.active && !tracing)
            || !(activity::visible(&command)
                || matches!(
                    command,
                    BoardCommand::Toolbar {
                        command: HudCommand::Code(_)
                    }
                ))
        {
            return self.apply_board_command(command);
        }
        self.command_error = None;
        let mut recorded = command.clone();
        match &mut recorded {
            BoardCommand::Pointer { events, screen, .. } if self.recorder.active && *screen => {
                for event in events {
                    use gesture::PointerEvent::*;
                    let (Press { at } | Move { at } | Release { at } | DoubleClick { at }) = event;
                    *at = self.world_point(*at, true)?;
                }
                *screen = false;
            }
            BoardCommand::Toolbar {
                command: HudCommand::Code(action),
            } => {
                recorded = BoardCommand::Code {
                    source: self.chrome.code.text.clone(),
                    mermaid: *action == e6_ui::CodeAction::ImportMermaid,
                    expand: *action == e6_ui::CodeAction::Expand,
                };
            }
            _ => {}
        }
        // Observe just this local edit. A remote update between commands must
        // never cause an unrelated shape to become a member of this scene.
        let before = (self.recorder.active && permitted(&recorded)).then(|| self.doc.elements());
        self.recorder.nested = true;
        let result = self.apply_board_command(command);
        self.recorder.nested = false;
        let Ok(reply) = &result else {
            self.code_gesture = Default::default();
            return result;
        };
        if self.command_error.is_some() {
            self.code_gesture = Default::default();
            return result;
        }
        if tracing && let Err(message) = self.activity(&recorded, reply) {
            self.chrome.workspace.error = Some(message);
        }
        if let Some(before) = before {
            let start = self.recorder.motion.now();
            let interval = if matches!(&recorded,BoardCommand::Pointer{events,..} if events.iter().all(|e|matches!(e, gesture::PointerEvent::Move{..})))
            {
                40
            } else {
                400
            };
            self.doc.with_elements(|items| {
                let mut by_id = None;
                for (i, e) in items.iter().enumerate() {
                    if before.get(i) == Some(e) {
                        continue;
                    }
                    let lookup = by_id.get_or_insert_with(|| {
                        before
                            .iter()
                            .map(|old| (old.id, old))
                            .collect::<BTreeMap<_, _>>()
                    });
                    if lookup.get(&e.id).copied() != Some(e) {
                        self.recorder.changed.insert(e.id);
                        if let Some(old) = lookup.get(&e.id) {
                            self.recorder.motion.capture(old, e, start, interval);
                        }
                    }
                }
            });
            if let Err(message) = self.recorder.push(recorded, &self.doc) {
                self.recorder.active = false;
                self.chrome.macros.recording = false;
                self.chrome.macros.source.clone_from(&self.recorder.source);
                return Err(message);
            }
            self.chrome.macros.steps = self.recorder.steps;
        }
        result
    }

    fn recording_scene(
        &mut self,
        changed: &BTreeSet<ElementId>,
    ) -> Result<Option<ElementId>, String> {
        if self.recorder.steps == 0 {
            return Ok(None);
        }
        let elements = self.doc.elements();
        let changes = elements
            .iter()
            .filter(|e| !e.hidden && changed.contains(&e.id))
            .collect::<Vec<_>>();
        if let Some(frame) = changes.iter().find(|e| e.kind == ElementKind::Frame) {
            return Ok(Some(frame.id));
        }
        let loose = changes
            .iter()
            .filter(|e| e.kind != ElementKind::Frame && !e.locked && e.frame.is_none())
            .collect::<Vec<_>>();
        if loose.is_empty() {
            return Ok(elements
                .iter()
                .find(|f| {
                    f.kind == ElementKind::Frame
                        && changes.iter().any(|e| {
                            e.id == f.id
                                || e.frame.as_deref() == Some(&format!("el_{}", f.id.raw()))
                        })
                })
                .map(|e| e.id));
        }
        let corners = loose
            .iter()
            .flat_map(|e| e.rotated_corners())
            .collect::<Vec<_>>();
        let mut bounds = Aabb::from_points(&corners).ok_or("Missing recording bounds")?;
        for e in &loose {
            if let Some(extent) = self.recorder.motion.bounds(e.id) {
                bounds = bounds.union(extent);
            }
        }
        bounds.min = Point::new(bounds.min.x - 32., bounds.min.y - 48.);
        bounds.max = Point::new(bounds.max.x + 32., bounds.max.y + 32.);
        api::check_bounds(bounds)?;
        let name = format!("Recording {}", self.doc.frames().len() + 1);
        let spec = ElementSpec::simple(ElementKind::Frame, bounds, 0).with_text(name, 20.);
        // Normal frame insertion adopts every object inside, including unrelated artwork.
        let frame = self.doc.insert_element(&spec).map_err(api::error)?;
        for e in loose {
            self.doc.attach_copy(e.id, frame).map_err(api::error)?;
        }
        self.doc.send_to_back(frame).map_err(api::error)?;
        self.dirty = true;
        Ok(Some(frame))
    }

    fn trial(&self) -> Result<BoardApi, String> {
        let mut trial = BoardApi::empty();
        trial.doc = BoardDoc::from_snapshot(&self.doc.snapshot().map_err(api::error)?)
            .map_err(api::error)?;
        trial.chrome.workspace.paused = true;
        trial.selection = self.selection.clone();
        trial.camera = self.camera;
        trial.pixels_per_point = self.pixels_per_point;
        trial.last_viewport = self.last_viewport;
        trial.gesture.tool = self.gesture.tool;
        trial.gesture.rotate = self.gesture.rotate;
        trial
            .gesture
            .multi_rotation
            .clone_from(&self.gesture.multi_rotation);
        trial.chrome.controls = self.chrome.controls;
        trial.chrome.tabs = self.chrome.tabs.clone();
        trial.chrome.macros.console.tabs = self.chrome.macros.console.tabs.clone();
        trial.chrome.macros.console.open = self.chrome.macros.console.open;
        trial.chrome.macros.console.window = self.chrome.macros.console.window.clone();
        trial.chrome.workspace.open = self.chrome.workspace.open;
        trial
            .chrome
            .workspace
            .page
            .clone_from(&self.chrome.workspace.page);
        if self.chrome.workspace.draft.is_some() {
            trial.chrome.workspace.draft = Some(String::new());
        }
        trial.chrome.workspace.window = self.chrome.workspace.window.clone();
        trial.chrome.scene_window = self.chrome.scene_window.clone();
        trial.places = self.places.clone();
        trial.clipboard = self.clipboard.clone();
        trial.present = self.present;
        trial.angle = self.angle;
        trial.shear = self.shear;
        Ok(trial)
    }

    pub(super) fn process_macro(&mut self, action: Action) -> Result<Value, String> {
        if !self.can_author() {
            return Err("Macros require an editable board".into());
        }
        let interactive = matches!(action, Action::Eval { .. });
        let run = interactive || matches!(action, Action::Run { .. });
        match action {
            Action::Start => {
                if self.recorder.active {
                    return Err("Already recording".into());
                }
                self.recorder = Recorder {
                    active: true,
                    seen: ids(&self.doc),

                    ..Default::default()
                };
                if self.gesture.tool != Tool::Select {
                    self.recorder.push(
                        BoardCommand::Toolbar {
                            command: HudCommand::Tool(self.gesture.tool),
                        },
                        &self.doc,
                    )?;
                }
                self.chrome.macros.recording = true;
                self.chrome.macros.animation.clear();
                self.chrome.macros.steps = self.recorder.steps;
            }
            Action::Stop => {
                if !self.recorder.active {
                    return Err("Start recording first".into());
                }
                self.recorder.active = false;
                self.chrome.macros.recording = false;
                self.chrome.macros.source.clone_from(&self.recorder.source);
                let changed = std::mem::take(&mut self.recorder.changed);
                self.recorder.scene = self.recording_scene(&changed)?;
                if let Some(scene) = self.recorder.scene {
                    let frame = self.element(scene)?;
                    let result = self
                        .doc
                        .with_elements(|elements| self.recorder.motion.source(&frame, elements));
                    let source = match result {
                        Ok(source) => source,
                        Err(err) => {
                            self.doc.commit();
                            return Err(format!("Animation export failed · {err}"));
                        }
                    };
                    if !source.is_empty() && frame.script.is_empty() && !frame.locked {
                        self.doc.set_script(scene, &source).map_err(api::error)?;
                        self.recorder.attached = true;
                        self.dirty = true;
                    }
                    self.chrome.macros.animation.clone_from(&source);
                    self.recorder.animation = source;
                }
                self.doc.commit();
            }
            Action::Read => {}
            Action::ClearConsole => {
                self.console_vars
                    .remove(&self.chrome.macros.console.tabs.active());
                return Ok(json!({"cleared":true}));
            }
            Action::Check { source } | Action::Run { source } | Action::Eval { source } => {
                if self.recorder.active && !interactive {
                    return Err("Stop recording before replay".into());
                }
                if self.present.is_some() && !interactive {
                    return Err("Exit playback before running a macro".into());
                }
                let scene = interactive
                    || source
                        .lines()
                        .map(str::trim)
                        .find(|l| !l.is_empty() && !l.starts_with('#'))
                        .is_some_and(|l| !l.starts_with('{'));
                if scene {
                    let tab = self.chrome.macros.console.tabs.active();
                    let vars = if interactive {
                        self.console_vars.get(&tab).cloned().unwrap_or_default()
                    } else {
                        Scope::default()
                    };
                    let (next, mut reply) =
                        language::evaluate(self, &source, vars, interactive, run)?;
                    if interactive && self.chrome.macros.console.tabs.contains(tab) {
                        self.console_vars.insert(tab, next);
                    }
                    reply["ran"] = json!(run);
                    reply["selection"] = json!(self.selection.iter().collect::<Vec<_>>());
                    return Ok(reply);
                }
                let mut trial = self.trial()?;
                let steps = parse(&source)?;
                replay(&mut trial, &steps)?;
                drop(trial);
                if run {
                    replay(self, &steps)?;
                }
                return Ok(
                    json!({"steps":steps.len(),"ran":run,"selection":self.selection.iter().collect::<Vec<_>>()}),
                );
            }
        }
        Ok(
            json!({"recording":self.recorder.active,"scene":self.recorder.scene,"steps":self.recorder.steps,"source":self.recorder.source,
                "animation":self.recorder.animation,"animation_attached":self.recorder.attached}),
        )
    }
}

struct Step {
    number: usize,
    command: Value,
    bind: Vec<ElementId>,
}

fn parse(source: &str) -> Result<Vec<Step>, String> {
    if source.len() > MAX_BYTES {
        return Err("Keep macros within 2 MiB".into());
    }
    let mut steps = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if steps.len() == MAX_STEPS {
            return Err("Keep macros within 10,000 steps".into());
        }
        let number = i + 1;
        let mut command: Value =
            serde_json::from_str(line).map_err(|e| format!("Line {number}: {e}"))?;
        let bind = match command.as_object_mut().and_then(|v| v.remove("bind")) {
            Some(ids) => serde_json::from_value(ids).map_err(|e| format!("Line {number}: {e}"))?,
            None => Vec::new(),
        };
        steps.push(Step {
            number,
            command,
            bind,
        });
    }
    if steps.is_empty() {
        return Err("Record or enter a board command first".into());
    }
    Ok(steps)
}

// IDs are minted by the destination board. Remap only reference fields, so a
// coordinate, color or literal with the same number never changes.
fn remap(value: &mut Value, key: &str, map: &BTreeMap<ElementId, ElementId>) {
    match value {
        Value::Array(values) => {
            for (i, v) in values.iter_mut().enumerate() {
                if key != "OrderFrame" || i == 0 {
                    remap(v, key, map);
                }
            }
        }
        Value::Object(fields) => {
            for (k, v) in fields {
                remap(v, k, map);
            }
        }
        _ if matches!(
            key,
            "id" | "ids"
                | "frame"
                | "target"
                | "slide"
                | "counter_for"
                | "AddStickyCounter"
                | "ToggleHidden"
                | "ToggleLock"
                | "OrderFrame"
                | "PlayButton"
                | "Focus"
        ) =>
        {
            if let Ok(id) = serde_json::from_value::<ElementId>(value.clone())
                && let Some(new) = map.get(&id)
            {
                *value = json!(new);
            }
        }
        _ => {}
    }
}

fn replay(board: &mut BoardApi, steps: &[Step]) -> Result<(), String> {
    let mut map = BTreeMap::new();
    for step in steps {
        let mut perform = || -> Result<(), String> {
            let mut value = step.command.clone();
            remap(&mut value, "", &map);
            let mut command: BoardCommand =
                serde_json::from_value(value).map_err(|e| e.to_string())?;
            if !permitted(&command) {
                return Err("This command is unavailable in macros".into());
            }
            if let BoardCommand::SetScript { source, .. }
            | BoardCommand::PreviewScript { source, .. }
            | BoardCommand::RehearseScript { source } = &mut command
            {
                *source = e6_editor::animation::rewrite_refs(source, |token, _| {
                    let old = ElementId::from_raw(token.parse().ok()?);
                    map.get(&old).map(|id| id.raw().to_string())
                });
            }
            let before = (!step.bind.is_empty()).then(|| ids(&board.doc));
            board.execute(command)?;
            if let Some(before) = before {
                let fresh = board.doc.with_elements(|es| {
                    es.iter()
                        .filter(|e| !before.contains(&e.id))
                        .map(|e| e.id)
                        .collect::<Vec<_>>()
                });
                if fresh.len() != step.bind.len() {
                    return Err("The number of created objects differs from bind".into());
                }
                for (&old, new) in step.bind.iter().zip(fresh) {
                    if map.insert(old, new).is_some() {
                        return Err("Duplicate binding".into());
                    }
                }
            }
            Ok(())
        };
        perform().map_err(|e| format!("Line {}: {e}", step.number))?;
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
const KEY: &str = "e6paint.macros.v1";

fn load() -> Result<BTreeMap<String, String>, String> {
    #[cfg(target_arch = "wasm32")]
    let bytes = preferences::local()?
        .get_item(KEY)
        .map_err(|e| format!("{e:?}"))?
        .map(String::into_bytes);
    #[cfg(not(target_arch = "wasm32"))]
    let bytes =
        storage::native::load(&storage::native::board_path().with_file_name("macros.json"))?;
    match bytes {
        Some(data) => serde_json::from_slice(&data).map_err(|err| err.to_string()),
        None => Ok(BTreeMap::new()),
    }
}

fn save(name: &str, source: &str) -> Result<BTreeMap<String, String>, String> {
    let mut list = load()?;
    list.insert(name.trim().to_owned(), source.to_owned());
    let json = serde_json::to_string(&list).map_err(|e| e.to_string())?;
    #[cfg(target_arch = "wasm32")]
    preferences::local()?
        .set_item(KEY, &json)
        .map_err(|e| format!("{e:?}"))?;
    #[cfg(not(target_arch = "wasm32"))]
    storage::native::save_text(
        &storage::native::board_path().with_file_name("macros.json"),
        &json,
    )?;
    Ok(list)
}

impl BoardApi {
    pub(super) fn macro_action(&mut self) {
        use e6_ui::macros::Action as Ui;
        let Some(action) = self.chrome.macros.action.take() else {
            return;
        };
        let editor = &mut self.chrome.macros;
        editor.feedback = None;
        match action {
            Ui::Eval(source) => {
                let origin = editor.console.tabs.active();
                let response = self
                    .execute(BoardCommand::Macro {
                        action: Action::Eval {
                            source: source.clone(),
                        },
                    })
                    .map(|v| {
                        let lines = v["output"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>();
                        if lines.is_empty() {
                            v["value"]
                                .as_str()
                                .map_or_else(|| v["value"].to_string(), str::to_owned)
                        } else {
                            lines.join("\n")
                        }
                    });
                self.chrome
                    .macros
                    .console
                    .complete(origin, source, response);
            }
            Ui::ClearConsole => {
                self.console_vars.remove(&editor.console.tabs.active());
                editor.console.clear();
            }
            Ui::EditAnimation => {
                let elements = self.doc.elements();
                let source = editor.animation.clone();
                if let Some(scene) = elements
                    .iter()
                    .find(|e| Some(e.id) == self.recorder.scene && !e.locked && !e.hidden)
                    && {
                        self.chrome.open_scene(scene.id);
                        self.sync_tabs();
                        self.chrome.button_editor.is_some()
                            || self
                                .chrome
                                .open_motion(scene, &elements, Some(&source), false)
                    }
                {
                    self.chrome.macros.open = false;
                } else {
                    self.chrome.macros.feedback = Some(Err(
                        "Restore and unlock the recorded scene to edit its animation".into(),
                    ));
                }
            }
            Ui::Preview => {
                let source = editor.animation.clone();
                match self.execute(BoardCommand::PreviewScript {
                    source,
                    time_ms: None,
                }) {
                    Ok(_) => self.chrome.macros.open = false,
                    Err(message) => {
                        self.chrome.macros.open = true;
                        self.chrome.macros.feedback = Some(Err(message));
                    }
                }
            }
            Ui::Open => {
                editor.open = true;
                match load() {
                    Ok(list) => editor.saved = list,
                    Err(message) => editor.feedback = Some(Err(message)),
                }
            }
            Ui::Save => match save(&editor.name, &editor.source) {
                Ok(list) => {
                    editor.saved = list;
                    editor.feedback = Some(Ok("Saved on this device".into()));
                }
                Err(message) => editor.feedback = Some(Err(message)),
            },
            Ui::Record | Ui::Stop | Ui::Check | Ui::Run => {
                let request = match action {
                    Ui::Record => Action::Start,
                    Ui::Stop => Action::Stop,
                    Ui::Check => Action::Check {
                        source: editor.source.clone(),
                    },
                    _ => Action::Run {
                        source: editor.source.clone(),
                    },
                };
                match self.execute(BoardCommand::Macro { action: request }) {
                    Ok(result) => {
                        let editor = &mut self.chrome.macros;
                        let steps = &result["steps"];
                        match action {
                            Ui::Record => {
                                editor.open = false;
                                editor.name.clear();
                            }
                            Ui::Stop => {
                                editor.open = true;
                                editor.feedback = Some(Ok(if result["scene"].is_null() {
                                    format!("Recorded {steps} steps · no visible edits")
                                } else if !editor.animation.is_empty() {
                                    if result["animation_attached"] == true {
                                        format!(
                                            "Recorded {steps} steps · animation saved on scene {}",
                                            result["scene"]
                                        )
                                    } else {
                                        "Preview or copy the recorded animation. The existing scene script was preserved.".into()
                                    }
                                } else {
                                    format!("Recorded {steps} steps · scene {}", result["scene"])
                                }));
                            }
                            Ui::Check => {
                                editor.feedback =
                                    Some(Ok(format!("Checked {steps} steps on a private copy")))
                            }
                            _ => {
                                editor.open = false;
                                self.notify(format!("Ran {steps} macro steps"));
                            }
                        }
                    }
                    Err(message) => self.chrome.macros.feedback = Some(Err(message)),
                }
            }
        }
    }
}
