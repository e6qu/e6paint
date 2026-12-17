//! A closed tank with two moving dye jets. Advance in normalized shader time
//! so even a ten-minute block has a bounded random-seek cost.
use std::sync::Arc;

const N: usize = 80;
const AREA: usize = N * N;
const STEPS: usize = 250;
const INTERVAL: usize = 25;
// The first two channels are velocities in cells per tick, then the dyes.
type Cell = [f32; 4];

#[derive(Default, Clone)]
pub(super) struct Tank {
    checkpoints: Vec<Arc<Vec<Cell>>>,
    last: Option<(usize, Arc<Vec<Cell>>)>,
}

impl Tank {
    pub(super) fn seek(&mut self, elapsed: u32, duration: u32) -> Arc<Vec<Cell>> {
        let target = elapsed as usize * STEPS / duration as usize;
        if self.checkpoints.is_empty() {
            let mut initial = vec![[0.; 4]; AREA];
            inject(&mut initial, 0.);
            self.checkpoints.push(Arc::new(initial));
        }
        let checkpoint = (target / INTERVAL).min(self.checkpoints.len() - 1);
        let mut tick = checkpoint * INTERVAL;
        let mut grid = self.checkpoints[checkpoint].clone();
        if let Some((at, cells)) = &self.last
            && (tick..=target).contains(at)
        {
            tick = *at;
            grid = cells.clone();
        }
        if tick < target {
            let mut scratch = Scratch::new();
            while tick < target {
                tick += 1;
                scratch.advance(Arc::make_mut(&mut grid), tick);
                if tick == self.checkpoints.len() * INTERVAL {
                    self.checkpoints.push(grid.clone());
                }
            }
        }
        self.last = Some((tick, grid.clone()));
        grid
    }
}

pub(super) fn sample(grid: &[Cell], u: f32, v: f32, channel: usize) -> f32 {
    let edge = (N - 1) as f32;
    interpolate(
        grid,
        u.clamp(0., 1.) * edge,
        v.clamp(0., 1.) * edge,
        channel,
    )
}

fn interpolate(grid: &[Cell], x: f32, y: f32, channel: usize) -> f32 {
    let i = (x as usize).min(N - 2);
    let j = (y as usize).min(N - 2);
    let dx = x - i as f32;
    let dy = y - j as f32;
    let row = |index: usize| {
        let a = grid[index][channel];
        a + dx * (grid[index + 1][channel] - a)
    };
    let k = j * N + i;
    let a = row(k);
    a + dy * (row(k + N) - a)
}

fn inject(grid: &mut [Cell], t: f32) {
    for dye in 0..2 {
        let dir = if dye == 0 { 1. } else { -1. };
        let phase = t * 0.078 + dye as f32 * 1.8;
        let x = 39.5 - dir * (28. + 2. * phase.cos());
        let y = 39.5 + dir * (8. + 12. * phase.sin());
        for j in y as usize - 5..=y as usize + 5 {
            for i in x as usize - 5..=x as usize + 5 {
                let r2 = (i as f32 - x).powi(2) + (j as f32 - y).powi(2);
                let weight = (1. - r2 / 19.).max(0.).powi(2);
                let cell = &mut grid[j * N + i];
                cell[0] += (dir * 2.7 - cell[0]) * weight;
                cell[1] += (dir * 1.65 * (phase * 1.7).cos() - cell[1]) * weight;
                cell[2 + dye] += (1. - cell[2 + dye]) * weight;
            }
        }
    }
}

struct Scratch {
    carried: Vec<Cell>,
    pressure: Vec<f32>,
    divergence: Vec<f32>,
    curl: Vec<f32>,
}

impl Scratch {
    fn new() -> Self {
        Self {
            carried: vec![[0.; 4]; AREA],
            pressure: vec![0.; AREA],
            divergence: vec![0.; AREA],
            curl: vec![0.; AREA],
        }
    }

