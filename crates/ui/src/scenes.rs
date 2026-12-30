//! Navigation is page-wide, even when individual presentations have separate paths.
use super::{
    BoardView, Chrome, DrawerTab, HudCommand,
    chrome::{glyph, minimap_height},
    icons::Icon,
};
use e6_editor::scenes::{Entry, Inventory, inventory};
use egui::{Align2, Context, FontId, Key, RichText, Sense, Ui, vec2};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum Filter {
    #[default]
    All,
    Frames,
    Triggers,
    Scripts,
    Issues,
}

#[derive(Default)]
pub(super) struct ScenePanel {
    filter: Filter,
    query: String,
}

pub(super) fn detail(item: &Entry, page: &Inventory) -> String {
    if item.hidden {
        return "Hidden on the board".into();
    }
    if let Some(message) = &item.issue {
        return message.clone();
    }
    let name = |id| {
        page.entries
            .iter()
            .find(|e| e.id == id)
            .map_or_else(|| format!("#{}", id.raw()), |e| e.name.clone())
    };
    let event = if item.event == "click" {
        item.source_frame
            .map_or_else(|| "Click".to_owned(), |id| format!("{} · Click", name(id)))
    } else {
        "Enter".to_owned()
    };
    let seconds = item.duration_ms as f32 / 1000.;
    if item.scripted {
        let end = if let Some(next) = item.next {
            format!(" → {}", name(next))
        } else if let Some(mode) = item.mode.filter(|m| *m != "once") {
            format!(" · {mode}")
        } else {
            format!(" · {} keys", item.keys)
        };
        format!("{event} · {seconds:.2}s{end}")
    } else if let Some(&target) = item.targets.last() {
        if item.event == "click" {
            format!("{event} → {}", name(target))
        } else {
            let count = item.targets.len();
            format!(
                "Enter · {seconds:.2}s · {count} move{}",
                if count == 1 { "" } else { "s" }
            )
        }
    } else {
        "Slide".into()
    }
}

fn row(
    ui: &mut Ui,
    item: &Entry,
    summary: &str,
    view: &BoardView<'_>,
    has_frame: bool,
    cmd: &mut HudCommand,
) -> bool {
    let mut edit = false;
    let selected = view.selection.contains(item.id);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        let (r, hit) = ui.allocate_exact_size(
            vec2((ui.available_width() - 98.).max(32.), 48.),
            Sense::click(),
        );
        if selected || hit.hovered() {
            ui.painter()
                .rect_filled(r, 6., ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let ink = ui.visuals().text_color();
        let tint = if item.issue.is_some() {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().selection.stroke.color
        };
        let tile = egui::Rect::from_center_size(r.left_center() + vec2(14., 0.), vec2(25., 24.));
        if let Some(index) = item.index {
            ui.painter()
                .rect_filled(tile, 5., tint.gamma_multiply(0.13));
            ui.painter().text(
                tile.center(),
                Align2::CENTER_CENTER,
                format!("{:02}", index + 1),
                FontId::monospace(12.),
                tint,
            );
        } else {
            let icon = if item.hidden {
                Icon::Visibility(false)
            } else if item.scripted {
                Icon::Timeline
            } else {
                Icon::Motion
            };
            super::icons::paint(ui.painter(), tile, icon, tint);
        }
        let p = ui
            .painter()
            .with_clip_rect(r.shrink(2.).intersect(ui.clip_rect()));
        let draw = |text: &str, y: f32, size: f32, color| {
            let mut job = egui::text::LayoutJob::simple_singleline(
                text.to_owned(),
                FontId::proportional(size),
                color,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - 37.).max(32.));
            p.galley(r.min + vec2(32., y), p.layout_job(job), color);
        };
        draw(&item.name, 5., 14., ink);
        draw(
            summary,
            25.,
            12.,
            if item.issue.is_some() {
                tint
            } else {
                ui.visuals().weak_text_color()
            },
        );
        let mut tooltip = format!("{} · #{}\n{}", item.name, item.id.raw(), summary);
        if item.scripted {
            tooltip.push_str(&format!("\n{} tracks · {} keys", item.tracks, item.keys));
        }
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !item.hidden, &item.name));
        let hit = hit.on_hover_text(tooltip);
        if !item.hidden
            && hit
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
        {
            *cmd = HudCommand::Focus(item.id);
        }
        if glyph(
            ui,
            Icon::Code,
            "View full scene and presentation source",
            false,
            30.,
        )
        .clicked()
        {
            *cmd = HudCommand::ViewSource(Some(item.id));
        }
        let editable = !view.read_only && !item.hidden && !item.locked && has_frame;
        ui.add_enabled_ui(editable, |ui| {
            if glyph(
                ui,
                Icon::Tool(super::Tool::Pen),
                if item.scripted {
                    "Edit script and keyframes"
                } else {
                    "Edit camera moves"
                },
                false,
                30.,
            )
            .clicked()
            {
                edit = true;
            }
        });
        ui.add_enabled_ui(!item.hidden && item.issue.is_none(), |ui| {
            if glyph(
                ui,
                Icon::Play,
                if item.event == "click" {
                    "Run trigger"
                } else {
                    "Play from scene"
                },
                false,
                30.,
            )
            .clicked()
            {
                *cmd = item.index.map_or(
                    HudCommand::PlayButton(item.id),
                    HudCommand::BeginPresentation,
                );
            }
        });
    });

    edit
}

