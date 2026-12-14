mod common;
use common::{Board, board};
use egui_kittest::kittest::Queryable;

#[test]
fn pen_options_dispatch_width_and_color() -> Result<(), Box<dyn std::error::Error>> {
    let mut h = board(Board::default());
    assert!(h.query_by_label("Thick").is_none());
    assert_eq!(h.state().chrome.drawing.pen.width, e6_ui::PEN_WIDTHS[2].1);
    h.get_by_label("Pen — 3").click();
    h.run();
    for (label, width) in e6_ui::PEN_WIDTHS {
        h.get_by_label(label).click();
        h.run();
        assert_eq!(h.state().chrome.drawing.pen.width, width);
    }
    for label in ["Thick", "Pen color 4"] {
        h.get_by_label(label).click();
        h.run();
    }
    assert_eq!(h.state().chrome.drawing.pen.width, 6.);
    assert_eq!(h.state().chrome.drawing.pen.color, 0xFF2E_5E8E);
    Ok(())
}
