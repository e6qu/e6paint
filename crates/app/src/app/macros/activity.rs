//! Describe successful commands, never keystrokes, reads or host requests.
//! A gesture becomes a scene operation at release, independent of frame rate.
use super::*;
use BoardCommand as C;
use HudCommand as H;
use e6_editor::shortcut::ShortcutAction as Key;
use e6_ui::ShapeSource;
use gesture::Command as Edit;

#[derive(Default)]
pub(in crate::app) struct Gesture {
    geometry: BTreeSet<ElementId>,
    rotated: f32,
    pivot: Option<(ElementId, Point)>,
    selected: bool,

    extra: Option<C>,
}

impl Gesture {
    pub(in crate::app) fn observe(&mut self, commands: &[Edit], doc: &BoardDoc) {
        for cmd in commands {
            match *cmd {
                Edit::Translate { id, .. }
                | Edit::SetGeometry { id, .. }
                | Edit::SetBezier { id, .. } => {
                    self.geometry.insert(id);
                }
                Edit::RotateSelection { delta } => self.rotated += delta,
                Edit::SetRotation { id, angle } => {
                    if let Some(old) =
                        doc.with_elements(|es| es.iter().find(|e| e.id == id).map(|e| e.rotation))
                    {
                        self.rotated += angle - old;
                    }
                }
                Edit::SetPivot { id, pivot } => self.pivot = Some((id, pivot)),
                Edit::Select(_) | Edit::ToggleSelect(_) | Edit::ClearSelection => {
                    self.selected = true
                }
                Edit::Erase { ref points, width } => {
                    self.extra = Some(C::Erase {
                        points: points.clone(),
                        width,
                    })
                }
                Edit::Grow(anchor) => self.extra = Some(C::Grow { anchor }),
                Edit::Reconnect {
                    id,
                    points,
                    anchors,
                } => {
                    self.extra = Some(C::Reconnect {
                        id: id.into(),
                        points,
                        anchors,
                    })
                }
                _ => {}
            }
        }
    }

    fn finish(self, board: &mut BoardApi) -> Result<Option<String>, String> {
        if let Some(cmd) = self.extra {
            return command(&cmd).map(Some);
        }
        if let Some(id) = board.last_inserted {
            board.drawn_shape(id, ShapeSource::Drawing)?;
            return Ok(None);
        }
        if !self.geometry.is_empty() {
            board.update_shape_lines(&self.geometry)?;
            return Ok(None);
        }
        if let Some((id, p)) = self.pivot {
            return Ok(Some(format!("pivot({}, {}, {})", json!(id), p.x, p.y)));
        }
        let ids = board.selection.iter().collect::<Vec<_>>();
        let single = match ids.as_slice() {
            [id] => Some(json!(id)),
            _ => None,
        };
        let call = if self.rotated != 0. {
            let angle = self.rotated.to_degrees();
            if let Some(id) = single {
                return Ok(Some(format!("rotate({id}, {angle})")));
            }
            Some(format!("rotate({angle})"))
        } else {
            None
        };
        Ok(match call {
            Some(line) => Some(format!("{}\n{line}", select(&ids))),
            None if self.selected => Some(select(&ids)),
            None => None,
        })
    }
}

