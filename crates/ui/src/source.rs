//! Read-only slide listing and workspace code navigator. Keep editor drafts separate.
use crate::{
    HudCommand,
    chrome::{glyph, surface},
    icons::Icon,
    syntax::{self, Token},
};
use e6_scene::ElementId;
use egui::{Color32, Context, Ui};

#[derive(serde::Serialize)]
pub struct Attachment {
    pub kind: &'static str,
    pub owner: ElementId,
    pub target: ElementId,
    pub detail: String,
    pub hidden: bool,
    pub gpu: Option<String>,
    pub play: Option<usize>,
}

#[derive(Default)]
pub struct SourceView {
    pub slides: Vec<(String, String)>,
    pub selected: Option<usize>,
    pub attachments: Vec<Attachment>,
    pub workspace: bool,
    pub query: String,
    pub filter: usize,
    pub action: Option<HudCommand>,
    pub preview: Option<String>,
    pub jump: Option<usize>,
    pub highlight: Option<usize>,
    pub history: Vec<usize>,
}

fn symbol(line: &str, index: usize) -> Option<&str> {
    let mut col = 0;
    for (kind, s) in syntax::tokens(line) {
        col += s.chars().count();
        if index < col {
            return (kind == Token::Word).then_some(s);
        }
    }
    None
}

// Scope shader declarations to the enclosing shader block and function.
// Parameters on the signature line belong to the function body.
fn definition(lines: &[&str], at: usize, name: &str) -> Option<usize> {
    let boundary = |s: &&str| {
        s.starts_with("# ")
            || s.starts_with("## ")
            || s.trim() == "end"
            || s.trim_start().starts_with("shader ")
    };
    let lo = lines[..at].iter().rposition(boundary).map_or(0, |i| i + 1);
    let hi = lines[at..]
        .iter()
        .position(boundary)
        .map_or(lines.len(), |i| at + i);
    let mut scopes = vec![None];
    let mut function = None;
    for (i, line) in lines.iter().enumerate().take(hi).skip(lo) {
        let mut previous = "";
        let mut argument = false;
        for (kind, s) in syntax::tokens(line) {
            if kind == Token::Comment {
                break;
            }
            if s.trim().is_empty() {
                continue;
            }
            if s == name && previous == "fn" {
                function = Some(i)
            }
            if i <= at {
                if s == name
                    && matches!(previous, "let" | "var" | "override" | "const" | "float")
                    && let Some(local) = scopes.last_mut()
                {
                    *local = Some(i)
                }
                if s == ":" && previous == name {
                    argument = true
                }
                if s == "{" {
                    scopes.push(argument.then_some(i));
                    argument = false
                }
                if s == "}" && scopes.len() > 1 && i < at {
                    scopes.pop();
                }
            }
            previous = s;
        }
    }
    scopes.into_iter().rev().flatten().next().or(function)
}

