//! The board owns editable paint; the player owns temporary rehearsals.
use super::*;
use e6_scene::appearance::{Appearance, BooleanOp, Compound, Operand};

impl BoardApi {
    pub(super) fn save_appearance(
        &mut self,
        id: ElementId,
        mut appearance: Appearance,
    ) -> Result<(), String> {
        if self.present.is_some() {
            return Err("Open the shape on the board to save its fill".into());
        }
        let element = self.editable(id)?;
        if !Appearance::accepts(&element) {
            return Err("Choose a rectangle or ellipse to edit its fill".into());
        }
        e6_editor::animation::check_fill(&appearance)?;
        let bounds = appearance.fit_bounds(element.bounds, element.rotation);
        api::check_bounds(bounds)?;
        appearance.check()?;
        let appearance = if appearance.compound.is_none() && appearance.layers.is_empty() {
            None
        } else {
            Some(std::sync::Arc::new(appearance))
        };
        if appearance != element.appearance || bounds != element.bounds {
            let mut candidate = element.clone();
            candidate.bounds = bounds;
            candidate.appearance.clone_from(&appearance);
            self.fills.get_mut().image(&candidate, 0, 384)?;
            self.doc
                .set_appearance(id, appearance)
                .map_err(api::error)?;
            if bounds != element.bounds {
                self.doc.set_geometry(id, bounds).map_err(api::error)?;
            }
            self.doc.commit();
            self.dirty = true;
        }
        Ok(())
    }

    pub(super) fn combine_shapes(&mut self, operation: BooleanOp) -> Result<(), String> {
        if self.present.is_some() {
            return Err("Combine shapes on the board".into());
        }
        let elements = self.doc.elements();
        let selected = elements
            .iter()
            .filter(|e| self.selection.contains(e.id))
            .collect::<Vec<_>>();
        let [a, b] = selected.as_slice() else {
            return Err("Select two shapes to combine".into());
        };
        let eligible = |e: &Element| {
            Appearance::accepts(e)
                && !e.locked
                && !e.hidden
                && e.text.is_empty()
                && e.button.is_empty()
                && e.script.is_empty()
                && e.group.is_none()
        };
        if !eligible(a) || !eligible(b) || a.frame != b.frame {
            return Err(
                "Choose two visible, unlabelled, unlocked shapes outside groups in one frame"
                    .into(),
            );
        }
        let on_operand = |id| id == a.id || id == b.id;
        let names = [a.reference(), b.reference()];
        for element in &elements {
            let mut in_script = false;
            e6_editor::animation::rewrite_refs(&element.script, |reference, _| {
                in_script |= names.iter().any(|name| reference == name)
                    || reference
                        .parse::<u64>()
                        .is_ok_and(|n| on_operand(ElementId::from_raw(n)));
                None
            });
            if in_script
                || element
                    .diagram
                    .anchors
                    .iter()
                    .flatten()
                    .any(|anchor| on_operand(anchor.id))
                || element.diagram.counter_for.is_some_and(on_operand)
            {
                return Err(
                    "Remove connections, counters and animation references to the operands first"
                        .into(),
                );
            }
        }
        let points = a
            .rotated_corners()
            .into_iter()
            .chain(b.rotated_corners())
            .collect::<Vec<_>>();
        let bounds = Aabb::from_points(&points).ok_or("Missing operand geometry")?;
        api::check_bounds(bounds)?;
        let appearance = Appearance {
            compound: Some(Box::new(Compound {
                operation,
                operands: [a, b].map(|e| Operand::from_element(e, bounds, e.reference())),
            })),
            ..Default::default()
        };
        e6_editor::animation::check_fill(&appearance)?;
        let parent = a
            .frame
            .as_deref()
            .map(|frame| {
                let raw = frame
                    .strip_prefix("el_")
                    .ok_or("Invalid operand frame")?
                    .parse::<u64>()
                    .map_err(|error| error.to_string())?;
                Ok::<_, String>(ElementId::from_raw(raw))
            })
            .transpose()?;
        if let Some(frame) = parent
            && self.element(frame)?.kind != ElementKind::Frame
        {
            return Err("Missing parent frame for the compound shape".into());
        }
        let mut spec = ElementSpec::simple(ElementKind::Rect, bounds, 0);
        spec.appearance = Some(std::sync::Arc::new(appearance));
        let id = self.doc.insert_element(&spec).map_err(api::error)?;
        if let Some(frame) = parent {
            self.doc.attach_copy(id, frame).map_err(api::error)?;
        }
        self.doc.move_to_layer(id, b.id).map_err(api::error)?;
        self.doc.remove_element(a.id).map_err(api::error)?;
        self.doc.remove_element(b.id).map_err(api::error)?;
        self.doc.commit();
        self.dirty = true;
        self.selection.set([id]);
        Ok(())
    }

