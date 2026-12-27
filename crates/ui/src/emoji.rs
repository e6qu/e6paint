//! The picker and inserted artwork share the same fitted contour geometry.
use crate::{LibraryEntry, chrome::rgb};
use e6_scene::{Aabb, Element, ElementId, ElementKind, Point, Size, appearance::Appearance};
use egui::{Sense, Ui, vec2};

const SETS: &[(&str, &str, &str, u32)] = &[
    (
        "Faces",
        "😀😃😄😁😆😅😂😊😉😍😘😋😎😐😏😞😢😭😡😱😴😷😇😈😺😻🙈🙉🙊",
        "Grin|Happy|Smile|Beaming|Laugh|Sweat|Tears of joy|Blush|Wink|Love|Kiss|Yum|Cool|Neutral|Smirk|Disappointed|Sad|Crying|Angry|Scream|Sleepy|Mask|Angel|Devil|Cat|Heart eyes cat|See no evil|Hear no evil|Speak no evil",
        0xffd47708,
    ),
    (
        "Reactions",
        "👍👎👌👊✊✋✌👋👏🙌🙏💪👀💡🔥💥💯🎉🏆🎯",
        "Thumbs up|Thumbs down|OK|Fist bump|Raised fist|Hand|Peace|Wave|Clap|Celebrate|Thanks|Strong|Eyes|Idea|Fire|Boom|Hundred|Party|Trophy|Target",
        0xffdc4a52,
    ),
    (
        "Nature",
        "🐶🐱🐼🐵🐨🐰🐻🐭🐸🐝🐢🐬🐙🌱🌳🌵🌷🌻🌸🍀🍁🌍☀☁⚡❄🌈🌙",
        "Dog|Cat|Panda|Monkey|Koala|Rabbit|Bear|Mouse|Frog|Bee|Turtle|Dolphin|Octopus|Sprout|Tree|Cactus|Tulip|Sunflower|Blossom|Clover|Maple|Earth|Sun|Cloud|Lightning|Snowflake|Rainbow|Moon",
        0xff098570,
    ),
    (
        "Food & play",
        "🍎🍌🍓🍒🍉🍇🍕🍔🍟🍩🍪🎂☕🍵🍴⚽🏀🎾🎲🎮🎵🎸🎨",
        "Apple|Banana|Strawberry|Cherries|Melon|Grapes|Pizza|Burger|Fries|Doughnut|Cookie|Cake|Coffee|Tea|Meal|Football|Basketball|Tennis|Dice|Gamepad|Music|Guitar|Palette",
        0xffa245aa,
    ),
    (
        "Objects",
        "🚀✈🚗🚲🚢🏠🏁💻📱📷☎📌📎📚📅📈📊🔍🔑🔒🔔⏰⌛✂✏⚠♻❤⭐✅❌",
        "Rocket|Plane|Car|Bicycle|Ship|House|Finish|Computer|Phone|Camera|Telephone|Pin|Paperclip|Books|Calendar|Trend|Chart|Search|Key|Lock|Bell|Alarm|Hourglass|Scissors|Pencil|Warning|Recycle|Heart|Star|Check|Cross",
        0xff4063ce,
    ),
];

#[cfg(target_arch = "wasm32")]
static FONT: std::sync::OnceLock<Result<Vec<u8>, String>> = std::sync::OnceLock::new();

#[cfg(target_arch = "wasm32")]
pub fn install(font: Result<Vec<u8>, String>) -> Result<(), String> {
    FONT.set(font)
        .map_err(|_| "Emoji already initialized".to_string())
}

pub fn artwork(symbol: char) -> Result<Element, String> {
    let (_, _, _, color) = SETS
        .iter()
        .find(|(_, chars, _, _)| chars.contains(symbol))
        .ok_or_else(|| format!("Unknown emoji {symbol}"))?;
    #[cfg(target_arch = "wasm32")]
    let font = FONT
        .get()
        .ok_or("Emoji are still loading")?
        .as_ref()
        .map_err(Clone::clone)?;
    #[cfg(not(target_arch = "wasm32"))]
    let font = include_bytes!("../../render/fonts/Emoji.ttf");
    let (b, parts) = e6_editor::contours::glyph(e6_render::emoji_paths(font, symbol)?)?;
    let s = b.size();
    let scale = 80. / s.width.max(s.height);
    let bounds = Aabb::from_min_size(Point::ZERO, Size::new(scale * s.width, scale * s.height));
    let mut e = Element::new(ElementId::from_raw(1), ElementKind::Rect, bounds, *color);
    e.appearance = Some(std::sync::Arc::new(Appearance {
        contours: Some(parts),
        ..Default::default()
    }));
    Ok(e)
}

fn preview(symbol: char) -> Result<egui::Mesh, String> {
    let e = artwork(symbol)?;
    let c = e.bounds.center();
    Ok(crate::gallery::contour_mesh(
        &e,
        |p| egui::pos2((p.x - c.x) * 0.32, (p.y - c.y) * 0.32),
        rgb(e.color),
    ))
}

pub(super) fn picker(ui: &mut Ui) -> Option<LibraryEntry> {
    let mut selected = None;
    for &(title, chars, names, _) in SETS {
        ui.strong(title);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4., 4.);
            for (symbol, name) in chars.chars().zip(names.split('|')) {
                let (rect, response) = ui.allocate_exact_size(vec2(36., 36.), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let id = response.id.with(symbol);
                let mut mesh = match ui.data_mut(|d| d.get_temp::<egui::Mesh>(id)) {
                    Some(mesh) => mesh,
                    None => match preview(symbol) {
                        Ok(mesh) => {
                            ui.data_mut(|d| d.insert_temp(id, mesh.clone()));
                            mesh
                        }
                        Err(message) => {
                            ui.colored_label(ui.visuals().error_fg_color, message);
                            continue;
                        }
                    },
                };
                if response.hovered() || response.has_focus() {
                    ui.painter()
                        .rect_filled(rect, 7., ui.visuals().widgets.hovered.weak_bg_fill);
                }
                mesh.translate(rect.center().to_vec2());
                ui.painter().add(mesh);
                if response.on_hover_text(name).clicked() {
                    selected = Some(LibraryEntry::Emoji(symbol));
                }
            }
        });
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_emoji_touches_all_four_sides_of_its_box() -> Result<(), String> {
        let mut seen = std::collections::BTreeSet::new();
        for &(_, chars, names, _) in SETS {
            assert_eq!(chars.chars().count(), names.split('|').count());
            for ch in chars.chars() {
                assert!(seen.insert(ch));
                let e = artwork(ch)?;
                let points = e
                    .contours()
                    .iter()
                    .flatten()
                    .flatten()
                    .map(|p| e.contour_point(*p))
                    .collect::<Vec<_>>();
                assert_eq!(Aabb::from_points(&points), Some(e.bounds), "{ch}");
                assert!(e.bounds.size().is_positive());
                e6_editor::animation::check_fill(
                    e.appearance.as_deref().ok_or("Missing geometry")?,
                )?;
            }
        }
        assert!(seen.len() >= 130);
        Ok(())
    }
}