fn select(ids: &[ElementId]) -> String {
    // At 64 arguments the call exceeds the scene parser's 128-token limit.
    if ids.len() >= 64 {
        return format!("command({})", json!({"op":"select", "ids":ids}));
    }
    format!(
        "select({})",
        ids.iter()
            .map(|id| json!(id).to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn shape_code(e: &Element, source: ShapeSource) -> Result<String, String> {
    let b = e.bounds;
    if source == ShapeSource::Existing {
        if let Some(points) = e.bezier_points() {
            return command(&C::SetBezier {
                id: e.id.into(),
                points,
            });
        }
        if !b.size().is_positive() {
            let id = json!(e.id);
            return Ok(format!(
                "move({id}, {} - get({id}).x, {} - get({id}).y)",
                b.min.x, b.min.y
            ));
        }
        return command(&C::Geometry {
            id: e.id.into(),
            bounds: b,
        });
    }
    if source == ShapeSource::Detailed {
        return detailed_creation(e);
    }
    let pos = format!(
        "{}, {}, {}, {}",
        b.min.x,
        b.min.y,
        b.size().width,
        b.size().height
    );
    let color = format!("\"#{:08X}\"", e.color);
    let text = json!(e.text);
    Ok(match e.kind {
        ElementKind::Rect if e.diagram.form == Form::Rectangle => {
            format!("rect({pos}, {color}, {text})")
        }
        ElementKind::Ellipse => format!("ellipse({pos}, {color}, {text})"),
        ElementKind::Sticky => format!("sticky({pos}, {text}, {color})"),
        ElementKind::Frame => format!("frame({pos}, {text}, {color})"),
        ElementKind::Text => format!("text({pos}, {text}, {color})"),
        _ => detailed_creation(e)?,
    })
}

fn detailed_creation(e: &Element) -> Result<String, String> {
    // The create command validates the box before deriving exact bounds from points.
    let mut bounds = e.bounds;
    if !e.points.is_empty() {
        bounds.max.x = bounds.max.x.max(bounds.min.x + 1.);
        bounds.max.y = bounds.max.y.max(bounds.min.y + 1.);
    }
    command(&C::Create {
        name: (!e.alias.is_empty()).then(|| e.alias.clone()),
        kind: e.kind,
        bounds,
        text: Some(e.text.clone()),
        fill: Some(e.color),
        stroke: Some(e6_ui::PenSettings {
            color: e.stroke_color,
            width: e.stroke_width,
        }),
        diagram: Some(e.diagram),
        points: Some(e.points.clone()),
        font_size: Some(e.font_size),
    })
}

fn command(cmd: &C) -> Result<String, String> {
    let value = compact(cmd)?;
    Ok(format!("command({value})"))
}

impl BoardApi {
    pub(in crate::app) fn logging_actions(&self) -> bool {
        !self.passive_frame && !self.chrome.workspace.paused
    }

    pub(in crate::app) fn reflect_workspace(
        &mut self,
        before: [(e6_ui::WindowName, e6_ui::WindowState, Option<[f32; 4]>); 3],
        page: e6_ui::WorkspacePage,
        dragging: bool,
    ) {
        use e6_ui::{WindowName as N, WindowState as W, WorkspaceAction as A};
        let mut events = self.chrome.tab_events().collect::<Vec<_>>();
        if !self.logging_actions() {
            return;
        }
        let source = &self.chrome.workspace.page;
        if page != *source {
            events.push(A::Source(source.clone()));
        }
        // egui also constrains windows to the viewport during passive layout.
        for ((_, old, rect), (name, state, next)) in
            before.into_iter().zip(self.chrome.window_states())
        {
            if state != old {
                // Opening a drawer is already a Panel command.
                if name != N::Scenes
                    || matches!(state, W::Minimize | W::Maximize)
                    || old == W::Maximize
                {
                    let state = if state == W::Open && old == W::Maximize {
                        W::Restore
                    } else {
                        state
                    };
                    events.push(A::Window { name, state });
                }
            } else if dragging
                && state == W::Open
                && let (Some(a), Some(b)) = (rect, next)
                && a != b
            {
                events.push(A::Layout { name, rect: b });
            }
        }
        for action in events {
            if let Err(message) = self.activity(&C::Workspace { action }, &Value::Null) {
                self.chrome.workspace.error = Some(message);
            }
        }
    }

    fn drawn_shape(&mut self, id: ElementId, source: ShapeSource) -> Result<(), String> {
        let line = shape_code(&self.element(id)?, source)?;
        self.chrome.workspace.update_shape(id, source, line);
        Ok(())
    }

    fn update_shape_lines(&mut self, ids: &BTreeSet<ElementId>) -> Result<(), String> {
        let log = &mut self.chrome.workspace;
        self.doc.with_elements(|es| {
            for e in es.iter().filter(|e| ids.contains(&e.id)) {
                let source = log.shape_source(e.id).unwrap_or(ShapeSource::Existing);
                log.update_shape(e.id, source, shape_code(e, source)?);
            }
            Ok(())
        })
    }

    fn view_call(&self) -> String {
        let center = self.viewport_center_world();
        format!("view({}, {}, {})", center.x, center.y, self.camera.zoom)
    }

    pub(super) fn activity(&mut self, cmd: &C, reply: &Value) -> Result<(), String> {
        let line = match cmd {
            C::Pointer { events, .. }
                if self.gesture.tool == Tool::Pan
                    && events
                        .iter()
                        .any(|e| matches!(e, gesture::PointerEvent::Release { .. })) =>
            {
                self.view_call()
            }
            C::Pointer { events, .. } => {
                if !events.iter().any(|e| {
                    matches!(
                        e,
                        gesture::PointerEvent::Release { .. }
                            | gesture::PointerEvent::DoubleClick { .. }
                    )
                }) {
                    return Ok(());
                }
                let Some(line) = std::mem::take(&mut self.code_gesture).finish(self)? else {
                    return Ok(());
                };
                line
            }
            C::Select { .. } => select(&self.selection.iter().collect::<Vec<_>>()),
            C::Move { .. }
            | C::Shortcut {
                action: Key::NudgeSelection { .. },
            } => {
                return self.update_shape_lines(&self.selection.iter().collect());
            }
            C::Geometry { id, .. } | C::SetBezier { id, .. } => {
                return self.update_shape_lines(&BTreeSet::from([id.clone().resolve(self)?]));
            }
            C::Place { .. } if self.last_inserted.is_some() => {
                return self.drawn_shape(
                    self.last_inserted.ok_or("Missing placed shape")?,
                    ShapeSource::Drawing,
                );
            }
            C::Label { id, text } => format!("label({}, {})", json!(id), json!(text)),
            C::SetScript { id, source } => format!("script({}, {})", json!(id), json!(source)),
            C::Create {
                name: None,
                diagram,
                stroke: None,
                font_size: None,
                points: None,
                ..
            } if diagram.is_none_or(|d| {
                d == e6_scene::Diagram {
                    form: d.form,
                    ..Default::default()
                }
            }) =>
            {
                let id = serde_json::from_value(reply["id"].clone()).map_err(|e| e.to_string())?;
                return self.drawn_shape(id, ShapeSource::Drawing);
            }
            C::Create { .. } => {
                let id = serde_json::from_value(reply["id"].clone()).map_err(|e| e.to_string())?;
                return self.drawn_shape(id, ShapeSource::Detailed);
            }
            C::CreateMandelbrot {} => r#"command({"op":"create_mandelbrot"})"#.into(),
            C::CreatePlant { recipe }
                if e6_editor::botany::species(&recipe.species)?.recipe() == *recipe =>
            {
                format!("plant({})", json!(recipe.species))
            }
            C::Shortcut { action: Key::Group } | C::Toolbar { command: H::Group } => {
                "group()".into()
            }
            C::Shortcut {
                action: Key::Ungroup,
            }
            | C::Toolbar {
                command: H::Ungroup,
            } => "ungroup()".into(),
            C::Toolbar {
                command: H::SplitShapes,
            } => "split()".into(),
            C::Toolbar {
                command: H::FlipHorizontal,
            } => "flipX()".into(),
            C::Toolbar {
                command: H::FlipVertical,
            } => "flipY()".into(),
            C::Toolbar {
                command: H::MergeShapes(mode),
            } => format!("merge({})", json!(mode)),
            C::Toolbar {
                command: H::Align(mode),
            } => format!("align({})", json!(mode)),
            C::Toolbar {
                command: H::Rotate(delta),
            } => format!("rotate({})", delta.to_degrees()),
            C::Toolbar {
                command: H::FillColor(color),
            } => format!("fill(\"#{color:08X}\")"),
            C::Toolbar {
                command: H::LineColor(color),
            } => format!("lineColor(\"#{color:08X}\")"),
            C::Toolbar { command: H::Undo } | C::Shortcut { action: Key::Undo } => "undo()".into(),
            C::Toolbar { command: H::Redo } | C::Shortcut { action: Key::Redo } => "redo()".into(),
            C::Rename { title } => format!("rename({})", json!(title)),
            C::Workspace { action } => format!("workspace({})", json!(action)),
            C::Panel { tab: Some(tab) } => format!("panel({})", json!(tab)),
            C::Panel { tab: None } => "panel()".into(),
            C::Toolbar {
                command: H::Tool(tool),
            }
            | C::Shortcut {
                action: Key::ApplyTool(tool),
            } => format!("tool({})", json!(tool)),
            C::FinishEditing {} => return Ok(()),
            C::Zoom { .. } | C::Pan { .. } | C::View { .. } => self.view_call(),
            _ => command(cmd)?,
        };
        let key = match cmd {
            C::Workspace {
                action: e6_ui::WorkspaceAction::Layout { name, .. },
            } => Some(format!("layout:{name:?}")),
            C::Label { id, .. } => Some(format!("label:{}", json!(id))),
            C::Pan { .. } | C::Zoom { .. } | C::View { .. } => Some("camera".into()),
            _ => None,
        };
        self.chrome.workspace.push(line, key);
        Ok(())
    }
}

pub(super) fn visible(cmd: &C) -> bool {
    permitted(cmd)
        || matches!(
            cmd,
            C::Rename { .. }
                | C::Panel { .. }
                | C::Workspace { .. }
                | C::Timer { .. }
                | C::PasteAt { .. }
                | C::Pin { .. }
                | C::ResetDefaults {}
                | C::EditPresentation { .. }
                | C::Shortcut {
                    action: Key::Undo
                        | Key::Redo
                        | Key::CopySelection
                        | Key::CutSelection
                        | Key::Paste
                }
                | C::Toolbar {
                    command: H::Undo
                        | H::Redo
                        | H::ToggleMinimap
                        | H::ToggleGrid
                        | H::ToggleSketch
                        | H::ToggleTheme
                        | H::TogglePresentationControls
                        | H::EditLabel(_)
                        | H::EditFill(_)
                        | H::EditLinePaint(_)
                        | H::EditSlide
                        | H::EditSlideCode
                        | H::ShowSlideCode
                        | H::ViewSource(_)
                        | H::WorkspaceSource
                }
        )
}

pub(super) fn interactive(cmd: &C) -> bool {
    match cmd {
        // History goes through explicit REPL boundaries, never an embedded command.
        C::Shortcut {
            action: Key::Undo | Key::Redo,
        }
        | C::Toolbar {
            command: H::Undo | H::Redo,
        } => false,
        C::Export {
            format: ExportFormat::Json,
            ..
        }
        | C::Read {}
        | C::Scenes {}
        | C::GetAppearance { .. }
        | C::GetScript { .. }
        | C::GetSource { .. }
        | C::GetWorkspaceSource {}
        | C::GetProject { .. }
        | C::WorkArea {}
        | C::PlantPresets {}
        | C::Presentations {}
        | C::Templates { .. }
        | C::HitTest { .. }
        | C::Search { .. }
        | C::CheckScript { .. }
        | C::CriticalPath { .. }
        | C::Image { .. } => true,
        _ => visible(cmd),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gesture::PointerEvent::{Move, Press, Release};

    fn send(board: &mut BoardApi, value: Value) -> Result<Value, String> {
        board.execute(serde_json::from_value(value).map_err(|e| e.to_string())?)
    }

    fn trace(board: &BoardApi) -> String {
        board
            .chrome
            .workspace
            .lines()
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn gesture_code_replays_one_drag_and_final_text_without_recording() -> Result<(), String> {
        let mut b = BoardApi::empty();
        let pointer = |events| C::Pointer {
            events,
            screen: false,
            shift: false,
            free: false,
            centered: false,
        };
        b.execute(C::Toolbar {
            command: H::Tool(Tool::Rect),
        })?;
        b.execute(pointer(vec![
            Press {
                at: Point::new(100., 100.),
            },
            Release {
                at: Point::new(220., 200.),
            },
        ]))?;
        b.execute(pointer(vec![Press {
            at: Point::new(145., 155.),
        }]))?;
        for i in 1..=12 {
            b.execute(pointer(vec![Move {
                at: Point::new(145. + i as f32, 155.),
            }]))?;
        }
        b.execute(pointer(vec![Release {
            at: Point::new(175., 155.),
        }]))?;
        for text in ["A", "A \"leaf\"\n🌱"] {
            send(&mut b, json!({"op":"label","id":1,"text":text}))?;
        }
        let source = trace(&b);
        assert!(source.contains("rect(130, 100, 120, 100"), "{source}");
        assert!(!source.contains("move("), "{source}");
        assert_eq!(source.matches("label(").count(), 1, "{source}");
        assert!(!source.contains("pointer"));
        assert!(!b.recorder.active);
        let mut copy = BoardApi::empty();
        copy.process_macro(Action::Eval { source })?;
        assert_eq!(copy.doc.elements(), b.doc.elements());
        Ok(())
    }

    #[test]
    fn repaints_never_publish_actions_or_replace_the_last_camera_edit() -> Result<(), String> {
        let mut b = BoardApi::empty();
        eval(&mut b, "view(100, 50, 1)")?;
        let original = trace(&b);
        b.passive_frame = true;
        for _ in 0..3 {
            b.execute(C::Pan {
                delta: Point::new(1., 0.),
            })?;
            b.execute(C::Panel { tab: None })?;
        }
        assert_eq!(trace(&b), original);
        b.passive_frame = false;
        eval(&mut b, "rect(20, 10, 70, 50)\nmove(12, 0)\nundo()\nundo()")?;
        assert!(trace(&b).ends_with("undo()\nundo()"));
        Ok(())
    }

    #[test]
    fn large_selection_replays_without_spending_repl_bindings() -> Result<(), String> {
        let mut b = BoardApi::empty();
        eval(&mut b, "repeat(129) { rect(i * 20, 0, 15, 15) }")?;
        let ids = (1..=129).collect::<Vec<_>>();
        send(&mut b, json!({"op":"select", "ids":ids}))?;
        let mut copy = BoardApi::empty();
        let reply = eval(&mut copy, &trace(&b))?;
        assert_eq!(reply["selection"], json!(ids));
        Ok(())
    }

    #[test]
    fn actions_exclude_reads_private_inputs_errors_and_trial_commands() -> Result<(), String> {
        let mut b = BoardApi::empty();
        b.execute(C::Read {})?;
        assert!(b.execute(C::Move { dx: 1., dy: 2. }).is_err());
        assert!(
            b.execute(C::OpenBoard {
                base64: "private".into(),
                confirm: false
            })
            .is_err()
        );
        let source = r##"rect(10,20,80,40)
fill("#112233")
lineColor("#331122")
move(5, 6)
rotate(10)
view(120, 150, 2)
command({"op":"label","id":1,"text":"leaf } // tree"})
command("{\"op\":\"move\",\"dx\":5,\"dy\":6}")"##;
        b.process_macro(Action::Check {
            source: source.into(),
        })?;
        assert!(trace(&b).is_empty());
        b.process_macro(Action::Eval {
            source: source.into(),
        })?;
        assert_eq!(b.chrome.workspace.lines().len(), 6);
        let lines = trace(&b);
        assert!(lines.contains("fill(\"#FF112233\")"), "{lines}");
        let mut copy = BoardApi::empty();
        copy.process_macro(Action::Eval { source: lines })?;
        assert_eq!(copy.doc.elements(), b.doc.elements());
        assert!(
            b.process_macro(Action::Eval {
                source: r#"command({"op":"reset_local","confirm":true})"#.into()
            })
            .is_err()
        );
        assert_eq!(b.chrome.workspace.lines().len(), 6);
        let state = b.execute(C::Read {})?;
        assert_eq!(state["workspace"]["code"]["lines"], 6);
        assert!(!state["workspace"]["code"].to_string().contains("leaf"));
        b.replace_doc(BoardDoc::new());
        assert!(trace(&b).is_empty());
        Ok(())
    }

    #[test]
    fn workspace_drafts_must_be_current_and_valid_before_replacing_the_board() -> Result<(), String>
    {
        let mut b = BoardApi::empty();
        let source = b.doc.json_dump().map_err(api::error)?;
        let revision = b.doc.source_revision();
        let w = &mut b.chrome.workspace;
        w.board = Some((revision, source.clone()));
        w.draft = Some("{".into());
        b.apply_workspace_code();
        assert!(b.chrome.workspace.error.is_some());
        assert_eq!(b.chrome.workspace.draft.as_deref(), Some("{"));
        b.chrome.workspace.draft = Some(source.clone());
        b.execute(C::Rename {
            title: "Edited".into(),
        })?;
        b.apply_workspace_code();
        assert!(
            b.chrome
                .workspace
                .error
                .as_deref()
                .is_some_and(|s| s.contains("changed"))
        );
        assert_eq!(b.doc.title(), "Edited");
        b.chrome.workspace.board = Some((
            b.doc.source_revision(),
            b.doc.json_dump().map_err(api::error)?,
        ));
        b.apply_workspace_code();
        assert_eq!(b.doc.title(), "Untitled board");
        assert!(b.chrome.workspace.draft.is_none());
        Ok(())
    }

    #[test]
    fn geometry_updates_its_original_line_even_across_other_shapes() -> Result<(), String> {
        let mut b = BoardApi::empty();
        eval(
            &mut b,
            "rect(20,30,40,50)\nellipse(200,40,60,70)\nselect(1,2)",
        )?;
        eval(&mut b, "move(15,5)\nmove(10,20)\nresize(1,55,80)")?;
        let source = trace(&b);
        assert!(source.starts_with("rect(45, 55, 55, 80,"), "{source}");
        assert!(source.contains("ellipse(225, 65, 60, 70,"), "{source}");
        assert_eq!(b.chrome.workspace.lines().len(), 3);
        let mut copy = BoardApi::empty();
        eval(&mut copy, &source)?;
        let bounds = |b: &BoardApi| {
            b.doc
                .elements()
                .iter()
                .map(|e| e.bounds)
                .collect::<Vec<_>>()
        };
        assert_eq!(bounds(&b), bounds(&copy));
        b.chrome.workspace = Default::default();
        eval(&mut b, "move(5,0)\nmove(10,15)")?;
        assert_eq!(b.chrome.workspace.lines().len(), 2);
        eval(&mut copy, &trace(&b))?;
        assert_eq!(bounds(&b), bounds(&copy));
        Ok(())
    }

    #[test]
    fn brush_cuts_the_swept_region_and_undo_restores_the_original_objects() -> Result<(), String> {
        let mut b = BoardApi::empty();
        eval(
            &mut b,
            r##"rect(10, 10, 100, 80, "#ff8811")
line(10,140,110,140,"#336699",6)
rect(10,170,100,50,"#eef123")
command({"op":"toolbar","command":"ToggleLock"})"##,
        )?;
        let before = b.doc.elements();
        eval(
            &mut b,
            r#"command({"op":"erase","points":[{"x":60,"y":0},{"x":60,"y":250}],"width":16})"#,
        )?;
        let after = b.doc.elements();
        assert_eq!(before.len(), after.len());
        for (i, y) in [(0, 40.), (1, 140.)] {
            let e = &after[i];
            assert_eq!(e.id, before[i].id);
            assert!(e.contains_shape_at(Point::new(30., y)));
            assert!(!e.contains_shape_at(Point::new(60., y)));
            assert!(e.contains_shape_at(Point::new(90., y)));
            assert_eq!(e.contours().len(), 2);
        }
        assert_eq!(after[2], before[2]);
        let restored =
            BoardDoc::from_snapshot(&b.doc.snapshot().map_err(api::error)?).map_err(api::error)?;
        assert_eq!(restored.elements(), after);
        let mut copy = BoardApi::empty();
        eval(&mut copy, &trace(&b))?;
        assert_eq!(copy.doc.elements(), after);
        eval(&mut copy, "move(2, 20, 35)")?;
        let mut replay = BoardApi::empty();
        eval(&mut replay, &trace(&copy))?;
        assert_eq!(replay.doc.elements(), copy.doc.elements());
        eval(&mut b, "undo()")?;
        assert_eq!(before, b.doc.elements());
        eval(&mut b, "redo()")?;
        assert_eq!(after, b.doc.elements());
        Ok(())
    }

    #[test]
    fn bezier_edits_preserve_identity_history_and_executable_geometry() -> Result<(), String> {
        let mut b = BoardApi::empty();
        eval(
            &mut b,
            r##"bezier(10,110,10,10,110,10,110,110,"#4466ff",6)"##,
        )?;
        let id = ElementId::from_raw(1);
        let before = b.element(id)?;
        let pointer = |events| C::Pointer {
            events,
            screen: false,
            shift: false,
            free: false,
            centered: false,
        };
        b.execute(pointer(vec![
            Press {
                at: Point::new(13., 12.),
            },
            Move {
                at: Point::new(33., 40.),
            },
        ]))?;
        assert_eq!(b.element(id)?, before);
        b.execute(pointer(vec![Release {
            at: Point::new(58., -30.),
        }]))?;
        let edited = b.element(id)?;
        assert_eq!(edited.points[1], Point::new(55., -32.));
        assert_eq!(edited.bounds.min, Point::new(10., -32.));
        assert_eq!(b.chrome.workspace.lines().len(), 1);
        let mut copy = BoardApi::empty();
        eval(&mut copy, &trace(&b))?;
        assert_eq!(copy.element(id)?, edited);
        let restored =
            BoardDoc::from_snapshot(&b.doc.snapshot().map_err(api::error)?).map_err(api::error)?;
        assert_eq!(restored.elements(), b.doc.elements());
        eval(&mut b, "undo()")?;
        assert_eq!(b.element(id)?, before);
        eval(&mut b, "redo()")?;
        assert_eq!(b.element(id)?, edited);
        b.chrome.workspace = Default::default();
        for x in [125., 140.] {
            let mut points = edited.bezier_points().ok_or("Missing cubic")?;
            points[2].x = x;
            send(&mut b, json!({"op":"set_bezier","id":1,"points":points}))?;
        }
        assert_eq!(b.chrome.workspace.lines().len(), 1);
        eval(&mut copy, &trace(&b))?;
        assert_eq!(copy.element(id)?, b.element(id)?);
        Ok(())
    }

    #[test]
    fn curves_retain_control_points_and_smoothing_is_reversible() -> Result<(), String> {
        let mut b = BoardApi::empty();
        eval(
            &mut b,
            r##"bezier(10,110,10,10,110,10,110,110,"#4466ff",6)"##,
        )?;
        let id = ElementId::from_raw(1);
        let e = b.element(id)?;
        assert_eq!(e.points.len(), 4);
        assert_eq!(e.path()[32], Point::new(60., 35.));
        assert!(gesture::topmost_at_zoom(&[e], Point::new(60., 35.), 1.).is_some());
        eval(
            &mut b,
            r#"command({"op":"create","kind":"Stroke","points":[{"x":10,"y":0},{"x":20,"y":25},{"x":45,"y":50}],"bounds":{"min":{"x":10,"y":0},"max":{"x":45,"y":50}}})"#,
        )?;
        let id = ElementId::from_raw(2);
        let original = b.element(id)?;
        eval(&mut b, "smooth(2)")?;
        let smooth = b.element(id)?;
        assert_eq!(original.points, smooth.points);
        assert!(smooth.path().len() > smooth.points.len());
        let json = b.doc.json_dump().map_err(api::error)?;
        assert_eq!(
            BoardDoc::from_json(json.as_bytes())
                .map_err(api::error)?
                .elements(),
            b.doc.elements()
        );
        eval(&mut b, "unsmooth(2)")?;
        assert_eq!(original, b.element(id)?);
        Ok(())
    }

    #[test]
    fn path_effects_keep_alpha_and_owner_order() -> Result<(), String> {
        let mut b = BoardApi::empty();
        eval(
            &mut b,
            r##"let p = line(0,20,180,20,"#3355ff",5)
let q = rect(40,8,90,25,"#11ff66")
effect(p,"fire")
effect(q,"glow")"##,
        )?;
        let es = b.doc.elements();
        let mut cache = e6_editor::animation::FillCache::default();
        let layers = cache.layers(&es, 500, 192)?;
        assert_eq!(
            layers.iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![es[0].id, es[1].id, es[1].id]
        );
        let fire = layers[0].image.as_ref().ok_or("Missing fire")?;
        assert_eq!(fire.rgba[3], 0);
        let alpha = fire
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect::<Vec<_>>();
        assert!(alpha.iter().any(|a| *a > 0 && *a < 240));
        assert!(alpha.iter().any(|a| *a > 240));
        assert_ne!(
            fire.rgba,
            cache
                .image(&es[0], 1100, 192)?
                .ok_or("Missing later image")?
                .rgba
        );
        let mut faded = es[0].clone();
        faded.stroke_color = 0x803355ff;
        let faded = cache
            .image(&faded, 500, 192)?
            .ok_or("Missing translucent fire")?;
        for (p, a) in faded.rgba.as_chunks::<4>().0.iter().zip(alpha) {
            assert_eq!(p[3], ((u16::from(a) * 128 + 127) / 255) as u8);
        }
        let mut reverse = es.clone();
        reverse.reverse();
        assert_eq!(
            cache.layers(&reverse, 500, 192)?.last().map(|e| e.id),
            Some(es[0].id)
        );
        for preset in e6_editor::animation::ink::PRESETS {
            eval(&mut b, &format!(r#"effect(p,"{}")"#, preset.id))?;
        }
        let bytes = b.doc.snapshot().map_err(api::error)?;
        assert_eq!(
            b.doc.elements(),
            BoardDoc::from_snapshot(&bytes)
                .map_err(api::error)?
                .elements()
        );
        let json = b.doc.json_dump().map_err(api::error)?;
        assert_eq!(
            b.doc.elements(),
            BoardDoc::from_json(json.as_bytes())
                .map_err(api::error)?
                .elements()
        );
        eval(&mut b, "p.move(4,8)")?;
        Ok(())
    }

    fn eval(b: &mut BoardApi, s: &str) -> Result<Value, String> {
        b.process_macro(Action::Eval { source: s.into() })
    }

    #[test]
    fn history_uses_live_undo_and_redo_across_submissions() -> Result<(), String> {
        let mut b = BoardApi::empty();
        eval(&mut b, "let a = rect(20, 10, 70, 50)\na.move(45, 70)")?;
        b.execute(C::Toolbar { command: H::Undo })?;
        let undo = b
            .chrome
            .workspace
            .lines()
            .next_back()
            .ok_or("Missing undo action")?
            .to_owned();
        assert_eq!(undo, "undo()");
        assert_eq!(eval(&mut b, "a.x")?["value"], 20.);
        eval(&mut b, &undo)?;
        assert!(b.doc.elements().is_empty());
        assert_eq!(
            eval(&mut b, "redo(); print(a.x); redo(); print(a.x)")?["output"],
            json!(["20.0", "65.0"])
        );
        assert!(
            b.chrome
                .workspace
                .lines()
                .next_back()
                .is_some_and(|s| s == "redo()")
        );
        let lines = b.chrome.workspace.lines().collect::<Vec<_>>().join("\n");
        let mut other = BoardApi::empty();
        eval(&mut other, &lines)?;
        assert_eq!(other.doc.elements(), b.doc.elements());
        assert!(
            b.process_macro(Action::Run {
                source: "undo()".into()
            })
            .is_err()
        );
        assert!(eval(&mut b, "undo(); let invalid = ").is_err());
        assert_eq!(other.doc.elements(), b.doc.elements());
        Ok(())
    }

    #[test]
    fn repl_can_operate_workspace_without_transferring_its_variables() -> Result<(), String> {
        let mut b = BoardApi::empty();
        let reply = eval(
            &mut b,
            r#"let a = 41
rename("Code room")
panel("Layers")
workspace({"canvas":"new"})
workspace({"canvas":{"pin":2}})
workspace({"window":{"name":"code","state":"maximize"}})
workspace({"repl":"new"})
print(workspace().canvas.active)
print(read().title)"#,
        )?;
        assert_eq!(reply["output"], json!(["2", "Code room"]));
        assert!(b.chrome.workspace.window.maximized);
        assert_eq!(b.chrome.macros.console.tabs.active(), 2);
        assert_eq!(eval(&mut b, "board().title")?["value"], "Code room");
        assert_eq!(
            eval(&mut b, "workspace().canvas.tabs.at(0).id")?["value"],
            2
        );
        assert_eq!(b.chrome.panel, None);
        assert!(eval(&mut b, "print(a)").is_err());
        eval(
            &mut b,
            r#"let a = 9
workspace({"repl":{"select":1}})"#,
        )?;
        assert_eq!(eval(&mut b, "a")?["value"], 41);
        assert!(eval(&mut b, r#"workspace({"canvas":{"close":2}})"#).is_err());
        assert!(eval(&mut b, r#"workspace({"repl":{"select":87}})"#).is_err());
        eval(
            &mut b,
            r#"workspace({"canvas":{"pin":2}})
workspace({"canvas":{"close":2}})
workspace({"window":{"name":"code","state":"close"}})"#,
        )?;
        assert_eq!(b.chrome.tabs.active(), 1);
        assert!(!b.chrome.workspace.open);
        Ok(())
    }
}
