// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common-jre/src/main/java/org/geogebra/common/jre/io/MyXMLioJre.java
// source/shared/common/src/main/java/org/geogebra/common/main/App.java
// source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianView.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The thumbnail a saved file carries: a picture of the active view at most
//! 512 pixels wide and high.

use crate::gif_export::{area, ViewRenderer};
use geo_app_core::app::App;

/// `MyXMLio.THUMBNAIL_PIXELS_X` and `THUMBNAIL_PIXELS_Y`.
const THUMBNAIL_PIXELS: f64 = 512.0;

/// `MyXMLioJre.writeThumbnail`: the PNG file of the active view, or nothing
/// when the view has no size (the reference catches that error).
pub(crate) fn thumbnail(app: &mut App) -> Option<Vec<u8>> {
    // `App.getEuclidianViewExportImage` draws the active view
    app.follow_active_view();
    let (rect, _) = app.view?;
    let view = (rect.width(), rect.height());
    let area = area(app, view);
    // `App.getEuclidianViewExportImage`
    let scale = (THUMBNAIL_PIXELS / area.width as f64).min(THUMBNAIL_PIXELS / area.height as f64);
    // `EuclidianView.getExportImage`
    let width = (area.width as f64 * scale).floor();
    let height = (area.height as f64 * scale).floor();
    if !(1.0..=THUMBNAIL_PIXELS).contains(&width) || !(1.0..=THUMBNAIL_PIXELS).contains(&height) {
        return None;
    }
    let size = (width as usize, height as usize);
    let mut renderer = ViewRenderer::scaled(view, area, scale as f32, size);
    let pixels = &renderer.render(app).pixels;
    encode(size, pixels)
}

/// `ImageIO.write(image, "png", stream)` of an opaque picture.
fn encode((width, height): (usize, usize), pixels: &[[u8; 3]]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels.as_flattened()).ok()?;
    writer.finish().ok()?;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use crate::workbench::Workbench;
    use eframe::egui;
    use geo_app_core::app::App;

    fn entry_names(zip: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>) -> Vec<String> {
        (0..zip.len())
            .map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned())
            .collect()
    }

    fn shown(lines: &[&str], size: egui::Vec2) -> App {
        let mut wb = Workbench::default();
        for line in lines {
            wb.run_line(line).unwrap();
        }
        let ctx = egui::Context::default();
        let mut app = App::new(wb, None);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        for i in 0..3 {
            let input = crate::headless::raw_input(screen, f64::from(i), 0.016, Vec::new());
            let mut output = ctx.run_ui(input, |ui| crate::app::show(&mut app, ui));
            output.textures_delta.clear();
        }
        app
    }

    #[test]
    fn a_saved_file_carries_the_thumbnail_of_the_view() {
        let mut app = shown(
            &["A = (1, 1)", "c = Circle(A, 2)"],
            egui::vec2(1000.0, 700.0),
        );
        let (rect, _) = app.view.unwrap();
        let bytes =
            crate::app::saved_file_bytes(&mut app, std::path::Path::new("construction.ggb"))
                .unwrap();
        // the file opens as before
        let mut again = Workbench::default();
        again.load_bytes(&bytes, "saved.ggb").unwrap();
        assert_eq!(again.file_import_losses(), (0, 0));
        assert_eq!(again.construction().len(), app.wb.construction().len());
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let names = entry_names(&mut zip);
        // after the images, before the library, the defaults and the construction
        assert_eq!(
            names.first().map(String::as_str),
            Some("geogebra_thumbnail.png")
        );
        let mut png = Vec::new();
        std::io::Read::read_to_end(
            &mut zip.by_name("geogebra_thumbnail.png").unwrap(),
            &mut png,
        )
        .unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let reader = decoder.read_info().unwrap();
        let info = reader.info();
        // the longer side is 512 pixels, the other one keeps the proportion
        let scale = (512.0 / rect.width().floor()).min(512.0 / rect.height().floor());
        assert_eq!(info.width.max(info.height), 512);
        assert_eq!(info.width, (rect.width().floor() * scale).floor() as u32);
        assert_eq!(info.height, (rect.height().floor() * scale).floor() as u32);
        // the copy for the clipboard has none (`GgbAPI.getBase64()`)
        let copied = crate::app::file_bytes(&app).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(copied)).unwrap();
        assert!(!entry_names(&mut zip)
            .iter()
            .any(|name| name == "geogebra_thumbnail.png"));
    }

    #[test]
    fn a_thumbnail_shows_the_drawing() {
        let mut app = shown(
            &["A = (0, 0)", "c = Circle(A, 3)"],
            egui::vec2(600.0, 600.0),
        );
        let png = super::thumbnail(&mut app).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();
        // not a blank picture: the circle and the axes are dark on white
        let dark = pixels
            .chunks(3)
            .filter(|p| p.iter().all(|&c| c < 160))
            .count();
        assert!(dark > 100, "{dark}");
        assert!(pixels.chunks(3).any(|p| p == [255, 255, 255]));
    }
}
