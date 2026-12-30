//! A spatial navigator doubles as the slide arranger. Changes to geometry
//! dispatch once at pointer release, keeping a drag one undoable operation.
use super::{
    chrome::{glyph, minimap_height, surface},
    icons::Icon,
    *,
};
use e6_editor::{
    catalog::{inside, story_key},
    decks::{Action, Deck, Placement},
};
use e6_scene::{Point, PortalScene, PresentationPlayback};
use egui::{Align2, Color32, Context, FontId, Rect, Sense, Stroke, Ui, vec2};

#[derive(Default)]
pub(super) struct Navigator {
    current: Option<ElementId>,
    layers: bool,
    pub(super) rename: Option<(ElementId, bool, String)>,
    drag: Option<(ElementId, egui::Pos2)>,
}

fn map(
    ui: &mut Ui,
    frames: &[&Element],
    deck: &Deck,
    current: ElementId,
    view: &BoardView<'_>,
    drag: &mut Option<(ElementId, egui::Pos2)>,
    cmd: &mut HudCommand,
) -> Option<Action> {
    let edit = !view.read_only;
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 132.), Sense::click_and_drag());
    let b = deck.bounds;
    let k = ((r.width() - 36.) / b.size().width).min((r.height() - 28.) / b.size().height);
    let project = |p: Point| r.center() + vec2(p.x - b.center().x, p.y - b.center().y) * k;
    let rect = |e: &Element| Rect::from_min_max(project(e.bounds.min), project(e.bounds.max));
    let target = |pos: egui::Pos2| {
        frames
            .iter()
            .copied()
            .filter(|e| rect(e).expand(2.).contains(pos))
            .min_by(|a, b| rect(a).area().total_cmp(&rect(b).area()))
    };
    if response.drag_started() && edit {
        *drag = ui
            .input(|i| i.pointer.press_origin())
            .and_then(|pos| target(pos).filter(|e| !e.locked).map(|e| (e.id, pos)));
    }
    let delta = ui
        .input(|i| drag.map(|(_, start)| start).zip(i.pointer.interact_pos()))
        .map_or(egui::Vec2::ZERO, |(a, b)| b - a);
    let moving = frames
        .iter()
        .find(|f| Some(f.id) == drag.map(|(id, _)| id))
        .copied();
    let paper = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    paper.rect_filled(r, 8., Color32::from_rgb(26, 32, 55));
    let mint = Color32::from_rgb(106, 234, 203);
    let blue = Color32::from_rgb(153, 170, 247);
    let pos = |e: &Element| {
        if moving.is_some_and(|f| e.id == f.id || inside(f.bounds, e.bounds)) {
            rect(e).translate(delta)
        } else {
            rect(e)
        }
    };
    for pair in frames.windows(2) {
        paper.line_segment(
            [pos(pair[0]).center(), pos(pair[1]).center()],
            Stroke::new(1.5, blue.gamma_multiply(0.7)),
        );
    }
    let offsets = frames
        .iter()
        .map(|e| {
            (
                format!("el_{}", e.id.raw()),
                (pos(e), pos(e).min - rect(e).min),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    for e in view.elements {
        if let Some((tile, offset)) = e.frame.as_ref().and_then(|tag| offsets.get(tag)) {
            let p = paper.with_clip_rect(tile.intersect(paper.clip_rect()));
            crate::gallery::preview_element(&p, e, k, &|p| project(p) + *offset);
        }
    }
    let mut order = frames.iter().enumerate().collect::<Vec<_>>();
    order.sort_by(|(_, a), (_, b)| rect(b).area().total_cmp(&rect(a).area()));
    for (i, e) in order {
        let active = e.id == current;
        let ink = if e.hidden {
            Color32::GRAY
        } else if active {
            mint
        } else {
            blue
        };
        let tile = pos(e);
        paper.rect(
            tile,
            3.,
            ink.gamma_multiply(if active { 0.20 } else { 0.09 }),
            Stroke::new(if active { 2. } else { 1. }, ink),
            egui::StrokeKind::Inside,
        );
        if tile.width() >= 18. && tile.height() >= 14. {
            let at = tile.min + vec2(10., 9.);
            paper.rect_filled(Rect::from_center_size(at, vec2(18., 15.)), 3., ink);
            paper.text(
                at,
                Align2::CENTER_CENTER,
                (i + 1).to_string(),
                FontId::monospace(11.),
                Color32::from_rgb(21, 27, 51),
            );
        }
    }
    if response.drag_stopped() {
        *drag = None;
        if let Some(e) = moving {
            let origin = Point::new(e.bounds.min.x + delta.x / k, e.bounds.min.y + delta.y / k);
            return Some(Action::Move {
                slide: e.id,
                origin,
                whole: false,
            });
        }
    }
    if let Some(e) = response.hover_pos().and_then(target) {
        if response.clicked() && !e.hidden {
            *cmd = HudCommand::Focus(e.id);
        }
        response
            .on_hover_cursor(if edit && !e.locked {
                egui::CursorIcon::Grab
            } else {
                egui::CursorIcon::PointingHand
            })
            .on_hover_text(layer_name(e));
    }
    None
}

fn play(cmd: &mut HudCommand, view: &BoardView<'_>, id: ElementId) {
    let mut frames: Vec<_> = view
        .elements
        .iter()
        .filter(|e| e.kind == ElementKind::Frame && !e.hidden)
        .collect();
    frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
    if let Some(i) = frames.iter().position(|f| f.id == id) {
        *cmd = HudCommand::BeginPresentation(i);
    }
}

impl Chrome {
    pub(super) fn presentations(&mut self, ui: &mut Ui, side: f32) {
        if glyph(
            ui,
            Icon::Deck,
            "Presentations",
            self.panel == Some(DrawerTab::Presentations),
            side,
        )
        .clicked()
        {
            self.toggle(DrawerTab::Presentations);
        }
    }
    pub(super) fn deck_panel(&mut self, ctx: &Context, view: &BoardView<'_>, cmd: &mut HudCommand) {
        let size = ctx.content_rect().size();
        let w = (size.x - 52.).clamp(245., 318.);
        let reserve = if self.minimap {
            minimap_height(size.y) + 62.
        } else {
            0.
        };
        let h = (size.y - reserve - 178.).max(156.);
        if self.button_editor.is_none()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if self.navigator.rename.take().is_none() {
                self.panel = None;
            }
            return;
        }
        let edit = !view.read_only;
        let mut launch = None;
        let mut animate = None;
        let mut next = None;
        let nav = &mut self.navigator;
        let selected = view.elements.iter().find(|e| view.selection.contains(e.id));
        let frame = selected.and_then(|e| {
            view.elements.iter().find(|f| {
                f.kind == ElementKind::Frame
                    && (f.id == e.id || e.frame.as_ref() == Some(&format!("el_{}", f.id.raw())))
            })
        });
        let current = frame
            .filter(|f| story_key(f).is_some())
            .map(|e| e.id)
            .or(nav.current);
        let deck = self
            .decks
            .iter()
            .find(|d| current.is_some_and(|id| d.slides.contains(&id)))
            .or_else(|| self.decks.first());
        let selected_frames = !view.selection.is_empty()
            && view
                .elements
                .iter()
                .filter(|e| view.selection.contains(e.id))
                .all(|e| {
                    e.kind == ElementKind::Frame && !e.hidden && !e.locked && story_key(e).is_none()
                });
        egui::Area::new(egui::Id::unique("presentation navigator"))
            .anchor(Align2::RIGHT_TOP, vec2(-12., 68.))
            .default_size(vec2(w + 24., h + 24.))
            .show(ctx, |ui| {
                surface(ctx, 12).show(ui, |ui| {
                    ui.set_width(w);
                    ui.set_max_height(h);
                    ui.horizontal(|ui| {
                        ui.strong(egui::RichText::new("Presentations").size(17.));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if glyph(ui, Icon::Close, "Close presentations", false, 28.).clicked() {
                                next = Some(None);
                            }
                            if edit
                                && glyph(ui, Icon::Plus, "New presentation", false, 28.).clicked()
                            {
                                self.deck_action = Some(Action::Create {
                                    name: None,
                                    origin: None,
                                });
                                nav.layers = false;
                            }
                            if edit
                                && glyph(ui, Icon::Templates, "Presentation templates", false, 28.)
                                    .clicked()
                            {
                                self.category = "Presentations";
                                self.template_search.clear();
                                next = Some(Some(DrawerTab::Library));
                            }
                            if glyph(ui, Icon::Scenes, "All scenes and triggers", false, 28.)
                                .clicked()
                            {
                                next = Some(Some(DrawerTab::Scenes));
                            }
                        });
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("deck contents")
                        .max_height(h - 30.)
                        .show(ui, |ui| {
                            ui.set_width(w);
                            if edit
                                && selected_frames
                                && ui.button("Create from selected frames").clicked()
                            {
                                *cmd = HudCommand::CreatePresentation;
                            }
                            let Some(deck) = deck else {
                                ui.add_space(10.);
                                ui.label(if edit {
                                    "Start with a blank slide, a template or selected frames."
                                } else {
                                    "This board has no presentations yet."
                                });
                                ui.add_space(8.);
                                if edit
                                    && glyph(ui, Icon::Deck, "Start with a blank slide", true, 42.)
                                        .clicked()
                                {
                                    self.deck_action = Some(Action::Create {
                                        name: None,
                                        origin: None,
                                    });
                                }
                                return;
                            };
                            let frames: Vec<_> = deck
                                .slides
                                .iter()
                                .filter_map(|id| view.elements.iter().find(|e| e.id == *id))
                                .collect();
                            let Some(&first) = frames.first() else { return };
                            let active = frames
                                .iter()
                                .find(|e| Some(e.id) == current)
                                .copied()
                                .unwrap_or(first);
                            let slide = active.id;
                            nav.current = Some(slide);
                            let author = edit && !active.locked;
                            ui.horizontal(|ui| {
                                super::chrome::artwork_menu(
                                    ui,
                                    "Export presentation",
                                    ArtworkTarget::Presentation(slide),
                                    cmd,
                                );
                                if !active.hidden {
                                    super::chrome::artwork_menu(
                                        ui,
                                        "Export slide",
                                        ArtworkTarget::Scene(slide),
                                        cmd,
                                    );
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.;
                                egui::ComboBox::from_id_salt("deck chooser")
                                    .width(w - if author { 131. } else { 100. })
                                    .truncate()
                                    .selected_text(&deck.name)
                                    .show_ui(ui, |ui| {
                                        for d in &self.decks {
                                            if ui
                                                .selectable_label(
                                                    d.key == deck.key,
                                                    format!("{}   ·   {}", d.name, d.slides.len()),
                                                )
                                                .clicked()
                                            {
                                                if let Some(id) = d.slides.iter().find(|id| {
                                                    view.elements
                                                        .iter()
                                                        .any(|e| e.id == **id && !e.hidden)
                                                }) {
                                                    *cmd = HudCommand::Focus(*id);
                                                }
                                                nav.current = d.slides.first().copied();
                                                nav.layers = false;
                                            }
                                        }
                                    });
                                if glyph(
                                    ui,
                                    Icon::Code,
                                    "View full presentation source by slide",
                                    false,
                                    28.,
                                )
                                .clicked()
                                {
                                    *cmd = HudCommand::ViewSource(Some(slide));
                                }
                                if author
                                    && glyph(
                                        ui,
                                        Icon::Tool(Tool::Pen),
                                        "Rename presentation",
                                        false,
                                        28.,
                                    )
                                    .clicked()
                                {
                                    nav.rename = Some((slide, false, deck.name.clone()));
                                }
                                if glyph(ui, Icon::Fit, "Fit presentation", false, 28.).clicked() {
                                    self.deck_action = Some(Action::Fit { slide });
                                }
                                if glyph(ui, Icon::Play, "Play from start", true, 28.).clicked()
                                    && let Some(f) = frames.iter().find(|e| !e.hidden)
                                {
                                    play(cmd, view, f.id);
                                }
                            });
                            rename_field(ui, nav, &mut self.deck_action);
                            if let Some(a) = map(ui, &frames, deck, slide, view, &mut nav.drag, cmd)
                            {
                                self.deck_action = Some(a);
                            }
                            if author {
                                placement_tools(
                                    ui,
                                    deck,
                                    slide,
                                    nav,
                                    selected
                                        .filter(|_| selected_frames && view.selection.len() == 1),
                                    &mut self.deck_action,
                                );
                            }
                            ui.separator();
                            let tag = format!("el_{}", slide.raw());
                            let layers: Vec<_> = view
                                .elements
                                .iter()
                                .rev()
                                .filter(|e| e.frame.as_ref() == Some(&tag))
                                .collect();
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.;
                                ui.selectable_value(
                                    &mut nav.layers,
                                    false,
                                    format!("Slides  {}", frames.len()),
                                );
                                ui.selectable_value(
                                    &mut nav.layers,
                                    true,
                                    format!("Layers  {}", layers.len()),
                                );
                                if author
                                    && nav.layers
                                    && let Some(layer) = selected.filter(|e| {
                                        e.frame.as_ref() == Some(&tag)
                                            && !e.locked
                                            && !e.hidden
                                            && e.diagram.anchors == [None; 2]
                                    })
                                    && glyph(
                                        ui,
                                        Icon::Timeline,
                                        "Animate layer on slide entry",
                                        false,
                                        27.,
                                    )
                                    .clicked()
                                {
                                    animate = Some((active, layer.id));
                                }
                                if author
                                    && glyph(ui, Icon::Tool(Tool::Pen), "Rename slide", false, 27.)
                                        .clicked()
                                {
                                    nav.rename = Some((slide, true, active.text.clone()));
                                }
                                if author
                                    && deck.custom
                                    && glyph(
                                        ui,
                                        Icon::Ungroup,
                                        "Remove slide from this deck and keep its frame",
                                        false,
                                        27.,
                                    )
                                    .clicked()
                                {
                                    self.deck_action = Some(Action::Detach { slide });
                                }
                            });
                            let source = selected
                                .filter(|e| {
                                    nav.layers && e.is_node() && e.frame.as_ref() == Some(&tag)
                                })
                                .unwrap_or(active);
                            if edit && !source.locked && !source.hidden {
                                if let Some(label) = super::motion::code_action(&source.script)
                                    && ui.button(label).clicked()
                                {
                                    launch = Some((source, 2));
                                }
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.;
                                    ui.add_sized(
                                        [w - 110., 30.],
                                        egui::Label::new(
                                            egui::RichText::new(layer_name(source)).strong(),
                                        )
                                        .truncate(),
                                    );
                                    for (idx, icon, label) in [
                                        (0, Icon::Motion, "Edit transition"),
                                        (1, Icon::Timeline, "Keyframes and layers"),
                                        (2, Icon::Code, "Edit script"),
                                    ] {
                                        let same = source.button.iter().all(|s| {
                                            source
                                                .button
                                                .first()
                                                .is_none_or(|first| first.target == s.target)
                                        });
                                        if (idx == 0 || same)
                                            && glyph(ui, icon, label, false, 30.).clicked()
                                        {
                                            launch = Some((source, idx));
                                        }
                                    }
                                });
                            }
                            if nav.layers && layers.is_empty() {
                                ui.weak("Draw inside this slide to add layers.");
                            }
                            let rows = if nav.layers { &layers } else { &frames };
                            draw_rows(ui, view, rows, nav, slide, &mut self.deck_action, cmd);
                        });
                });
            });
        if let Some(panel) = next {
            self.panel = panel;
        }
        if matches!(cmd, HudCommand::Focus(_)) && size.x < 700. {
            self.panel = None;
        }
        if let Some((slide, layer)) = animate {
            self.edit_motion(slide, view);
            if let Some((_, moves)) = &self.button_editor {
                let mut studio = crate::timeline::Studio::new(moves, &slide.script, false);
                studio.select_object(layer);
                self.studio = Some(studio);
            }
        }
        if let Some((source, idx)) = launch {
            self.edit_motion(source, view);
            if idx != 0
                && let Some((_, moves)) = &self.button_editor
            {
                self.studio = Some(crate::timeline::Studio::new(
                    moves,
                    &source.script,
                    idx == 2,
                ));
            }
        }
    }
}

