//! Deterministic sortie budget. Times on the film are seconds, mission times
//! are days. Masses are kg and speeds are km/s.
use super::{BODIES, Body, FlightSettings, transfer};

const DAY: f64 = 86400.;

pub(super) fn fraction(t: f64, start: f64, end: f64) -> f64 {
    ((t - start) / (end - start)).clamp(0., 1.)
}

#[derive(Clone, Copy)]
pub(super) struct Stack {
    pub count: usize,
    pub propellant: f64,
    pub wet: f64,
    pub dv: f64,
    ratio: f64,
    dry: f64,
}

pub(super) struct Burn {
    pub stage: usize,
    pub mass: f64,
    pub progress: f64,
    pub firing: bool,
    pub remaining: f64,
}

impl Stack {
    pub fn ascent(b: &Body) -> Self {
        Self::with_settings(b, FlightSettings::STOCK)
    }
    pub(super) fn with_settings(b: &Body, settings: FlightSettings) -> Self {
        let (count, isp, loss) = match b.name {
            "Venus" => (3, 260., 1.2),
            "Earth" => (2, 410., 1.45),
            "Mars" => (1, 450., 0.5),
            "Titan" => (1, 450., 0.6),
            _ => (1, 450., 0.15),
        };
        Self::new(count, isp * 0.00980665, b.surface() + loss, settings)
    }
    fn new(count: usize, exhaust: f64, dv: f64, settings: FlightSettings) -> Self {
        // Solve (upper + stage) / (upper + dry stage) for each stage
        // working backwards from the payload, with equal delta-v shares.
        let r = (dv / (count as f64 * exhaust)).exp();
        let dry = f64::from(settings.dry_fraction);
        let payload = f64::from(settings.payload_kg);
        let ratio = 1. + (r - 1.) / (1. - dry * r);
        let wet = payload * ratio.powi(count as i32);
        Self {
            count,
            propellant: (wet - payload) * (1. - dry),
            wet,
            ratio,
            dv,
            dry,
        }
    }
    fn feasible(self) -> bool {
        self.ratio.is_finite() && self.ratio >= 1. && self.wet.is_finite()
    }
    pub fn burn(self, progress: f64) -> Burn {
        let phase = progress * self.count as f64;
        let index = (phase as usize).min(self.count - 1);
        let progress = phase - index as f64;
        let initial = self.wet / self.ratio.powi(index as i32);
        let prop = initial * (1. - 1. / self.ratio) * (1. - self.dry);
        let used = fraction(progress, 0.10, 0.94);
        Burn {
            stage: index + 1,
            mass: initial - prop * used,
            remaining: 1. - used,
            progress,
            firing: (0.10..0.94).contains(&progress),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Supply {
    Depot,
    Ice,
    Water,
    Atmosphere,
}

impl Supply {
    pub fn for_body(b: &Body) -> Self {
        match b.name {
            "Venus" => Self::Atmosphere,
            "Earth" => Self::Water,
            "Europa" | "Io" | "Makemake" | "Gonggong" | "Haumea" | "Eris" => Self::Depot,
            _ => Self::Ice,
        }
    }
    fn feed(self, prop: f64) -> f64 {
        match self {
            Self::Atmosphere => prop,
            Self::Water | Self::Ice => prop * 9. / 7.,
            Self::Depot => 0.,
        }
    }
    fn days(self, prop: f64, power_kw: f64) -> f64 {
        let kwh_per_kg = match self {
            Self::Ice => 10.,
            Self::Water => 8.,
            Self::Atmosphere => 6.,
            Self::Depot => return prop / 1000. / 24.,
        };
        self.feed(prop) * kwh_per_kg / (power_kw * 24.)
    }
    fn label(self) -> &'static str {
        match self {
            Self::Ice => "Ice",
            Self::Water => "Water",
            Self::Atmosphere => "CO2",
            Self::Depot => "Depot",
        }
    }
}

pub(super) struct Flight {
    pub stack: Stack,
    pub supply: Supply,
    pub fill: f64,
    pub launch: f64,
    ascending: bool,
    pub elapsed: f64,
    trip: f64,
    coast: f64,
    settings: FlightSettings,
}

fn coast(i: usize) -> f64 {
    if i == 0 { 0. } else { transfer(i).days }
}
fn stop(b: &Body, settings: FlightSettings) -> f64 {
    let time = Supply::for_body(b).days(
        Stack::with_settings(b, settings).propellant,
        f64::from(settings.power_kw),
    );
    1. + time + if b.name == "Venus" { 4. } else { 0. }
}

impl Flight {
    pub fn at(i: usize, t: f64) -> Self {
        Self::with_settings(i, t, FlightSettings::STOCK)
    }
    pub fn with_settings(i: usize, t: f64, settings: FlightSettings) -> Self {
        let b = &BODIES[i];
        let stack = Stack::with_settings(b, settings);
        let supply = Supply::for_body(b);
        let prior: f64 = BODIES[..i]
            .iter()
            .enumerate()
            .map(|(j, b)| coast(j) + stop(b, settings))
            .sum();
        let coast = coast(i);
        let trip = coast * fraction(t, 0., 9.);
        let venus = b.name == "Venus";
        let ignition = if venus { 99. } else { 52. };
        let (fill, drift, approach) = if venus {
            (
                fraction(t, 73., 91.),
                4. * fraction(t, 63., 73.),
                fraction(t, 9., 63.),
            )
        } else {
            (
                fraction(t, 39., 46.),
                0.,
                fraction(t, 9., 31.) * (1. - 8. / (DAY - 600.))
                    + fraction(t, 31., 39.) * 8. / (DAY - 600.),
            )
        };
        // One day of local operations, including a ten-minute ascent.
        let launch = fraction(t, ignition, if venus { 110. } else { 62. });
        let elapsed = prior
            + trip
            + drift
            + approach * (1. - 600. / DAY)
            + fill * supply.days(stack.propellant, f64::from(settings.power_kw))
            + launch * 600. / DAY;
        Self {
            stack,
            supply,
            fill,
            launch,
            ascending: t >= ignition,
            elapsed,
            trip,
            coast,
            settings,
        }
    }
    fn process(&self) -> String {
        let prop = self.stack.propellant * self.fill;
        let source = if self.supply == Supply::Depot {
            "Depot transfer".into()
        } else {
            format!("{} {:.0} kg", self.supply.label(), self.supply.feed(prop))
        };
        format!(
            "{source}  /  {:.0}%\nTanks {:.0} / {:.0} kg",
            self.fill * 100.,
            prop,
            self.stack.propellant
        )
    }
    fn vehicle(&self, i: usize, t: f64) -> (String, f64, &'static str) {
        if i > 0 && t < 9. {
            return ("Tug".into(), capture_stack(i, self.settings).wet, "H2 + O2");
        }
        let venus = self.supply == Supply::Atmosphere;
        if !venus && t < 39. {
            // Terminal brake on a separate scout. Include gravity during
            // the eight-second burn and a one tonne payload at touchdown.
            let dv = (BODIES[i].gravity() + 0.5) * (39. - t).min(8.) / 1000.;
            return (
                "Scout".into(),
                f64::from(self.settings.payload_kg)
                    * (dv / f64::from(self.settings.exhaust_kms)).exp(),
                "H2 + O2",
            );
        }
        let fuel = if venus { "CO + O2" } else { "H2 + O2" };
        if !self.ascending {
            (
                "Stack".into(),
                self.stack.wet - self.stack.propellant * (1. - self.fill),
                fuel,
            )
        } else {
            let burn = self.stack.burn(self.launch);
            (
                format!("S{}/{}", burn.stage, self.stack.count),
                burn.mass,
                fuel,
            )
        }
    }
}

pub(super) fn feasible(i: usize, settings: FlightSettings) -> bool {
    BODIES[..=i]
        .iter()
        .all(|body| Stack::with_settings(body, settings).feasible())
        && (i == 0 || capture_stack(i, settings).feasible())
}

fn capture_stack(i: usize, settings: FlightSettings) -> Stack {
    let dv = transfer(i).arrive;
    Stack::new(
        (dv / 4.).ceil() as usize,
        f64::from(settings.exhaust_kms),
        dv,
        settings,
    )
}

pub(super) fn readouts(i: usize, t: f64) -> [String; 4] {
    readouts_with_settings(i, t, FlightSettings::STOCK)
}

pub(super) fn readouts_with_settings(i: usize, t: f64, settings: FlightSettings) -> [String; 4] {
    let f = Flight::with_settings(i, t, settings);
    let seconds = (f.elapsed * DAY).floor() as u64;
    let (active, mass, fuel) = f.vehicle(i, t);
    let trip = if i == 0 {
        "Earth checkout".to_string()
    } else if f.coast > 730. {
        format!("{:.2} / {:.2} yr", f.trip / 365.25, f.coast / 365.25)
    } else {
        format!("{:.2} / {:.2} d", f.trip, f.coast)
    };
    let operation = if f.supply != Supply::Atmosphere && (31.0..39.).contains(&t) {
        let dt = 39. - t;
        format!(
            "Height {:.2} m  /  {:.1} m/s down\nThrust {:.2} N/kg",
            0.25 * dt * dt,
            dt * 0.5,
            BODIES[i].gravity() + 0.5
        )
    } else if f.ascending {
        let burn = f.stack.burn(f.launch);
        let status = if f.launch == 1. {
            "Orbit"
        } else if burn.firing {
            "Burn"
        } else if burn.progress >= 0.94 {
            "Cutoff"
        } else if burn.stage > 1 {
            "Separate"
        } else {
            "Ignition"
        };
        format!(
            "Stage {} of {}  /  {status}\nFuel {:.0}% / Plan {:.2} km/s",
            burn.stage,
            f.stack.count,
            burn.remaining * 100.,
            f.stack.dv
        )
    } else {
        f.process()
    };
    [
        format!(
            "{}d {:02}:{:02}:{:02}",
            seconds / 86400,
            seconds / 3600 % 24,
            seconds / 60 % 60,
            seconds % 60
        ),
        trip,
        format!("{active}  {mass:.0} kg  {fuel}"),
        operation,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAYLOAD: f64 = FlightSettings::STOCK.payload_kg as f64;

    #[test]
    fn mass_balances_across_each_burn_and_separation() {
        for b in &BODIES {
            let stack = Stack::ascent(b);
            let mut used = 0.;
            for j in 0..stack.count {
                let burn = |f: f64| stack.burn((j as f64 + f) / stack.count as f64);
                let start = burn(0.);
                let end = burn(0.99);
                assert_eq!(start.stage, j + 1);
                assert!(!start.firing && burn(0.5).firing && !end.firing);
                assert_eq!(start.remaining, 1.);
                assert_eq!(end.remaining, 0.);
                let mid = burn(0.5);
                assert!(
                    (mid.mass - end.mass - (start.mass - end.mass) * mid.remaining).abs() < 1e-7
                );
                assert!(start.mass > end.mass && end.mass > PAYLOAD);
                let consumed = start.mass - end.mass;
                used += consumed;
                let next = if j + 1 == stack.count {
                    PAYLOAD
                } else {
                    burn(1.).mass
                };
                assert!((end.mass - next - consumed * stack.dry / (1. - stack.dry)).abs() < 1e-7);
            }
            assert!((used - stack.propellant).abs() < 1e-7);
        }
    }

    #[test]
    fn clocks_and_tanks_follow_the_playhead_across_every_handoff() {
        let mut previous = 0.;
        for (i, b) in BODIES.iter().enumerate() {
            let end = if b.name == "Venus" { 110 } else { 64 };
            assert!((Flight::at(i, 0.).elapsed - previous).abs() < 1e-7);
            for t in 0..=end {
                let f = Flight::at(i, t as f64);
                assert!(f.elapsed >= previous - 1e-7 && f.trip <= f.coast);
                assert!(f.vehicle(i, t as f64).1 >= PAYLOAD);
                previous = f.elapsed;
            }
            let (start, finish) = if end == 110 { (73., 91.) } else { (39., 46.) };
            let empty = Flight::at(i, start);
            let full = Flight::at(i, finish);
            assert!(
                (full.elapsed
                    - empty.elapsed
                    - full.supply.days(
                        full.stack.propellant,
                        f64::from(FlightSettings::STOCK.power_kw)
                    ))
                .abs()
                    < 1e-7
            );
            assert!(
                (full.vehicle(i, finish).1 - empty.vehicle(i, start).1 - full.stack.propellant)
                    .abs()
                    < 1e-7
            );
        }
    }

    #[test]
    fn production_separates_local_feedstock_from_imported_fuel() {
        assert_eq!(Supply::Ice.feed(700.), 900.);
        assert_eq!(Supply::Depot.feed(700.), 0.);
        assert_eq!(Supply::Atmosphere.days(400., 100.), 1.);
        assert!(readouts(7, 42.)[3].starts_with("Depot"));
        assert!(readouts(2, 88.)[2].ends_with("CO + O2"));
        assert!(readouts(1, 42.)[2].ends_with("H2 + O2"));
        assert!(readouts(2, 103.)[2].starts_with("S2/3"));
    }
}
