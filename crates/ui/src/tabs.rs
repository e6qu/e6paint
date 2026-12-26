//! Canvas and console tabs use stable IDs. Positions are presentation only.
use crate::{
    BoardView, Chrome, DrawerTab,
    chrome::{ACCENT, glyph, surface},
    icons::{self, Icon},
};
use e6_scene::{Element, ElementId};
use egui::{Align2, Color32, Context, FontId, Rect, Sense, Ui, vec2};

#[derive(Clone, serde::Serialize)]
struct Tab {
    id: u64,
    scene: Option<ElementId>,
    pinned: bool,
    draft: bool,
}

#[derive(Clone, serde::Serialize)]
pub struct Tabs {
    #[serde(skip)]
    pub(crate) clicked: Option<Change>,
    active: u64,
    tabs: Vec<Tab>,
    #[serde(skip)]
    next: u64,
    #[serde(skip)]
    reveal: bool,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            clicked: None,
            active: 1,
            tabs: vec![Tab {
                id: 1,
                scene: None,
                pinned: false,
                draft: false,
            }],
            next: 2,
            reveal: false,
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    New,
    Select(u64),
    Pin(u64),
    Move(u64, usize),
    Close(u64),
    Right(u64),
    Others(u64),
}

impl Tabs {
    pub fn active(&self) -> u64 {
        self.active
    }
    pub fn active_scene(&self) -> Option<ElementId> {
        self.tabs
            .iter()
            .find(|t| t.id == self.active)
            .and_then(|t| t.scene)
    }
    pub fn contains(&self, id: u64) -> bool {
        self.tabs.iter().any(|t| t.id == id)
    }

    fn add(&mut self, scene: Option<ElementId>) {
        self.active = self.next;
        self.next += 1;
        self.tabs.push(Tab {
            id: self.active,
            scene,
            pinned: false,
            draft: false,
        });
        self.reveal = true;
    }

    pub fn scene(&mut self, id: ElementId) {
        if let Some(t) = self.tabs.iter().find(|t| t.scene == Some(id)) {
            self.active = t.id;
            self.reveal = true;
        } else {
            self.add(Some(id));
        }
    }

    pub(crate) fn apply(&mut self, action: Change) -> Result<(), String> {
        use Change::*;
        let id = match action {
            New => {
                self.add(None);
                return Ok(());
            }
            Select(id) | Pin(id) | Move(id, _) | Close(id) | Right(id) | Others(id) => id,
        };
        let tab = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .ok_or("Unknown tab ID")?;
        if matches!(action, Close(_)) && (tab.draft || tab.pinned) {
            return Err("Finish editing and unpin the tab before closing it".into());
        }
        if let Move(_, at) = action
            && !self.tabs.get(at).is_some_and(|t| t.pinned == tab.pinned)
        {
            return Err("Choose an existing position in the same pinned section".into());
        }
        self.change(action);
        Ok(())
    }

    fn change(&mut self, action: Change) {
        use Change::*;
        let id = match action {
            New => return self.add(None),
            Select(id) | Pin(id) | Move(id, _) | Close(id) | Right(id) | Others(id) => id,
        };
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        match action {
            New => {}
            Select(id) => self.active = id,
            Pin(_) => {
                let mut tab = self.tabs.remove(i);
                tab.pinned = !tab.pinned;
                let at = self.tabs.partition_point(|t| t.pinned);
                self.tabs.insert(at, tab);
            }
            Move(_, at) => {
                if self
                    .tabs
                    .get(at)
                    .is_some_and(|t| t.pinned == self.tabs[i].pinned)
                {
                    let tab = self.tabs.remove(i);
                    self.tabs.insert(at, tab);
                }
            }
            Close(_) | Right(_) | Others(_) => {
                let mut index = 0;
                self.tabs.retain(|t| {
                    let remove = match action {
                        Close(_) => index == i,
                        Right(_) => index > i,
                        _ => index != i,
                    };
                    index += 1;
                    !remove || t.pinned || t.draft
                });
                if self.tabs.is_empty() {
                    self.add(None);
                } else if !self.contains(self.active) {
                    self.active = if self.contains(id) {
                        id
                    } else {
                        self.tabs[i.min(self.tabs.len() - 1)].id
                    };
                }
            }
        }
        self.reveal = true;
    }

