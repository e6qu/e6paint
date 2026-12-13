mod common;
use common::{Board, board};
use e6_ui::{HudCommand, PanelAction};
use egui_kittest::kittest::Queryable;

#[test]
fn sticky_palette_dispatches_recolor() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board {
        selected: true,
        ..Default::default()
    });
    for label in ["Style", "Sticky color 3"] {
        h.get_by_label(label).click();
        h.run();
    }
    assert_eq!(
        h.state().command,
        HudCommand::Panel(PanelAction::SetColor(0xFFB3_DEDD))
    );
    Ok(())
}
