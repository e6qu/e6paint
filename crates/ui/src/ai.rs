use crate::{chrome, icons::Icon};
use egui::{Context, Id, Modal, RichText, Ui};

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

    fn commands(self, windows: bool, remote: bool, source: bool) -> String {
        let name = if remote { "e6paint-cloud" } else { "e6paint" };
        let add = match self {
            Self::Codex => "codex mcp add",
            Self::Claude => "claude mcp add --scope user --transport stdio",
            Self::Pi => "pi mcp add",
            Self::OpenCode => "opencode mcp add --global",
        };
        let verify = match self {
            Self::Codex => format!("codex mcp get {name}"),
            Self::Claude => "claude mcp list".into(),
            Self::Pi => "pi mcp list".into(),
            Self::OpenCode => format!(
                "opencode debug config --standalone | {} {name}",
                if windows { "Select-String" } else { "grep" }
            ),
        };
        let (run, exe) = match (windows, source) {
            (false, false) => ("./e6paint-mcp", r#""$(pwd -P)/e6paint-mcp""#),
            (true, false) => (
                r".\e6paint-mcp.exe",
                r"(Resolve-Path .\e6paint-mcp.exe).Path",
            ),
            (false, true) => ("e6paint-mcp", r#""$(command -v e6paint-mcp)""#),
            (true, true) => ("e6paint-mcp", "(Get-Command e6paint-mcp.exe).Source"),
        };
        let mut lines = Vec::new();
        if source {
            lines.push("cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app".to_owned());
        }
        lines.push(format!("{run} --version"));
        if remote {
            lines.push(format!("{run} --public login"));
        }
        let args = if remote { " --public" } else { "" };
        lines.push(format!("{add} {name} -- {exe}{args}"));
        lines.push(verify);
        lines.join(" &&\n")
    }
}

pub(crate) struct Setup {
    agent: Agent,
    windows: Option<bool>,
    copied: bool,
    remote: bool,
    source: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            agent: Agent::Codex,
            windows: None,
            copied: false,
            remote: false,
            source: true,
        }
    }
}

pub(crate) fn button(ui: &mut Ui) -> egui::Response {
    chrome::glyph(ui, Icon::Agent, "AI setup", true, 32.)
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
                        if chrome::glyph(ui, Icon::Duplicate, "Copy setup commands", self.copied, 32.).clicked() {
                            let windows = self.windows.unwrap_or(ctx.os() == egui::os::OperatingSystem::Windows);
                            ctx.copy_text(self.agent.commands(windows, self.remote, self.remote && self.source));
                            self.copied = true;
                        }
                        if self.copied { ui.label("Copied"); }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height((size.y - 126.).max(80.)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.;
                    ui.horizontal_wrapped(|ui| {
                        for (remote, label) in [(false, "Private board"), (true, "Saved online board")] {
                            if ui.selectable_label(remote == self.remote, label).clicked() {
                                self.remote = remote;
                                self.copied = false;
                            }
                        }
                    });
                    if self.remote {
                        ui.label("Connect to your saved board on paint.dev.e6qu.dev. The agent can read and change it.");
                        if ui.checkbox(&mut self.source, "Build from main with Cargo (required for v1.2.1 users)").changed() {
                            self.copied = false;
                        }
                    }
                    let source = self.remote && self.source;
                    if source {
                        ui.label("Requires Rust and the native build dependencies. Run in a terminal with Cargo on PATH.");
                        link(ui, "Build prerequisites", "https://github.com/e6qu/e6paint#development");
                    } else {
                        link(ui, "Download CLI and MCP", RELEASES);
                        ui.label("Extract the MCP archive into a permanent folder. Open a terminal there.");
                        link(ui, "Verify your download", INSTALL);
                    }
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
                        for (label, platform) in [("macOS / Linux", false), ("PowerShell 7+", true)] {
                            if ui.selectable_label(windows == platform, label).clicked() {
                                self.windows = Some(platform);
                                self.copied = false;
                            }
                        }
                    });
                    ui.label(if self.remote {"Use the copy icon beside Close. Paste into your terminal and open the printed sign-in URL."}else{"Click the copy icon beside Close and paste into your terminal. The agent starts a temporary board."});
                    let commands = self.agent.commands(windows, self.remote, source);
                    egui::Frame::new()
                        .fill(ui.visuals().widgets.inactive.weak_bg_fill)
                        .corner_radius(7.)
                        .inner_margin(8.)
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(&commands).monospace()).wrap());
                        });
                    ui.label("Start a new agent session and ask it to call board_read.");
                    link(ui, "Connect to an existing board", SHARED);
                });
            });
        close || modal.should_close()
    }
}

fn link(ui: &mut Ui, label: &str, url: &str) {
    ui.add(egui::Hyperlink::from_label_and_url(label, url).open_in_new_tab(true));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_instructions_match_every_portal_command() -> Result<(), String> {
        let guide = include_str!("../../../docs/releases.md");
        for agent in Agent::ALL {
            for windows in [false, true] {
                for (remote, source) in [(false, false), (true, false), (true, true)] {
                    let block = agent.commands(windows, remote, source);
                    if !guide.contains(&block) {
                        return Err(format!("Missing setup block for {}: {block}", agent.name()));
                    }
                }
            }
        }
        Ok(())
    }
}
