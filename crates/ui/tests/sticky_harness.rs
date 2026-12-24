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
    for label in ["Fill color", "Sticky color 3"] {
        h.get_by_label(label).click();
        h.run();
    }
    assert_eq!(
        h.state().command,
        HudCommand::Panel(PanelAction::SetColor(0xFFB3_DEDD))
    );
    Ok(())
}

#[test]
fn sticky_typography_dispatches_individual_properties() -> Result<(), Box<dyn std::error::Error>> {
    use e6_ui::TextChange;
    for (path, expected) in [
        (vec!["Increase font size"], HudCommand::FontSize(26.)),
        (vec!["Decrease font size"], HudCommand::FontSize(22.)),
        (vec!["Bold"], HudCommand::Format(TextChange::Bold(true))),
        (
            vec!["Aa  24", "Mono"],
            HudCommand::Format(TextChange::Family(e6_scene::Family::Mono)),
        ),
        (
            vec!["Aa  24", "Auto fit"],
            HudCommand::Format(TextChange::AutoFit(true)),
        ),
        (vec!["Aa  24", "32"], HudCommand::FontSize(32.)),
        (
            vec!["Align text left"],
            HudCommand::Format(TextChange::Align(e6_scene::TextAlign::Left)),
        ),
        (
            vec!["Center text"],
            HudCommand::Format(TextChange::Align(e6_scene::TextAlign::Center)),
        ),
        (
            vec!["Align text right"],
            HudCommand::Format(TextChange::Align(e6_scene::TextAlign::Right)),
        ),
    ] {
        let mut h = board(Board {
            selected: true,
            ..Default::default()
        });
        for name in path {
            h.get_by_label(name).click();
            h.run();
        }
        assert_eq!(h.state().command, expected);
    }
    Ok(())
}

#[test]
fn separate_paper_and_shape_show_both_merge_entries_and_a_shared_color_menu()
-> Result<(), Box<dyn std::error::Error>> {
    let multi = || {
        board(Board {
            selected: true,
            multiple: true,
            ..Default::default()
        })
    };
    const MERGE: &str = "Merge / Combine shapes";
    let blank = board(Board::default());
    assert_eq!(blank.query_all_by_label(MERGE).count(), 1);
    for index in 0..2 {
        let mut h = multi();
        assert_eq!(h.query_all_by_label(MERGE).count(), 2);
        h.query_all_by_label(MERGE)
            .nth(index)
            .ok_or("Missing standalone Merge")?
            .click();
        h.run();
        h.get_by_label("Union").click();
        h.run();
        assert_eq!(
            h.state().command,
            HudCommand::CombineShapes(e6_scene::appearance::BooleanOp::Union)
        );
    }
    for (name, cmd) in [
        ("Fill color", HudCommand::FillColor(0xFFB3_DEDD)),
        ("Line color", HudCommand::LineColor(0xFFB3_DEDD)),
        ("Flip horizontally", HudCommand::FlipHorizontal),
        ("Flip vertically", HudCommand::FlipVertical),
    ] {
        let mut h = multi();
        let labels = if name.starts_with("Flip") {
            vec!["Arrange", name]
        } else {
            vec!["Color", name, "Sticky color 3"]
        };
        for label in labels {
            h.get_by_label(label).click();
            h.run();
        }
        assert_eq!(h.state().command, cmd);
    }
    Ok(())
}
