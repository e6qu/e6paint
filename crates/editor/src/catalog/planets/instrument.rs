//! Inputs for the reusable, deterministic planetary instruments.
use super::{BODIES, Body};
use e6_scene::{Element, ElementKind, Form};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct World(pub(super) usize);

impl World {
    pub fn name(self) -> &'static str {
        self.body().name
    }

    pub(super) fn body(self) -> &'static Body {
        &BODIES[self.0]
    }
}

impl FromStr for World {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        BODIES
            .iter()
            .position(|b| b.name.eq_ignore_ascii_case(name))
            .map(Self)
            .ok_or_else(|| format!("Unknown world {name}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurveyView {
    Journey,
    Cover,
    Orbit,
    Transfer,
    Radar,
    Surface,
    Sunset,
    Ascent,
    Airship,
}

impl SurveyView {
    const VIEWS: [Self; 9] = [
        Self::Journey,
        Self::Cover,
        Self::Orbit,
        Self::Transfer,
        Self::Radar,
        Self::Surface,
        Self::Sunset,
        Self::Ascent,
        Self::Airship,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Journey => "journey",
            Self::Cover => "cover",
            Self::Orbit => "orbit",
            Self::Transfer => "transfer",
            Self::Radar => "radar",
            Self::Surface => "surface",
            Self::Sunset => "sunset",
            Self::Ascent => "ascent",
            Self::Airship => "airship",
        }
    }

    pub fn check(self, world: World) -> Result<(), String> {
        match self {
            Self::Transfer if world.0 == 0 => {
                Err("Choose a destination after Earth for a transfer".into())
            }
            Self::Airship if world.name() != "Venus" => {
                Err("Choose Venus for the airship model".into())
            }
            _ => Ok(()),
        }
    }
}

impl FromStr for SurveyView {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        Self::VIEWS
            .into_iter()
            .find(|view| view.name() == name)
            .ok_or_else(|| format!("Unknown survey view {name}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readout {
    Clock,
    Trip,
    Mass,
    Operations,
}

impl Readout {
    pub fn name(self) -> &'static str {
        match self {
            Self::Clock => "clock",
            Self::Trip => "trip",
            Self::Mass => "mass",
            Self::Operations => "operations",
        }
    }

    pub(super) fn index(self) -> usize {
        self as usize
    }
}

impl FromStr for Readout {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        match name {
            "clock" => Ok(Self::Clock),
            "trip" => Ok(Self::Trip),
            "mass" => Ok(Self::Mass),
            "operations" => Ok(Self::Operations),
            _ => Err(format!("Unknown flight readout {name}")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightSettings {
    pub payload_kg: f32,
    pub dry_fraction: f32,
    pub power_kw: f32,
    pub exhaust_kms: f32,
}

impl FlightSettings {
    pub const STOCK: Self = Self {
        payload_kg: 1000.,
        dry_fraction: 0.1,
        power_kw: 100.,
        exhaust_kms: super::EXHAUST as f32,
    };

    pub fn check(self, world: World) -> Result<(), String> {
        if !(1.0..=1_000_000.).contains(&self.payload_kg)
            || !(0.01..=0.25).contains(&self.dry_fraction)
            || !(1.0..=100_000.).contains(&self.power_kw)
            || !(1.0..=30.).contains(&self.exhaust_kms)
        {
            return Err("Use payload 1–1000000 kg, dry fraction 0.01–0.25, power 1–100000 kW and exhaust 1–30 km/s".into());
        }
        if super::flight::feasible(world.0, self) {
            Ok(())
        } else {
            Err("The selected dry fraction and exhaust cannot reach orbit along this route".into())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Instrument {
    Survey {
        world: World,
        view: SurveyView,
        settings: FlightSettings,
    },
    Flight {
        world: World,
        readout: Readout,
        settings: FlightSettings,
    },
}

impl Instrument {
    pub fn accepts_survey(element: &Element) -> bool {
        element.text.is_empty()
            && element.bounds.size().is_positive()
            && (element.is_compound()
                || element.kind == ElementKind::Ellipse
                || (element.kind == ElementKind::Rect
                    && matches!(element.diagram.form, Form::Rectangle | Form::Ellipse)))
    }

    pub(crate) fn read(self, ms: u32) -> Option<String> {
        let Self::Flight {
            world,
            readout,
            settings,
        } = self
        else {
            return None;
        };
        let mut readouts =
            super::flight::readouts_with_settings(world.0, f64::from(ms) / 1000., settings);
        Some(std::mem::take(&mut readouts[readout.index()]))
    }
}
