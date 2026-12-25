//! Deck edits run through the same command boundary for the panel and remote hosts.
use super::*;
use e6_editor::{
    catalog::{inside, story_key},
    decks::{self, Action, Deck},
};
use serde_json::{Value, json};

pub(super) fn title(name: String) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 120 || n.chars().any(char::is_control) {
        return Err("Use a single line of 1–120 characters".into());
    }
    Ok(n.to_owned())
}

impl BoardApi {
    pub(super) fn add_sticky_counter(&mut self, id: ElementId) -> Result<(), String> {
        let lane = self.element(id)?;
        if lane.kind != ElementKind::Rect || lane.hidden || lane.locked {
            return Err("Select a visible, unlocked rectangle as the column header".into());
        }
        let size = lane.bounds.size();
        let side = size.height.min(size.width) * 0.6;
        let b = Aabb::from_min_size(
            Point::new(
                lane.bounds.max.x - side * 1.4,
                lane.bounds.center().y - side * 0.5,
            ),
            Size::new(side, side),
        );
        api::check_bounds(b)?;
        let mut spec = ElementSpec::simple(ElementKind::Ellipse, b, 0xff191f40)
            .with_text("0".into(), side * 0.48);
        spec.diagram.counter_for = Some(lane.id);
        spec.diagram.label_color = Some(0xffffffff);
        let badge = self.doc.insert_element(&spec).map_err(api::error)?;
        self.doc.commit();
        self.dirty = true;
        self.selection.set([badge]);
        Ok(())
    }

