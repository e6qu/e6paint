//! Telephoto study. The solar diameter follows mean orbital distance.
//! Atmospheric colours, exposure and rate of setting are illustrative.
use super::super::mission::AU;
use super::*;

pub(super) fn view(a: &Atlas, b: &Body, t: f32) -> Plate {
    let mut p = Plate::new();
    let phase = (t - 46.) / if b.name == "Mars" { 3. } else { 6. };
    let (zenith, sky, halo) = match b.name {
        "Earth" => ([23, 43, 91], [255, 109, 55], [255, 218, 101]),
        "Mars" => ([105, 71, 66], [210, 152, 117], [96, 184, 255]),
        "Titan" => ([96, 46, 16], [242, 125, 31], [255, 193, 89]),
        "Triton" | "Pluto" => ([2, 5, 14], [52, 94, 152], [187, 224, 255]),
        _ => ([1, 2, 6], [4, 7, 17], [220, 236, 255]),
    };
    let f = 5300.;
    let r = f * (695700. / (b.system.au * AU)).asin().tan() as f32;
    let (sx, sy) = (296. - phase * 62., 170. + phase * 240.);
    let fade = smooth((333. + r - sy) / (r + 40.));
    let diffuse = b.name == "Titan";
    let dust = matches!(b.name, "Earth" | "Titan" | "Mars");
    for y in 0..375 {
        let v = y as f32 / 320.;
        let base = blend(zenith, sky, a.air.at(v).path * a.air.at(1.).limb);
        for x in 0..512 {
            let d = ((x as f32 - sx).powi(2) + (y as f32 - sy).powi(2)).sqrt();
            let glow = if dust {
                1. / (1. + (d / 107.).powi(2))
            } else {
                1. / (1. + (d / (8. + r)).powi(2))
            };
            let mut color = light(
                blend(base, halo, glow * a.air.at(1.).limb),
                (0.29 + 0.71 * fade) * a.air.at(v).daylight,
            );
            if !diffuse {
                color = blend(color, light(WHITE, a.air.at(d / r).sun), r + 0.5 - d);
            }
            p.pixel(x, y, color);
        }
    }
    // Project successive ridgelines with a common reference elevation.
    // The local horizon is centred on the distant ridge.
    for (j, z) in [280., 205., 137., 76.].into_iter().enumerate() {
        let elevation = a.height(0., z);
        for x in 0..512 {
            let u = (x as f32 - C) * z / f;
            let step = 600. / N as f32;
            let grid = (u / step).floor() * step;
            let weight = smooth((u - grid) / step);
            let h =
                a.height(grid, z) * (1. - weight) + a.height(grid + step, z) * weight - elevation;
            let detail = [7, 19, 53, 137]
                .into_iter()
                .map(|n| {
                    let x = x as f32 * n as f32 / N as f32;
                    let seed = z as i32 + n + b.rank() as i32;
                    let k = smooth(x.fract());
                    (hash(x as i32, seed) * (1. - k) + hash(x as i32 + 1, seed) * k - 0.5) * 39.
                        / (n as f32).sqrt()
                })
                .sum::<f32>();
            let rim = (310. + j as f32 * 49. - 38. * (h * f / (38. * z)).tanh() + detail) as i32;
            let rock = blend(b.tint, sky, if dust { 0.6 } else { 0.05 });
            let tint = light(rock, (0.14 + 0.24 * fade) * (1. - j as f32 * 0.25));
            for y in rim..512 {
                let glint = (1. - (y - rim) as f32 / 5.).max(0.) * fade;
                p.pixel(
                    x,
                    y,
                    blend(light(tint, 0.84 + 0.16 * hash(x, y)), halo, glint * 0.45),
                );
            }
        }
    }
    p
}