    fn menu(&self, ui: &mut Ui, index: usize, change: &mut Option<Change>) {
        let tab = &self.tabs[index];
        let id = tab.id;
        let mut item = |title: &str, enabled: bool, action| {
            if ui.add_enabled(enabled, egui::Button::new(title)).clicked() {
                *change = Some(action);
                ui.close();
            }
        };
        item(
            if tab.pinned { "Unpin tab" } else { "Pin tab" },
            true,
            Change::Pin(id),
        );
        let left = index.saturating_sub(1);
        item(
            "Move left",
            index > 0 && self.tabs[left].pinned == tab.pinned,
            Change::Move(id, left),
        );
        item(
            "Move right",
            self.tabs
                .get(index + 1)
                .is_some_and(|t| t.pinned == tab.pinned),
            Change::Move(id, index + 1),
        );
        let can_close = |t: &Tab| !t.pinned && !t.draft;
        item("Close tab", can_close(tab), Change::Close(id));
        item(
            "Close other tabs",
            self.tabs.iter().any(|t| t.id != id && can_close(t)),
            Change::Others(id),
        );
        item(
            "Close tabs to the right",
            self.tabs[index + 1..].iter().any(can_close),
            Change::Right(id),
        );
        if tab.draft {
            ui.weak("Save or cancel the open editor before closing.");
        }
    }

    /// The fixed end controls stay reachable when the list scrolls horizontally.
    pub(super) fn strip(&mut self, ui: &mut Ui, width: f32, elements: Option<&[Element]>) {
        let console = elements.is_none();
        let mut change = None;
        let mut rectangles = Vec::new();
        let mut dragged = None;
        let body_width = (width - 64.).max(60.);
        let cell = (body_width / self.tabs.len() as f32 - 3.)
            .clamp(72., if console { 112. } else { 146. });
        ui.spacing_mut().item_spacing.x = 2.;
        egui::ScrollArea::horizontal()
            .id_salt("tab list")
            .max_width(body_width)
            .min_scrolled_width(60.)
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    for (i, t) in self.tabs.iter().enumerate() {
                        let id = t.id;
                        let active = self.active == id;
                        let (icon, label) = match (elements, t.scene) {
                            (None, _) => (Icon::Console, format!("REPL {id}")),
                            (Some(es), Some(scene)) => (
                                Icon::Scenes,
                                es.iter().find(|e| e.id == scene).map_or_else(
                                    || format!("Missing #{}", scene.raw()),
                                    object_name,
                                ),
                            ),
                            _ => (
                                Icon::Home,
                                if id == 1 {
                                    "Design".into()
                                } else {
                                    format!("Design {id}")
                                },
                            ),
                        };
                        ui.push_id(id, |ui| {
                            let close = !t.pinned && !t.draft;
                            let (r, _) = ui.allocate_exact_size(vec2(cell, 30.), Sense::hover());
                            rectangles.push(r);
                            let mut main = r;
                            if close {
                                main.max.x -= 22.;
                            }
                            let hit = ui.interact(
                                main,
                                ui.scope_id().with("switch"),
                                Sense::click_and_drag(),
                            );
                            let info = format!(
                                "{} tab {label}",
                                if console { "Console" } else { "Canvas" }
                            );
                            hit.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, &info)
                            });
                            let ink = if active {
                                Color32::WHITE
                            } else {
                                ui.visuals().text_color()
                            };
                            if active || hit.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    7.,
                                    if active {
                                        ACCENT
                                    } else {
                                        ui.visuals().widgets.hovered.weak_bg_fill
                                    },
                                );
                            }
                            icons::paint(
                                ui.painter(),
                                Rect::from_center_size(
                                    main.left_center() + vec2(13., 0.),
                                    vec2(23., 23.),
                                ),
                                if t.pinned { Icon::Pin } else { icon },
                                ink,
                            );
                            let text = if t.draft {
                                format!("• {label}")
                            } else {
                                label
                            };
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                text,
                                FontId::proportional(12.),
                                ink,
                            );
                            job.wrap =
                                egui::text::TextWrapping::truncate_at_width(main.width() - 28.);
                            let galley = ui.painter().layout_job(job);
                            ui.painter().galley(
                                main.left_center() + vec2(25., -galley.size().y / 2.),
                                galley,
                                ink,
                            );
                            if close {
                                let cross = ui.interact(
                                    Rect::from_center_size(
                                        r.right_center() - vec2(11., 0.),
                                        vec2(22., 26.),
                                    ),
                                    ui.scope_id().with("close"),
                                    Sense::click(),
                                );
                                let label = format!("Close {info}");
                                cross.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, &label)
                                });
                                icons::paint(ui.painter(), cross.rect, Icon::Close, ink);
                                if cross.on_hover_text(label).clicked() || hit.middle_clicked() {
                                    change = Some(Change::Close(id));
                                }
                            }
                            if self.reveal && active {
                                hit.scroll_to_me(Some(egui::Align::Center));
                            }
                            if hit.clicked() {
                                change = Some(Change::Select(id));
                            }
                            if hit.dragged() || hit.drag_stopped() {
                                dragged = Some((i, hit.drag_stopped()));
                            }
                            hit.context_menu(|ui| self.menu(ui, i, &mut change));
                            hit.on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(format!(
                                    "{info} · Drag to move · Right-click for options"
                                ));
                        });
                    }
                    if let Some((from, drop)) = dragged
                        && let Some(p) = ui.input(|i| i.pointer.latest_pos())
                        && let Some(to) = rectangles.iter().position(|r| r.expand(2.).contains(p))
                        && self.tabs[from].pinned == self.tabs[to].pinned
                        && from != to
                    {
                        let r = rectangles[to];
                        let x = if from < to { r.right() } else { r.left() };
                        ui.painter()
                            .vline(x, r.y_range(), egui::Stroke::new(3., ACCENT));
                        if drop {
                            change = Some(Change::Move(self.tabs[from].id, to));
                        }
                    }
                });
            });
        self.reveal = false;
        if glyph(
            ui,
            Icon::Plus,
            if console {
                "New console tab"
            } else {
                "New canvas tab"
            },
            false,
            30.,
        )
        .clicked()
        {
            change = Some(Change::New);
        }
        let more = glyph(
            ui,
            Icon::Options,
            if console {
                "Console tab options"
            } else {
                "Canvas tab options"
            },
            false,
            28.,
        );
        egui::Popup::menu(&more).show(|ui| {
            if let Some(index) = self.tabs.iter().position(|t| t.id == self.active) {
                self.menu(ui, index, &mut change);
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(172.)
                .show(ui, |ui| {
                    for t in &self.tabs {
                        let title = if console {
                            format!("REPL {}", t.id)
                        } else if let Some(scene) = t.scene {
                            elements
                                .and_then(|es| es.iter().find(|e| e.id == scene))
                                .map_or_else(|| format!("Missing #{}", scene.raw()), object_name)
                        } else {
                            format!("Design {}", t.id)
                        };
                        if ui.selectable_label(t.id == self.active, title).clicked() {
                            change = Some(Change::Select(t.id));
                            ui.close();
                        }
                    }
                });
        });
        if let Some(action) = change {
            self.change(action);
            self.clicked = Some(action);
            ui.ctx().request_repaint();
        }
    }
}

