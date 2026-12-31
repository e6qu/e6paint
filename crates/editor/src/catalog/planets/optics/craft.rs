//! Rotate the sampling plane into vehicle coordinates before rasterizing.
//! Narrow features then stay connected at any pitch or camera scale.
use super::*;

const ORANGE: Ink = [240, 110, 31];
const TILE: Ink = [42, 57, 79];
const ALLOY: Ink = [161, 178, 192];

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub x: f32,
    pub y: f32,
    pub tilt: f32,
    pub scale: f32,
}

impl Pose {
    fn point(self, u: f32, v: f32) -> (f32, f32) {
        let (s, c) = self.tilt.sin_cos();
        (
            self.x + self.scale * (u * c - v * s),
            self.y + self.scale * (u * s + v * c),
        )
    }

    fn raster(
        self,
        p: &mut Plate,
        half: f32,
        front: f32,
        back: f32,
        paint: impl Fn(f32, f32) -> Option<(Ink, f32)>,
    ) {
        let (s, c) = self.tilt.sin_cos();
        let mid = self.point(0., (front + back) * 0.5);
        let len = (back - front) * 0.5;
        let w = self.scale * (half * c.abs() + len * s.abs()) + 1.;
        let h = self.scale * (half * s.abs() + len * c.abs()) + 1.;
        for y in (mid.1 - h).max(0.) as usize..(mid.1 + h).ceil().min(N as f32) as usize {
            for x in (mid.0 - w).max(0.) as usize..(mid.0 + w).ceil().min(N as f32) as usize {
                let (dx, dy) = (x as f32 - self.x, y as f32 - self.y);
                let u = (dx * c + dy * s) / self.scale;
                let v = (dy * c - dx * s) / self.scale;
                if v < front || v >= back || u.abs() > half {
                    continue;
                }
                if let Some((ink, alpha)) = paint(u, v) {
                    let i = (y * N + x) * 4;
                    let old = [p.0[i], p.0[i + 1], p.0[i + 2]];
                    p.pixel(x as i32, y as i32, blend(old, ink, alpha));
                }
            }
        }
    }

    // Diffuse key light from port, cool reflected light from the limb
    // and a narrow highlight along the curved tank wall.
    fn metal(self, u: f32, r: f32, albedo: Ink) -> Option<(Ink, f32)> {
        let alpha = (r - u.abs()) * self.scale + 0.5;
        if alpha <= 0. {
            return None;
        }
        let x = (u / r.max(0.01)).clamp(-1., 1.);
        let z = (1. - x * x).sqrt();
        let key = (0.79 * z - 0.61 * x).max(0.);
        let spec = (1. - (x + 0.46).abs() * 5.).max(0.).powi(3);
        let lit = light(albedo, 0.27 + 0.86 * key);
        let edge = blend(lit, [124, 191, 232], 0.56 * x.max(0.).powi(8));
        Some((blend(edge, WHITE, spec * 0.52), alpha))
    }

    fn plume(self, p: &mut Plate, base: f32, r: f32, t: f32, climb: f32) {
        let len = 117. + 6. * (t * 51.).sin();
        self.raster(p, r * 3.2, base, base + len, |u, v| {
            let f = (v - base) / len;
            let width = r * (0.62 + f * (0.24 + 2.25 * climb));
            let x = (u / width).abs();
            if x > 1.3 {
                return None;
            }
            let glow = (1. - x * 0.76).max(0.);
            let ripple = (1. - climb) * (f * 29. - t * 9.).cos() * 0.13;
            let heat = glow * (1. - f) * (1.6 + ripple);
            let edge = blend([255, 111, 28], [88, 127, 255], climb);
            let ink = blend(blend(edge, [107, 228, 255], heat), WHITE, heat * 2. - 0.73);
            Some((ink, heat * 1.52))
        });
    }
}

