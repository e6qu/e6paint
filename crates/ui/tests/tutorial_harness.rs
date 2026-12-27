mod common;

use common::{Board, board};
use e6_ui::{HudCommand, LessonAction, TutorialCategory, tutorial_hub};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

#[test]
fn category_chooser_fits_a_phone_and_opens_drawing() -> Result<(), Box<dyn std::error::Error>> {
    let mut hub = Harness::builder()
        .with_size(egui::vec2(320., 600.))
        .build_ui_state(
            |ui, selected| {
                if let Some(action) = tutorial_hub(ui, None) {
                    *selected = Some(action);
                }
            },
            None,
        );
    for label in [
        "Take the board tour",
        "Shapes and Drawing",
        "Agile Boards",
        "Animations",
        "Shaders",
    ] {
        assert!(hub.query_by_label(label).is_some(), "{label}");
    }
    hub.get_by_label("Shapes and Drawing").click();
    hub.run();
    assert!(matches!(
        hub.state(),
        Some(LessonAction::Category {
            category: TutorialCategory::Shapes
        })
    ));
    Ok(())
}

#[test]
fn live_tour_navigates_and_can_return_to_tutorial() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = Board::default();
    state.chrome.start_tour();
    let mut harness = board(state);
    harness.run();
    assert!(harness.query_by_label("Drawing tools").is_some());
    harness.get_by_label("Next").click();
    harness.run();
    assert!(harness.query_by_label("2 / 8").is_some());
    harness.get_by_label("Back").click();
    harness.run();
    assert!(harness.query_by_label("Drawing tools").is_some());
    harness.get_by_label("Skip").click();
    harness.run();
    assert_eq!(harness.state().command, HudCommand::Tutorial);
    Ok(())
}

#[test]
fn ai_and_trash_have_distinct_entry_points() -> Result<(), Box<dyn std::error::Error>> {
    let mut harness = board(Board::default());
    harness.get_by_label("AI setup").click();
    harness.run();
    assert_eq!(harness.state().command, HudCommand::Ai);

    let mut state = Board::default();
    state.chrome.open_ai();
    let mut setup = board(state);
    setup.run();
    for label in [
        "Download CLI and MCP",
        "Codex",
        "Claude Code",
        "Pi",
        "OpenCode 2",
        "Copy setup commands",
        "Private board",
        "Saved online board",
    ] {
        assert!(setup.query_by_label(label).is_some(), "{label}");
    }

    let mut trash = board(Board::default());
    trash.get_by_label("Trash · Clear local data…").click();
    trash.run();
    assert_eq!(trash.state().command, HudCommand::None);
    trash.get_by_label("Cancel").click();
    trash.run();
    assert_eq!(trash.state().command, HudCommand::None);
    assert!(trash.query_by_label("Clear local data?").is_none());
    Ok(())
}
