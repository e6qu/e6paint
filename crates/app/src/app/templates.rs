//! Allocate document handles in layout order. A template inserts in one undo step.
use super::*;
use e6_editor::catalog::{Preset, Scheme, story_key};
use std::collections::BTreeMap;

impl BoardApi {
    pub(super) fn insert_template(
        &mut self,
        template: Preset,
        scheme: Scheme,
        present: bool,
    ) -> Result<Vec<ElementId>, String> {
        let layout = template.build(scheme);
        self.insert_layout(
            layout.elements,
            layout.size,
            Some(template),
            scheme,
            present,
        )
    }

    pub(super) fn layout_origin(&self, size: Size) -> Point {
        let center = self.viewport_center_world();
        let mut origin = Point::new(center.x - size.width * 0.5, center.y - size.height * 0.5);
        // Keep existing work outside the new presentation, even on a hidden layer.
        self.doc.with_elements(|es| {
            let rect = Aabb::from_min_size(origin, size);
            if es.iter().any(|e| e.bounds.intersects(rect)) {
                for e in es {
                    origin.x = origin.x.max(e.bounds.max.x + 216.);
                }
            }
        });
        origin
    }

    pub(super) fn insert_layout(
        &mut self,
        mut elements: Vec<Element>,
        size: Size,
        template: Option<Preset>,
        scheme: Scheme,
        present: bool,
    ) -> Result<Vec<ElementId>, String> {
        let origin = self.layout_origin(size);
        let translate = |p: Point| Point::new(p.x + origin.x, p.y + origin.y);
        for e in &mut elements {
            e.bounds = Aabb {
                min: translate(e.bounds.min),
                max: translate(e.bounds.max),
            };
            if !e.is_line() && !e.bounds.size().is_positive() {
                return Err("Move closer to the board origin to insert this template".into());
            }
            for p in &mut e.points {
                *p = translate(*p);
            }
        }
        self.exit_present();
        self.apply_tool(Tool::Select);
        self.chrome.panel = None;
        self.chrome.template_search.clear();
        self.chrome.scheme = scheme;
        let mut ids = BTreeMap::new();
        let mut frames = Vec::new();
        let mut deck = None;
        let mut buttons = Vec::new();
        let mut scripts = Vec::new();
        for mut e in elements {
            for a in e.diagram.anchors.iter_mut().flatten() {
                a.id = *ids.get(&a.id).ok_or("Unknown template anchor")?;
            }
            if let Some(counter) = &mut e.diagram.counter_for {
                *counter = *ids.get(counter).ok_or("Unknown counter column")?;
            }
            let local = e.id;
            if !e.button.is_empty() {
                buttons.push((local, std::mem::take(&mut e.button)));
            }
            if !e.script.is_empty() {
                scripts.push((local, std::mem::take(&mut e.script)));
            }
            let frame = e.kind == ElementKind::Frame;
            if frame && deck.is_some() {
                e.provenance = deck.clone();
            }
            // Parents precede children, so new objects attach to the innermost
            // existing frame without retroactively adopting earlier artwork.
            e.id = self
                .doc
                .insert_element(&ElementSpec::of(&e))
                .map_err(|e| e.to_string())?;
            if !e.alias.is_empty() {
                self.doc.assign_alias(e.id, &e.alias).map_err(api::error)?;
            }
            ids.insert(local, e.id);
            if frame {
                if frames.is_empty() {
                    deck = story_key(&e);
                }
                frames.push(e.id);
            }
        }
        for (source, mut steps) in buttons {
            for s in &mut steps {
                s.target = *ids.get(&s.target).ok_or("Unknown template button target")?;
            }
            self.doc
                .set_button(*ids.get(&source).ok_or("Missing template button")?, &steps)
                .map_err(|e| e.to_string())?;
        }
        for (local, source) in scripts {
            let id = *ids.get(&local).ok_or("Missing animation owner")?;
            let script = e6_editor::animation::remap(&source, |old| ids.get(&old).copied());
            self.validate_script(Some(id), &script)?;
            self.doc
                .set_script(id, &script)
                .map_err(|e| e.to_string())?;
        }
        let root = *frames.first().ok_or("Template needs a frame")?;
        #[cfg(target_arch = "wasm32")]
        if let Some(template) = template {
            self.links
                .register(template, scheme, ids.values().copied().collect(), &frames);
        }
        if matches!(
            template,
            Some(Preset::Planets | Preset::UltraZoom | Preset::InfiniteArt)
        ) {
            let path = deck.as_deref().ok_or("Missing presentation path")?;
            self.doc.set_deck_infinite(path, true).map_err(api::error)?;
        }
        self.doc.commit();
        self.dirty = true;
        self.selection.set([root]);
        self.fitted = true;
        let v = self.last_viewport;
        let camera = self.template_camera(Aabb::from_min_size(origin, size), v);
        if present {
            self.camera = camera;
            let start = self
                .presentation_frames()
                .iter()
                .position(|f| f.id == root)
                .ok_or("Missing template frame")?;
            self.begin_path(start);
            if self.presentation_settings().continuous && !self.chrome.reduced_motion {
                self.auto_play = Some(Instant::now());
            }
        } else {
            self.fly_to(camera);
        }
        Ok(frames)
    }

    pub(super) fn template_camera(&mut self, bounds: Aabb, viewport: Size) -> Camera {
        let scale = self.pixels_per_point;
        let small = viewport.width < 740. * scale || viewport.height < 460. * scale;
        let (left, right, top, bottom) =
            if e6_ui::compact_landscape(egui::vec2(viewport.width, viewport.height) / scale) {
                (8., 8., 118., 66.)
            } else if small {
                (68., 8., 118., 66.)
            } else {
                (80., 80., 168., 120.)
            };
        let area = Size::new(
            (viewport.width - (left + right) * scale).max(viewport.width * 0.6),
            (viewport.height - (top + bottom) * scale).max(viewport.height * 0.4),
        );
        let mut camera = Self::camera_fit(bounds, area);
        camera.pan_by(Point::new(
            (viewport.width - area.width + (left - right) * scale) * 0.5,
            (viewport.height - area.height + (top - bottom) * scale) * 0.5,
        ));
        self.template_fit = Some((bounds, camera));
        camera
    }
}
