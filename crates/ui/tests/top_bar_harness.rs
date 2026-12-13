//! Exercise the real menus through their accessible names.
mod common;
use common::{Board, board};
use e6_ui::{DrawerTab, HudCommand, LibraryEntry, PanelAction};
use egui_kittest::kittest::Queryable;

#[test]
fn board_actions_dispatch() -> Result<(), Box<dyn std::error::Error>> {
    for (path, expected) in [
        (vec!["Undo"], HudCommand::Undo),
        (vec!["Redo"], HudCommand::Redo),
        (vec!["Present"], HudCommand::Present),
        (
            vec!["Main menu", "Export", "SVG (cmd/ctrl+E)"],
            HudCommand::ExportSvg,
        ),
        (
            vec!["Main menu", "Reset board…", "Reset"],
            HudCommand::Reset,
        ),
        (vec!["Share", "Export SVG"], HudCommand::ExportSvg),
        (
            vec!["Templates", "Sticky note"],
            HudCommand::Panel(PanelAction::Insert(LibraryEntry::Sticky)),
        ),
        (vec!["Fit to screen"], HudCommand::Fit),
    ] {
        let mut h = board(Board::default());
        for label in &path {
            h.get_by_label(label).click();
            h.run();
        }
        assert_eq!(h.state().command, expected, "{path:?}");
    }
    Ok(())
}

#[test]
fn undo_disabled_without_history() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board {
        can_undo: false,
        ..Default::default()
    });
    h.get_by_label("Undo").click();
    h.run();
    assert_eq!(h.state().command, HudCommand::None);
    Ok(())
}

#[test]
fn selection_actions_and_diagram_tools() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board {
        selected: true,
        ..Default::default()
    });
    for label in ["Arrange", "Group"] {
        h.get_by_label(label).click();
        h.run();
    }
    assert_eq!(h.state().command, HudCommand::Group);
    for label in ["More tools", "Diagram code"] {
        h.get_by_label(label).click();
        h.run();
    }
    assert_eq!(h.state().chrome.panel, Some(DrawerTab::Code));
    h.get_by_label("Expand").click();
    h.run();
    assert_eq!(
        h.state().command,
        HudCommand::Code(e6_ui::CodeAction::Expand)
    );
    Ok(())
}
