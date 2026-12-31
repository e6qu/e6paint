//! Cylindrical survey data. Single-disc archive observations never enter
//! the globe sampler. Coverage and processing are in docs/flight-images.md.
use super::*;

pub(super) fn data(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "Callisto" => include_bytes!("../maps/Callisto.jpg"),
        "Charon" => include_bytes!("../maps/Charon.jpg"),
        "Europa" => include_bytes!("../maps/Europa.jpg"),
        "Ganymede" => include_bytes!("../maps/Ganymede.jpg"),
        "Iapetus" => include_bytes!("../maps/Iapetus.jpg"),
        "Io" => include_bytes!("../maps/Io.jpg"),
        "Mars" => include_bytes!("../maps/Mars.jpg"),
        "Mercury" => include_bytes!("../maps/Mercury.jpg"),
        "Moon" => include_bytes!("../maps/Moon.jpg"),
        "Oberon" => include_bytes!("../maps/Oberon.jpg"),
        "Pluto" => include_bytes!("../maps/Pluto.jpg"),
        "Rhea" => include_bytes!("../maps/Rhea.jpg"),
        "Titania" => include_bytes!("../maps/Titania.jpg"),
        "Triton" => include_bytes!("../maps/Triton.jpg"),
        _ => return None,
    })
}

// The missing polar regions are contiguous along each meridian. Measure
// their boundary before projection so the transition spans several degrees,
// even where a mosaic cuts directly from black to sunlit terrain.
fn coverage(b: &Body, image: &ImageAsset) -> [(f32, f32); N] {
    let north = matches!(b.name, "Titania" | "Oberon" | "Triton" | "Io");
    let south = matches!(b.name, "Pluto" | "Charon" | "Io");
    std::array::from_fn(|x| {
        let observed = |y: &usize| {
            let i = (*y * N + x) * 4;
            image.rgba[i..i + 3].iter().any(|&v| v > 38)
        };
        let mut first = -32.;
        let mut last = 288.;
        if north {
            first = (0..256).find(observed).map_or(256., |n| n as f32);
        }
        if south {
            last = (0..256).rfind(observed).map_or(-1., |n| n as f32);
        }
        (first, last)
    })
}

pub(super) fn project(b: &Body, image: &ImageAsset, surface: &mut [Ink]) -> Result<(), String> {
    if image.width != 512 || image.height != 256 || image.rgba.len() != 512 * 256 * 4 {
        return Err(format!("Invalid cylindrical map dimensions for {}", b.name));
    }
    let edges = coverage(b, image);
    for (y, row) in surface.as_chunks_mut::<N>().0.iter_mut().enumerate() {
        // Atlas v is the sine of latitude. Source rows are equally spaced
        // in latitude. A half turn places the central meridian at longitude 0.
        let latitude = ((y as f32 + 0.5) / C - 1.).asin();
        let line = (latitude / TAU + 0.25) * N as f32 - 0.5;
        let lo = line.floor().clamp(0., 255.) as usize;
        let hi = (lo + 1).min(255);
        for (x, land) in row.iter_mut().enumerate() {
            let at = |r: usize| {
                let start = (r * N + (x + N / 2) % N) * 4;
                std::array::from_fn(|i| image.rgba[start + i])
            };
            let pixel = blend(at(lo), at(hi), line - lo as f32);
            let luma =
                (0.30 * pixel[0] as f32 + 0.59 * pixel[1] as f32 + 0.11 * pixel[2] as f32) / 255.;
            // Coverage masks in the Voyager and New Horizons products are
            // black. Model only the missing regions and feather the boundary.
            let weight = match b.name {
                "Io" | "Triton" | "Titania" | "Oberon" | "Charon" | "Pluto" => {
                    smooth((luma - 0.045) / 0.15)
                }
                "Callisto" => smooth((1. - luma) / 0.16),
                _ => 1.,
            };
            let mapped = match b.name {
                "Mercury" => light([190, 185, 180], luma * 1.52),
                "Moon" => light(pixel, 0.87),
                "Mars" | "Io" | "Triton" => pixel,
                "Charon" => light(
                    blend(b.tint, [186, 116, 92], smooth((-latitude - 0.8) * 3.)),
                    0.09 + luma * 1.34,
                ),
                "Pluto" => light(b.tint, 0.1 + 1.23 * luma),
                _ => light(b.tint, 0.09 + 1.34 * luma),
            };
            let (top, bottom) = edges[(x + N / 2) % N];
            let fade = smooth((line - top).min(bottom - line) / 24.);
            *land = blend(*land, mapped, weight * fade);
        }
    }
    Ok(())
}
