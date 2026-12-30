//! Session-local workspace inspector. Nothing shown here is evaluated on display.
use crate::{BoardView, WorkAction, chrome::glyph, floating::Floating, icons::Icon};
use e6_scene::{Element, ElementId, appearance::Appearance};
use egui::{Color32, Context, RichText, Ui, vec2};
use std::collections::{BTreeSet, VecDeque};

const LIMIT: usize = 200;
const BYTES: usize = 64 * 1024;

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    #[default]
    Actions,
    Board,
    Script(ElementId),
    Shader(ElementId, Vec<usize>, bool, usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShapeSource {
    Drawing,
    Detailed,
    Existing,
}

struct Entry {
    kind: String,
    code: String,
    shape: Option<(ElementId, ShapeSource)>,
}

#[derive(Default, serde::Serialize)]
pub struct Workspace {
    pub open: bool,
    pub window: Floating,
    pub paused: bool,
    pub page: Page,
    #[serde(serialize_with = "count")]
    lines: VecDeque<Entry>,
    #[serde(skip)]
    hidden: BTreeSet<String>,
    #[serde(skip)]
    bytes: usize,
    #[serde(skip)]
    last: Option<String>,
    #[serde(skip)]
    pub error: Option<String>,
    #[serde(skip)]
    pub board: Option<(usize, String)>,
    #[serde(skip)]
    pub draft: Option<String>,
    #[serde(skip)]
    pub apply: bool,
    #[serde(skip)]
    confirm: bool,
}

// A board read reports availability without publishing the local transcript.
fn count<S: serde::Serializer>(lines: &VecDeque<Entry>, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_u64(lines.len() as u64)
}

impl Workspace {
    pub fn lines(&self) -> impl DoubleEndedIterator<Item = &str> + ExactSizeIterator {
        self.lines.iter().map(|line| line.code.as_str())
    }

    fn visible(&self) -> impl Iterator<Item = &str> {
        self.lines
            .iter()
            .filter(|line| !self.hidden.contains(&line.kind))
            .map(|line| line.code.as_str())
    }

    fn filter(&mut self, ui: &mut Ui) {
        let button = glyph(
            ui,
            Icon::Filter,
            "Filter commands · Hidden actions stay in the log",
            !self.hidden.is_empty(),
            28.,
        );
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(166.);
                ui.horizontal(|ui| {
                    ui.strong("Show commands");
                    if glyph(ui, Icon::Visibility(true), "Show all commands", false, 26.).clicked()
                    {
                        self.hidden.clear();
                    }
                });
                ui.separator();
                let mut kinds = self
                    .lines
                    .iter()
                    .map(|line| line.kind.clone())
                    .chain(self.hidden.iter().cloned())
                    .collect::<BTreeSet<_>>();
                kinds.remove("select");
                egui::ScrollArea::vertical()
                    .max_height(240.)
                    .show(ui, |ui| {
                        for kind in std::iter::once("select".to_owned()).chain(kinds) {
                            let mut show = !self.hidden.contains(&kind);
                            if ui
                                .checkbox(&mut show, RichText::new(format!("{kind}()")).monospace())
                                .changed()
                            {
                                if show {
                                    self.hidden.remove(&kind);
                                } else {
                                    self.hidden.insert(kind);
                                }
                            }
                        }
                    });
            });
    }

    pub fn shape_source(&self, id: ElementId) -> Option<ShapeSource> {
        self.lines.iter().find_map(|line| {
            let (owner, source) = line.shape?;
            (id == owner).then_some(source)
        })
    }

    pub fn finish_shape(&mut self, id: ElementId) {
        for entry in &mut self.lines {
            if entry.shape.is_some_and(|(owner, _)| id == owner) {
                entry.shape = None;
            }
        }
    }

    pub fn update_shape(&mut self, id: ElementId, source: ShapeSource, code: String) {
        self.record(code, None, Some((id, source)));
    }

    pub fn push(&mut self, line: String, key: Option<String>) {
        self.record(line, key, None);
    }

    fn record(
        &mut self,
        line: String,
        key: Option<String>,
        shape: Option<(ElementId, ShapeSource)>,
    ) {
        if self.paused {
            return;
        }
        if line.len() > BYTES {
            self.error =
                Some("Action exceeds 64 KiB. See Board JSON for the complete edit.".into());
            self.last = None;
            return;
        }
        // Keep the creation in its original position, before commands that use it.
        let replace = if let Some((id, _)) = shape {
            self.lines
                .iter()
                .position(|row| row.shape.is_some_and(|(owner, _)| id == owner))
        } else if key.is_some() && self.last == key {
            self.lines.len().checked_sub(1)
        } else {
            None
        };
        self.last = key;
        self.bytes += line.len();
        // Selection prefixes belong to the operation they make replayable.
        let call = line
            .rsplit_once('\n')
            .map_or(line.as_str(), |(_, call)| call);
        let kind = if let Some(raw) = call
            .strip_prefix("command(")
            .and_then(|s| s.strip_suffix(')'))
        {
            match serde_json::from_str::<serde_json::Value>(raw) {
                Ok(value) => value["op"].as_str().unwrap_or("command").to_owned(),
                Err(error) => {
                    self.error = Some(format!("Cannot classify action: {error}"));
                    "command".to_owned()
                }
            }
        } else {
            call.split_once('(')
                .map_or(call, |(name, _)| name)
                .to_owned()
        };
        let entry = Entry {
            kind,
            code: line,
            shape,
        };
        if let Some(index) = replace {
            self.bytes -= self.lines[index].code.len();
            self.lines[index] = entry;
        } else {
            self.lines.push_back(entry);
        }
        while self.lines.len() > LIMIT || self.bytes + self.lines.len().saturating_sub(1) > BYTES {
            if let Some(old) = self.lines.pop_front() {
                self.bytes -= old.code.len()
            }
        }
    }

    pub fn needs_board(&self) -> bool {
        self.open && self.page == Page::Board && self.draft.is_none()
    }
    pub(crate) fn button(&mut self, ui: &mut Ui, size: f32) -> bool {
        if glyph(
            ui,
            Icon::Code,
            if self.window.minimized {
                "Restore workspace code"
            } else {
                "Actions log · Workspace code"
            },
            self.open || self.window.minimized,
            size,
        )
        .clicked()
        {
            self.open = !self.open;
            self.window.minimized = false;
            return true;
        }
        false
    }

    pub(crate) fn show(
        &mut self,
        ctx: &Context,
        view: &BoardView<'_>,
        action: &mut Option<WorkAction>,
    ) {
        if !self.open {
            return;
        }
        let initial = egui::Rect::from_min_size(egui::pos2(82., 130.), vec2(472., 365.));
        let result = self
            .window
            .window(ctx, "Workspace code", initial)
            .show(ctx, |ui| {
                ui.set_min_size(ui.available_size());
                self.window.header(
                    ui,
                    if self.page == Page::Actions {
                        "Actions log"
                    } else {
                        "Workspace code"
                    },
                    &mut self.open,
                );
                if let Some(message) = &self.error {
                    ui.colored_label(ui.visuals().error_fg_color, message);
                }
                if self.draft.is_some() {
                    self.edit(ui);
                    return;
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    let width = (ui.available_width()
                        - if self.page == Page::Actions {
                            133.
                        } else if matches!(self.page, Page::Script(_)) {
                            103.
                        } else {
                            72.
                        })
                    .max(110.);
                    let title = match &self.page {
                        Page::Actions => "Actions".to_owned(),
                        Page::Board => "Board JSON".to_owned(),
                        Page::Script(id) => format!("Scene · {}", id.raw()),
                        Page::Shader(id, _, line, index) => format!(
                            "{} · {} / {}",
                            if *line { "Line" } else { "Fill" },
                            id.raw(),
                            index + 1
                        ),
                    };
                    egui::ComboBox::from_id_salt("workspace source")
                        .width(width)
                        .selected_text(title)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.page, Page::Actions, "Actions");
                            ui.selectable_value(&mut self.page, Page::Board, "Board JSON");
                            for e in view.elements {
                                if !e.script.is_empty() {
                                    ui.selectable_value(
                                        &mut self.page,
                                        Page::Script(e.id),
                                        format!("Scene · {}", e.reference()),
                                    );
                                }
                                if let Some(paint) = &e.appearance {
                                    self.layers(ui, e, paint, &mut vec![]);
                                }
                            }
                        });
                    if self.page == Page::Actions {
                        self.filter(ui);
                        let (icon, label) = if self.paused {
                            (Icon::Play, "Resume logging")
                        } else {
                            (Icon::Pause, "Pause logging")
                        };
                        if glyph(ui, icon, label, self.paused, 28.).clicked() {
                            self.paused = !self.paused;
                            self.last = None;
                        }
                        if glyph(ui, Icon::Trash, "Clear actions", false, 28.).clicked() {
                            self.lines.clear();
                            self.last = None;
                            self.bytes = 0;
                            self.error = None;
                        }
                        if glyph(ui, Icon::Duplicate, "Copy visible actions", false, 28.).clicked()
                        {
                            ui.ctx()
                                .copy_text(self.visible().collect::<Vec<_>>().join("\n"));
                        }
                    } else if let Some((source, edit)) = self.source(view.elements) {
                        if let Page::Script(id) = self.page
                            && glyph(
                                ui,
                                Icon::Code,
                                "View full scene and presentation source",
                                false,
                                28.,
                            )
                            .clicked()
                        {
                            *action = Some(WorkAction::Source(id));
                        }
                        if glyph(ui, Icon::Duplicate, "Copy source", false, 28.).clicked() {
                            ui.ctx().copy_text(source.to_owned());
                        }
                        if (edit.is_some() || !view.in_room)
                            && glyph(ui, Icon::Tool(crate::Tool::Pen), "Edit source", false, 28.)
                                .clicked()
                        {
                            if let Some(edit) = edit {
                                *action = Some(edit);
                                self.open = false;
                            } else {
                                self.draft = Some(source.to_owned());
                            }
                        }
                    }
                });
                if self.page == Page::Actions {
                    if self.hidden.is_empty() {
                        ui.weak(if self.paused {
                            "Logging paused"
                        } else {
                            "Read only · Copy an action and paste it into a REPL"
                        });
                    } else {
                        ui.weak(format!(
                            "{} · Showing {} of {} actions",
                            if self.paused { "Paused" } else { "Filtered" },
                            self.visible().count(),
                            self.lines.len()
                        ));
                    }
                }
                egui::Frame::new()
                    .fill(Color32::from_rgb(31, 34, 52))
                    .corner_radius(8.)
                    .inner_margin(8.)
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ui.visuals_mut().override_text_color =
                            Some(Color32::from_rgb(195, 202, 234));
                        ui.visuals_mut().widgets.hovered.weak_bg_fill =
                            Color32::from_rgb(60, 64, 96);
                        ui.spacing_mut().item_spacing.y = 3.;
                        if self.page == Page::Actions {
                            self.actions(ui);
                        } else if let Some((text, _)) = self.source(view.elements) {
                            let lines: Vec<_> = text.lines().collect();
                            egui::ScrollArea::both()
                                .id_salt("workspace source text")
                                .show_rows(ui, 18., lines.len(), |ui, range| {
                                    for i in range {
                                        ui.label(
                                            egui::RichText::new(lines[i])
                                                .monospace()
                                                .color(Color32::WHITE),
                                        );
                                    }
                                });
                        } else {
                            ui.label(
                                RichText::new(if self.page == Page::Board {
                                    "Reading board…"
                                } else {
                                    "Source removed. Choose another source."
                                })
                                .color(Color32::WHITE),
                            );
                        }
                    });
            });
        self.window.capture(result);
    }

    fn layers(&mut self, ui: &mut Ui, e: &Element, paint: &Appearance, path: &mut Vec<usize>) {
        for (line, layers) in [(false, &paint.layers), (true, &paint.line_layers)] {
            for (index, layer) in layers.iter().enumerate() {
                let kind = if line { "Line" } else { "Fill" };
                ui.selectable_value(
                    &mut self.page,
                    Page::Shader(e.id, path.clone(), line, index),
                    format!("{kind} · {} · {}", e.reference(), layer.name),
                );
            }
        }
        if let Some(c) = &paint.compound {
            for (i, p) in c.operands.iter().enumerate() {
                path.push(i);
                self.layers(ui, e, &p.appearance, path);
                path.pop();
            }
        }
    }

    pub(crate) fn source<'a>(&'a self, es: &'a [Element]) -> Option<(&'a str, Option<WorkAction>)> {
        match &self.page {
            Page::Actions => None,
            Page::Board => Some((&self.board.as_ref()?.1, None)),
            Page::Script(id) => {
                let e = es.iter().find(|e| e.id == *id && !e.script.is_empty())?;
                Some((
                    &e.script,
                    Some(WorkAction::Motion {
                        id: *id,
                        code: true,
                    }),
                ))
            }
            Page::Shader(id, operand, line, index) => {
                let mut paint = es.iter().find(|e| e.id == *id)?.appearance.as_deref()?;
                for i in operand {
                    paint = &paint.compound.as_ref()?.operands.get(*i)?.appearance
                }
                let layers = if *line {
                    &paint.line_layers
                } else {
                    &paint.layers
                };
                Some((
                    &layers.get(*index)?.source,
                    Some(WorkAction::Paint {
                        id: *id,
                        line: *line,
                        index: *index,
                        operand: operand.clone(),
                    }),
                ))
            }
        }
    }

    fn actions(&self, ui: &mut Ui) {
        let visible = self.visible().collect::<Vec<_>>();
        if visible.is_empty() {
            ui.label(if self.lines.is_empty() {
                "Draw, move or style a shape to see its code here."
            } else {
                "All actions hidden. Use the filter to show commands."
            });
        }
        egui::ScrollArea::both()
            .id_salt("actions log")
            .stick_to_bottom(true)
            .show_rows(ui, 26., visible.len(), |ui, range| {
                for &line in &visible[range] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.;
                        if glyph(ui, Icon::Duplicate, "Copy action", false, 26.).clicked() {
                            ui.ctx().copy_text(line.to_owned());
                        }
                        ui.label(
                            RichText::new(">")
                                .monospace()
                                .strong()
                                .color(Color32::from_rgb(143, 156, 255)),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(line.replace('\n', "; "))
                                    .monospace()
                                    .color(Color32::from_rgb(176, 238, 218)),
                            )
                            .extend(),
                        );
                    });
                }
            });
    }

    fn edit(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if glyph(ui, Icon::Close, "Discard draft", false, 28.).clicked() {
                self.draft = None;
                self.confirm = false;
                self.error = None;
            }
            if self.confirm {
                ui.add_sized(
                    [ui.available_width() - 42., 36.],
                    egui::Label::new("Replace board? Undo history and tabs will reset.").wrap(),
                );
                if glyph(
                    ui,
                    Icon::Next,
                    "Replace local board and reset undo",
                    false,
                    28.,
                )
                .clicked()
                {
                    self.apply = true;
                    self.confirm = false;
                }
            } else {
                if glyph(ui, Icon::Play, "Review board replacement", false, 28.).clicked() {
                    self.confirm = true;
                }
                ui.strong("Board JSON · Draft");
            }
        });
        if let Some(draft) = &mut self.draft {
            egui::ScrollArea::both().show(ui, |ui| {
                if ui
                    .add(
                        egui::TextEdit::multiline(draft)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    self.confirm = false;
                    self.error = None;
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_keep_existing_and_future_entries_and_shape_updates() -> Result<(), String> {
        let mut log = Workspace::default();
        let id = ElementId::from_raw(1);
        log.update_shape(id, ShapeSource::Drawing, "rect(0,0,10,10)".into());
        log.push("select(1)".into(), None);
        log.hidden.extend(["select".into(), "rect".into()]);
        log.push(r#"command({"op":"select","ids":[]})"#.into(), None);
        log.update_shape(id, ShapeSource::Drawing, "rect(2,2,10,10)".into());
        log.push("select(1)\nrotate(15)".into(), None);
        assert_eq!(log.visible().collect::<Vec<_>>(), ["select(1)\nrotate(15)"]);
        assert_eq!(log.lines().len(), 4);
        log.hidden.clear();
        assert_eq!(
            log.visible().next().ok_or("Missing creation")?,
            "rect(2,2,10,10)"
        );
        assert!(log.lines().eq(log.visible()));
        Ok(())
    }
}
