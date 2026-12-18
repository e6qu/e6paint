//! Trace the sampled coverage boundary and propagate its distance inward.
use e6_scene::Pattern;

#[derive(Clone, Copy)]
struct Near {
    distance: f32,
    along: f32,
}

pub(super) fn opacity(
    mask: &[bool],
    [width, height]: [usize; 2],
    thickness: f32,
    pattern: Pattern,
) -> Vec<f32> {
    let stride = width + 1;
    let mut edges = vec![0u8; stride * (height + 1)];
    for (i, &inside) in mask.iter().enumerate() {
        if !inside {
            continue;
        }
        let (x, y) = (i % width, i / width);
        let corner = y * stride + x;
        if y == 0 || !mask[i - width] {
            edges[corner] |= 1;
        }
        if x + 1 == width || !mask[i + 1] {
            edges[corner + 1] |= 2;
        }
        if y + 1 == height || !mask[i + width] {
            edges[corner + stride + 1] |= 4;
        }
        if x == 0 || !mask[i - 1] {
            edges[corner + stride] |= 8;
        }
    }

    let mut nearest = vec![
        Near {
            distance: f32::INFINITY,
            along: 0.
        };
        mask.len()
    ];
    for start in 0..edges.len() {
        while edges[start] != 0 {
            let mut here = start;
            let mut direction = edges[here].trailing_zeros();
            let mut distance = 0.;
            loop {
                edges[here] &= !(1 << direction);
                let i = (here / stride) * width + here % stride;
                let (next, pixel) = match direction {
                    0 => (here + 1, i),
                    1 => (here + stride, i - 1),
                    2 => (here - 1, i - width - 1),
                    _ => (here - stride, i - width),
                };
                nearest[pixel] = Near {
                    distance: 1.,
                    along: distance,
                };
                distance += 1.;
                here = next;
                if here == start {
                    break;
                }
                let Some(next_dir) = [1, 0, 3, 2]
                    .map(|turn| (direction + turn) % 4)
                    .into_iter()
                    .find(|&dir| edges[here] & (1 << dir) != 0)
                else {
                    break;
                };
                direction = next_dir;
            }
        }
    }

    let mut propagate = |i: usize, candidates: [Option<usize>; 4]| {
        if !mask[i] {
            return;
        }
        for (j, step) in candidates
            .into_iter()
            .zip([1., 1., std::f32::consts::SQRT_2, std::f32::consts::SQRT_2])
            .filter_map(|(j, step)| j.map(|j| (j, step)))
        {
            let candidate = nearest[j];
            if candidate.distance + step < nearest[i].distance {
                nearest[i] = Near {
                    distance: candidate.distance + step,
                    along: candidate.along,
                };
            }
        }
    };
    for i in 0..mask.len() {
        let x = i % width;
        let above = i.checked_sub(width);
        propagate(
            i,
            [
                (x > 0).then(|| i - 1),
                above,
                above.filter(|_| x > 0).map(|j| j - 1),
                above.filter(|_| x + 1 < width).map(|j| j + 1),
            ],
        );
    }
    for i in (0..mask.len()).rev() {
        let x = i % width;
        let below = (i + width < mask.len()).then_some(i + width);
        propagate(
            i,
            [
                (x + 1 < width).then_some(i + 1),
                below,
                below.filter(|_| x > 0).map(|j| j - 1),
                below.filter(|_| x + 1 < width).map(|j| j + 1),
            ],
        );
    }
    nearest
        .into_iter()
        .map(|sample| {
            let along = sample.along / thickness;
            let on = match pattern {
                Pattern::Solid => true,
                Pattern::Dashed => along.rem_euclid(6.5) < 4.,
                Pattern::Dotted => along.rem_euclid(2.55) < 1.,
                Pattern::DashDot => {
                    let phase = along.rem_euclid(9.);
                    phase < 4. || (6. ..7.).contains(&phase)
                }
            };
            if on {
                (thickness + 1. - sample.distance).clamp(0., 1.)
            } else {
                0.
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_and_diagonally_touching_cells_keep_their_outline() {
        for bits in 0..512u16 {
            let mask = std::array::from_fn::<_, 9, _>(|i| bits & (1 << i) != 0);
            let stroke = opacity(&mask, [3, 3], 1., Pattern::Solid);
            for (i, (&inside, opacity)) in mask.iter().zip(stroke).enumerate() {
                let center = i == 4 && [1, 3, 5, 7].into_iter().all(|j| mask[j]);
                assert_eq!(opacity, if inside && !center { 1. } else { 0. });
            }
        }
    }
}
