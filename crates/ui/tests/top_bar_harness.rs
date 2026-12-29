//! Exercise the real menus through their accessible names.
mod common;
use common::{Board, board};
use e6_ui::{DrawerTab, HudCommand, LibraryEntry, PanelAction};
use egui_kittest::kittest::Queryable;

#[test]
fn guide_links_round_trip_and_close_independently() -> Result<(), String> {
    let mut chrome = e6_ui::Chrome::default();
    for path in [
        "help",
        "ai",
        "ai/codex",
        "ai/claude",
        "ai/pi",
        "ai/opencode",
        "tour/drawing",
        "tour/templates",
        "tour/navigation",
        "tour/menu",
        "tour/present",
        "tour/share",
        "tour/trash",
        "tour/ai",
    ] {
        chrome.open_guide(path)?;
        assert_eq!(chrome.guide_path(), Some(path));
        chrome.close_guide();
        assert_eq!(chrome.guide_path(), None);
    }
    assert!(chrome.open_guide("ai/unknown").is_err());
    assert!(chrome.open_guide("tour/unknown").is_err());
    assert_eq!(chrome.guide_path(), None);
    Ok(())
}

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

#[test]
fn play_a_presentation_in_the_selected_palette() -> Result<(), Box<dyn std::error::Error>> {
    use e6_editor::catalog::{Preset, Scheme};
    let mut h = board(Board::default());
    for name in ["Templates", "Coast", "Play Ultrazoom"] {
        h.get_by_label(name).click();
        h.run();
    }
    assert_eq!(
        h.state().command,
        HudCommand::UseTemplate {
            template: Preset::UltraZoom,
            scheme: Scheme::Coast,
            present: true
        }
    );
    Ok(())
}

#[test]
fn edit_a_two_step_camera_button() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board {
        selected: true,
        ..Default::default()
    });
    for name in ["Arrange", "Presentation button…", "Add move", "Save button"] {
        h.get_by_label(name).click();
        h.run();
    }
    assert_eq!(h.state().command, HudCommand::SaveButton);
    let (_, steps) = h
        .state()
        .chrome
        .button_editor
        .as_ref()
        .ok_or("lost draft")?;
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[1].target.raw(), 2);
    Ok(())
}

#[test]
fn rotation_handles_are_discoverable_from_arrange() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board {
        selected: true,
        ..Default::default()
    });
    for label in ["Arrange", "Show rotation handles"] {
        h.get_by_label(label).click();
        h.run();
    }
    assert_eq!(h.state().command, HudCommand::RotationHandles);
    Ok(())
}

#[test]
fn alignment_buttons_dispatch_on_desktop_and_phone() -> Result<(), Box<dyn std::error::Error>> {
    use e6_editor::align::AlignMode::*;
    for (width, label, mode) in [
        (1280., "Align horizontal centers", CenterH),
        (1280., "Distribute horizontal centers", DistributeH),
        (1280., "Equal horizontal gaps", EqualGapsH),
        (360., "Align bottom edges", Bottom),
        (360., "Distribute vertical centers", DistributeV),
        (360., "Equal vertical gaps", EqualGapsV),
    ] {
        let mut h = board(Board {
            selected: true,
            multiple: true,
            third: true,
            ..Default::default()
        });
        h.set_size(egui::vec2(width, 800.));
        h.run();
        for button in ["Align and distribute", label] {
            h.get_by_label(button).click();
            h.run();
        }
        assert_eq!(
            h.state().command,
            HudCommand::Align(mode),
            "{width}: {label}"
        );
    }
    Ok(())
}
