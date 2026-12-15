//! Live previews use the insertion geometry, including the selected palette.
use super::{
    chrome::{ACCENT, glyph, rgb, surface},
    icons::Icon,
    *,
};
use e6_editor::catalog::{Preset, Scheme};
use e6_scene::{Point, geom::rotate_about};
use egui::{Align2, Color32, Context, FontId, Rect, Sense, Stroke, Ui, vec2};

fn preview(ui: &Ui, r: Rect, t: Preset, scheme: Scheme) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let key = egui::Id::unique("template preview").with((t.title(), scheme.name()));
    let l = ui.ctx().data_mut(|cache| {
        cache
            .get_temp_mut_or_insert_with(key, || std::sync::Arc::new(t.build(scheme)))
            .clone()
    });
    let scale = (r.width() / l.size.width).min(r.height() / l.size.height);
    let start = r.center() - vec2(l.size.width, l.size.height) * scale * 0.5;
    let px = |p: Point| start + vec2(p.x, p.y) * scale;
    let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    for e in &l.elements {
        let b = e.bounds;
        let area = Rect::from_min_max(px(b.min), px(b.max));
        if area.width().max(area.height()) < 0.6 {
            continue;
        }
        if e.is_line() {
            painter.add(egui::Shape::line(
                e.path().iter().copied().map(px).collect(),
                Stroke::new(1., rgb(e.color)),
            ));
            continue;
        }
        if e.kind != ElementKind::Text && e.color >> 24 > 0 {
            let points = e
                .diagram
                .form
                .polygon(b)
                .into_iter()
                .map(|p| px(rotate_about(p, b.center(), e.rotation)))
                .collect();
            let stroke = if e.stroke_width > 0. {
                Stroke::new(0.65, rgb(e.stroke_color))
            } else {
                Stroke::NONE
            };
            painter.add(egui::Shape::convex_polygon(points, rgb(e.color), stroke));
        }
        if e.text.is_empty() || e.kind == ElementKind::Frame || area.width() < 5. {
            continue;
        }
        let size = e.font_size * scale;
        let ink = rgb(e
            .diagram
            .label_color
            .unwrap_or(if e.kind == ElementKind::Text {
                e.color
            } else {
                0xff23253a
            }));
        if size >= 5.
            && size * e.text.chars().count() as f32 * 0.56 < area.width()
            && !e.text.contains('\n')
        {
            painter
                .with_clip_rect(area.intersect(painter.clip_rect()))
                .text(
                    area.center(),
                    Align2::CENTER_CENTER,
                    &e.text,
                    FontId::proportional(size),
                    ink,
                );
        } else if size >= 1. {
            let w = (size * e.text.chars().count() as f32 * 0.42).min(area.width() * 0.72);
            painter.rect_filled(
                Rect::from_center_size(area.center(), vec2(w, size * 0.65)),
                1.,
                ink.gamma_multiply(0.66),
            );
        }
    }
}

