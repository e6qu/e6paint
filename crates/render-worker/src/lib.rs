//! Render or package artwork without blocking the browser's main thread.

use wasm_bindgen::prelude::*;

/// Rasterize an exported-board SVG into PNG bytes at the given scale.
#[wasm_bindgen]
pub fn rasterize_svg_png(svg: &str, scale: u32) -> Result<Vec<u8>, JsValue> {
    e6_render::rasterize_svg_png(svg, scale).map_err(|err| JsValue::from_str(&err))
}

#[wasm_bindgen]
pub fn render_artwork(
    format: &str,
    pages: js_sys::Array,
    scale: u32,
    duration: u32,
    interval: u32,
    repeat: bool,
) -> Result<Vec<u8>, JsValue> {
    let pages: Vec<_> = pages
        .iter()
        .map(|page| page.as_string().ok_or("Expected SVG artwork"))
        .collect::<Result<_, _>>()
        .map_err(JsValue::from_str)?;
    let result = match (format, pages.as_slice()) {
        ("gif", _) => e6_render::animated_gif::encode(&pages, scale, duration, interval, repeat),
        ("png", [svg]) => e6_render::rasterize_svg_png(svg, scale),
        ("pdf", _) => e6_render::artwork::pages_pdf(&pages, scale),
        ("png_zip", _) => e6_render::artwork::slides_zip(&pages, scale),
        _ => Err("Invalid artwork format or page count".into()),
    };
    result.map_err(|error| JsValue::from_str(&error))
}
