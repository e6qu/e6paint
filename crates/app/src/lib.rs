//! e6paint application shell: eframe + egui + Vello composition.
//!
//! This shell crate owns every impure boundary: GPU, window, DOM, and storage. Core logic
//! stays in the core crates.
//! The GPU callback and egui overlays share one viewport for board rendering and input.

pub mod app;
pub mod collab_ws;
pub mod gfx;
pub mod storage;

pub use app::{BoardApi, BoardCommand, E6App, ExportFormat};
#[cfg(not(target_arch = "wasm32"))]
pub mod server;
