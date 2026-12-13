//! Regenerate with UPDATE_SNAPSHOTS=1 for local visual review.
mod common;
use egui_kittest::SnapshotOptions;
#[test]
#[ignore = "visual review tool; regenerate the PNG locally with UPDATE_SNAPSHOTS=1"]
fn render_layout_snapshot() -> Result<(), Box<dyn std::error::Error>> {
    let mut harness = common::board(common::Board::default());
    let options =
        SnapshotOptions::default().output_path("../../target/layout-snapshots/current.png");
    harness.snapshot_options("layout", &options);
    harness.run();
    Ok(())
}
