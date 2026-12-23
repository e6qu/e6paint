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
        ("Hand   H", Tool::Pan),
        ("Select   V", Tool::Select),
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

#[test]
fn tutorial_is_a_direct_toolbar_action() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board {
        active: Tool::Pen,
        ..Default::default()
    });
    h.get_by_label("Tutorial").click();
    h.run();
    assert_eq!(h.state().command, HudCommand::Tutorial);
    assert_eq!(h.state().chrome.panel, None);
    Ok(())
}

#[test]
fn pin_a_shape_switch_tools_then_unpin() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board::default());
    for label in [
        "Shapes and lines   S",
        "Diamond",
        "Pin Diamond to toolbar",
        "Sticky note   N",
        "Sticky color 3",
    ] {
        h.get_by_label(label).click();
        h.run();
        assert_eq!(h.state().chrome.panel, None);
    }
    assert_eq!(h.state().active, Tool::Sticky);
    assert_eq!(h.state().chrome.note_color(), 0xFFB3_DEDD);
    h.get_by_label("Pinned · Diamond").click();
    h.run();
    assert_eq!(h.state().active, Tool::Rect);
    assert_eq!(h.state().chrome.form, e6_scene::Form::Diamond);
    h.get_by_label("Unpin Diamond").click();
    h.run();
    assert!(h.query_by_label("Pinned · Diamond").is_none());
    Ok(())
}

#[test]
fn help_is_available_while_drawing_selecting_or_viewing() -> Result<(), Box<dyn std::error::Error>>
{
    for state in [
        Board {
            active: Tool::Pen,
            ..Default::default()
        },
        Board {
            selected: true,
            ..Default::default()
        },
        Board {
            read_only: true,
            ..Default::default()
        },
    ] {
        let mut h = board(state);
        h.get_by_label("Help").click();
        h.run();
        assert_eq!(h.state().chrome.panel, Some(e6_ui::DrawerTab::Help));
        h.get_by_label("Browse tutorials").click();
        h.run();
        assert_eq!(h.state().command, HudCommand::Tutorial);
        assert_eq!(h.state().chrome.panel, None);
    }
    Ok(())
}

#[test]
fn drawing_has_independent_fill_and_line_controls() -> Result<(), Box<dyn std::error::Error>> {
    for (button, choice) in [
        ("Fill color", "Sticky color 3"),
        ("Line color", "Ink color 4"),
        ("Fill style", "Crosshatch"),
        ("Line style", "Dashed"),
    ] {
        let mut h = board(Board {
            active: Tool::Rect,
            ..Default::default()
        });
        for label in [button, choice] {
            h.get_by_label(label).click();
            h.run();
        }
        let d = h.state().chrome.drawing;
        match button {
            "Fill color" => assert_eq!(d.fill, 0xffb3dedd),
            "Line color" => assert_eq!(d.pen.color, 0xff2e5e8e),
            "Fill style" => assert_eq!(d.fill_style, e6_scene::FillStyle::Crosshatch),
            _ => assert_eq!(d.pattern, e6_scene::Pattern::Dashed),
        }
    }
    Ok(())
}

#[test]
fn work_area_is_visible_to_viewers_and_creation_is_author_only()
-> Result<(), Box<dyn std::error::Error>> {
    for read_only in [false, true] {
        let mut h = board(Board {
            read_only,
            ..Default::default()
        });
        h.get_by_label(if read_only {
            "Work area"
        } else {
            "+ Create & browse"
        })
        .click();
        h.run();
        assert_eq!(h.state().chrome.panel, Some(e6_ui::DrawerTab::WorkArea));
        for label in ["+ Presentation", "+ Animation", "+ Shader"] {
            assert_eq!(h.query_by_label(label).is_some(), !read_only);
        }
        if !read_only {
            h.get_by_label("+ Animation").click();
            h.run();
            assert!(matches!(
                h.state().chrome.work_action,
                Some(e6_ui::WorkAction::Animation)
            ));
        }
    }
    Ok(())
}
