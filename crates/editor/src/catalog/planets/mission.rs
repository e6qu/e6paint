//! Patched two-body survey. Distances are km, times seconds, GM km³/s².
//! The circular reference orbits are comparison cases, not launch windows.
use std::f64::consts::PI;

pub const AU: f64 = 149_597_870.7;
const SUN: f64 = 132_712_440_041.;
pub const PARK: f64 = 200.;
pub const EXHAUST: f64 = 450. * 0.00980665;

#[derive(Clone, Copy)]
pub struct System {
    pub name: &'static str,
    pub mu: f64,
    pub au: f64,
}

const EARTH: System = System {
    name: "Earth",
    mu: 398600.436,
    au: 1.,
};
const JUPITER: System = System {
    name: "Jupiter",
    mu: 126686534.,
    au: 5.203,
};
const SATURN: System = System {
    name: "Saturn",
    mu: 37931207.,
    au: 9.537,
};
const URANUS: System = System {
    name: "Uranus",
    mu: 5793951.,
    au: 19.19,
};
const NEPTUNE: System = System {
    name: "Neptune",
    mu: 6835099.,
    au: 30.07,
};

pub struct Body {
    pub name: &'static str,
    pub r: f64,
    pub mu: f64,
    pub spin_days: f64,
    pub system: System,
    pub orbit: f64,
    pub tint: [u8; 3],
    pub feature: &'static str,
    pub water: &'static str,
    pub plan: &'static str,
}

impl Body {
    pub fn gravity(&self) -> f64 {
        1000. * self.mu / self.r.powi(2)
    }
    pub fn horizon(&self) -> f64 {
        (0.0017 * (2. * self.r + 0.0017)).sqrt()
    }
    fn circular(&self) -> f64 {
        (self.mu / (self.r + PARK)).sqrt()
    }
    fn patch(&self, excess: f64) -> f64 {
        // At a giant planet, meet the moon at a tangent to a hyperbola.
        // Assume compatible directions even at retrograde Triton.
        let local = if self.orbit > 0. {
            let v = (self.system.mu / self.orbit).sqrt();
            (excess * excess + 2. * v * v).sqrt() - v
        } else {
            excess
        };
        self.capture(local)
    }
    fn capture(&self, excess: f64) -> f64 {
        let v = self.circular();
        (excess * excess + 2. * v * v).sqrt() - v
    }
    pub fn surface(&self) -> f64 {
        let r = self.r + if self.name == "Venus" { 50. } else { 0. };
        let p = self.r + PARK;
        // Transfer ellipse from rest at the surface to a circular parking orbit.
        (self.mu * 2. * p / (r * (p + r))).sqrt()
            + self.circular() * (1. - (2. * r / (p + r)).sqrt())
    }
    pub fn rank(&self) -> usize {
        1 + BODIES.iter().filter(|b| b.r > self.r).count()
    }
}

pub struct Leg {
    pub focus: &'static str,
    pub start: f64,
    pub end: f64,
    pub days: f64,
    pub leave: f64,
    pub arrive: f64,
}

impl Leg {
    pub fn between(a: &Body, b: &Body) -> Self {
        let local = a.system.name == b.system.name;
        let (focus, mu, start, end) = if local {
            (
                a.system.name,
                a.system.mu,
                if a.orbit == 0. { a.r + PARK } else { a.orbit },
                b.orbit,
            )
        } else {
            ("Sun", SUN, a.system.au * AU, b.system.au * AU)
        };
        let axis = (start + end) * 0.5;
        let excess = |r: f64| ((mu * (2. / r - 1. / axis)).sqrt() - (mu / r).sqrt()).abs();
        let leave = if !local {
            a.patch(excess(start))
        } else if a.orbit == 0. {
            excess(start)
        } else {
            a.capture(excess(start))
        };
        let arrive = if local {
            b.capture(excess(end))
        } else {
            b.patch(excess(end))
        };
        Self {
            focus,
            start,
            end,
            days: PI * (axis.powi(3) / mu).sqrt() / 86400.,
            leave,
            arrive,
        }
    }
    /// Signed eccentricity places departure on +x even on inward transfers.
    pub fn position(&self, t: f64) -> (f64, f64) {
        let e = (self.end - self.start) / (self.end + self.start);
        let m = t * PI;
        let mut u = PI / 2.;
        for _ in 0..12 {
            u -= (u - e * u.sin() - m) / (1. - e * u.cos());
        }
        let a = (self.start + self.end) / 2.;
        (a * (u.cos() - e), a * (1. - e * e).sqrt() * u.sin())
    }
}

const fn primary(name: &'static str, au: f64, mu: f64) -> System {
    System { name, mu, au }
}
macro_rules! world {
    ($sys:expr,$name:literal,$r:expr,$gm:expr,$spin:expr,$orbit:expr,$color:expr,$feature:literal,$water:literal,$plan:literal) => {
        Body {
            system: $sys,
            name: $name,
            r: $r,
            mu: $gm,
            spin_days: $spin,
            orbit: $orbit,
            tint: $color,
            feature: $feature,
            water: $water,
            plan: $plan,
        }
    };
}

