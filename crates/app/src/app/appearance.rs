//! The board owns editable paint; the player owns temporary rehearsals.
use super::*;
use e6_editor::contours;
use e6_scene::appearance::{Appearance, BooleanOp, Compound, Coverage, Operand};

fn coverage(e: &Element) -> Result<Coverage, String> {
    if Appearance::accepts(e) {
        let plain = Appearance::default();
        return Ok(e
            .appearance
            .as_deref()
            .unwrap_or(&plain)
            .coverage(e.diagram.form, e.bounds.size()));
    }
    let normalized = |points: &[Point]| {
        Coverage::Polygon(
            points
                .iter()
                .map(|p| e6_scene::appearance::unit_point(e.bounds, *p))
                .collect(),
        )
    };
    match e.kind {
        ElementKind::Sticky => Ok(normalized(&e6_render::sticky::outline(e))),
        ElementKind::Sector => Ok(normalized(&e.points)),
        ElementKind::Comment => Ok(normalized(&e.diagram.form.polygon(e.bounds))),
        ElementKind::Stroke | ElementKind::Connector | ElementKind::Text => {
            Ok(contours::ink_coverage(
                e,
                e6_render::markers(e, &e.path()),
                e6_render::label_paths(e)?,
            ))
        }
        ElementKind::Image => Ok(Coverage::Stamp(e6_render::sample_operand(e, 128)?)),
        _ => Err("Expected vector artwork or an image".into()),
    }
}

fn flat_shape(base: &Element, bounds: Aabb, parts: contours::Components) -> ElementSpec {
    let mut spec = ElementSpec::simple(ElementKind::Rect, bounds, base.color);
    let mut paint = base.appearance.as_deref().cloned().unwrap_or_default();
    // Older layered merges use transparent paint on intermediate nodes.
    let mut child = paint.compound.take();
    while let Some(tree) = child {
        if spec.color != 0 {
            break;
        }
        let [first, _] = tree.operands;
        spec.color = first.color;
        child = first.appearance.compound;
    }
    if base.is_ink_path() {
        spec.color = base.stroke_color;
        if paint.halo.is_none() {
            paint.layers = std::mem::take(&mut paint.line_layers);
        }
    } else if base.kind == ElementKind::Text {
        spec.color = base.label_ink();
    } else {
        spec.stroke_color = base.stroke_color;
        spec.stroke_width = base.stroke_width;
    }
    spec.diagram.fill_style = base.diagram.fill_style;
    spec.diagram.pattern = base.diagram.pattern;
    spec.diagram.typography = base.diagram.typography;
    spec.diagram.label_color = base.diagram.label_color;
    spec.font_size = base.font_size;
    paint.contours = Some(parts);
    spec.appearance = Some(std::sync::Arc::new(paint));
    spec
}

