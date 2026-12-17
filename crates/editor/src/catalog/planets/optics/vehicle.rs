use super::super::mission::Aerostat;
use super::*;

// From the near side of a moon the primary's angular diameter depends
// on orbital distance. A haze hides Saturn at Titan's surface.
fn primary_disc(p: &mut Plate, b: &Body) {
    if b.orbit == 0. || b.name == "Titan" {
        return;
    }
    let (radius, tint) = match b.system.name {
        "Earth" => (6371., [68, 137, 231]),
        "Jupiter" => (69911., [225, 182, 148]),
        "Saturn" => (58232., [234, 204, 151]),
        "Uranus" => (25362., [136, 212, 227]),
        "Neptune" => (24622., [58, 111, 200]),
        "Pluto" => (1188.3, [198, 160, 119]),
        _ => return,
    };
    let r = (420. * (radius / b.orbit).asin().tan()) as f32;
    let (cx, cy) = (130., 195.);
    for dy in -(r as i32)..=r as i32 {
        for dx in -(r as i32)..=r as i32 {
            let (u, v) = (dx as f32 / r, dy as f32 / r);
            if u * u + v * v > 1. {
                continue;
            }
            let n = (1. - u * u - v * v).sqrt();
            let bands = if matches!(b.system.name, "Jupiter" | "Saturn") {
                let y = dy as f32 + dx as f32 * 0.2;
                let unit = if b.system.name == "Jupiter" {
                    0.19
                } else {
                    0.07
                };
                unit * ((v * 17. + 0.18 * u).sin() + (y * 0.73).sin())
            } else {
                0.
            };
            p.pixel(
                cx as i32 + dx,
                cy as i32 + dy,
                light(tint, (0.18 + 0.98 * n - u * 0.48) * (1. + bands)),
            );
        }
    }
    if b.system.name == "Saturn" {
        for j in 0..5 {
            let ring = r * (1.34 + 0.24 * j as f32);
            for k in 0..450 {
                let (s, c) = (k as f32 * TAU / 450.).sin_cos();
                if s > 0. || c.abs() * ring > r {
                    p.pixel(
                        (cx + c * ring) as i32,
                        (cy + (0.19 * s - 0.18 * c) * ring) as i32,
                        light(tint, 0.85 - j as f32 * 0.07),
                    );
                }
            }
        }
    }
}

fn landscape(a: &Atlas, b: &Body) -> Plate {
    let atmosphere = match b.name {
        "Earth" => [99, 174, 225],
        "Titan" => [233, 151, 53],
        "Mars" => [212, 139, 92],
        "Pluto" | "Triton" => [42, 66, 103],
        _ => DARK,
    };
    let mut p = Plate::new();
    let horizon = 368.;
    for y in 0..512 {
        let color = blend(DARK, atmosphere, (y as f32 / horizon).powi(2));
        for x in 0..512 {
            p.pixel(x, y, color);
        }
    }
    if atmosphere == DARK {
        p.stars();
    }
    primary_disc(&mut p, b);
    // Perspective column renderer. Project the same terrain as the radar
    // from a 1.7 m camera, including the drop below its tangent plane.
    let f = 420.;
    for x in 0..512 {
        let dx = (x as f32 - C) / f;
        let mut top = 512;
        let mut z = 4.;
        while z < 320. {
            let u = z * dx;
            let v = z - 24.;
            let h = a.height(u, v);
            let sag = (z * z + u * u) / (2000. * b.r as f32);
            let y = (horizon + f * (1.7 + sag - h) / z) as i32;
            if y < top {
                let slope = h - a.height(u + 1.3, v + 1.3);
                let shade = (0.79 + 0.21 * slope + 0.009 * h).clamp(0.13, 1.3);
                let color = blend(light(b.tint, shade), atmosphere, z / 550.);
                for row in y.max(0)..top {
                    let grain = hash(x, row);
                    let rock = if grain < 0.03 {
                        0.61
                    } else {
                        0.95 + grain * 0.1
                    };
                    p.pixel(x, row, light(color, rock));
                }
                top = y;
            }
            z += 0.1 + z * 0.007;
        }
    }
    p
}