    fn advance(&mut self, grid: &mut Vec<Cell>, tick: usize) {
        // Backtrace through the previous velocity field. Leave a stationary
        // one-cell border and fade old pigment so new eddies remain legible.
        for j in 1..N - 1 {
            for i in 1..N - 1 {
                let k = j * N + i;
                let x = (i as f32 - grid[k][0]).clamp(0., (N - 1) as f32);
                let y = (j as f32 - grid[k][1]).clamp(0., (N - 1) as f32);
                self.carried[k] = std::array::from_fn(|c| {
                    let loss = if c < 2 { 0.997 } else { 0.989 };
                    interpolate(grid, x, y, c) * loss
                });
            }
        }
        std::mem::swap(grid, &mut self.carried);
        inject(grid, tick as f32);
        self.confine(grid);
        self.project(grid);
    }

    // Bilinear advection smooths away small vortices. Apply a force along
    // the local rotation, perpendicular to the gradient of its magnitude.
    fn confine(&mut self, grid: &mut [Cell]) {
        let w = &mut self.curl;
        for j in 1..N - 1 {
            for k in j * N + 1..(j + 1) * N - 1 {
                w[k] = 0.5 * (grid[k + 1][1] - grid[k - 1][1] - grid[k + N][0] + grid[k - N][0]);
            }
        }
        for j in 1..N - 1 {
            for k in j * N + 1..(j + 1) * N - 1 {
                let dx = w[k + 1].abs() - w[k - 1].abs();
                let dy = w[k + N].abs() - w[k - N].abs();
                let force = 0.42 * w[k].clamp(-1., 1.) / (dx * dx + dy * dy + 0.00001).sqrt();
                grid[k][0] += force * dy;
                grid[k][1] -= force * dx;
            }
        }
    }

    fn project(&mut self, grid: &mut [Cell]) {
        let p = &mut self.pressure;
        // Restart pressure for every tick. A checkpoint needs only velocity
        // and dye, regardless of how the user reached this time.
        p.fill(0.);
        for j in 1..N - 1 {
            for k in j * N + 1..(j + 1) * N - 1 {
                self.divergence[k] =
                    0.5 * (grid[k + 1][0] - grid[k - 1][0] + grid[k + N][1] - grid[k - N][1]);
            }
        }
        for _ in 0..8 {
            for j in 1..N - 1 {
                for k in j * N + 1..(j + 1) * N - 1 {
                    p[k] = (p[k - 1] + p[k + 1] + p[k - N] + p[k + N] - self.divergence[k]) * 0.25;
                }
            }
        }
        for j in 1..N - 1 {
            for k in j * N + 1..(j + 1) * N - 1 {
                grid[k][0] -= 0.5 * (p[k + 1] - p[k - 1]);
                grid[k][1] -= 0.5 * (p[k + N] - p[k - N]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dye_moves_and_random_seeks_match_continuous_playback() {
        let mut tank = Tank::default();
        let initial = tank.seek(0, 10000);
        for t in (40..=2120).step_by(40) {
            tank.seek(t, 10000);
        }
        let seen = tank.seek(2120, 10000);
        for c in 2..4 {
            let spread = |cells: &[Cell]| cells.iter().filter(|v| v[c] > 0.05).count();
            assert!(spread(&seen) > 2 * spread(&initial));
        }
        assert!(seen.iter().flatten().all(|v| v.is_finite()));
        let last = tank.seek(10000, 10000);
        assert!(last.iter().flatten().all(|v| v.is_finite()));
        assert!(
            last.iter()
                .all(|c| (0.0..=1.0).contains(&c[2]) && (0.0..=1.0).contains(&c[3]))
        );
        assert_eq!(seen, tank.seek(2120, 10000));
        assert_eq!(seen, Tank::default().seek(4240, 20000));
        assert_eq!(initial, tank.seek(0, 10000));
    }
}
