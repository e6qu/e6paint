//! Authoring shortcuts create ordinary document elements in one undo step.
use super::*;
use e6_editor::animation::{check_fill, gradient::Gradient};
use e6_scene::appearance::{Appearance, Blend, ShaderLayer};
use serde_json::{Value, json};

impl BoardApi {
    pub(super) fn work_area(&self) -> Value {
        let presentations = self.decks();
        self.doc.with_elements(|es| {
            let (page, shaders) = e6_editor::scenes::work_area(es);
            let animations = page
                .entries
                .iter()
                .filter(|e| e.triggered())
                .collect::<Vec<_>>();
            let projects=es.iter().filter_map(|e|e.project.as_ref().map(|p|json!({"id":e.id,"name":e.text,"family":p.family,"parts":p.original.len()}))).collect::<Vec<_>>();
            json!({"projects":projects,"presentations":presentations, "animations":animations,"shaders":shaders})
        })
    }

    pub(super) fn nature_scene(
        &mut self,
        board: Vec<Element>,
        size: Size,
    ) -> Result<Value, String> {
        if self.present.is_some() {
            return Err("Exit playback before inserting a scene".into());
        }
        let parts = board
            .len()
            .checked_sub(1)
            .ok_or("Missing generated frame")?;
        let id = self.insert_scene(board, size)?;
        Ok(json!({"id":id,"parts":parts}))
    }

    pub(super) fn create_animation(&mut self, name: Option<String>) -> Result<Value, String> {
        if self.present.is_some() {
            return Err("Exit playback before creating an animation".into());
        }
        let name = decks::title(
            name.unwrap_or_else(|| format!("Animation {}", self.doc.frames().len() + 1)),
        )?;
        let size = Size::new(800., 450.);
        let mut frame = Element::new(
            ElementId::from_raw(1),
            ElementKind::Frame,
            Aabb::from_min_size(Point::ZERO, size),
            0,
        )
        .outlined(0xff7777e2, 2.)
        .with_text(name, 20.);
        let actor = Element::new(
            ElementId::from_raw(2),
            ElementKind::Ellipse,
            Aabb::from_min_size(Point::new(336., 161.), Size::new(128., 128.)),
            0xff5346d7,
        );
        frame.script = "frame 1\nloop pingpong\nobject 2\nat 0 1 0 -0.3 0 smooth\nat 900 1.4 0 0 -0.18 smooth\nat 1800 1 0 0.3 0 smooth".into();
        e6_editor::animation::compile(&frame.script)?;
        let id = self.insert_scene(vec![frame, actor], size)?;
        Ok(json!({"id":id, "reference":self.element(id)?.reference()}))
    }

    pub(super) fn create_shader(
        &mut self,
        id: Option<ElementId>,
        name: Option<String>,
        line: bool,
        source: Option<String>,
        gradient: Option<Gradient>,
        effect: Option<String>,
    ) -> Result<Value, String> {
        if self.present.is_some() {
            return Err("Exit playback before creating a shader".into());
        }
        let preset = effect
            .as_ref()
            .map(|key| {
                e6_editor::animation::ink::PRESETS
                    .iter()
                    .find(|p| p.id == key)
                    .ok_or("Unknown ink effect")
            })
            .transpose()?;
        if preset.is_some() && (source.is_some() || gradient.is_some()) {
            return Err("Use either an effect preset or custom source".into());
        }
        let source = source.or_else(|| preset.map(|p| p.source.to_owned()));
        let name = name.or_else(|| preset.map(|p| p.name.to_owned()));
        let line = line || preset.is_some();
        let source = match (source, gradient) {
            (Some(_), Some(_)) => return Err("Provide either source or gradient".into()),
            (Some(code), None) => code,
            (None, Some(ramp)) => ramp.source(),
            (None, None) => "return vec3(uv.x, uv.y, 0.5 + 0.5 * sin(time));".to_owned(),
        };
        let mut shape = if let Some(id) = id {
            let e = self.editable(id)?;
            if !Appearance::can_paint(&e) {
                return Err("Choose a shape or path".into());
            }
            if line && preset.is_none() && e.stroke_width == 0. {
                return Err("Set a nonzero line width first".into());
            }
            e
        } else {
            let size = Size::new(480., 300.);
            let origin = self.layout_origin(size);
            let bounds = Aabb::from_min_size(origin, size);
            api::check_bounds(bounds)?;
            Element::new(ElementId::from_raw(0), ElementKind::Rect, bounds, 0)
                .outlined(0xff5346d7, if line { 18. } else { 0. })
        };
        let mut appearance = shape.appearance.as_deref().cloned().unwrap_or_default();
        let line = line || shape.is_ink_path();
        if let Some(p) = preset {
            appearance.halo = Some(p.radius);
        }
        let layers = if line {
            &mut appearance.line_layers
        } else {
            &mut appearance.layers
        };
        let index = layers.len();
        let label = if gradient.is_some() {
            "Gradient"
        } else {
            "Shader"
        };
        let name = decks::title(name.unwrap_or_else(|| format!("{label} {}", index + 1)))?;
        layers.push(ShaderLayer {
            name,
            source,
            blend: if index == 0 {
                Blend::Replace
            } else {
                Blend::Over
            },
            opacity: 1.,
            enabled: true,
            start_ms: 0,
            end_ms: 10000,
        });
        check_fill(&appearance)?;
        shape.appearance = Some(Arc::new(appearance.clone()));
        self.fills.get_mut().image(&shape, 0, 384)?;
        self.keep_demo_copy()?;
        let id = if let Some(id) = id {
            self.save_appearance(id, appearance)?;
            id
        } else {
            let id = self
                .doc
                .insert_element(&ElementSpec::of(&shape))
                .map_err(api::error)?;
            self.doc.commit();
            self.dirty = true;
            self.apply_tool(Tool::Select);
            self.selection.set([id]);
            self.deck_fit(shape.bounds);
            id
        };
        Ok(json!({"id":id,"reference":self.element(id)?.reference(),"index":index,"line":line}))
    }

