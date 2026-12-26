//! The document, history and collaboration session are shared. Tabs only own
//! navigation state, addressed by stable IDs across reordering and pinning.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone)]
struct Place {
    center: Point,
    zoom: f32,
    angle: f32,
    shear: f32,
    selection: Vec<ElementId>,
}

#[derive(Default, Clone)]
pub(super) struct Places {
    active: Option<u64>,
    saved: BTreeMap<u64, Place>,
}

impl BoardApi {
    fn canvas_place(&self) -> Place {
        Place {
            center: self.viewport_center_world(),
            zoom: self.camera.zoom / self.pixels_per_point,
            angle: self.angle,
            shear: self.shear,
            selection: self.selection.iter().collect(),
        }
    }

    pub(super) fn insert_scene(
        &mut self,
        board: Vec<Element>,
        size: Size,
    ) -> Result<ElementId, String> {
        // Layout insertion changes both selection and camera before the new tab exists.
        let origin = self.canvas_place();
        self.keep_demo_copy()?;
        let ids = self.insert_layout(board, size, None, self.chrome.scheme, false)?;
        let id = *ids.first().ok_or("Missing generated frame")?;
        self.chrome.open_scene(id);
        self.sync_tabs_from(Some(origin));
        Ok(id)
    }

    pub(super) fn sync_tabs(&mut self) {
        self.sync_tabs_from(None);
    }

    fn sync_tabs_from(&mut self, origin: Option<Place>) {
        let tabs = &self.chrome.tabs;
        self.places.saved.retain(|id, _| tabs.contains(*id));
        let active = tabs.active();
        let previous = self.places.active.replace(active).unwrap_or(1);
        if previous == active {
            return;
        }
        if tabs.contains(previous) {
            self.places
                .saved
                .insert(previous, origin.unwrap_or_else(|| self.canvas_place()));
        }
        self.inspect_view();
        self.template_fit = None;
        self.wheel_on_canvas = false;
        self.pan_drag = false;
        self.apply_tool(if self.can_author() {
            Tool::Select
        } else {
            Tool::Pan
        });
        if let Some(view) = self.places.saved.remove(&active) {
            self.camera.zoom = (view.zoom * self.pixels_per_point).clamp(MIN_ZOOM, MAX_ZOOM);
            self.camera.origin = Point::new(
                view.center.x - self.last_viewport.width * 0.5 / self.camera.zoom,
                view.center.y - self.last_viewport.height * 0.5 / self.camera.zoom,
            );
            self.angle = view.angle;
            self.shear = view.shear;
            self.select_groups(view.selection);
        } else if let Some(scene) = self.chrome.tabs.active_scene()
            && let Some(e) = self
                .doc
                .elements()
                .iter()
                .find(|e| e.id == scene && !e.hidden)
        {
            self.select_groups(vec![scene]);
            self.deck_fit(e.bounds);
        }
        self.fitted = true;
    }
}
