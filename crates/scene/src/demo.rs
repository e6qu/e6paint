//! Deterministic demo boards for interactive testing and perf smoke runs.

use crate::element::{Element, ElementId, ElementKind};
use crate::geom::{Aabb, Point, Size};

/// Multiplicative LCG (Kaneko constants); adequate for visual scatter, not for crypto.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A deterministic board of `count` rect/ellipse elements scattered over a ~4000×3000 world.
pub fn demo_board(count: u32) -> Vec<Element> {
    let mut rng = Lcg(0x00e6_7061_9173);
    let mut elements = Vec::with_capacity(count as usize);
    for i in 0..count {
        let x = rng.unit() * 3800.0;
        let y = rng.unit() * 2800.0;
        let w = 40.0 + rng.unit() * 160.0;
        let h = 40.0 + rng.unit() * 120.0;
        let r = (40.0 + rng.unit() * 200.0) as u32;
        let g = (40.0 + rng.unit() * 200.0) as u32;
        let b = (40.0 + rng.unit() * 200.0) as u32;
        let color = 0xFF00_0000 | (r << 16) | (g << 8) | b;
        let bounds = Aabb::from_min_size(Point::new(x, y), Size::new(w, h));
        let kind = if rng.unit() < 0.5 {
            ElementKind::Rect
        } else {
            ElementKind::Ellipse
        };
        elements.push(Element::new(
            ElementId::from_raw(u64::from(i) + 1),
            kind,
            bounds,
            color,
        ));
    }
    elements
}

/// The perf smoke target: 10k mixed elements.
pub fn torture_board() -> Vec<Element> {
    demo_board(10_000)
}

/// An editable three-frame retrospective. Even the pen marks are board objects.
pub fn welcome_board() -> Vec<Element> {
    use ElementKind::{Frame, Sticky, Stroke, Text};
    const INK: u32 = 0xFF23_253A;
    const VIOLET: u32 = 0xFF58_4DDD;
    let mut elements = Vec::new();
    let mut add = |mut e: Element| {
        e.id = ElementId::from_raw(elements.len() as u64 + 1);
        elements.push(e);
    };
    let item = |kind, x, y, w, h, color| {
        Element::new(
            ElementId::from_raw(0),
            kind,
            Aabb::from_min_size(Point::new(x, y), Size::new(w, h)),
            color,
        )
    };
    add(item(Text, 0., 0., 600., 62., INK).with_text("Sprint retrospective".into(), 48.));
    let line = |coords: &[(f32, f32)], color, width| {
        let points: Vec<_> = coords.iter().map(|&(x, y)| Point::new(x, y)).collect();
        Aabb::from_points(&points).map(|bounds| {
            Element::new(ElementId::from_raw(0), Stroke, bounds, color)
                .outlined(color, width)
                .with_points(points)
        })
    };
    for path in [
        &[
            (154., 65.),
            (209., 60.),
            (308., 58.),
            (392., 59.),
            (440., 63.),
            (376., 62.),
            (302., 65.),
        ][..],
        &[(461., 22.), (471., 8.)],
        &[(470., 32.), (490., 26.)],
        &[(470., 44.), (485., 50.)],
    ] {
        if let Some(e) = line(path, VIOLET, 3.8) {
            add(e);
        }
    }
    let columns = [
        (
            "01   Celebrate",
            "What went well?",
            0xFFAE_EED6,
            0xFFCC_F5DF,
            [
                "Shipped the\nbeta early",
                "Pairing on\ntricky bugs",
                "Faster code\nreviews",
                "Clearer\nhandoffs",
            ],
        ),
        (
            "02   Reflect",
            "What slowed us down?",
            0xFFFF_D3C0,
            0xFFFF_E59C,
            [
                "Too many\nmeetings",
                "Flaky tests\nin CI",
                "Late scope\nchanges",
                "Unclear\nownership",
            ],
        ),
        (
            "03   Experiment",
            "What should we try?",
            0xFFC9_C0FF,
            0xFFCC_DEFF,
            [
                "No-meeting\nWednesdays",
                "Assign a\nrelease lead",
                "Shorter\nstandups",
                "Friday\ndemo hour",
            ],
        ),
    ];
    for (i, (name, question, a, b, notes)) in columns.into_iter().enumerate() {
        let x = i as f32 * 366.;
        add(item(Frame, x, 144., 310., 360., 0xFFFF_FFFF)
            .outlined(0xFFCC_D0DE, 1.3)
            .with_text(name.into(), 16.));
        add(item(Text, x + 16., 158., 282., 36., INK).with_text(question.into(), 23.));
        for (j, text) in notes.into_iter().enumerate() {
            let (dx, dy) = ((j % 2) as f32 * 140., (j / 2) as f32 * 140.);
            let mut note = item(
                Sticky,
                x + 22. + dx,
                211. + dy,
                126.,
                126.,
                if j == 0 || j == 3 { a } else { b },
            )
            .with_text(text.into(), 17.);
            note.diagram.typography.auto_fit = true;
            note.rotation = [-0.045, 0.015, 0., 0.04][(i + j) % 4];
            add(note);
        }
        if i < 2 {
            let path = [
                (x + 317., 327.),
                (x + 327., 321.),
                (x + 338., 320.),
                (x + 349., 322.),
                (x + 358., 327.),
                (x + 350., 316.),
                (x + 358., 327.),
                (x + 345., 330.),
            ];
            if let Some(e) = line(&path, INK, 2.7) {
                add(e);
            }
        }
    }
    elements
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boards_are_deterministic_and_well_formed() {
        let a = demo_board(100);
        let b = demo_board(100);
        assert_eq!(a, b);
        assert_eq!(a.len(), 100);
        assert!(torture_board().len() == 10_000);

        let mut ids: Vec<u64> = a.iter().map(|e| e.id.raw()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 100, "ids must be unique");
        for e in &a {
            assert!(e.bounds.size().is_positive());
        }
    }
}
