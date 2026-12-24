//! World-space typesetting shared by the GPU overlay, SVG and the PNG worker.
//! Wrapping is independent of zoom, device scale and host font availability.
use e6_scene::{Element, ElementKind, Family, Form, TextAlign};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug)]
pub struct Label {
    pub text: String,
    pub size: f32,
    pub width: f32,
    pub align: TextAlign,
}

pub const LEADING: f32 = 1.18;

struct Unit<'a> {
    text: &'a str,
    width: f32,
}

fn wrap<'a>(units: &[Unit<'a>], limit: f32, emit: impl FnMut(&'a str)) -> usize {
    let mut emit = emit;
    let mut width = 0.;
    let mut rows = 1;
    let mut spaces = 0.;
    let mut pending = 0;
    for (i, u) in units.iter().enumerate() {
        if u.text == "\n" {
            emit("\n");
            rows += 1;
            width = 0.;
            spaces = 0.;
            pending = i + 1;
        } else if u.text.trim().is_empty() {
            spaces += u.width;
        } else {
            if width > 0. && width + spaces + u.width > limit {
                emit("\n");
                rows += 1;
                width = 0.;
            }
            if width > 0. && spaces > 0. {
                for space in &units[pending..i] {
                    emit(space.text);
                }
                width += spaces;
            }
            spaces = 0.;
            pending = i + 1;
            emit(u.text);
            width += u.width;
        }
    }
    rows
}

pub fn line_wrap_width(e: &Element) -> f32 {
    280. * (e.font_size / 16.)
}

// Keep the embedded font data in one code generation unit for both
// layout and sampled operands. Inlining duplicates both fonts in wasm.
#[inline(never)]
pub(super) fn face(family: Family) -> Result<ttf_parser::Face<'static>, String> {
    let bytes = match family {
        Family::Sans => epaint_default_fonts::UBUNTU_LIGHT,
        Family::Mono => epaint_default_fonts::HACK_REGULAR,
    };
    ttf_parser::Face::parse(bytes, 0).map_err(|err| err.to_string())
}

pub fn layout(e: &Element) -> Result<Label, String> {
    let bounds = e.bounds.size();
    let t = e.diagram.typography;
    let width = if e.is_line() {
        line_wrap_width(e)
    } else if e.kind == ElementKind::Text || e.kind == ElementKind::Frame {
        (bounds.width - 12.).max(1.)
    } else {
        bounds.width
            * match e.diagram.form {
                Form::Triangle | Form::Diamond => 0.56,
                Form::Rectangle | Form::Rounded => 0.87,
                _ => 0.77,
            }
    };
    let mut label = Label {
        text: String::new(),
        size: e.font_size,
        width,
        align: e.text_align(),
    };
    if e.text.is_empty()
        || !e.can_label()
        || matches!(e.kind, ElementKind::Frame | ElementKind::Text)
        || width <= 0.
    {
        label.text.clone_from(&e.text);
        return Ok(label);
    }
    let face = face(t.family)?;
    // Reserve a full em for characters outside the bundled face.
    let advance = |c| {
        face.glyph_index(c)
            .and_then(|id| face.glyph_hor_advance(id))
            .map_or(1., |w| f32::from(w) / f32::from(face.units_per_em()))
    };
    let fit = t.auto_fit && e.kind == ElementKind::Sticky;
    let mut units = Vec::new();
    let mut widest = 0_f32;
    for word in e.text.split_word_bounds() {
        let w = word.chars().map(advance).sum::<f32>();
        if (fit && w > 7.5) || (!fit && w * e.font_size > width) {
            for g in word.graphemes(true) {
                let w = g.chars().map(advance).sum::<f32>();
                widest = widest.max(w);
                units.push(Unit { text: g, width: w });
            }
        } else {
            if !word.trim().is_empty() {
                widest = widest.max(w);
            }
            units.push(Unit {
                text: if word == "\r\n" { "\n" } else { word },
                width: w,
            });
        }
    }
    if fit {
        // Keep whole words where possible. Find the largest size that fits
        // both dimensions, including explicit line breaks.
        let mut hi = (width / widest.max(1.))
            .min(bounds.height * 0.52)
            .min(1024.);
        let mut lo = 0.;
        for _ in 0..12 {
            let size = (lo + hi) * 0.5;
            let rows = wrap(&units, width / size, |_| {});
            if rows as f32 * size * LEADING <= bounds.height * 0.88 {
                lo = size;
            } else {
                hi = size;
            }
        }
        label.size = lo.max(0.001);
    }
    let mut text = String::with_capacity(e.text.len());
    wrap(&units, width / label.size, |s| text.push_str(s));
    // Center the entire label at its route anchor. Alignment moves the shorter
    // rows inside that block, independently of the connector's label position.
    if e.is_line() {
        label.width = text
            .lines()
            .map(|line| line.chars().map(advance).sum::<f32>() * label.size)
            .fold(0., f32::max);
    }
    label.text = text;
    Ok(label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_scene::{Aabb, ElementId, Point, Size};

    fn note(text: &str, side: f32) -> Element {
        let mut e = Element::new(
            ElementId::from_raw(1),
            ElementKind::Sticky,
            Aabb::from_min_size(Point::ZERO, Size::new(side, side)),
            0xFFFF_FFFF,
        )
        .with_text(text.into(), 17.);
        e.diagram.typography.auto_fit = true;
        e
    }

    #[test]
    fn short_notes_grow_and_long_notes_fit() -> Result<(), String> {
        let short = note("Go", 126.);
        let large = note("Go", 252.);
        let long = note(
            "Release the design brief\n\nCheck the last two examples",
            126.,
        );
        let fitted = layout(&long)?;
        assert!(layout(&short)?.size > 45.);
        assert!((layout(&large)?.size - 2. * layout(&short)?.size).abs() < 0.1);
        assert!(fitted.size < layout(&short)?.size);
        assert!(fitted.size * LEADING * fitted.text.lines().count() as f32 <= 126. * 0.88);
        assert!(fitted.text.contains("\n\n"));
        assert_eq!(
            fitted.text.split_whitespace().collect::<Vec<_>>(),
            long.text.split_whitespace().collect::<Vec<_>>()
        );
        Ok(())
    }

    #[test]
    fn manual_size_breaks_long_words_at_graphemes() -> Result<(), String> {
        let mut e = note(&"e\u{301}".repeat(64), 100.);
        e.diagram.typography.auto_fit = false;
        let l = layout(&e)?;
        assert_eq!(l.size, 17.);
        assert!(l.text.contains('\n'));
        assert!(l.text.lines().all(|s| s.starts_with('e')));
        assert_eq!(l.text.replace('\n', ""), e.text);
        Ok(())
    }
}