/// Keep operand nesting logarithmic and preserve paint order. Subtraction
/// applies the union of every cutter to the bottom shape in one pass.
fn merge_tree(
    items: &[&Element],
    operation: BooleanOp,
    budget: usize,
) -> Result<(Aabb, Appearance), String> {
    let split = if operation == BooleanOp::Subtract {
        1
    } else {
        items.len() / 2
    };
    let (left, right) = items.split_at(split);
    let bounds = Aabb::from_points(
        &items
            .iter()
            .flat_map(|e| e.rotated_corners())
            .collect::<Vec<_>>(),
    )
    .ok_or("Missing operand geometry")?;
    api::check_bounds(bounds)?;
    let operand = |part: &[&Element]| -> Result<Operand, String> {
        let first = part.first().ok_or("Missing merge operand")?;
        if part.len() == 1 {
            let mut operand = Operand::from_element(first, bounds, first.reference());
            if !Appearance::accepts(first) {
                // Keep mixed selections within the document's paint budget.
                let mut edge = 128;
                let sample = loop {
                    let sample = e6_render::sample_operand(first, edge)?;
                    if sample.runs.len() <= budget {
                        break sample;
                    }
                    if edge <= 16 {
                        return Err("The selected artwork exceeds the merge paint budget".into());
                    }
                    edge /= 2;
                };
                operand.stamp = Some(sample);
                operand.outline = Default::default();
            }
            return Ok(operand);
        }
        let op = if operation == BooleanOp::Subtract {
            BooleanOp::Union
        } else {
            operation
        };
        let (region, paint) = merge_tree(part, op, budget)?;
        let mut subtree = Element::new(first.id, ElementKind::Rect, region, 0);
        subtree.appearance = Some(std::sync::Arc::new(paint));
        Ok(Operand::from_element(
            &subtree,
            bounds,
            format!("{} shapes", part.len()),
        ))
    };
    Ok((
        bounds,
        Appearance {
            compound: Some(Box::new(Compound {
                operation,
                operands: [operand(left)?, operand(right)?],
            })),
            ..Default::default()
        },
    ))
}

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
        if !Appearance::can_paint(&element) {
            return Err("Choose a shape or path to edit its paint".into());
        }
        e6_editor::animation::check_fill(&appearance)?;
        let bounds = appearance.fit_bounds(element.bounds, element.rotation);
        if !element.is_ink_path() {
            api::check_bounds(bounds)?;
        }
        appearance.check()?;
        let appearance = if appearance.is_empty() {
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
                .set_appearance(id, appearance, bounds)
                .map_err(api::error)?;
            self.doc.commit();
            self.dirty = true;
        }
        Ok(())
    }

    pub(super) fn erase_ink(&mut self, points: &[Point], width: f32) -> Result<(), String> {
        for p in points {
            api::check_point(*p)?;
        }
        let brush = contours::Brush::new(points, width)?;
        let mut changes = Vec::new();
        self.doc.with_elements(|es| -> Result<(), String> {
            for e in es {
                if e.locked || !e.visible_on_canvas() || !brush.near(e) || e.project.is_some() {
                    continue;
                }
                let line = matches!(e.kind, ElementKind::Stroke | ElementKind::Connector);
                let shape = Appearance::accepts(e);
                if line && (e.stroke_width <= 0. || e.diagram.anchors.iter().any(Option::is_some)) {
                    continue;
                }
                if !shape
                    && !line
                    && !matches!(
                        e.kind,
                        ElementKind::Sector | ElementKind::Sticky | ElementKind::Comment
                    )
                {
                    continue;
                }
                let outline = line
                    || (shape
                        && e.color >> 24 == 0
                        && e.stroke_width > 0.
                        && e.appearance
                            .as_ref()
                            .is_none_or(|a| a.layers.is_empty() && a.compound.is_none()));
                let ink = if line { None } else { Some(coverage(e)?) };
                let Some((bounds, parts)) = brush.cut(e, ink, outline) else {
                    continue;
                };
                let mut spec = flat_shape(e, bounds, parts);
                spec.rotation = e.rotation;
                spec.diagram = e.diagram;
                if shape {
                    spec.kind = e.kind;
                }
                if outline {
                    spec.color = e.stroke_color;
                    spec.stroke_width = 0.;
                    spec.diagram.stroke_curve = Default::default();
                    spec.diagram.fill_style = Default::default();
                    if let Some(paint) = spec.appearance.as_mut() {
                        let p = Arc::make_mut(paint);
                        if p.halo.is_none() {
                            p.layers = std::mem::take(&mut p.line_layers);
                        }
                    }
                }
                changes.push((e.id, spec));
            }
            Ok(())
        })?;
        if !changes.is_empty() {
            self.doc.apply_cutouts(&changes).map_err(api::error)?;
            // A later move must keep the original path before its eraser command.
            for (id, _) in &changes {
                self.chrome.workspace.finish_shape(*id);
            }
            self.doc.commit();
            self.dirty = true;
        }
        Ok(())
    }

    pub(super) fn combine_shapes(&mut self, command: HudCommand) -> Result<(), String> {
        let (operation, layered, split) = match command {
            HudCommand::MergeShapes(op) => (op, false, false),
            HudCommand::CombineShapes(op) => (op, true, false),
            HudCommand::SplitShapes => (BooleanOp::Union, false, true),
            _ => return Err("Invalid shape operation".into()),
        };
        if self.present.is_some() {
            return Err("Combine shapes on the board".into());
        }
        let elements = self.doc.elements();
        let mut shapes = elements
            .iter()
            .filter(|e| self.selection.contains(e.id))
            .cloned()
            .collect::<Vec<_>>();
        if split && (shapes.len() != 1 || self.selection.len() != 1) {
            return Err("Select one disconnected shape to split".into());
        }
        if (!split && shapes.len() < 2) || shapes.len() != self.selection.len() {
            return Err("Select two or more separate shapes or stickers to merge".into());
        }
        if layered
            && shapes.len()
                > if operation == BooleanOp::Subtract {
                    9
                } else {
                    16
                }
        {
            return Err("Merge up to 16 shapes or subtract up to eight cutters at once".into());
        }
        for e in &mut shapes {
            if e.group.is_some() {
                return Err("Ungroup first to merge separate shapes".into());
            }
            if e.kind == ElementKind::Frame
                || e.locked
                || e.hidden
                || !e.button.is_empty()
                || !e.script.is_empty()
                || e.diagram.counter_for.is_some()
            {
                return Err(
                    "Choose visible unlocked shapes without actions or counters inside one frame"
                        .into(),
                );
            }
            if matches!(e.kind, ElementKind::Connector | ElementKind::Stroke) {
                if e.stroke_width == 0. {
                    e.stroke_width = 2.;
                }
                let pad = e.stroke_width
                    * if e.kind == ElementKind::Connector {
                        5.
                    } else {
                        0.5
                    };
                // Preserve the pivot for reflected and rotated paths. The actual
                // outline is fitted after clipping and can extend outside this box.
                if layered {
                    let mut b = Aabb::from_points(&e.path()).ok_or("Empty path")?;
                    b.min = Point::new(b.min.x - pad, b.min.y - pad);
                    b.max = Point::new(b.max.x + pad, b.max.y + pad);
                    e.bounds = b;
                } else {
                    if e.bounds.size().width == 0. {
                        e.bounds.min.x -= pad;
                        e.bounds.max.x += pad;
                    }
                    if e.bounds.size().height == 0. {
                        e.bounds.min.y -= pad;
                        e.bounds.max.y += pad;
                    }
                }
            }
            api::check_bounds(e.bounds)?;
        }
        let selected = shapes.iter().collect::<Vec<_>>();
        let a = selected.first().ok_or("Missing first shape")?;
        let b = selected.last().ok_or("Missing last shape")?;
        if selected.iter().any(|e| e.frame != a.frame) {
            return Err("Merge shapes on the same board or slide".into());
        }
        let on_operand = |id| self.selection.contains(id);
        let names = selected.iter().map(|e| e.reference()).collect::<Vec<_>>();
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
        let mut specs = if layered {
            let samples = selected.iter().filter(|e| !Appearance::accepts(e)).count();
            let (bounds, appearance) = merge_tree(&selected, operation, 3400 / samples.max(1))?;
            let mut spec = ElementSpec::simple(ElementKind::Rect, bounds, 0);
            spec.appearance = Some(std::sync::Arc::new(appearance));
            vec![spec]
        } else if split {
            if !a.is_compound() {
                return Err("Select a shape with disconnected pieces".into());
            }
            let mut local = (*a).clone();
            local.rotation = 0.;
            local.diagram.flip_x = false;
            local.diagram.flip_y = false;
            let (bounds, parts) = contours::merge([(&local, coverage(a)?)], operation)?;
            if parts.len() < 2 {
                return Err("This shape has only one connected piece".into());
            }
            local.bounds = bounds;
            let mut specs = Vec::new();
            for mut part in parts {
                for point in part.iter_mut().flatten() {
                    *point = local.contour_point(*point);
                }
                let (region, component) = contours::fit(vec![part])?;
                let center = e6_scene::geom::rotate_about(
                    a.reflect_local(region.center()),
                    a.bounds.center(),
                    a.rotation,
                );
                let mut spec = flat_shape(a, region, component);
                spec.bounds = Aabb::from_min_size(
                    Point::new(
                        center.x - region.size().width * 0.5,
                        center.y - region.size().height * 0.5,
                    ),
                    region.size(),
                );
                spec.diagram = a.diagram;
                spec.diagram.pivot = None;
                spec.rotation = a.rotation;
                specs.push(spec);
            }
            specs
        } else {
            let items = shapes
                .iter()
                .map(|e| coverage(e).map(|c| (e, c)))
                .collect::<Result<Vec<_>, _>>()?;
            let (bounds, parts) = contours::merge(items, operation)?;
            vec![flat_shape(a, bounds, parts)]
        };
        specs.first_mut().ok_or("Missing shape")?.text = selected
            .iter()
            .filter(|e| {
                (Appearance::accepts(e)
                    || (!layered && matches!(e.kind, ElementKind::Sticky | ElementKind::Comment)))
                    && !e.text.is_empty()
            })
            .map(|e| e.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        for spec in &specs {
            api::check_bounds(spec.bounds)?;
            if let Some(appearance) = spec.appearance.as_deref() {
                e6_editor::animation::check_fill(appearance)?;
            }
            spec.check_encoding().map_err(api::error)?;
        }
        let mut ids = Vec::new();
        for spec in specs {
            let id = self.doc.insert_element(&spec).map_err(api::error)?;
            if let Some(frame) = parent {
                self.doc.attach_copy(id, frame).map_err(api::error)?;
            }
            self.doc.move_to_layer(id, b.id).map_err(api::error)?;
            ids.push(id);
        }
        for shape in selected {
            self.doc.remove_element(shape.id).map_err(api::error)?;
        }
        self.doc.commit();
        self.dirty = true;
        self.selection.set(ids);
        Ok(())
    }

    fn visible_fill_shape(&self, id: ElementId) -> Result<Element, String> {
        let mut display = self.doc.elements();
        self.filter_slide(&mut display)?;
        if !display.iter().any(|e| e.id == id && !e.hidden) {
            return Err("Choose a visible shape on the active slide".into());
        }
        let shape = self.element(id)?;
        if !Appearance::can_paint(&shape) {
            return Err("Choose a shape with a fill".into());
        }
        Ok(shape)
    }

    pub(super) fn open_fill(&mut self, id: ElementId) -> Result<(), String> {
        let shape = if self.present.is_some() {
            self.visible_fill_shape(id)?
        } else {
            self.editable(id)?
        };
        if !Appearance::can_paint(&shape) {
            return Err("Choose a visible shape to edit its fill".into());
        }
        if self.present.is_some() {
            self.inspect_view();
        } else {
            self.keep_demo_copy()?;
        }
        self.end_editing();
        if let Some(animation) = &mut self.animation {
            animation.code = None;
        }
        let saved = shape.appearance.as_deref().cloned().unwrap_or_default();
        let mut editor = e6_ui::FillEditor::new(id, saved, shape.stroke_width);
        if shape.is_ink_path() {
            editor.path_mode();
        }
        if let Some(rehearsal) = self.preview_fills.get(&id) {
            editor.draft.clone_from(rehearsal);
        }
        self.fill_editor = Some(editor);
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
        let preview = self.present.is_some();
        let action = editor.show(
            ctx,
            shape.bounds.size(),
            preview,
            self.can_author() && !shape.locked,
            |draft, time| self.preview_fill(elements, shape, draft, time),
        );
        if action.edit_on_board {
            let result = if editor.matches_saved(shape.appearance.as_deref()) {
                self.edit_presentation(Some(shape.id), PresentationEditor::Fill, None)
            } else {
                Err("This fill changed while you were editing. Reopen the shape to edit the current fill.".into())
            };
            match result {
                Ok(_) => {
                    if let Some(saved) = &mut self.fill_editor {
                        saved.draft = editor.draft;
                    }
                    ctx.request_repaint();
                }
                Err(message) => {
                    editor.error = Some(message);
                    self.fill_editor = Some(editor);
                }
            }
            return true;
        }
        if action.apply {
            let draft = editor.draft.clone();
            let result = if preview {
                self.rehearse_fill(elements, shape, draft)
            } else if !editor.matches_saved(shape.appearance.as_deref()) {
                Err("This fill changed while you were editing. Reopen the shape to edit the current fill.".into())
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

    pub(super) fn sample_viewport_layers<'a>(
        &self,
        elements: &'a [Element],
        size: Size,
    ) -> (Cow<'a, [Element]>, Vec<String>) {
        let ms = self.animation.as_ref().map_or(0, |a| a.ms);
        let view = self.camera.viewport_aabb(size);
        let ink_ms = if self.animation.is_none()
            && !self.chrome.reduced_motion
            && !self.chrome.system_reduced_motion
        {
            (self.effect_epoch.elapsed().as_millis() % 10000) as u32
        } else {
            ms
        };
        self.fills
            .borrow_mut()
            .display_with_ink_clock(elements, ms, ink_ms, 384, |element| {
                e6_render::bounds_intersect_view(element, view, self.shear)
            })
    }

    pub(super) fn display_paint<'a>(
        &self,
        elements: &'a [Element],
    ) -> Result<Cow<'a, [Element]>, String> {
        let (display, errors) = self.sample_viewport_layers(elements, self.last_viewport);
        if errors.is_empty() {
            Ok(display)
        } else {
            Err(errors.join("\n"))
        }
    }

    pub(super) fn rehearse_shape(
        &mut self,
        id: ElementId,
        draft: Appearance,
    ) -> Result<(), String> {
        if self.present.is_none() {
            return Err("Open a slide to run its fill shaders".into());
        }
        let shape = self.visible_fill_shape(id)?;
        self.rehearse_fill(&self.doc.elements(), &shape, draft)
    }

    pub(super) fn stage_has_fill(&self, element: &Element) -> bool {
        element.has_shape_fill() || self.preview_fills.contains_key(&element.id)
    }

    fn preview_fill(
        &self,
        elements: &[Element],
        shape: &Element,
        draft: &Appearance,
        time: u32,
    ) -> Result<(Element, u32), String> {
        draft.check()?;
        let candidate = Self::shape_with_fill(shape, draft)?;
        if self.present.is_none() {
            return Ok((candidate, time));
        }
        let time = self.fill_rehearsal_time(shape.id, draft)?;
        let frames = self.presentation_frames();
        let selected = self
            .present
            .and_then(|index| frames.get(index))
            .ok_or("The active slide is unavailable")?;
        let mut stage = elements.to_vec();
        let scope = self.slide_scope(&mut stage, &frames, selected);
        if self.portal(&frames).is_none()
            && let Some(scope) = scope
        {
            stage.retain(|e| {
                let shaped = if e.id == shape.id {
                    !draft.is_empty() || self.stage_has_fill(e)
                } else {
                    self.stage_has_fill(e)
                };
                scope.contains(e, shaped)
            });
        }
        Self::apply_preview_fills(
            &self.preview_fills,
            stage.iter_mut().filter(|element| element.id != shape.id),
        )?;
        let i = stage
            .iter()
            .position(|e| e.id == shape.id)
            .ok_or("The fill shape is missing from this slide")?;
        stage[i] = candidate;
        self.sample_display_at(&mut stage, time)?;
        Ok((stage.swap_remove(i), time))
    }

    fn shape_with_fill(shape: &Element, draft: &Appearance) -> Result<Element, String> {
        let mut element = shape.clone();
        let mut fitted = draft.clone();
        element.bounds = fitted.fit_bounds(shape.bounds, shape.rotation);
        if !element.is_ink_path() {
            api::check_bounds(element.bounds)?;
        }
        fitted.check()?;
        element.appearance = Some(std::sync::Arc::new(fitted));
        Ok(element)
    }

    fn rehearse_fill(
        &mut self,
        elements: &[Element],
        shape: &Element,
        draft: Appearance,
    ) -> Result<(), String> {
        e6_editor::animation::check_fill(&draft)?;
        let (candidate, time) = self.preview_fill(elements, shape, &draft, 0)?;
        self.fills.get_mut().image(&candidate, time, 384)?;
        let draft = std::sync::Arc::new(draft);
        self.preview_fills.insert(shape.id, draft.clone());
        self.refresh_fill_clock()?;
        if let Some(editor) = self
            .fill_editor
            .as_mut()
            .filter(|editor| editor.id == shape.id)
        {
            editor.draft.clone_from(draft.as_ref());
            editor.error = None;
        }
        Ok(())
    }

    pub(super) fn apply_preview_fills<'a>(
        drafts: &std::collections::BTreeMap<ElementId, std::sync::Arc<Appearance>>,
        elements: impl IntoIterator<Item = &'a mut Element>,
    ) -> Result<(), String> {
        for element in elements {
            if let Some(draft) = drafts.get(&element.id) {
                *element = Self::shape_with_fill(element, draft)
                    .map_err(|error| format!("{} fill rehearsal: {error}", element.reference()))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, sync::Arc};

    #[test]
    fn fill_rehearsal_uses_the_active_slide_scope() -> Result<(), String> {
        let mut app = BoardApi::empty();
        app.last_viewport = Size::new(800., 600.);
        app.chrome.reduced_motion = true;
        let place = |kind, x, width| {
            let bounds = Aabb::from_min_size(Point::new(x, 0.), Size::new(width, 100.));
            app.doc
                .insert_element(&ElementSpec::simple(kind, bounds, 0))
                .map_err(api::error)
        };
        let stage = place(ElementKind::Frame, 0., 200.)?;
        let target = place(ElementKind::Rect, 0., 50.)?;
        let overlap = place(ElementKind::Frame, 125., 200.)?;
        let offstage = place(ElementKind::Rect, 150., 25.)?;
        app.doc.attach_copy(offstage, overlap).map_err(api::error)?;
        let source = format!(
            "frame {}\nshader {} 0 1000\nreturn vec3(sqrt(-1.0), 0.0, 0.0);\nend",
            stage.raw(),
            offstage.raw()
        );
        app.start_animation(app.validate_script(None, &source)?, &source, Some(250))?;
        let elements = app.doc.elements();
        let mut live = elements.clone();
        app.filter_slide(&mut live)?;
        assert!(live.iter().all(|e| e.id != offstage));

        let (preview, ms) =
            app.preview_fill(&elements, &app.element(target)?, &Appearance::default(), 0)?;
        assert_eq!((preview.id, ms), (target, 250));
        Ok(())
    }

    #[test]
    fn paint_samples_the_visible_side_of_a_sheared_viewport() -> Result<(), String> {
        use e6_scene::appearance::{Blend, ShaderLayer};

        let mut app = BoardApi::empty();
        app.last_viewport = Size::new(100., 100.);
        app.camera = Camera {
            origin: Point::ZERO,
            zoom: 1.,
        };
        app.shear = 1.;
        let bounds = |y| Aabb::from_min_size(Point::new(-20., y), Size::new(10., 10.));
        let mut shape = Element::new(ElementId::from_raw(1), ElementKind::Rect, bounds(10.), 0);
        shape.appearance = Some(Arc::new(Appearance {
            layers: vec![ShaderLayer {
                name: "Invalid paint".into(),
                source: "return vec3(sqrt(-1.0), 0.0, 0.0);".into(),
                blend: Blend::Replace,
                opacity: 1.,
                enabled: true,
                start_ms: 0,
                end_ms: 1000,
            }],
            ..Default::default()
        }));

        app.display_paint(std::slice::from_ref(&shape))?;
        shape.bounds = bounds(80.);
        let result = app.display_paint(std::slice::from_ref(&shape));
        assert!(matches!(result, Err(error) if error.contains("Invalid paint")));
        Ok(())
    }

    #[test]
    fn rehearsal_revalidates_bounds_after_the_saved_shape_moves() -> Result<(), String> {
        let id = ElementId::from_raw(1);
        let bounds = Aabb::from_min_size(Point::ZERO, Size::new(50., 40.));
        let mut shape = Element::new(id, ElementKind::Rect, bounds, 0);
        let left = Operand::from_element(&shape, bounds, "Left".into());
        let mut right = Operand::from_element(&shape, bounds, "Right".into());
        right.transform.origin.x = 1.5;
        let draft = Appearance {
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Union,
                operands: [left, right],
            })),
            ..Default::default()
        };
        let drafts = BTreeMap::from([(id, Arc::new(draft))]);
        BoardApi::apply_preview_fills(&drafts, &mut [shape.clone()])?;

        shape.bounds = Aabb::from_min_size(Point::new(8.5e11, 0.), Size::new(1.0e11, 40.));
        api::check_bounds(shape.bounds)?;
        let mut stage = [shape.clone()];
        let result = BoardApi::apply_preview_fills(&drafts, &mut stage);
        assert!(matches!(result, Err(error) if error.contains("Invalid coordinates")));
        assert_eq!(stage, [shape]);
        Ok(())
    }
}
