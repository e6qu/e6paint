//! Board-wide discovery shares scene analysis with remote clients.
use super::{
    chrome::{bar, glyph},
    icons::Icon,
    *,
};
use e6_editor::scenes::{Entry, Inventory, ShaderEntry, ShaderKind, work_area};
use egui::{Align2, Context, vec2};

pub enum WorkAction {
    Source(ElementId),
    Plant(e6_editor::botany::Recipe),
    Mandelbrot,
    Project(crate::projects::Kind),
    EditProject(ElementId),
    Presentation,
    Animation,
    Shader(Option<ElementId>),
    Paint {
        id: ElementId,
        line: bool,
        operand: Vec<usize>,
        index: usize,
    },
    Motion {
        id: ElementId,
        code: bool,
    },
}

#[derive(Default)]
pub(super) struct Browser {
    query: String,
    category: Option<usize>,
}

struct Item<'a> {
    id: ElementId,
    name: &'a str,
    detail: String,
    hidden: bool,
    edit: Option<WorkAction>,
    play: Option<HudCommand>,
}

impl<'a> Item<'a> {
    fn deck(deck: &'a e6_editor::decks::Deck, page: &Inventory) -> Option<Self> {
        let first = deck
            .slides
            .iter()
            .find_map(|id| page.entries.iter().find(|e| e.id == *id && !e.hidden));
        let n = deck.slides.len();
        let mut detail = format!("{n} slide{}", if n == 1 { "" } else { "s" });
        if first.is_none() {
            detail.push_str(" · Hidden");
        }
        Some(Self {
            id: first.map_or(*deck.slides.first()?, |e| e.id),
            name: &deck.name,
            detail,
            hidden: first.is_none(),
            edit: None,
            play: first
                .and_then(|e| e.index)
                .map(HudCommand::BeginPresentation),
        })
    }

    fn animation(e: &'a Entry, page: &Inventory) -> Self {
        let mut detail = format!("{} · {}", e.reference, super::scenes::detail(e, page));
        if e.locked {
            detail.push_str(" · Locked");
        }
        Self {
            id: e.id,
            name: &e.name,
            detail,
            hidden: e.hidden,
            edit: (!e.locked).then_some(WorkAction::Motion {
                id: e.id,
                code: false,
            }),
            play: e.issue.is_none().then(|| {
                e.index
                    .map_or(HudCommand::PlayButton(e.id), HudCommand::BeginPresentation)
            }),
        }
    }

    fn shader(e: &'a ShaderEntry) -> Self {
        let kind = match e.kind {
            ShaderKind::Fill => "Fill",
            ShaderKind::Line => "Line",
            ShaderKind::Timeline => "Timeline",
        };
        let mut detail = format!("{kind} · {}", e.reference);
        let edit = if e.kind == ShaderKind::Timeline {
            detail.push_str(&format!(" → #{} · {} ms", e.target.raw(), e.start_ms));
            WorkAction::Motion {
                id: e.id,
                code: true,
            }
        } else {
            if !e.operand.is_empty() {
                detail.push_str(&format!(" · Part {:?}", e.operand));
            }
            WorkAction::Paint {
                id: e.id,
                line: e.kind == ShaderKind::Line,
                operand: e.operand.clone(),
                index: e.index,
            }
        };
        for (on, label) in [
            (e.gradient.is_some(), "Gradient"),
            (!e.enabled, "Off"),
            (e.hidden, "Hidden"),
            (e.locked, "Locked"),
        ] {
            if on {
                detail.push_str(" · ");
                detail.push_str(label);
            }
        }
        Self {
            id: e.id,
            name: &e.name,
            detail,
            hidden: e.hidden,
            edit: (!e.locked).then_some(edit),
            play: None,
        }
    }

    fn pick(&self, ui: &mut egui::Ui, width: f32, selected: bool) -> bool {
        let (r, hit) = ui.allocate_exact_size(vec2(width, 48.), egui::Sense::click());
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        if selected || hit.hovered() || hit.has_focus() {
            p.rect_filled(
                r,
                6.,
                if selected {
                    ui.visuals().selection.bg_fill
                } else {
                    ui.visuals().widgets.hovered.weak_bg_fill
                },
            );
        }
        for (text, y, size, ink) in [
            (self.name, 5., 14., ui.visuals().text_color()),
            (
                self.detail.as_str(),
                25.,
                12.,
                ui.visuals().weak_text_color(),
            ),
        ] {
            let mut job = egui::text::LayoutJob::simple_singleline(
                text.to_owned(),
                egui::FontId::proportional(size),
                ink,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(width - 12.);
            p.galley(r.min + vec2(6., y), p.layout_job(job), ink);
        }
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !self.hidden, self.name));
        let hit = hit.on_hover_text(format!(
            "{} · #{}\n{}",
            self.name,
            self.id.raw(),
            self.detail
        ));
        !self.hidden
            && hit
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
    }
}

