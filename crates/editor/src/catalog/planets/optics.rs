//! A bounded, seekable software instrument. Retain one world's relief and
//! one sampled frame per board, never a sequence of animation frames.
use super::{
    BODIES, Body, FlightSettings, Instrument, SurveyView, World, flight, mission::PARK, photos,
    transfer,
};
use crate::animation::{Action, Timeline, instrument_time};
use e6_scene::{Aabb, Element, ElementKind, ImageAsset, Point, Size};
use std::{f32::consts::TAU, sync::Arc};
mod atmosphere;
mod craft;
mod hud;
mod maps;
mod sunset;
mod terrain;
mod vehicle;
use terrain::Atlas;

const N: usize = 512;
const C: f32 = N as f32 / 2.;
type Ink = [u8; 3];
const DARK: Ink = [7, 15, 32];
const GOLD: Ink = [255, 186, 115];
const ICE: Ink = [128, 227, 218];
const WHITE: Ink = [250, 249, 238];

fn blend(a: Ink, b: Ink, t: f32) -> Ink {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| (a[i] as f32 * (1. - t) + b[i] as f32 * t) as u8)
}
fn light(a: Ink, k: f32) -> Ink {
    a.map(|x| (x as f32 * k) as u8)
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn hash(x: i32, y: i32) -> f32 {
    let n = (x as u32).wrapping_mul(1759711) ^ (y as u32).wrapping_mul(73856093);
    let n = (n ^ (n >> 15)).wrapping_mul(2246822519);
    (n ^ (n >> 13)) as f32 / u32::MAX as f32
}

// The observer looks along +Z in the equatorial plane. Rotate the axes
// about the pole, intersect the near surface, and use its gradient for light.
struct Globe {
    width: f32,
    polar: f32,
    phase: f32,
    axes: Option<[f32; 4]>,
}

impl Globe {
    fn new(b: &Body, phi: f32) -> Self {
        let equator = match b.name {
            "Earth" => 6378.1366 / b.r,
            "Mars" => 3396.19 / b.r,
            _ => 1.,
        } as f32;
        let (a, c, polar) = if b.name == "Haumea" {
            (1161. / 798., 852. / 798., 513. / 798.)
        } else {
            // Preserve the measured volume-equivalent radius.
            (equator, equator, 1. / (equator * equator))
        };
        let (s, k) = phi.sin_cos();
        let width = (a * k).hypot(c * s);
        Self {
            width,
            polar,
            phase: phi / TAU,
            axes: (a != c).then_some([a, c, s, k]),
        }
    }
    fn sample(&self, u: f32, v: f32, z: f32) -> (f32, [f32; 3]) {
        let (lon, normal) = if let Some([a, c, s, k]) = self.axes {
            let x = (a * k * u - c * s * z) / self.width;
            let depth = (c * s * u + a * k * z) / self.width;
            (
                x.atan2(depth) / TAU,
                [
                    k * x / a + s * depth / c,
                    v / self.polar,
                    k * depth / c - s * x / a,
                ],
            )
        } else {
            (
                u.atan2(z) / TAU - self.phase,
                [u / self.width, v / self.polar, z / self.width],
            )
        };
        let [x, y, z] = normal;
        let inv = 1. / (x * x + y * y + z * z).sqrt();
        (lon, normal.map(|q| q * inv))
    }
}

#[derive(Clone)]
struct Plate(Vec<u8>);
impl Plate {
    fn new() -> Self {
        Self([7, 15, 32, 255].repeat(N * N))
    }
    fn pixel(&mut self, x: i32, y: i32, c: Ink) {
        if (x as usize) < N && (y as usize) < N {
            let i = (y as usize * N + x as usize) * 4;
            self.0[i..i + 3].copy_from_slice(&c)
        }
    }
    fn disc(&mut self, x: f32, y: f32, r: f32, c: Ink) {
        let size = r.floor() as i32;
        for dy in -size..=size {
            let span = (r * r - (dy * dy) as f32).sqrt() as i32;
            for dx in -span..=span {
                self.pixel(x.round() as i32 + dx, y.round() as i32 + dy, c);
            }
        }
    }
    fn ring(&mut self, x: f32, y: f32, r: f32, c: Ink) {
        let n = (r * TAU * 1.6) as usize;
        for i in 0..n {
            let (s, k) = (TAU * i as f32 / n as f32).sin_cos();
            self.pixel((x + k * r).round() as i32, (y + s * r).round() as i32, c);
        }
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), r: f32, c: Ink) {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let n = x.abs().max(y.abs()).max(1.).ceil() as i32;
        for i in 0..=n {
            let f = i as f32 / n as f32;
            self.disc(a.0 + f * x, a.1 + f * y, r, c);
        }
    }
    fn stars(&mut self) {
        for i in 0..430 {
            let x = hash(i, 6) * 512.;
            let y = hash(i, 2) * 512.;
            self.disc(
                x,
                y,
                if i % 17 == 0 { 1. } else { 0. },
                light([189, 218, 250], 0.2 + hash(i, 4) * 0.7),
            );
        }
    }
    fn transfer(&mut self, i: usize, t: f32) {
        let leg = transfer(i);
        let scale = 222. / leg.end.max(leg.start);
        let (s, c) = (0.43 + i as f32 * 0.68).sin_cos();
        let project = |(x, y): (f64, f64)| {
            let (x, y) = ((scale * x) as f32, (scale * y) as f32);
            (C + c * x + s * y, C + s * x - c * y)
        };

        let axis = (leg.start + leg.end) / 2.;
        let mut markers = vec![];
        for (r, dt, color) in [(leg.start, t, ICE), (leg.end, t - 1., GOLD)] {
            self.ring(C, C, (r * scale) as f32, [69, 97, 125]);
            let angle = std::f64::consts::PI
                * ((axis / r).powf(1.5) * f64::from(dt) + if color == GOLD { 1. } else { 0. });
            let (x, y) = project((r * angle.cos(), r * angle.sin()));
            markers.push((x, y, color));
        }
        let sun = leg.focus == "Sun";
        let tint = match leg.focus {
            "Earth" => [61, 152, 236],
            "Jupiter" => [225, 180, 118],
            "Saturn" => [231, 206, 142],
            "Uranus" => ICE,
            "Pluto" => [196, 147, 118],
            _ => GOLD,
        };
        let radius = if sun { 16. } else { 12. };
        if sun {
            for j in (16..54).rev() {
                self.disc(
                    C,
                    C,
                    j as f32,
                    blend(DARK, [255, 146, 23], (1. - (j - 16) as f32 / 38.).powi(4)),
                );
            }
        }
        for y in -16..=16 {
            for x in -16..=16 {
                let (u, v) = (x as f32 / radius, y as f32 / radius);
                let d = u * u + v * v;
                if d > 1. {
                    continue;
                }
                let color = if sun {
                    blend(WHITE, GOLD, d * d)
                } else {
                    let band = if leg.focus == "Jupiter" {
                        0.15 * (v * 22.).sin()
                    } else {
                        0.
                    };
                    light(
                        tint,
                        0.28 + 0.74 * (1. - d).sqrt() - 0.47 * u - 0.21 * v + band,
                    )
                };
                self.pixel(256 + x, 256 + y, color);
            }
        }
        let mut last = project(leg.position(0.));
        for n in 1..=240 {
            let f = n as f64 / 240.;
            let next = project(leg.position(f));
            if f <= f64::from(t) {
                self.line(last, next, 2., [20, 94, 105]);
                self.line(last, next, 1., ICE);
            } else if n % 6 < 4 {
                self.line(last, next, 1., [123, 182, 239]);
            }
            last = next;
        }
        let (ix, iy) = last;
        let mut prev = (ix, iy - 12.);
        for (u, v) in [(12., 0.), (0., 12.), (-12., 0.), (0., -12.)] {
            self.line(prev, (ix + u, iy + v), 1., GOLD);
            prev = (ix + u, iy + v);
        }
        for (x, y, col) in markers {
            self.disc(x, y, 9., DARK);
            self.disc(x, y, 7., light(col, 0.5));
            self.disc(x - 1., y - 1., 5., col);
            self.disc(x - 3., y - 3., 2., WHITE);
        }
        // The craft points along its instantaneous direction of travel.
        let (x, y) = project(leg.position(f64::from(t)));
        let ahead = project(leg.position((f64::from(t) + 0.001).min(1.)));
        let (s, c) = (ahead.1 - y).atan2(ahead.0 - x).sin_cos();
        self.disc(x, y, 17., DARK);
        self.ring(x, y, 17., ICE);
        for n in -9..=9 {
            let w = n as f32;
            self.line(
                (x + 12. * c, y + 12. * s),
                (
                    x - (5. + 0.46 * w.abs()) * c - w * s,
                    y - (5. + 0.46 * w.abs()) * s + w * c,
                ),
                1.,
                WHITE,
            );
        }
    }

    fn globe(&mut self, a: &Atlas, b: &Body, t: f32, zoom: f32, spin: f32) {
        let orbit = ((b.r + PARK) / b.r) as f32;
        let r = if b.name == "Haumea" {
            144.
        } else {
            218. / orbit
        } * zoom;
        let phi = spin * b.spin_days.signum() as f32 * TAU;
        let shape = Globe::new(b, phi);
        let (rx, ry) = (r * shape.width, r * shape.polar);
        let shell = match b.name {
            "Earth" => Some(8.),
            "Mars" => Some(80.),
            "Venus" => Some(70.),
            "Titan" => Some(150.),
            _ => None,
        }
        .map(|height| b.r as f32 / (b.r as f32 + height));
        let rad = r * orbit;
        if rad < 370. && b.name == "Earth" {
            if rad < 245. {
                for j in (0..15).rev() {
                    self.ring(
                        C,
                        C,
                        r + j as f32,
                        blend(DARK, a.air.at(1.).sky, a.air.at(1. - j as f32 / 15.).limb),
                    );
                }
            }
            self.ring(C, C, rad, [82, 166, 214]);
            let period = TAU as f64 * ((b.r + PARK).powi(3) / b.mu).sqrt();
            let (s, c) = (TAU * t * (900. / period as f32)).sin_cos();
            self.disc(C + rad * c, C - rad * s, 5., GOLD);
            self.ring(C + rad * c, C - rad * s, 8., GOLD);
        }
        // Each octave swaps a regional relief model for a closer one at the
        // same projected scale. The final field is exactly the radar footprint.
        let span = b.r as f32 * 1000. / r;
        let level = (span * N as f32 / 600.).max(1.).log2();
        let k = smooth((zoom.log2() - 2.) / 3.);
        let factor = 2_f32.powf(level.fract());
        let next = smooth(level.fract());
        let detail = |x: f32, y: f32, offset: f32| {
            let u = x * factor * 600. / N as f32;
            let v = y * factor * 600. / N as f32;
            let near = a.height(u + offset, v + offset);
            let far = a.height(0.5 * u + offset, 0.5 * v + offset);
            near + (far - near) * next
        };
        for y in 0..N {
            let v = (y as f32 - C) / ry;
            if v.abs() > 1. {
                continue;
            }
            let edge = (1. - v * v).sqrt() * rx;
            for x in (C - edge).max(0.) as usize..((C + edge) as usize).min(N) {
                let u = (x as f32 - C) / rx;
                let z = (1. - u * u - v * v).max(0.).sqrt();
                let (lon, [nx, ny, nz]) = shape.sample(u, v, z);
                let land = a.color(lon, v);
                let mut color = if let Some(scale) = shell {
                    // A distinct spherical cloud shell has a different limb
                    // and longitude at the same projected position.
                    let cz = (1. - scale * scale * (u * u + v * v)).max(0.).sqrt();
                    a.sky(
                        b,
                        (u * scale).atan2(cz) / TAU - spin * b.spin_days.signum() as f32,
                        v * scale,
                        t,
                        land,
                    )
                } else {
                    land
                };
                let diffuse = (-0.74 * nx - 0.31 * ny + 0.59 * nz).max(0.);
                color = light(color, 0.085 + 1.14 * diffuse.sqrt());
                let optics = a.air.at(1. - nz);
                color = light(color, optics.daylight);
                color = blend(color, a.air.at(1.).sky, optics.limb * diffuse.sqrt());
                if k > 0. {
                    let h = detail(x as f32 - C, y as f32 - C, 0.);
                    let slope = h - detail(x as f32 - C, y as f32 - C, 1.);
                    color = blend(color, light(b.tint, 0.7 + slope * 0.38 + h * 0.008), k);
                }
                self.pixel(x as i32, y as i32, color);
            }
        }
        if b.name == "Haumea" && zoom < 2. {
            for i in 0..1600 {
                let (s, c) = (i as f32 * TAU / 1600.).sin_cos();
                let dx = c * r * 2287. / 798.;
                if s > 0. || dx.abs() > rx {
                    self.disc(C + dx, C + s * r * 0.13, 1., [162, 156, 142]);
                }
            }
        }
    }
}
#[derive(Default)]
pub struct Survey {
    photo: Option<(&'static [u8], ImageAsset)>,
    atlas: Option<(usize, Atlas)>,
    last: Option<(PlateKey, Arc<Vec<u8>>)>,
}
#[derive(Clone, Copy, PartialEq)]
struct PlateKey {
    world: World,
    view: SurveyView,
    settings: FlightSettings,
    frame: u32,
}
impl Survey {
    /// Sample only the active stage. The generated pixels live on the display
    /// copy. The document retains an editable, shaded disc for overview mode.
    pub fn sample<'a>(
        &mut self,
        objects: impl IntoIterator<Item = &'a mut Element>,
        ms: u32,
        decode: impl Fn(&[u8]) -> Result<ImageAsset, String>,
    ) -> Result<(), String> {
        let mut telemetry = None;
        for e in objects.into_iter().filter(|e| !e.hidden) {
            if let Some(tag) = e
                .provenance
                .as_deref()
                .and_then(|s| s.strip_prefix("template:flight:"))
            {
                let (name, field) = tag.split_once(':').ok_or("Malformed flight label")?;
                let i = BODIES
                    .iter()
                    .position(|b| b.name == name)
                    .ok_or("Unknown flight destination")?;
                let index = field.parse::<usize>().map_err(|e| e.to_string())?;
                let active = if name == "Venus" {
                    (73000..91000).contains(&ms) || ms >= 99000
                } else {
                    (31000..46000).contains(&ms) || (52000..62000).contains(&ms)
                };
                if index != 3 || active {
                    if !matches!(telemetry,Some((j,_)) if j==i) {
                        telemetry = Some((i, flight::readouts(i, f64::from(ms) / 1000.)));
                    }
                    if let Some((_, values)) = &telemetry {
                        e.text
                            .clone_from(values.get(index).ok_or("Invalid flight field")?);
                    }
                }
                continue;
            }
            if e.kind != ElementKind::Ellipse {
                continue;
            }
            let Some(name) = e
                .provenance
                .as_deref()
                .and_then(|s| s.strip_prefix("template:survey:"))
            else {
                continue;
            };
            let cover = name == "cover";
            let Some(i) = BODIES.iter().position(|b| b.name == name || cover) else {
                continue;
            };
            let view = if cover {
                SurveyView::Cover
            } else {
                SurveyView::Journey
            };
            self.paint(e, World(i), view, FlightSettings::STOCK, ms, &decode)?;
        }
        Ok(())
    }

