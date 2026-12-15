//! Demo-2. The clock labels follow NASA's May 30 launch plan. Screen positions,
//! vehicle attitude and playback intervals are editorial illustrations.
use super::*;

const INK: u32 = 0xff071626;
const ICE: u32 = 0xffd5e5f3;
const SILVER: u32 = 0xff92acc5;
const STEEL: u32 = 0xff456280;
const CYAN: u32 = 0xff68efdf;
const FIRE: u32 = 0xffffb44d;
const BLUE: u32 = 0xff126bb6;
const HULL: u32 = 0xff152e48;
const PLUME: u32 = 0xffff6838;
const PAD: u32 = 0xff23639a;

// The shared pivot lets two independent tracks start as one assembled stack.
const PIVOT: (f32, f32) = (320., 274.);
type Pose = (u32, f32, f32, f32, f32);
const LIFTOFF: &[Pose] = &[
    (0, 1., 0., 0., 0.),
    (29800, 1., 0., 0., 0.),
    (42800, 0.44, 0., 0., -144.),
];
const CLIMB: &[Pose] = &[
    (0, 0.44, 0., 0., -144.),
    (2400, 0.68, 0., 0., -54.),
    (8800, 0.80, 22., -26., -34.),
    (16200, 0.91, 62., -15., -12.),
    (19200, 0.91, 62., -12., -14.),
];
const RETURN: &[Pose] = &[
    (26700, 0.76, 82., -104., -10.),
    (35200, 0.61, 24., -153., -43.),
    (42700, 0.6, 0., -146., 30.),
    (50300, 0.6, 0., -146., 90.),
    (55100, 0.6, 0., -146., 90.),
];
const INSERT: &[Pose] = &[
    (26700, 0.94, 68., 13., -18.),
    (35200, 1.05, 80., 47., -76.),
    (42700, 1.15, 87., 66., -96.),
    (55100, 1.15, 90., 78., -100.),
];
const COAST: &[Pose] = &[
    (0, 1.15, 90., 78., -100.),
    (6300, 2.52, 90., -334., -23.),
    (9600, 2.52, 90., -334., -23.),
];
const FREE: &[Pose] = &[
    (14200, 2.52, 90., -290., -23.),
    (18000, 2.52, 90., -258., -23.),
    (25900, 2.52, 90., -235., -23.),
];

// Compressed playhead, mission clock, event, subsystem annotation.
type Event = (u32, i32, &'static str, &'static str);
const COUNTDOWN: &[Event] = &[
    (
        0,
        -2520,
        "Crew access",
        "The crew arm swings clear of Dragon on pad 39A.",
    ),
    (
        5300,
        -2220,
        "Escape armed",
        "Dragon’s launch escape system is armed.",
    ),
    (
        7800,
        -2100,
        "Propellant load",
        "Kerosene and first-stage liquid oxygen loading begin.",
    ),
    (
        10300,
        -960,
        "Upper stage",
        "Liquid oxygen loading begins on stage two.",
    ),
    (
        13300,
        -420,
        "Engine chill",
        "The engines cool down ahead of ignition.",
    ),
    (
        17500,
        -300,
        "Internal power",
        "Dragon switches to its own power supply.",
    ),
    (
        21500,
        -60,
        "Final checks",
        "Flight computer checks and tank pressurization begin.",
    ),
    (
        23800,
        -45,
        "Go for launch",
        "The launch director clears Falcon 9 for flight.",
    ),
    (
        26800,
        -3,
        "Ignition",
        "The engine controller starts the ignition sequence.",
    ),
    (
        29800,
        0,
        "Liftoff",
        "Nine Merlin engines lift the stack from Kennedy.",
    ),
];
const ASCENT: &[Event] = &[
    (
        0,
        0,
        "Liftoff",
        "Clear of the tower, Falcon 9 begins its turn downrange.",
    ),
    (
        8800,
        58,
        "Max Q",
        "The vehicle passes peak aerodynamic pressure.",
    ),
    (
        16200,
        153,
        "Main cutoff",
        "MECO   /   The nine first-stage engines shut down.",
    ),
    (
        19200,
        156,
        "Stage separation",
        "The booster breaks away from the upper stage.",
    ),
    (
        24500,
        164,
        "Vacuum ignition",
        "One Merlin Vacuum engine drives stage two onward.",
    ),
    (
        35200,
        435,
        "Entry burn",
        "The booster slows for entry. Grid fins steer the descent.",
    ),
    (
        42700,
        527,
        "Upper cutoff",
        "SECO-1   /   The upper stage and Dragon coast in orbit.",
    ),
    (
        50300,
        562,
        "Booster landing",
        "Stage one lands on the drone ship Of Course I Still Love You.",
    ),
];
const ORBIT: &[Event] = &[
    (
        0,
        562,
        "Coast",
        "The second stage carries Crew Dragon in low Earth orbit.",
    ),
    (
        9600,
        720,
        "Dragon release",
        "The capsule and trunk separate from stage two.",
    ),
    (
        18000,
        766,
        "Nosecone opening",
        "The cover pivots clear of Dragon’s docking port.",
    ),
];