impl Chrome {
    pub(super) fn work_button(
        &mut self,
        ctx: &Context,
        view: &BoardView<'_>,
        cmd: &mut HudCommand,
    ) {
        let size = ctx.content_rect().size();
        if compact_landscape(size) {
            return;
        }
        bar(
            ctx,
            "work area entry",
            Align2::LEFT_BOTTOM,
            vec2(12., -12.),
            |ui| {
                ui.horizontal(|ui| {
                    let label = if view.read_only {
                        "Work area"
                    } else if size.x < 540. {
                        "+ Create"
                    } else {
                        "+ Create & browse"
                    };
                    if glyph(
                        ui,
                        Icon::Work,
                        label,
                        self.panel == Some(DrawerTab::WorkArea),
                        36.,
                    )
                    .on_hover_text("Presentations, animations, shaders, boards and diagrams")
                    .clicked()
                    {
                        self.toggle(DrawerTab::WorkArea);
                    }
                    if !view.read_only {
                        super::chrome::merge_button(ui, view, cmd);
                    }
                });
            },
        );
    }

    pub(super) fn work_panel(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) {
        let size = ctx.content_rect().size();
        let width = (size.x - 52.).clamp(225., 318.);
        if self.button_editor.is_none()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.panel = None;
            return;
        }
        let (page, shaders) = work_area(view.elements);
        let projects = view.elements.iter().filter(|e| e.project.is_some());
        let counts = [
            self.decks.len(),
            page.triggers,
            shaders.len(),
            projects.clone().count(),
        ];
        let labels = ["Presentations", "Animations", "Shaders", "Projects"];
        let mut next = None;
        let mut action = None;
        let minimap = self.minimap;
        let browser = &mut self.browser;
        bar(ctx, "work area", Align2::RIGHT_TOP, vec2(-12., 68.), |ui| {
            ui.set_width(width);
            ui.set_max_height((size.y - 145.).max(142.));
            ui.spacing_mut().item_spacing.y = 6.;
            ui.horizontal(|ui| {
                ui.heading("Work area");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glyph(ui, Icon::Close, "Close work area", false, 30.).clicked() {
                        next = Some(None);
                    }
                    if ui.button("Scenes").clicked() {
                        next = Some(Some(DrawerTab::Scenes));
                    }
                    if !view.read_only && width >= 285. && ui.button("Templates").clicked() {
                        next = Some(Some(DrawerTab::Library));
                    }
                });
            });
            let reserve = if minimap {
                super::chrome::minimap_height(size.y) + 62.
            } else {
                0.
            };
            egui::ScrollArea::vertical()
                .id_salt("work list")
                .max_height((size.y - 190. - reserve).max(95.))
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().button_padding.x = 6.;
                    if !view.read_only {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.;
                            for (label, hint, start) in [
                                (
                                    "+ Presentation",
                                    "Start with one blank slide",
                                    WorkAction::Presentation,
                                ),
                                (
                                    "+ Animation",
                                    "Open a moving object on its own stage",
                                    WorkAction::Animation,
                                ),
                                (
                                    "+ Shader",
                                    "Paint a new rectangle",
                                    WorkAction::Shader(None),
                                ),
                                (
                                    "+ Agile board",
                                    "Manage columns, cards and types",
                                    WorkAction::Project(crate::projects::Kind::Agile),
                                ),
                                (
                                    "+ Mermaid",
                                    "Generate a diagram from source",
                                    WorkAction::Project(crate::projects::Kind::Mermaid),
                                ),
                                (
                                    "+ BPMN",
                                    "Edit process XML",
                                    WorkAction::Project(crate::projects::Kind::Bpmn),
                                ),
                                (
                                    "+ Gantt",
                                    "Plan tasks and inspect the critical path",
                                    WorkAction::Project(crate::projects::Kind::Gantt),
                                ),
                                (
                                    "+ DAG",
                                    "Build a dependency graph",
                                    WorkAction::Project(crate::projects::Kind::Dag),
                                ),
                            ] {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(label)
                                                .color(ui.visuals().text_color()),
                                        )
                                        .fill(ui.visuals().selection.bg_fill)
                                        .min_size(vec2(0., 34.)),
                                    )
                                    .on_hover_text(hint)
                                    .clicked()
                                {
                                    action = Some(start);
                                }
                            }
                        });
                        if size.x < 600. {
                            ui.horizontal(|ui| {
                                if glyph(ui, Icon::Macro(false), "Macros", false, 26.).clicked() {
                                    self.macros.action = Some(crate::macros::Action::Open);
                                    next = Some(None);
                                }
                                if self.macros.console.button(ui, 26.)
                                    || self.workspace.button(ui, 26.)
                                {
                                    next = Some(None);
                                }
                            });
                        }
                        if view.selection.len() == 1
                            && let Some(shape) = view.elements.iter().find(|e| {
                                view.selection.contains(e.id)
                                    && !e.hidden
                                    && !e.locked
                                    && e6_scene::appearance::Appearance::accepts(e)
                            })
                            && ui.button("Add shader to selected shape").clicked()
                        {
                            action = Some(WorkAction::Shader(Some(shape.id)));
                        }
                    }
                    let mut submit = false;
                    ui.horizontal(|ui| {
                        let id = ui.make_persistent_id("work search");
                        submit = ui.memory(|m| m.has_focus(id))
                            && ui.input_mut(|input| {
                                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                            });
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut browser.query)
                                .id(id)
                                .hint_text("Find by name or @reference")
                                .desired_width(width - 40.),
                        );
                        if submit {
                            field.surrender_focus();
                        }
                        if glyph(ui, Icon::Close, "Clear search and filters", false, 28.).clicked()
                        {
                            *browser = Browser::default();
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.;
                        ui.selectable_value(&mut browser.category, None, "All");
                        for (i, label) in labels.iter().enumerate() {
                            ui.selectable_value(&mut browser.category, Some(i), *label);
                        }
                    });
                    let query = browser.query.trim().to_lowercase();
                    let mut found = false;
                    for i in 0..counts.len() {
                        if browser.category.is_some_and(|cat| cat != i) {
                            continue;
                        }
                        ui.separator();
                        ui.strong(format!("{}   {}", labels[i], counts[i]));
                        if counts[i] == 0 {
                            ui.weak(
                                [
                                    "No decks yet.",
                                    "No slide or button actions yet.",
                                    "No shape or timeline shaders yet.",
                                    "No agile boards or diagrams yet.",
                                ][i],
                            );
                        }
                        let row = |item: Item<'_>| {
                            if !query.is_empty()
                                && !item.name.to_lowercase().contains(&query)
                                && !item.detail.to_lowercase().contains(&query)
                            {
                                return;
                            }
                            found = true;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.;
                                if item.pick(
                                    ui,
                                    width - if i < 2 { 121. } else { 88. },
                                    view.selection.contains(item.id),
                                ) || (submit && !item.hidden)
                                {
                                    *cmd = HudCommand::Focus(item.id);
                                    submit = false;
                                }
                                if item.hidden {
                                    return;
                                }
                                if i < 2
                                    && glyph(
                                        ui,
                                        Icon::Code,
                                        "View full source by slide",
                                        false,
                                        30.,
                                    )
                                    .clicked()
                                {
                                    *cmd = HudCommand::ViewSource(Some(item.id));
                                }
                                if i == 0 {
                                    if ui.button("Open").clicked() {
                                        next = Some(Some(DrawerTab::Presentations));
                                        *cmd = HudCommand::Focus(item.id);
                                    }
                                } else if !view.read_only
                                    && let Some(edit) = item.edit
                                    && ui.button("Edit").clicked()
                                {
                                    action = Some(edit);
                                }
                                if let Some(play) = item.play
                                    && glyph(ui, Icon::Play, "Play", false, 30.).clicked()
                                {
                                    *cmd = play;
                                }
                            });
                        };
                        match i {
                            0 => self
                                .decks
                                .iter()
                                .filter_map(|deck| Item::deck(deck, &page))
                                .for_each(row),
                            1 => page
                                .entries
                                .iter()
                                .filter(|e| e.triggered())
                                .map(|e| Item::animation(e, &page))
                                .for_each(row),
                            2 => shaders.iter().map(Item::shader).for_each(row),
                            _ => projects
                                .clone()
                                .filter_map(|e| {
                                    e.project.as_ref().map(|p| Item {
                                        id: e.id,
                                        name: &e.text,
                                        hidden: e.hidden,
                                        detail: format!(
                                            "{} · {} parts",
                                            p.family,
                                            p.original.len()
                                        ),
                                        edit: (!e.locked).then_some(WorkAction::EditProject(e.id)),
                                        play: None,
                                    })
                                })
                                .for_each(row),
                        }
                    }
                    if !found && !query.is_empty() {
                        ui.label("No matches. Clear the search to see all items.");
                    }
                });
        });
        if let Some(panel) = next {
            self.panel = panel;
        } else if matches!(cmd, HudCommand::Focus(_)) && size.x < 700. {
            self.panel = None;
        }
        if action.is_some() {
            self.work_action = action;
            self.browser = Browser::default();
        }
    }
}