    pub fn sample_clip(
        &mut self,
        clip: &Timeline,
        ms: u32,
        elements: &mut [Element],
        decode: impl Fn(&[u8]) -> Result<ImageAsset, String>,
    ) -> Result<(), String> {
        let mut painted = std::collections::BTreeSet::new();
        for (start, action) in clip.events.iter().rev() {
            if let Action::Instrument {
                target,
                end,
                from,
                to,
                instrument:
                    Instrument::Survey {
                        world,
                        view,
                        settings,
                    },
            } = action
                && let Some(time) = instrument_time(ms, *start, *end, *from, *to)
                && painted.insert(*target)
                && let Some(element) = elements.iter_mut().find(|e| e.id == *target && !e.hidden)
            {
                self.paint(element, *world, *view, *settings, time, &decode)?;
            }
        }
        Ok(())
    }

    fn paint(
        &mut self,
        element: &mut Element,
        world: World,
        view: SurveyView,
        settings: FlightSettings,
        ms: u32,
        decode: &impl Fn(&[u8]) -> Result<ImageAsset, String>,
    ) -> Result<(), String> {
        if view == SurveyView::Journey
            && let Some(photo) = photos::at(world.name(), ms)
        {
            if !matches!(self.photo, Some((id, _)) if std::ptr::eq(id, photo.bytes)) {
                self.photo = Some((photo.bytes, decode(photo.bytes)?));
            }
            let (_, image) = self.photo.as_ref().ok_or("Missing decoded survey photo")?;
            let center = element.bounds.center();
            let bounds = element.bounds.size();
            let k = (bounds.width / image.width as f32).min(bounds.height / image.height as f32);
            let (w, h) = (k * image.width as f32, k * image.height as f32);
            element.bounds = Aabb::from_min_size(
                Point::new(center.x - w / 2., center.y - h / 2.),
                Size::new(w, h),
            );
            element.kind = ElementKind::Image;
            element.image = Some(image.clone());
            return Ok(());
        }
        // 25 fps keeps the software raster work independent of refresh rate.
        let frame = ms / 40;
        let key = PlateKey {
            world,
            view,
            settings,
            frame,
        };
        if !matches!(self.last, Some((last, _)) if last == key) {
            if !matches!(self.atlas, Some((i, _)) if i == world.0) {
                let mut atlas = Atlas::new(world.0)?;
                if let Some(data) = maps::data(world.name()) {
                    maps::project(world.body(), &decode(data)?, &mut atlas.texture)?;
                }
                self.atlas = Some((world.0, atlas));
            }
            let (_, atlas) = self.atlas.as_mut().ok_or("Missing survey terrain")?;
            let plate = render(world.0, atlas, frame as f32 / 25., view, settings);
            self.last = Some((key, Arc::new(plate.0)));
        }
        let (_, pixels) = self.last.as_ref().ok_or("Missing sampled survey plate")?;
        element.kind = ElementKind::Image;
        element.image = Some(ImageAsset {
            width: N as u32,
            height: N as u32,
            rgba: pixels.clone(),
            encoded: Arc::default(),
        });
        Ok(())
    }
}

