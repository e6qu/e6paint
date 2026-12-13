mod common;
use common::{Board, board};
use e6_ui::{HudCommand, Tool};
use egui_kittest::kittest::Queryable;

#[test]
fn rail_picks_tools() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board::default());
    assert_eq!(h.state().command, HudCommand::None);
    for (label, t) in [
        ("Pen — 3", Tool::Pen),
        ("Frame — 9", Tool::Frame),
        ("Select / Hand   V / H", Tool::Pan),
    ] {
        h.get_by_label(label).click();
        h.run();
        assert_eq!(h.state().command, HudCommand::Tool(t));
    }
    Ok(())
}

#[test]
fn viewers_keep_navigation_without_editing() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board {
        read_only: true,
        ..Default::default()
    });
    assert!(h.query_by_label("Pen — 3").is_none());
    h.get_by_label("Zoom in").click();
    h.run();
    assert_eq!(h.state().command, HudCommand::Zoom(1.2));
    Ok(())
}