fn object_name(e: &Element) -> String {
    if !e.alias.is_empty() {
        e.alias.clone()
    } else if e.text.is_empty() {
        e.reference()
    } else {
        crate::layer_name(e)
    }
}

/// Keep the editor's original version alongside each suspended draft. Save
/// still checks for a concurrent change after switching back.
pub struct MotionDraft {
    moves: (ElementId, Vec<e6_scene::CameraStep>),
    original: Option<(String, Vec<e6_scene::CameraStep>)>,
    studio: Option<crate::timeline::Studio>,
    index: usize,
}

impl Chrome {
    fn park_editor(&mut self, tab: u64) {
        if let Some(moves) = self.button_editor.take() {
            self.parked.insert(
                tab,
                MotionDraft {
                    moves,
                    original: self.motion_original.take(),
                    studio: self.studio.take(),
                    index: self.motion_index,
                },
            );
        }
    }

    fn resume_editor(&mut self) {
        if let Some(draft) = self.parked.remove(&self.tabs.active) {
            self.button_editor = Some(draft.moves);
            self.motion_original = draft.original;
            self.studio = draft.studio;
            self.motion_index = draft.index;
        }
    }

    pub fn open_scene(&mut self, id: ElementId) {
        let before = self.tabs.active;
        self.tabs.scene(id);
        if before != self.tabs.active {
            self.park_editor(before);
            self.resume_editor();
        }
    }

    pub fn has_motion_drafts(&self) -> bool {
        self.button_editor.is_some() || !self.parked.is_empty()
    }

    pub fn reset_tabs(&mut self) {
        self.tabs = Tabs::default();
        self.parked.clear();
        self.nature = None;
        self.scenes = Default::default();
        self.scene_window = Default::default();
    }