fn draw_rows(
    ui: &mut Ui,
    view: &BoardView<'_>,
    rows: &[&Element],
    nav: &Navigator,
    slide: ElementId,
    action: &mut Option<Action>,
    cmd: &mut HudCommand,
) {
    let edit = !view.read_only;
    let w = ui.available_width();
    let layer_mode = nav.layers;
    for (i, &e) in rows.iter().enumerate() {
        ui.push_id(e.id.raw(), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                let on = if layer_mode {
                    view.selection.contains(e.id)
                } else {
                    e.id == slide
                };
                let name = if layer_mode {
                    layer_name(e)
                } else {
                    format!("{:02}   {}", i + 1, layer_name(e))
                };
                let indent = if layer_mode {
                    0.
                } else {
                    rows.iter()
                        .filter(|f| inside(f.bounds, e.bounds))
                        .count()
                        .min(5) as f32
                        * 12.
                };
                ui.add_space(indent);
                let pick = ui.add_sized(
                    [w - if layer_mode { 150. } else { 126. } - indent, 32.],
                    egui::Button::selectable(on, name).truncate(),
                );
                if pick.on_hover_text(layer_name(e)).clicked() && !e.hidden {
                    *cmd = HudCommand::Focus(e.id);
                }
                if edit && !e.locked {
                    for (icon, label, index) in [
                        (Icon::Up, "Move earlier", i.saturating_sub(1)),
                        (Icon::Down, "Move later", (i + 1).min(rows.len() - 1)),
                    ] {
                        if ui
                            .add_enabled_ui(i != index, |ui| {
                                glyph(ui, icon, label, false, 26.).clicked()
                            })
                            .inner
                        {
                            *action = Some(if layer_mode {
                                Action::Layer {
                                    slide,
                                    id: e.id,
                                    index,
                                }
                            } else {
                                Action::Reorder { slide: e.id, index }
                            });
                        }
                    }
                }
                if edit
                    && layer_mode
                    && glyph(
                        ui,
                        Icon::Lock(e.locked),
                        if e.locked {
                            "Unlock layer"
                        } else {
                            "Lock layer"
                        },
                        e.locked,
                        26.,
                    )
                    .clicked()
                {
                    *cmd = HudCommand::Panel(PanelAction::ToggleLock(e.id));
                }
                if edit
                    && glyph(
                        ui,
                        Icon::Visibility(!e.hidden),
                        if e.hidden { "Show layer" } else { "Hide layer" },
                        false,
                        26.,
                    )
                    .clicked()
                {
                    *cmd = HudCommand::Panel(PanelAction::ToggleHidden(e.id));
                }
                if !e.hidden
                    && (!layer_mode || !e.script.is_empty() || !e.button.is_empty())
                    && glyph(ui, Icon::Play, "Play from here", false, 26.).clicked()
                {
                    if layer_mode {
                        *cmd = HudCommand::PlayButton(e.id);
                    } else {
                        play(cmd, view, e.id);
                    }
                }
            })
        });
    }
}

