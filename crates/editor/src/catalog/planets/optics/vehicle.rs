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
        let stack = flight::Stack::ascent(b);
        let x = 374.;
        let scale = 0.43 * (stack.wet as f32 / 1600.).cbrt();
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
    if t >= 99. {
        return ascent(b, t, (t - 99.) / 11.);
    }
    let air = Aerostat::new(b);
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
        let shade = blend([49, 25, 48], [233, 103, 30], glow);
        for x in 0..512 {
            let cloud = a.color((x as f32 + t * 12.) / 512., h * 2. - 1.);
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
    let stack = flight::Stack::ascent(b);
    draw_stack(
        &mut p,
        stack,
        0.,
        Pose {
            x: C + run * 69.,
            y: ship_top,
            tilt: 0.,
            scale: 0.43,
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

// Vehicle-local coordinates run aft from the payload fairing. Keep the
// nozzle axis aligned with the stage even as the tracking camera pitches.
struct Pose {
    x: f32,
    y: f32,
    tilt: f32,
    scale: f32,
}
impl Pose {
    fn point(&self, u: f32, v: f32) -> (f32, f32) {
        let (s, c) = self.tilt.sin_cos();
        (
            self.x + self.scale * (u * c - v * s),
            self.y + self.scale * (u * s + v * c),
        )
    }
    fn band(&self, p: &mut Plate, v: f32, r: f32, ink: Ink) {
        let pt = |u| self.point(u, v);
        p.line(
            pt(-r),
            pt(r),
            if self.scale > 1. { 2. } else { 1. },
            light(ink, 0.4),
        );
        p.line(pt(-r * 0.93), pt(r * 0.68), 1., light(ink, 0.74));
        p.line(pt(-r * 0.74), pt(r * 0.19), 1., ink);
        p.line(pt(-r * 0.49), pt(-r * 0.26), 1., blend(ink, WHITE, 0.36));
    }
}

fn draw_stack(p: &mut Plate, stack: flight::Stack, progress: f32, pose: Pose, t: f32) {
    let burn = stack.burn(progress.into());
    let count = stack.count;
    let height = 262. / count as f32;
    let dark = [51, 63, 80];
    for j in 0..57 {
        let h = j as f32;
        let r = 17. * (1. - (1. - h / 56.).powi(2)).sqrt();
        pose.band(p, h, r, if (39..46).contains(&j) { dark } else { WHITE });
    }
    for j in 0..count {
        let number = count - j;
        if number + 1 < burn.stage {
            continue;
        }
        let sep = if number < burn.stage {
            burn.progress as f32
        } else {
            0.
        };
        if sep > 0.49 {
            continue;
        }
        let v = 56. + j as f32 * height;
        let r = 17. + j as f32 * 4.;
        let stage = Pose {
            x: pose.x - sep * 210.,
            y: pose.y + sep * 318.,
            tilt: pose.tilt + sep * 0.45,
            scale: pose.scale,
        };
        for n in 0..(height - 19.) as i32 {
            let h = n as f32;
            let col = if n < 6 || h > height - 28. {
                dark
            } else if n < 10 || (h - height * 0.57).abs() < 3. {
                GOLD
            } else if j > 0 && n % 19 == 0 {
                [168, 186, 197]
            } else {
                WHITE
            };
            stage.band(p, v + h, r, col);
        }
        let bell = v + height - 18.;
        if number > burn.stage {
            // The interstage skirt encloses the dormant upper engine.
            for n in -1..19 {
                stage.band(
                    p,
                    bell + n as f32,
                    r + (n + 1) as f32 * 0.2,
                    if n == 0 { GOLD } else { dark },
                );
            }
            continue;
        }
        for n in 0..18 {
            let k = n as f32 / 18.;
            stage.band(
                p,
                bell + n as f32,
                r * (0.29 + 0.48 * k.sqrt()),
                if n == 16 { GOLD } else { dark },
            );
        }
        if burn.stage == number && burn.firing {
            let len = 103. + 7. * (t * 65.).sin();
            for n in 0..len as i32 {
                let k = n as f32 / len;
                let radius = r * (0.64 + k * (0.55 + progress * 1.35));
                let at = |u| stage.point(u, bell + 18. + n as f32);
                let col = blend([155, 206, 255], DARK, k.sqrt());
                p.line(at(-radius), at(radius), 1., col);
                let core = radius * (1. - k).powi(2);
                p.line(at(-core), at(core), 1., blend(WHITE, col, k));
            }
        }
    }
}

pub(super) fn ascent(b: &Body, t: f32, progress: f32) -> Plate {
    let mut p = Plate::new();
    let stack = flight::Stack::ascent(b);
    let start = 0.1 / stack.count as f32;
    let climb = smooth((progress - start) * 1.8);
    let pitch = 1.48 * smooth((progress - 0.15) / 0.84);
    let sky = match b.name {
        "Earth" => [94, 166, 224],
        "Mars" => [212, 139, 92],
        "Venus" | "Titan" => [216, 139, 64],
        _ => DARK,
    };
    let horizon = 396. + climb * 74.;
    for y in 0..512 {
        let haze = blend(DARK, sky, (1. - climb) * (0.5 + y as f32 / 650.));
        for x in 0..512 {
            let d = y as f32 - horizon - (x as f32 - C).powi(2) * climb / 910.;
            let color = if d >= 0. {
                light(b.tint, 0.5 + 0.25 * hash(x / 4, y / 2))
            } else {
                blend(haze, b.tint, climb * (1. + d / 24.).max(0.))
            };
            p.pixel(x, y, color);
        }
    }
    if sky == DARK || climb > 0.9 {
        for i in 0..400 {
            let x = hash(i, 6) * 512.;
            let y = hash(i, 2) * 512.;
            if y < horizon {
                p.pixel(x as i32, y as i32, light(WHITE, 0.12 + hash(i, 4) * 0.45));
            }
        }
    }
    let burn = stack.burn(progress.into());
    let dropped = if burn.stage == 1 {
        0.
    } else {
        (burn.stage - 2) as f32 + smooth(burn.progress as f32 / 0.4)
    };
    let remaining = 318. - 262. * dropped / stack.count as f32;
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
    draw_stack(&mut p, stack, progress, pose, t);
    p
}