    pub(super) fn tab_bar(&mut self, ctx: &Context, view: &BoardView<'_>) {
        let size = ctx.content_rect().size();
        let compact = size.x < 810. || crate::compact_landscape(size);
        let width = if compact {
            (size.x - 90.).clamp(208., 560.)
        } else {
            (size.x - 568.).clamp(238., 760.)
        };
        let shift = if compact {
            30.
        } else {
            (-40.0_f32).max(248. - (size.x - width) * 0.5)
        };
        let offset = if compact { -65. } else { -12. };
        let previous = self.tabs.active;
        let editing = self.button_editor.is_some();
        for t in &mut self.tabs.tabs {
            t.draft = (t.id == previous && editing) || self.parked.contains_key(&t.id);
        }
        let layer = egui::Area::new(egui::Id::unique("canvas tabs"))
            .anchor(Align2::CENTER_BOTTOM, vec2(shift, offset))
            .order(if editing {
                egui::Order::Foreground
            } else {
                egui::Order::Middle
            })
            .default_size(vec2(width + 12., 46.))
            .show(ctx, |ui| {
                surface(ctx, 5).show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(2., 2.);
                    ui.horizontal(|ui| {
                        let status = width >= 500.;
                        let console = compact;
                        let space = width
                            - 33.
                            - if console && !view.read_only { 64. } else { 0. }
                            - if status { 178. } else { 0. };
                        self.tabs.strip(ui, space, Some(view.elements));
                        if glyph(
                            ui,
                            Icon::Scenes,
                            if self.scene_window.minimized {
                                "Restore scenes"
                            } else {
                                "Open scenes"
                            },
                            self.panel == Some(DrawerTab::Scenes) || self.scene_window.minimized,
                            30.,
                        )
                        .clicked()
                        {
                            self.toggle(DrawerTab::Scenes);
                        }
                        if console && !view.read_only {
                            self.macros.console.button(ui, 30.);
                            self.workspace.button(ui, 30.);
                        }
                        if status {
                            ui.separator();
                            status_line(ui, view);
                        }
                    });
                    if width < 500. && size.y >= 400. {
                        status_line(ui, view);
                    }
                });
            })
            .response
            .layer_id;
        if editing && !egui::Popup::is_any_open(ctx) {
            ctx.move_to_top(layer);
        }
        self.finish_tab_change(previous);
    }

    pub(crate) fn finish_tab_change(&mut self, previous: u64) {
        if previous != self.tabs.active {
            self.park_editor(previous);
            self.resume_editor();
            self.panel = None;
            if self.macros.console.open && self.macros.console.window.maximized {
                self.macros.console.minimize();
            }
        }
    }
}

fn status_line(ui: &mut Ui, view: &BoardView<'_>) {
    let count = view.selection.len();
    let name = if count == 1 {
        view.elements
            .iter()
            .find(|e| view.selection.contains(e.id))
            .map(object_name)
    } else {
        None
    };
    let text = if count == 0 {
        format!("{} objects", view.hud.total_elements)
    } else {
        let name = name.unwrap_or_else(|| format!("{count} selected"));
        let bounds = view
            .elements
            .iter()
            .filter(|e| view.selection.contains(e.id))
            .filter_map(|e| e6_scene::Aabb::from_points(&e.rotated_corners()))
            .reduce(e6_scene::Aabb::union);
        if let Some(b) = bounds {
            format!(
                "{name}  ·  {:.0} × {:.0}  ·  x {:.0}  y {:.0}",
                b.size().width,
                b.size().height,
                b.min.x,
                b.min.y
            )
        } else {
            name
        }
    };
    ui.add(egui::Label::new(egui::RichText::new(&text).size(12.)).truncate())
        .on_hover_text(text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use Change::*;
    #[test]
    fn scene_identity_survives_reordering_and_bulk_close() {
        let mut bar = Tabs::default();
        for n in [12, 16, 20, 12] {
            bar.scene(ElementId::from_raw(n));
        }
        assert_eq!(bar.active, 2);
        assert_eq!(bar.tabs.len(), 4);
        bar.change(Pin(3));
        bar.change(Move(1, 0));
        assert_eq!(bar.tabs[0].id, 3);
        bar.change(Move(2, 1));
        bar.tabs[2].draft = true;
        bar.change(Select(4));
        bar.change(Right(2));
        assert_eq!(bar.tabs.iter().map(|t| t.id).collect::<Vec<_>>(), [3, 2, 1]);
        assert_eq!(bar.active, 2);
        bar.change(Close(3));
        bar.change(Others(1));
        assert!(bar.contains(3));
        assert!(bar.contains(1));
        assert_eq!(bar.active, 1);
        bar.change(Pin(3));
        bar.change(Close(3));
        bar.tabs[0].draft = false;
        bar.change(Close(1));
        assert_eq!(bar.tabs.len(), 1);
        assert_eq!(bar.active, 5);
    }
}
