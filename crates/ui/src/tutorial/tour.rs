use crate::chrome::{ACCENT, surface};
use egui::{Align2, Color32, Context, Id, Key, Modal, Pos2, Rect, Stroke, StrokeKind, vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    Drawing,
    Templates,
    Navigation,
    Menu,
    Present,
    Share,
    Trash,
    Ai,
}

impl Target {
    const ALL: [Self; 8] = [
        Self::Drawing,
        Self::Templates,
        Self::Navigation,
        Self::Menu,
        Self::Present,
        Self::Share,
        Self::Trash,
        Self::Ai,
    ];

    fn path(self) -> &'static str {
        match self {
            Self::Drawing => "tour/drawing",
            Self::Templates => "tour/templates",
            Self::Navigation => "tour/navigation",
            Self::Menu => "tour/menu",
            Self::Present => "tour/present",
            Self::Share => "tour/share",
            Self::Trash => "tour/trash",
            Self::Ai => "tour/ai",
        }
    }

    fn copy(self) -> (&'static str, &'static str) {
        match self {
            Self::Drawing => (
                "Drawing tools",
                "Select a shape to change its fill and line. Drag a violet dot to connect shapes. Click a selected shape to rotate it, then click again to resize.",
            ),
            Self::Templates => (
                "Templates",
                "Start with an editable diagram, agile board or presentation from Templates.",
            ),
            Self::Navigation => (
                "Board navigation",
                "Use the bottom-right controls to zoom, fit the board and open the minimap. On touchscreens, pinch to zoom and drag with two fingers.",
            ),
            Self::Menu => (
                "Main menu",
                "Open Work area to create or find presentations, animations and shaders. You can also save a board file, upload an image or export artwork.",
            ),
            Self::Present => (
                "Present a frame",
                "Draw a frame around your work and use Play to present it. A presentation can link several frames into slides.",
            ),
            Self::Share => (
                "Share your work",
                "Open Share to copy a board link. On smaller screens, you can also project from this menu.",
            ),
            Self::Trash => (
                "Trash",
                "On a local board, Trash opens Clear local data. Save a board file first if you need your work. The confirmation explains what will be removed.",
            ),
            Self::Ai => (
                "AI setup",
                "Open AI for CLI and MCP downloads and setup commands for Codex, Claude Code, Pi and OpenCode.",
            ),
        }
    }

    fn available(self, view: &crate::BoardView<'_>) -> bool {
        match self {
            Self::Drawing | Self::Templates => !view.read_only,
            Self::Trash => !view.in_room && !view.temporary_demo && !view.read_only,
            _ => true,
        }
    }
}

#[derive(Default)]
pub(crate) struct Tour {
    step: Option<Target>,
    target: Option<Rect>,
}

impl Tour {
    pub(crate) fn path(&self) -> &'static str {
        self.step.unwrap_or(Target::Drawing).path()
    }

    pub(crate) fn from_path(path: &str) -> Option<Self> {
        let step = Target::ALL.into_iter().find(|step| step.path() == path)?;
        Some(Self {
            step: Some(step),
            target: None,
        })
    }

    pub(crate) fn begin_frame(&mut self, view: &crate::BoardView<'_>) {
        if self.step.is_none_or(|step| !step.available(view)) {
            self.step = Self::steps(view).next();
        }
        self.target = None;
    }

    fn steps(view: &crate::BoardView<'_>) -> impl Iterator<Item = Target> {
        Target::ALL
            .into_iter()
            .filter(|target| target.available(view))
    }

    pub(crate) fn mark(&mut self, target: Target, rect: Rect) {
        if self.step == Some(target) {
            self.target = Some(rect);
        }
    }

    pub(crate) fn show(&mut self, ctx: &Context, view: &crate::BoardView<'_>) -> bool {
        let Some((index, target)) = Self::steps(view)
            .enumerate()
            .find(|(_, step)| self.step == Some(*step))
        else {
            return true;
        };
        let count = Self::steps(view).count();
        let (heading, instruction) = if target == Target::Share && !view.multiplayer {
            (
                "Project to a display",
                "Use the cast icon to project your board. To share board links, sign in with the face button.",
            )
        } else {
            target.copy()
        };
        let window = ctx.content_rect();
        let width = (window.width() - 52.).clamp(112., 306.);
        let hole = self.target.map(|rect| rect.expand(5.).intersect(window));
        let id = Id::unique("board tour");
        let mut area = Modal::default_area(id);
        if let Some(hole) = hole {
            let outer = width + 28.;
            let safe = window.shrink(8.);
            let left = hole
                .left()
                .clamp(safe.left(), (safe.right() - outer).max(safe.left()));
            let top = if hole.bottom() + 180. <= safe.bottom() {
                hole.bottom() + 12.
            } else {
                (hole.top() - 176.).max(safe.top())
            };
            area = area.anchor(Align2::LEFT_TOP, Pos2::new(left, top) - window.min);
            let painter = ctx.layer_painter(area.layer());
            let shade = Color32::from_black_alpha(145);
            for (min, max) in [
                (window.min, egui::pos2(window.right(), hole.top())),
                (egui::pos2(window.left(), hole.bottom()), window.max),
                (egui::pos2(window.left(), hole.top()), hole.left_bottom()),
                (hole.right_top(), egui::pos2(window.right(), hole.bottom())),
            ] {
                painter.rect_filled(Rect::from_min_max(min, max), 0., shade);
            }
            painter.rect_stroke(
                hole,
                8.,
                Stroke::new(2., Color32::from_rgb(126, 226, 198)),
                StrokeKind::Inside,
            );
        }

        let mut finished = false;
        Modal::new(id)
            .area(area)
            .frame(surface(ctx, 14).corner_radius(12.))
            .backdrop_color(if hole.is_some() {
                Color32::TRANSPARENT
            } else {
                Color32::from_black_alpha(145)
            })
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.heading(heading);
                    ui.weak(format!("{} / {count}", index + 1));
                });
                ui.add(egui::Label::new(instruction).wrap());
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    finished |= ui
                        .add_sized(vec2(48., 34.), egui::Button::new("Skip"))
                        .clicked();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let last = index + 1 == count;
                        let next = egui::Button::new(
                            egui::RichText::new(if last { "Done" } else { "Next" })
                                .color(Color32::WHITE),
                        )
                        .fill(ACCENT);
                        if ui.add_sized(vec2(54., 34.), next).clicked() {
                            if last {
                                finished = true;
                            } else {
                                self.step = Self::steps(view).nth(index + 1);
                            }
                        }
                        if ui
                            .add_enabled(
                                index > 0,
                                egui::Button::new("Back").min_size(vec2(48., 34.)),
                            )
                            .clicked()
                        {
                            self.step = Self::steps(view).nth(index - 1);
                        }
                    });
                });
            });
        finished || ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape))
    }
}
