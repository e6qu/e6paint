//! Playable examples built from ordinary frames, editable marks and local IDs.
use super::*;
mod flight;

const NIGHT: u32 = 0xff101936;
const WHITE: u32 = 0xfffafbff;
const DARK: u32 = 0xff192345;

impl Layout {
    fn mark(&mut self, b: Aabb, area: [f32; 4], shape: Form, fill: u32) -> &mut Element {
        let [x, y, w, h] = area;
        let e = self.add(shape.kind(), scaled(b, x, y, w, h), fill);
        e.diagram.form = shape;
        e
    }

    pub(in crate::catalog) fn ocean(&mut self) {
        self.size = Size::new(2080., 1205.);
        let p = self.paint;
        let mut routes = Vec::new();
        let mut frames = Vec::new();
        for (i, (x, y, title, body)) in [
            (540., 0., "Choose a dive", "Two habitats beneath the waves"),
            (
                0.,
                642.5,
                "Sunlit reef",
                "Corals shelter small schools of fish.",
            ),
            (
                1080.,
                642.5,
                "Midnight zone",
                "A jellyfish glows in the dark.",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(x, y, 1000., 562.5);
            frames.push(ElementId::from_raw(self.elements.len() as u64 + 1));
            self.slide("story:ocean", b, title, [0xff12365b, 0xff095565, NIGHT][i]);
            let ink = p.fills[(i + 1) % 4];
            self.caption(
                b,
                [44., 44., 500., 46.],
                [
                    "FIELD GUIDE   /   00",
                    "0 – 30 M   /   01",
                    "1,000 M   /   02",
                ][i],
                19.,
                ink,
            );
            self.caption(b, [36., 112., 600., 118.], title, 66., WHITE);
            self.caption(b, [48., 238., 485., 94.], body, 25., WHITE);
            for (j, (cx, cy, r)) in [
                (655., 110., 12.),
                (903., 86., 24.),
                (874., 440., 14.),
                (588., 386., 19.),
                (623., 415., 8.),
            ]
            .into_iter()
            .enumerate()
            {
                self.disc(b, (cx, cy), r, p.fills[j % 4]);
            }
            for j in 0..17 {
                let x = 550. + ((j * 163) % 422) as f32;
                let h = 23. + ((j * 73 + j * j * 9) % 81) as f32;
                self.mark(
                    b,
                    [x, 562. - h, 14., h],
                    Form::Rounded,
                    if j % 2 == 0 { 0xff158789 } else { 0xff2eaaa4 },
                );
                self.mark(
                    b,
                    [x - 9., 563. - h, 13., h * 0.7],
                    Form::Ellipse,
                    0xff38b6af,
                )
                .rotation = -0.41;
            }
            if i == 2 {
                for j in 0..6 {
                    let x = 673. + j as f32 * 36.;
                    self.mark(
                        b,
                        [x, 252., 14., 140. + (j % 3) as f32 * 31.],
                        Form::Rounded,
                        p.fills[j % 4],
                    );
                }
                self.mark(b, [618., 137., 310., 177.], Form::Ellipse, p.fills[0]);
                for j in 0..4 {
                    self.mark(
                        b,
                        [637. + j as f32 * 50., 245., 74., 71.],
                        Form::Ellipse,
                        p.fills[0],
                    );
                }
                self.disc(b, (718., 226.), 28., WHITE);
                self.disc(b, (714., 227.), 14., NIGHT);
                self.disc(b, (790., 226.), 28., WHITE);
                self.disc(b, (786., 227.), 14., NIGHT);
            } else {
                for (j, (x, y, w)) in [(623., 186., 244.), (737., 318., 142.), (681., 119., 94.)]
                    .into_iter()
                    .enumerate()
                {
                    let tint = p.fills[(j + i) % 4];
                    self.mark(
                        b,
                        [x + w * 0.68, y + w * 0.07, w * 0.39, w * 0.4],
                        Form::Triangle,
                        tint,
                    )
                    .rotation = -std::f32::consts::FRAC_PI_2;
                    self.mark(b, [x, y, w * 0.82, w * 0.55], Form::Ellipse, tint);
                    self.disc(b, (x + w * 0.20, y + w * 0.24), w * 0.075, NIGHT);
                }
            }
            for (j, (label, target)) in if i == 0 {
                vec![("Reef", 1), ("Deep sea", 2)]
            } else {
                vec![("Surface", 0)]
            }
            .into_iter()
            .enumerate()
            {
                routes.push((self.elements.len(), target));
                self.button(
                    b,
                    [56. + j as f32 * 213., 395., 193., 68.],
                    label,
                    p.fills[(j + 1) % 4],
                    NIGHT,
                );
            }
        }
        for (source, target) in routes {
            self.elements[source]
                .button
                .push(CameraStep::fit(frames[target]));
        }
    }

    pub(in crate::catalog) fn cues(&mut self) {
        let p = self.paint;
        let b = rect(0., 0., 1000., 562.5);
        self.size = b.size();
        self.slide("story:cues", b, "Stage cues", NIGHT);
        self.caption(b, [34., 24., 790., 74.], "Shape theatre", 46., WHITE);
        self.caption(b, [47., 94., 880., 38.], "PLAY A CUE", 18., p.fills[1]);
        for (i, name) in ["Spin", "Bounce", "Close-up"].into_iter().enumerate() {
            let x = 65. + i as f32 * 300.;
            let color = p.fills[i];
            self.mark(b, [x, 150., 270., 234.], Form::Rounded, 0xff202d51);
            self.mark(b, [x + 41., 346., 188., 4.], Form::Rounded, 0xff647493);
            let obj = self
                .mark(
                    b,
                    [x + 72., 198., 126., 126.],
                    [Form::Pentagon, Form::Ellipse, Form::Triangle][i],
                    color,
                )
                .id;
            let source = self.elements.len();
            self.button(b, [x + 25., 423., 220., 68.], name, color, NIGHT);
            let track = match i {
                0 => format!(
                    "object {}\nat 0 1 0 0 0\nat 850 1.24 220 0 0\nat 1550 1 360 0 0 out",
                    obj.raw()
                ),
                1 => format!(
                    "object {}\nat 0 1 0 0 0\nat 400 0.9 0 0 -0.17 out\nat 800 1 0 0 0 in\nat 1050 0.95 0 0 -0.07 out\nat 1300 1 0 0 0 in",
                    obj.raw()
                ),
                _ => "camera\nat 0 1 0 0 0\nat 850 2.8 12 0.3 -0.035\nat 1500 2.8 12 0.3 -0.035\nat 2400 1 0 0 0".into(),
            };
            self.elements[source].script = format!("frame 1\nloop once\n{track}\n");
        }
    }

    pub(in crate::catalog) fn storyboard(&mut self) {
        let p = self.paint;
        self.size = Size::new(3160., 562.5);
        for (i, (name, note)) in [
            ("Wide shot", "Establish the valley at first light."),
            ("Detail", "Hold on the balloon above the ridge."),
            ("Reveal", "Pull back to show the rest of the fleet."),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(i as f32 * 1080., 0., 1000., 562.5);
            let f = self.elements.len();
            self.slide("story:shots", b, name, p.paper);
            let mut step = CameraStep::fit(self.elements[f].id);
            step.duration_ms = [0, 1250, 950][i];
            self.elements[f].button.push(step);
            self.caption(
                b,
                [38., 20., 900., 74.],
                &format!("0{}    {name}", i + 1),
                45.,
                p.ink,
            );
            self.mark(b, [60., 115., 880., 308.], Form::Rectangle, p.fills[0]);
            for (x, y, w) in [(60., 161., 410.), (480., 223., 460.), (224., 277., 550.)] {
                self.mark(
                    b,
                    [x, y, w, 423. - y],
                    Form::Triangle,
                    if x == 224. { p.accent } else { DARK },
                );
            }
            for j in 0..if i == 2 { 4 } else { 1 } {
                let x = if i == 2 { 200. + 193. * j as f32 } else { 570. };
                let y = if i == 2 {
                    170. + 37. * (j % 3) as f32
                } else {
                    170.
                };
                let r = if i == 1 { 76. } else { 36. };
                self.mark(
                    b,
                    [x - r * 0.18, y + 2.1 * r, r * 0.36, r * 0.27],
                    Form::Rectangle,
                    NIGHT,
                );
                self.disc(b, (x, y + r), 2. * r, p.fills[2 + j % 2]);
                self.mark(
                    b,
                    [x - 0.58 * r, y, r * 1.16, 2. * r],
                    Form::Ellipse,
                    p.fills[3 - j % 2],
                );
                self.mark(
                    b,
                    [x - 0.24 * r, y, r * 0.48, 2. * r],
                    Form::Ellipse,
                    p.fills[2 + j % 2],
                );
                for side in [-1., 1.] {
                    self.mark(
                        b,
                        [x + side * 0.22 * r, y + 1.87 * r, 2., r * 0.32],
                        Form::Rectangle,
                        NIGHT,
                    )
                    .rotation = side * 0.41;
                }
            }
            self.caption(b, [39., 443., 920., 85.], note, 28., p.ink);
        }
    }
}
