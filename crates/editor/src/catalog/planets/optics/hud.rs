//! Flight instruments share the vehicle's attitude and burn sample.
use super::*;

const GRAPHITE: Ink = [29, 42, 59];
const STEEL: Ink = [133, 154, 174];
const LIME: Ink = [164, 242, 87];
const AMBER: Ink = [255, 176, 52];

/// Orthographic attitude sphere. The central sight is fixed to the nose.
/// Latitude is elevation above local horizontal, with no bank in the
/// two-dimensional pitch programme.
pub(super) fn attitude(p: &mut Plate, pitch: f32) {
    let (cx, cy) = (77., 432.);
    let (s, c) = pitch.sin_cos();
    p.disc(cx, cy + 3., 70., DARK);
    p.disc(cx, cy, 67., GRAPHITE);
    for dy in -65..=65 {
        for dx in -65..=65 {
            let (x, y) = (dx as f32, -(dy as f32));
            let r = x.hypot(y);
            if r > 65. {
                continue;
            }
            let col = if r > 52. {
                if r > 62. || (53.5..55.5).contains(&r) {
                    light(STEEL, 0.87 + (y - x) * 0.004)
                } else {
                    GRAPHITE
                }
            } else {
                let (u, v) = (x / 52., y / 52.);
                let z = (1. - u * u - v * v).max(0.).sqrt();
                let h = (v * c + z * s).clamp(-1., 1.);
                let longitude = u.atan2(z * c - v * s);
                let grid =
                    (h.asin() * 6.).sin().abs() < 0.065 || (longitude * 6.).sin().abs() < 0.065;
                let paint = if h > 0. {
                    blend([53, 175, 240], [13, 67, 163], h)
                } else {
                    blend([234, 138, 65], [135, 58, 27], -h)
                };
                let albedo = if h.abs() < 0.025 {
                    WHITE
                } else if grid {
                    blend(paint, WHITE, 0.52)
                } else {
                    paint
                };
                light(albedo, 0.57 + 0.54 * z - 0.18 * u)
            };
            p.pixel(cx as i32 + dx, cy as i32 + dy, col);
        }
    }
    for j in 0..36 {
        let (s, c) = (j as f32 * TAU / 36.).sin_cos();
        let k = if j % 3 == 0 { 56. } else { 60. };
        p.line(
            (cx + c * k, cy + s * k),
            (cx + c * 62., cy + s * 62.),
            0.,
            WHITE,
        );
    }
    for (r, ink) in [(2., DARK), (1., AMBER)] {
        for d in [-1., 1.] {
            p.line((cx + d * 26., cy), (cx + d * 13., cy), r, ink);
            p.line((cx + d * 13., cy), (cx + d * 6., cy + 6.), r, ink);
        }
        p.disc(cx, cy, r + 1., ink);
    }
}

/// One row per stage, bottom first. Unlit tanks have been discarded.
/// Depletion follows propellant flow, including the coast at cutoff.
pub(super) fn stages(p: &mut Plate, count: usize, burn: &flight::Burn) {
    for index in 1..=count {
        let y = 484. - (index - 1) as f32 * 30.;
        let active = index == burn.stage;
        let frame = if active { AMBER } else { STEEL };
        p.line((365., y), (487., y), 14., DARK);
        p.line(
            (365., y),
            (487., y),
            12.,
            if active { frame } else { GRAPHITE },
        );
        p.line((365., y), (487., y), 10., GRAPHITE);
        for i in 0..7 {
            let w = 2. + 0.66 * i as f32;
            p.line(
                (367. - w, y - 7. + i as f32),
                (367. + w, y - 7. + i as f32),
                0.,
                frame,
            );
        }
        if active && burn.firing {
            for i in -4..=4 {
                p.line((367. + i as f32, y + 2.), (367., y + 8.), 0., AMBER);
            }
        }
        let remaining = if active {
            burn.remaining
        } else if index > burn.stage {
            1.
        } else {
            0.
        };
        for j in 0..14 {
            let x = 383. + j as f32 * 8.;
            let color = if active { LIME } else { STEEL };
            let fill = (remaining as f32 * 14. - j as f32).clamp(0., 1.);
            p.line((x, y - 4.), (x, y + 4.), 3., blend(DARK, color, fill));
        }
    }
}

pub(super) fn height_tape(p: &mut Plate, ground: f32, k: f32, h: f32) {
    p.line((479., ground), (479., ground - 16. * k), 14., GRAPHITE);
    for n in 0..=16 {
        let y = ground - n as f32 * k;
        let d = if n % 4 == 0 { 10. } else { 4. };
        p.line((479. - d, y), (479. + d, y), 1., WHITE);
    }
    let y = ground - k * h;
    for n in 0..15 {
        let x = 448. + n as f32;
        let w = 8. - 0.5 * n as f32;
        p.line((x, y - w), (x, y + w), 0., AMBER);
    }
    p.line((462., y), (493., y), 2., AMBER);
}
