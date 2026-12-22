// The reading of SVG pictures follows MyImageD.java, JSVGModel.java and ImageManager.java,
// upstream revision 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! SVG pictures of a document (`MyImageD(String)`). The picture is drawn
//! once at the size its file gives it; the original bytes are kept for a
//! save.

use image::RgbaImage;
use resvg::{tiny_skia, usvg, usvg::roxmltree};

/// Elements nested deeper are refused before the parser recurses into them.
const MAX_SVG_DEPTH: usize = 256;

/// Whether `bytes` hold an SVG document rather than a raster picture.
pub(super) fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    let text = head.strip_prefix(b"\xef\xbb\xbf").unwrap_or(head);
    let start = text
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(text.len());
    let text = &text[start..];
    (text.starts_with(b"<?xml") || text.starts_with(b"<!") || text.starts_with(b"<svg"))
        && head.windows(4).any(|w| w == b"<svg")
}

fn within_depth(node: roxmltree::Node<'_, '_>, remaining: usize) -> bool {
    remaining > 0
        && node
            .children()
            .filter(roxmltree::Node::is_element)
            .all(|child| within_depth(child, remaining - 1))
}

/// JSVGModel.setFill sets the root presentation attribute. A blanket pixel
/// tint would also recolour explicit child fills, strokes and gradients.
pub(super) fn button_source(bytes: &[u8], [r, g, b]: [u8; 3]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let document = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .ok()?;
    let root = document.root_element();
    let mut source = text.to_owned();
    let color = format!("#{r:02x}{g:02x}{b:02x}");
    if let Some(fill) = root.attribute_node("fill") {
        let range = fill.range_value();
        text.get(range.clone())?;
        source.replace_range(range, &color);
    } else {
        let start = root.range().start + 1;
        let end = text.get(start..)?.find([' ', '\t', '\n', '\r', '/', '>'])? + start;
        source.insert_str(end, &format!(" fill=\"{color}\""));
    }
    Some(source)
}

/// The pixels of an SVG picture at its own size. `reserve` charges the
/// picture against the memory and decode allowances before it is drawn.
pub(super) fn pixels(
    bytes: &[u8],
    reserve: &mut dyn FnMut(u32, u32, u64) -> Result<(), &'static str>,
) -> Result<RgbaImage, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let parsing = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document =
        roxmltree::Document::parse_with_options(text, parsing).map_err(|e| e.to_string())?;
    if !within_depth(document.root_element(), MAX_SVG_DEPTH) {
        return Err("the SVG picture is nested too deeply".into());
    }
    let options = usvg::Options {
        // a file of the document must not read other files
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_xmltree(&document, &options).map_err(|e| e.to_string())?;
    // MyImageD truncates the width and rounds the height
    let size = tree.size();
    let width = (size.width().floor() as u32).max(1);
    let height = ((size.height() + 0.5).floor() as u32).max(1);
    let rgba_bytes = (u64::from(width) * u64::from(height)).saturating_mul(4);
    reserve(width, height, rgba_bytes)?;
    let mut pixmap =
        tiny_skia::Pixmap::new(width, height).ok_or("the SVG picture has no pixels")?;
    let scale = tiny_skia::Transform::from_scale(
        width as f32 / size.width(),
        height as f32 / size.height(),
    );
    resvg::render(&tree, scale, &mut pixmap.as_mut());
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    RgbaImage::from_raw(width, height, rgba).ok_or_else(|| "invalid SVG pixels".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_documents_are_told_from_rasters() {
        assert!(is_svg(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"));
        assert!(is_svg(b"\xef\xbb\xbf  <?xml version=\"1.0\"?>\n<svg/>"));
        assert!(!is_svg(b"\x89PNG\r\n\x1a\n"));
        assert!(!is_svg(b"<html></html>"));
    }

    #[test]
    fn svg_pictures_are_drawn_at_their_own_size_without_texts_or_files() {
        let picture = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12.7 6.6">
            <rect width="6" height="6.6" fill="#ff0000"/>
            <rect x="6" width="6.7" height="6.6" fill="#0000ff" fill-opacity="0.5"/>
            <image href="/etc/passwd" width="12" height="6"/>
            <text x="1" y="5">label</text>
        </svg>"##;
        let mut charged = None;
        let image = pixels(picture, &mut |w, h, bytes| {
            charged = Some((w, h, bytes));
            Ok(())
        })
        .unwrap();
        assert_eq!(charged, Some((12, 7, 12 * 7 * 4)));
        assert_eq!(image.dimensions(), (12, 7));
        assert_eq!(image.get_pixel(1, 3).0, [255, 0, 0, 255]);
        let blue = image.get_pixel(10, 3).0;
        assert_eq!([blue[0], blue[1], blue[2]], [0, 0, 255]);
        assert!((126..=129).contains(&blue[3]), "{blue:?}");
        let refused = pixels(picture, &mut |_, _, _| Err("over budget"));
        assert_eq!(refused.unwrap_err(), "over budget");
        let deep = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\">{}{}</svg>",
            "<g data-name='/> '>".repeat(MAX_SVG_DEPTH),
            "</g>".repeat(MAX_SVG_DEPTH)
        );
        assert_eq!(
            pixels(deep.as_bytes(), &mut |_, _, _| Ok(())).unwrap_err(),
            "the SVG picture is nested too deeply"
        );
    }
}

#[test]
fn button_svg_replaces_only_the_root_fill_and_preserves_the_archive() {
    for root in ["", " fill='#f00'", " fill = \"none\""] {
        let bytes = format!(r##"<?xml version="1.0"?><!-- <svg/> --><svg xmlns="http://www.w3.org/2000/svg" width="4" height="1"{root}>
        <rect width="1" height="1"/>
        <rect x="1" width="1" height="1" fill="#ff0000"/>
        <rect x="2" width="1" height="1" fill="none"/>
        <g fill="#00ff00"><rect x="3" width="1" height="1"/></g>
        </svg>"##).into_bytes();
        let asset = super::RasterAsset::decode(bytes.clone()).unwrap();
        let original = asset.rgba().to_vec();
        for [r, g, b] in [[7, 45, 199], [234, 19, 33]] {
            let rgba = asset.button_svg_pixels([r, g, b]).unwrap();
            assert_eq!(
                rgba,
                [r, g, b, 255, 255, 0, 0, 255, 0, 0, 0, 0, 0, 255, 0, 255]
            );
        }
        assert_eq!(asset.bytes(), bytes);
        assert_eq!(asset.rgba(), original);
    }
}