// Order is the mission path. Volume-equivalent sizes and GM sources are
// documented together with the observational limits in docs/planets.md.
pub static BODIES: [Body; 21] = [
    world!(
        EARTH,
        "Earth",
        6371.,
        EARTH.mu,
        0.99727,
        0.,
        [47, 147, 214],
        "Ocean basins hold most of our water. White cloud bands trace moving air.",
        "Water is abundant. Desalinate seawater before electrolysis.",
        "Test the oxygen plant here. A full climb through the atmosphere needs staging."
    ),
    world!(
        EARTH,
        "Moon",
        1737.4,
        4902.8,
        27.322,
        384400.,
        [180, 181, 191],
        "Dark plains are basalt. Polar crater floors can stay in permanent shadow.",
        "Cold traps contain water ice. Oxygen is also bound in lunar rock.",
        "Drill in shadow. Send ice to a sunlit ridge for melting and electrolysis."
    ),
    world!(
        primary("Venus", 0.7233, 324858.592),
        "Venus",
        6051.8,
        324858.592,
        -243.02,
        0.,
        [245, 189, 102],
        "At 467 °C and 93 Earth atmospheres, a surface launch demands too much of this ship.",
        "Air floats in dense carbon dioxide. Use 79% nitrogen and 21% oxygen by volume.",
        "Split carbon dioxide for fuel and oxidizer. Drop clear of the balloon before ignition."
    ),
    world!(
        primary("Mercury", 0.3871, 22031.87),
        "Mercury",
        2439.4,
        22031.87,
        58.646,
        0.,
        [193, 161, 134],
        "Three spins take two years here. The Caloris impact left a giant basin.",
        "Radar bright deposits in shaded polar craters include water ice.",
        "Scout polar shade. Keep the tanks cold while mirrors feed a solar furnace."
    ),
    world!(
        primary("Mars", 1.5237, 42828.38),
        "Mars",
        3389.5,
        42828.38,
        1.02596,
        0.,
        [226, 105, 64],
        "Thin ice clouds drift high above the rust-coloured surface. Dust can obscure the ground.",
        "Buried midlatitude ice supplies water. The air supplies carbon dioxide.",
        "Heat shallow ice, trap the vapour and split purified water for the return stage."
    ),
    world!(
        JUPITER,
        "Callisto",
        2410.3,
        7179.28,
        16.689,
        1882700.,
        [167, 138, 121],
        "Rings ripple out from Valhalla. Old impact scars crowd the dark crust.",
        "Water ice mixes with rock and dark material at the surface.",
        "Scout a cold depot outside the worst radiation. Test ice yield before mining."
    ),
    world!(
        JUPITER,
        "Ganymede",
        2631.2,
        9887.83,
        7.155,
        1070400.,
        [187, 170, 146],
        "Bright grooves cross darker ground. This moon has its own magnetic field.",
        "Water ice covers much of the crust. A deeper ocean may contain salts.",
        "Sample the shallow frost. Shield electronics and leave the ocean sealed."
    ),
    world!(
        JUPITER,
        "Europa",
        1560.8,
        3202.71,
        3.551,
        671100.,
        [225, 210, 168],
        "Rust coloured fractures cut the ice above a likely global saltwater ocean.",
        "Surface water ice is exposed to radiation. Dark deposits may contain salts.",
        "Keep the drill stowed. Use imported propellant to protect a possible habitat."
    ),
    world!(
        JUPITER,
        "Io",
        1821.49,
        5959.92,
        1.769,
        421800.,
        [249, 190, 67],
        "Tidal flexing powers volcanoes. Sulfur compounds stain the lava plains.",
        "Sulfur dioxide frost is widespread. There is no dependable water supply.",
        "Fly a short robotic sortie. Carry both propellants through the radiation belts."
    ),
    world!(
        SATURN,
        "Rhea",
        763.5,
        153.94,
        4.518,
        527100.,
        [186, 201, 218],
        "Bright cliffs interrupt an ancient landscape of overlapping craters.",
        "Water ice dominates the surface. Rock is a smaller fraction of the interior.",
        "Assay shallow ice first. Weak gravity makes anchoring the drill a design task."
    ),
    world!(
        SATURN,
        "Titan",
        2574.76,
        8978.14,
        15.945,
        1221900.,
        [242, 153, 49],
        "A thick haze hides dunes and polar seas. Methane rains on frozen ground.",
        "Water ice behaves like bedrock. Lakes hold methane and ethane.",
        "Collect methane separately. Oxygen production still needs energy and ice."
    ),
    world!(
        SATURN,
        "Iapetus",
        734.3,
        120.52,
        79.32,
        3560800.,
        [217, 201, 166],
        "One hemisphere is dark. A mountain ridge follows part of the equator.",
        "Bright terrain exposes water ice. Dark dust absorbs more sunlight.",
        "Land on bright ground away from the ridge. Measure dust before melting ice."
    ),
    world!(
        URANUS,
        "Titania",
        788.9,
        226.9,
        8.706,
        435900.,
        [169, 183, 181],
        "Long fault valleys split the crust. Expansion may have cracked the shell.",
        "Spectra show water ice and carbon dioxide. Local concentrations are unknown.",
        "Map a safe route across faults. Bring a reactor for processing far from the Sun."
    ),
    world!(
        URANUS,
        "Oberon",
        761.4,
        205.3,
        13.463,
        583500.,
        [160, 145, 145],
        "Dark material lies on crater floors. Bright rays mark younger impacts.",
        "Water ice is visible in spectra. The dark material remains poorly understood.",
        "Sample fresh ejecta and compare it with dark soil before sizing a refinery."
    ),
    world!(
        NEPTUNE,
        "Triton",
        1352.6,
        1428.5,
        -5.877,
        354800.,
        [204, 192, 188],
        "This moon orbits backwards. Voyager saw dark streaks and active plumes.",
        "Nitrogen frost covers water ice. Methane and carbon monoxide are present.",
        "Separate volatile frost from feedstock. A real approach must match the orbit."
    ),
    world!(
        primary("Pluto", 39.48, 869.6),
        "Pluto",
        1188.3,
        869.6,
        -6.387,
        0.,
        [230, 191, 154],
        "Nitrogen glaciers flow across Sputnik Planitia beside mountains of water ice.",
        "Water is hard rock here. Nitrogen and methane form softer surface ices.",
        "Choose stable ground at the basin edge. Heat water ice in a sealed chamber."
    ),
    world!(
        primary("Pluto", 39.48, 869.6),
        "Charon",
        606.,
        106.1,
        -6.387,
        19640.,
        [164, 159, 165],
        "Chasms divide the two hemispheres. A reddish cap marks the north pole.",
        "Water ice dominates the surface. Ammonia compounds appear near some craters.",
        "Test for contaminants before electrolysis. Pluto and Charon turn together."
    ),
    world!(
        primary("Haumea", 43.13, 267.4),
        "Haumea",
        798.,
        267.4,
        0.1631,
        0.,
        [195, 209, 222],
        "A spin under four hours stretches this world. A narrow ring surrounds it.",
        "Crystalline water ice is visible in spectra. The landing site is hypothetical.",
        "Stay clear of the ring. Survey local gravity before committing to a landing."
    ),
    world!(
        primary("Makemake", 45.79, 179.5),
        "Makemake",
        714.,
        179.5,
        0.937,
        0.,
        [214, 148, 106],
        "A faint moon helps us weigh this world. No spacecraft has mapped its ground.",
        "Methane ice is detected. Accessible water has yet to be established.",
        "Carry oxygen and return fuel. Test the chemistry before promising a depot."
    ),
    world!(
        primary("Gonggong", 67.5, 116.8),
        "Gonggong",
        615.,
        116.8,
        44.81 / 24.,
        0.,
        [183, 94, 77],
        "Its moon Xiangliu gives a mass estimate. Its diameter may overlap Charon's.",
        "Spectra indicate water ice on a red surface. The terrain is unresolved.",
        "Treat ice as a prospect. Check the spin period and survey the surface first."
    ),
    world!(
        primary("Eris", 67.86, 1108.),
        "Eris",
        1163.,
        1108.,
        15.786,
        0.,
        [221, 229, 240],
        "Eris turns in step with Dysnomia. Its bright frost reflects much of the light.",
        "Methane ice is observed. No surface water deposit is confirmed for mining.",
        "Use the last reserve for ascent. Leave a beacon in orbit to close the survey."
    ),
];

