//! A repeating inward zoom, evaluated from the playhead without accumulating
//! floating-point error across loops. The last octave overlaps the next pass.
use e6_scene::{Aabb, Element, ElementId, ElementKind, Point, Size};

pub const SIZE: Size = Size::new(960., 640.);
pub const SOURCE: &str = "float d = mandelbrot(p.x,p.y,progress);
float band = 0.5 + 0.5*cos(d*45.0);
float lit = smoothstep(0.0,0.12,d);
return vec3(0.035 + lit*(0.14+band*0.82),0.055+lit*(0.54+band*0.21),0.15+lit*(0.7-band*0.59));";

pub fn scene() -> Vec<Element> {
    let b = Aabb::from_min_size(Point::ZERO, SIZE);
    let mut frame = Element::new(ElementId::from_raw(1), ElementKind::Frame, b, 0)
        .with_text("Mandelbrot · Endless zoom".into(), 20.);
    frame.script = format!("frame 1\nloop repeat\nshader 2 0 28000\n{SOURCE}\nend\n");
    vec![
        frame,
        Element::new(ElementId::from_raw(2), ElementKind::Rect, b, 0xff161d40),
    ]
}

fn escape(cx: f64, cy: f64) -> f32 {
    let q = (cx - 0.25).powi(2) + cy * cy;
    if q * (q + cx - 0.25) <= 0.25 * cy * cy || (cx + 1.).powi(2) + cy * cy <= 0.0625 {
        return 0.;
    }
    let (mut x, mut y) = (0., 0.);
    for n in 1..=192 {
        (x, y) = (x * x - y * y + cx, 2. * x * y + cy);
        let r = x * x + y * y;
        if r > 16. {
            let smooth = n as f64 + 1. - (0.5 * r.ln()).log2();
            return (smooth.max(1.).ln_1p() / 5.3) as f32;
        }
    }
    0.
}

pub(super) fn zoom(x: f32, y: f32, phase: f32) -> f32 {
    let u = phase.rem_euclid(1.);
    let layer = |t: f32| {
        let scale = 2_f64.powf(-18. * f64::from(t));
        let cx = -0.743643887037151 + scale * (0.043643887037151 + 1.12 * f64::from(x));
        let cy = 0.13182590420533 + scale * (1.12 * f64::from(y) - 0.13182590420533);
        escape(cx, cy)
    };
    let a = layer(u);
    if u < 0.92 {
        return a;
    }
    let v = (u - 0.92) / 0.08;
    a + (layer(u - 1.) - a) * v * v * (3. - 2. * v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_orbits_and_repeat_boundary() -> Result<(), String> {
        assert_eq!(escape(0., 0.), 0.);
        assert_eq!(escape(-1., 0.), 0.);
        assert!(escape(1., 1.) > 0.);
        assert_eq!(zoom(0.7, 0.3, 1.), zoom(0.7, 0.3, 0.));
        let board = scene();
        let clip = super::super::compile(&board[0].script)?;
        clip.check(Some(board[0].id), &board)?;
        Ok(())
    }
}
