//! Demo-2. The clock labels follow NASA's May 30 launch plan. Screen positions,
//! vehicle attitude and playback intervals are editorial illustrations.
mod rendezvous;
use super::*;
use e6_scene::FillStyle;

const INK: u32 = 0xff071626;
const ICE: u32 = 0xffd5e5f3;
const SILVER: u32 = 0xff92acc5;
const STEEL: u32 = 0xff456280;
const CYAN: u32 = 0xff68efdf;
const FIRE: u32 = 0xffffb44d;
const BLUE: u32 = 0xff126bb6;
const HULL: u32 = 0xff152e48;
const EXPANSION_LIP: u32 = 0x5c9db1fb;
const PLUME: u32 = 0xffff6838;
const PAD: u32 = 0xff23639a;

// The shared pivot lets two independent tracks start as one assembled stack.
const PIVOT: (f32, f32) = (320., 274.);
type Pose = (u32, f32, f32, f32, f32);
const LIFTOFF: &[Pose] = &[
    (0, 1., 0., 0., 0.),
    (83600, 1., 0., 0., 0.),
    (109600, 0.44, 0., 0., -144.),
];
const CLIMB: &[Pose] = &[
    (0, 0.44, 0., 0., -144.),
    (4800, 0.68, 0., 0., -54.),
    (17600, 0.80, 22., -26., -34.),
    (32400, 0.91, 62., -15., -12.),
    (38400, 0.91, 62., -12., -14.),
];
const RETURN: &[Pose] = &[
    (53400, 0.76, 82., -104., -10.),
    (70400, 0.61, 24., -153., -43.),
    (85400, 0.6, 0., -146., 30.),
    (100600, 0.6, 0., -146., 90.),
    (110200, 0.6, 0., -146., 90.),
];
const INSERT: &[Pose] = &[
    (53400, 0.94, 68., 13., -18.),
    (70400, 1.05, 80., 47., -76.),
    (85400, 1.15, 87., 66., -96.),
    (110200, 1.15, 90., 78., -100.),
];
const COAST: &[Pose] = &[
    (0, 1.15, 90., 78., -100.),
    (12600, 2.52, 90., -334., -23.),
    (19200, 2.52, 90., -334., -23.),
];
const FREE: &[Pose] = &[
    (28400, 2.52, 90., -290., -23.),
    (36000, 2.52, 90., -258., -23.),
    (51800, 2.52, 90., -235., -23.),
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
        10600,
        -2220,
        "Escape armed",
        "Dragon’s launch escape system is armed.",
    ),
    (
        15600,
        -2100,
        "Propellant load",
        "Kerosene and first-stage liquid oxygen loading begin.",
    ),
    (
        20600,
        -960,
        "Upper stage",
        "Liquid oxygen loading begins on stage two.",
    ),
    (
        26600,
        -420,
        "Engine chill",
        "The engines cool down ahead of ignition.",
    ),
    (
        35000,
        -300,
        "Internal power",
        "Dragon switches to its own power supply.",
    ),
    (
        43000,
        -60,
        "Final checks",
        "Flight computer checks and tank pressurization begin.",
    ),
    (
        71600,
        -45,
        "Go for launch",
        "The launch director clears Falcon 9 for flight.",
    ),
    (
        77600,
        -3,
        "Ignition",
        "The engine controller starts the ignition sequence.",
    ),
    (
        83600,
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
        17600,
        58,
        "Max Q",
        "The vehicle passes peak aerodynamic pressure.",
    ),
    (
        32400,
        153,
        "Main cutoff",
        "MECO   /   The nine first-stage engines shut down.",
    ),
    (
        38400,
        156,
        "Stage separation",
        "The booster breaks away from the upper stage.",
    ),
    (
        49000,
        164,
        "Vacuum ignition",
        "One Merlin Vacuum engine drives stage two onward.",
    ),
    (
        70400,
        435,
        "Entry burn",
        "The booster slows for entry. Grid fins steer the descent.",
    ),
    (
        85400,
        527,
        "Upper cutoff",
        "SECO-1   /   The upper stage and Dragon coast in orbit.",
    ),
    (
        100600,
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
        19200,
        720,
        "Dragon release",
        "The capsule and trunk separate from stage two.",
    ),
    (
        36000,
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
        self.size = Size::new(4240., 562.5);
        let mut previous: Option<usize> = None;
        for (i, (name, events)) in [
            ("Countdown", COUNTDOWN),
            ("Ascent", ASCENT),
            ("Orbit", ORBIT),
            ("Rendezvous", &[]),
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
            if i == 3 {
                film.rendezvous();
            } else {
                match i {
                    0 => film.pad(),
                    1 => film.ascent(),
                    _ => film.orbit(),
                }
                film.panel(i, events);
                film.camera(i);
                film.commentary(i);
            }
            film.layout.elements[f].script = film.script;
        }
    }
}

