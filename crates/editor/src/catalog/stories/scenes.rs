//! Playable examples built from ordinary frames, editable marks and local IDs.
use super::*;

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
                self.disc(b, (718., 226.), 28., WHITE);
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

    pub(in crate::catalog) fn launch(&mut self) {
        self.size = Size::new(3160., 562.5);
        let p = self.paint;
        let mut previous: Option<usize> = None;
        for (i, title) in ["Countdown", "Lift-off", "Orbit"].into_iter().enumerate() {
            let b = rect(i as f32 * 1080., 0., 1000., 562.5);
            let f = self.elements.len();
            self.slide("story:launch", b, title, NIGHT);
            if let Some(last) = previous {
                self.elements[last]
                    .script
                    .push_str(&format!("next {}\n", f + 1));
            }
            previous = Some(f);
            for n in 0..24 {
                self.disc(
                    b,
                    (
                        490. + ((n * 107) % 492) as f32,
                        32. + ((n * 73) % 488) as f32,
                    ),
                    if n % 4 == 0 { 6. } else { 3. },
                    WHITE,
                );
            }
            self.caption(
                b,
                [34., 100., 525., 46.],
                [
                    "T − 03   /   IGNITION",
                    "T + 00   /   ASCENT",
                    "T + 90   /   ARRIVAL",
                ][i],
                18.,
                p.fills[1],
            );
            self.caption(b, [25., 157., 644., 137.], title, 80., WHITE);
            self.caption(
                b,
                [40., 301., 433., 100.],
                [
                    "All systems ready.",
                    "Clear of the tower.",
                    "One lap every 90 minutes.",
                ][i],
                27.,
                WHITE,
            );
            self.disc(b, (746., 290.), 360., 0xff263666);
            self.disc(b, (746., 290.), 289., NIGHT);
            let obj = if i == 2 {
                self.disc(b, (746., 290.), 189., p.fills[1]);
                self.disc(b, (776., 265.), 95., p.fills[0]);
                self.mark(b, [710., 83., 72., 72.], Form::Diamond, p.fills[2])
                    .id
            } else {
                self.mark(b, [721., 333., 50., 110.], Form::Diamond, p.fills[3]);
                self.mark(b, [655., 244., 182., 127.], Form::Triangle, p.fills[0]);
                self.mark(b, [702., 164., 88., 202.], Form::Ellipse, WHITE);
                self.mark(b, [719., 214., 54., 54.], Form::Ellipse, p.accent)
                    .id
            };
            let motion = if i == 2 {
                format!(
                    "object {}\nat 0 1 0 0 0\nat 850 1 90 0.18 0.30\nat 1700 1 180 0 0.61\nat 2550 1 270 -0.18 0.30\nat 3400 1 360 0 0",
                    obj.raw()
                )
            } else if i == 1 {
                "camera\nat 0 1 0 0 0\nat 1800 2.25 -14 0.24 -0.1 in\nat 2500 2.6 0 0.24 -0.07 out"
                    .into()
            } else {
                format!(
                    "object {}\nat 0 1 0 0 0\nrepeat 3\nafter 500 1.3 0 0 0\nafter 500 1 0 0 0\nend",
                    obj.raw()
                )
            };
            self.elements[f].script = format!("frame {}\nloop once\n{motion}\n", f + 1);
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
            }
            self.caption(b, [39., 443., 920., 85.], note, 28., p.ink);
        }
    }
}
