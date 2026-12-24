//! Match source keys within a managed frame, never across projects. Keeping
//! the document handles stable preserves scripts and external connections.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use e6_scene::project::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[cfg(target_arch = "wasm32")]
fn compile(source: &Source) -> Result<Drawing, String> {
    let out = api::generateProject(&serde_json::to_string(source).map_err(|e| e.to_string())?)
        .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")))?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}
#[cfg(not(target_arch = "wasm32"))]
use e6_diagrams::compile;

fn offset(p: Point, x: f32, y: f32) -> Point {
    Point::new(p.x + x, p.y + y)
}
fn shift(b: Aabb, x: f32, y: f32) -> Aabb {
    Aabb {
        min: offset(b.min, x, y),
        max: offset(b.max, x, y),
    }
}

fn part(e: &Element) -> Option<&str> {
    e.provenance.as_deref()?.strip_prefix("part:")
}
fn original(e: &Element, origin: Point) -> Original {
    Original {
        bounds: shift(e.bounds, -origin.x, -origin.y),
        points: e
            .path()
            .iter()
            .map(|p| offset(*p, -origin.x, -origin.y))
            .collect(),
        label: e.text.clone(),
        color: e.color,
    }
}

fn project_elements(d: Drawing, spec: Spec) -> Result<Vec<Element>, String> {
    let mut nodes = BTreeMap::new();
    let mut elements = vec![];
    let mut size = Size::new(340., 210.);
    let mut originals = BTreeMap::new();
    for n in d.nodes {
        api::check_bounds(n.bounds)?;
        size.width = size.width.max(n.bounds.max.x + 36.);
        size.height = size.height.max(n.bounds.max.y + 38.);
        let image = n
            .image
            .map(|data| {
                let png = STANDARD.decode(data).map_err(|e| e.to_string())?;
                e6_doc::decode_image(&png).map_err(api::error)
            })
            .transpose()?;
        let kind = if image.is_some() {
            ElementKind::Image
        } else if n.sticky {
            ElementKind::Sticky
        } else {
            n.form.kind()
        };
        let mut e = Element::new(
            ElementId::from_raw(elements.len() as u64 + 2),
            kind,
            n.bounds,
            n.color,
        )
        .with_text(n.label, 17.);
        e.image = image;
        e.diagram.form = n.form;
        if !n.sticky && kind != ElementKind::Image {
            e.stroke_width = 1.5;
            e.stroke_color = 0xff606797;
        }
        e.provenance = Some(format!("part:{}", n.id));
        originals.insert(n.id.clone(), original(&e, Point::ZERO));
        nodes.insert(n.id, elements.len());
        elements.push(e);
    }
    for link in d.edges {
        let a = &elements[*nodes
            .get(&link.from)
            .ok_or_else(|| format!("Unknown endpoint {}", link.from))?];
        let b = &elements[*nodes
            .get(&link.to)
            .ok_or_else(|| format!("Unknown endpoint {}", link.to))?];
        let ac = a.bounds.center();
        let bc = b.bounds.center();
        let side = if (bc.x - ac.x).abs() > (bc.y - ac.y).abs() {
            if ac.x <= bc.x { Side::East } else { Side::West }
        } else if ac.y <= bc.y {
            Side::South
        } else {
            Side::North
        };
        let end = if a.id == b.id {
            Side::East
        } else {
            side.opposite()
        };
        let p = a.port(side);
        let q = b.port(end);
        let ink = if link.critical {
            0xffcb472a
        } else {
            0xff4c5582
        };
        let mut e = Element::new(
            ElementId::from_raw(elements.len() as u64 + 2),
            ElementKind::Connector,
            Aabb::from_two_points(p, q),
            ink,
        )
        .outlined(ink, if link.critical { 3.5 } else { 2. })
        .with_text(link.label, 16.);
        e.points = vec![p, q];
        e.diagram.anchors = [
            Some(Anchor { id: a.id, side }),
            Some(Anchor {
                id: b.id,
                side: end,
            }),
        ];
        e.diagram.bend = link
            .bend
            .or_else(|| (a.id == b.id).then_some(Point::new(80., 70.)));
        if link.dashed {
            e.diagram.pattern = e6_scene::Pattern::Dashed;
        }
        e.provenance = Some(format!("part:{}", link.id));
        originals.insert(link.id, original(&e, Point::ZERO));
        elements.push(e);
    }
    let mut frame = Element::new(
        ElementId::from_raw(1),
        ElementKind::Frame,
        Aabb::from_min_size(Point::ZERO, size),
        0xfff8f9ff,
    )
    .outlined(0xff939ace, 1.5)
    .with_text(spec.name.clone(), 21.);
    frame.project = Some(std::sync::Arc::new(Project {
        spec,
        original: originals,
        family: d.family,
        schedule: d.schedule,
    }));
    elements.insert(0, frame);
    Ok(elements)
}

impl BoardApi {
    fn parts(&self, id: ElementId) -> Result<BTreeMap<String, Element>, String> {
        let tag = format!("el_{}", id.raw());
        self.doc.with_elements(|es| {
            let mut out = BTreeMap::new();
            for e in es.iter().filter(|e| e.frame.as_ref() == Some(&tag)) {
                if let Some(key) = part(e)
                    && out.insert(key.into(), e.clone()).is_some()
                {
                    return Err(format!("Duplicate project part '{key}'"));
                }
            }
            Ok(out)
        })
    }

    pub(super) fn project_state(&self, id: ElementId) -> Result<Value, String> {
        let frame = self.element(id)?;
        let p = self.doc.project(id).ok_or("Select a project frame")?;
        let current=self.parts(id)?.into_iter().map(|(key,e)|{
            (key,json!({"id":e.id,"geometry":original(&e,frame.bounds.min),"bend":e.diagram.bend}))
        }).collect::<BTreeMap<_,_>>();
        Ok(
            json!({"id":id,"origin":frame.bounds.min,"spec":p.spec,"family":p.family,"schedule":p.schedule,"original":p.original,"current":current}),
        )
    }

    pub(super) fn update_project(
        &mut self,
        id: Option<ElementId>,
        spec: Spec,
        reset: bool,
    ) -> Result<Value, String> {
        if self.present.is_some() {
            return Err("Exit playback before editing a project".into());
        }
        if spec.name.trim().is_empty() {
            return Err("Enter a project name".into());
        }
        let drawing = compile(&spec.content)?;
        let mut elements = project_elements(drawing, spec)?;
        let size = elements[0].bounds.size();
        let Some(id) = id else {
            self.keep_demo_copy()?;
            let created = self.insert_layout(elements, size, None, self.chrome.scheme, false)?;
            return self.project_state(*created.first().ok_or("Missing project frame")?);
        };
        let frame = self.editable(id)?;
        let old = frame.project.as_deref().ok_or("Select a project frame")?;
        let origin = frame.bounds.min;
        let mut previous = self.parts(id)?;
        if previous
            .values()
            .any(|e| e.locked || e.hidden || e.is_compound())
        {
            return Err("Show and unlock all project parts and separate compound shapes before regenerating".into());
        }
        let root = elements.remove(0);
        let project = root.project.as_deref().ok_or("Missing source")?;
        let mut bounds = Aabb::from_min_size(origin, size);
        for e in &mut elements {
            let key = part(e).ok_or("Missing project key")?.to_owned();
            e.bounds = shift(e.bounds, origin.x, origin.y);
            for p in &mut e.points {
                *p = offset(*p, origin.x, origin.y);
            }
            if !reset
                && let (Some(prior), Some(base)) = (previous.get(&key), old.original.get(&key))
            {
                if !e.is_line() && !matches!(project.spec.content, Source::Agile { .. }) {
                    let local = shift(prior.bounds, -origin.x, -origin.y);
                    let delta = |p: Point, q: Point, r: Point| offset(p, q.x - r.x, q.y - r.y);
                    e.bounds = Aabb {
                        min: delta(e.bounds.min, local.min, base.bounds.min),
                        max: delta(e.bounds.max, local.max, base.bounds.max),
                    };
                } else if prior.diagram.bend.is_some() {
                    e.diagram.bend = prior.diagram.bend;
                }
                if e.text == base.label {
                    e.text.clone_from(&prior.text);
                }
                if prior.color != base.color && !key.starts_with("lane:") {
                    e.color = prior.color;
                }
            }
            if !e.is_line() {
                api::check_bounds(e.bounds)?;
            }
            bounds.max.x = bounds.max.x.max(e.bounds.max.x + 20.);
            bounds.max.y = bounds.max.y.max(e.bounds.max.y + 20.);
        }
        self.keep_demo_copy()?;
        self.doc.set_geometry(id, bounds).map_err(api::error)?;
        self.doc.set_text(id, &root.text).map_err(api::error)?;
        let mut remap = BTreeMap::new();
        for mut e in elements {
            let key = part(&e).ok_or("Missing project key")?.to_owned();
            for anchor in e.diagram.anchors.iter_mut().flatten() {
                anchor.id = *remap.get(&anchor.id).ok_or("Missing project connection")?;
            }
            let prior = previous.remove(&key);
            let actual = if let Some(before) = &prior
                && before.kind == e.kind
                && e.image.is_none()
            {
                let handle = before.id;
                let mut style = before.diagram;
                if e.is_line() {
                    style.anchors = e.diagram.anchors;
                    style.bend = e.diagram.bend;
                    style.pattern = e.diagram.pattern;
                    self.doc
                        .set_line(handle, [e.points[0], e.points[1]], style)
                        .map_err(api::error)?;
                    self.doc
                        .set_outline(handle, e.stroke_color, e.stroke_width)
                        .map_err(api::error)?;
                } else {
                    style.form = e.diagram.form;
                    self.doc.set_diagram(handle, style).map_err(api::error)?;
                    self.doc
                        .set_geometry(handle, e.bounds)
                        .map_err(api::error)?;
                }
                self.doc.set_text(handle, &e.text).map_err(api::error)?;
                self.doc.set_color(handle, e.color).map_err(api::error)?;
                handle
            } else {
                if let Some(before) = prior {
                    self.doc.remove_element(before.id).map_err(api::error)?;
                }
                let handle = self
                    .doc
                    .insert_element(&ElementSpec::of(&e))
                    .map_err(api::error)?;
                self.doc.attach_copy(handle, id).map_err(api::error)?;
                handle
            };
            remap.insert(e.id, actual);
        }
        for stale in previous.values() {
            self.doc.remove_element(stale.id).map_err(api::error)?;
        }
        self.doc
            .set_project(id, project.clone())
            .map_err(api::error)?;
        self.doc.commit();
        self.dirty = true;
        self.selection.set([id]);
        self.project_state(id)
    }

    pub(super) fn delete_project(&mut self, id: ElementId) -> Result<(), String> {
        if self.editable(id)?.project.is_none() {
            return Err("Select a project frame".into());
        }
        let parts = self.parts(id)?;
        if parts.values().any(|e| e.locked || e.hidden) {
            return Err("Show and unlock all parts first".into());
        }
        for e in parts.values() {
            self.doc.remove_element(e.id).map_err(api::error)?;
        }
        self.doc.remove_element(id).map_err(api::error)?;
        self.selection.clear();
        self.doc.commit();
        self.dirty = true;
        Ok(())
    }

    pub(super) fn move_project_parts(
        &self,
        edits: &[(ElementId, e6_doc::GeometryEdit)],
    ) -> Result<(), String> {
        use e6_doc::GeometryEdit::Translate;
        if let [(id, Translate { dx, dy })] = edits {
            let e = self.element(*id)?;
            if e.is_line() && part(&e).is_some() {
                let mut diagram = e.diagram;
                let bend = offset(diagram.bend.unwrap_or(Point::ZERO), *dx, *dy);
                api::check_point(bend)?;
                diagram.bend = Some(bend);
                return self.doc.set_diagram(*id, diagram).map_err(api::error);
            }
            if e.project.is_some() {
                let mut all = edits.to_vec();
                for child in self.doc.frame_members(*id) {
                    self.editable(child)?;
                    all.push((child, Translate { dx: *dx, dy: *dy }));
                }
                return self.doc.edit_geometry(&all).map_err(api::error);
            }
        }
        self.doc.edit_geometry(edits).map_err(api::error)
    }
}

impl BoardApi {
    pub(super) fn export_bpmn(&self, id: ElementId) -> Result<String, String> {
        let frame = self.element(id)?;
        let p = frame.project.as_deref().ok_or("Select a project frame")?;
        let Source::Bpmn { source } = &p.spec.content else {
            return Err("Select a BPMN project".into());
        };
        let parts = self
            .parts(id)?
            .into_iter()
            .map(|(key, e)| (key, original(&e, frame.bounds.min)))
            .collect::<BTreeMap<_, _>>();
        #[cfg(not(target_arch = "wasm32"))]
        return e6_diagrams::bpmn_xml(source, &parts);
        #[cfg(target_arch = "wasm32")]
        api::bpmnXml(
            source,
            &serde_json::to_string(&parts).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")))
    }

    pub(super) fn project_action(&mut self, ctx: &egui::Context) {
        use e6_ui::projects::Request;
        let Some(editor) = &mut self.chrome.project else {
            return;
        };
        if matches!(editor.request, Some(Request::Cancel)) {
            self.chrome.project = None;
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if !matches!(editor.request, Some(Request::Delete)) {
            match api::diagramStatus().as_str() {
                "ready" => {}
                "loading" => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                message => {
                    editor.error = Some(message.to_owned());
                    editor.request = None;
                    return;
                }
            }
        }
        let Some(action) = editor.request.take() else {
            return;
        };
        let command = match action {
            Request::Save => BoardCommand::Project {
                id: editor.id.map(Into::into),
                spec: editor.spec.clone(),
                reset: editor.reset,
            },
            Request::Delete => {
                if let Some(id) = editor.id {
                    BoardCommand::DeleteProject { id: id.into() }
                } else {
                    return;
                }
            }
            Request::CopyLayout => {
                if let Some(id) = editor.id {
                    match self.export_bpmn(id) {
                        Ok(text) => {
                            ctx.copy_text(text);
                            self.notify("Copied BPMN XML and layout");
                        }
                        Err(message) => {
                            if let Some(editor) = &mut self.chrome.project {
                                editor.error = Some(message);
                            }
                        }
                    }
                }
                return;
            }
            Request::Cancel => return,
        };
        match self.execute(command) {
            Ok(_) => self.chrome.project = None,
            Err(error) => {
                if let Some(editor) = &mut self.chrome.project {
                    editor.error = Some(error);
                }
            }
        }
        ctx.request_repaint();
    }
}
