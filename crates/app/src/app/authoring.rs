//! Routes from a running presentation to the editors that write to its board.
use super::*;
use e6_scene::appearance::Appearance;
use serde_json::{Value, json};

impl BoardApi {
    #[cfg(target_arch = "wasm32")]
    pub(super) fn board_loading(&self) -> bool {
        self.recovery == recovery::Gate::Loading
            || (self.room_first && (self.collab.is_none() || self.links.waiting_for_room))
    }

    pub(super) fn can_author(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        if self.board_loading()
            || self
                .collab
                .as_ref()
                .is_some_and(|session| session.read_only)
        {
            return false;
        }
        true
    }

    pub(super) fn authoring_state(&self) -> Value {
        #[cfg(target_arch = "wasm32")]
        let (temporary, copy) = (self.demo, self.local_copy.as_deref());
        #[cfg(not(target_arch = "wasm32"))]
        let (temporary, copy) = (false, None::<&str>);

        #[cfg(target_arch = "wasm32")]
        let (copy_saving, copy_save_error) = if copy.is_some() {
            let finishing = self.save_result.lock().is_ok_and(|result| result.is_some());
            (
                self.dirty || self.save_inflight.load(Ordering::SeqCst) || finishing,
                self.save_failure.as_deref(),
            )
        } else {
            (false, None)
        };
        #[cfg(not(target_arch = "wasm32"))]
        let (copy_saving, copy_save_error) = (false, None::<&str>);

        json!({
            "source_sections": self.chrome.source_view.as_ref().map(|view|view.slides.len()),
            "temporary_demo": temporary,
            "local_copy": copy,
            "copy_saving": copy_saving,
            "copy_save_error": copy_save_error,
            "can_edit": self.can_author(),
            "animation_editor": self.chrome.button_editor.as_ref().map(|(id, steps)| json!({
                "id": id, "source": self.chrome.animation_source(), "steps": steps
            })),
            "fill_editor": self.fill_editor.as_ref().map(|editor| editor.id),
            "fill_draft": self.fill_editor.as_ref().map(|editor| &editor.draft),
            "rehearsal_owner": self.rehearsal_owner(),
            "rehearsal_script": self.animation.as_ref().and_then(|a| a.source.as_deref())
        })
    }

