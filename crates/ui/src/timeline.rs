//! A camera and parallel object lanes share one absolute clock. Handwritten
//! programs stay intact until the author explicitly expands them into keys.
use super::{
    chrome::{ACCENT, bar, glyph, surface},
    icons::Icon,
    motion::framing,
    *,
};
use e6_editor::animation::{Action, Key, Mode, Timeline, Track, compile, named, resolve};
use e6_scene::{Aabb, CameraStep, Easing, Point};
use egui::{Align2, Color32, FontId, Rect, Stroke, Ui, vec2};
use web_time::Instant;

const EXAMPLES: [(&str, &str); 3] = [
    (
        "Reveal with cues",
        "camera\ncue ms=0 words=Overview\nwait ms=800\ncue ms=800 words=Detail\nafter ms=1600 scale=2 x=0.18 curve=out\nwait ms=1200\ncue ms=3600 words=Return\nafter ms=1200",
    ),
    (
        "Orbit",
        "loop mode=pingpong\ncamera\nat ms=0\nlet name=beat value=500\nrepeat count=8\n  after ms=beat scale=1.4 turn=(i+1)*45 x=sin(i*45)*0.12 y=cos(i*45)*0.12 curve=linear\nend",
    ),
    (
        "Infinite zoom",
        "loop mode=dive\ncamera\nat ms=0\nat ms=3000 scale=2 turn=12 x=0.06 y=-0.02 curve=linear\nat ms=6000 scale=4 x=0.1 curve=linear",
    ),
];

#[derive(Default)]
pub(super) struct Studio {
    pub source: String,
    code: bool,
    opened: bool,
    track: usize,
    ms: u32,
    clock: Option<Instant>,
    start_ms: u32,
    drag: Option<(usize, usize, u32)>,
    event_label: String,
    shader_error: Option<String>,
    shader_surface: Option<ElementId>,
    tint: [u8; 3],
}
impl Studio {
    pub(super) fn new(moves: &[CameraStep], source: &str, code: bool) -> Self {
        let text = if source.is_empty()
            && let Some(s) = moves.first()
        {
            let mut keys = vec![Key::ZERO];
            let mut ms = 0;
            for step in moves {
                ms += step.duration_ms;
                if keys.last().is_some_and(|k| k.ms == ms) {
                    keys.pop();
                }
                keys.push(Key {
                    ms,
                    scale: step.zoom,
                    scale_y: None,
                    turn: step.rotation,
                    shear: step.shear,
                    offset: step.translation,
                    easing: step.easing,
                });
            }
            Timeline {
                events: vec![],
                frame: s.target,
                mode: Mode::Once,
                tracks: vec![Track {
                    object: None,
                    members: vec![],
                    keys,
                }],
                next: None,
            }
            .source()
        } else {
            source.to_owned()
        };
        Self {
            source: text,
            tint: [78, 107, 225],
            code,
            ..Default::default()
        }
    }

    /// Append to the draft so handwritten expressions and comments survive.
    pub(super) fn select_object(&mut self, id: ElementId) {
        match e6_editor::animation::parse(&self.source) {
            Ok(clip) => {
                if let Some(i) = clip
                    .tracks
                    .iter()
                    .position(|t| t.objects().any(|member| member == id))
                {
                    self.track = i;
                    self.ms = clip.tracks[i].keys.last().map_or(0, |k| k.ms);
                } else {
                    self.track = clip.tracks.len();
                    self.ms = clip.duration().max(800);
                    self.source.push_str(&format!(
                        "\nobject {}\nat 0 1 0 0 0\nat {} 1 0 0 0\n",
                        id.raw(),
                        self.ms
                    ));
                }
            }
            Err(_) => self.code = true,
        }
    }

