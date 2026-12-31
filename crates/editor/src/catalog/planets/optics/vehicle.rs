use super::super::mission::Aerostat;
use super::*;
use craft::{Pose, draw_stack};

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
    let mut p = Plate::new();
    let horizon = 368.;
    for y in 0..512 {
        let color = a.air.at(y as f32 / horizon).sky;
        for x in 0..512 {
            p.pixel(x, y, color);
        }
    }
    if a.air.at(1.).limb == 0. {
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
                let tint = if b.name == "Earth" {
                    blend([91, 145, 67], [185, 165, 109], (h - 2.) / 13.)
                } else {
                    b.tint
                };
                let color = blend(
                    light(tint, shade),
                    a.air.at(1.).sky,
                    a.air.at(1.).limb * z / 550.,
                );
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

fn scout(p: &mut Plate, x: f32, base: f32, k: f32, clearance: f32, t: f32) {
    let pt = |u: f32, h: f32| (x + u * k, base - k * h);
    let metal = [115, 137, 165];
    let shadow = [40, 54, 76];
    let copper = [246, 119, 38];
    if clearance > 0. {
        let len = 2.6 + 0.12 * (47. * t).sin();
        for n in 0..(len.min(clearance + 0.6) * k) as i32 {
            let frac = n as f32 / (len * k);
            let r = k * (0.29 + 0.25 * frac);
            let y = base - 0.6 * k + n as f32;
            for dx in -(r as i32)..=r as i32 {
                let edge = (dx as f32 / r).abs();
                if edge + frac * 0.8 < 1. {
                    p.pixel(
                        x as i32 + dx,
                        y as i32,
                        blend(WHITE, [76, 172, 255], edge * edge + frac * frac),
                    );
                }
            }
        }
        let dust = smooth(1. - clearance / 2.);
        let ground = base + k * clearance;
        for i in 0..80 {
            let f = (hash(i, 8) + t * 0.83).fract();
            let speed = hash(i, 11) * 64. + 23.;
            let dx = if i % 2 == 0 { -1. } else { 1. };
            let y = ground - 4. * f * (1. - f) * dust * hash(i, 5) * 28.;
            if dust > 0. {
                p.disc(
                    x + dx * (8. + f * speed),
                    y,
                    dust * (1. - f) * 2.,
                    blend(metal, WHITE, hash(i, 9)),
                );
            }
        }
    }
    for sign in [-1., 1.] {
        p.line(pt(sign * 0.47, 2.4), pt(sign * 1.7, 0.07), k * 0.13, shadow);
        p.line(pt(sign * 0.47, 2.4), pt(sign * 1.7, 0.07), k * 0.07, WHITE);
        p.line(
            pt(sign * 1.33, 0.78),
            pt(sign * 1.65, 0.18),
            k * 0.095,
            copper,
        );
        for j in -5..=5 {
            let dx = j as f32 / 5.;
            let h = (1. - dx * dx).sqrt();
            let u = sign * 1.02 + dx * 0.29;
            p.line(
                pt(u, 2.78 - h),
                pt(u, 2.78 + h),
                0.,
                light(copper, 0.56 + 0.5 * h - 0.28 * dx),
            );
        }
        for y in [2.26, 3.35] {
            p.line(pt(sign * 0.6, y), pt(sign * 1.31, y), 1., shadow);
        }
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
            0.79 - 0.30 * (h - 4.2)
        };
        let base_color = if h < 1.6 || (3.4..3.73).contains(&h) || h > 5.85 {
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
    for (dy, r, ink) in [
        (0., 0.38, shadow),
        (0., 0.26, [46, 126, 185]),
        (0.08, 0.17, ICE),
    ] {
        p.disc(x - 0.10 * k, base - (4.8 + dy) * k, k * r, ink);
    }
    for j in 0..4 {
        let y = 2. + 0.34 * j as f32;
        p.line(pt(-0.3, y), pt(0.24, y), 1., shadow);
    }
}

pub(super) fn surface(a: &mut Atlas, b: &Body, t: f32, settings: FlightSettings) -> Plate {
    let mut p = if let Some(bg) = &a.landscape {
        bg.clone()
    } else {
        let bg = landscape(a, b);
        a.landscape = Some(bg.clone());
        bg
    };
    let dt = (39. - t).max(0.);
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
    for side in [-1., 1.] {
        let x = C + side * 48.;
        p.line((x, ground), (x, ground - 6.), 2., DARK);
        p.disc(x, ground - 7., 3., if h > 0. { GOLD } else { ICE });
    }
    if t >= 39. {
        let fill = (t - 39.) / 7.;
        let supply = flight::Supply::for_body(b);
        if supply == flight::Supply::Ice {
            let depth = smooth(fill * 3.) * 32.;
            p.line((89., 314.), (89., ground + depth), 4., [141, 163, 183]);
            for i in 0..8 {
                let y = ground + depth - (i as f32 + (t * 3.).fract()) * 5.;
                p.line((81., y + 4.), (97., y), 1., GOLD);
            }
            p.line((89., 321.), (136., 321.), 3., WHITE);
            p.line((89., 321.), (62., ground), 2., WHITE);
        }
        // Separate cryogenic reservoirs. The two gauges use independent
        // capacities so each reaches its design load at the same instant.
        for (x, color) in [(140., GOLD), (178., ICE)] {
            p.line((x, ground - 81.), (x, ground - 14.), 15., WHITE);
            p.line((x, ground - 81.), (x, ground - 14.), 11., DARK);
            p.line((x, ground - 14.), (x, ground - 14. - 67. * fill), 8., color);
            p.line((x, ground - 9.), (x, ground + 14.), 2., [102, 132, 147]);
        }
        // The returning stack is pre-positioned on a second pad. The
        // scout stays where it landed and does not receive the fuel.
        let stack = flight::Stack::with_settings(b, settings);
        let x = 374.;
        let hull = stack.shape(false);
        let scale = (hull.length() as f32 * k).min(ground - 18.) / 318.;
        p.line(
            (140., ground + 14.),
            (x - 37., ground + 14.),
            2.,
            [102, 132, 147],
        );
        p.line(
            (x - 37., ground + 14.),
            (x - 37., ground - 89.),
            3.,
            [102, 132, 147],
        );
        for i in 0..4 {
            let y = ground - 23. - i as f32 * 20.;
            p.line(
                (x - 37., y),
                (x, y),
                1.,
                if i % 2 == 0 { ICE } else { GOLD },
            );
            p.disc(x - 36. + ((t * 1.25).fract() * 28.), y, 2., WHITE);
        }
        p.line((x - 35., ground), (x + 34., ground), 4., [42, 47, 63]);
        draw_stack(
            &mut p,
            stack,
            &hull,
            0.,
            Pose {
                x,
                y: ground - 318. * scale,
                tilt: 0.,
                scale,
            },
            t,
        );
    }
    scout(&mut p, C, ground - h * k, k, h, t);
    if t < 39. {
        hud::attitude(&mut p, std::f32::consts::FRAC_PI_2);
        hud::height_tape(&mut p, ground, k, h);
    }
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
            let fog = a.sky(
                &BODIES[2],
                theta + warp * 0.04,
                r / C * 2. - 1.,
                t,
                BODIES[2].tint,
            );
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

pub(super) fn venus(a: &Atlas, t: f32, settings: FlightSettings) -> Plate {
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
                    let shade = a.sky(
                        &BODIES[2],
                        v.atan2(u) / TAU - days / 243.,
                        d / 110. - 1.,
                        t,
                        BODIES[2].tint,
                    );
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
    if t >= 99. {
        return ascent(a, b, t, (t - 99.) / 11., settings);
    }
    let stack = flight::Stack::with_settings(b, settings);
    let air = Aerostat::from_stack(stack);
    let fill = flight::fraction(t.into(), 73., 91.);
    let deploy = smooth((t - 36.) / 9.);
    let release = (t - 97.).max(0.);
    let run = smooth(release / 2.);
    let k = 415. / air.length(1.) as f32;
    let rx = air.length(fill) as f32 * k * 0.5 * deploy;
    let ry = rx / 2.4;
    let cx = C - run * 205.;
    let y = 157. - run * 54. + 2. * t.sin();
    let cradle = y + ry + 61. * deploy;
    let dusk = smooth((t - 91.) / 6.);
    for row in 0..512 {
        let h = row as f32 / 512.;
        let glow = (1. - (h - 0.64).abs() * 1.7).max(0.);
        let shade = blend([49, 25, 48], [233, 103, 30], a.air.at(glow).path);
        for x in 0..512 {
            let cloud = a.sky(
                &BODIES[2],
                (x as f32 + t * 12.) / 1024.,
                h * 0.65 - 0.32,
                t,
                BODIES[2].tint,
            );
            let gas = blend([91, 47, 47], cloud, 0.27 + h * 0.75);
            p.pixel(
                x,
                row,
                blend(gas, light(shade, 0.3 + cloud[1] as f32 / 320.), dusk),
            );
        }
    }
    let rig = [58, 55, 64];
    for j in -3..=3 {
        let offset = j as f32 / 4.;
        p.line((cx + rx * offset, y), (cx + offset * 55., cradle), 0., rig);
    }
    for sign in [-1., 1.] {
        let fin = (cx - rx * 0.98, y + sign * ry * 0.96);
        for i in 0..26 {
            let f = i as f32 / 25.;
            p.line(
                (fin.0 + f * rx * 0.17, fin.1),
                (cx - rx * (1. - f * 0.38), y),
                1.,
                light(GOLD, 0.68 + 0.28 * f),
            );
        }
    }
    for dy in -(ry as i32)..=ry as i32 {
        let v = dy as f32 / ry.max(1.);
        let span = (rx * (1. - v * v).sqrt()) as i32;
        for dx in -span..=span {
            let u = dx as f32 / rx.max(1.);
            let z = (1. - u * u - v * v).max(0.).sqrt();
            let seam = (v.atan2(z) * 24.).cos();
            let cloth = if seam < -0.965 || (u.abs() - 0.72).abs() < 0.008 {
                [129, 137, 142]
            } else if v.abs() < 0.075 || u < -0.78 {
                GOLD
            } else {
                WHITE
            };
            let lit = (0.50 + 0.46 * z - 0.22 * u - 0.43 * v + seam * 0.035) * (1. - 0.45 * dusk);
            p.pixel(cx as i32 + dx, y as i32 + dy, light(cloth, lit));
        }
    }
    p.line((cx - 48., cradle), (cx + 48., cradle), 6., rig);
    for j in -3..=3 {
        let x = cx + j as f32 * 12.;
        p.line(
            (x - 5., cradle - 2.),
            (x + 3., cradle - 2.),
            2.,
            if j < 2 { GOLD } else { ICE },
        );
    }
    for sign in [-1., 1.] {
        let x = cx + sign * 52.;
        p.line((x, cradle), (x, cradle + 12.), 2., rig);
        p.line((x - 5., cradle + 12.), (x + 6., cradle + 12.), 4., WHITE);
        p.line((x - 7., cradle + 1.), (x - 7., cradle + 23.), 0., DARK);
    }
    let ship_top = if release > 0. {
        157. + 415. / 4.8 + 68. + run * 46.
    } else {
        cradle + 7.
    };
    let hull = stack.shape(true);
    draw_stack(
        &mut p,
        stack,
        &hull,
        0.,
        Pose {
            x: C + run * 69.,
            y: ship_top,
            tilt: 0.,
            scale: hull.length() as f32 * k / 318.,
        },
        t,
    );
    if (73.0..91.).contains(&t) {
        for (x, amount, ink) in [(55., 28. / 44., GOLD), (456., 16. / 44., ICE)] {
            p.line((x, 451.), (x, 451. - 240. * amount), 10., DARK);
            p.line((x, 451.), (x, 451. - 240. * amount * fill as f32), 7., ink);
        }
    }
    p
}

fn launch_pad(p: &mut Plate, progress: f32, start: f32, tower: bool) {
    let rise = smooth((progress - start) / 0.28);
    let base = 396. + rise * 370.;
    let rail = if tower { 249. } else { 74. };
    if base - rail > 512. {
        return;
    }
    let steel = [72, 89, 102];
    let x = 169.;
    for dx in [-12., 12.] {
        p.line((x + dx, base), (x + dx, base - rail), 3., steel);
        p.line((x + dx - 2., base), (x + dx - 2., base - rail), 0., WHITE);
    }
    for i in 0..(rail / 25.) as i32 {
        let y = base - i as f32 * 25.;
        p.line((x - 12., y), (x + 12., y - 25.), 1., steel);
        p.line((x + 12., y), (x - 12., y - 25.), 1., steel);
    }
    let retraction = smooth(progress / start);
    for f in [0.35, 0.88] {
        let y = base - rail * f;
        p.line((x - 16., y), (C - 18. - retraction * 49., y), 3., steel);
        p.line(
            (x - 16., y - 3.),
            (C - 18. - retraction * 49., y - 3.),
            1.,
            GOLD,
        );
    }
    p.disc(x - 12., base - rail, 4., [255, 80, 40]);
    p.line((127., base + 9.), (351., base + 9.), 10., steel);
    p.line((C - 22., base + 8.), (C + 22., base + 8.), 9., DARK);
}

pub(super) fn ascent(
    a: &Atlas,
    b: &Body,
    t: f32,
    progress: f32,
    settings: FlightSettings,
) -> Plate {
    let mut p = Plate::new();
    let stack = flight::Stack::with_settings(b, settings);
    let start = 0.1 / stack.count as f32;
    let climb = smooth((progress - start) * 1.8);
    let pitch = 1.48 * smooth((progress - 0.15) / 0.84);
    let sky = a.air.at(1.).sky;
    let horizon = 396. - climb * 62.;
    let rim = 22. * a.air.at(1.).limb;
    let ground = if b.name == "Earth" {
        [82, 134, 66]
    } else {
        b.tint
    };
    for y in 0..512 {
        let haze = blend(DARK, sky, (1. - climb) * (0.5 + y as f32 / 650.));
        for x in 0..512 {
            let d = y as f32 - horizon - (x as f32 - C).powi(2) * climb / 910.;
            let color = if d >= 0. {
                let u = (x as f32 - C) * 0.00087 + progress * 0.39;
                let v = 0.25 + (d * 0.003).sqrt();
                let land = a.sky(b, u, v, t, a.color(u, v));
                let shade = 0.94 - x as f32 * 0.00072;
                let surface = blend(ground, light(land, shade), climb);
                blend(
                    surface,
                    [164, 210, 239],
                    climb * rim / 22. * 0.68 * (1. - d / 45.).max(0.),
                )
            } else {
                blend(
                    haze,
                    [135, 208, 255],
                    climb * (1. + d / rim.max(1.)).max(0.).powi(2),
                )
            };
            p.pixel(x, y, color);
        }
    }
    if rim == 0. || climb > 0.9 {
        for i in 0..400 {
            let x = hash(i, 6) * 512.;
            let y = hash(i, 2) * 512.;
            if y < horizon {
                p.pixel(x as i32, y as i32, light(WHITE, 0.12 + hash(i, 4) * 0.45));
            }
        }
    }
    let burn = stack.burn(progress.into());
    let hull = stack.shape(b.name == "Venus");
    let mut remaining = 318.;
    for (index, &(length, _)) in hull.stages.iter().rev().take(burn.stage - 1).enumerate() {
        let fraction = if index + 2 == burn.stage {
            smooth(burn.progress as f32 / 0.4)
        } else {
            1.
        };
        remaining -= 318. * fraction * (length / hull.length()) as f32;
    }
    let lift = smooth((progress - start) / 0.18);
    let scale = 0.86 + lift * (318. / remaining - 1.) * 0.32;
    let offset = remaining * scale * 0.5;
    let y = if b.name == "Venus" {
        201.
    } else {
        259. - lift * 63.
    };
    let pose = Pose {
        x: C + offset * pitch.sin(),
        y: y - offset * pitch.cos(),
        tilt: pitch,
        scale,
    };
    if b.name != "Venus" {
        launch_pad(&mut p, progress, start, b.name == "Earth");
    }
    draw_stack(&mut p, stack, &hull, progress, pose, t);
    hud::attitude(&mut p, std::f32::consts::FRAC_PI_2 - pitch);
    hud::stages(&mut p, stack.count, &burn);
    p
}