fn rocket(p: &mut Plate, x: f32, base: f32, k: f32, clearance: f32, t: f32) {
    let pt = |u: f32, h: f32| (x + u * k, base - k * h);
    let metal = [115, 137, 165];
    let shadow = [40, 54, 76];
    if clearance > 0. {
        let len = 2.2 + 0.26 * (t * 73.).sin();
        for n in 0..(len.min(clearance + 0.6) * k) as i32 {
            let z = n as f32 / (len * k);
            let r = k * (0.2 + z * 0.45);
            p.line(
                (x - r, base - 0.6 * k + n as f32),
                (x + r, base - 0.6 * k + n as f32),
                0.,
                blend(WHITE, [255, 121, 29], z.sqrt()),
            );
        }
    }
    for sign in [-1., 1.] {
        p.line(pt(sign * 0.47, 2.4), pt(sign * 1.7, 0.07), k * 0.079, metal);
        p.line(pt(sign * 0.6, 1.4), pt(sign * 1.58, 0.27), k * 0.043, WHITE);
        p.line(
            pt(sign * 1.42, 0.06),
            pt(sign * 1.94, 0.06),
            k * 0.073,
            shadow,
        );
        p.line(
            pt(sign * 0.29, 1.25),
            pt(sign * 0.43, 0.63),
            k * 0.12,
            metal,
        );
    }
    for j in 0..(5. * k) as i32 {
        let h = j as f32 / k + 1.;
        let radius = if h < 4.2 {
            0.79
        } else {
            0.79 * (1. - ((h - 4.2) / 1.8).powi(2)).max(0.).sqrt()
        };
        let base_color = if h < 1.6 || (3.4..3.73).contains(&h) {
            GOLD
        } else if (4.15..4.57).contains(&h) || (1.7..1.83).contains(&h) {
            shadow
        } else {
            WHITE
        };
        for n in -(radius * k) as i32..=(radius * k) as i32 {
            let u = n as f32 / (radius * k).max(1.);
            p.pixel(
                x as i32 + n,
                (base - h * k) as i32,
                light(base_color, 0.92 - 0.36 * u - 0.28 * u * u),
            );
        }
    }
    p.disc(x - 0.15 * k, base - 2.7 * k, k * 0.34, shadow);
    p.disc(x - 0.15 * k, base - 2.7 * k, k * 0.22, ICE);
}

pub(super) fn surface(a: &mut Atlas, b: &Body, t: f32) -> Plate {
    let mut p = if let Some(bg) = &a.landscape {
        bg.clone()
    } else {
        let bg = landscape(a, b);
        a.landscape = Some(bg.clone());
        bg
    };
    let dt = if t < 39. { 39. - t } else { (t - 46.).max(0.) };
    let h = 0.25 * dt * dt;
    let k = 420. / 24.;
    let ground = 368. + 1.7 * k;
    for y in -4..=4 {
        let w = (1. - (y * y) as f32 / 16.).sqrt() * 47.;
        p.line(
            (C - w, ground + y as f32),
            (C + w, ground + y as f32),
            0.,
            [42, 47, 63],
        );
    }
    rocket(&mut p, C, ground - h * k, k, h, t);
    for j in 0..=4 {
        let y = ground - 4. * j as f32 * k;
        p.line((472., y), (487., y), 1., WHITE);
    }
    p.line((479., ground), (479., ground - 16. * k), 0., WHITE);
    p.line((459., ground - h * k), (478., ground - h * k), 2., GOLD);
    p
}

fn vortex(a: &Atlas, t: f32) -> Plate {
    let mut p = Plate::new();
    let (s, c) = (t * 0.44).sin_cos();
    for y in 0..512 {
        for x in 0..512 {
            let (dx, dy) = (x as f32 - C, y as f32 - C);
            let (u, v) = (dx * c + dy * s, dy * c - dx * s);
            let r = (u * u + v * v).sqrt();
            let d = ((u.abs() - 68.).powi(2) + (v + u * 0.2).powi(2)).sqrt();
            let warp = d * 0.068 - r * 0.016 + t * 0.6;
            let theta = v.atan2(u) / TAU;
            let fog = a.color(theta + warp * 0.04, r / C * 2. - 1.);
            let hot = (0.49
                + 0.18 * warp.cos()
                + 0.55 * (fog[1] as f32 / 255. - 0.5)
                + 0.4 * smooth(1. - d / 36.))
                * smooth((256. - r) / 49.);
            p.pixel(
                x,
                y,
                blend(
                    blend(DARK, [186, 61, 83], hot * 1.6),
                    [255, 226, 137],
                    (hot - 0.5) * 2.,
                ),
            );
        }
    }
    p
}