    pub(super) fn target_shader(&mut self, id: ElementId) {
        self.shader_surface = Some(id);
    }
    pub(super) fn dialog(
        &mut self,
        ctx: &egui::Context,
        id: ElementId,
        view: &BoardView<'_>,
        cmd: &mut HudCommand,
        reduced: bool,
        save_error: Option<&str>,
    ) -> bool {
        if !self.opened {
            self.source = named(&self.source, view.elements);
            self.opened = true;
        }
        let size = ctx.content_rect().size();
        let width = (size.x - 60.).clamp(235., 972.);
        let narrow = width < 690.;
        let mut close = false;
        let modal =
            egui::Modal::new(egui::Id::unique("animation timeline")).frame(surface(ctx, 15));
        let response = modal.show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                if !narrow {
                    ui.heading("Animation");
                    ui.separator();
                }
                if ui.selectable_label(!self.code, "Timeline").clicked() {
                    self.code = false
                }
                if ui.selectable_label(self.code, "Code").clicked() {
                    self.code = true
                }
                if glyph(
                    ui,
                    Icon::Code,
                    "View full scene and presentation source",
                    false,
                    28.,
                )
                .clicked()
                {
                    *cmd = HudCommand::ViewSource(Some(id));
                }
                if super::tutorial::button(ui) {
                    *cmd = HudCommand::Tutorial;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = glyph(ui, Icon::Close, "Cancel", false, 30.).clicked();
                    if !narrow && let Some(e) = view.elements.iter().find(|e| e.id == id) {
                        ui.add(
                            egui::Label::new(egui::RichText::new(layer_name(e)).weak()).truncate(),
                        );
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(self.code)
                .max_height((size.y - 177.).max(118.))
                .show(ui, |ui| {
                    ui.set_width(width);
                    self.body(ui, view, narrow, reduced);
                });
            ui.separator();
            if let Some(message) = save_error {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            self.footer(ui, id, view, cmd, narrow, save_error.is_none());
        });
        close || response.should_close()
    }

    fn body(&mut self, ui: &mut Ui, view: &BoardView<'_>, narrow: bool, reduced: bool) {
        if self.code {
            self.editor(ui, view, narrow);
        } else if let Ok(mut clip) =
            resolve(&self.source, view.elements).and_then(|s| e6_editor::animation::parse(&s))
        {
            let protected = self.source.lines().any(|line| {
                let mut words = line.split_whitespace();
                line.contains('#')
                    || match words.next() {
                        Some("at") => words.take(5).any(|s| s.parse::<f32>().is_err()),
                        Some("let" | "repeat" | "after" | "wait" | "position") => true,
                        _ => false,
                    }
            });
            if protected {
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Expand the code to replace expressions with editable keys.");
                    if ui.button("Expand to keys").clicked() {
                        self.source = named(&clip.source(), view.elements);
                    }
                });
            }
            let before = clip.clone();
            self.visual(ui, &mut clip, view, narrow, protected, reduced);
            if before != clip && !protected {
                self.source = named(&clip.source(), view.elements);
            }
        } else {
            ui.label("Open Code to correct the script.");
        }
    }
    fn footer(
        &mut self,
        ui: &mut Ui,
        id: ElementId,
        view: &BoardView<'_>,
        cmd: &mut HudCommand,
        narrow: bool,
        can_save: bool,
    ) {
        let result = resolve(&self.source, view.elements)
            .and_then(|s| compile(&s))
            .and_then(|clip| {
                clip.check(Some(id), view.elements)?;
                Ok(clip)
            });
        if let Err(message) = &result {
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(result.is_ok(), |ui| {
                if glyph(ui, Icon::Play, "Preview animation", false, 32.).clicked() {
                    self.clock = None;
                    *cmd = HudCommand::PreviewMoves;
                }
            });
            let remove = glyph(ui, Icon::Trash, "Remove saved action", false, 32.);
            egui::Popup::menu(&remove).show(|ui| {
                if ui
                    .add_enabled(can_save, egui::Button::new("Remove animation"))
                    .clicked()
                {
                    self.source.clear();
                    *cmd = HudCommand::SaveButton;
                    ui.close();
                }
            });
            if !narrow && let Ok(clip) = &result {
                let count = clip.tracks.len();
                let unit = if count == 1 { "track" } else { "tracks" };
                let seconds = clip.duration() as f32 / 1000.;
                ui.weak(format!(
                    "{count} {unit}   ·   {seconds:.2} s   ·   Esc returns from preview"
                ));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = egui::RichText::new("Save animation").color(Color32::WHITE);
                let save = egui::Button::new(label)
                    .fill(ACCENT)
                    .min_size(vec2(122., 34.));
                if ui.add_enabled(result.is_ok() && can_save, save).clicked() {
                    *cmd = HudCommand::SaveButton;
                }
            });
        });
    }
    fn shader_picker(&mut self, ui: &mut Ui, view: &BoardView<'_>, clip: &Timeline) {
        use e6_editor::catalog::SHADERS;
        ui.set_width((ui.ctx().content_rect().width() - 42.).clamp(210., 264.));
        let Some(frame) = view.elements.iter().find(|e| e.id == clip.frame) else {
            ui.label("Choose a frame first.");
            return;
        };
        let surfaces: Vec<_> = view
            .elements
            .iter()
            .filter(|e| {
                !e.hidden
                    && frame.bounds.contains(e.bounds.center())
                    && e6_editor::animation::Shader::accepts(e)
            })
            .collect();
        let Some(first) = surfaces.first() else {
            ui.label("Draw an unlabelled shape inside this frame.");
            return;
        };
        let start = self.ms;
        let end = (start + 10000).min(600000);
        if start >= end {
            ui.label("Move the playhead before 600000 ms.");
            return;
        }
        let taken = |id| {
            clip.events.iter().any(|(ms, action)| {
                *ms == start && matches!(action, Action::Shader { target, .. } if *target == id)
            })
        };
        let mut selected = surfaces
            .iter()
            .find(|e| Some(e.id) == self.shader_surface)
            .or_else(|| surfaces.iter().find(|e| !taken(e.id)))
            .unwrap_or(first);
        ui.horizontal(|ui| {
            if surfaces.len() == 1 {
                ui.add(egui::Label::new(selected.reference()).truncate());
            } else {
                egui::ComboBox::from_id_salt("shader surface")
                    .selected_text(selected.reference())
                    .width(150.)
                    .show_ui(ui, |ui| {
                        for surface in &surfaces {
                            if ui
                                .selectable_label(selected.id == surface.id, surface.reference())
                                .clicked()
                            {
                                self.shader_surface = Some(surface.id);
                                self.shader_error = None;
                                selected = surface;
                            }
                        }
                    });
            }
            ui.weak(format!("{start} ms"));
        });
        if taken(selected.id) {
            ui.weak("Edit this shader in Code or scrub to another start time.");
            return;
        }
        if let Some(message) = &self.shader_error {
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
        let height = (ui.ctx().content_rect().height() * 0.46).clamp(96., 328.);
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("shader presets")
            .max_height(height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(5., 5.);
                let width = ((ui.available_width() - 16.) / 3.).floor();
                for row in SHADERS.chunks(3) {
                    ui.horizontal(|ui| {
                        for example in row {
                            if !shader_tile(ui, example, width) {
                                continue;
                            }
                            let draft = format!(
                                "{}\nshader id={} start={start} end={end}\n{}\nend\n",
                                self.source,
                                selected.reference(),
                                example.body
                            );
                            match resolve(&draft, view.elements)
                                .and_then(|s| compile(&s))
                                .and_then(|clip| clip.check(None, view.elements))
                            {
                                Ok(()) => {
                                    self.source = draft;
                                    self.shader_error = None;
                                    ui.close();
                                }
                                Err(message) => self.shader_error = Some(message),
                            }
                        }
                    });
                }
            });
    }

    fn editor(&mut self, ui: &mut Ui, view: &BoardView<'_>, narrow: bool) {
        let parsed = resolve(&self.source, view.elements).and_then(|s| compile(&s));
        if super::motion::has_shader_script(&self.source) {
            ui.label("Edit the lines between shader and end. Scrub the preview to see your changes, then save the animation.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong("Script");
            let taken = parsed
                .as_ref()
                .is_ok_and(|clip| clip.cues().any(|(t, _)| t == self.ms));
            if ui
                .add_enabled(!taken, egui::Button::new("+ Cue"))
                .on_disabled_hover_text("The playhead already has a cue")
                .on_hover_text("Append a named stop at the playhead")
                .clicked()
            {
                self.source.push_str(&format!("\ncue {} Scene\n", self.ms));
            }
            ui.menu_button("Element names", |ui| {
                egui::ScrollArea::vertical()
                    .max_height(280.)
                    .show(ui, |ui| {
                        for e in view.elements.iter().filter(|e| !e.hidden) {
                            let label = format!("{}   {}", e.reference(), layer_name(e));
                            if ui.button(label).on_hover_text("Copy name").clicked() {
                                ui.ctx().copy_text(e.reference());
                                ui.close();
                            }
                        }
                    });
            });
            if ui
                .menu_button("+ Shader", |ui| {
                    if let Ok(clip) = &parsed {
                        self.shader_picker(ui, view, clip);
                    } else {
                        ui.label("Correct the script first.");
                    }
                })
                .response
                .clicked()
            {
                self.shader_error = None;
            }
            ui.menu_button("+ Instrument", |ui| {
                let Some(stage) = parsed.as_ref().ok().and_then(|clip| view.elements.iter().find(|e| e.id == clip.frame)) else {
                    ui.label("Choose a frame first.");
                    return;
                };
                for (title, survey) in [("Planet view", true), ("Flight readout", false)] {
                    ui.menu_button(title, |ui| {
                        let eligible = view.elements.iter().filter(|e| {
                            !e.hidden && e.id != stage.id && stage.bounds.contains(e.bounds.center())
                                && if survey { e6_editor::catalog::planets::Instrument::accepts_survey(e) } else { e.can_label() && e.kind != ElementKind::Frame }
                        }).collect::<Vec<_>>();
                        if eligible.is_empty() {
                            ui.label(if survey { "Draw an empty rectangle or ellipse." } else { "Add a text label." });
                        }
                        let start = self.ms;
                        let end = (start + 10000).min(600000);
                        egui::ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                            for e in eligible {
                                let id = e.reference();
                                if ui.add_enabled(start < end, egui::Button::new(&id)).clicked() {
                                    let source = if survey {
                                        format!("survey id={id} world=Earth view=orbit start={start} end={end} from=0 to=18000 payload=1000 dry=0.1 power=100 exhaust=4.4129925")
                                    } else {
                                        format!("flight id={id} world=Earth field=mass start={start} end={end} from=0 to=64000 payload=1000 dry=0.1 power=100 exhaust=4.4129925")
                                    };
                                    self.source.push_str(&format!("\n{source}\n"));
                                    ui.close_kind(egui::UiKind::Menu);
                                }
                            }
                        });
                    });
                }
            });
            ui.menu_button("Examples", |ui| {
                if let Ok(clip) = &parsed {
                    for (title, script) in EXAMPLES {
                        if ui
                            .button(title)
                            .on_hover_text("Replace the draft")
                            .clicked()
                        {
                            self.source =
                                format!("frame id={}\n{script}\n", name(view, clip.frame));
                            ui.close();
                        }
                    }
                } else {
                    ui.label("Correct the script to load an example.");
                }
            });
        });
        let mut preview = |ui: &mut Ui| {
            if let Ok(clip) = &parsed
                && clip.has_shaders()
                && clip.check(None, view.elements).is_ok()
                && let Some(stage) = view.elements.iter().find(|e| e.id == clip.frame)
            {
                ui.horizontal(|ui| {
                    ui.strong("Preview");
                    ui.add(egui::Slider::new(&mut self.ms, 0..=clip.duration()).suffix(" ms"));
                });
                let w = ui.available_width();
                let (r, _) =
                    ui.allocate_exact_size(vec2(w, (w * 0.5625).min(154.)), egui::Sense::hover());
                super::gallery::paint_stage(
                    ui,
                    ui.scope_id(),
                    r,
                    stage.bounds,
                    view.elements,
                    Some((clip, self.ms)),
                );
                ui.separator();
            }
        };
        let help = |ui: &mut Ui| {
            ui.strong("Key format");
            ui.monospace("at ms=time scale=zoom turn=degrees\nx=widths y=heights curve=style");
            ui.label("Use after for relative time. Turn is in degrees. X and Y are fractions of the frame.");
            ui.label("Curves · smooth, linear, in, out, hold");
            ui.separator();
            ui.strong("Fragment shaders");
            ui.monospace("shader id=@panel start=0 end=5000\nfloat a = sin(time + p.x);\nreturn vec3(uv.x, uv.y, 0.5 + 0.5*a);\nend");
            ui.label("Use + Shader for presets. Each pixel has uv.x and uv.y from 0 to 1, centred p.x and p.y, time in seconds and progress from 0 to 1. Shader angles use radians.");
            ui.separator();
            ui.label("Use noise(x,y) for smooth variation and fbm(x,y) for four layers of detail.");
            ui.monospace(
                "float a = dyeA(uv.x, uv.y);\nfloat b = dyeB(uv.x, uv.y);\nreturn vec3(b, a, a);",
            );
            ui.label("Ink simulates two dyes. Sample current speed with length(flowX(x,y), flowY(x,y)). The simulation follows progress.");
            ui.separator();
            ui.strong("Tracks and playback");
            ui.monospace("frame id=@frame1\ncamera\nat ms=0\nat ms=1200 scale=2 turn=15 curve=out\nobject id=@sun\nafter ms=900 turn=360 x=0.2");
            ui.label(
                "Use loop mode=once, repeat, pingpong, dive or out. Use next id=@frame2 to link another slide.",
            );
            ui.monospace("group ids=@sun,@title,@sky\nwait ms=500\nafter ms=900 turn=45\ncue ms=500 words=Reveal\nshow id=@sun ms=500\ntext id=@title ms=500 words=Ready\ncolor id=@sky ms=500 hex=55DDAA\ntimer id=@clock start=0 end=3000 from=-3 to=0");
            ui.label("Type @ to choose a name. Groups pivot on the first object.");
            ui.label("Use let, repeat and end. The loop counter i starts at zero. sin and cos take degrees.");
        };
        let width = ui.available_width();
        let mut input = |ui: &mut Ui| {
            let w = if narrow { width } else { width - 296. };
            ui.set_width(w);
            egui::ScrollArea::both()
                .id_salt("program")
                .max_height(430.)
                .show(ui, |ui| {
                    script_editor(
                        ui,
                        &mut self.source,
                        view.elements,
                        None,
                        w,
                        if narrow { 12 } else { 22 },
                    );
                });
        };
        if narrow {
            preview(ui);
            input(ui);
            ui.collapsing("Script reference", help);
        } else {
            ui.horizontal_top(|ui| {
                ui.vertical(&mut input);
                ui.vertical(|ui| {
                    ui.set_width(268.);
                    preview(ui);
                    egui::ScrollArea::vertical()
                        .id_salt("syntax")
                        .max_height(if parsed.as_ref().is_ok_and(|clip| clip.has_shaders()) {
                            235.
                        } else {
                            410.
                        })
                        .show(ui, help);
                });
            });
        }
    }

    fn visual(
        &mut self,
        ui: &mut Ui,
        clip: &mut Timeline,
        view: &BoardView<'_>,
        narrow: bool,
        protected: bool,
        reduced: bool,
    ) {
        let Some(frame) = view.elements.iter().find(|e| e.id == clip.frame) else {
            return;
        };
        let d = clip.duration();
        self.ms = self.ms.min(d);
        self.track = self.track.min(clip.tracks.len() - 1);
        if let Some(clock) = self.clock {
            let elapsed = self.start_ms as u64 + clock.elapsed().as_millis() as u64;
            self.ms = clip.mode.position(elapsed, d);
            if clip.mode == Mode::Once && self.ms == d {
                self.clock = None
            }
        }
        let width = ui.available_width();
        let stage_width = if narrow { width } else { width - 290. };
        let stage = |ui: &mut Ui, state: &mut Self, clip: &mut Timeline| {
            ui.set_width(stage_width);
            let mut visible = view
                .elements
                .iter()
                .filter(|e| e.id == frame.id || frame.bounds.contains(e.bounds.center()))
                .cloned()
                .collect::<Vec<_>>();
            if let Err(message) = super::gallery::sample_preview(
                ui,
                ui.scope_id(),
                clip,
                state.ms,
                frame.bounds,
                &mut visible,
            ) {
                state.clock = None;
                ui.colored_label(ui.visuals().error_fg_color, message);
                return;
            }
            let lane = &clip.tracks[state.track];
            let cam = lane.sample(state.ms);
            let object = lane
                .object
                .and_then(|id| view.elements.iter().find(|e| e.id == id));
            let mut s = CameraStep::fit(frame.id);
            s.translation = cam.offset;
            s.zoom = cam.scale;
            s.rotation = cam.turn;
            s.shear = cam.shear;
            let old = s;
            framing(ui, frame, &mut s, &visible, object);
            if s != old && !protected {
                let n = state.track;
                state.clock = None;
                let key = Key {
                    offset: s.translation,
                    scale: s.zoom,
                    turn: s.rotation,
                    shear: s.shear,
                    ..cam
                };
                insert(&mut clip.tracks[n], key);
            }
        };
        if narrow {
            stage(ui, self, clip);
            ui.add_enabled_ui(!protected, |ui| self.properties(ui, clip, view));
        } else {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| stage(ui, self, clip));
                ui.vertical(|ui| {
                    ui.set_width(274.);
                    ui.add_enabled_ui(!protected, |ui| self.properties(ui, clip, view));
                });
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!reduced && d > 0, |ui| {
                if glyph(
                    ui,
                    if self.clock.is_some() {
                        Icon::Pause
                    } else {
                        Icon::Play
                    },
                    "Play timeline",
                    false,
                    30.,
                )
                .clicked()
                    && self.clock.take().is_none()
                {
                    self.start_ms = if clip.mode == Mode::Out {
                        if self.ms == 0 { 0 } else { d - self.ms }
                    } else if self.ms == d {
                        0
                    } else {
                        self.ms
                    };
                    self.clock = Some(Instant::now());
                }
            });
            if ui
                .add(
                    egui::DragValue::new(&mut self.ms)
                        .range(0..=d)
                        .speed(10.)
                        .suffix(" ms"),
                )
                .changed()
            {
                self.clock = None
            }
            if let Some(t) = cue_picker(ui, clip, self.ms) {
                self.ms = t;
                self.clock = None;
            }
            ui.add_enabled_ui(!protected, |ui| {
                let lane = &mut clip.tracks[self.track];
                if glyph(ui, Icon::Plus, "Add keyframe at playhead", false, 30.).clicked() {
                    let mut key = lane.sample(self.ms);
                    if lane.keys.iter().any(|k| k.ms == self.ms) {
                        key.ms = (d + 800).min(600000);
                    }
                    self.ms = key.ms;
                    insert(lane, key);
                    self.clock = None;
                }
                let index = lane.keys.iter().position(|k| k.ms == self.ms);
                if glyph(ui, Icon::Trash, "Delete keyframe", false, 30.).clicked()
                    && let Some(i) = index
                {
                    if lane.keys.len() > 1 {
                        lane.keys.remove(i);
                    } else if clip.tracks.len() > 1 {
                        clip.tracks.remove(self.track);
                        self.track = 0;
                    }
                }
                ui.menu_button("+ Object", |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(220.)
                        .show(ui, |ui| {
                            for e in view.elements.iter().filter(|e| {
                                !e.hidden
                                    && e.kind != ElementKind::Frame
                                    && e.diagram.anchors == [None; 2]
                                    && frame.bounds.contains(e.bounds.center())
                            }) {
                                if ui
                                    .button(format!("{}   {}", e.reference(), layer_name(e)))
                                    .clicked()
                                {
                                    if let Some(i) = clip
                                        .tracks
                                        .iter()
                                        .position(|t| t.objects().any(|member| member == e.id))
                                    {
                                        self.track = i
                                    } else {
                                        self.track = clip.tracks.len();
                                        clip.tracks.push(Track {
                                            members: vec![],
                                            object: Some(e.id),
                                            keys: vec![
                                                Key::ZERO,
                                                Key {
                                                    ms: d.max(800),
                                                    ..Key::ZERO
                                                },
                                            ],
                                        });
                                    }
                                    self.clock = None;
                                    self.ms =
                                        clip.tracks[self.track].keys.last().map_or(0, |k| k.ms);
                                    ui.close();
                                }
                            }
                        });
                });
                ui.menu_button("Actions", |ui| {
                    self.clock = None;
                    self.actions(ui, clip, view, frame.bounds);
                })
                .response
                .on_hover_text("Add a cue or change the selected object at this time");
            });
        });
        self.lanes(ui, clip, view, protected);
    }
    fn actions(&mut self, ui: &mut Ui, clip: &mut Timeline, view: &BoardView<'_>, frame: Aabb) {
        ui.set_width(232.);
        ui.strong(format!("At {:.2} s", self.ms as f32 / 1000.));
        ui.add(
            egui::TextEdit::singleline(&mut self.event_label)
                .hint_text("Cue name or new text")
                .char_limit(180),
        );
        let label = self.event_label.trim();
        let valid = !label.is_empty() && !label.contains(['#', '\n', '\r']);
        let mut add = None;
        if ui
            .add_enabled(valid, egui::Button::new("Set cue"))
            .clicked()
        {
            add = Some(Action::Cue(label.to_owned()));
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(valid, egui::Button::new("Set caption"))
                .clicked()
            {
                add = Some(Action::Caption(label.to_owned()));
            }
            if ui.button("End caption").clicked() {
                add = Some(Action::Caption(String::new()));
            }
        });
        let locating = clip.locator(self.ms);
        if ui
            .button(if locating {
                "Hide scene inset"
            } else {
                "Show scene inset"
            })
            .clicked()
        {
            add = Some(Action::Locator(!locating));
        }
        let lane = &clip.tracks[self.track];
        if let Some(id) = lane.object {
            ui.separator();
            ui.add(egui::Label::new(name(view, id)).truncate());
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(valid, egui::Button::new("Set text"))
                    .clicked()
                {
                    add = Some(Action::Text(id, label.to_owned()));
                }
                for (title, v) in [("Show", true), ("Hide", false)] {
                    if ui.button(title).clicked() {
                        add = Some(Action::Visible(id, v));
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut self.tint);
                if ui.button("Set color").clicked() {
                    let [r, g, b] = self.tint;
                    add = Some(Action::Color(id, u32::from_be_bytes([255, r, g, b])));
                }
            });
            ui.menu_button("Move together", |ui| {
                ui.weak("Rotate around the selected object");
                egui::ScrollArea::vertical()
                    .max_height(225.)
                    .show(ui, |ui| {
                        for e in view.elements.iter().filter(|e| {
                            e.id != id
                                && !e.hidden
                                && e.kind != ElementKind::Frame
                                && e.diagram.anchors == [None; 2]
                                && frame.contains(e.bounds.center())
                        }) {
                            let included = clip.tracks[self.track].members.contains(&e.id);
                            if !included
                                && clip.tracks.iter().any(|t| t.objects().any(|o| o == e.id))
                            {
                                continue;
                            }
                            if ui
                                .selectable_label(
                                    included,
                                    format!("{}   {}", e.reference(), layer_name(e)),
                                )
                                .clicked()
                            {
                                let members = &mut clip.tracks[self.track].members;
                                if included {
                                    members.retain(|m| *m != e.id);
                                } else {
                                    members.push(e.id);
                                }
                            }
                        }
                    });
            });
        } else {
            ui.weak("Select an object track for text, visibility, color and grouping.");
        }
        if let Some(action) = add {
            clip.events
                .retain(|(ms, a)| *ms != self.ms || !a.same_channel(&action));
            clip.events.push((self.ms, action));
            clip.events.sort_by_key(|e| e.0);
            self.event_label.clear();
            ui.close();
        }
        let mut remove = None;
        egui::ScrollArea::vertical()
            .id_salt("actions at playhead")
            .max_height(139.)
            .show(ui, |ui| {
                for (i, (_, action)) in clip
                    .events
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.0 == self.ms)
                {
                    let label = match action {
                        Action::Caption(s) if s.is_empty() => "End caption".into(),
                        Action::Caption(s) => format!("Caption · {s}"),
                        Action::Locator(v) => {
                            format!("Scene inset · {}", if *v { "On" } else { "Off" })
                        }
                        Action::Cue(s) => format!("Cue · {s}"),
                        Action::Text(id, s) => format!("{} · {s}", name(view, *id)),
                        Action::Visible(id, v) => {
                            format!("{} · {}", name(view, *id), if *v { "Show" } else { "Hide" })
                        }
                        Action::Outline(id, c, w) => {
                            format!("{} · Outline {c:08X} · {w}", name(view, *id))
                        }
                        Action::Grow(id, birth, _, _) => {
                            format!("{} · Grow at {birth} ms", name(view, *id))
                        }
                        Action::Mirror(id, _, _) => format!("{} · Mirror", name(view, *id)),
                        Action::Color(id, c) => format!("{} · {c:08X}", name(view, *id)),
                        Action::Shader { target, .. } => {
                            format!("{} · Shader", name(view, *target))
                        }
                        Action::Timer { target, .. } => format!("{} · Timer", name(view, *target)),
                        Action::Instrument { target, .. } => {
                            format!("{} · Instrument", name(view, *target))
                        }
                    };
                    ui.horizontal(|ui| {
                        if glyph(ui, Icon::Trash, "Remove timed action", false, 26.).clicked() {
                            remove = Some(i);
                        }
                        ui.add(egui::Label::new(label).truncate());
                    });
                }
            });
        if let Some(i) = remove {
            clip.events.remove(i);
        }
    }
    fn properties(&mut self, ui: &mut Ui, clip: &mut Timeline, view: &BoardView<'_>) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("looping")
                .width(111.)
                .selected_text(mode_name(clip.mode))
                .show_ui(ui, |ui| {
                    for mode in Mode::ALL {
                        if ui
                            .selectable_label(clip.mode == mode, mode_name(mode))
                            .clicked()
                        {
                            clip.mode = mode;
                            if mode != Mode::Once {
                                clip.next = None
                            }
                            if mode.recursive() {
                                let duration = clip.duration().max(4000);
                                let mut track = Track {
                                    members: vec![],
                                    object: None,
                                    keys: vec![
                                        Key::ZERO,
                                        Key {
                                            ms: duration,
                                            scale: 4.,
                                            offset: Point::new(0.1, 0.),
                                            easing: Easing::Linear,
                                            ..Key::ZERO
                                        },
                                    ],
                                };
                                if let Some(t) = clip.tracks.iter_mut().find(|t| t.object.is_none())
                                {
                                    for k in &t.keys {
                                        if k.ms > 0 && k.ms < duration {
                                            insert(&mut track, *k);
                                        }
                                    }
                                    *t = track;
                                } else {
                                    clip.tracks.push(track);
                                }
                            }
                        }
                    }
                });
            let name = clip.next.map_or("End here".into(), |id| name(view, id));
            egui::ComboBox::from_id_salt("link")
                .width(140.)
                .truncate()
                .selected_text(name)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut clip.next, None, "End here");
                    for f in view
                        .elements
                        .iter()
                        .filter(|e| e.kind == ElementKind::Frame && !e.hidden)
                    {
                        if ui
                            .selectable_value(
                                &mut clip.next,
                                Some(f.id),
                                format!("Next · {}", layer_name(f)),
                            )
                            .clicked()
                        {
                            clip.mode = Mode::Once;
                        }
                    }
                })
                .response
                .on_hover_text("Link a slide when this animation ends");
        });
        let lane = &mut clip.tracks[self.track];
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    lane.object
                        .map_or_else(|| "Camera".into(), |id| name(view, id)),
                )
                .strong(),
            )
            .truncate(),
        );
        let mut k = lane.sample(self.ms);
        let before = k;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut k.scale)
                    .speed(0.01)
                    .range(0.01..=64.)
                    .prefix("Scale  ")
                    .suffix("×"),
            );
            if let Some(height) = &mut k.scale_y {
                ui.add(
                    egui::DragValue::new(height)
                        .speed(0.01)
                        .range(0.01..=64.)
                        .prefix("Height  ")
                        .suffix("×"),
                );
            }
            ui.add(
                egui::DragValue::new(&mut k.turn)
                    .speed(1.)
                    .range(-36000.0..=36000.)
                    .prefix("Turn  ")
                    .suffix("°"),
            );
        });
        ui.horizontal_wrapped(|ui| {
            if lane.object.is_none() {
                crate::motion::skew_control(ui, &mut k.shear);
            }
            for (label, v) in [("X  ", &mut k.offset.x), ("Y  ", &mut k.offset.y)] {
                ui.add(
                    egui::DragValue::new(v)
                        .prefix(label)
                        .speed(0.005)
                        .range(-8.0..=8.),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, ease) in [
                ("Smooth", Easing::Smooth),
                ("Linear", Easing::Linear),
                ("In", Easing::EaseIn),
                ("Out", Easing::EaseOut),
                ("Hold", Easing::Hold),
            ] {
                ui.selectable_value(&mut k.easing, ease, label);
            }
        });
        if before != k {
            insert(lane, k);
            self.clock = None;
        }
        if let Some(i) = lane.keys.iter().position(|k| k.ms == self.ms) {
            let min = if i == 0 { 0 } else { lane.keys[i - 1].ms + 1 };
            let max = lane.keys.get(i + 1).map_or(600000, |k| k.ms - 1);
            if ui
                .add(
                    egui::DragValue::new(&mut lane.keys[i].ms)
                        .range(min..=max)
                        .speed(10.)
                        .prefix("Key at  ")
                        .suffix(" ms"),
                )
                .changed()
            {
                self.ms = lane.keys[i].ms;
                self.clock = None;
            }
        } else {
            ui.weak("Edit a value to add a key here.");
        }
    }

    fn lanes(&mut self, ui: &mut Ui, clip: &mut Timeline, view: &BoardView<'_>, protected: bool) {
        let end = self
            .drag
            .map_or_else(|| clip.duration().max(1000), |(_, _, d)| d);
        let width = ui.available_width();
        let label = (width * 0.26).min(168.);
        let (r, _) = ui.allocate_exact_size(vec2(width, 24.), egui::Sense::hover());
        let x = |ms: u32| r.left() + label + (width - label - 18.) * ms as f32 / end as f32;
        let time = |v: f32| {
            ((v - x(0)) / (x(end) - x(0)) * end as f32)
                .round()
                .clamp(0., end as f32) as u32
        };
        let n = if width < 500. { 3 } else { 8 };
        for i in 0..=n {
            let ms = end * i / n;
            ui.painter().text(
                egui::pos2(x(ms), r.center().y),
                Align2::CENTER_CENTER,
                format!("{:.1}", ms as f32 / 1000.),
                FontId::monospace(11.),
                ui.visuals().text_color(),
            );
        }
        for (ms, _) in clip.cues() {
            ui.painter()
                .circle_filled(egui::pos2(x(ms), r.bottom() - 2.), 3., ACCENT);
        }
        let ruler = ui.interact(
            r,
            ui.scope_id().with("ruler"),
            egui::Sense::click_and_drag(),
        );
        if (ruler.clicked() || ruler.dragged())
            && let Some(p) = ruler.interact_pointer_pos()
        {
            self.ms = time(p.x).min(clip.duration());
            self.clock = None;
        }
        egui::ScrollArea::vertical()
            .id_salt("tracks")
            .max_height(151.)
            .show(ui, |ui| {
                for (i, t) in clip.tracks.iter_mut().enumerate() {
                    let (r, row) =
                        ui.allocate_exact_size(vec2(width, 33.), egui::Sense::click_and_drag());
                    let y = r.center().y;
                    let title = match t.object {
                        None => "Camera".into(),
                        Some(id) if t.members.is_empty() => name(view, id),
                        Some(id) => format!("Group ({}) · {}", t.members.len() + 1, name(view, id)),
                    };
                    row.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            true,
                            format!("{title} track"),
                        )
                    });
                    let p = ui.painter();
                    p.rect_filled(
                        r,
                        5.,
                        if i == self.track {
                            ACCENT.gamma_multiply(0.16)
                        } else {
                            ui.visuals().faint_bg_color
                        },
                    );
                    let ink = ui.visuals().strong_text_color();
                    p.with_clip_rect(
                        Rect::from_min_size(r.min, vec2(label - 10., 33.))
                            .intersect(ui.clip_rect()),
                    )
                    .text(
                        r.left_center() + vec2(8., 0.),
                        Align2::LEFT_CENTER,
                        title,
                        FontId::proportional(13.),
                        ink,
                    );
                    p.line_segment(
                        [egui::pos2(x(0), y), egui::pos2(x(end), y)],
                        Stroke::new(1., ui.visuals().weak_text_color()),
                    );
                    for (j, key) in t.keys.iter().enumerate() {
                        let center = egui::pos2(x(key.ms), y);
                        let active = self.track == i && key.ms == self.ms;
                        let a = if active { 7. } else { 5. };
                        p.add(egui::Shape::convex_polygon(
                            vec![
                                center - vec2(a, 0.),
                                center - vec2(0., a),
                                center + vec2(a, 0.),
                                center + vec2(0., a),
                            ],
                            if active { ACCENT } else { ink },
                            Stroke::new(1., ui.visuals().window_fill),
                        ));
                        if row.drag_started()
                            && !protected
                            && ui
                                .input(|input| input.pointer.press_origin())
                                .is_some_and(|pt| pt.distance(center) < 11.)
                        {
                            self.drag = Some((i, j, end));
                        }
                    }
                    p.vline(
                        x(self.ms),
                        r.y_range(),
                        Stroke::new(1.7, Color32::from_rgb(241, 100, 73)),
                    );
                    if (row.clicked() || row.dragged())
                        && let Some(pt) = row.interact_pointer_pos()
                    {
                        self.track = i;
                        self.clock = None;
                        if let Some((track, j, _)) = self.drag
                            && track == i
                        {
                            let lo = if j == 0 { 0 } else { t.keys[j - 1].ms + 1 };
                            let hi = t.keys.get(j + 1).map_or(end, |k| k.ms - 1);
                            self.ms = time(pt.x).clamp(lo, hi);
                            t.keys[j].ms = self.ms;
                        } else if pt.x >= x(0) - 8. {
                            self.ms = t
                                .keys
                                .iter()
                                .find(|k| (x(k.ms) - pt.x).abs() < 9.)
                                .map_or_else(|| time(pt.x), |k| k.ms);
                        }
                    }
                    if row.drag_stopped() {
                        self.drag = None
                    }
                    row.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
            });
    }
}
fn shader_tile(ui: &mut Ui, sample: &e6_editor::catalog::ShaderExample, width: f32) -> bool {
    let (area, response) =
        ui.allocate_exact_size(vec2(width, width * 0.72 + 21.), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, sample.title));
    if !ui.is_rect_visible(area) {
        return false;
    }
    let id = egui::Id::unique("shader thumbnail").with(sample.title);
    let tex = if let Some(tex) = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        tex
    } else {
        let asset = match sample.swatch() {
            Ok(asset) => asset,
            Err(error) => {
                ui.colored_label(ui.visuals().error_fg_color, error);
                return false;
            }
        };
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [asset.width as usize, asset.height as usize],
            &asset.rgba,
        );
        let tex = ui
            .ctx()
            .load_texture(sample.title, image, egui::TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(id, tex.clone()));
        tex
    };
    let mut tile = area;
    tile.max.y -= 21.;
    let visuals = ui.style().interact(&response);
    ui.painter().rect_filled(area, 5., visuals.weak_bg_fill);
    ui.painter()
        .rect_filled(tile, 5., Color32::from_rgb(10, 12, 25));
    let crop = (1. - tile.height() / width * 1.2) * 0.5;
    egui::Image::new(&tex)
        .uv(Rect::from_min_max(
            egui::pos2(0., crop),
            egui::pos2(1., 1. - crop),
        ))
        .corner_radius(5.)
        .paint_at(ui, tile);
    ui.painter().text(
        area.center_bottom() - vec2(0., 11.),
        Align2::CENTER_CENTER,
        sample.title,
        FontId::proportional(12.),
        visuals.text_color(),
    );
    response
        .on_hover_ui(|ui| {
            ui.set_max_width(184.);
            ui.strong(sample.technique);
            ui.label(sample.description);
        })
        .clicked()
}

