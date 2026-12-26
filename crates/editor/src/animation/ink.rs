//! Stroke shaders use a padded, local alpha field. The padding belongs to the
//! render copy only, so attaching glow never moves a handle or changes hit tests.
use e6_scene::{Aabb, Element, Point, Size};

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub radius: f32,
    pub source: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "fire",
        name: "Fire writing",
        radius: 36.,
        source: FIRE,
    },
    Preset {
        id: "glow",
        name: "Cyan glow",
        radius: 28.,
        source: GLOW,
    },
    Preset {
        id: "neon",
        name: "Neon pulse",
        radius: 25.,
        source: NEON,
    },
    Preset {
        id: "electric",
        name: "Electric arc",
        radius: 19.,
        source: ELECTRIC,
    },
    Preset {
        id: "aurora",
        name: "Aurora",
        radius: 32.,
        source: AURORA,
    },
];

pub fn bounds(e: &Element) -> Aabb {
    let halo = e.appearance.as_ref().and_then(|a| a.halo).unwrap_or(0.);
    let pad = halo + 0.5 * e.stroke_width.max(1.) + 1.;
    let b = e.bounds;
    Aabb::from_min_size(
        Point::new(b.min.x - pad, b.min.y - pad),
        Size::new(b.size().width + 2. * pad, b.size().height + 2. * pad),
    )
}

pub(super) fn paths(e: &Element) -> Vec<Vec<Point>> {
    let origin = e.bounds.min;
    let local = |p: Point| Point::new(p.x - origin.x, p.y - origin.y);
    if e.is_ink_path() {
        return vec![e.path().iter().copied().map(local).collect()];
    }
    let Some(a) = &e.appearance else {
        return Vec::new();
    };
    crate::contours::rings(a.coverage(e.diagram.form, e.bounds.size()))
        .into_iter()
        .map(|ring| {
            let mut path = ring
                .into_iter()
                .map(|[x, y]| local(e.contour_point(Point::new(x as f32, y as f32))))
                .collect::<Vec<_>>();
            if let Some(first) = path.first().copied() {
                path.push(first);
            }
            path
        })
        .collect()
}

/// Stamp centerlines onto a pixel grid, then extend the nearest distance in
/// two sweeps. Work stays proportional to raster size plus path length.
pub(super) fn mask(
    paths: &[Vec<Point>],
    dims: [usize; 2],
    size: Size,
    width: f32,
    radius: f32,
) -> Vec<u8> {
    let [w, h] = dims;
    let scale = (w as f32 / size.width).min(h as f32 / size.height);
    let half = width.max(1.) * 0.5;
    let pad = radius + half + 1.;
    let center = |p: Point| {
        (
            (p.x + pad) * w as f32 / size.width - 0.5,
            (p.y + pad) * h as f32 / size.height - 0.5,
        )
    };
    let mut d = vec![f32::INFINITY; w * h];
    for points in paths {
        for p in points.windows(2) {
            let (x, y) = center(p[0]);
            let (u, v) = center(p[1]);
            let (dx, dy) = (u - x, v - y);
            let steps = (dx.abs().max(dy.abs()) * 2.).ceil().clamp(1., 1536.) as usize;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                let (px, py) = (x + dx * t, y + dy * t);
                let (i, j) = (px.round() as usize, py.round() as usize);
                if i < w && j < h {
                    let n = j * w + i;
                    d[n] = d[n].min((px - i as f32).hypot(py - j as f32));
                }
            }
        }
    }
    for _ in 0..2 {
        for i in 0..d.len() {
            let mut r = d[i];
            if i % w > 0 {
                r = r.min(d[i - 1] + 1.);
            }
            if i >= w {
                r = r.min(d[i - w] + 1.);
                if i % w > 0 {
                    r = r.min(d[i - w - 1] + std::f32::consts::SQRT_2);
                }
                if i % w + 1 < w {
                    r = r.min(d[i - w + 1] + std::f32::consts::SQRT_2);
                }
            }
            d[i] = r;
        }
        d.reverse();
    }
    d.into_iter()
        .map(|dist| {
            let alpha = if radius == 0. {
                (half * scale + 0.5 - dist).clamp(0., 1.)
            } else {
                1. - ((dist / scale - half) / radius).clamp(0., 1.)
            };
            (alpha * 255.).round() as u8
        })
        .collect()
}

const FIRE: &str = "float heat = input.a;
float drift = fbm(p.x * 6.0, uv.y * 5.0 - time * 1.9);
float eddy = fbm(p.x * 23.0 + drift * 2.7, uv.y * 11.0 - time * 4.0);
float flame = smoothstep(0.13, 0.97, heat + (eddy - 0.5) * 0.85 + (drift - 0.5) * 0.45);
return vec4(1.0, flame * flame, 0.52 * pow(flame, 6.0), heat * smoothstep(0.03, 0.46, flame + 0.1 * heat));";

const GLOW: &str = "float a = input.a;
float core = pow(a, 9.0);
return vec4(0.08 + core * 0.88, 0.78 + core * 0.22, 1.0, a * a);";

const NEON: &str = "float pulse = 0.76 + 0.24 * sin(time * 4.0);
float a = input.a;
return vec4(1.0, pow(a, 6.0), 0.74, a * pulse);";

const ELECTRIC: &str = "float spark = sin(uv.x * 82.0 + cos(uv.y * 40.0 + time * 11.0) * 4.0);
float a = input.a;
return vec4(0.42 + a * 0.58, 0.25 + a * 0.75, 1.0, a * smoothstep(0.05, 0.76, a + 0.29 * spark));";

const AURORA: &str = "float wave = 0.5 + 0.5 * sin(uv.x * 12.0 + uv.y * 5.0 - time * 2.0);
float a = input.a;
return vec4(0.64 * wave, 1.0 - 0.71 * wave, 0.9, a * a);";
