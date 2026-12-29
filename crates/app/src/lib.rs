//! e6paint application shell: eframe + egui + Vello composition.
//! Bézier handles edit the source stroke even when it renders as a shader image.
//! The Actions log updates retained geometry in place and preserves brush edits as operations.
//! Scene REPLs retain private bindings and drafts. The read-only action log renders
//! explicit edits as scene calls and ignores idle frames and automatic window layout.
//! Board JSON remains the editable document source.
//! Layout translates each group's pivot with the group and commits one undo entry.
//! Board reads expose one world pivot per independently rotating object or group.
//! The board controller applies merge, split and recording scene edits across all clients.
//!
//! This shell crate owns every impure boundary: GPU, window, DOM, and storage. Core logic
//! stays in the core crates.
//! The scene renderer and egui overlays share one viewport for board rendering and input.
//! Account MCP uses OAuth. Guest boards have private UUID links and separate storage.
//! Static guest boards stay in IndexedDB. Hosted guests use revision-checked snapshots.
//! HTTP, MCP, CLI and browser requests use the board controller. Live hosts schedule
//! editor screenshots on the next settled frame. Headless views use the SVG rasterizer.
//! The work area and creation commands share document IDs across all clients.
//! Tutorial commands use a separate practice document and per-lesson drafts.

pub mod app;
pub mod collab_ws;
#[cfg(not(target_arch = "wasm32"))]
pub mod gfx;
#[cfg(target_arch = "wasm32")]
mod room_outbox;
pub mod storage;

pub use app::{
    BoardApi, BoardCommand, E6App, ExportFormat, ExportScope, Navigation, ProjectionAction,
    ScreenshotScope, Target,
};
#[cfg(not(target_arch = "wasm32"))]
pub mod server;