impl SourceView {
    fn choose(&mut self, choice: Option<usize>) {
        self.selected = choice;
        self.history.clear();
        self.jump = None;
        self.highlight = None;
    }
    fn navigator(&mut self, ui: &mut Ui, height: f32) {
        let query = self.query.to_lowercase();
        let kind = ["All", "Scene", "Trigger", "Shader"][self.filter];
        egui::ScrollArea::vertical()
            .id_salt(("attachments", self.filter))
            .max_height(height)
            .show(ui, |ui| {
                let mut shown = 0;
                for (i, node) in self.attachments.iter().enumerate() {
                    let (title, source) = &self.slides[i];
                    if self.filter != 0 && node.kind != kind {
                        continue;
                    }
                    if !query.is_empty()
                        && !title.to_lowercase().contains(&query)
                        && !node.detail.to_lowercase().contains(&query)
                        && !source.to_lowercase().contains(&query)
                    {
                        continue;
                    }
                    shown += 1;
                    ui.push_id(i, |ui| {
                        let caption = format!(
                            "{} · {}{}\n{}",
                            node.kind,
                            title,
                            if node.hidden { " · Hidden" } else { "" },
                            node.detail
                        );
                        let (r, hit) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 54.),
                            egui::Sense::click(),
                        );
                        let chosen = self.selected == Some(i);
                        let colors = ui.style().interact_selectable(&hit, chosen);
                        if chosen || hit.hovered() {
                            ui.painter().rect_filled(r, 6., colors.weak_bg_fill);
                        }
                        let painter = ui
                            .painter()
                            .with_clip_rect(r.shrink(4.).intersect(ui.clip_rect()));
                        let ink = if chosen {
                            ui.visuals().selection.stroke.color
                        } else {
                            ui.visuals().text_color()
                        };
                        let at = r.left_top() + egui::vec2(8., 8.);
                        let icon = match node.kind {
                            "Scene" => Icon::Scenes,
                            "Trigger" => Icon::Bolt,
                            _ => Icon::Code,
                        };
                        crate::icons::paint(
                            &painter,
                            egui::Rect::from_min_size(at, egui::vec2(22., 22.)),
                            icon,
                            ink,
                        );
                        painter.text(
                            at + egui::vec2(28., 1.),
                            egui::Align2::LEFT_TOP,
                            title,
                            egui::FontId::proportional(15.),
                            ink,
                        );
                        painter.text(
                            at + egui::vec2(28., 23.),
                            egui::Align2::LEFT_TOP,
                            format!(
                                "{} · {}{}",
                                node.kind,
                                if node.hidden { "Hidden · " } else { "" },
                                node.detail
                            ),
                            egui::FontId::proportional(12.),
                            ui.visuals().text_color(),
                        );
                        if hit
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(&caption)
                            .clicked()
                        {
                            self.selected = Some(i);
                            self.history.clear();
                            self.highlight = None;
                            self.jump = None;
                        }
                    });
                }
                if shown == 0 {
                    ui.weak("No matching scenes or code.");
                }
            });
    }
    pub fn show(&mut self, ctx: &Context) -> bool {
        let mut close = false;
        let size = ctx.content_rect().size();
        let response = egui::Modal::new(egui::Id::unique("complete source"))
            .frame(surface(ctx, 14))
            .show(ctx, |ui| {
                let width = (size.x - 56.).clamp(210., if self.workspace { 1260. } else { 1024. });
                ui.set_width(width);
                let height = (size.y - 200.).clamp(100., 760.);
                ui.horizontal_wrapped(|ui| {
                    if self.workspace {
                        ui.heading("Code navigator");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.query)
                                .desired_width(175.)
                                .hint_text("Search objects and code"),
                        );
                        for (i, title) in
                            ["All", "Scenes", "Triggers", "Shaders"].iter().enumerate()
                        {
                            if ui.selectable_value(&mut self.filter, i, *title).changed() {
                                self.choose(self.attachments.iter().position(|a| {
                                    i == 0 || a.kind == ["", "Scene", "Trigger", "Shader"][i]
                                }));
                            }
                        }
                    } else {
                        ui.heading("Source");
                        let title = self.selected.and_then(|i| self.slides.get(i)).map_or_else(
                            || format!("All slides ({})", self.slides.len()),
                            |(name, _)| name.clone(),
                        );
                        let mut choice = self.selected;
                        egui::ComboBox::from_id_salt("source section")
                            .width((size.x - 236.).clamp(100., 410.))
                            .selected_text(title)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut choice, None, "All slides");
                                for (i, (name, _)) in self.slides.iter().enumerate() {
                                    ui.selectable_value(&mut choice, Some(i), name);
                                }
                            });
                        if choice != self.selected {
                            self.choose(choice)
                        }
                    }
                    if glyph(ui, Icon::Duplicate, "Copy displayed source", false, 30.).clicked() {
                        ctx.copy_text(self.visible().collect::<Vec<_>>().join("\n"));
                    }
                    if !self.workspace
                        && glyph(
                            ui,
                            Icon::Map,
                            "Code navigator · All workspace scenes and attachments",
                            false,
                            30.,
                        )
                        .clicked()
                    {
                        self.action = Some(HudCommand::WorkspaceSource);
                    }
                    if !self.history.is_empty()
                        && glyph(ui, Icon::Back, "Back to reference", false, 30.).clicked()
                    {
                        self.jump = self.history.pop();
                    }
                    close = glyph(ui, Icon::Close, "Return to editing or playback", false, 30.)
                        .clicked();
                });
                if self.workspace {
                    if width < 650. {
                        self.navigator(ui, height * 0.32);
                        self.listing(ui, height * 0.58)
                    } else {
                        ui.horizontal_top(|ui| {
                            let side = (width * 0.30).clamp(218., 330.);
                            ui.allocate_ui_with_layout(
                                egui::vec2(side, height),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(side);
                                    self.navigator(ui, height);
                                },
                            );
                            ui.separator();
                            ui.vertical(|ui| self.listing(ui, height - 50.));
                        });
                    }
                } else {
                    self.listing(ui, height)
                }
            });
        close || response.should_close() || self.action.is_some()
    }
    fn listing(&mut self, ui: &mut Ui, height: f32) {
        if self.workspace && self.selected.is_none() {
            ui.weak("Choose a scene, trigger or shader.");
            return;
        }
        if let Some(i) = self.selected
            && let Some(a) = self.attachments.get(i)
        {
            ui.horizontal_wrapped(|ui| {
                if !a.hidden
                    && glyph(ui, Icon::Fit, "Locate code owner on canvas", false, 26.).clicked()
                {
                    self.action = Some(HudCommand::Focus(a.owner))
                }
                if a.target != a.owner
                    && glyph(ui, Icon::Pivot, "Locate affected object", false, 26.).clicked()
                {
                    self.action = Some(HudCommand::Focus(a.target))
                }
                if let Some(index) = a.play
                    && glyph(ui, Icon::Play, "Play this scene", false, 26.).clicked()
                {
                    self.action = Some(HudCommand::BeginPresentation(index))
                }
                if let Some(src) = &a.gpu {
                    if glyph(
                        ui,
                        Icon::Code,
                        "Copy complete GPU shader (WGSL)",
                        false,
                        26.,
                    )
                    .clicked()
                    {
                        ui.ctx().copy_text(src.clone());
                    }
                    #[cfg(target_arch = "wasm32")]
                    if glyph(ui, Icon::Motion, "Preview with WebGPU", false, 26.).clicked() {
                        self.preview = Some(src.clone());
                    }
                }
                ui.strong(&self.slides[i].0);
                ui.label(&a.detail);
            });
        }
        ui.weak("Read only · Click a symbol or hover and press F12 · Built-ins open on GitHub");
        let jump = self.jump.take();
        if jump.is_some() {
            self.highlight = jump
        }
        let mut go = None;
        let lines: Vec<_> = self.visible().flat_map(str::lines).collect();
        egui::Frame::new()
            .fill(super::timeline::CODE_BACKGROUND)
            .inner_margin(10.)
            .corner_radius(8.)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let mut area = egui::ScrollArea::both()
                    .id_salt(("source lines", self.selected))
                    .auto_shrink([false, false])
                    .max_height(height)
                    .min_scrolled_height(height);
                if let Some(i) = jump {
                    area = area.scroll_offset(egui::vec2(
                        0.,
                        i.saturating_sub(2) as f32 * (18. + ui.spacing().item_spacing.y),
                    ))
                }
                area.show_rows(ui, 18., lines.len(), |ui, range| {
                    for i in range {
                        let text = lines[i];
                        let mut job = syntax::layout(text, 14., true);
                        job.wrap.max_width = f32::INFINITY;
                        let g = ui.painter().layout_job(job);
                        let (rect, hit) = ui.allocate_exact_size(
                            egui::vec2((g.size().x + 56.).max(ui.available_width()), 18.),
                            egui::Sense::click(),
                        );
                        if self.highlight == Some(i) {
                            ui.painter()
                                .rect_filled(rect, 2., Color32::from_rgb(63, 66, 103));
                        }
                        ui.painter().text(
                            rect.left_top(),
                            egui::Align2::LEFT_TOP,
                            format!("{:4}", i + 1),
                            egui::FontId::monospace(13.),
                            Color32::from_gray(159),
                        );
                        let pos = rect.left_top() + egui::vec2(48., 0.);
                        if let Some(cursor) = hit.hover_pos()
                            && cursor.x >= pos.x
                            && cursor.x <= pos.x + g.size().x
                            && let Some(name) =
                                symbol(text, g.cursor_from_pos(cursor - pos).index.into())
                        {
                            let activate =
                                hit.clicked() || ui.input(|s| s.key_pressed(egui::Key::F12));
                            if let Some(to) = definition(&lines, i, name) {
                                hit.on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(format!(
                                        "{name} · Go to definition on line {}",
                                        to + 1
                                    ));
                                if activate {
                                    go = Some((i, to))
                                }
                            } else if let Some((file, line)) = syntax::builtin(name) {
                                hit.on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(format!(
                                        "{name} · Built-in · Open {file} line {line} on GitHub"
                                    ));
                                if activate {
                                    open_builtin(ui, file, line)
                                }
                            }
                        }
                        ui.painter().galley(pos, g, Color32::WHITE);
                    }
                });
            });
        if let Some((from, to)) = go {
            self.history.push(from);
            self.jump = Some(to);
            ui.ctx().request_repaint();
        }
    }
    fn visible(&self) -> impl Iterator<Item = &str> {
        self.slides
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected.is_none_or(|s| s == *i))
            .map(|(_, (_, body))| body.as_str())
    }
}