fn render(i: usize, a: &mut Atlas, t: f32, view: SurveyView, settings: FlightSettings) -> Plate {
    let b = &BODIES[i];
    let journey = view == SurveyView::Journey;
    let cover = view == SurveyView::Cover;
    if view == SurveyView::Airship || (journey && b.name == "Venus" && t >= 18.) {
        return vehicle::venus(a, t, settings);
    }
    if view == SurveyView::Sunset || (journey && (46.0..52.).contains(&t)) {
        return sunset::view(a, b, t);
    }
    if view == SurveyView::Ascent || (journey && (52.0..62.).contains(&t)) {
        return vehicle::ascent(a, b, t, ((t - 52.) / 10.).clamp(0., 1.), settings);
    }
    if view == SurveyView::Surface || (journey && (31.0..46.).contains(&t)) {
        return vehicle::surface(a, b, t, settings);
    }
    if view == SurveyView::Radar || (journey && (24.0..31.).contains(&t)) {
        return a.radar((t - 24.).max(0.), false);
    }
    let mut p = Plate::new();
    p.stars();
    if view == SurveyView::Transfer || (journey && i != 0 && t < 9.) {
        p.transfer(i, (t / 9.).clamp(0., 1.));
        return p;
    }
    let progress = if cover || view == SurveyView::Orbit {
        0.
    } else if t >= 62. {
        smooth((64. - t) / 2.)
    } else {
        smooth((t - 18.) / 6.)
    };
    let radius = if b.name == "Haumea" {
        144.
    } else {
        218. / (1. + PARK as f32 / b.r as f32)
    };
    let zoom = (b.r as f32 * 1000. / 600. * N as f32 / radius).powf(progress);
    let spin = if i == 0 {
        (if journey { t.min(18.) } else { t }) * 900. / (b.spin_days as f32 * 86400.) - 0.07
    } else if journey {
        ((t - 14.5) * (0.75 / 3.5)).clamp(0., 0.75)
    } else {
        t * (0.75 / 3.5)
    };
    p.globe(a, b, t, zoom, spin);
    if cover {
        craft::tug(&mut p, t);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_spin_closes_with_a_unit_surface_normal() {
        for b in &BODIES {
            let first = Globe::new(b, 0.);
            let last = Globe::new(b, TAU * b.spin_days.signum() as f32);
            for (u, v) in [(0_f32, 0_f32), (0.5, -0.5), (-0.88, 0.2)] {
                let z = (1. - u * u - v * v).sqrt();
                let (start, n) = first.sample(u, v, z);
                let (end, m) = last.sample(u, v, z);
                assert!(((start - end) * TAU).cos() > 0.99999);
                assert!((n.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 1e-5);
                assert!(n[2] > 0. && n.iter().zip(m).all(|(a, b)| (a - b).abs() < 1e-5));
            }
        }
    }

    #[test]
    fn orbit_keeps_turning_after_the_journey_cut_and_replays() -> Result<(), String> {
        for i in [0, 1] {
            let mut atlas = Atlas::new(i)?;
            let mut shot = |t| render(i, &mut atlas, t, SurveyView::Orbit, FlightSettings::STOCK).0;
            let before = shot(21.);
            assert!(before != shot(22.));
            assert!(before == shot(21.));
        }
        Ok(())
    }
}
