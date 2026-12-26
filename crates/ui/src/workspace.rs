//! The shared tab and window operations used by both chrome and automation.
mod inspector;
use crate::{Chrome, DrawerTab, TabChange, floating::Floating};
use e6_scene::Element;
pub use inspector::{Page, ShapeSource, Workspace};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum WorkspaceAction {
    Canvas(TabChange),
    Repl(TabChange),
    Window {
        name: WindowName,
        state: WindowState,
    },
    Layout {
        name: WindowName,
        rect: [f32; 4],
    },
    Source(Page),
    Logging(bool),
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowName {
    Scenes,
    Repl,
    Code,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowState {
    Open,
    Close,
    Minimize,
    Maximize,
    Restore,
}

impl Chrome {
    fn window(&mut self, name: WindowName) -> (bool, &mut Floating) {
        match name {
            WindowName::Scenes => (
                self.controls.panel == Some(DrawerTab::Scenes),
                &mut self.scene_window,
            ),
            WindowName::Code => (self.workspace.open, &mut self.workspace.window),
            WindowName::Repl => (self.macros.console.open, &mut self.macros.console.window),
        }
    }

    pub fn window_states(&mut self) -> [(WindowName, WindowState, Option<[f32; 4]>); 3] {
        use WindowState::*;
        [WindowName::Scenes, WindowName::Repl, WindowName::Code].map(|name| {
            let (open, window) = self.window(name);
            let mode = if window.minimized {
                Minimize
            } else if !open {
                Close
            } else if window.maximized {
                Maximize
            } else {
                Open
            };
            (name, mode, window.rect)
        })
    }

    pub fn tab_events(&mut self) -> impl Iterator<Item = WorkspaceAction> {
        [
            self.tabs.clicked.take().map(WorkspaceAction::Canvas),
            self.macros
                .console
                .tabs
                .clicked
                .take()
                .map(WorkspaceAction::Repl),
        ]
        .into_iter()
        .flatten()
    }

    pub fn apply_workspace(
        &mut self,
        action: WorkspaceAction,
        es: &[Element],
    ) -> Result<(), String> {
        use WindowState::*;
        use WorkspaceAction::*;
        match action {
            Canvas(change) => {
                let previous = self.tabs.active();
                self.tabs.apply(change)?;
                self.finish_tab_change(previous);
            }
            Repl(change) => self.macros.console.tabs.apply(change)?,
            Logging(enabled) => self.workspace.paused = !enabled,
            Source(page) => {
                let code = &mut self.workspace;
                if code.draft.is_some() {
                    return Err("Finish the board draft before changing source".into());
                }
                let old = std::mem::replace(&mut code.page, page);
                if !matches!(code.page, Page::Actions | Page::Board) && code.source(es).is_none() {
                    code.page = old;
                    return Err("Missing scene or shader source".into());
                }
                code.open = true;
                code.window.minimized = false;
            }
            Window { name, state } => {
                let open = !matches!(state, Close | Minimize);
                let (_, w) = self.window(name);
                w.minimized = state == Minimize;
                if matches!(state, Maximize | Restore | Close) {
                    w.maximized = state == Maximize
                }
                match name {
                    WindowName::Scenes if open => self.panel = Some(DrawerTab::Scenes),
                    WindowName::Scenes if self.panel == Some(DrawerTab::Scenes) => {
                        self.panel = None
                    }
                    WindowName::Scenes => {}
                    WindowName::Code => self.workspace.open = open,
                    WindowName::Repl => self.macros.console.open = open,
                }
            }
            Layout {
                name,
                rect: [left, top, right, bottom],
            } => {
                let rect =
                    egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom));
                if !rect.is_finite()
                    || !rect.is_positive()
                    || rect.width() > 16384.
                    || rect.height() > 16384.
                {
                    return Err("Use a positive window rectangle in screen points".into());
                }
                self.apply_workspace(
                    Window {
                        name,
                        state: Restore,
                    },
                    es,
                )?;
                let (_, window) = self.window(name);
                window.requested = Some(rect);
                window.rect = Some([left, top, right, bottom]);
            }
        }
        Ok(())
    }
}
