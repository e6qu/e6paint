//! Shared drawing defaults, object-space fill ramps and hatch parameters.
use crate::{FillStyle, Size};

pub const DEFAULT_INK: u32 = 0xFF1D_1D2B;
pub const DEFAULT_PEN: u32 = 0xFF1A_1A2E;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Across,
    Down,
    Radius,
}

pub struct Ramp {
    pub axis: Axis,
    pub stops: [(f32, u32); 5],
}

pub fn ramp(style: FillStyle, c: u32) -> Option<Ramp> {
    let [a, r, g, b] = c.to_be_bytes();
    let shade = |mix: f32| {
        let tint = |v: u8| {
            if mix < 0. {
                v as f32 * (1. + mix)
            } else {
                v as f32 + (255 - v) as f32 * mix
            }
        };
        u32::from_be_bytes([a, tint(r) as u8, tint(g) as u8, tint(b) as u8])
    };
    let opacity = |k: f32| u32::from_be_bytes([(a as f32 * k) as u8, r, g, b]);
    let (axis, stops) = match style {
        FillStyle::Cylinder => (
            Axis::Across,
            [
                (0., shade(-0.49)),
                (0.13, shade(-0.29)),
                (0.46, c),
                (0.69, shade(0.29)),
                (1., shade(-0.27)),
            ],
        ),
        FillStyle::Shade => (
            Axis::Down,
            [
                (0., shade(-0.55)),
                (0.32, shade(-0.29)),
                (0.56, c),
                (0.85, shade(0.29)),
                (1., shade(0.52)),
            ],
        ),
        FillStyle::Fade => (
            Axis::Down,
            [
                (0., c),
                (0.22, opacity(0.83)),
                (0.54, opacity(0.38)),
                (0.8, opacity(0.1)),
                (1., opacity(0.)),
            ],
        ),
        FillStyle::Glow => (
            Axis::Radius,
            [
                (0., c),
                (0.24, opacity(0.85)),
                (0.51, opacity(0.49)),
                (0.8, opacity(0.11)),
                (1., opacity(0.)),
            ],
        ),
        _ => return None,
    };
    Some(Ramp { axis, stops })
}

pub const HATCH_WIDTH: f32 = 1.3;

pub fn hatch_count(size: Size) -> u32 {
    ((size.width + size.height) / 12.).ceil().clamp(2., 256.) as u32
}

pub fn hatch_ink(color: u32, label: u32) -> u32 {
    let alpha = (color >> 24) * 44 / 255;
    (alpha << 24)
        | if label == 0xFFFF_FFFF {
            0xFF_FFFF
        } else {
            0x23_253A
        }
}
