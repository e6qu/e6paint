use super::{LessonAction, primary, region};
use crate::{Tool, chrome, icons::Icon};
use egui::{Align2, Color32, FontId, Key, RichText, Stroke, Ui, vec2};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TutorialCategory {
    Shapes,
    Agile,
    Animations,
    Shaders,
}

impl TutorialCategory {
    pub const ALL: [Self; 4] = [Self::Shapes, Self::Agile, Self::Animations, Self::Shaders];

    pub fn label(self) -> &'static str {
        match self {
            Self::Shapes => "Shapes and Drawing",
            Self::Agile => "Agile Boards",
            Self::Animations => "Animations",
            Self::Shaders => "Shaders",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Shapes => "shapes",
            Self::Agile => "agile",
            Self::Animations => "animations",
            Self::Shaders => "shaders",
        }
    }

    fn design(self) -> (Icon, Color32, &'static str) {
        match self {
            Self::Shapes => (
                Icon::Shapes,
                Color32::from_rgb(83, 70, 215),
                "Draw, connect and remove objects.",
            ),
            Self::Agile => (
                Icon::Tool(Tool::Sticky),
                Color32::from_rgb(173, 100, 8),
                "Make a Kanban board and move a task.",
            ),
            Self::Animations => (
                Icon::Motion,
                Color32::from_rgb(0, 115, 98),
                "Build a scene and give it motion.",
            ),
            Self::Shaders => (
                Icon::Code,
                Color32::from_rgb(169, 53, 105),
                "Six lessons in color, light, masks and motion.",
            ),
        }
    }

    fn steps(self) -> &'static [(Icon, &'static str, &'static str)] {
        match self {
            Self::Shapes => &[
                (
                    Icon::Shapes,
                    "Draw and label two shapes",
                    "Choose Shapes and lines. Drag on the board to size each shape. Select one and use the text button or Enter to add a label. Click a selected shape to rotate it.",
                ),
                (
                    Icon::Route,
                    "Connect the shapes",
                    "Select the first shape and drag a violet dot to the second shape. Move the second shape to see the connector follow it.",
                ),
                (
                    Icon::Undo,
                    "Remove an object and undo",
                    "Select the extra object and use Delete or choose Delete in Arrange. Use Undo to put it back.",
                ),
                (
                    Icon::Trash,
                    "Clear a local board",
                    "The Trash button at the top right opens Clear local data. Export a board file first if you want to keep your work. Confirm only when you want to clear this device’s board, pins and preferences.",
                ),
            ],
            Self::Agile => &[
                (
                    Icon::Tool(Tool::Frame),
                    "Set up columns",
                    "Draw or label three areas Backlog, In Progress and Done. Keep a little room in each column for cards.",
                ),
                (
                    Icon::Tool(Tool::Sticky),
                    "Write a task card",
                    "Add a sticky note to Backlog. Double-click or double-tap it and type a task someone can finish.",
                ),
                (
                    Icon::Next,
                    "Move work through the board",
                    "Choose Select and drag the card to In Progress. Move it to Done when the task is complete.",
                ),
                (
                    Icon::Templates,
                    "Try an editable team board",
                    "Open Templates → Agile. Choose Kanban, Sprint planning, Stand-up or Retrospective. Edit the cards and column labels to match your team.",
                ),
            ],
            Self::Animations | Self::Shaders => &[],
        }
    }
}

pub fn tutorial_hub(ui: &mut Ui, guide: Option<TutorialCategory>) -> Option<LessonAction> {
    let bounds = ui.available_rect_before_wrap();
    let width = (bounds.width() - 24.).clamp(1., 704.);
    let inner = egui::Rect::from_center_size(
        bounds.center_top() + vec2(0., bounds.height() / 2.),
        vec2(width, bounds.height()),
    )
    .shrink2(vec2(0., 10.));
    ui.painter()
        .rect_filled(bounds, 0., ui.visuals().panel_fill);
    let mut body = region(ui, "tutorial hub", inner);
    let mut action = None;
    body.horizontal(|ui| {
        if guide.is_some()
            && chrome::glyph(ui, Icon::Back, "Tutorial categories", false, 36.).clicked()
        {
            action = Some(LessonAction::Home);
        }
        ui.heading(guide.map_or("Tutorial", TutorialCategory::label));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if chrome::glyph(ui, Icon::Close, "Return to board", false, 36.).clicked()
                || ui.input(|keys| keys.key_pressed(Key::Escape))
            {
                action = Some(LessonAction::Close);
            }
        });
    });
    egui::ScrollArea::vertical()
        .id_salt(("tutorial contents", guide.map(TutorialCategory::slug)))
        .show(&mut body, |ui| {
            ui.spacing_mut().item_spacing.y = 10.;
            if let Some(guide) = guide {
                for &(icon, title, instruction) in guide.steps() {
                    ui.horizontal(|ui| {
                        let rect = ui.allocate_space(vec2(34., 34.)).1;
                        crate::icons::paint(ui.painter(), rect, icon, ui.visuals().text_color());
                        ui.vertical(|ui| {
                            ui.strong(title);
                            ui.add(egui::Label::new(instruction).wrap());
                        });
                    });
                    ui.separator();
                }
                if primary(ui, "Return to board").clicked() {
                    action = Some(LessonAction::Close);
                }
                return;
            }

            let width = ui.available_width();
            if ui
                .add_sized(
                    vec2(width, 46.),
                    egui::Button::new(
                        RichText::new("Take the board tour")
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(chrome::ACCENT),
                )
                .clicked()
            {
                action = Some(LessonAction::Tour);
            }
            let columns = if width >= 510. { 2 } else { 1 };
            let gap = 10.;
            let card_width = (width - gap * (columns - 1) as f32) / columns as f32;
            for row in TutorialCategory::ALL.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &category in row {
                        if category_card(ui, category, card_width) {
                            action = Some(LessonAction::Category { category });
                        }
                    }
                });
            }
        });
    action
}

fn category_card(ui: &mut Ui, category: TutorialCategory, width: f32) -> bool {
    let (icon, accent, detail) = category.design();
    let title = category.label();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 91.), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let painter = ui.painter();
    let active = response.hovered() || response.has_focus();
    let background = if active {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        ui.visuals().widgets.inactive.weak_bg_fill
    };
    painter.rect_filled(rect, 9., background);
    if active {
        painter.rect_stroke(
            rect,
            9.,
            Stroke::new(1.5, ui.visuals().selection.stroke.color),
            egui::StrokeKind::Inside,
        );
    }
    let chip = egui::Rect::from_min_size(rect.min + vec2(12., 13.), vec2(34., 34.));
    painter.rect_filled(chip, 8., accent);
    crate::icons::paint(painter, chip, icon, Color32::WHITE);
    let ink = ui.visuals().text_color();
    let text_left = rect.left() + 56.;
    painter.text(
        egui::pos2(text_left, rect.top() + 21.),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(17.),
        ink,
    );
    let description = painter.layout(
        detail.to_owned(),
        FontId::proportional(13.),
        ink,
        (rect.right() - text_left - 12.).max(40.),
    );
    painter.galley(egui::pos2(text_left, rect.top() + 46.), description, ink);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
