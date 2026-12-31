use super::*;

// Periodic value noise keeps the longitude seam closed. Relief and albedo
// share a seed, so seeking to a site never generates a different landscape.
fn noise(x: f32, y: f32, n: i32, seed: i32) -> f32 {
    let (u, v) = (x * n as f32, y * n as f32);
    let (i, j) = (u.floor() as i32, v.floor() as i32);
    let s = smooth(u - i as f32);
    let t = smooth(v - j as f32);
    let row =
        |k| hash(i.rem_euclid(n), k + seed) * (1. - s) + hash((i + 1).rem_euclid(n), k + seed) * s;
    row(j) * (1. - t) + row(j + 1) * t
}
fn terrain(u: f32, v: f32, seed: i32) -> f32 {
    let mut total = 0.;
    let mut amp = 0.46;
    for n in [4, 8, 16, 32, 64, 128, 256] {
        total += amp * (noise(u, v, n, seed + n) - 0.5);
        amp *= 0.57;
    }
    total
}

// Distort the weather field independently of the continents. Use the
// shortest longitude distance so a front can cross the atlas seam.
fn fronts(mut u: f32, mut v: f32, seed: i32) -> f32 {
    for (cx, cy, radius) in [
        (0.92, 0.21, 0.18),
        (0.13, 0.79, 0.21),
        (0.47, 0.34, 0.15),
        (0.64, 0.71, 0.16),
    ] {
        let dx = (u - cx + 0.5).rem_euclid(1.) - 0.5;
        let dy = (v - cy) / std::f32::consts::PI;
        let d2 = (dx * dx + dy * dy) / (radius * radius * 0.052);
        if d2 < 1. {
            let (s, c) = (2.6 * (1. - d2).powi(3) * (cy - 0.5).signum()).sin_cos();
            u += dx * (c - 1.) - dy * s;
            v += (dy * (c - 1.) + dx * s) * std::f32::consts::PI;
        }
    }
    let wave = noise(u, v, 9, seed + 13) - 0.5;
    let field = terrain(5. * u + 0.32 * v + 0.12 * wave, v * 2. + 0.18 * wave, seed)
        + 0.09 * (noise(u, v, 47, seed) - 0.5);
    smooth((field + 0.07) * 3.8)
}

