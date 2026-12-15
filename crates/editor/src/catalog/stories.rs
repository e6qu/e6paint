//! The story layouts use a 1000 × 562.5 design grid at each scale.
use super::*;
use e6_scene::CameraStep;

pub fn art_inset(b: Aabb) -> Aabb {
    scaled(b, 300., 168.75, 400., 225.)
}

pub const ULTRA: &str = "story:ultra";

pub fn looping_camera_step(index: usize, target: ElementId, art: bool) -> CameraStep {
    let offsets = if art {
        [
            (0., 0., 0.),
            (-0.06, 0.02, 19.),
            (0.035, -0.07, -12.),
            (0.07, 0.015, 26.),
            (-0.025, 0.055, 9.),
            (-0.055, -0.035, -18.),
        ]
    } else {
        [
            (0., 0., 0.),
            (-0.035, 0.025, -7.),
            (0.045, -0.028, 12.),
            (0.025, 0.04, 4.),
            (-0.045, 0.012, -11.),
            (0.035, -0.04, 8.),
        ]
    };
    let (x, y, angle) = offsets[index % offsets.len()];
    let mut step = CameraStep::fit(target);
    step.translation = Point::new(x, y);
    step.rotation = angle;
    if index != 0 && !art {
        step.zoom = 0.90;
    }
    step
}

pub fn inset(b: Aabb) -> Aabb {
    let k = b.size().width / 1000.;
    rect(b.min.x + 544. * k, b.min.y + 169. * k, 400. * k, 225. * k)
}

fn scaled(b: Aabb, x: f32, y: f32, w: f32, h: f32) -> Aabb {
    let k = b.size().width / 1000.;
    rect(b.min.x + x * k, b.min.y + y * k, w * k, h * k)
}

impl Layout {
    fn slide(&mut self, tag: &str, b: Aabb, name: &str, color: u32) {
        let e = self.add(Kind::Frame, b, color);
        e.provenance = Some(tag.into());
        e.text = name.into();
        e.font_size = b.size().width * 0.02;
    }

    fn caption(&mut self, b: Aabb, area: [f32; 4], text: &str, size: f32, ink: u32) {
        let [x, y, w, h] = area;
        let e = self.add(Kind::Rect, scaled(b, x, y, w, h), 0);
        e.text = text.into();
        e.font_size = size * b.size().width / 1000.;
        e.diagram.label_color = Some(ink);
        let style = &mut e.diagram.typography;
        style.align = TextAlign::Left;
        style.bold = size >= 44.;
        if size <= 21. {
            style.family = Family::Mono;
        }
    }

    fn disc(&mut self, b: Aabb, center: (f32, f32), diameter: f32, fill: u32) {
        let r = diameter * 0.5;
        self.add(
            Kind::Ellipse,
            scaled(b, center.0 - r, center.1 - r, diameter, diameter),
            fill,
        );
    }

    fn button(&mut self, b: Aabb, area: [f32; 4], text: &str, fill: u32, ink: u32) -> ElementId {
        let [x, y, w, h] = area;
        let e = self.add(Kind::Rect, scaled(b, x, y, w, h), fill);
        e.text = text.into();
        e.font_size = 20. * b.size().width / 1000.;
        e.diagram.form = Form::Rounded;
        e.diagram.label_color = Some(ink);
        e.diagram.typography.bold = true;
        e.id
    }

