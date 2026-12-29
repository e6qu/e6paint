use crate::{chrome, icons::Icon};
use egui::{Context, Id, Modal, RichText, Ui};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Agent {
    #[default]
    Url,
    Codex,
    Claude,
    Pi,
    OpenCode,
}

impl Agent {
    const ALL: [Self; 5] = [
        Self::Url,
        Self::Codex,
        Self::Claude,
        Self::Pi,
        Self::OpenCode,
    ];

    fn path(self) -> &'static str {
        match self {
            Self::Url => "ai",
            Self::Codex => "ai/codex",
            Self::Claude => "ai/claude",
            Self::Pi => "ai/pi",
            Self::OpenCode => "ai/opencode",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Url => "Server URL",
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Pi => "Pi",
            Self::OpenCode => "OpenCode 2",
        }
    }
    fn setup(self) -> &'static str {
        match self {
            Self::Url => "https://paint.dev.e6qu.dev/api/v1/account/mcp",
            Self::Codex => {
                "codex -c mcp_oauth_callback_port=17653 mcp add e6paint-cloud --url https://paint.dev.e6qu.dev/api/v1/account/mcp --oauth-client-id e6paint-mcp"
            }
            Self::Claude => {
                "claude mcp add --scope user --transport http --client-id e6paint-mcp --callback-port 17654 e6paint-cloud https://paint.dev.e6qu.dev/api/v1/account/mcp"
            }
            Self::Pi => {
                "pi mcp add e6paint-cloud --url https://paint.dev.e6qu.dev/api/v1/account/mcp --oauth-client-id e6paint-mcp --oauth-callback-port 17653
pi mcp login e6paint-cloud"
            }
            Self::OpenCode => {
                r#"{"mcp":{"servers":{"e6paint-cloud":{"type":"remote","url":"https://paint.dev.e6qu.dev/api/v1/account/mcp","oauth":{"client_id":"e6paint-mcp","scope":"e6paint.mcp","redirect_uri":"http://127.0.0.1:17655/callback"}}}}}"#
            }
        }
    }
    fn instructions(self) -> &'static str {
        match self {
            Self::Url => {
                "Choose Streamable HTTP and OAuth in your client. If asked, use client ID e6paint-mcp and scope e6paint.mcp."
            }
            Self::Codex => {
                "Paste into your terminal. Codex prints the authorization link. To sign in again, run codex -c mcp_oauth_callback_port=17653 mcp login e6paint-cloud."
            }
            Self::Claude => {
                "Paste into your terminal. In Claude Code, open /mcp, select e6paint-cloud and choose Authenticate."
            }
            Self::Pi => "Paste both lines into your terminal. Pi prints the authorization link.",
            Self::OpenCode => {
                "Create opencode.jsonc with this block or merge the server entry into your existing config. Then run opencode mcp auth --standalone e6paint-cloud."
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Setup {
    agent: Agent,
    copied: bool,
}

pub(crate) fn button(ui: &mut Ui) -> egui::Response {
    chrome::glyph(ui, Icon::Agent, "AI setup", true, 32.)
        .on_hover_text("Connect an agent to your saved board with OAuth")
}

impl Setup {
    pub(crate) fn path(&self) -> &'static str {
        self.agent.path()
    }

    pub(crate) fn from_path(path: &str) -> Option<Self> {
        let agent = Agent::ALL.into_iter().find(|agent| agent.path() == path)?;
        Some(Self {
            agent,
            copied: false,
        })
    }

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
                        if chrome::glyph(ui, Icon::Duplicate, "Copy setup", self.copied, 32.).clicked() {
                            ctx.copy_text(self.agent.setup().into());
                            self.copied = true;
                        }
                        if self.copied { ui.label("Copied"); }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false,false]).max_height((size.y - 126.).clamp(80., 340.)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.;

                    ui.label("Your agent can read and edit the board saved on paint.dev.e6qu.dev. Unsaved canvas edits stay local.");
                    ui.strong("1. Copy the setup for your MCP client");
                    ui.horizontal_wrapped(|ui| {
                        for agent in Agent::ALL {
                            if ui.selectable_label(self.agent == agent, agent.name()).clicked() {
                                self.agent = agent;
                                self.copied = false;
                            }
                        }
                    });
                    egui::Frame::new()
                        .fill(ui.visuals().widgets.inactive.weak_bg_fill)
                        .corner_radius(7.)
                        .inner_margin(8.)
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(self.agent.setup()).monospace()).wrap());
                        });
                    ui.label(self.agent.instructions());
                    ui.strong("2. Approve access in your browser");
                    ui.label("Open the sign-in link from your client. Sign in with Shauth and approve access. Return to your agent and ask it to call board_read.");
                    ui.horizontal_wrapped(|ui| {
                        ui.hyperlink_to("Connection help", "https://github.com/e6qu/e6paint/blob/main/MCP.md#troubleshooting");
                        ui.hyperlink_to("Guest board", if cfg!(target_arch="wasm32") { "./#guest" } else { "https://paint.dev.e6qu.dev/#guest" });
                    });
                });
            });
        close || modal.should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_instructions_match_every_portal_command() {
        let guide = include_str!("../../../docs/releases.md");
        let setup = include_str!("../../../MCP.md");
        for agent in Agent::ALL {
            for doc in [guide, setup] {
                assert!(
                    doc.contains(agent.setup()),
                    "Missing setup for {}",
                    agent.name()
                );
            }
            assert!(agent.setup().contains(Agent::Url.setup()));
        }
    }
}