pub(super) fn editor_links(ui: &mut Ui, out: &mut egui::text_edit::TextEditOutput, text: &str) {
    let response = &out.response.response;
    let f12 = response.has_focus() && ui.input(|s| s.key_pressed(egui::Key::F12));
    let index = if f12 {
        out.cursor_range.map(|r| r.primary.index)
    } else {
        response
            .hover_pos()
            .map(|pos| out.galley.cursor_from_pos(pos - out.galley_pos).index)
    };
    let Some(index) = index else { return };
    let byte = text
        .char_indices()
        .nth(index.into())
        .map_or(text.len(), |(i, _)| i);
    let at = text[..byte].bytes().filter(|b| *b == b'\n').count();
    let start = text[..byte].rfind('\n').map_or(0, |i| i + 1);
    let lines: Vec<_> = text.lines().collect();
    let Some(name) = lines
        .get(at)
        .and_then(|line| symbol(line, text[start..byte].chars().count()))
    else {
        return;
    };
    let activate = f12 || (response.clicked() && ui.input(|s| s.modifiers.command));
    if let Some(to) = definition(&lines, at, name) {
        response.clone().on_hover_text(format!(
            "{name} · Go to definition on line {} · F12 or Ctrl/Cmd-click",
            to + 1
        ));
        if activate {
            let offset = lines
                .iter()
                .take(to)
                .map(|s| s.chars().count() + 1)
                .sum::<usize>();
            let cursor = egui::text::CCursor::new(offset);
            out.state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
            out.state.clone().store(ui.ctx(), response.id);
            let area = out
                .galley
                .pos_from_cursor(cursor)
                .translate(out.galley_pos.to_vec2());
            ui.scroll_to_rect(area, Some(egui::Align::Center));
        }
    } else if let Some((file, line)) = syntax::builtin(name) {
        response.clone().on_hover_text(format!(
            "{name} · Built-in · F12 or Ctrl/Cmd-click to open GitHub"
        ));
        if activate {
            open_builtin(ui, file, line)
        }
    }
}

