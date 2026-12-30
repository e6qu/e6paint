//! A repeating inward zoom, evaluated from the playhead without accumulating
//! floating-point error across loops. The last segment overlaps the next pass.
use e6_scene::{Aabb, Element, ElementId, ElementKind, Point, Size};

pub const SIZE: Size = Size::new(960., 640.);
pub const SOURCE: &str = include_str!("mandelbrot.wgsl");
pub(super) const LEGACY: &str = "float d = mandelbrot(p.x,p.y,progress);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_is_source() -> Result<(), String> {
        let board = scene();
        let clip = super::super::compile(&board[0].script)?;
        clip.check(Some(board[0].id), &board)?;
        let older = board[0].script.replace(SOURCE, LEGACY);
        assert!(
            super::super::compile(&older)?
                .source()
                .contains("fn mandelbrot(")
        );
        Ok(())
    }
}
