//! Planets: Extended Edition. Timelines own cuts, text, navigation and camera
//! motion. The instrument on each slide is sampled from the same clock.
mod flight;
mod instrument;
mod mission;
mod optics;
mod photos;
use super::*;
pub use instrument::{FlightSettings, Instrument, Readout, SurveyView, World};
use mission::{Aerostat, BODIES, Body, EXHAUST, Leg};
pub use optics::Survey;

const NIGHT: u32 = 0xff070f20;
const MILK: u32 = 0xfff9f6ec;
const AMBER: u32 = 0xffffba73;
const SEA: u32 = 0xff80e3da;
const SKY: u32 = 0xffaec7dc;
const TITLE: &str = "Planets: Extended Edition";

fn transfer(i: usize) -> Leg {
    Leg::between(&BODIES[i - 1], &BODIES[i])
}
fn days(d: f64) -> String {
    if d > 730. {
        format!("{:.1} years", d / 365.25)
    } else {
        format!("{d:.1} days")
    }
}
fn shade(b: &Body) -> u32 {
    let [r, g, b] = b.tint;
    u32::from_be_bytes([255, r, g, b])
}

struct Slide<'a> {
    layout: &'a mut Layout,
    b: Aabb,
    index: usize,
    script: String,
}
impl Slide<'_> {
    fn text(&mut self, area: [f32; 4], text: &str, size: f32, color: u32) -> usize {
        self.layout.caption(self.b, area, text, size, color);
        self.layout.elements.len()
    }
    fn mission_settings(&mut self) {
        let settings = FlightSettings::STOCK;
        self.script.push_str(&format!(
            "let payload {}\nlet dry {}\nlet power {}\nlet exhaust {}\n",
            settings.payload_kg, settings.dry_fraction, settings.power_kw, settings.exhaust_kms
        ));
    }
    fn plate(&mut self, name: &str, body: &Body) {
        let (y, diameter) = if name == "cover" {
            (281., 540.)
        } else {
            (244., 456.)
        };
        self.layout.disc(self.b, (719., y), diameter, shade(body));
        if let Some(e) = self.layout.elements.last_mut() {
            e.diagram.fill_style = e6_scene::FillStyle::Shade;
            let (view, end) = match name {
                "cover" => ("cover", 16000),
                "Venus" => ("journey", 110000),
                _ => ("journey", 64000),
            };
            self.script.push_str(&format!(
                "survey id={} world={} view={view} start=0 end={end} from=0 to={end} payload=payload dry=dry power=power exhaust=exhaust\n",
                e.id.raw(),
                body.name,
            ));
        }
    }
    fn flight(&mut self, id: usize, body: &Body, field: Readout, start: u32, end: u32) {
        self.script.push_str(&format!(
            "flight id={id} world={} field={} start={start} end={end} from={start} to={end} payload=payload dry=dry power=power exhaust=exhaust\n",
            body.name, field.name(),
        ));
    }
    fn notes(&mut self, lines: &[(u32, &str, &str)]) {
        for (t, cue, note) in lines {
            self.script
                .push_str(&format!("cue {t} {cue}\ncaption {t} {note}\n"));
        }
    }
    fn route(&mut self, links: &mut Vec<(usize, usize)>) {
        self.text([32., 14., 920., 62.], "The delta-v map", 45., MILK);
        self.text(
            [34., 72., 949., 35.],
            "km/s     First = incoming transfer     Second = ascent to 200 km",
            21.,
            SEA,
        );
        let point = |i: usize| {
            let row = i / 7;
            let col = if row.is_multiple_of(2) {
                i % 7
            } else {
                6 - i % 7
            };
            (80. + col as f32 * 140., 148. + row as f32 * 133.)
        };
        for i in 1..BODIES.len() {
            let (x, y) = point(i - 1);
            let (u, v) = point(i);
            self.layout.add(
                Kind::Rect,
                rect(
                    self.b.min.x + x.min(u),
                    self.b.min.y + y.min(v),
                    (x - u).abs().max(2.),
                    (y - v).abs().max(2.),
                ),
                0xff3d536e,
            );
        }
        for (i, body) in BODIES.iter().enumerate() {
            let (x, y) = point(i);
            self.layout.disc(
                self.b,
                (x, y),
                64. * (body.r / BODIES[0].r) as f32,
                shade(body),
            );
            if let Some(e) = self.layout.elements.last_mut() {
                e.diagram.fill_style = e6_scene::FillStyle::Shade;
            }
            links.push((self.layout.elements.len(), i + 2));
            self.layout.button(
                self.b,
                [x - 67., y + 33., 134., 37.],
                &format!("{:02} {}", i + 1, body.name),
                if i == 2 { AMBER } else { 0xff183853 },
                if i == 2 { NIGHT } else { MILK },
            );
            if let Some(e) = self.layout.elements.last_mut() {
                e.font_size = 16.;
            }
            let incoming = if i == 0 {
                0.
            } else {
                let l = transfer(i);
                l.leave + l.arrive
            };
            self.text(
                [x - 62., y + 70., 136., 27.],
                &format!("{incoming:5.2}  {:.2}", body.surface()),
                16.,
                SEA,
            );
        }
        self.notes(&[
            (0,"Route","Follow the line from Earth. Select a world to jump there. The discs share one diameter scale."),
            (8000,"Read the map","Delta-v measures the change in velocity a vehicle must supply. The first number adds departure and capture."),
            (16000,"Gravity wells","The second number is an ideal climb to a 200 km orbit. We budget the same for descent, ignoring air drag."),
            (24000,"Use local resources","Limit ice extraction to seven days. Send any missing ascent propellant ahead of the scout."),
            (33000,"Exceptions","Venus gets a balloon instead of a landing. Gonggong and Charon are close enough in size that their order could change."),
            (40500,"Departure","Start with a test landing on Earth.")
        ]);
        self.script
            .push_str("camera\nat 0 1 0 0 0\nat 41000 1 0 0 0\nat 44000 15 -12 -0.42 -0.237\n");
    }
    fn visit(&mut self, i: usize) {
        let body = &BODIES[i];
        let venus = body.name == "Venus";
        self.mission_settings();
        self.plate(body.name, body);
        self.text(
            [32., 25., 408., 32.],
            &format!("STOP {:02}   /   SIZE {:02} OF 21", i + 1, body.rank()),
            19.,
            SEA,
        );
        self.text([28., 57., 416., 90.], body.name, 63., MILK);
        self.text(
            [33., 153., 410., 38.],
            &format!(
                "{:.0} km  /  {:.1}% Earth",
                body.r * 2.,
                100. * body.r / BODIES[0].r
            ),
            21.,
            SKY,
        );
        self.text(
            [33., 189., 410., 38.],
            &format!(
                "g {:.2} m/s²  /  UP {:.2} km/s",
                body.gravity(),
                body.surface()
            ),
            18.,
            SKY,
        );
        let stage = self.text([33., 257., 410., 44.], "TRANSFER", 21., AMBER);
        let line = self.text([32., 306., 412., 92.], body.feature, 23., MILK);
        let data = self.text([33., 419., 410., 60.], "", 19., SEA);
        let windows = if venus {
            [(73000, 90999), (99000, 110000)]
        } else {
            [(31000, 45999), (52000, 61999)]
        };
        for (start, end) in windows {
            self.flight(data, body, Readout::Operations, start, end);
        }
        for (index, (x, w, label)) in [
            (208., 210., "MISSION ELAPSED"),
            (420., 263., "TRIP / TOTAL"),
            (686., 310., "MASS / PROPELLANT"),
        ]
        .into_iter()
        .enumerate()
        {
            self.text([x, 478., w, 30.], label, 15., SEA);
            let id = self.text([x, 508., w, 36.], "", 17., MILK);
            self.flight(
                id,
                body,
                [Readout::Clock, Readout::Trip, Readout::Mass][index],
                0,
                if venus { 110000 } else { 64000 },
            );
        }
        let mut panel = |t: u32, title: &str, copy: &str, readout: &str| {
            self.script.push_str(&format!(
                "text {stage} {t} {title}\ntext {line} {t} {copy}\ntext {data} {t} {readout}\n"
            ));
        };
        let departure = if i == 0 {
            panel(
                0,
                "PARKING ORBIT",
                "Check the ship above Earth before relying on a distant fuel depot.",
                "Altitude 200 km",
            );
            "Follow the scout down, then watch a separate return vehicle fill. H2 means hydrogen, O2 means oxygen and CO means carbon monoxide.".to_string()
        } else {
            let l = transfer(i);
            let from = BODIES[i - 1].name;
            panel(
                0,
                &format!(
                    "FROM {}  /  {}",
                    from.to_uppercase(),
                    l.focus.to_uppercase()
                ),
                &format!(
                    "Depart at {:.2} km/s. Capture costs another {:.2} km/s.",
                    l.leave, l.arrive
                ),
                &format!("Coast {}  /  {:.2} km/s", days(l.days), l.leave + l.arrive),
            );
            format!(
                "From {from} to {}. {}",
                body.name,
                match body.name {
                    "Moon" =>
                        "Follow the dashed path. Meet the orange target at the diamond. The solid trail shows where you have flown.",
                    "Venus" =>
                        "Going inward means shedding heliocentric speed. On arrival, the atmosphere becomes our landing site.",
                    "Mercury" =>
                        "The Sun pulls us faster as we fall. Slowing to match Mercury is the expensive part.",
                    "Mars" =>
                        "The largest transfer in the ledger starts deep in the Sun’s gravity well. A tanker must meet us first.",
                    "Callisto" =>
                        "Aim for Jupiter’s outer Galilean moon. From there we work inward, one smaller orbit at a time.",
                    "Ganymede" =>
                        "The Sun drops out of this calculation. Jupiter sets both orbital speeds now.",
                    "Europa" =>
                        "Our circular transfer assumes that we can wait for the moons to line up.",
                    "Io" =>
                        "Moving closer to Jupiter shortens the orbital period. Watch the orange target run ahead.",
                    "Rhea" =>
                        "Escape Jupiter before entering Saturn’s system. The model combines both manoeuvres.",
                    "Titan" =>
                        "Our trajectory climbs away from Saturn. It meets Titan at the slow end of the ellipse.",
                    "Iapetus" =>
                        "The outward hop is short on a solar scale, but the ship must still escape Titan’s gravity.",
                    "Titania" =>
                        "The next destination lies nearly twice as far from the Sun as Saturn.",
                    "Oberon" =>
                        "The two orbits are neighbours. Compare this burn with the much longer flight that brought us here.",
                    "Triton" =>
                        "The simple transfer assumes a favourable arrival. A backwards orbit makes that geometry especially demanding.",
                    "Pluto" =>
                        "Pluto follows an eccentric path. This circle at its mean orbital scale is a comparison case.",
                    "Charon" =>
                        "Pluto and Charon both move around their common centre of mass. Here we approximate Pluto as fixed.",
                    "Haumea" =>
                        "Reaching the ring plane requires navigation beyond this flat transfer model.",
                    "Makemake" =>
                        "At this distance even a modest step between orbits takes generations on a half ellipse.",
                    "Gonggong" =>
                        "A wider solar orbit means a much slower coast. Shield the systems that must wake up after centuries.",
                    "Eris" =>
                        "The circles nearly coincide. Their true orbital planes differ, so the small burn here is misleading.",
                    _ => "Follow the white ship along the transfer ellipse.",
                }
            )
        };
        if let Some(photo) = photos::observation(body.name) {
            panel(
                9000,
                &format!("ARCHIVE  /  {}", photo.instrument),
                photo.detail,
                photo.reference,
            );
        }
        panel(
            14500,
            &format!("ROTATION  /  {:.2} AU", body.system.au),
            body.feature,
            &format!(
                "Spin {:.2} h{}",
                body.spin_days.abs() * 24.,
                if body.spin_days < 0. {
                    " retrograde"
                } else {
                    ""
                }
            ),
        );
        let model = match body.name {
            "Haumea" | "Makemake" | "Gonggong" | "Eris" => {
                "Illustrated surface. No resolved global map."
            }
            "Charon" | "Pluto" | "Titania" | "Oberon" | "Triton" | "Io" | "Callisto" => {
                "Partial map with reconstructed gaps."
            }
            "Venus" | "Titan" => "Modelled cloud deck.",
            "Earth" => "Mapped coastlines with simulated weather.",
            _ => "Projected spacecraft map.",
        };
        self.script.push_str(&format!(
            "cue 0 Transfer\ncaption 0 {departure}\ncue 9000 Observation\ncaption 9000 Archive observation. The next view models the rotation and relief.\ncue 14500 Globe\ncaption 14500 {model} {}\n",
            body.feature
        ));
        let turn = if i.is_multiple_of(2) { 9. } else { -12. };
        self.script.push_str(&format!("camera\nat 0 1 0 0 0\nat 17000 1 0 0 0\nat 21500 1.58 {turn} 0.219 0\nat 25000 1 0 0 0\n"));
        if venus {
            self.venus(stage, line, data);
            return;
        }
        let horizon = format!("Eye 1.7 m / horizon {:.2} km", body.horizon());
        let boost = format!("Thrust per kg  {:.2} N", body.gravity() + 0.5);
        let mut set = |t: u32, name: &str, s: &str, d: &str| {
            self.script.push_str(&format!(
                "text {stage} {t} {name}\ntext {line} {t} {s}\ntext {data} {t} {d}\n"
            ));
        };
        set(
            24000,
            "RADAR  /  MODEL",
            body.water,
            "600 m wide  /  rings 50 m",
        );
        set(
            31000,
            "FINAL DESCENT",
            "Brake from 4 m/s to rest over the last 16 metres.",
            &boost,
        );
        let sortie = flight::Flight::at(i, 39.);
        let ground = match sortie.supply {
            flight::Supply::Depot => "DEPOT TRANSFER",
            flight::Supply::Water => "WATER PLANT",
            flight::Supply::Ice if sortie.needs_cargo() => "ICE  /  RESUPPLY",
            flight::Supply::Ice => "ICE PLANT",
            flight::Supply::Atmosphere => "CO2 PLANT",
        };
        set(39000, ground, body.plan, &horizon);
        let dusk = match body.name {
            "Earth" => "A long path through the air scatters blue light away, leaving a warm rim.",
            "Mars" => {
                "The dust gives the sky its rust colour but scatters blue light near the Sun."
            }
            "Titan" => {
                "Thick organic haze diffuses the sunlight. Watch the sky dim through the mist."
            }
            "Pluto" | "Triton" => "A thin haze catches the last light above the frozen landscape.",
            "Mercury" => "The Sun spans more than twice its apparent diameter at Earth.",
            _ => {
                "With little gas to scatter light the sky stays dark as the Sun slips behind the ridge."
            }
        };
        let arc = 2.
            * (695700. / (mission::AU * body.system.au))
                .asin()
                .to_degrees()
            * 3600.;
        set(
            46000,
            "SUNSET  /  MODEL",
            dusk,
            &format!("Sun {:.1} arcsec  /  mean orbit", arc),
        );
        if body.name == "Mars"
            && let Some(photo) = photos::observation("Gale")
        {
            set(
                49000,
                "CURIOSITY  /  ARCHIVE",
                photo.detail,
                photo.reference,
            );
        }
        let climb = match body.name {
            "Earth" => {
                "Watch the bottom fuel bar drain. The empty booster detaches before the upper engine lights."
            }
            _ => "Watch the horizon rise on the attitude sphere as the rocket tips toward orbit.",
        };
        let hull = sortie.stack.shape(false);
        let launch = format!(
            "{} stage{}  /  {:.1} m tall",
            sortie.stack.count,
            if sortie.stack.count == 1 { "" } else { "s" },
            hull.length()
        );
        set(52000, &launch, climb, "Launch");
        set(
            62000,
            "PARKING ORBIT",
            "The spent upper stage and its one tonne payload reach orbit together.",
            &horizon,
        );
        let approach = format!(
            "Shrink the field of view from {:.0} km to 600 m. The final terrain is synthetic.",
            body.r * 2.
        );
        let descent = format!(
            "In {:.1}% of Earth gravity, the six metre lander brakes over 16 m. Long ticks mark four metres, short ticks one.",
            100. * body.gravity() / BODIES[0].gravity()
        );
        let next = if i + 1 < BODIES.len() {
            let leg = transfer(i + 1);
            format!(
                "After ascent, reserve another {:.2} km/s in orbit for departure towards {}.",
                leg.leave,
                BODIES[i + 1].name
            )
        } else {
            "Return to orbit above Eris. The last burn closes the ledger, with no return to Earth included.".to_owned()
        };
        self.notes(&[
            (18000, "Approach", &approach),
            (24000, "Radar", body.water),
            (31000, "Descent", &descent),
            (39000, "Resources", &sortie.briefing()),
            (46000, "Sunset", dusk),
        ]);
        if body.name == "Mars" {
            self.notes(&[(
                49000,
                "Gale crater",
                "Curiosity photographed this sunset from the floor of Gale crater.",
            )]);
        }
        self.notes(&[(52000, "Ascent", climb), (62000, "Pull back", &next)]);
        self.script.push_str(&format!(
            "at 61700 1 0 0 0\nat 62900 1.5 {} 0.2 0\nat 64000 1 0 0 0\n",
            -turn
        ));
    }
    fn venus(&mut self, stage: usize, line: usize, data: usize) {
        let air = Aerostat::new(&BODIES[2]);
        let wind = std::f64::consts::TAU * 6101800. * 52_f64.to_radians().cos() / (4. * 86400.);
        let fuel = format!(
            "{:.1} t CO  +  {:.1} t oxygen",
            air.fuel / 1000.,
            air.oxygen / 1000.
        );
        let width = format!("Length {:.0} to {:.0} m", air.length(0.), air.length(1.));
        let heat = format!("Net lift {:.2} kg/m³ at 323 K", Aerostat::lift(323.));
        let gas = format!("At 343 K  /  {:.2} kg/m³", Aerostat::lift(343.));
        let rocket = flight::Stack::ascent(&BODIES[2]).shape(true);
        let load = format!(
            "The {:.1} m rocket has three stages for a one tonne payload. The envelope holds {:.1} tonnes of air.",
            rocket.length(),
            air.gas_mass() / 1000.
        );
        let drift = format!("52° N  /  {wind:.1} m/s west");
        let scenes = [
            (
                18000,
                "Polar pass",
                "SOUTH POLE",
                "Two rotating eyes form and change shape in the clouds.",
                "Infrared model",
                "Venus Express saw a changing double vortex in the south. The paired eyes are one of several possible shapes.",
            ),
            (
                27000,
                "Mountains",
                "MAXWELL MONTES",
                "High ridges return a strong radar echo. What coats the summits?",
                "Magellan  /  NASA PIA00149",
                "One idea is metallic snow, possibly lead sulfide or bismuth sulfide. Bright radar echoes alone cannot identify it.",
            ),
            (
                36000,
                "Entry",
                "NO TOUCHDOWN",
                "Heat and pressure make a surface launch too difficult for this ship.",
                "Surface 467 °C  /  93 atm",
                "After braking in the atmosphere the ship opens an air balloon. The flight stays about 50 km above the ground.",
            ),
            (
                45000,
                "Float",
                "AIR IN CARBON DIOXIDE",
                BODIES[2].water,
                heat.as_str(),
                "At one bar the air inside weighs less than the surrounding gas. Feed more air into the cells as fuel mass increases.",
            ),
            (
                54000,
                "Protection",
                "ACID CLOUDS",
                "Shield the cells with fluoropolymer film. Filter acid mist out of the intake.",
                gas.as_str(),
                "Sulfuric acid droplets attack exposed parts. Heat reduces lift at fixed pressure. Use a sealed cooling loop and test the FEP coating.",
            ),
            (
                63000,
                "Four days",
                "WESTWARD DRIFT",
                "The airship circles once in four days. The solid planet turns just six degrees.",
                drift.as_str(),
                "Four days is a route assumption here. That period is observed near the cloud tops, much higher than our 50 km station.",
            ),
            (
                73000,
                "Electrolysis",
                "REFUEL IN FLIGHT",
                "A 100 kW plant splits carbon dioxide. Store carbon monoxide and oxygen apart.",
                "2 CO2  ->  2 CO  +  O2",
                "Remove acid first. Electrical power drives the split. Compress or chill the products and reject waste heat.",
            ),
            (
                81000,
                "Lift budget",
                "EXPAND THE ENVELOPE",
                fuel.as_str(),
                width.as_str(),
                load.as_str(),
            ),
            (
                91000,
                "Sunset",
                "SUNSET  /  MODEL",
                "Sulfuric acid droplets scatter the last daylight into a diffuse glow.",
                "Cloud deck  /  50 km",
                "At this depth the sky dims through cloud. A sharp solar disc would be unlikely.",
            ),
            (
                97000,
                "Release",
                "DROP CLEAR",
                "Separate from the rig before ignition. The balloon never goes to orbit.",
                "CO + O2  /  260 s",
                "The launch cradle releases the stack. The airship turns away before ignition.",
            ),
            (
                99000,
                "Ascent",
                "THREE STAGES",
                "Each stage cuts off and separates before the next engine lights. The last stage stays with the payload.",
                "CO + O2",
                "The budget adds 1.2 km/s to the ideal climb for losses. This is a conceptual staging study.",
            ),
        ];
        for (t, cue, title, copy, datum, note) in scenes {
            self.script.push_str(&format!("cue {t} {cue}\ncaption {t} {note}\ntext {stage} {t} {title}\ntext {line} {t} {copy}\ntext {data} {t} {datum}\n"));
        }
        self.script
            .push_str("at 97000 1 0 0 0\nat 110000 1 0 0 0\n");
    }
    fn finish(&mut self) {
        let mut coast = 0.;
        let mut transfers = 0.;
        for i in 1..BODIES.len() {
            let l = transfer(i);
            coast += l.days;
            transfers += l.leave + l.arrive;
        }
        let local = 2. * BODIES.iter().map(Body::surface).sum::<f64>();
        self.text(
            [40., 40., 928., 92.],
            "A relay across generations",
            58.,
            MILK,
        );
        for (i, (value, label)) in [
            (days(coast), "coasting"),
            (format!("{transfers:.1} km/s"), "transfers"),
            (format!("{local:.1} km/s"), "round trips"),
        ]
        .iter()
        .enumerate()
        {
            let y = 151. + i as f32 * 78.;
            self.text([44., y, 350., 70.], value, 45., SEA);
            self.text([328., y, 232., 70.], label, 27., MILK);
        }
        self.text([575., 123., 400., 42.], "ZOOM BACK TO EARTH", 19., SEA);
        self.text(
            [45., 408., 910., 50.],
            &format!(
                "Mission elapsed  /  {} including stops",
                days(flight::Flight::at(BODIES.len() - 1, 64.).elapsed)
            ),
            25.,
            AMBER,
        );
        self.notes(&[
            (0,"Flight log","One trail of data connects twenty landings and a balloon flight. No single crew could ride the whole route."),
            (8000,"Reality check","Real orbits are tilted and eccentric. Gonggong and Eris look close on this map because it ignores those differences."),
            (16000,"Stage ahead","Send power plants, tanks and spare stages ahead. Verify each depot remotely before dispatching the next vehicle."),
            (24000,"What is missing","No local feedstock guarantees usable propellant. Radiation, protection of ocean worlds and refrigeration can veto a stop."),
            (32000,"Sources","The mission notes in docs/planets.md give sources, equations and limits. Use the map to revisit any stop.")
        ]);
        self.script
            .push_str("camera\nat 0 1 0 0 0\nat 40000 1 0 0 0\n");
    }
}
impl Layout {
    pub(super) fn planets(&mut self) {
        let mut frames = vec![];
        let mut links = vec![];
        self.size = Size::new(6400., 2422.5);
        let names = std::iter::once(TITLE)
            .chain(["Delta-v map"])
            .chain(BODIES.iter().map(|b| b.name))
            .chain(["Flight log"]);
        for (i, name) in names.enumerate() {
            let b = rect((i % 6) as f32 * 1080., (i / 6) as f32 * 620., 1000., 562.5);
            let index = self.elements.len();
            self.slide("story:planets", b, name, NIGHT);
            if i == 0
                && let Some(frame) = self.elements.last_mut()
            {
                frame.diagram.playback = Some(crate::decks::legacy_playback("story:planets:"));
            }
            frames.push(index);
            let mut s = Slide {
                layout: self,
                index,
                b,
                script: format!("frame {}\nloop once\n", index + 1),
            };
            match i {
                0 => {
                    s.mission_settings();
                    s.plate("cover", &BODIES[0]);
                    s.text([36., 82., 405., 40.], "SOLAR SYSTEM   /   24:50", 20., SEA);
                    s.text([28., 139., 420., 115.], "Planets:", 92., MILK);
                    s.text([31., 248., 425., 68.], "Extended Edition", 45., AMBER);
                    s.text(
                        [36., 358., 405., 62.],
                        "20 landings and a balloon flight",
                        25.,
                        MILK,
                    );
                    s.notes(&[(0,"The mission","How far can a spacecraft go if it makes fuel along the way?"),(7500,"The model","The dimensions use astronomical measurements. The terrain, radar and vehicles are simulations of a proposed journey.")]);
                    s.script.push_str("camera\nat 0 1 0 0 0\nat 11000 1 0 0 0\nat 14700 2.4 -18 0.219 0\nat 16000 1 0 0 0\n");
                }
                1 => s.route(&mut links),
                23 => s.finish(),
                _ => s.visit(i - 2),
            }
            if i >= 2 {
                let button =
                    s.layout
                        .button(b, [34., 492., 154., 40.], "Delta-v map", 0xff183853, SEA);
                links.push((button.raw() as usize - 1, 1));
            }
            s.layout.elements[s.index].script = s.script;
        }
        for pair in frames.windows(2) {
            self.elements[pair[0]]
                .script
                .push_str(&format!("next {}\n", pair[1] + 1));
        }
        for (link, destination) in links {
            self.elements[link]
                .button
                .push(e6_scene::CameraStep::fit(ElementId::from_raw(
                    frames[destination] as u64 + 1,
                )));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::compile;

    #[test]
    fn tour_visits_twenty_surfaces_and_one_airship_within_time_budget() -> Result<(), String> {
        let layout = Preset::Planets.build(Scheme::Iris);
        let frames = layout
            .elements
            .iter()
            .filter(|e| e.story_frame())
            .collect::<Vec<_>>();
        assert_eq!(frames.len(), 24);
        let mut duration = 0;
        let mut landings = 0;
        for (index, frame) in frames.iter().enumerate() {
            let clip = compile(&frame.script)?;
            clip.check(Some(frame.id), &layout.elements)?;
            assert_eq!(clip.next, frames.get(index + 1).map(|f| f.id));
            duration += clip.duration();
            if (2..23).contains(&index) {
                for shot in ["Observation", "Sunset", "Ascent"] {
                    assert!(clip.cues().any(|(_, label)| label == shot));
                }
            }
            if frame.text == "Venus" {
                assert!(clip.cues().any(|(_, label)| label == "Four days"));
                assert!(!clip.cues().any(|(_, label)| label == "Descent"));
            } else if (2..23).contains(&index) {
                for shot in ["Globe", "Radar", "Descent", "Resources", "Ascent"] {
                    assert!(clip.cues().any(|(_, label)| label == shot));
                }
                landings += 1;
            }
        }
        assert_eq!(landings, 20);
        assert_eq!(duration, 1_490_000);
        Ok(())
    }

    #[test]
    fn orbital_arcs_and_physical_scales() -> Result<(), String> {
        let earth = &BODIES[0];
        assert!((earth.gravity() - 9.82).abs() < 0.01);
        assert!((earth.horizon() - 4.65).abs() < 0.01);
        assert!((earth.surface() - 8.03).abs() < 0.01);
        let moon = transfer(1);
        assert!((moon.days - 4.98).abs() < 0.02);
        assert!((moon.leave - 3.13).abs() < 0.01);
        for i in 1..BODIES.len() {
            let l = transfer(i);
            let (x, y) = l.position(0.);
            let (u, v) = l.position(1.);
            assert!((x / l.start - 1.).abs() < 1e-8 && y.abs() < 1e-4);
            assert!((u / l.end + 1.).abs() < 1e-8 && v.abs() < 1e-4);
            assert!(l.days > 0. && l.leave > 0. && l.arrive > 0.);
        }
        let ship = Aerostat::new(&BODIES[2]);
        assert!((ship.fuel / ship.oxygen - 28. / 16.).abs() < 1e-6);
        assert!(ship.length(1.) > ship.length(0.));
        assert!(ship.gas_mass() > 40000.);
        assert!(Aerostat::lift(343.) < Aerostat::lift(323.));
        Ok(())
    }
}