impl Shot<'_> {
    fn next(&self) -> usize {
        self.layout.elements.len() + 1
    }
    fn light(&mut self, style: FillStyle) {
        if let Some(e) = self.layout.elements.last_mut() {
            e.diagram.fill_style = style;
        }
    }

    fn shell(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        self.bar(x, y, w, h, color);
        self.light(FillStyle::Cylinder);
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
    fn atmosphere(&mut self, cluster: bool) {
        let w = if cluster { 31. } else { 8. };
        self.shape(
            [320. - w * 1.35, 440., w * 2.7, 112.],
            Form::Ellipse,
            0xafffa349,
            0.,
        );
        self.light(FillStyle::Glow);
        // The hottest region is broken into shock cells at the exit,
        // followed by a turbulent, progressively dimmer mixing layer.
        for (k, h, c) in [
            (1.27, 95., 0x38ff7b32),
            (1., 89., PLUME),
            (0.96, 86., 0xffff9a35),
            (0.84, 77., 0xffffc05b),
            (0.64, 68., 0xffffedb6),
        ] {
            self.shape(
                [320. - w * k * 0.5, 463., w * k, h],
                Form::Triangle,
                c,
                180.,
            );
        }
        let exits: &[f32] = if cluster {
            &[309.5, 320., 330.5]
        } else {
            &[320.]
        };
        for &x in exits {
            self.shape([x - 4., 463., 8., 33.], Form::Triangle, 0x92f7812e, 180.);
            for j in 0..4 {
                let k = j as f32;
                let width = 7.3 - k * 0.58;
                let center = x + (320. - x) * k * 0.061;
                let y = 463. + k * 8.6;
                self.shape(
                    [center - width * 0.5, y, width, 9.3],
                    Form::Diamond,
                    0xcaffedbd,
                    0.,
                );
                self.light(FillStyle::Glow);
                self.shape(
                    [center - width * 0.29, y + 1.35, width * 0.58, 6.6],
                    Form::Diamond,
                    0xa8ffffff,
                    0.,
                );
            }
        }
    }

    fn expansion(&mut self, y: f32, width: f32, length: f32) {
        // A short expanding lip and a fan of overlapping jets. Opacity
        // follows the local axis so there is no hard downstream boundary.
        self.shape(
            [320. - width / 1.28, y, width / 0.64, length * 0.28],
            Form::Trapezoid,
            EXPANSION_LIP,
            0.,
        );
        self.light(FillStyle::Fade);
        for j in -5..=5 {
            let u = j as f32 / 5.;
            let w = length * (1.46 - u.abs() * 0.32);
            let h = length * (1. - u.abs() * 0.21);
            self.shape(
                [320. + u * width * 0.45 - w * 0.5, y, w, h],
                Form::Triangle,
                if j % 2 == 0 { 0x24ffbb89 } else { 0x16a8b7fc },
                0.,
            );
            self.light(FillStyle::Fade);
        }
        self.shape(
            [320. - width * 1.5, y - 9., width * 3., length * 0.58],
            Form::Ellipse,
            0x80ffc596,
            0.,
        );
        self.light(FillStyle::Glow);
    }

    fn booster(&mut self, landing: bool) {
        self.shell(305., 183., 30., 271., 0xffe6edf2);
        self.shell(305., 183., 30., 36., HULL);
        for y in [184.2, 186., 213., 216.] {
            self.bar(305., y, 30., 0.42, STEEL);
        }
        for j in 0..11 {
            self.dot(306. + j as f32 * 2.8, 185., 0.55, SILVER);
        }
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
                self.script.push_str(&format!("hide {leg} 93000\n"));
            }
        }
        self.shell(303., 446., 34., 9., HULL);
        self.bar(304., 447., 32., 0.6, STEEL);
        for n in 0..12 {
            self.dot(305.5 + n as f32 * 2.6, 449., 0.54, SILVER);
        }
        for x in [309.5, 320., 330.5] {
            self.bar(x - 1., 449., 2., 6., STEEL);
            self.bar(x - 0.8, 449., 0.33, 5., SILVER);
            self.bar(x - 2., 452., 4., 0.55, SILVER);
        }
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
            self.reveal(fins, 63400);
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
            self.reveal(hinge, 93000);
            let mut keys = vec![];
            for t in (93000..=100600).step_by(400) {
                let descent = e6_scene::Easing::Smooth.sample((t - 85400) as f32 / 15200.);
                let unfold = e6_scene::Easing::Smooth.sample(((t - 93000) as f32 / 4700.).min(1.));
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
        self.light(FillStyle::Cylinder);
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
        self.shell(305., 120., 30., 64., 0xffe6edf2);
        self.bar(306., 180., 28., 4., HULL);
        for i in 0..6 {
            self.bar(308. + i as f32 * 4.5, 181., 1., 2., STEEL);
        }
        self.bar(308., 120., 1., 60., SILVER);
        for y in [124., 128., 177., 181.] {
            self.bar(305., y, 30., 1., SILVER);
        }
        self.dot(320., 151., 12., BLUE);
        self.shape([311., 150., 18., 1.6], Form::Rectangle, PLUME, -35.);
    }
    fn dragon(&mut self) {
        self.shell(305., 97., 30., 23., HULL);
        for x in [306., 311., 316., 321., 326., 331.] {
            self.bar(x, 98., 1., 21., STEEL);
        }
        self.bar(302., 96., 3., 24., ICE);
        self.bar(335., 96., 3., 24., WHITE);
        self.bar(304., 94., 32., 4., INK);
        self.shape([304., 71., 32., 23.], Form::Trapezoid, WHITE, 0.);
        self.light(FillStyle::Cylinder);
        self.shape([305., 72., 6., 21.], Form::Rectangle, ICE, 13.);
        self.shape([310., 79., 20., 6.], Form::Rounded, INK, 0.);
        self.bar(319., 79., 2., 6., ICE);
        for x in [311., 326.] {
            self.bar(x, 80., 3., 1., STEEL);
            self.dot(x + 1.5, 89., 2., SILVER);
        }
        self.bar(311., 94., 18., 0.9, SILVER);
        self.bar(313., 70., 14., 1., INK);
        self.bar(314., 67.6, 12., 1.4, ICE);
        self.bar(316., 66.8, 8., 1., STEEL);
        self.dot(310., 72., 2.8, STEEL);
        self.dot(310., 72., 1.3, ICE);
        self.bar(308., 92., 24., 0.4, SILVER);
        for n in 0..4 {
            self.bar(305., 100. + n as f32 * 5., 30., 0.45, STEEL);
        }
        self.bar(313., 68., 14., 4., STEEL);
    }
    fn cap(&mut self) {
        self.shape([310., 63., 20., 10.], Form::Ellipse, ICE, 0.);
        self.light(FillStyle::Cylinder);
        self.shell(310., 68., 20., 4., WHITE);
    }
    fn pad(&mut self) {
        self.bar(0., 0., 648., 562.5, PAD);
        self.bar(0., 0., 648., 440., 0xff478fbd);
        self.light(FillStyle::Shade);
        self.bar(0., 440., 648., 25., 0xff358da9);
        self.bar(0., 465., 648., 97.5, HULL);
        for j in 0..14 {
            let x = (j * 107 % 557) as f32;
            self.bar(
                x,
                444. + (j * 7 % 18) as f32,
                23. + (j % 3) as f32 * 20.,
                0.9,
                0x88afdae8,
            );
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
        self.script.push_str(&format!("hide {systems} 83600\n"));
        for (j, (t, system)) in [
            (10600, "ESCAPE ARMED"),
            (15600, "STAGE 1 LOAD"),
            (20600, "STAGE 2 LOAD"),
            (26600, "ENGINE CHILL"),
            (35000, "DRAGON POWER"),
            (43000, "FLIGHT CHECKS"),
            (71600, "LAUNCH GO"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 96. + j as f32 * 24.;
            let lamp = self.dot(419., y, 9., HULL);
            let name = self.label([428., y - 13., 197., 26.], system, 13., ICE);
            self.script.push_str(&format!(
                "color {lamp} {t} {CYAN:X}\nhide {lamp} 83600\nhide {name} 83600\n"
            ));
        }

        let fixed = self.dot(320., 465., 1., 0);
        // Water tower and the service structure behind the stack.
        for x in [515., 546.] {
            self.bar(x, 363., 4., 105., ICE);
        }
        self.shape([500., 332., 63., 39.], Form::Ellipse, WHITE, 0.);
        self.light(FillStyle::Shade);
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
        self.animate(
            fixed,
            &[(83600, 1., 0., 0., 0.), (109600, 0.44, 0., 0., 0.)],
        );
        let arm = self.bar(232., 77., 72., 11., ICE);
        self.bar(233., 80., 68., 4., HULL);
        for j in 0..8 {
            self.bar(236. + j as f32 * 8., 80., 0.9, 4., SILVER);
            self.dot(236. + j as f32 * 8., 86., 0.7, STEEL);
        }
        self.bar(299., 75., 6., 15., WHITE);
        self.bar(304., 76., 1.2, 13., STEEL);
        self.animate(
            arm,
            &[
                (0, 1., 0., 0., 0.),
                (3600, 1., 0., 0., 0.),
                (9300, 0.64, 0., -58., 0.),
                (83600, 0.64, 0., -58., 0.),
                (109600, 0.2816, 0., 3.6, 214.2),
            ],
        );
        for j in 0..5 {
            let x = j as f32;
            let cloud = self.shape(
                [334., 418. + x * 3., 12., 6.],
                Form::Ellipse,
                0x88f9fcff,
                0.,
            );
            self.light(FillStyle::Glow);
            self.reveal(cloud, 26600 + j * 660);
            self.animate(
                cloud,
                &[
                    (26600 + j * 660, 0.04, 0., 0., 0.),
                    (31400 + j * 660, 2.4, 0., 24., 8.),
                    (36200 + j * 660, 4., 0., 62., 21.),
                ],
            );
            self.script.push_str(&format!(
                "color {cloud} {} 45F9FCFF\nhide {cloud} {}\n",
                31800 + j * 660,
                35400 + j * 660
            ));
        }
        let plume = self.pivot();
        self.atmosphere(true);
        self.reveal(plume, 77600);
        // Keep the first flash at the bell mouths before the jets fill in.
        for n in plume + 1..self.next() {
            let fill = self.layout.elements[n - 1].color;
            self.script.push_str(&format!(
                "color {n} 77600 {:08X}\ncolor {n} {} {fill:08X}\n",
                fill & 0x3fffffff,
                77800 + (n - plume) * 9
            ));
        }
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
                484. + 6. * (x * 1.8).cos(),
                62. + x * 2.5,
                [0xbbeaf1f7, 0xbbe3ebf2, 0xaac4d2de][j % 3],
            );
            for k in 0..6 {
                let angle = k as f32 * 1.03;
                let r = 14. + 1.2 * x;
                self.dot(
                    300. + x * 6. + r * angle.cos(),
                    484. + 6. * (x * 1.8).cos() + r * angle.sin(),
                    32. + x * 1.5 + (k % 2) as f32 * 4.,
                    if k > 3 { 0x9af3f8ff } else { 0x86b2c2d0 },
                );
            }
            for puff in &mut self.layout.elements[smoke - 1..] {
                puff.diagram.fill_style = FillStyle::Glow;
            }
            let start = 77600 + j as u32 * 310;
            self.reveal(smoke, start);
            let dir = if j % 2 == 0 { -1. } else { 1. };
            self.animate(
                smoke,
                &[
                    (start, 0.3, 0., 0., 0.),
                    (start + 2400, 0.82, 0., dir * (17. + x * 2.), 3.),
                    (83800, 1.3, 0., dir * (35. + x * 6.), 0.),
                    (109600, 2.4, 0., dir * (69. + x * 21.), -26. - x * 5.),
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
        self.reveal(ship, 70400);
        let label = self.label([57., 506., 279., 33.], "01  /  ATLANTIC RECOVERY", 14., ICE);
        self.reveal(label, 107400);
    }
    fn ascent(&mut self) {
        self.space();
        let air = self.bar(0., 0., 648., 562.5, PAD);
        self.light(FillStyle::Shade);
        for n in 0..=32u32 {
            let opacity = 255 * (32 - n) / 32;
            self.script.push_str(&format!(
                "color {air} {} {:08X}\n",
                n * 820,
                (opacity << 24) | (PAD & 0xffffff)
            ));
        }
        let booster = [CLIMB, RETURN].concat();
        let upper = [CLIMB, INSERT].concat();
        let exhaust = self.pivot();
        self.atmosphere(true);
        for n in exhaust..self.next() {
            self.script
                .push_str(&format!("hide {n} 27200\nshow {n} 70400\nhide {n} 77400\n"));
        }
        self.animate(exhaust, &booster);
        let thinning = self.pivot();
        self.expansion(463., 30., 99.);
        self.reveal(thinning, 27200);
        for n in thinning..self.next() {
            self.script.push_str(&format!("hide {n} 32400\n"));
        }
        self.animate(thinning, &booster);
        let final_burn = self.pivot();
        self.atmosphere(false);
        self.reveal(final_burn, 90200);
        for n in final_burn..self.next() {
            self.script.push_str(&format!("hide {n} 100600\n"));
        }
        self.animate(final_burn, &booster);
        self.ship();
        let engine = self.pivot();
        self.expansion(197., 22., 126.);
        self.reveal(engine, 49000);
        for n in engine..self.next() {
            self.script.push_str(&format!("hide {n} 85400\n"));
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
                    (31800, 2.52, 90., -475., -23.),
                    (51800, 2.52, 90., -492., -23.),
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
                    if t == 51800 { -23. } else { 90. },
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
                (3600, 6., 269., 85., true),
                (10200, 7., 297., 88., false),
                (14200, 9.5, 314., 93., false),
                (14800, 1., 500., 281.25, true),
                (20800, 5., 320., 155., true),
                (26000, 5.5, 320., 188., false),
                (26600, 1., 500., 281.25, true),
                (28600, 7., 320., 449., true),
                (34200, 9., 320., 455., false),
                (35000, 1., 500., 281.25, true),
                (37400, 7., 320., 100., true),
                (42000, 8., 320., 92., false),
                (43000, 1., 500., 281.25, true),
                (47800, 5.55, 894., 405., true),
                (55000, 5.95, 894., 405., false),
                (56300, 12., 894., 403., false),
                (63000, 14., 894., 403., false),
                (64000, 1., 500., 281.25, true),
                (74800, 6.5, 320., 445., true),
                (77600, 7., 320., 455., false),
                (82200, 5., 320., 443., false),
                (83200, 1., 500., 281.25, true),
                (87500, 4.7, 320., 431., true),
                (90600, 4.5, 320., 412., false),
                (93300, 4.1, 320., 375., false),
                (93600, 1., 500., 281.25, true),
                (109600, 1., 500., 281.25, false),
            ],
            1 => &[
                (0, 1., 500., 281.25, false),
                (19600, 3.8, 295., 250., true),
                (26400, 4., 298., 258., false),
                (27200, 1., 500., 281.25, true),
                (30200, 6., 160., 348., true),
                (34200, 7., 154., 344., false),
                (35000, 1., 500., 281.25, true),
                (37400, 6., 380., 221., true),
                (43000, 5., 366., 229., false),
                (45400, 1., 500., 281.25, true),
                (48800, 5., 391., 230., true),
                (55400, 5.5, 396., 216., false),
                (56800, 1., 500., 281.25, true),
                (64800, 5., 236., 208., true),
                (70000, 5., 184., 199., false),
                (70400, 1., 500., 281.25, true),
                (71900, 4.7, 137., 347., true),
                (76400, 4.3, 147., 385., false),
                (77000, 1., 500., 281.25, true),
                (82400, 5., 463., 177., true),
                (88000, 5.5, 477., 181., false),
                (88600, 1., 500., 281.25, true),
                (92400, 5.1, 174., 421., true),
                (101200, 6.3, 174., 465., false),
                (106800, 5., 174., 436., false),
                (107400, 1., 500., 281.25, true),
            ],
            _ => &[
                (0, 1., 500., 281.25, false),
                (14700, 4., 372., 250., true),
                (19000, 5., 372., 250., false),
                (25000, 4.2, 331., 250., false),
                (25600, 1., 500., 281.25, true),
                (31800, 5., 565., 250., true),
                (43000, 5.5, 584., 238., false),
                (48800, 4.6, 570., 238., false),
                (49800, 1., 500., 281.25, true),
            ],
        };
        let details: &[(u32, &str)] = match chapter {
            0 => &[
                (28600, "Merlin bells"),
                (37400, "Dragon trunk"),
                (47800, "Engine layout"),
                (56300, "Center bell"),
                (74800, "Engine bay"),
                (87500, "Shock diamonds"),
                (107600, "Tower clear"),
            ],
            1 => &[
                (30200, "Engine cluster"),
                (64800, "Grid fins"),
                (93000, "Leg deployment"),
            ],
            _ => &[(14700, "Stage adapter"), (31800, "Docking port")],
        };
        for (ms, name) in details {
            self.script.push_str(&format!("cue {ms} {name}\n"));
        }
        self.direct(cuts);
    }

    fn direct(&mut self, cuts: &[(u32, f32, f32, f32, bool)]) {
        let mut close = false;
        for &(t, scale, _, _, _) in cuts {
            if close != (scale > 1.) {
                close = !close;
                self.script.push_str(&format!(
                    "locator {t} {}\n",
                    if close { "on" } else { "off" }
                ));
            }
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

    fn commentary(&mut self, chapter: usize) {
        let notes: &[(u32, &str)] = match chapter {
            0 => &[
                (
                    3600,
                    "Watch the white bridge. The crew used it to board Dragon. Now it has to get out of the way.",
                ),
                (
                    10600,
                    "Where’s the escape tower? Dragon carries its escape engines in the capsule itself.",
                ),
                (15000, ""),
                (
                    20800,
                    "That short white cylinder is stage two. Its engine is already there, hidden inside the black interstage.",
                ),
                (26600, ""),
                (
                    28600,
                    "Why chill an engine just before setting it on fire? Liquid oxygen has to stay liquid on its way in.",
                ),
                (35000, ""),
                (
                    37400,
                    "The dark panels below the capsule are solar cells. This whole section goes to orbit with the crew.",
                ),
                (43000, ""),
                (
                    47800,
                    "Here’s the view from below. Eight engines form the outer ring. The ninth sits in the middle.",
                ),
                (
                    56300,
                    "The opening looks like a circle from here. From the side you can see how the bell flares outward.",
                ),
                (64000, ""),
                (
                    74800,
                    "In this view the bells overlap. Watch the space below their rims.",
                ),
                (
                    79600,
                    "The engines are running, but the rocket is still on the ground. Ignition and liftoff are separate events.",
                ),
                (84500, ""),
                (
                    87500,
                    "See the bright diamonds? The supersonic exhaust expands and compresses as it meets the surrounding air.",
                ),
                (93600, ""),
                (
                    97600,
                    "Use the tower as a ruler. The vehicle rises straight up while the camera pulls back.",
                ),
                (106200, ""),
            ],
            1 => &[
                (
                    4900,
                    "Why start turning? To stay in orbit, Dragon needs an enormous amount of sideways speed.",
                ),
                (13200, ""),
                (
                    19600,
                    "Max Q is a contest between two changes. Speed is rising, but the air is getting thinner.",
                ),
                (27200, ""),
                (
                    30200,
                    "Watch the plume disappear. The two stages are still attached when the first stage shuts down.",
                ),
                (35000, ""),
                (
                    37400,
                    "Follow the black sleeve. It stays on the booster as the upper engine bell slides free.",
                ),
                (45400, ""),
                (
                    48800,
                    "Look at the exhaust. With so little air pushing back, the gas spreads into a wide fan.",
                ),
                (56800, ""),
                (
                    58600,
                    "Two journeys now. Dragon accelerates towards orbit while the booster turns back to land engines first.",
                ),
                (64000, ""),
                (
                    64800,
                    "Those lattices are grid fins. Back in the atmosphere, the booster can steer by pushing against the air.",
                ),
                (70400, ""),
                (
                    71900,
                    "The entry burn slows the falling booster. The landing burn comes later, just above the ship.",
                ),
                (77000, ""),
                (
                    82400,
                    "Watch the vacuum engine shut down. The capsule keeps moving even after the exhaust disappears.",
                ),
                (88600, ""),
                (
                    92400,
                    "The legs were tucked against the tank on ascent. Watch them unfold just before touchdown.",
                ),
                (99900, ""),
                (
                    103000,
                    "The landing target is a ship in the Atlantic. Its name is Of Course I Still Love You.",
                ),
                (107400, ""),
            ],
            _ => &[
                (
                    2500,
                    "Stage two has finished its job, but the two vehicles are still moving together.",
                ),
                (11000, ""),
                (
                    14700,
                    "Which part stays with the crew? Watch the seam immediately behind the dark solar panels.",
                ),
                (
                    22500,
                    "The gap opens behind the trunk. Dragon takes the trunk with it and leaves the upper stage behind.",
                ),
                (28900, ""),
                (
                    31800,
                    "Here’s the other end of the spacecraft. The white nosecone protects the docking port during ascent.",
                ),
                (
                    39500,
                    "Nothing gets tossed overboard. Look at the hinge as the cover swings clear of the port.",
                ),
                (48000, ""),
            ],
        };
        for (ms, copy) in notes {
            self.script.push_str(&format!("caption {ms} {copy}\n"));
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
                .push_str(&format!("timer {clock} 83600 109600 0 13\n"));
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
        if i == 0 {
            for (d, c) in [(91., STEEL), (90., INK), (87., HULL), (85., INK)] {
                self.dot(x, y, d, c);
                self.light(FillStyle::Cylinder);
            }
            for n in 0..8 {
                let a = (22.5 + n as f32 * 45.).to_radians();
                self.shape(
                    [x + 27. * a.cos() - 14., y + 27. * a.sin() - 0.7, 28., 1.4],
                    Form::Rectangle,
                    STEEL,
                    a.to_degrees(),
                );
            }
        }
        for n in (if i == 2 { 8 } else { 0 })..9 {
            let a = (n as f32 * 45.).to_radians();
            let r = if n == 8 { 0. } else { 31. };
            if i == 0 {
                let (u, v) = (x + r * a.sin(), y + r * a.cos());
                for (d, c) in [
                    (21., INK),
                    (20., SILVER),
                    (19.2, HULL),
                    (18.1, STEEL),
                    (17.3, INK),
                    (14., HULL),
                ] {
                    self.dot(u, v, d, c);
                    self.light(FillStyle::Cylinder);
                }
                for angle in 0..8 {
                    let t = (angle as f32 * 45.).to_radians();
                    self.dot(u + 9.75 * t.cos(), v + 9.75 * t.sin(), 0.55, ICE);
                }
            }
            let lamp = self.dot(
                x + r * a.sin(),
                y + r * a.cos(),
                if i == 0 { 9. } else { 13. },
                if i == 1 {
                    FIRE
                } else if i == 0 {
                    0xff102031
                } else {
                    STEEL
                },
            );
            if i == 0 {
                self.script
                    .push_str(&format!("color {lamp} 77600 {FIRE:X}\n"));
            }
            if i == 1 {
                self.script
                    .push_str(&format!("color {lamp} 32400 {STEEL:X}\n"));
                if n == 8 {
                    self.script.push_str(&format!(
                        "color {lamp} 49000 {FIRE:X}\ncolor {lamp} 85400 {STEEL:X}\n"
                    ));
                } else {
                    self.script.push_str(&format!("hide {lamp} 49000\n"));
                }
            }
        }
        let name = self.label(
            [841., 451., 148., 28.],
            if i == 2 { "M VAC" } else { "MERLIN 1D" },
            15.,
            ICE,
        );
        if i == 0 {
            self.script
                .push_str(&format!("hide {name} 47800\nshow {name} 64000\n"));
        } else if i == 1 {
            self.script.push_str(&format!("text {name} 49000 M VAC\n"));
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
        let mut expanded = 0;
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
                clip.transform(ms, frame.bounds, &mut pose)?;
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
                if i == 0 && ms == 88000 {
                    assert_eq!(
                        pose.iter()
                            .filter(|e| e.diagram.form == Form::Diamond && !e.hidden)
                            .count(),
                        24
                    );
                }
                for plume in pose.iter().filter(|e| {
                    !e.hidden
                        && (e.color == EXPANSION_LIP
                            || (e.color == PLUME && e.diagram.form == Form::Triangle))
                }) {
                    let turning = if plume.color == EXPANSION_LIP {
                        assert_eq!(plume.diagram.form, Form::Trapezoid);
                        let p = plume.diagram.form.polygon(plume.bounds);
                        assert!(p[1].x - p[0].x < p[2].x - p[3].x);
                        if (49000..85400).contains(&ms) {
                            expanded += 1;
                        }
                        0.
                    } else {
                        std::f32::consts::PI
                    };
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
                            && (plume.rotation - bell.rotation - turning).abs() < 0.001
                    });
                    assert!(found, "misaligned plume in scene {i} at {ms} ms");
                    counts[i] += 1;
                }
            }
        }
        assert_eq!(expanded, 364);
        assert!(counts.into_iter().all(|n| n > 100));
        Ok(())
    }
}
