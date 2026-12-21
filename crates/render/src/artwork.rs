//! Portable artwork formats built from the same world-space SVG as the editor.

use super::{raster_buffer, raster_tree, svg_document, xml_escape};
use e6_scene::{Aabb, Element};
use flate2::{Compression, write::ZlibEncoder};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

/// Crop artwork to the authored scene frame instead of fitting the contents.
pub fn scene_svg(elements: &[Element], title: &str, bounds: Aabb) -> Result<String, String> {
    if !bounds.size().is_positive() {
        return Err("The scene has no exportable area".into());
    }
    svg_document(elements, title, bounds, None, false, 0.)
}

/// Standalone HTML with inline SVG and its embedded assets.
pub fn embedded_html(svg: &str, title: &str) -> String {
    let title = xml_escape(title);
    let svg = svg.replace(">\n<", "><");
    format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title><style>body{{margin:0}}svg{{display:block;max-width:100%;height:auto}}</style><main>{svg}</main></html>"#
    )
}

/// Package PNGs in presentation order. The files are already compressed.
pub fn slides_zip(pages: &[String], scale: u32) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err("The presentation has no visible slides".into());
    }
    let digits = pages.len().to_string().len().max(3);
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (index, svg) in pages.iter().enumerate() {
        let png = super::rasterize_svg_png(svg, scale)?;
        archive
            .start_file(
                format!("slide-{:0digits$}.png", index + 1),
                SimpleFileOptions::default(),
            )
            .map_err(|error| error.to_string())?;
        archive.write_all(&png).map_err(|error| error.to_string())?;
    }
    Ok(archive
        .finish()
        .map_err(|error| error.to_string())?
        .into_inner())
}

/// Use one PDF page per SVG. Page dimensions follow the authored crop and
/// the rendered pixels preserve fills, images, strokes, and text appearance.
pub fn pages_pdf(pages: &[String], scale: u32) -> Result<Vec<u8>, String> {
    let count = i32::try_from(pages.len()).map_err(|error| error.to_string())?;
    if count == 0 {
        return Err("The PDF has no pages to export".into());
    }
    let mut pdf = Pdf::new();
    let mut refs = Ref::new(1);
    let catalog = refs.bump();
    let pages_id = refs.bump();
    pdf.catalog(catalog).pages(pages_id);
    let page_ids: Vec<_> = (0..count).map(|_| refs.bump()).collect();
    pdf.pages(pages_id)
        .kids(page_ids.iter().copied())
        .count(count);
    let name = Name(b"Artwork");

    for (svg, page_id) in pages.iter().zip(page_ids) {
        let tree = raster_tree(svg)?;
        let size = tree.size();
        let scale = scale as f32;
        let width = ((size.width() * scale) as u32).max(1);
        let height = ((size.height() * scale) as u32).max(1);
        let mut pixels = raster_buffer(width, height)?;
        pixels.fill(resvg::tiny_skia::Color::WHITE);
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixels.as_mut(),
        );
        let mut rgb = ZlibEncoder::new(Vec::new(), Compression::default());
        for row in pixels.data().chunks_exact(width as usize * 4) {
            let row: Vec<_> = row
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[r, g, b, _]| [r, g, b])
                .collect();
            rgb.write_all(&row).map_err(|error| error.to_string())?;
        }
        let rgb = rgb.finish().map_err(|error| error.to_string())?;

        let image_id = refs.bump();
        let content_id = refs.bump();
        let mut image = pdf.image_xobject(image_id, &rgb);
        image.filter(Filter::FlateDecode);
        image
            .width(i32::try_from(width).map_err(|error| error.to_string())?)
            .height(i32::try_from(height).map_err(|error| error.to_string())?)
            .bits_per_component(8);
        image.color_space().device_rgb();
        image.finish();

        let unit = 0.75_f32.min(14_400. / size.width().max(size.height()));
        let (w, h) = (size.width() * unit, size.height() * unit);
        let mut page = pdf.page(page_id);
        page.parent(pages_id)
            .media_box(Rect::new(0., 0., w, h))
            .contents(content_id);
        page.resources().x_objects().pair(name, image_id);
        page.finish();
        let mut content = Content::new();
        content.transform([w, 0., 0., h, 0., 0.]).x_object(name);
        pdf.stream(content_id, &content.finish());
    }
    Ok(pdf.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn slide(width: u32) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="60"><rect width="{width}" height="60" fill="red"/></svg>"#
        )
    }

    #[test]
    fn presentation_files_keep_the_authored_order_and_page_sizes()
    -> Result<(), Box<dyn std::error::Error>> {
        let pages = [slide(160), slide(80)];
        let mut zip = zip::ZipArchive::new(Cursor::new(slides_zip(&pages, 2)?))?;
        assert_eq!(zip.len(), 2);
        for (index, width) in [320, 160].into_iter().enumerate() {
            let mut file = zip.by_index(index)?;
            assert_eq!(file.name()?, format!("slide-{:03}.png", index + 1));
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            let png = resvg::tiny_skia::Pixmap::decode_png(&bytes)?;
            assert_eq!((png.width(), png.height()), (width, 120));
        }
        let pdf = pages_pdf(&pages, 2)?;
        assert!(pdf.starts_with(b"%PDF-"));
        let metadata = String::from_utf8_lossy(&pdf);
        assert!(metadata.contains("/Count 2"));
        let first = metadata
            .find("/MediaBox [0 0 120 45]")
            .ok_or("Missing page one")?;
        let second = metadata
            .find("/MediaBox [0 0 60 45]")
            .ok_or("Missing page two")?;
        assert!(first < second);
        Ok(())
    }
}
