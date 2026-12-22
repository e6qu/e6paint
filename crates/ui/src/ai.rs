use crate::{chrome, icons::Icon};
use egui::{Color32, Context, Id, Modal, RichText, Ui, vec2};

const RELEASES: &str = "https://github.com/e6qu/e6paint/releases/latest";
const INSTALL: &str = "https://github.com/e6qu/e6paint/blob/main/docs/releases.md#cli-and-mcp";
const SHARED: &str = "https://github.com/e6qu/e6paint/blob/main/MCP.md#shared-board";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Agent {
    Codex,
    Claude,
    Pi,
    OpenCode,
}

impl Agent {
    const ALL: [Self; 4] = [Self::Codex, Self::Claude, Self::Pi, Self::OpenCode];

    fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Pi => "Pi",
            Self::OpenCode => "OpenCode 2",
        }
    }

    fn register(self) -> &'static str {
        match self {
            Self::Codex => "codex mcp add e6paint -- \"$server\"",
            Self::Claude => "claude mcp add --scope user --transport stdio e6paint -- \"$server\"",
            Self::Pi => "pi mcp add e6paint -- \"$server\"",
            Self::OpenCode => "opencode mcp add --global e6paint -- \"$server\"",
        }
    }

    fn verify(self) -> &'static str {
        match self {
            Self::Codex => "codex mcp get e6paint",
            Self::Claude => "claude mcp list",
            Self::Pi => "pi mcp list",
            Self::OpenCode => "opencode mcp list",
        }
    }

    fn commands(self, windows: bool) -> String {
        if windows {
            let register = self.register().replace("\"$server\"", "$server");
            format!(
                "$server = (Resolve-Path .\\e6paint-mcp.exe).Path\n& $server --version\n{register}\n{}",
                self.verify()
            )
        } else {
            format!(
                "server=\"$PWD/e6paint-mcp\"\n\"$server\" --version\n{}\n{}",
                self.register(),
                self.verify()
            )
        }
    }
}

pub(crate) struct Setup {
    agent: Agent,
    windows: Option<bool>,
    copied: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            agent: Agent::Codex,
            windows: None,
            copied: false,
        }
    }
}

pub(crate) fn button(ui: &mut Ui) -> egui::Response {
    ui.add_sized(
        vec2(42., 32.),
        egui::Button::new(RichText::new("AI").strong().color(Color32::WHITE)).fill(chrome::ACCENT),
    )
    .on_hover_text("Download CLI and MCP tools and connect an agent")
}

impl Setup {
    pub(crate) fn show(&mut self, ctx: &Context) -> bool {
        let size = ctx.content_rect().size();
        let mut close = false;
        let modal = Modal::new(Id::unique("ai setup"))
            .frame(chrome::surface(ctx, 14).corner_radius(12.))
            .show(ctx, |ui| {
                ui.set_width((size.x - 56.).clamp(170., 520.));
                ui.horizontal(|ui| {
                    ui.heading("AI setup");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = chrome::glyph(ui, Icon::Close, "Close AI setup", false, 32.).clicked();
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height((size.y - 126.).max(80.)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.;
                    link(ui, "Download CLI and MCP", RELEASES);
                    ui.label("Choose the e6paint-cli and e6paint-mcp archives for your system and extract them.");
                    link(ui, "Find the right archive and check your download", INSTALL);
                    ui.separator();
                    ui.strong("Connect an agent");
                    ui.horizontal_wrapped(|ui| {
                        for agent in Agent::ALL {
                            if ui.selectable_label(self.agent == agent, agent.name()).clicked() {
                                self.agent = agent;
                                self.copied = false;
                            }
                        }
                    });

                    let windows = self.windows.unwrap_or(ctx.os() == egui::os::OperatingSystem::Windows);
                    ui.horizontal_wrapped(|ui| {
                        for (label, platform) in [("macOS / Linux", false), ("Windows PowerShell", true)] {
                            if ui.selectable_label(windows == platform, label).clicked() {
                                self.windows = Some(platform);
                                self.copied = false;
                            }
                        }
                    });
                    ui.label("Run these commands from the extracted MCP folder.");
                    let commands = self.agent.commands(windows);
                    egui::Frame::new()
                        .fill(ui.visuals().widgets.inactive.weak_bg_fill)
                        .corner_radius(7.)
                        .inner_margin(8.)
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(&commands).monospace()).wrap());
                        });
                    if ui.button(if self.copied { "Copied" } else { "Copy commands" }).clicked() {
                        ctx.copy_text(commands);
                        self.copied = true;
                    }
                    ui.label("Start a new agent session and ask it to call board_read. This setup starts a private board.");
                    link(ui, "Connect to an existing board", SHARED);
                });
            });
        close || modal.should_close()
    }
}

fn link(ui: &mut Ui, label: &str, url: &str) {
    ui.add(egui::Hyperlink::from_label_and_url(label, url).open_in_new_tab(true));
}
