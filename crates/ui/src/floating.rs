//! Floating tools share controls but retain independent geometry. The maximized
//! window has its own egui ID so resizing it never overwrites the restored rect.
use crate::{
    chrome::{glyph, surface},
    icons::Icon,
};
use egui::{Context, Rect, Ui, vec2};

#[derive(Default, serde::Serialize)]
pub struct Floating {
    pub maximized: bool,
    pub minimized: bool,
    pub rect: Option<[f32; 4]>,
}

impl Floating {
    pub(super) fn window(
        &self,
        ctx: &Context,
        title: &'static str,
        initial: Rect,
    ) -> egui::Window<'static> {
        let bounds = ctx.content_rect().shrink2(vec2(8., 8.));
        let bounds = Rect::from_min_max(
            bounds.min,
            bounds.max
                - vec2(
                    0.,
                    if ctx.content_rect().width() < 810.
                        || crate::compact_landscape(ctx.content_rect().size())
                    {
                        126.
                    } else {
                        58.
                    },
                ),
        );
        let limit = bounds.size().max(vec2(200., 120.));
        let window = egui::Window::new(title)
            .id(egui::Id::unique((title, self.maximized)))
            .frame(surface(ctx, 12))
            .title_bar(false)
            .default_rect(initial)
            .constrain_to(bounds)
            .min_size(vec2(270., 300.).min(limit))
            .max_size(limit);
        if self.maximized {
            window.fixed_rect(bounds).movable(false).resizable(false)
        } else {
            window
                .movable(true)
                .resizable(true)
                .drag_area(egui::WindowDrag::Anywhere)
        }
    }

    pub(super) fn controls(&mut self, ui: &mut Ui, title: &str) -> bool {
        let close = glyph(ui, Icon::Close, &format!("Close {title}"), false, 26.).clicked();
        let (icon, label) = if self.maximized {
            (Icon::Duplicate, "Restore")
        } else {
            (Icon::Maximize, "Maximize")
        };
        if glyph(ui, icon, &format!("{label} {title}"), false, 26.).clicked() {
            self.maximized = !self.maximized;
        }
        if glyph(ui, Icon::Minus, &format!("Minimize {title}"), false, 26.).clicked() {
            self.minimized = true;
        }
        if close {
            self.minimized = false;
            self.maximized = false;
        }
        close
    }
}