    pub(super) fn pitch(&mut self) {
        self.size = Size::new(2080., 1205.);
        let p = self.paint;
        let slides = [
            (
                "The proposal",
                "Night trains",
                "A sleeper route connecting two cities by morning.",
                "01   /   PROPOSAL",
            ),
            (
                "The problem",
                "Lost hours",
                "Late flights take time away from the people we travel to see.",
                "02   /   PROBLEM",
            ),
            (
                "The service",
                "Sleep on it",
                "Board after dinner. Wake up within walking distance of work.",
                "03   /   SERVICE",
            ),
            (
                "The pilot",
                "Test one line",
                "Run a Friday service for eight weeks. Track repeat bookings.",
                "04   /   PILOT",
            ),
        ];
        let mut buttons = Vec::new();
        let mut frames = Vec::new();
        for (i, (name, title, copy, tag)) in slides.into_iter().enumerate() {
            let b = rect((i % 2) as f32 * 1080., (i / 2) as f32 * 642.5, 1000., 562.5);
            let (bg, ink) = if i == 0 || i == 3 {
                (p.accent, 0xFFFF_FFFF)
            } else {
                (p.paper, p.ink)
            };
            self.slide("story:pitch", b, name, bg);
            frames.push(ElementId::from_raw(self.elements.len() as u64));
            buttons.push(self.button(
                b,
                [56., 456., 232., 56.],
                if i == 3 {
                    "Start over"
                } else {
                    "Next chapter  →"
                },
                ink,
                bg,
            ));
            self.caption(b, [22., 44., 520., 50.], tag, 20., ink);
            self.caption(b, [22., 148., 580., 110.], title, 72., ink);
            self.caption(b, [28., 275., 466., 160.], copy, 30., ink);
            self.disc(b, (748., 250.), 316., p.fills[i]);
            self.disc(b, (806., 211.), 226., bg);
            for j in 0..4 {
                let w = 200. + (j * 40) as f32;
                self.add(
                    Kind::Rect,
                    scaled(b, 778. - w * 0.5, 421. + j as f32 * 20., w, 6.),
                    p.fills[(i + j) % 4],
                );
            }
        }
        for (i, id) in buttons.into_iter().enumerate() {
            let next = frames[(i + 1) % frames.len()];
            let mut turn = CameraStep::fit(next);
            turn.rotation = if i % 2 == 0 { 10. } else { -10. };
            turn.zoom = 1.18;
            turn.translation = Point::new(-0.09, 0.04);
            if let Some(e) = self.elements.iter_mut().find(|e| e.id == id) {
                e.button = vec![turn, CameraStep::fit(next)];
            }
        }
    }