pub(super) struct Atlas {
    pub air: atmosphere::Atmosphere,
    pub(super) texture: Vec<Ink>,
    weather: Vec<u8>,
    relief: Vec<f32>,
    pub landscape: Option<Plate>,
}
impl Atlas {
    pub fn new(i: usize) -> Result<Self, String> {
        let body = &BODIES[i];
        let seed = 47 * i as i32 + 3;
        let mut weather = Vec::new();
        let mut texture = Vec::with_capacity(N * N);
        let mut relief = Vec::with_capacity(N * N);
        for y in 0..N {
            let v = y as f32 / N as f32;
            let lat = v * 2. - 1.;
            for x in 0..N {
                let u = x as f32 / N as f32;
                let h = terrain(u, v, seed);
                let grain = hash(x as i32, y as i32 + seed) - 0.5;
                let ridges = (u * (8. * TAU) + v * 29. + h * 13.).sin();
                let mut color = light(body.tint, 0.84 + 0.8 * h + 0.08 * grain);
                match body.name {
                    "Earth" => {
                        // Public domain Natural Earth polygons. See coast.py for the pinned source.
                        const MASK: &[u8; N * N / 8] = include_bytes!("earth.mask");
                        color = if MASK[(y * N + x) / 8] & (1 << (x % 8)) != 0 {
                            let dry = smooth(1. - (lat.abs() - 0.40).abs() * 3.5 + h * 2.);
                            blend([59, 112, 82], [220, 174, 109], dry)
                        } else {
                            blend([12, 42, 99], [39, 135, 174], smooth(h * 2. + 0.34))
                        };
                        if lat.abs() + h * 0.4 > 0.92 {
                            color = WHITE;
                        }
                        weather.push((255. * fronts(u, v, seed + 5)) as u8);
                    }
                    "Venus" | "Titan" => {
                        let w = terrain(4. * u, v * 2. + 0.15 * (u * TAU * 3.).sin(), seed + 7);
                        weather.push((255. * smooth(0.5 + w + 0.07 * ridges)) as u8);
                    }
                    "Mars" => {
                        // Sparse ice wisps, independent of the dusty sky.
                        let wave = noise(u, v, 8, seed + 7);
                        let ice = terrain(u, v * 6. + wave * 0.26, seed + 17);
                        weather.push((255. * smooth((ice - 0.13) * 5.)) as u8);
                    }
                    "Triton" if lat > 0.4 + h => color = blend(color, WHITE, 0.58),
                    "Charon" if lat + h * 0.38 < -0.75 => {
                        color = blend(color, [151, 56, 36], 0.64);
                    }
                    "Haumea" | "Gonggong" | "Makemake" | "Eris" => {
                        // Spectral colour is better constrained than geography.
                        color = light(body.tint, 0.94 + h * 0.22);
                    }
                    _ => {}
                }
                texture.push(color);
                let mountain =
                    0.2 + 0.8 * smooth(((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 8.);
                let flat =
                    smooth((((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 600. - 17.) / 34.);
                let profile = match body.name {
                    "Europa" | "Titania" | "Ganymede" => h * 43. + ridges * 4.,
                    "Titan" | "Venus" | "Iapetus" => (h * 85. + ridges * 6.).abs(),
                    "Io" => h * 25. + (h * 110.).max(0.),
                    _ => h * 72. + grain * 0.25,
                };
                relief.push(profile * mountain * flat);
            }
        }
        if matches!(
            body.name,
            "Titania" | "Oberon" | "Charon" | "Callisto" | "Pluto"
        ) {
            for j in 0..850 {
                let px = (hash(j, seed) * 512.) as i32;
                let py = (hash(j, seed + 4) * 512.) as i32;
                let r = 1 + (hash(j, seed + 7).powi(7) * 12.) as i32;
                // Atlas rows store sin(latitude). Compensate both axes for
                // the local map scale before projecting the crater rim.
                let cos = (1. - (py as f32 / C - 1.).powi(2)).sqrt().max(0.16);
                let rx = r as f32 / (std::f32::consts::PI * cos);
                let ry = r as f32 * cos;
                let half = rx.ceil() as i32;
                for y in (py - r).max(0)..=(py + r).min(511) {
                    for x in px - half..=px + half {
                        let dx = (x - px) as f32 / rx;
                        let dy = (y - py) as f32 / ry;
                        let d = (dx * dx + dy * dy).sqrt();
                        if d > 1. {
                            continue;
                        }
                        let c = &mut texture[y as usize * N + x.rem_euclid(512) as usize];
                        let k = if d > 0.83 {
                            1.33
                        } else {
                            0.85 + 0.31 * (dx + dy)
                        };
                        *c = light(*c, k);
                    }
                }
            }
        }
        Ok(Self {
            air: atmosphere::Atmosphere::new(body)?,
            texture,
            weather,
            relief,
            landscape: None,
        })
    }
    // Drift in body coordinates. Two currents shear the same seeded field
    // at different rates, so a full turn restores the land but not the sky.
    pub fn sky(&self, b: &Body, u: f32, v: f32, t: f32, land: Ink) -> Ink {
        if self.weather.is_empty() {
            return land;
        }
        let row = (((v + 1.) * C) as usize).min(N - 1) * N;
        let sample = |longitude: f32| {
            let x = longitude.rem_euclid(1.) * N as f32;
            let left = self.weather[row + x as usize % N] as f32;
            let right = self.weather[row + (x as usize + 1) % N] as f32;
            (left + (right - left) * x.fract()) / 255.
        };
        let (speed, tint) = match b.name {
            "Venus" => (-0.037, [255, 229, 174]),
            "Titan" => (0.012, [240, 178, 98]),
            "Mars" => (0.006, [218, 227, 236]),
            _ => (0.004, WHITE),
        };
        let drift = t * speed * (1. - 2. * v * v);
        let density = 0.72 * sample(u - drift) + 0.28 * sample(u + drift * 0.42 + 0.32);
        let density = self.air.at(density).cloud;
        match b.name {
            "Earth" => blend(land, tint, density * 0.85),
            "Mars" => blend(land, tint, density * 0.095),
            "Titan" => blend([202, 133, 61], tint, 0.32 + density * 0.23),
            _ => blend([208, 169, 112], [255, 238, 199], 0.42 + density * 0.57),
        }
    }
    pub fn color(&self, u: f32, v: f32) -> Ink {
        let col = u.rem_euclid(1.) * N as f32;
        let row = ((v + 1.) * C - 0.5).clamp(0., (N - 1) as f32);
        let x = col as usize % N;
        let y = row as usize;
        let along = |r| {
            blend(
                self.texture[r * N + x],
                self.texture[r * N + (x + 1) % N],
                col.fract(),
            )
        };
        blend(along(y), along((y + 1).min(N - 1)), row.fract())
    }
    pub fn height(&self, x: f32, y: f32) -> f32 {
        let grid =
            |f: f32| ((f * N as f32 / 600. + C).round() as i32).rem_euclid(N as i32) as usize;
        self.relief[grid(y) * N + grid(x)]
    }
    pub fn radar(&self, t: f32, mountains: bool) -> Plate {
        let mut p = Plate::new();
        let sweep = t / 7. * TAU;
        let (s, c) = sweep.sin_cos();
        for y in 0..N {
            for x in 0..N {
                let (u, v) = (x as f32 - C, y as f32 - C);
                let d = (u * u + v * v).sqrt();
                let h = self.relief[y * N + x];
                let grade = h - self.relief[y * N + x.saturating_sub(1)];
                let speckle = 0.62 + 0.72 * hash(x as i32, y as i32);
                let dot = (u * c + v * s).max(0.) / d.max(1.);
                let mut value = (0.35 + 0.24 * grade + 0.014 * h) * speckle;
                if mountains && h > 8. {
                    value += 0.23;
                }
                let mut color = blend(
                    DARK,
                    if mountains { [255, 222, 164] } else { ICE },
                    value + dot.powi(20) * 0.32,
                );
                if !mountains && d > 234. {
                    color = light(color, 0.26);
                }
                p.pixel(x as i32, y as i32, color);
            }
        }
        if !mountains {
            for j in 1..=5 {
                p.ring(C, C, 50. * N as f32 / 600. * j as f32, [142, 215, 215]);
            }
            p.line((C, C), (C + c * 234., C + s * 234.), 1., WHITE);
            p.ring(C, C, 10., GOLD);
            p.disc(C, C, 3., GOLD);
        } else {
            let y = (t / 9.) * 512.;
            p.line((0., y), (512., y), 1., GOLD);
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fronts_wrap_across_the_prime_meridian() {
        for y in 0..N {
            let v = y as f32 / N as f32;
            assert!((fronts(0., v, 8) - fronts(1., v, 8)).abs() < 0.001);
        }
    }

    #[test]
    fn only_cloud_bearing_worlds_have_weather_and_mars_stays_translucent() -> Result<(), String> {
        for (i, b) in BODIES.iter().enumerate() {
            let a = Atlas::new(i)?;
            assert_eq!(
                a.weather.is_empty(),
                !matches!(b.name, "Earth" | "Mars" | "Venus" | "Titan"),
                "{}",
                b.name
            );
            if b.name == "Mars" {
                let mut visible = 0;
                for y in 0..64 {
                    for x in 0..128 {
                        let c = a.sky(b, x as f32 / 128., y as f32 / 32. - 1., 16., [0; 3]);
                        assert!(c[2] < 24);
                        visible += usize::from(c[2] > 2);
                    }
                }
                assert!(visible > 0 && visible < 128 * 64 / 4);
            }
        }
        Ok(())
    }

    #[test]
    fn weather_shears_over_fixed_longitudes_and_replays() -> Result<(), String> {
        for i in [0, 1, 2, 10] {
            let a = Atlas::new(i)?;
            let strip = |t, shift| {
                (0..128)
                    .map(|x| {
                        let u = x as f32 / 128. + shift;
                        a.sky(&BODIES[i], u, 0.25, t, a.color(u, 0.25))
                    })
                    .collect::<Vec<_>>()
            };
            let first = strip(0., 0.);
            assert_eq!(first, strip(0., 1.));
            assert_eq!(first == strip(12., 0.), i == 1);
            assert_eq!(first, strip(0., 0.));
        }
        Ok(())
    }
}