struct Shot<'a> {
    layout: &'a mut Layout,
    b: Aabb,
    script: String,
}
impl Layout {
    pub(in crate::catalog) fn launch(&mut self) {
        self.size = Size::new(3160., 562.5);
        let mut previous: Option<usize> = None;
        for (i, (name, events)) in [
            ("Countdown", COUNTDOWN),
            ("Ascent", ASCENT),
            ("Orbit", ORBIT),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(i as f32 * 1080., 0., 1000., 562.5);
            let f = self.elements.len();
            self.slide("story:launch", b, name, INK);
            if let Some(last) = previous {
                self.elements[last]
                    .script
                    .push_str(&format!("next {}\n", f + 1));
            }
            previous = Some(f);
            let mut film = Shot {
                layout: self,
                b,
                script: format!("frame {}\nloop once\n", f + 1),
            };
            match i {
                0 => film.pad(),
                1 => film.ascent(),
                _ => film.orbit(),
            }
            film.panel(i, events);
            film.camera(i);
            film.layout.elements[f].script = film.script;
        }
    }
}

impl Shot<'_> {
    fn next(&self) -> usize {
        self.layout.elements.len() + 1
    }
    fn shape(&mut self, area: [f32; 4], form: Form, fill: u32, turn: f32) -> usize {
        let id = self.next();
        self.layout.mark(self.b, area, form, fill).rotation = turn.to_radians();
        id
    }
    fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) -> usize {
        self.shape([x, y, w, h], Form::Rectangle, c, 0.)
    }
    fn dot(&mut self, x: f32, y: f32, d: f32, c: u32) -> usize {
        let id = self.next();
        self.layout.disc(self.b, (x, y), d, c);
        id
    }
    fn label(&mut self, area: [f32; 4], s: &str, size: f32, c: u32) -> usize {
        let id = self.next();
        self.layout.caption(self.b, area, s, size, c);
        id
    }
    fn pivot(&mut self) -> usize {
        self.dot(PIVOT.0, PIVOT.1, 1., 0)
    }
    fn animate(&mut self, start: usize, poses: &[Pose]) {
        let end = self.next();
        if start + 1 == end {
            self.script.push_str(&format!("object {start}\n"))
        } else {
            self.script.push_str("group");
            for n in start..end {
                self.script.push_str(&format!(" {n}"));
            }
            self.script.push('\n');
        }
        for &(t, scale, turn, x, y) in poses {
            self.script.push_str(&format!(
                "at {t} {scale} {turn} {:.6} {:.6} smooth\n",
                x / 1000.,
                y / 562.5
            ));
        }
    }
    fn reveal(&mut self, start: usize, ms: u32) {
        for n in start..self.next() {
            self.script
                .push_str(&format!("hide {n} 0\nshow {n} {ms}\n"));
        }
    }
    fn plume(&mut self, y: f32, w: f32, h: f32) {
        for (scale, c) in [(1., PLUME), (0.91, FIRE), (0.79, 0xffffeabe), (0.67, WHITE)] {
            self.shape(
                [320. - w * scale * 0.5, y, w * scale, h * scale],
                Form::Triangle,
                c,
                180.,
            );
        }
    }
    fn booster(&mut self, landing: bool) {
        self.bar(305., 183., 30., 271., WHITE);
        self.bar(305., 183., 5., 269., SILVER);
        self.bar(310., 183., 5., 269., ICE);
        self.bar(331., 183., 4., 269., ICE);
        self.bar(305., 183., 30., 36., INK);
        self.bar(307., 185., 4., 31., HULL);
        self.bar(307., 219., 1.7, 197., STEEL);
        for y in [222., 226., 312., 314., 372., 411., 414.] {
            self.bar(305., y, 30., 1.2, SILVER);
        }
        for x in [302., 333.] {
            self.bar(x, 211., 5., 21., HULL);
            for i in 0..4 {
                self.bar(x, 213. + i as f32 * 4., 5., 1., SILVER);
            }
        }
        for (x, a) in [(305., -6.), (329., 6.)] {
            let leg = self.shape([x, 371., 6., 78.], Form::Triangle, INK, a);
            if landing {
                self.script.push_str(&format!("hide {leg} 46500\n"));
            }
        }
        self.bar(303., 446., 34., 9., INK);
        // Side elevation of the Octaweb. Several bells project to the same
        // horizontal position. The panel separately shows all nine engines.
        for (x, w, tint) in [(309.5, 8., STEEL), (330.5, 8., STEEL), (320., 8., SILVER)] {
            self.bell(x, 454., w, 9., tint);
        }
        for x in [305., 335.] {
            self.bar(x, 447., 1., 6., STEEL);
        }
        // Small identification stripes stay legible in the wide shot.
        self.bar(314., 246., 13., 8., 0xffce5149);
        for y in [248., 251.] {
            self.bar(314., y, 13., 1., WHITE);
        }
        self.bar(314., 246., 6., 4., BLUE);
        self.bar(318., 282., 4., 22., BLUE);
        if landing {
            let fins = self.next();
            for x in [277., 335.] {
                self.bar(x, 211., 28., 10., STEEL);
                for i in 0..5 {
                    self.bar(x + 2. + i as f32 * 5., 212., 2., 8., INK);
                }
            }
            self.reveal(fins, 31700);
        }
    }

    fn landing_legs(&mut self) {
        // The hinge moves with the descending first stage. Match the last
        // vertical segment's smooth curve while swinging each leg outward.
        for side in [-1., 1.] {
            let x = 320. + side * 14.;
            let hinge = self.dot(x, 448., 6., SILVER);
            self.shape([x - 3., 389., 6., 59.], Form::Rectangle, STEEL, 0.);
            self.shape([x - 2., 390., 2., 52.], Form::Rectangle, ICE, 0.);
            self.bar(x - 5., 387., 10., 4., HULL);
            self.reveal(hinge, 46500);
            let mut keys = vec![];
            for t in (46500..=50300).step_by(200) {
                let descent = e6_scene::Easing::Smooth.sample((t - 42700) as f32 / 7600.);
                let unfold = e6_scene::Easing::Smooth.sample(((t - 46500) as f32 / 2350.).min(1.));
                keys.push((
                    t,
                    0.6,
                    side * 115. * unfold,
                    -146. - 0.4 * side * 14.,
                    30. + 60. * descent - 0.4 * 174.,
                ));
            }
            self.animate(hinge, &keys);
        }
    }
    fn bell(&mut self, x: f32, y: f32, w: f32, h: f32, tint: u32) {
        self.shape(
            [x - w * 0.32, y, w * 0.64, h * 0.65],
            Form::Trapezoid,
            HULL,
            0.,
        );
        self.shape(
            [x - w * 0.5, y + h * 0.27, w, h * 0.73],
            Form::Trapezoid,
            tint,
            0.,
        );
        self.shape(
            [x - w * 0.38, y + h * 0.3, w * 0.56, h * 0.7],
            Form::Trapezoid,
            HULL,
            0.,
        );
        for j in 0..4 {
            let f = j as f32 / 4.;
            let span = w * (0.66 + 0.32 * f);
            self.bar(
                x - span * 0.5,
                y + h * (0.36 + 0.54 * f),
                span,
                h * 0.024,
                STEEL,
            );
        }
        self.bar(x - w * 0.5, y + h * 0.91, w, h * 0.09, ICE);
        self.bar(x - w * 0.32, y + h * 0.26, w * 0.64, h * 0.06, SILVER);
    }
    fn upper(&mut self) {
        self.bell(320., 180., 22., 17., SILVER);
        self.bar(305., 120., 30., 64., WHITE);
        self.bar(305., 120., 5., 64., SILVER);
        self.bar(310., 120., 6., 64., ICE);
        self.bar(332., 120., 3., 64., ICE);
        for y in [124., 128., 177., 181.] {
            self.bar(305., y, 30., 1., SILVER);
        }
        self.dot(320., 151., 12., BLUE);
        self.shape([311., 150., 18., 1.6], Form::Rectangle, PLUME, -35.);
    }
    fn dragon(&mut self) {
        self.bar(305., 97., 30., 23., HULL);
        for x in [306., 311., 316., 321., 326., 331.] {
            self.bar(x, 98., 1., 21., STEEL);
        }
        self.bar(302., 96., 3., 24., ICE);
        self.bar(335., 96., 3., 24., WHITE);
        self.bar(304., 94., 32., 4., INK);
        self.shape([304., 71., 32., 23.], Form::Trapezoid, WHITE, 0.);
        self.shape([305., 72., 6., 21.], Form::Rectangle, ICE, 13.);
        self.shape([310., 79., 20., 6.], Form::Rounded, INK, 0.);
        self.bar(319., 79., 2., 6., ICE);
        for x in [311., 326.] {
            self.bar(x, 80., 3., 1., STEEL);
            self.dot(x + 1.5, 89., 2., SILVER);
        }
        self.bar(311., 94., 18., 0.9, SILVER);
        self.bar(313., 70., 14., 1., INK);
        for n in 0..4 {
            self.bar(305., 100. + n as f32 * 5., 30., 0.45, STEEL);
        }
        self.bar(313., 68., 14., 4., STEEL);
    }
    fn cap(&mut self) {
        self.shape([310., 63., 20., 10.], Form::Ellipse, ICE, 0.);
        self.bar(310., 68., 20., 4., WHITE);
    }
    fn pad(&mut self) {
        self.bar(0., 0., 648., 562.5, PAD);
        for (y, c) in [
            (232., 0xff337eb2),
            (326., 0xff5599bf),
            (397., 0xff89bfd4),
            (442., 0xff358da9),
            (465., HULL),
        ] {
            self.bar(0., y, 648., 562.5 - y, c);
        }
        for (x, y, w) in [
            (35., 249., 81.),
            (435., 287., 145.),
            (494., 328., 118.),
            (57., 369., 60.),
        ] {
            for j in 0..3 {
                self.shape(
                    [
                        x + j as f32 * w * 0.25,
                        y - j as f32 * 4.,
                        w * 0.53,
                        7. + j as f32 * 4.,
                    ],
                    Form::Ellipse,
                    ICE,
                    0.,
                );
            }
            self.bar(x, y + 5., w, 4., ICE);
        }
        let systems = self.label([408., 45., 222., 36.], "GROUND SYSTEMS", 16., WHITE);
        self.script.push_str(&format!("hide {systems} 29800\n"));
        for (j, (t, system)) in [
            (5300, "ESCAPE ARMED"),
            (7800, "STAGE 1 LOAD"),
            (10300, "STAGE 2 LOAD"),
            (13300, "ENGINE CHILL"),
            (17500, "DRAGON POWER"),
            (21500, "FLIGHT CHECKS"),
            (23800, "LAUNCH GO"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 96. + j as f32 * 24.;
            let lamp = self.dot(419., y, 9., HULL);
            let name = self.label([428., y - 13., 197., 26.], system, 13., ICE);
            self.script.push_str(&format!(
                "color {lamp} {t} {CYAN:X}\nhide {lamp} 29800\nhide {name} 29800\n"
            ));
        }

        let fixed = self.dot(320., 465., 1., 0);
        // Water tower and the service structure behind the stack.
        for x in [515., 546.] {
            self.bar(x, 363., 4., 105., ICE);
        }
        self.shape([500., 332., 63., 39.], Form::Ellipse, WHITE, 0.);
        self.bar(501., 350., 61., 4., SILVER);
        self.bar(173., 64., 8., 398., INK);
        self.bar(224., 64., 8., 398., INK);
        self.bar(180., 40., 3., 44., SILVER);
        self.dot(181.5, 40., 6., FIRE);
        for i in 0..8 {
            let y = 64. + i as f32 * 49.;
            self.bar(168., y, 71., 7., HULL);
            self.shape(
                [201., y - 6., 4., 68.],
                Form::Rectangle,
                HULL,
                if i % 2 == 0 { 45. } else { -45. },
            );
        }
        self.bar(160., 56., 84., 14., ICE);
        self.bar(190., 65., 6., 393., STEEL);
        self.bar(227., 189., 58., 6., HULL);
        self.bar(270., 187., 12., 279., HULL);
        for y in [196., 239., 358., 419.] {
            self.bar(280., y, 25., 5., STEEL);
        }
        self.shape([82., 461., 420., 78.], Form::Trapezoid, STEEL, 0.);
        self.bar(127., 456., 332., 12., INK);
        self.bar(275., 458., 90., 64., INK);
        self.animate(fixed, &[(29800, 1., 0., 0., 0.), (42800, 0.44, 0., 0., 0.)]);
        let arm = self.bar(232., 77., 72., 11., ICE);
        self.bar(233., 80., 68., 4., HULL);
        self.animate(
            arm,
            &[
                (0, 1., 0., 0., 0.),
                (1800, 1., 0., 0., 0.),
                (4650, 0.64, 0., -58., 0.),
                (29800, 0.64, 0., -58., 0.),
                (42800, 0.2816, 0., 3.6, 214.2),
            ],
        );
        let plume = self.pivot();
        self.plume(462., 33., 88.);
        self.reveal(plume, 26800);
        self.animate(plume, LIFTOFF);
        let stack = self.pivot();
        self.upper();
        self.booster(false);
        self.dragon();
        self.cap();
        self.animate(stack, LIFTOFF);
        for j in 0..8 {
            let x = j as f32;
            let smoke = self.dot(
                300. + x * 6.,
                484.,
                40. + x * 3.,
                [ICE, WHITE, SILVER][j % 3],
            );
            self.reveal(smoke, 26800);
            let dir = if j % 2 == 0 { -1. } else { 1. };
            self.animate(
                smoke,
                &[
                    (26800, 0.01, 0., 0., 0.),
                    (29900, 1.3, 0., dir * (35. + x * 6.), 0.),
                    (42800, 2.4, 0., dir * (69. + x * 21.), -26. - x * 5.),
                ],
            );
        }
        self.bar(0., 520., 648., 42.5, HULL);
        self.label(
            [23., 522., 590., 34.],
            "LC-39A    /    KENNEDY SPACE CENTER     ·     FLORIDA",
            14.,
            ICE,
        );
    }
    fn space(&mut self) {
        for i in 0..49 {
            let x = 20. + ((i * 257) % 591) as f32;
            let y = 18. + ((i * 97 + i * i * 19) % 371) as f32;
            self.dot(
                x,
                y,
                if i % 7 == 0 { 3.5 } else { 1.8 },
                if i % 4 == 0 { WHITE } else { STEEL },
            );
        }
        for (y, c) in [
            (398., 0xff14436d),
            (407., 0xff2589bd),
            (413., CYAN),
            (416., 0xff1679a4),
            (429., 0xff114c75),
        ] {
            self.shape([0., y, 648., 562. - y], Form::Ellipse, c, 0.);
            self.bar(0., y + (562. - y) * 0.5, 648., (562. - y) * 0.5 + 0.5, c);
        }
        for i in 0..16 {
            let x = 44. + ((i * 109) % 477) as f32;
            let y = 455. + ((i * 37 + i * i * 7) % 72) as f32;
            self.shape(
                [x, y, 34. + (i % 4) as f32 * 17., 4.],
                Form::Rounded,
                0xff3687a7,
                0.,
            );
        }
    }

    fn ship(&mut self) {
        let ship = self.bar(86., 483., 176., 8., INK);
        self.bar(94., 491., 160., 13., HULL);
        self.bar(94., 504., 160., 37., 0xff114c75);
        self.bar(141., 483., 66., 3., FIRE);
        for x in [93., 239.] {
            self.bar(x, 470., 14., 13., STEEL);
        }
        self.reveal(ship, 35200);
        let label = self.label([57., 506., 279., 33.], "01  /  ATLANTIC RECOVERY", 14., ICE);
        self.reveal(label, 53700);
    }
    fn ascent(&mut self) {
        self.space();
        let booster = [CLIMB, RETURN].concat();
        let upper = [CLIMB, INSERT].concat();
        let exhaust = self.pivot();
        self.plume(462., 33., 88.);
        for n in exhaust..self.next() {
            self.script
                .push_str(&format!("hide {n} 16200\nshow {n} 35200\nhide {n} 38700\n"));
        }
        self.animate(exhaust, &booster);
        let final_burn = self.pivot();
        self.plume(462., 8., 96.);
        self.reveal(final_burn, 45100);
        for n in final_burn..self.next() {
            self.script.push_str(&format!("hide {n} 50300\n"));
        }
        self.animate(final_burn, &booster);
        self.ship();
        let engine = self.pivot();
        self.plume(196., 21., 97.);
        self.reveal(engine, 24500);
        for n in engine..self.next() {
            self.script.push_str(&format!("hide {n} 42700\n"));
        }
        self.animate(engine, &upper);
        let stage = self.pivot();
        self.upper();
        self.dragon();
        self.cap();
        self.animate(stage, &upper);
        let base = self.pivot();
        self.booster(true);
        self.animate(base, &booster);
        self.landing_legs();
    }
    fn orbit(&mut self) {
        self.space();
        let stage = self.pivot();
        self.upper();
        self.animate(
            stage,
            &[
                COAST,
                &[
                    (15900, 2.52, 90., -475., -23.),
                    (25900, 2.52, 90., -492., -23.),
                ],
            ]
            .concat(),
        );
        let crew = self.pivot();
        self.dragon();
        self.animate(crew, &[COAST, FREE].concat());
        // The hinge follows the capsule until release, then rotates locally.
        let lid = self.dot(310., 72., 1., 0);
        self.cap();
        let hinge = [COAST, FREE]
            .concat()
            .into_iter()
            .map(|(t, k, _, x, y)| {
                (
                    t,
                    k,
                    if t == 25900 { -23. } else { 90. },
                    x + 10. + 202. * k,
                    y + 202. - 10. * k,
                )
            })
            .collect::<Vec<_>>();
        self.animate(lid, &hinge);
        self.label(
            [34., 494., 550., 36.],
            "CREW DRAGON    /    LOW EARTH ORBIT",
            16.,
            WHITE,
        );
    }

    // Directed cuts enter a close framing, then track the hardware during
    // the shot. Each point is a canvas coordinate on the 1000 × 562.5 stage.
    fn camera(&mut self, chapter: usize) {
        let cuts: &[(u32, f32, f32, f32, bool)] = match chapter {
            0 => &[
                (0, 1., 500., 281.25, false),
                (1800, 6., 269., 85., true),
                (5100, 7., 297., 88., false),
                (7100, 9.5, 314., 93., false),
                (7400, 1., 500., 281.25, true),
                (10400, 5., 320., 155., true),
                (13000, 5.5, 320., 188., false),
                (13300, 1., 500., 281.25, true),
                (14300, 7., 320., 449., true),
                (17100, 9., 320., 455., false),
                (17500, 1., 500., 281.25, true),
                (18700, 7., 320., 100., true),
                (21000, 8., 320., 92., false),
                (21500, 1., 500., 281.25, true),
                (25400, 6.5, 320., 445., true),
                (26800, 7., 320., 455., false),
                (29100, 5., 320., 443., false),
                (29600, 1., 500., 281.25, true),
                (42800, 1., 500., 281.25, false),
            ],
            1 => &[
                (0, 1., 500., 281.25, false),
                (9800, 3.8, 295., 250., true),
                (13200, 4., 298., 258., false),
                (13600, 1., 500., 281.25, true),
                (15100, 6., 160., 348., true),
                (17100, 7., 154., 344., false),
                (17500, 1., 500., 281.25, true),
                (18700, 6., 380., 221., true),
                (21500, 5., 366., 229., false),
                (22700, 1., 500., 281.25, true),
                (24400, 5., 391., 230., true),
                (27700, 5.5, 396., 216., false),
                (28400, 1., 500., 281.25, true),
                (32400, 5., 236., 208., true),
                (35000, 5., 184., 199., false),
                (35200, 1., 500., 281.25, true),
                (41200, 5., 463., 177., true),
                (44000, 5.5, 477., 181., false),
                (44300, 1., 500., 281.25, true),
                (46200, 5.1, 174., 421., true),
                (50600, 6.3, 174., 465., false),
                (53400, 5., 174., 436., false),
                (53700, 1., 500., 281.25, true),
            ],
            _ => &[
                (0, 1., 500., 281.25, false),
                (7350, 4., 372., 250., true),
                (9500, 5., 372., 250., false),
                (12500, 4.2, 331., 250., false),
                (12800, 1., 500., 281.25, true),
                (15900, 5., 565., 250., true),
                (21500, 5.5, 584., 238., false),
                (24400, 4.6, 570., 238., false),
                (24900, 1., 500., 281.25, true),
            ],
        };
        let details: &[(u32, &str)] = match chapter {
            0 => &[
                (14300, "Merlin bells"),
                (18700, "Dragon trunk"),
                (25400, "Engine bay"),
                (41800, "Tower clear"),
            ],
            1 => &[
                (15100, "Engine cluster"),
                (32400, "Grid fins"),
                (46500, "Leg deployment"),
            ],
            _ => &[(7350, "Stage adapter"), (15900, "Docking port")],
        };
        for (ms, name) in details {
            self.script.push_str(&format!("cue {ms} {name}\n"));
        }
        self.script.push_str("camera\n");
        for &(t, scale, x, y, cut) in cuts {
            let curve = if cut { "hold" } else { "smooth" };
            self.script.push_str(&format!(
                "at {t} {scale} 0 {} {} {curve}\n",
                x / 1000. - 0.5,
                y / 562.5 - 0.5
            ));
        }
    }

    fn panel(&mut self, i: usize, events: &[Event]) {
        self.bar(648., 0., 352., 562.5, 0xff0c2036);
        self.bar(648., 0., 2., 562.5, STEEL);
        self.label(
            [674., 24., 302., 34.],
            "DEMO-2     /     30 MAY 2020",
            15.,
            CYAN,
        );
        self.label([668., 49., 308., 77.], "Falcon 9", 52., WHITE);
        self.bar(678., 133., 292., 1., STEEL);
        self.label([674., 143., 58., 41.], "T", 18., FIRE);
        let clock = self.label(
            [696., 143., 125., 41.],
            ["−42:00", "+00:00", "+09:22"][i],
            21.,
            FIRE,
        );
        self.label(
            [805., 143., 180., 41.],
            ["01 / COUNTDOWN", "02 / ASCENT", "03 / ORBIT"][i],
            15.,
            SILVER,
        );
        let title = self.label([672., 183., 310., 52.], events[0].2, 30., WHITE);
        let note = self.label([673., 221., 305., 91.], events[0].3, 17., ICE);
        for pair in events.windows(2) {
            let (start, from, _, _) = pair[0];
            let from = if i == 1 && start == 0 { 13 } else { from };
            let (end, to, _, _) = pair[1];
            self.script
                .push_str(&format!("timer {clock} {start} {end} {from} {to}\n"));
        }
        if i == 0 {
            self.script
                .push_str(&format!("timer {clock} 29800 42800 0 13\n"));
        }
        let stamp = self.label([675., 307., 300., 28.], "EVENT TIME", 13., CYAN);
        for &(t, seconds, name, copy) in events {
            let sign = if seconds < 0 { "−" } else { "+" };
            self.script.push_str(&format!(
                "text {stamp} {t} EVENT T{sign}{:02}:{:02}\n",
                seconds.abs() / 60,
                seconds.abs() % 60
            ));
            self.script.push_str(&format!(
                "cue {t} {name}\ntext {title} {t} {name}\ntext {note} {t} {copy}\n"
            ));
        }
        self.bar(678., 339., 292., 1., STEEL);
        self.dial(i);
        self.engines(i);
        self.bar(678., 492., 292., 1., STEEL);
        self.label(
            [673., 501., 312., 46.],
            "PLANNED TIMES · COMPRESSED\nILLUSTRATED MOTION",
            14.,
            SILVER,
        );
    }
    fn dial(&mut self, i: usize) {
        let (x, y) = (738., 403.);
        self.dot(x, y, 90., STEEL);
        self.dot(x, y, 87., INK);
        for n in 0..12 {
            let a = (n as f32 * 30.).to_radians();
            self.dot(
                x + 38. * a.sin(),
                y + 38. * a.cos(),
                if n % 3 == 0 { 4. } else { 2. },
                SILVER,
            );
        }
        let needle = self.dot(x, y, 8., WHITE);
        self.shape([x - 6., y - 29., 12., 29.], Form::Triangle, CYAN, 0.);
        self.shape([x - 4., y, 8., 24.], Form::Triangle, STEEL, 180.);
        let poses = match i {
            0 => LIFTOFF.to_vec(),
            1 => [CLIMB, INSERT].concat(),
            _ => [COAST, FREE].concat(),
        };
        self.animate(
            needle,
            &poses
                .iter()
                .map(|&(t, _, a, _, _)| (t, 1., a, 0., 0.))
                .collect::<Vec<_>>(),
        );
        self.label([687., 451., 137., 28.], "ATTITUDE", 15., ICE);
    }
    fn engines(&mut self, i: usize) {
        let x = 894.;
        let y = 403.;
        for n in (if i == 2 { 8 } else { 0 })..9 {
            let a = (n as f32 * 45.).to_radians();
            let r = if n == 8 { 0. } else { 31. };
            let lamp = self.dot(
                x + r * a.sin(),
                y + r * a.cos(),
                13.,
                if i == 1 { FIRE } else { STEEL },
            );
            if i == 0 {
                self.script
                    .push_str(&format!("color {lamp} 26800 {FIRE:X}\n"));
            }
            if i == 1 {
                self.script
                    .push_str(&format!("color {lamp} 16200 {STEEL:X}\n"));
                if n == 8 {
                    self.script.push_str(&format!(
                        "color {lamp} 24500 {FIRE:X}\ncolor {lamp} 42700 {STEEL:X}\n"
                    ));
                } else {
                    self.script.push_str(&format!("hide {lamp} 24500\n"));
                }
            }
        }
        let name = self.label(
            [841., 451., 148., 28.],
            if i == 2 { "M VAC" } else { "MERLIN 1D" },
            15.,
            ICE,
        );
        if i == 1 {
            self.script.push_str(&format!("text {name} 24500 M VAC\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::compile;

    #[test]
    fn every_shot_has_time_to_read_its_cue() -> Result<(), String> {
        let layout = Preset::LaunchSequence.build(Scheme::Iris);
        for frame in layout.elements.iter().filter(|e| e.kind == Kind::Frame) {
            let clip = compile(&frame.script)?;
            let mut end = clip.duration();
            for (ms, name) in clip.cues().rev() {
                assert!(end - ms >= 1000, "{name} lasts less than a second");
                end = ms;
            }
        }
        Ok(())
    }

    #[test]
    fn exhaust_stays_on_the_illustrated_bell_axis_and_the_pad_exit_is_vertical()
    -> Result<(), String> {
        let layout = Preset::LaunchSequence.build(Scheme::Coast);
        let mut counts = [0; 2];
        for (i, frame) in layout
            .elements
            .iter()
            .filter(|e| e.kind == Kind::Frame)
            .take(2)
            .enumerate()
        {
            let clip = compile(&frame.script)?;
            clip.check(Some(frame.id), &layout.elements)?;
            let originals = layout
                .elements
                .iter()
                .filter(|e| frame.bounds.contains(e.bounds.center()))
                .cloned()
                .collect::<Vec<_>>();
            let rims: Vec<_> = originals
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    let b = e.bounds;
                    e.color == ICE
                        && (b.center().x - frame.bounds.min.x - 320.).abs() < 0.01
                        && ((b.size().width - 8.).abs() < 0.01
                            || (b.size().width - 22.).abs() < 0.01)
                })
                .map(|(index, _)| index)
                .collect();
            assert_eq!(rims.len(), 2);
            for ms in (0..=clip.duration()).step_by(100) {
                let mut pose = originals.clone();
                clip.transform(ms, frame.bounds, &mut pose);
                if i == 0 {
                    let rim = &pose[rims[1]];
                    assert_eq!(rim.rotation, 0.);
                    assert!((rim.bounds.center().x - 320.).abs() < 0.01);
                    if ms == clip.duration() {
                        let top = pose
                            .iter()
                            .find(|e| {
                                e.color == FIRE
                                    && e.kind == Kind::Ellipse
                                    && e.bounds.center().x < 300.
                            })
                            .ok_or("missing mast beacon")?;
                        assert!(rim.bounds.center().y < top.bounds.center().y);
                    }
                }
                for plume in pose
                    .iter()
                    .filter(|e| !e.hidden && e.color == PLUME && e.diagram.form == Form::Triangle)
                {
                    let base = plume.bounds.center();
                    let found = rims.iter().any(|&index| {
                        let bell = &pose[index];
                        let rim = bell.bounds.center();
                        let (sin, cos) = bell.rotation.sin_cos();
                        let (x, y) = (base.x - rim.x, base.y - rim.y);
                        let lateral = x * cos + y * sin;
                        let aft = y * cos - x * sin;
                        lateral.abs() < 0.01
                            && (aft - plume.bounds.size().height * 0.5).abs() < 2.
                            && (plume.rotation - bell.rotation - std::f32::consts::PI).abs() < 0.001
                    });
                    assert!(found, "misaligned plume in scene {i} at {ms} ms");
                    counts[i] += 1;
                }
            }
        }
        assert!(counts.into_iter().all(|n| n > 100));
        Ok(())
    }
}