impl Chrome {
    pub(super) fn scene_panel(
        &mut self,
        ctx: &Context,
        view: &BoardView<'_>,
        cmd: &mut HudCommand,
    ) {
        let size = ctx.content_rect().size();
        let width = (size.x - 52.).clamp(210., 318.);
        let reserve = if self.minimap {
            minimap_height(size.y) + 62.
        } else {
            0.
        };
        let height = (size.y - reserve - 295.).max(66.);
        let page = inventory(view.elements);
        if self.nature.is_none()
            && self.button_editor.is_none()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.panel = None;
            return;
        }
        let mut edit = None;
        let has_frame = page.entries.iter().any(|e| e.index.is_some());
        let new_trigger = if has_frame && !view.read_only && view.selection.len() == 1 {
            view.elements.iter().find(|e| {
                view.selection.contains(e.id)
                    && e.is_node()
                    && !e.locked
                    && !e.hidden
                    && e.script.is_empty()
                    && e.button.is_empty()
            })
        } else {
            None
        };
        let initial = egui::Rect::from_min_size(
            egui::pos2((size.x - width - 38.).max(8.), 68.),
            vec2(width + 26., (height + 160.).min(550.)),
        );
        self.scene_window.minimized = false;
        let result = self
            .scene_window
            .window(ctx, "Scenes", initial)
            .show(ctx, |ui| {
                ui.set_min_size(ui.available_size());
                let width = ui.available_width();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.strong(RichText::new("Scenes").size(17.))
                        .on_hover_text("Drag to move · Resize from any edge");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.scene_window.controls(ui, "scenes") || self.scene_window.minimized {
                            self.panel = None;
                        }
                        if !view.read_only
                            && glyph(ui, Icon::Templates, "Browse scene templates", false, 28.)
                                .clicked()
                        {
                            self.category = "Scenes";
                            self.template_search.clear();
                            self.panel = Some(DrawerTab::Library);
                        }
                        if size.x < 460. {
                            self.presentations(ui, 28.);
                        }
                        if let Some(source) = new_trigger
                            && glyph(ui, Icon::Plus, "Add trigger to selected object", false, 28.)
                                .clicked()
                        {
                            edit = Some(source.id);
                        }
                        if !view.read_only {
                            for (icon, label, fractal) in [
                                (
                                    Icon::Leaves,
                                    "Plant studio · Growth, flowers and wind",
                                    false,
                                ),
                                (Icon::Infinity, "Mandelbrot zoom", true),
                            ] {
                                if ui.available_width() >= 28.
                                    && glyph(ui, icon, label, false, 26.).clicked()
                                {
                                    self.nature = Some(crate::nature::Studio::new(
                                        fractal,
                                        self.reduced_motion || self.system_reduced_motion,
                                    ));
                                }
                            }
                        }
                        if page.issues > 0
                            && ui.available_width() >= 54.
                            && ui
                                .selectable_label(
                                    self.scenes.filter == Filter::Issues,
                                    RichText::new(format!(
                                        "{} issue{}",
                                        page.issues,
                                        if page.issues == 1 { "" } else { "s" }
                                    ))
                                    .color(ui.visuals().error_fg_color),
                                )
                                .clicked()
                        {
                            self.scenes.filter = if self.scenes.filter == Filter::Issues {
                                Filter::All
                            } else {
                                Filter::Issues
                            };
                        }
                        if ui.available_width() >= 32. {
                            super::tutorial::launch(ui, cmd);
                        }
                    });
                });
                if page.issues == 0 && self.scenes.filter == Filter::Issues {
                    self.scenes.filter = Filter::All;
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    for (kind, count, label) in [
                        (Filter::Frames, page.scenes, "Scenes"),
                        (Filter::Triggers, page.triggers, "Triggers"),
                        (Filter::Scripts, page.scripts, "Scripts"),
                    ] {
                        let on = self.scenes.filter == kind;
                        let (r, response) =
                            ui.allocate_exact_size(vec2((width - 6.) / 3., 46.), Sense::click());
                        let p = ui.painter();
                        p.rect_filled(
                            r,
                            6.,
                            if on {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().widgets.inactive.weak_bg_fill
                            },
                        );
                        let ink = if on {
                            ui.visuals().selection.stroke.color
                        } else {
                            ui.visuals().text_color()
                        };
                        p.text(
                            r.center() - vec2(0., 8.),
                            Align2::CENTER_CENTER,
                            count,
                            FontId::proportional(17.),
                            ink,
                        );
                        p.text(
                            r.center() + vec2(0., 10.),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::proportional(12.),
                            ink,
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, label)
                        });
                        if response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if on { "Show all" } else { label })
                            .clicked()
                        {
                            self.scenes.filter = if on { Filter::All } else { kind };
                        }
                    }
                });
                ui.add_space(3.);
                let mut submit = false;
                ui.horizontal(|ui| {
                    let id = egui::Id::unique("scene search");
                    submit = ui.memory(|m| m.has_focus(id))
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.scenes.query)
                            .id(id)
                            .hint_text("Find a scene or action")
                            .desired_width(width - 74.),
                    );
                    if submit {
                        field.surrender_focus();
                    }
                    if glyph(
                        ui,
                        Icon::Code,
                        "Code navigator · All workspace scenes and attachments",
                        false,
                        25.,
                    )
                    .clicked()
                    {
                        *cmd = HudCommand::WorkspaceSource;
                    }
                    if glyph(ui, Icon::Close, "Clear search and filters", false, 25.).clicked() {
                        self.scenes = ScenePanel::default();
                        field.surrender_focus();
                    }
                });
                ui.separator();
                let query = self.scenes.query.trim().to_lowercase();
                let rows: Vec<_> = page
                    .entries
                    .iter()
                    .filter(|item| match self.scenes.filter {
                        Filter::All => true,
                        Filter::Frames => item.event == "enter",
                        Filter::Triggers => item.triggered(),
                        Filter::Scripts => item.scripted,
                        Filter::Issues => item.issue.is_some(),
                    })
                    .filter(|item| {
                        query.is_empty()
                            || item.name.to_lowercase().contains(&query)
                            || detail(item, &page).to_lowercase().contains(&query)
                    })
                    .collect();
                if submit && let Some(item) = rows.iter().find(|e| !e.hidden) {
                    *cmd = HudCommand::Focus(item.id);
                }
                let height = ui.available_height().max(48.);
                if rows.is_empty() {
                    ui.add_space(12.);
                    ui.label(if page.entries.is_empty() {
                        "Add a frame or try a scene template."
                    } else {
                        "No matches. Clear the filters to see the whole page."
                    });
                    ui.add_space(12.);
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt(("scene rows", self.scenes.filter, query.is_empty()))
                        .max_height(height)
                        .auto_shrink([false, true])
                        .show_rows(ui, 48., rows.len(), |ui, range| {
                            for item in &rows[range] {
                                ui.push_id(item.id.raw(), |ui| {
                                    if row(ui, item, &detail(item, &page), view, has_frame, cmd) {
                                        edit = Some(item.id);
                                    }
                                });
                            }
                        });
                }
            });
        self.scene_window.capture(result);
        if matches!(cmd, HudCommand::Focus(_)) && (size.x < 700. || self.scene_window.maximized) {
            self.panel = None;
            self.scene_window.minimized = true;
        }
        if let Some(id) = edit
            && let Some(e) = view.elements.iter().find(|e| e.id == id)
        {
            self.edit_motion(e, view);
        }
    }
}