fn action(ui: &Ui, r: Rect, label: &str) -> egui::Response {
    let response = ui.interact(r, ui.scope_id().with(label), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn tile(ui: &mut Ui, width: f32, t: Preset, scheme: Scheme, cmd: &mut HudCommand) {
    let h = width * 0.51;
    let (r, _) = ui.allocate_exact_size(vec2(width, h + 40.), Sense::hover());
    let image = Rect::from_min_size(r.min, vec2(width, h));
    let caption = Rect::from_min_max(image.left_bottom(), r.max);
    let story = matches!(t.category(), "Presentations" | "Animation");
    let play = Rect::from_center_size(caption.right_center() - vec2(20., 0.), vec2(32., 32.));
    let pick = action(ui, image, t.title()).on_hover_text(t.description());
    let name = action(
        ui,
        Rect::from_min_max(
            caption.min,
            caption.max - vec2(if story { 40. } else { 0. }, 0.),
        ),
        &format!("Insert {}", t.title()),
    );
    let hovered = pick.hovered() || name.hovered() || pick.has_focus();
    let border = if hovered {
        Stroke::new(2., ACCENT)
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    ui.painter()
        .rect_filled(image, 9., ui.visuals().faint_bg_color);
    preview(ui, image.shrink(5.), t, scheme);
    ui.painter()
        .rect_stroke(r, 9., border, egui::StrokeKind::Inside);
    ui.painter().text(
        caption.left_center() + vec2(11., 0.),
        Align2::LEFT_CENTER,
        t.title(),
        FontId::proportional(14.),
        ui.visuals().strong_text_color(),
    );
    if pick.clicked() || name.clicked() {
        *cmd = HudCommand::UseTemplate {
            template: t,
            scheme,
            present: false,
        };
    }
    if story {
        let start =
            action(ui, play, &format!("Play {}", t.title())).on_hover_text("Insert and present");
        let active = start.hovered() || start.has_focus();
        ui.painter().circle_filled(
            play.center(),
            14.,
            if active {
                ACCENT
            } else {
                Color32::from_rgb(233, 231, 255)
            },
        );
        icons::paint(
            ui.painter(),
            play.shrink(6.),
            Icon::Play,
            if active { Color32::WHITE } else { ACCENT },
        );
        if start.clicked() {
            *cmd = HudCommand::UseTemplate {
                template: t,
                scheme,
                present: true,
            };
        }
    }
}

impl Chrome {
    pub(super) fn showcase(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if glyph(ui, Icon::Templates, "Browse all templates", false, 34.).clicked() {
                self.panel = Some(DrawerTab::Library);
            }
            for t in [
                Preset::Retrospective,
                Preset::Bpmn,
                Preset::UltraZoom,
                Preset::InfiniteArt,
            ] {
                let (r, _) = ui.allocate_exact_size(vec2(49., 32.), Sense::hover());
                let a = action(ui, r, &format!("Browse {}", t.title()))
                    .on_hover_text(format!("{} · Browse templates", t.title()));
                preview(ui, r.shrink(1.), t, self.scheme);
                if a.hovered() {
                    ui.painter().rect_stroke(
                        r,
                        4.,
                        Stroke::new(1., ACCENT),
                        egui::StrokeKind::Outside,
                    );
                }
                if a.clicked() {
                    self.category = t.category();
                    self.panel = Some(DrawerTab::Library);
                }
            }
        });
    }

    fn template_field(&mut self, ui: &mut Ui, width: f32) -> bool {
        let id = egui::Id::unique("template search");
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let enter = ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !self.template_search.is_empty()
            && glyph(ui, Icon::Close, "Clear filter", false, 26.).clicked()
        {
            self.template_search.clear();
            ui.memory_mut(|m| m.request_focus(id));
        }
        let clear = !self.template_search.is_empty();
        let fill = ui.visuals().widgets.inactive.weak_bg_fill;
        egui::Frame::new()
            .fill(fill)
            .corner_radius(8.)
            .inner_margin(2)
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(width - if clear { 30. } else { 0. }, 26.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 2.;
                        if glyph(
                            ui,
                            Icon::Search,
                            "Find a template   Ctrl / Cmd + F",
                            false,
                            26.,
                        )
                        .clicked()
                        {
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.template_search)
                                .id(id)
                                .frame(egui::Frame::NONE)
                                .desired_width(width - if clear { 60. } else { 30. })
                                .hint_text("Find a template"),
                        )
                        .on_hover_text("Enter to insert the first match · Shift+Enter to present");
                    },
                );
            });
        enter
    }

    pub(super) fn gallery(&mut self, ctx: &Context, cmd: &mut HudCommand) {
        let size = ctx.content_rect().size();
        let width = (size.x - 64.).clamp(210., 992.);
        let cols = ((width + 12.) / 202.).floor().clamp(1., 4.) as usize;
        let card = (width + 12.) / cols as f32 - 12.;
        let compact = width < 720.;
        let header_footer = if compact { 232. } else { 186. };
        let height = (size.y - header_footer).max(100.).min(if cols == 4 {
            3. * (card * 0.51 + 40.) + 24.
        } else {
            size.y
        });
        // Keep the search target stationary as results shrink to one row.
        let top = ((size.y - height - header_footer) * 0.5).max(8.);
        let mut close = false;
        let id = egui::Id::unique("templates");
        let modal = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP,vec2(0.,top)).default_size(vec2(width + 38., size.y)))
            .frame(surface(ctx, 18))
            .show(ctx, |ui| {
                ui.set_width(width);
                let mut submit = false;
                ui.horizontal(|ui| {
                    ui.heading("Templates");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = glyph(ui, Icon::Close, "Close templates", false, 30.).clicked();
                        if !compact {
                            submit = self.template_field(ui, 260.);
                        }
                    });
                });
                if compact {
                    ui.horizontal(|ui| {
                        submit = self.template_field(ui, width - 46.);
                    });
                }
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    let categories = ["All", "Presentations", "Animation", "Agile", "Diagrams"];
                    if self.category.is_empty() {
                        self.category = "All";
                    }
                    if compact {
                        egui::ComboBox::from_id_salt("gallery category")
                            .width((width - 144.).clamp(64., 155.))
                            .selected_text(self.category)
                            .show_ui(ui, |ui| {
                                for label in categories {
                                    ui.selectable_value(&mut self.category, label, label);
                                }
                            });
                    } else {
                        for label in categories {
                            ui.selectable_value(&mut self.category, label, label);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = if compact { 2. } else { 6. };
                        for scheme in Scheme::ALL.into_iter().rev() {
                            let selected = scheme == self.scheme;
                            let swatch = scheme.palette();
                            let (r, _) = ui.allocate_exact_size(
                                vec2(if compact { 28. } else { 55. }, 32.),
                                Sense::hover(),
                            );
                            let choice = action(ui, r, scheme.name()).on_hover_text(scheme.name());
                            let p = ui.painter();
                            let strip = r.shrink2(vec2(3., 5.));
                            p.rect_filled(strip, 6., rgb(swatch.accent));
                            let radius = if compact { 3. } else { 5. };
                            for (i, color) in swatch.fills[..3].iter().enumerate() {
                                p.circle_filled(
                                    strip.center() + vec2((i as f32 - 1.) * radius * 1.7, 0.),
                                    radius,
                                    rgb(*color),
                                );
                            }
                            if selected || choice.hovered() || choice.has_focus() {
                                p.rect_stroke(
                                    r,
                                    8.,
                                    Stroke::new(
                                        2.,
                                        if selected {
                                            ui.visuals().strong_text_color()
                                        } else {
                                            ACCENT
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if choice.clicked() {
                                self.scheme = scheme;
                            }
                        }
                        if !compact {
                            ui.label(self.scheme.name());
                        }
                    });
                });
                ui.add_space(12.);
                let items: Vec<_> = Preset::ALL
                    .into_iter()
                    .filter(|t| t.matches(&self.template_search))
                    .filter(|t| {
                        self.category.is_empty()
                            || self.category == "All"
                            || self.category == t.category()
                    })
                    .collect();
                if submit && let Some(&template) = items.first() {
                    *cmd = HudCommand::UseTemplate {
                        template,
                        scheme: self.scheme,
                        present: ui.input(|i| i.events.iter().any(|e| matches!(e,
                            egui::Event::Key { key: egui::Key::Enter, pressed:true, modifiers, .. } if modifiers.shift))),
                    };
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .id_salt((self.category, !self.template_search.is_empty()))
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(12., 12.);
                        if items.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.add_space(28.);
                                ui.strong("No matching templates");
                                if ui.button("Show all templates").clicked() {
                                    self.template_search.clear();
                                    self.category = "All";
                                }
                            });
                        }
                        for row in items.chunks(cols) {
                            ui.horizontal(|ui| {
                                for t in row {
                                    tile(ui, card, *t, self.scheme, cmd);
                                }
                            });
                        }
                    });
                ui.add_space(10.);
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Objects");
                    for (entry, icon, label) in [
                        (
                            LibraryEntry::Sticky,
                            Icon::Tool(Tool::Sticky),
                            "Sticky note",
                        ),
                        (LibraryEntry::Card, Icon::Tool(Tool::Rect), "Card"),
                        (LibraryEntry::Heading, Icon::Tool(Tool::Text), "Heading"),
                        (
                            LibraryEntry::Frame16x9,
                            Icon::Tool(Tool::Frame),
                            "Frame 16:9",
                        ),
                        (LibraryEntry::FlowTrio, Icon::Diagram, "Flow (A -> B)"),
                    ] {
                        if glyph(ui, icon, label, false, 30.).clicked() {
                            *cmd = HudCommand::Panel(PanelAction::Insert(entry));
                        }
                    }
                });
            });
        if close || modal.should_close() || !matches!(cmd, HudCommand::None) {
            self.panel = None;
            self.category = "";
            self.template_search.clear();
        }
    }

    pub(super) fn presentations(
        &self,
        ui: &mut Ui,
        view: &BoardView<'_>,
        cmd: &mut HudCommand,
        side: f32,
    ) {
        if !view
            .elements
            .iter()
            .any(|e| (e.story_frame() || e.diagram.presentation.is_some()) && !e.hidden)
        {
            return;
        }
        let mut frames: Vec<_> = view
            .elements
            .iter()
            .filter(|e| !e.hidden && e.kind == ElementKind::Frame)
            .collect();
        frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
        let menu = glyph(ui, Icon::Layers, "Presentations", false, side);
        egui::Popup::menu(&menu)
            .frame(surface(ui.ctx(), 10))
            .show(|ui| {
                ui.strong("Presentations");
                let mut shown = std::collections::BTreeSet::new();
                for (i, e) in frames.iter().enumerate() {
                    if let Some(key) = e6_editor::catalog::story_key(e)
                        && shown.insert(key)
                    {
                        let name = format!("{}    {}", shown.len(), layer_name(e));
                        if ui.button(name).clicked() {
                            *cmd = HudCommand::BeginPresentation(i);
                            ui.close();
                        }
                    }
                }
            });
    }
}