// The support rig remains aloft when the ascent stack departs.
// The balloon carries its rig separately and is discarded before ascent.
pub struct Aerostat {
    dry: f64,
    pub fuel: f64,
    pub oxygen: f64,
}
impl Aerostat {
    pub fn new(venus: &Body) -> Self {
        let stack = super::flight::Stack::ascent(venus);
        Self::from_stack(stack)
    }
    pub fn from_stack(stack: super::flight::Stack) -> Self {
        let propellant = stack.propellant;
        Self {
            dry: stack.wet - propellant,
            fuel: propellant * 28. / 44.,
            oxygen: propellant * 16. / 44.,
        }
    }
    pub fn lift(temp: f64) -> f64 {
        let outside = 0.965 * 0.04401 + 0.035 * 0.028014;
        let inside = 0.79 * 0.028014 + 0.21 * 0.031998;
        100000. * (outside - inside) / (8.314 * temp)
    }
    pub fn gas_mass(&self) -> f64 {
        let v = PI * self.diameter(1.).powi(3) / 6.;
        v * 100000. * (0.79 * 0.028014 + 0.21 * 0.031998) / (8.314 * 323.)
    }
    pub fn length(&self, fraction: f64) -> f64 {
        self.diameter(fraction) * 2.4_f64.powf(2. / 3.)
    }
    pub fn diameter(&self, fraction: f64) -> f64 {
        // Ideal gas at 1 bar, 323 K. Net lift in kg per m³, after subtracting air.
        let lift = Self::lift(323.);
        let mass = self.dry + 12000. + fraction * (self.fuel + self.oxygen);
        (6. * mass / (PI * lift)).cbrt()
    }
}