fn rename_field(ui: &mut Ui, nav: &mut Navigator, action: &mut Option<Action>) {
    let w = ui.available_width();
    if let Some((id, is_slide, name)) = &mut nav.rename {
        let mut done = false;
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(name)
                    .desired_width(w - 56.)
                    .char_limit(120),
            );
            field.request_focus();
            if glyph(ui, Icon::Next, "Save name", false, 28.).clicked()
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
            {
                let name = name.clone();
                *action = Some(if *is_slide {
                    Action::Title { slide: *id, name }
                } else {
                    Action::Rename { slide: *id, name }
                });
                done = true;
                field.surrender_focus();
            }
        });
        if done {
            nav.rename = None;
        }
    }
}
fn placement_tools(
    ui: &mut Ui,
    deck: &Deck,
    slide: ElementId,
    nav: &mut Navigator,
    selected: Option<&Element>,
    action: &mut Option<Action>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for (icon, label, placement) in [
            (Icon::Beside, "Add slide to the right", Placement::Right),
            (Icon::Below, "Add slide below", Placement::Below),
            (
                Icon::Inset,
                "Nest a slide inside this one",
                Placement::Inside,
            ),
            (Icon::Plus, "Add slide at view center", Placement::Here),
        ] {
            if glyph(ui, icon, label, false, 31.).clicked() {
                *action = Some(Action::Add {
                    slide,
                    placement,
                    origin: None,
                });
                nav.layers = false;
            }
        }
        if deck.slides.len() > 1
            && glyph(
                ui,
                Icon::Infinity,
                "Zoom through the last slide into the first",
                deck.infinite,
                31.,
            )
            .clicked()
        {
            *action = Some(Action::Infinite {
                slide,
                enabled: !deck.infinite,
            });
        }
        let draft_id = ui.make_persistent_id(("deck playback", &deck.key));
        let menu = ui.menu_button("Playback…", |ui| {
            let mut draft = ui
                .data(|d| d.get_temp::<PresentationPlayback>(draft_id))
                .unwrap_or(deck.playback);
            ui.set_min_width(210.);
            ui.strong("Loop portal");
            ui.horizontal(|ui| {
                for (scene, title) in [
                    (PortalScene::Framed, "Framed"),
                    (PortalScene::Nested, "Nested"),
                    (PortalScene::Immersive, "Immersive"),
                ] {
                    ui.selectable_value(&mut draft.portal_scene, scene, title);
                }
            });
            ui.add(
                egui::Slider::new(&mut draft.portal_center.x, 0.0..=1.).text("Horizontal center"),
            );
            ui.add(egui::Slider::new(&mut draft.portal_center.y, 0.0..=1.).text("Vertical center"));
            ui.add(egui::Slider::new(&mut draft.portal_scale, 0.05..=0.9).text("Portal scale"));
            ui.checkbox(&mut draft.caption_space, "Extra space for captions");
            ui.checkbox(&mut draft.continuous, "Play transitions continuously");
            ui.data_mut(|d| d.insert_temp(draft_id, draft));
            if ui.button("Save playback settings").clicked() {
                *action = Some(Action::Playback {
                    slide,
                    settings: draft,
                });
                ui.close();
            }
        });
        if menu.response.clicked() {
            ui.data_mut(|d| d.remove::<PresentationPlayback>(draft_id));
        }
        if glyph(
            ui,
            Icon::Map,
            "Move presentation to view center",
            false,
            31.,
        )
        .clicked()
        {
            *action = Some(Action::Center { slide });
        }
        if deck.custom
            && let Some(f) = selected
            && glyph(ui, Icon::Group, "Include selected frame", false, 31.).clicked()
        {
            *action = Some(Action::Attach { slide, frame: f.id });
        }
    });
}
