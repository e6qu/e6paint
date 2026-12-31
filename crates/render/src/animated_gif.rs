//! Opaque scene frames, quantized only inside the rectangle that changed.
use super::{raster_buffer, raster_tree};
use gif::{DisposalMethod, Encoder, Frame, Repeat};
use resvg::tiny_skia::{Color, Transform};

pub fn encode(
    pages: &[String],
    width: u32,
    duration_ms: u32,
    interval_ms: u32,
    repeat: bool,
) -> Result<Vec<u8>, String> {
    if !(1..=2048).contains(&width)
        || !(20..=60000).contains(&duration_ms)
        || !(20..=duration_ms).contains(&interval_ms)
        || !interval_ms.is_multiple_of(10)
        || !duration_ms.is_multiple_of(10)
        || pages.len() != duration_ms.div_ceil(interval_ms) as usize
        || pages.len() > 600
    {
        return Err("Invalid GIF dimensions, frame count or timing".into());
    }
    let size = raster_tree(&pages[0])?.size();
    let height = (width as f32 * size.height() / size.width())
        .round()
        .max(1.) as u32;
    if height > 2048 || width * height * pages.len() as u32 > 120_000_000 {
        return Err("Reduce GIF dimensions or frame count".into());
    }
    let mut encoder =
        Encoder::new(Vec::new(), width as u16, height as u16, &[]).map_err(|e| e.to_string())?;
    if repeat {
        encoder
            .set_repeat(Repeat::Infinite)
            .map_err(|e| e.to_string())?;
    }
    let mut previous = None;
    let mut pending: Option<Frame<'static>> = None;
    for (i, page) in pages.iter().enumerate() {
        let tree = raster_tree(page)?;
        let mut pixels = raster_buffer(width, height)?;
        pixels.fill(Color::WHITE);
        resvg::render(
            &tree,
            Transform::from_scale(width as f32 / size.width(), height as f32 / size.height()),
            &mut pixels.as_mut(),
        );
        let delay = ((duration_ms - i as u32 * interval_ms).min(interval_ms) / 10) as u16;
        let (mut left, mut top, mut right, mut bottom) = (0, 0, width, height);
        if let Some(old) = previous.as_ref().map(resvg::tiny_skia::Pixmap::pixels) {
            (left, top, right, bottom) = (width, height, 0, 0);
            for (index, (a, b)) in old.iter().zip(pixels.pixels()).enumerate() {
                if a != b {
                    let x = index as u32 % width;
                    let y = index as u32 / width;
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x + 1);
                    bottom = bottom.max(y + 1);
                }
            }
            if right == 0 {
                pending.as_mut().ok_or("Missing GIF frame")?.delay += delay;
                continue;
            }
        }
        if let Some(frame) = pending.take() {
            encoder.write_frame(&frame).map_err(|e| e.to_string())?;
        }
        let mut rgb = Vec::with_capacity(((right - left) * (bottom - top) * 3) as usize);
        for y in top..bottom {
            for p in &pixels.pixels()[(y * width + left) as usize..(y * width + right) as usize] {
                rgb.extend([p.red(), p.green(), p.blue()]);
            }
        }
        let mut frame =
            Frame::from_rgb_speed((right - left) as u16, (bottom - top) as u16, &rgb, 10);
        frame.left = left as u16;
        frame.top = top as u16;
        frame.delay = delay;
        frame.dispose = DisposalMethod::Keep;
        pending = Some(frame);
        previous = Some(pixels);
    }
    encoder
        .write_frame(&pending.ok_or("Empty GIF")?)
        .map_err(|e| e.to_string())?;
    encoder.into_inner().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delta_frames_preserve_time_and_erase_old_pixels() -> Result<(), Box<dyn std::error::Error>> {
        let svg = |x| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect x="{x}" y="4" width="4" height="4"/></svg>"#
            )
        };
        let pages = [svg(5), svg(5), svg(9)];
        let bytes = encode(&pages, 80, 240, 100, true)?;
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut reader = options.read_info(bytes.as_slice())?;
        assert_eq!(
            (reader.width(), reader.height(), reader.repeat()),
            (80, 40, Repeat::Infinite)
        );
        assert_eq!(reader.read_next_frame()?.ok_or("first")?.delay, 20);
        let f = reader.read_next_frame()?.ok_or("delta")?;
        assert_eq!(
            (f.left, f.top, f.width, f.height, f.delay),
            (10, 8, 16, 8, 4)
        );
        assert_eq!(&f.buffer[..4], &[255; 4]);
        assert!(reader.read_next_frame()?.is_none());
        assert!(encode(&pages, 80, 240, 0, true).is_err());
        Ok(())
    }
}
