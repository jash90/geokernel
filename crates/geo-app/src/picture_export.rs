// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdExportImage.java
// source/desktop/desktop/src/main/java/org/geogebra/desktop/plugin/GgbAPID.java
// source/desktop/desktop/src/main/java/org/geogebra/desktop/main/AppD.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The PNG pictures of a view that `ExportImage` asks for: drawn as the
//! animation export draws a frame, then written into a file or copied.

use crate::gif_export::{area, ViewRenderer};
use eframe::egui;
use geo_app_core::app::App;
use geo_app_core::workbench::{PictureRequest, PictureTarget};
use geo_kernel::kernel::image::MAX_DIMENSION;

/// Draws the pictures scripts asked for since the last frame.
pub(crate) fn serve(app: &mut App, ctx: &egui::Context) {
    for request in app.wb.take_picture_requests() {
        let result = picture(app, &request).and_then(|picture| match &request.target {
            PictureTarget::File(name) => write_picture(std::path::Path::new(name), &picture.png),
            PictureTarget::Clipboard => {
                ctx.copy_image(picture.image);
                Ok(())
            }
        });
        if let Err(error) = result {
            app.load_error = Some(format!("Nie można wyeksportować obrazu: {error}"));
        }
    }
}

/// A picture of a view, as pixels and as a PNG file.
pub(crate) struct Picture {
    pub image: egui::ColorImage,
    pub png: Vec<u8>,
}

/// Writes the picture beside `target` and moves it into place, refusing to
/// replace a file; `GifJob` writes its animation the same way.
fn write_picture(target: &std::path::Path, png: &[u8]) -> Result<(), String> {
    use std::io::Write;
    if target.exists() {
        return Err(format!("Plik już istnieje: {}", target.display()));
    }
    let mut part = target.as_os_str().to_owned();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part)
        .and_then(|mut file| file.write_all(png))
        .and_then(|()| {
            if target.exists() {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
            std::fs::rename(&part, target)
        });
    written.map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("{}: {e}", target.display())
    })
}

/// `EuclidianView.getExportImage` of the view the request names, at the
/// scale `CmdExportImage` works out.
pub(crate) fn picture(app: &mut App, request: &PictureRequest) -> Result<Picture, String> {
    app.turn_to(request.view);
    if let Some(camera) = app.take_script_view() {
        app.camera = Some(camera);
    }
    let result = draw(app, request);
    app.follow_active_view();
    result
}

fn draw(app: &mut App, request: &PictureRequest) -> Result<Picture, String> {
    let (rect, transform) = app.view.ok_or("Widok nie jest gotowy.")?;
    let view = (rect.width(), rect.height());
    let area = area(app, view);
    let (scale, dpi) =
        request.export_scale(area.width as f64, area.height as f64, transform.xscale());
    let width = (area.width as f64 * scale).floor();
    let height = (area.height as f64 * scale).floor();
    let limit = f64::from(MAX_DIMENSION);
    if !(1.0..=limit).contains(&width) || !(1.0..=limit).contains(&height) {
        // `ImageErrorAB`
        return Err(format!(
            "obraz {width} × {height} pikseli jest za duży albo pusty"
        ));
    }
    let size = (width as usize, height as usize);
    let mut renderer = ViewRenderer::scaled(view, area, scale as f32, size);
    renderer.background = !request.transparent;
    let over_white = renderer.render_on(app, [255; 3]).pixels.clone();
    let pixels: Vec<[u8; 4]> = if request.transparent {
        // Drawn over white and over black, a pixel shows how much of the
        // background comes through.
        let over_black = &renderer.render_on(app, [0; 3]).pixels;
        over_white
            .iter()
            .zip(over_black)
            .map(|(white, black)| unblend(*white, *black))
            .collect()
    } else {
        over_white.iter().map(|&[r, g, b]| [r, g, b, 255]).collect()
    };
    let pixels = match request.target {
        PictureTarget::File(_) if request.grayscale => pixels.into_iter().map(grey).collect(),
        _ => pixels,
    };
    // `writePNGtoFile` writes 72 dpi when none is given
    let dpi = if dpi > 0 { dpi } else { 72 };
    let png = encode(size, &pixels, dpi)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([size.0, size.1], pixels.as_flattened());
    Ok(Picture { image, png })
}

/// The colour and the opacity of a pixel drawn over white and over black.
fn unblend(white: [u8; 3], black: [u8; 3]) -> [u8; 4] {
    let alpha = (0..3)
        .map(|k| 255 - i32::from(white[k]) + i32::from(black[k]))
        .sum::<i32>()
        / 3;
    let alpha = alpha.clamp(0, 255);
    if alpha == 0 {
        return [0; 4];
    }
    let channel = |k: usize| ((i32::from(black[k]) * 255 + alpha / 2) / alpha).min(255) as u8;
    [channel(0), channel(1), channel(2), alpha as u8]
}

/// `GBufferedImageD.convertToGrayscale`: the luminance of the colour.
fn grey([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    let y = (0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b)).round() as u8;
    [y, y, y, a]
}

/// The PNG file of the pixels, with the resolution `MyImageIO.write` puts
/// in it.
fn encode(
    (width, height): (usize, usize),
    pixels: &[[u8; 4]],
    dpi: i32,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // dots per inch as dots per metre
    let per_metre = (f64::from(dpi) / 0.0254).round() as u32;
    encoder.set_pixel_dims(Some(png::PixelDimensions {
        xppu: per_metre,
        yppu: per_metre,
        unit: png::Unit::Meter,
    }));
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(pixels.as_flattened())?;
            writer.finish()
        })
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