    pub(super) fn decks(&self) -> Vec<Deck> {
        let mut frames = self.doc.frames();
        frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
        decks::decks(&frames, |key| {
            (self.doc.deck_name(key), self.deck_infinite(key))
        })
    }
    pub(super) fn deck_fit(&mut self, bounds: Aabb) {
        self.inspect_view();
        let mut space = self.last_viewport;
        if self.chrome.panel == Some(DrawerTab::Presentations)
            && space.width >= 700. * self.pixels_per_point
        {
            space.width -= 372. * self.pixels_per_point;
        }
        let left = (80. * self.pixels_per_point).min(space.width * 0.16);
        space.width -= left;
        let margin = (180. * self.pixels_per_point).min(space.height * 0.4);
        space.height -= margin;
        self.camera = Self::camera_fit(bounds, space);
        self.camera.pan_by(Point::new(left, margin * 0.57));
        self.fitted = true;
    }
    fn add_page(
        &mut self,
        b: Aabb,
        reference: Option<&Element>,
        number: usize,
    ) -> Result<ElementId, String> {
        api::check_bounds(b)?;
        let w = b.size().width;
        let mut spec = ElementSpec::simple(ElementKind::Frame, b, 0x00000000)
            .outlined(0xff7777e2, w * 0.002)
            .with_text(format!("Slide {number}"), w * 0.022);
        if let Some(r) = reference {
            spec.diagram.presentation = r.diagram.presentation;
            if r.story_frame() {
                spec.provenance = story_key(r);
            }
        }
        let id = self.doc.insert_element(&spec).map_err(api::error)?;
        if reference.is_none() {
            spec.diagram.presentation = Some(id);
            self.doc.set_diagram(id, spec.diagram).map_err(api::error)?;
        }
        Ok(id)
    }
    fn move_pages(
        &mut self,
        frames: &[Element],
        base: &Element,
        origin: Point,
        whole: bool,
    ) -> Result<(), String> {
        let pages: Vec<_> = frames
            .iter()
            .filter(|e| whole || e.id == base.id || inside(base.bounds, e.bounds))
            .collect();
        let b = pages
            .iter()
            .map(|e| e.bounds)
            .reduce(Aabb::union)
            .ok_or("Missing slide")?;
        let tags: std::collections::BTreeSet<_> =
            pages.iter().map(|e| format!("el_{}", e.id.raw())).collect();
        let delta = Point::new(origin.x - b.min.x, origin.y - b.min.y);
        let members: Vec<_> = self
            .doc
            .elements()
            .into_iter()
            .filter(|e| {
                pages.iter().any(|f| f.id == e.id)
                    || e.frame.as_ref().is_some_and(|s| tags.contains(s))
            })
            .collect();
        for e in &members {
            if e.locked {
                return Err("Unlock all moving layers first".into());
            }
            let at = Point::new(e.bounds.min.x + delta.x, e.bounds.min.y + delta.y);
            let moved = Aabb::from_min_size(at, e.bounds.size());
            api::check_point(moved.min)?;
            api::check_point(moved.max)?;
            if e.bounds.size().is_positive() {
                api::check_bounds(moved)?;
            }
        }
        for e in members {
            self.doc
                .translate(e.id, delta.x, delta.y)
                .map_err(api::error)?;
        }
        Ok(())
    }
    pub(super) fn edit_deck(&mut self, action: Action) -> Result<Value, String> {
        use Action::*;
        if self.present.is_some() {
            return Err("Exit playback to arrange a presentation".into());
        }
        let mut center = self.viewport_center_world();
        if self.chrome.panel == Some(DrawerTab::Presentations)
            && self.last_viewport.width >= 700. * self.pixels_per_point
        {
            center.x -= 186. * self.pixels_per_point / self.camera.zoom;
        }
        let slide = match &action {
            Create { name, origin } => {
                let name = title(
                    name.clone()
                        .unwrap_or_else(|| format!("Presentation {}", self.decks().len() + 1)),
                )?;
                let mut at = origin.unwrap_or(Point::new(center.x - 500., center.y - 281.25));
                let size = Size::new(1000., 562.5);
                if origin.is_none() {
                    let mut existing = self.doc.frames();
                    existing.sort_by(|a, b| a.bounds.min.x.total_cmp(&b.bounds.min.x));
                    for f in existing {
                        if f.bounds.intersects(Aabb::from_min_size(at, size)) {
                            at.x = f.bounds.max.x + 100.;
                        }
                    }
                }
                let b = Aabb::from_min_size(at, size);
                let id = self.add_page(b, None, 1)?;
                let key = format!("custom:{}", id.raw());
                self.doc.rename_deck(&key, &name).map_err(api::error)?;
                self.doc.commit();
                self.dirty = true;
                self.chrome.open_scene(id);
                self.sync_tabs();
                self.apply_tool(Tool::Select);
                self.selection.set([id]);
                self.deck_fit(b);
                return Ok(json!({"deck":key,"slide":id}));
            }
            Add { slide, .. }
            | Rename { slide, .. }
            | Title { slide, .. }
            | Move { slide, .. }
            | Layer { slide, .. }
            | Reorder { slide, .. }
            | Infinite { slide, .. }
            | Playback { slide, .. }
            | Attach { slide, .. }
            | Detach { slide }
            | Center { slide }
            | Fit { slide } => *slide,
        };
        let base = self.element(slide)?;
        let key = story_key(&base).ok_or("Choose a presentation slide")?;
        let mut frames = self.doc.frames();
        frames.retain(|f| story_key(f).as_ref() == Some(&key));
        frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
        let bounds = frames
            .iter()
            .map(|f| f.bounds)
            .reduce(Aabb::union)
            .ok_or("Missing presentation")?;
        if matches!(action, Fit { .. }) {
            self.deck_fit(bounds);
            return Ok(json!({"deck":key,"bounds":bounds}));
        }
        if base.locked {
            return Err("Unlock the slide first".into());
        }
        let mut active = slide;
        let mut focus = None;
        match action {
            Create { .. } | Fit { .. } => return Err("Invalid presentation edit".into()),
            Rename { name, .. } => self
                .doc
                .rename_deck(&key, &title(name)?)
                .map_err(api::error)?,
            Title { name, .. } => self
                .doc
                .set_text(slide, &title(name)?)
                .map_err(api::error)?,
            Infinite { enabled, .. } => {
                if enabled && frames.iter().filter(|f| !f.hidden).count() < 2 {
                    return Err("Add a second visible slide to loop".into());
                }
                self.doc
                    .set_deck_infinite(&key, enabled)
                    .map_err(api::error)?;
            }
            Playback { settings, .. } => {
                settings.check()?;
                let owner = frames
                    .iter()
                    .find(|f| f.diagram.playback.is_some())
                    .or_else(|| frames.first())
                    .ok_or("Missing presentation")?;
                if owner.locked {
                    return Err("Unlock the presentation layout first".into());
                }
                let mut diagram = owner.diagram;
                diagram.playback = Some(settings);
                self.doc
                    .set_diagram(owner.id, diagram)
                    .map_err(api::error)?;
            }
            Center { .. } => {
                let origin = Point::new(
                    center.x - bounds.size().width * 0.5,
                    center.y - bounds.size().height * 0.5,
                );
                self.move_pages(&frames, &base, origin, true)?;
                focus = Some(Aabb::from_min_size(origin, bounds.size()));
            }
            Move { origin, whole, .. } => {
                self.move_pages(&frames, &base, origin, whole)?;
                if whole {
                    focus = Some(Aabb::from_min_size(origin, bounds.size()));
                }
            }
            Layer { id, index, .. } => {
                let layers = self.doc.frame_members(slide);
                let target = layers
                    .iter()
                    .rev()
                    .nth(index)
                    .ok_or("Unknown layer position")?;
                if !layers.contains(&id) || self.element(id)?.locked {
                    return Err("Choose an unlocked layer on this slide".into());
                }
                self.doc.move_to_layer(id, *target).map_err(api::error)?;
                active = id;
            }
            Reorder { index, .. } => {
                if index >= frames.len() {
                    return Err("Unknown slide position".into());
                }
                let i = frames
                    .iter()
                    .position(|f| f.id == slide)
                    .ok_or("Missing slide")?;
                if frames.iter().any(|e| e.locked) {
                    return Err("Unlock the slides before reordering".into());
                }
                let page = frames.remove(i);
                frames.insert(index, page);
                for (i, f) in frames.iter_mut().enumerate() {
                    f.diagram.order = Some(i as u32);
                    self.doc.set_diagram(f.id, f.diagram).map_err(api::error)?;
                }
            }
            Add {
                placement, origin, ..
            } => {
                let boxes = self
                    .doc
                    .frames()
                    .iter()
                    .map(|e| e.bounds)
                    .collect::<Vec<_>>();
                let b = decks::place(base.bounds, placement, &boxes, center, origin)?;
                active = self.add_page(b, Some(&base), frames.len() + 1)?;
                focus = Some(b.union(base.bounds));
            }
            Attach { frame, .. } => {
                let mut f = self.element(frame)?;
                if f.kind != ElementKind::Frame || f.hidden || f.locked || story_key(&f).is_some() {
                    return Err("Choose an editable frame outside a presentation".into());
                }
                f.diagram.presentation = Some(
                    base.diagram
                        .presentation
                        .ok_or("Choose a custom presentation")?,
                );
                f.diagram.order = None;
                self.doc.set_diagram(frame, f.diagram).map_err(api::error)?;
                active = frame;
                focus = Some(f.bounds);
            }
            Detach { .. } => {
                if base.story_frame() {
                    return Err("Template slides belong to their template".into());
                }
                let mut d = base.diagram;
                d.presentation = None;
                d.order = None;
                self.doc.set_diagram(slide, d).map_err(api::error)?;
                if let Some(next) = frames.iter().find(|f| f.id != slide) {
                    active = next.id;
                }
            }
        }
        self.doc.commit();
        self.dirty = true;
        self.apply_tool(Tool::Select);
        if focus.is_some() {
            self.chrome.open_scene(active);
            self.sync_tabs();
        }
        self.selection.set([active]);
        if let Some(b) = focus {
            self.deck_fit(b);
        }
        Ok(json!({"deck":key,"slide":active}))
    }
}