    pub(super) fn edit_presentation(
        &mut self,
        id: Option<ElementId>,
        editor: PresentationEditor,
        draft: Option<&str>,
    ) -> Result<ElementId, String> {
        if !self.can_author() {
            return Err("Read-only board".into());
        }
        let id = id
            .or_else(|| {
                self.present
                    .and_then(|i| self.presentation_frames().get(i).map(|f| f.id))
            })
            .or_else(|| {
                (self.selection.len() == 1)
                    .then(|| self.selection.iter().next())
                    .flatten()
            })
            .ok_or("Open a slide or select an object to edit it")?;
        let source = if editor == PresentationEditor::Slide {
            let frame = self.element(id)?;
            if frame.hidden {
                return Err("Choose a visible slide or object".into());
            }
            frame
        } else {
            self.editable(id)?
        };
        match editor {
            PresentationEditor::Slide => {}
            PresentationEditor::Fill if !Appearance::can_paint(&source) => {
                return Err("Choose a visible shape to edit its fill".into());
            }
            PresentationEditor::Code | PresentationEditor::Motion
                if source.kind != ElementKind::Frame && !source.is_node() =>
            {
                return Err("Choose a slide, shape or label".into());
            }
            _ => {}
        }

        let elements = self.doc.elements();
        if matches!(
            editor,
            PresentationEditor::Code | PresentationEditor::Motion
        ) && !elements
            .iter()
            .any(|e| e.kind == ElementKind::Frame && !e.hidden)
        {
            return Err("Add a visible slide before editing animation".into());
        }

        self.keep_demo_copy()?;
        self.exit_present();
        self.end_editing();
        if source.kind == ElementKind::Frame {
            let previous = self.chrome.tabs.active();
            self.chrome.open_scene(id);
            self.sync_tabs();
            if previous != self.chrome.tabs.active() && self.chrome.button_editor.is_some() {
                if draft.is_some() {
                    return Err(
                        "Save or cancel the existing scene draft before loading new code".into(),
                    );
                }
                return Ok(id);
            }
        }
        self.chrome.close_motion();
        self.chrome.panel = None;
        self.selection.set([id]);
        self.deck_fit(source.bounds);
        match editor {
            PresentationEditor::Slide => {}
            PresentationEditor::Fill => self.open_fill(id)?,
            PresentationEditor::Code | PresentationEditor::Motion => {
                let code =
                    (editor == PresentationEditor::Code).then(|| draft.unwrap_or(&source.script));
                if !self.chrome.open_motion(
                    &source,
                    &elements,
                    code,
                    editor == PresentationEditor::Motion,
                ) {
                    return Err("Could not open the animation editor for this slide".into());
                }
            }
        }
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_editor::catalog::{Preset, Scheme};
    use e6_scene::appearance::{Blend, ShaderLayer};

    #[test]
    fn presentation_authoring_rehearses_and_saves_code_and_shape_fill() -> Result<(), String> {
        let mut board = BoardApi::empty();
        board.last_viewport = Size::new(900., 650.);
        board.chrome.reduced_motion = true;
        let frames = board.insert_template(Preset::ShaderLab, Scheme::Iris, true)?;
        let slide = frames[0];
        let saved = board.element(slide)?.script;
        let changed = saved.replace("words=Silk", "words=Silk variation");
        assert_ne!(saved, changed);
        board.execute(BoardCommand::Toolbar {
            command: HudCommand::ShowSlideCode,
        })?;
        board.execute(BoardCommand::RehearseScript {
            source: changed.clone(),
        })?;
        assert_eq!(board.element(slide)?.script, saved);
        let stage_source = board.animation.as_ref().and_then(|a| a.source.as_deref());
        assert_eq!(stage_source, Some(changed.as_str()));
        let code = board
            .animation
            .as_ref()
            .and_then(|a| a.code.as_ref())
            .ok_or("Missing playback editor")?;
        assert_eq!(code.draft, changed);

        let editing = board.execute(BoardCommand::EditPresentation {
            id: None,
            editor: PresentationEditor::Code,
        })?;
        assert!(board.present.is_none());
        assert_eq!(editing["authoring"]["animation_editor"]["source"], saved);
        board.execute(BoardCommand::SetScript {
            id: slide.into(),
            source: changed.clone(),
        })?;
        assert_eq!(board.element(slide)?.script, changed);

        let shape = board
            .doc
            .with_elements(|es| {
                es.iter()
                    .find(|e| {
                        e.frame.as_deref() == Some(&format!("el_{}", slide.raw()))
                            && Appearance::accepts(e)
                            && e.text.is_empty()
                    })
                    .map(|e| e.id)
            })
            .ok_or("Missing slide shape")?;
        let appearance = Appearance {
            layers: vec![ShaderLayer {
                name: "Test fill".into(),
                source: "return vec3(1, 0, 0);".into(),
                blend: Blend::Replace,
                opacity: 1.,
                enabled: true,
                start_ms: 0,
                end_ms: 1000,
            }],
            ..Appearance::default()
        };
        board.execute(BoardCommand::Toolbar {
            command: HudCommand::Present,
        })?;
        board.open_fill(shape)?;
        board.execute(BoardCommand::RehearseAppearance {
            id: shape.into(),
            appearance: appearance.clone(),
        })?;
        let get = BoardCommand::GetAppearance { id: shape.into() };
        let read = board.execute(get.clone())?;
        assert!(read["appearance"].is_null());
        assert_eq!(read["rehearsal"]["layers"][0]["name"], "Test fill");
        let editor = board
            .fill_editor
            .as_ref()
            .ok_or("Missing playback fill editor")?;
        assert_eq!(editor.draft, appearance);

        board.execute(BoardCommand::EditPresentation {
            id: Some(shape.into()),
            editor: PresentationEditor::Fill,
        })?;
        board.execute(BoardCommand::SetAppearance {
            id: shape.into(),
            appearance,
        })?;
        let read = board.execute(get)?;
        assert_eq!(read["appearance"]["layers"][0]["name"], "Test fill");
        assert!(read["rehearsal"].is_null());

        board.execute(BoardCommand::SetScript {
            id: slide.into(),
            source: String::new(),
        })?;
        board.execute(BoardCommand::EditPresentation {
            id: Some(slide.into()),
            editor: PresentationEditor::Slide,
        })?;
        board.execute(BoardCommand::Toolbar {
            command: HudCommand::Present,
        })?;
        assert!(board.animation.as_ref().is_some_and(|a| a.source.is_none()));
        board.execute(BoardCommand::RehearseScript {
            source: format!(
                "frame {slide_id}\ncamera\nat ms=0 turn=30",
                slide_id = slide.raw()
            ),
        })?;
        assert!((board.angle.to_degrees() - 30.).abs() < 0.001);

        board.execute(BoardCommand::RehearseAppearance {
            id: shape.into(),
            appearance: Appearance::default(),
        })?;
        let shape = board.element(shape)?;
        assert!(board.stage_has_fill(&shape));
        board.open_fill(shape.id)?;
        let editor = board
            .fill_editor
            .as_ref()
            .ok_or("Missing rehearsed fill editor")?;
        assert!(editor.matches_saved(shape.appearance.as_deref()));
        assert!(editor.draft.is_empty());
        Ok(())
    }

    #[test]
    fn studio_draft_cannot_overwrite_a_newer_saved_action() -> Result<(), String> {
        let mut board = BoardApi::empty();
        let frames = board.insert_template(Preset::ShaderLab, Scheme::Iris, false)?;
        let slide = frames[0];
        let saved = board.element(slide)?.script;
        board.execute(BoardCommand::EditPresentation {
            id: Some(slide.into()),
            editor: PresentationEditor::Code,
        })?;
        board.run_hud_command(HudCommand::PreviewMoves);
        assert_eq!(board.rehearsal_owner(), Some(slide));
        board.exit_present();

        let newer = saved.replace("words=Silk", "words=Newer");
        board.execute(BoardCommand::SetScript {
            id: slide.into(),
            source: newer.clone(),
        })?;
        board.run_hud_command(HudCommand::SaveButton);
        assert!(
            board
                .command_error
                .as_deref()
                .is_some_and(|error| error.contains("saved action changed"))
        );
        assert_eq!(board.element(slide)?.script, newer);
        assert_eq!(board.chrome.animation_source(), Some(saved.as_str()));
        Ok(())
    }
}