fn name(view: &BoardView<'_>, id: ElementId) -> String {
    view.elements
        .iter()
        .find(|e| e.id == id)
        .map_or_else(|| format!("Missing {}", id.raw()), Element::reference)
}
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Once => "Once",
        Mode::Repeat => "Repeat",
        Mode::PingPong => "Ping-pong",
        Mode::Dive => "Infinite in",
        Mode::Out => "Infinite out",
    }
}
fn insert(t: &mut Track, key: Key) {
    match t.keys.binary_search_by_key(&key.ms, |k| k.ms) {
        Ok(i) => t.keys[i] = key,
        Err(i) => t.keys.insert(i, key),
    }
}
fn cue_picker(ui: &mut Ui, clip: &Timeline, ms: u32) -> Option<u32> {
    clip.cues().next()?;
    let active = clip.cues().rfind(|(t, _)| *t <= ms);
    let mut seek = None;
    let narrow = ui.ctx().content_rect().width() < 580.;
    egui::ComboBox::from_id_salt("cue jump")
        .width(if narrow { 80. } else { 144. })
        .height((ui.ctx().content_rect().height() - 88.).clamp(72., 365.))
        .truncate()
        .selected_text(if narrow {
            "Cues"
        } else {
            active.map_or("Cues", |(_, s)| s)
        })
        .show_ui(ui, |ui| {
            for (t, label) in clip.cues() {
                if ui
                    .selectable_label(
                        Some((t, label)) == active,
                        format!("{:05.2} s    {label}", t as f32 / 1000.),
                    )
                    .clicked()
                {
                    seek = Some(t);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Jump to a cue and pause");
    seek
}

pub fn animation_controls(
    ctx: &egui::Context,
    ms: u32,
    clip: &Timeline,
    duration: u32,
    running: bool,
    show_code: bool,
) -> HudCommand {
    if let Some(text) = clip.caption(ms) {
        // Keep the text in screen space, out of the hit-test tree. Camera
        // close-ups can go through several orders of magnitude in one shot.
        let bounds = ctx.content_rect();
        let size = if bounds.width() < 600. { 15. } else { 18. };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::unique("animation captions"),
        ));
        let galley = painter.layout(
            text.to_owned(),
            FontId::proportional(size),
            Color32::WHITE,
            (bounds.width() - 62.).clamp(100., 647.),
        );
        let rect = Align2::CENTER_BOTTOM
            .anchor_size(bounds.center_bottom() - vec2(0., 87.), galley.size());
        painter.rect_filled(
            rect.expand2(vec2(14., 8.)),
            6.,
            Color32::from_rgba_unmultiplied(4, 14, 26, 235),
        );
        painter.galley(rect.min, galley, Color32::WHITE);
    }
    let mut cmd = HudCommand::None;
    bar(
        ctx,
        "animation transport",
        Align2::CENTER_TOP,
        vec2(0., 14.),
        |ui| {
            ui.horizontal(|ui| {
                if glyph(
                    ui,
                    if running { Icon::Pause } else { Icon::Play },
                    "Play or pause animation   Space",
                    running,
                    30.,
                )
                .clicked()
                {
                    cmd = HudCommand::Animation {
                        time_ms: None,
                        playing: !running,
                    };
                }
                let mut t = ms;
                let available = ctx.content_rect().width();
                let extra = if clip.cues().next().is_none() {
                    0.
                } else if available < 580. {
                    88.
                } else {
                    160.
                };
                let controls = if available < 480. { 148. } else { 210. };
                ui.spacing_mut().slider_width =
                    (available - controls - extra - 92.).clamp(55., 290.);
                if ui
                    .add(egui::Slider::new(&mut t, 0..=duration).show_value(false))
                    .changed()
                {
                    cmd = HudCommand::Animation {
                        time_ms: Some(t),
                        playing: false,
                    };
                }
                if available < 480. {
                    ui.monospace(format!("{:.1}s", ms as f32 / 1000.));
                } else {
                    ui.monospace(format!(
                        "{:.2} / {:.2} s",
                        ms as f32 / 1000.,
                        duration as f32 / 1000.
                    ));
                }
                if let Some(time) = cue_picker(ui, clip, ms) {
                    cmd = HudCommand::Animation {
                        time_ms: Some(time),
                        playing: false,
                    };
                }
                let code = if clip.has_shaders() {
                    "Shader code"
                } else {
                    "Slide code"
                };
                if show_code
                    && ui
                        .add(
                            egui::Button::new(egui::RichText::new(code).strong())
                                .min_size(vec2(78., 30.)),
                        )
                        .on_hover_text("Pause to view and edit the code running on this slide")
                        .clicked()
                {
                    cmd = HudCommand::ShowSlideCode;
                }
            });
        },
    );
    cmd
}

pub(super) const CODE_BACKGROUND: Color32 = Color32::from_rgb(35, 37, 58);
const CODE_SIZE: f32 = 15.;

pub(super) fn script_editor(
    ui: &mut Ui,
    source: &mut String,
    elements: &[Element],
    id: Option<egui::Id>,
    width: f32,
    rows: usize,
) -> egui::Response {
    // Both editors use a dark surface even when the rest of the board is light.
    let visuals = ui.visuals_mut();
    visuals.weak_text_color = Some(Color32::from_rgb(182, 190, 218));
    visuals.text_cursor.stroke.color = Color32::WHITE;
    visuals.selection.bg_fill = Color32::from_rgb(78, 75, 155);
    visuals.selection.stroke.color = Color32::WHITE;
    let editor = egui::TextEdit::multiline(source)
        .code_editor()
        .hint_text(
            egui::RichText::new("Type your script here")
                .monospace()
                .size(CODE_SIZE),
        )
        .font(FontId::monospace(CODE_SIZE))
        .desired_rows(rows)
        .desired_width(width)
        .margin(12)
        .background_color(CODE_BACKGROUND)
        .text_color(Color32::WHITE)
        .char_limit(32768);
    use egui::text_edit::{CompletionPopup, Suggestion};
    let popup =
        CompletionPopup::new(id.unwrap_or_else(|| ui.make_persistent_id("animation source")))
            .word_boundary(|c| c.is_whitespace() || matches!(c, '=' | ','))
            .accept_keys(vec![egui::Key::Tab])
            .show(ui, editor.layouter(&mut code_layout), |q| {
                if !q.word.starts_with('@') {
                    return Vec::new();
                }
                let mut matches = Vec::new();
                for element in elements.iter().filter(|e| !e.hidden) {
                    let name = element.reference();
                    if name.starts_with(q.word) && name != q.word {
                        matches.push(Suggestion::new(name).description(layer_name(element)));
                        if matches.len() == 32 {
                            break;
                        }
                    }
                }
                matches
            });
    popup.text_edit.response.response
}

fn code_layout(ui: &Ui, buf: &dyn egui::TextBuffer, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    for line in buf.as_str().split_inclusive('\n') {
        let mut comment = false;
        for token in line.split_inclusive(|c: char| c.is_whitespace() || matches!(c, '=' | ',')) {
            comment |= token.contains('#');
            let color = if comment {
                Color32::from_rgb(170, 178, 205)
            } else {
                match token.trim() {
                    "frame" | "camera" | "object" | "group" | "next" | "shader" | "float"
                    | "return" | "survey" | "flight" => Color32::from_rgb(174, 242, 231),
                    "at" | "after" | "position" | "cue" | "locator" | "caption" | "wait"
                    | "timer" | "show" | "hide" | "text" | "color" | "let" | "loop" | "repeat"
                    | "end" => Color32::from_rgb(198, 180, 255),
                    "shear" | "in" | "out" | "smooth" | "linear" | "hold" | "once" | "pingpong"
                    | "dive" => Color32::from_rgb(255, 215, 129),
                    s if s.ends_with('=') => Color32::from_rgb(255, 215, 129),
                    s if s.starts_with('@') => Color32::from_rgb(128, 202, 255),
                    _ => Color32::WHITE,
                }
            };
            job.append(
                token,
                0.,
                egui::TextFormat::simple(FontId::monospace(CODE_SIZE), color),
            );
        }
    }
    // Only egui knows when its font atlas is rebuilt. A cached Galley would
    // retain stale texture coordinates even when the script is unchanged.
    ui.painter().layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_script(ctx: &egui::Context, scale: f32, texture: usize) {
        let mut input = egui::RawInput {
            max_texture_side: Some(texture),
            ..Default::default()
        };
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(scale);
        let source = "frame 1\ncamera\nat 0 1 0 0 0\nat 2000 2 0 0 0".to_owned();
        let mut frame = ctx.run_ui(input, |ui| {
            // A rebuilt atlas can allocate the same glyphs at different coordinates.
            let _ = ui.painter().layout_no_wrap(
                format!("Display {texture}"),
                FontId::proportional(27.),
                Color32::WHITE,
            );
            let actual = code_layout(ui, &source, 400.);
            let fresh = ui.painter().layout_job((*actual.job).clone());
            assert_eq!(actual.text(), source);
            assert_eq!(actual.pixels_per_point, scale);
            assert_eq!(actual.rows.len(), 4);
            for (row, expected) in actual.rows.iter().zip(&fresh.rows) {
                assert_eq!(row.visuals.mesh.vertices, expected.visuals.mesh.vertices);
            }
        });
        frame.textures_delta.clear();
    }

    #[test]
    fn script_text_tracks_display_scale() -> Result<(), String> {
        let ctx = egui::Context::default();
        for scale in [1., 2., 1.25] {
            render_script(&ctx, scale, 2048);
        }
        Ok(())
    }

    #[test]
    fn script_text_survives_replacing_the_font_atlas() -> Result<(), String> {
        let ctx = egui::Context::default();
        render_script(&ctx, 2., 2048);
        render_script(&ctx, 2., 4096);
        Ok(())
    }
}