fn open_builtin(ui: &Ui, file: &str, line: usize) {
    ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
        "https://github.com/e6qu/e6paint/blob/main/crates/editor/src/animation/{file}#L{line}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symbols_jump_within_their_own_shader() {
        let lines = [
            "shader 1 0 1",
            "fn orbit(x:f32)->f32{",
            " let n = 1.0;",
            " return n+x;",
            "}",
            "fn shade()->vec4f{",
            " return vec4f(orbit(0.0));",
            "}",
            "end",
            "shader 2 0 1",
            "let n = 3.0;",
            "return n;",
            "end",
        ];
        assert_eq!(definition(&lines, 6, "orbit"), Some(1));
        assert_eq!(definition(&lines, 3, "x"), Some(1));
        assert_eq!(definition(&lines, 3, "n"), Some(2));
        assert_eq!(definition(&lines, 6, "n"), None);
        assert_eq!(definition(&lines, 11, "n"), Some(10));
        assert_eq!(definition(&lines, 11, "orbit"), None);
        assert_eq!(symbol("  dot(z,z)", 3), Some("dot"));
        assert_eq!(symbol("// dot(z,z)", 4), None);
        assert!(syntax::builtin("dot").is_some());
        assert!(syntax::builtin("mandelbrot").is_none());
    }
}