pub(super) fn venus(a: &Atlas, t: f32) -> Plate {
    if t < 27. {
        return vortex(a, t - 18.);
    }
    if t < 36. {
        return a.radar(t - 27., true);
    }
    let mut p = Plate::new();
    let b = &BODIES[2];
    if (63.0..73.).contains(&t) {
        let days = 4. * (t - 63.) / 10.;
        // North polar view. Plot surface and vehicle in an inertial frame.
        let (s, c) = (TAU * days / 243.).sin_cos();
        for y in 0..512 {
            for x in 0..512 {
                let (u, v) = (x as f32 - C, y as f32 - C);
                let d = (u * u + v * v).sqrt();
                if d < 219. {
                    let shade = a.color(v.atan2(u) / TAU - days / 243., d / 110. - 1.);
                    p.pixel(x, y, light(shade, 0.95 - 0.7 * d / 219.));
                }
            }
        }
        let r = 219. * (6101.8 / 6051.8) * 52_f32.to_radians().cos();
        p.ring(C, C, r, ICE);
        p.line((C, C), (C + 219. * c, C + 219. * s), 1., GOLD);
        let (u, v) = (TAU * (days / 4. + days / 243.)).sin_cos();
        p.disc(C + v * r, C + u * r, 10., DARK);
        p.disc(C + v * r, C + u * r, 6., WHITE);
        return p;
    }
    let air = Aerostat::new(b);
    let fill = smooth((t - 73.) / 18.);
    let deploy = smooth((t - 36.) / 9.);
    let release = (t - 91.).max(0.);
    let k = 6.9;
    let r = air.diameter(fill.into()) as f32 * k * 0.5 * deploy;
    let cx = C - release * 42.;
    let y = 189. - release * 15. - deploy * 12.;
    let ship = 445. - (1. - deploy) * 164. + release.min(1.5).powi(2) * 18.
        - (release - 1.5).max(0.).powi(2) * 12.;
    for row in 0..512 {
        for x in 0..512 {
            let h = row as f32 / 512.;
            let cloud = a.color((x as f32 + t * 12.) / 512., h * 2. - 1.);
            let gas = blend([91, 47, 47], cloud, 0.27 + h * 0.75);
            p.pixel(x, row, gas);
        }
    }
    if release == 0. {
        for j in -2..=2 {
            p.line(
                (cx + r * j as f32 * 0.48, y),
                (C, ship - 12. * k),
                0.,
                WHITE,
            );
        }
    }
    for dy in -(r as i32)..=r as i32 {
        let span = (r * r - (dy * dy) as f32).sqrt() as i32;
        for dx in -span..=span {
            let u = dx as f32 / r.max(1.);
            let v = dy as f32 / r.max(1.);
            let z = (1. - u * u - v * v).max(0.).sqrt();
            let seam = (u.atan2(z) * 12.).cos();
            let cloth = if seam < -0.95 {
                [90, 108, 119]
            } else if v.abs() < 0.08 {
                GOLD
            } else {
                WHITE
            };
            p.pixel(
                cx as i32 + dx,
                y as i32 + dy,
                light(cloth, 0.52 + 0.45 * z - 0.29 * u - 0.33 * v + seam * 0.04),
            );
        }
    }
    rocket(
        &mut p,
        C,
        ship,
        2. * k,
        if release > 1.5 { 3. } else { 0. },
        t,
    );
    if (73.0..91.).contains(&t) {
        for (x, amount, ink) in [(55., 28. / 44., GOLD), (456., 16. / 44., ICE)] {
            p.line((x, 406.), (x, 406. - 240. * amount), 10., DARK);
            p.line((x, 406.), (x, 406. - 240. * amount * fill), 7., ink);
        }
    }
    p
}
