//! Context menus retain the world position of the original secondary click.
use super::*;
use e6_editor::shortcut::ShortcutAction;

impl BoardApi {
    pub(super) fn context_menu(
        &mut self,
        response: &egui::Response,
        viewport: CanvasViewport,
        elements: &[Element],
    ) {
        if response.secondary_clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            let at = self.camera.screen_to_world(viewport.local_pixels(p));
            self.context_at = Some(at);
            let hit =
                gesture::topmost_at_zoom(elements, at, self.camera.zoom / self.pixels_per_point);
            if !hit.is_some_and(|e| self.selection.contains(e.id)) {
                self.send(BoardCommand::Select {
                    ids: hit.map(|e| e.id.into()).into_iter().collect(),
                });
            }
        }
        let Some(at) = self.context_at else { return };
        let mut selected = None;
        let mut rename = None;
        response.context_menu(|ui| {
            ui.set_min_width(176.);
            let mut item = |ui: &mut egui::Ui, name: &str, command| {
                if ui.button(name).clicked() {
                    selected = Some(command);
                    ui.close();
                }
            };
            let toolbar = |command| BoardCommand::Toolbar { command };
            let shortcut = |action| BoardCommand::Shortcut { action };
            if self.selection.is_empty() {
                for (title, tool) in [
                    ("Add sticky note", Tool::Sticky),
                    ("Add text", Tool::Text),
                    ("Add comment", Tool::Comment),
                    ("Create frame", Tool::Frame),
                ] {
                    item(ui, title, BoardCommand::Place { tool, at });
                }
                ui.separator();
                item(ui, "Select all", shortcut(ShortcutAction::SelectAll));
                item(ui, "Fit board", toolbar(HudCommand::Fit));
            } else {
                let target = elements.iter().find(|e| self.selection.contains(e.id));
                if self.selection.len() == 1
                    && let Some(e) = target
                {
                    if e.can_label() {
                        item(ui, "Edit label", toolbar(HudCommand::EditLabel(e.id)));
                    }
                    if e.kind == ElementKind::Frame
                        && let Some(index) =
                            self.presentation_frames().iter().position(|f| f.id == e.id)
                    {
                        item(
                            ui,
                            "Present from here",
                            toolbar(HudCommand::BeginPresentation(index)),
                        );
                    }
                    item(ui, "Zoom to object", toolbar(HudCommand::Focus(e.id)));
                    if !e.locked {
                        ui.menu_button(format!("Rename {}", e.reference()), |ui| {
                            if let Some(name) = e6_ui::reference_editor(ui, e) {
                                rename = Some(BoardCommand::NameElement {
                                    id: e.id.into(),
                                    name,
                                });
                            }
                        });
                    }
                }
                item(ui, "Copy", shortcut(ShortcutAction::CopySelection));
                item(ui, "Cut", shortcut(ShortcutAction::CutSelection));
                item(ui, "Duplicate", toolbar(HudCommand::Duplicate));
                ui.separator();
                if self.selection.len() > 1 {
                    item(ui, "Group", toolbar(HudCommand::Group));
                }
                if target.is_some_and(|e| e.group.is_some()) {
                    item(ui, "Ungroup", toolbar(HudCommand::Ungroup));
                }
                item(ui, "Bring to front", toolbar(HudCommand::BringToFront));
                item(ui, "Send to back", toolbar(HudCommand::SendToBack));
                item(ui, "Lock", toolbar(HudCommand::ToggleLock));
                item(ui, "Delete", toolbar(HudCommand::Delete));
            }
            if !self.clipboard.is_empty() {
                ui.separator();
                item(ui, "Paste here", BoardCommand::PasteAt { at });
            }
        });
        if let Some(command) = rename.or(selected) {
            self.send(command);
        }
        if !response.context_menu_opened() {
            self.context_at = None;
        }
    }
}