    pub(super) fn convert_gradient(
        &mut self,
        id: ElementId,
        line: bool,
        operand: &[usize],
        index: usize,
    ) -> Result<Value, String> {
        let e = self.editable(id)?;
        let mut paint = e
            .appearance
            .as_deref()
            .cloned()
            .ok_or("Shape has no paint stack")?;
        let mut current = &mut paint;
        for &i in operand {
            current = &mut current
                .compound
                .as_mut()
                .and_then(|c| c.operands.get_mut(i))
                .ok_or("Unknown operand")?
                .appearance;
        }
        let layers = if line {
            &mut current.line_layers
        } else {
            &mut current.layers
        };
        let layer = layers.get_mut(index).ok_or("Unknown layer")?;
        let source = Gradient::read(&layer.source)
            .ok_or("Choose a gradient layer")?
            .shader();
        layer.source.clone_from(&source);
        self.save_appearance(id, paint)?;
        Ok(json!({"id":id,"source":source}))
    }
}

impl BoardApi {
    pub(super) fn run_work_action(&mut self, action: e6_ui::WorkAction) -> Result<(), String> {
        use e6_ui::WorkAction::*;
        match action {
            Source(id) => self.perform_toolbar(HudCommand::ViewSource(Some(id))),
            Plant(recipe) => {
                self.execute(BoardCommand::CreatePlant { recipe })?;
            }
            Mandelbrot => {
                self.execute(BoardCommand::CreateMandelbrot {})?;
            }
            Project(kind) => {
                self.chrome.project = Some(e6_ui::projects::Editor::new(kind));
                self.chrome.panel = None;
            }
            EditProject(id) => {
                self.editable(id)?;
                let project = self
                    .doc
                    .project(id)
                    .ok_or("Select an agile board or diagram")?;
                self.chrome.project = Some(e6_ui::projects::Editor::edit(id, &project));
                self.chrome.panel = None;
            }
            Presentation => {
                self.keep_demo_copy()?;
                self.chrome.panel = Some(DrawerTab::Presentations);
                self.execute(BoardCommand::CreatePresentation {
                    name: None,
                    origin: None,
                })?;
            }
            Animation => {
                self.execute(BoardCommand::CreateAnimation { name: None })?;
                self.edit_presentation(None, PresentationEditor::Motion, None)?;
            }
            Shader(target) => {
                let index = match target {
                    Some(id) => self
                        .element(id)?
                        .appearance
                        .as_ref()
                        .map_or(0, |p| p.layers.len()),
                    None => 0,
                };
                self.execute(BoardCommand::CreateShader {
                    id: target.map(Into::into),
                    name: None,
                    line: false,
                    source: None,
                    gradient: None,
                    effect: None,
                })?;
                let id = self.edit_presentation(target, PresentationEditor::Fill, None)?;
                self.select_paint(id, false, vec![], index)?;
            }
            Paint {
                id,
                line,
                operand,
                index,
            } => {
                self.edit_presentation(Some(id), PresentationEditor::Fill, None)?;
                self.select_paint(id, line, operand, index)?;
            }
            Motion { id, code } => {
                self.edit_presentation(
                    Some(id),
                    if code {
                        PresentationEditor::Code
                    } else {
                        PresentationEditor::Motion
                    },
                    None,
                )?;
            }
        }
        Ok(())
    }

    fn select_paint(
        &mut self,
        id: ElementId,
        line: bool,
        operand: Vec<usize>,
        index: usize,
    ) -> Result<(), String> {
        self.fill_editor
            .as_mut()
            .filter(|editor| editor.id == id)
            .ok_or("Missing paint editor")?
            .select_layer(line, operand, index)
    }
}