pub(super) fn draw_stack(
    p: &mut Plate,
    stack: flight::Stack,
    hull: &flight::Hull,
    progress: f32,
    pose: Pose,
    t: f32,
) {
    let burn = stack.burn(progress.into());
    let unit = 318. / hull.length() as f32;
    let mut v = hull.nose as f32 * unit;
    let radius = hull.diameter as f32 * unit / 2.;
    pose.raster(p, radius + 1., 0., v, |u, y| {
        let v = y * 56. / v;
        let u = u * 17. / radius;
        let r = 17. * (1. - (1. - v / 42.).max(0.).powi(2)).sqrt();
        let glass = ((u + 3.) / 8.).powi(2) + ((v - 30.) / 6.).powi(2);
        let ink = if glass < 0.7 {
            blend([23, 80, 150], ICE, (36. - v) / 12.)
        } else if glass < 1.6 || (45.0..51.).contains(&v) {
            TILE
        } else if !(8.0..=51.).contains(&v) {
            ORANGE
        } else {
            WHITE
        };
        pose.metal(u, r, ink)
    });
    for (j, &(length, diameter)) in hull.stages.iter().enumerate() {
        let height = length as f32 * unit;
        let r = diameter as f32 * unit / 2.;
        let number = stack.count - j;
        if number + 1 < burn.stage {
            continue;
        }
        let sep = if number < burn.stage {
            burn.progress as f32
        } else {
            0.
        };
        if sep > 0.62 {
            continue;
        }
        let stage = Pose {
            x: pose.x - sep * 210.,
            y: pose.y + sep * 318.,
            tilt: pose.tilt + sep * 0.45,
            scale: pose.scale,
        };

        let skirt = number > burn.stage;
        stage.raster(p, r + 5., v, v + height, |u, y| {
            let height = 100.;
            let h = (y - v) * height / (length as f32 * unit);
            let aft = height - h;
            let side = u / r;
            if aft < 18. {
                if skirt {
                    return stage.metal(
                        u,
                        r + 4. * (1. - aft / 18.),
                        if aft > 15. { GOLD } else { TILE },
                    );
                }
                let radius = r * (0.28 + 0.48 * (1. - aft / 18.).sqrt());
                let wall = if aft < 2. {
                    ALLOY
                } else if aft > 13. {
                    ORANGE
                } else {
                    light(TILE, 0.75 + 0.5 * (aft * 2.7).cos().max(0.))
                };
                return stage.metal(u, radius, wall);
            }
            let check = ((side + 1.) * 3.) as i32 % 2 == 0;
            let ink = if h < 4. || aft < 25. {
                TILE
            } else if h < 7. || (aft - 27.).abs() < 1.5 {
                GOLD
            } else if h < 17. && check {
                TILE
            } else if (side - 0.55).abs() < 0.065 {
                ALLOY
            } else if (h - height * 0.46).abs() < 3. {
                TILE
            } else if h > height * 0.46 && aft > 32. {
                light(ORANGE, 0.94 + 0.08 * (side * 47.).cos())
            } else if (h - 24.).abs() < 1. {
                ALLOY
            } else {
                WHITE
            };
            let rib = if aft < 28. || h < 6. { 1.6 } else { 0. };
            stage.metal(u, r + rib, ink)
        });
        if burn.stage == number && burn.firing {
            stage.plume(p, v + height, r, t, progress);
        }
        v += height;
    }
}

/// A foreground portrait of the solar-powered transfer tug, separate
/// from the distance-scaled orbital markers.
pub(super) fn tug(p: &mut Plate, t: f32) {
    let pose = Pose {
        x: 202. + t * 7.,
        y: 224. - t * 6.,
        tilt: 0.93 + 0.12 * (t * 0.4).sin(),
        scale: 1.04,
    };
    let wing = 0.82 + 0.13 * (t * 0.68).cos();
    pose.raster(p, 177., 0., 168., |u, v| {
        let x = u.abs();
        if x > 19. && x < 43. && (v - 76.).abs() < 3. {
            return Some((ALLOY, 1.));
        }
        let row = (v - 76.) / wing;
        if (39.0..175.).contains(&x) && row.abs() < 29. {
            let f = (x - 39.) % 34.;
            let color = if !(1.5..32.5).contains(&f) || row.abs() > 27. {
                ALLOY
            } else if f % 8.5 < 0.9 || (row + 27.) % 9. < 0.9 {
                [72, 135, 210]
            } else {
                blend([15, 27, 83], [40, 93, 191], 0.54 + row * 0.012)
            };
            return Some((color, 1.));
        }
        if v < 10. {
            return pose.metal(u, 12., if v < 4. { ALLOY } else { TILE });
        }
        if v < 42. {
            let r = 13. + (v - 10.) * 0.45;
            let glass = ((u + 4.) / 13.).powi(2) + ((v - 26.) / 7.).powi(2);
            return pose.metal(
                u,
                r,
                if glass < 0.74 {
                    ICE
                } else if glass < 1.35 || v > 37. {
                    TILE
                } else {
                    WHITE
                },
            );
        }
        if v > 142. {
            return pose.metal(
                u,
                7. + (v - 142.) * 0.56,
                if v > 165. { ALLOY } else { TILE },
            );
        }
        let side = (u.abs() - 24.) / 8.;
        if side.abs() < 1. && (89.0..137.).contains(&v) {
            let r = 8. * (1. - ((v - 113.) / 24.).powi(6)).sqrt();
            return pose.metal(
                side * 8.,
                r,
                if (v - 113.).abs() < 3. { TILE } else { WHITE },
            );
        }
        let ink = if (46.0..56.).contains(&v) || (81.0..87.).contains(&v) || v > 136. {
            TILE
        } else if v > 87. {
            ORANGE
        } else {
            WHITE
        };
        pose.metal(u, 23., ink)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilted_hull_has_no_holes_along_the_centreline() {
        let stack = flight::Stack::ascent(&BODIES[0]);
        for angle in [0., 0.38, 0.78, 1.14, 1.48] {
            let pose = Pose {
                x: 383.,
                y: 91.,
                tilt: angle,
                scale: 1.13,
            };
            let mut p = Plate::new();
            draw_stack(&mut p, stack, &stack.shape(false), 0., pose, 52.);
            for j in 3..317 {
                let (x, y) = pose.point(0., j as f32);
                let i = (y.round() as usize * N + x.round() as usize) * 4;
                assert_ne!(
                    p.0[i..i + 3],
                    DARK,
                    "unpainted hull at {j} and pitch {angle}"
                );
            }
        }
    }
}