    pub(super) fn topics(&mut self) {
        self.size = Size::new(2000., 1125.);
        let b = Aabb::from_min_size(Point::ZERO, self.size);
        let p = self.paint;
        let tag = "story:map";
        self.slide(tag, b, "City by bike", p.paper);
        self.caption(b, [11., 14., 590., 95.], "City by bike", 59., p.ink);
        self.caption(
            b,
            [575., 30., 410., 55.],
            "CHOOSE A TOPIC TO EXPLORE",
            19.,
            p.ink,
        );
        for (i, (x, y, title, body, idea)) in [
            (
                46.,
                135.,
                "Routes",
                "Link schools and parks with protected lanes.",
                "Map the missing links",
            ),
            (
                522.,
                135.,
                "Parking",
                "Put secure stands near busy destinations.",
                "Count bikes at rush hour",
            ),
            (
                46.,
                346.,
                "Access",
                "Bring shared bikes to every neighborhood.",
                "Trial a reduced fare",
            ),
            (
                522.,
                346.,
                "Safety",
                "Slow turning traffic at difficult crossings.",
                "Walk the route together",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let card = scaled(b, x, y, 430., 181.);
            let ink = 0xFF22_2054;
            self.slide(tag, card, title, p.fills[i]);
            self.caption(card, [10., 18., 720., 123.], title, 86., ink);
            self.caption(card, [17., 152., 620., 120.], body, 32., ink);
            self.caption(card, [29., 318., 628., 62.], idea, 21., ink);
            self.disc(card, (802., 163.), 278., ink);
            self.disc(card, (802., 163.), 201., p.fills[i]);
            self.disc(card, (802., 163.), 106., ink);
            self.button(card, [690., 329., 226., 64.], "↑  Map", ink, p.fills[i]);
            if let Some(e) = self.elements.last_mut() {
                e.button = vec![CameraStep::fit(ElementId::from_raw(1))];
            }
        }
    }

    pub(super) fn ultra(&mut self) {
        self.size = Size::new(9600., 5400.);
        let p = self.paint;
        let mut b = Aabb::from_min_size(Point::ZERO, self.size);
        let scenes = [
            (
                "Orbit",
                "Looking down, the coast is a thread of light.",
                "01    /    PLANET",
            ),
            (
                "Coast",
                "Follow the river inland to a city on the water.",
                "02    /    REGION",
            ),
            (
                "City",
                "The grid gives way to a neighborhood park.",
                "03    /    DISTRICT",
            ),
            (
                "Garden",
                "One tree shelters a whole world of its own.",
                "04    /    HABITAT",
            ),
            (
                "Leaf",
                "Tiny veins carry water toward the light.",
                "05    /    STRUCTURE",
            ),
            (
                "Cell",
                "Inside each cell, sunlight becomes energy.",
                "06    /    LIFE",
            ),
        ];
        for (i, (title, body, tag)) in scenes.into_iter().enumerate() {
            let (bg, ink, ring) = match i {
                0 => (p.accent, 0xFFFF_FFFF, p.fills[2]),
                5 => (p.paper, p.ink, p.fills[0]),
                _ => (p.fills[i - 1], 0xFF22_2054, p.paper),
            };
            self.slide(ULTRA, b, title, bg);
            self.disc(b, (744., 281.5), 488., ring);
            self.disc(b, (744., 281.5), 452., bg);
            self.caption(b, [27., 45., 447., 56.], tag, 19., ink);
            self.caption(b, [27., 136., 480., 130.], title, 92., ink);
            self.caption(b, [34., 272., 455., 140.], body, 30., ink);
            self.button(
                b,
                [54., 454., 230., 60.],
                if i == 5 {
                    "Into orbit   +"
                } else {
                    "Zoom in   +"
                },
                ink,
                bg,
            );
            let next = ElementId::from_raw(if i == 5 {
                1
            } else {
                self.elements.len() as u64 + 1
            });
            if let Some(e) = self.elements.last_mut() {
                e.button = vec![looping_camera_step((i + 1) % scenes.len(), next, false)];
            }
            b = inset(b);
        }
    }

    /// The same dark ground on both sides of each circular opening hides the
    /// rectangular frame edge. Every petal is an independently editable shape.
    pub(super) fn garden(&mut self) {
        self.size = Size::new(9600., 5400.);
        let mut b = Aabb::from_min_size(Point::ZERO, self.size);
        let p = self.paint;
        let ground = 0xFF11_1536;
        for (i, title) in ["Dusk", "Bloom", "Pollen", "Rain", "Fern", "Dawn"]
            .into_iter()
            .enumerate()
        {
            self.slide("story:art", b, title, if i == 0 { ground } else { 0 });
            let light = p.fills[i % 4];
            let warm = p.fills[(i + 2) % 4];
            let n = [16, 12, 24, 10, 20, 14][i];
            let center = (500., 281.25);
            let polar = |t: f32, r: f32| (center.0 + t.cos() * r, center.1 + t.sin() * r);
            self.disc(b, center, 553., p.accent);
            self.disc(b, center, 543., ground);
            for j in 0..n {
                let t = std::f32::consts::TAU * (j as f32 + 0.125 * i as f32) / n as f32;
                let (x, y) = polar(t, 195.);
                let h = 890. / n as f32;
                let e = self.add(
                    Kind::Ellipse,
                    scaled(b, x - 72., y - h * 0.5, 144., h),
                    if j % 2 == 0 { light } else { p.accent },
                );
                e.rotation = t + 0.08 * (i as f32 - 2.);
                self.disc(
                    b,
                    polar(t, 229.),
                    h * 0.32,
                    if j % 2 == 0 { ground } else { warm },
                );
                self.disc(
                    b,
                    polar(t + std::f32::consts::PI / n as f32, 242.),
                    10.,
                    warm,
                );
            }
            self.disc(b, center, 307., warm);
            self.disc(b, center, 293., ground);
            self.disc(b, center, 264., light);
            self.disc(b, center, 257., ground);
            b = art_inset(b);
        }
    }
}