    pub(super) fn open_fill(&mut self, id: ElementId) -> Result<(), String> {
        let shape = if self.present.is_some() {
            self.element(id)?
        } else {
            self.editable(id)?
        };
        if !Appearance::accepts(&shape) || shape.hidden {
            return Err("Choose a visible shape to edit its fill".into());
        }
        self.end_editing();
        self.auto_play = None;
        if let Some(animation) = &mut self.animation {
            animation.pause();
            animation.code = None;
        }
        let appearance = self
            .preview_fills
            .get(&id)
            .or(shape.appearance.as_ref())
            .map(|value| value.as_ref().clone())
            .unwrap_or_default();
        self.fill_editor = Some(e6_ui::FillEditor::new(id, appearance));
        Ok(())
    }

    pub(super) fn draw_fill_editor(&mut self, ctx: &egui::Context, elements: &[Element]) -> bool {
        let Some(mut editor) = self.fill_editor.take() else {
            return false;
        };
        let Some(shape) = elements.iter().find(|e| e.id == editor.id && !e.hidden) else {
            self.fail("The shape is no longer available");
            return true;
        };
        let ms = self.animation.as_ref().map_or(0, |a| a.ms);
        let preview = self.present.is_some();
        let sampled = if preview {
            self.fill_at_playhead(elements, shape.clone()).map(Some)
        } else {
            Ok(None)
        };
        let preview_shape = match &sampled {
            Ok(Some(sampled)) => sampled,
            Ok(None) => shape,
            Err(message) => {
                editor.error = Some(message.clone());
                shape
            }
        };
        let action = editor.show(ctx, preview_shape, ms, preview);
        if action.apply {
            let draft = editor.draft.clone();
            let result = if preview {
                self.rehearse_fill(elements, shape, draft, ms)
            } else {
                self.execute(BoardCommand::SetAppearance {
                    id: editor.id.into(),
                    appearance: draft,
                })
                .map(|_| ())
            };
            if let Err(message) = result {
                editor.error = Some(message);
                self.fill_editor = Some(editor);
                return true;
            }
            if !preview {
                return true;
            }
            editor.error = None;
            ctx.request_repaint();
        }
        if !action.close {
            self.fill_editor = Some(editor);
        }
        true
    }

    pub(super) fn display_paint<'a>(
        &self,
        elements: &'a [Element],
    ) -> Result<std::borrow::Cow<'a, [Element]>, String> {
        let ms = self.animation.as_ref().map_or(0, |a| a.ms);
        self.fills.borrow_mut().layers(elements, ms, 384)
    }

    fn fill_at_playhead(&self, elements: &[Element], shape: Element) -> Result<Element, String> {
        let Some(a) = &self.animation else {
            return Ok(shape);
        };
        let id = shape.id;
        let mut stage = elements
            .iter()
            .filter(|e| e.id != id && a.bounds.contains(e.bounds.center()))
            .cloned()
            .collect::<Vec<_>>();
        stage.push(shape);
        self.sample_display(&mut stage)?;
        stage
            .pop()
            .ok_or_else(|| "The fill shape is missing from this slide".into())
    }

    fn rehearse_fill(
        &mut self,
        elements: &[Element],
        shape: &Element,
        draft: Appearance,
        ms: u32,
    ) -> Result<(), String> {
        e6_editor::animation::check_fill(&draft)?;
        let mut candidate = shape.clone();
        let mut fitted = draft.clone();
        candidate.bounds = fitted.fit_bounds(shape.bounds, shape.rotation);
        api::check_bounds(candidate.bounds)?;
        candidate.appearance = Some(std::sync::Arc::new(fitted));
        let candidate = self.fill_at_playhead(elements, candidate)?;
        self.fills.get_mut().image(&candidate, ms, 384)?;
        self.preview_fills
            .insert(shape.id, std::sync::Arc::new(draft));
        self.refresh_fill_clock()
    }

    pub(super) fn apply_preview_fills(
        drafts: &std::collections::BTreeMap<ElementId, std::sync::Arc<Appearance>>,
        elements: &mut [Element],
    ) {
        for element in elements {
            if let Some(draft) = drafts.get(&element.id) {
                let mut fitted = draft.as_ref().clone();
                element.bounds = fitted.fit_bounds(element.bounds, element.rotation);
                element.appearance = Some(std::sync::Arc::new(fitted));
            }
        }
    }
}
