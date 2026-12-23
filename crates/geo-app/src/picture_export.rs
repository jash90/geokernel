// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdExportImage.java
// source/desktop/desktop/src/main/java/org/geogebra/desktop/plugin/GgbAPID.java
// source/desktop/desktop/src/main/java/org/geogebra/desktop/main/AppD.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The pictures of a view that `ExportImage` asks for: a PNG drawn as the
//! animation export draws a frame, an SVG file from the SVG writer of the
//! construction under the grid and the axes of the view, a PDF page of
//! vector paths; written into a file, copied, or made an image object.

use crate::canvas;
use crate::gif_export::{area, ViewRenderer};
use crate::vector_picture::{self, Glyphs, PdfContent};
use eframe::egui;
use geo_app_core::app::App;
use geo_app_core::workbench::{PictureFormat, PictureRequest, PictureTarget};
use geo_kernel::kernel::image::MAX_DIMENSION;

/// `EuclidianView.PRINTER_PIXEL_PER_CM`: points a centimetre.
const PRINTER_PIXEL_PER_CM: f64 = 72.0 / 2.54;

/// Draws the pictures scripts asked for since the last frame, and the view
/// Edit, Graphics View to Clipboard asked for.
pub(crate) fn serve(app: &mut App, ctx: &egui::Context) {
    let mut requests = app.wb.take_picture_requests();
    if std::mem::take(&mut app.copy_view) {
        if let Some(request) = view_for_clipboard(app) {
            requests.push(request);
        }
    }
    for request in requests {
        if let Err(error) = export(app, ctx, &request) {
            app.load_error = Some(format!("Nie można wyeksportować obrazu: {error}"));
        }
    }
}

fn export(app: &mut App, ctx: &egui::Context, request: &PictureRequest) -> Result<(), String> {
    match request.format {
        PictureFormat::Png => {
            let picture = picture(app, request)?;
            if let Some(name) = &request.file {
                write_picture(name, &picture.png)?;
            }
            match &request.target {
                Some(PictureTarget::Clipboard) => ctx.copy_image(picture.image),
                Some(target @ PictureTarget::Image { .. }) => {
                    app.wb.add_exported_image(target, picture.png)?;
                }
                None => {}
            }
        }
        PictureFormat::Svg => {
            let svg = svg(app, request)?;
            if let Some(name) = &request.file {
                write_picture(name, svg.as_bytes())?;
            }
            match &request.target {
                Some(PictureTarget::Clipboard) => ctx.copy_text(svg),
                // images are pictures of pixels here: the view at the size
                // of the SVG file
                Some(target @ PictureTarget::Image { .. }) => {
                    let actual = PictureRequest {
                        scale: 1.0,
                        scale_cm: f64::NAN,
                        width: -1,
                        height: -1,
                        transparent: false,
                        ..request.clone()
                    };
                    let picture = picture(app, &actual)?;
                    app.wb.add_exported_image(target, picture.png)?;
                }
                None => {}
            }
        }
        PictureFormat::Pdf => {
            let pdf = pdf(app, request)?;
            if let Some(name) = &request.file {
                write_picture(name, &pdf)?;
            }
            // the file read back as text (`Files.readString`): a file that is
            // no text is not copied
            if let (Some(PictureTarget::Clipboard), Ok(text)) =
                (&request.target, String::from_utf8(pdf))
            {
                ctx.copy_text(text);
            }
        }
    }
    Ok(())
}

/// Publish a completed picture without replacing another file. A hard
/// link fails if another export created the target while we were writing.
fn write_picture(name: &str, bytes: &[u8]) -> Result<(), String> {
    use std::fs;
    use std::io::{ErrorKind, Write};
    use std::path::Path;

    let target = Path::new(name);
    if target.exists() {
        return Err(format!("Plik już istnieje: {name}"));
    }
    let part = format!("{name}.part");
    let mut file = fs::File::create_new(&part).map_err(|error| format!("{part}: {error}"))?;
    let written = file.write_all(bytes);
    drop(file);
    let result = written.and_then(|()| match fs::hard_link(&part, target) {
        // Removable media can lack hard links. Reserve the destination
        // exclusively there too, and remove our file if the write fails.
        Err(error) if error.kind() == ErrorKind::Unsupported => {
            let mut file = fs::File::create_new(target)?;
            let result = file.write_all(bytes);
            drop(file);
            if result.is_err() {
                let _ = fs::remove_file(target);
            }
            result
        }
        result => result,
    });
    let _ = fs::remove_file(&part);
    result.map_err(|error| format!("{name}: {error}"))
}

/// `GraphicExportDialog.exportSVG` of the active view at its own size, as
/// `GgbAPID.exportSVG` asks for it (transparent, text as shapes): what the
/// view paints in the area of the export, its grid and axes and then its
/// objects, as vector paths.
fn svg(app: &mut App, request: &PictureRequest) -> Result<String, String> {
    of_view(app, request, |app| {
        let (rect, _) = app.view.ok_or("Widok nie jest gotowy.")?;
        let view_size = (rect.width(), rect.height());
        let area = area(app, view_size);
        let limit = MAX_DIMENSION as usize;
        if !(1..=limit).contains(&area.width) || !(1..=limit).contains(&area.height) {
            return Err(format!(
                "obraz {} × {} pikseli jest za duży albo pusty",
                area.width, area.height
            ));
        }
        let mut renderer = ViewRenderer::scaled(view_size, area, 1.0, (area.width, area.height));
        let shapes = renderer.shapes(app, |app, ui, rect| {
            let _paths = crate::draw::vector_paths(false);
            canvas::paint_picture(app, ui, rect, false);
        });
        let items = vector_picture::items(&shapes, &Glyphs::new(), &|id| renderer.texture(id));
        let (width, height) = (area.width, area.height);
        let page =
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width as f32, height as f32));
        Ok(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
             viewBox=\"0 0 {width} {height}\">\n{}</svg>\n",
            vector_picture::svg(&items, page)
        ))
    })
}

/// `f` of the view the request names, which is then the one the window
/// follows again.
fn of_view<T>(
    app: &mut App,
    request: &PictureRequest,
    f: impl FnOnce(&mut App) -> Result<T, String>,
) -> Result<T, String> {
    app.turn_to(request.view);
    if let Some(camera) = app.take_script_view() {
        app.camera = Some(camera);
    }
    let result = f(app);
    app.follow_active_view();
    result
}

/// `GraphicExportDialog.exportPDF` as `GgbAPID.exportPDF` asks for it (text
/// as shapes): one page of the export area at the printing scale of the
/// view, what the view paints as vector paths. The scale of the command
/// does not reach it.
fn pdf(app: &mut App, request: &PictureRequest) -> Result<Vec<u8>, String> {
    of_view(app, request, |app| {
        let (size, content) = page(app)?;
        pdf_document(size, &content)
    })
}

/// `EuclidianView.calcPrintingScale`: centimetres a unit, a power of ten.
fn printing_scale(x_scale: f64) -> f64 {
    let unit_per_cm = PRINTER_PIXEL_PER_CM / x_scale;
    let exp = (unit_per_cm.log10() + 0.5).floor();
    10f64.powf(-exp)
}

/// The size of the page in points and what is on it.
fn page(app: &mut App) -> Result<((f64, f64), vector_picture::PdfContent), String> {
    let (rect, transform) = app.view.ok_or("Widok nie jest gotowy.")?;
    let view_size = (rect.width(), rect.height());
    let area = area(app, view_size);
    // points a pixel of the view (`printingScale / factor`)
    let factor = transform.xscale() * 2.54 / 72.0;
    let scale = printing_scale(transform.xscale()) / factor;
    if !scale.is_finite() || scale <= 0.0 {
        return Err("widok nie ma skali".into());
    }
    // `new Dimension((int) …, (int) …)`
    let size = (
        (area.width as f64 * scale).trunc(),
        (area.height as f64 * scale).trunc(),
    );
    let mut renderer = ViewRenderer::scaled(view_size, area, 1.0, (area.width, area.height));
    let shapes = renderer.shapes(app, |app, ui, rect| {
        let _paths = crate::draw::vector_paths(true);
        canvas::paint_picture(app, ui, rect, true);
    });
    let items = vector_picture::items(&shapes, &Glyphs::new(), &|id| renderer.texture(id));
    let page = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(area.width as f32, area.height as f32),
    );
    Ok((size, vector_picture::pdf(&items, page, scale as f32)))
}

/// `AppD.simpleExportToClipboard`: the active view at twice its size, less
/// for a big view (`App.getMaxScaleForClipBoard`).
fn view_for_clipboard(app: &App) -> Option<PictureRequest> {
    let (rect, _) = app.view?;
    let area = area(app, (rect.width(), rect.height()));
    Some(PictureRequest {
        view: app.wb.active_view(),
        width: -1,
        height: -1,
        dpi: -1,
        scale: clipboard_scale(area.width as f64 * area.height as f64),
        scale_cm: f64::NAN,
        transparent: false,
        grayscale: false,
        format: PictureFormat::Png,
        file: None,
        target: Some(PictureTarget::Clipboard),
    })
}

/// `App.getMaxScaleForClipBoard` for an export area of `size` pixels.
pub(crate) fn clipboard_scale(size: f64) -> f64 {
    if size > 500_000.0 {
        2.0 * (500_000.0 / size).sqrt()
    } else {
        2.0
    }
}

/// A picture of a view, as pixels and as a PNG file.
pub(crate) struct Picture {
    pub image: egui::ColorImage,
    pub png: Vec<u8>,
}

/// `EuclidianView.getExportImage` of the view the request names, at the
/// scale `CmdExportImage` works out.
pub(crate) fn picture(app: &mut App, request: &PictureRequest) -> Result<Picture, String> {
    of_view(app, request, |app| draw(app, request))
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
    let pixels = if request.file.is_some() && request.grayscale {
        pixels.into_iter().map(grey).collect()
    } else {
        pixels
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

/// A PDF file of one page of `page` points painted by `content`: its
/// opacities are graphics states, its pictures images with their opacity
/// as a soft mask, their rows compressed as a PNG file compresses them and
/// read with the PNG predictors (`/Predictor 15`).
fn pdf_document(page: (f64, f64), content: &PdfContent) -> Result<Vec<u8>, String> {
    let (w, h) = page;
    let states: String = content
        .opacities
        .iter()
        .enumerate()
        .map(|(k, a)| format!("/GS{k} << /Type /ExtGState /ca {a} /CA {a} >> "))
        .collect();
    // objects 1 to 4, then two for each picture and one for each pattern
    let image_object = |k: usize| 5 + 2 * k;
    let images: String = (0..content.images.len())
        .map(|k| format!("/Im{k} {} 0 R ", image_object(k)))
        .collect();
    let patterns: String = (0..content.patterns.len())
        .map(|k| format!("/P{k} {} 0 R ", image_object(content.images.len()) + k))
        .collect();
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] \
             /Resources << /ExtGState << {states}>> /XObject << {images}>> \
             /Pattern << {patterns}>> >> /Contents 4 0 R >>"
        )
        .into_bytes(),
        stream(
            &format!("<< /Length {} >>", content.operators.len()),
            content.operators.as_bytes(),
        ),
    ];
    for (k, image) in content.images.iter().enumerate() {
        let [width, height] = image.size;
        let rgb: Vec<u8> = image
            .pixels
            .iter()
            .flat_map(|c| {
                let [r, g, b, _] = c.to_srgba_unmultiplied();
                [r, g, b]
            })
            .collect();
        let alpha: Vec<u8> = image.pixels.iter().map(|c| c.a()).collect();
        let rgb = idat(&png_rows((width, height), png::ColorType::Rgb, &rgb)?)
            .ok_or("the picture has no image data")?;
        let alpha = idat(&png_rows(
            (width, height),
            png::ColorType::Grayscale,
            &alpha,
        )?)
        .ok_or("the picture has no image data")?;
        let mask = image_object(k) + 1;
        objects.push(stream(
            &format!(
                "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
                 /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {mask} 0 R /Filter /FlateDecode \
                 /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {width} >> \
                 /Length {} >>",
                rgb.len()
            ),
            &rgb,
        ));
        objects.push(stream(
            &format!(
                "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
                 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode \
                 /DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 8 /Columns {width} >> \
                 /Length {} >>",
                alpha.len()
            ),
            &alpha,
        ));
    }
    for ([a, b, c, d, e, f], image) in &content.patterns {
        // the image space has its rows from the bottom
        let tile = "1 0 0 -1 0 1 cm /Im Do";
        objects.push(stream(
            &format!(
                "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 \
                 /BBox [0 0 1 1] /XStep 1 /YStep 1 /Matrix [{a} {b} {c} {d} {e} {f}] \
                 /Resources << /XObject << /Im {} 0 R >> >> /Length {} >>",
                image_object(*image),
                tile.len()
            ),
            tile.as_bytes(),
        ));
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (k, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", k + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    Ok(out)
}

fn stream(dictionary: &str, data: &[u8]) -> Vec<u8> {
    let mut out = dictionary.as_bytes().to_vec();
    out.extend_from_slice(b"\nstream\n");
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// A PNG file of the samples, whose compressed rows a PDF image reads.
fn png_rows(
    (width, height): (usize, usize),
    color: png::ColorType,
    samples: &[u8],
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(samples)?;
            writer.finish()
        })
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// The image data of a PNG file: its `IDAT` chunks one after another, a
/// zlib stream of the filtered rows.
fn idat(png: &[u8]) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let mut at = 8;
    while at + 8 <= png.len() {
        let length = u32::from_be_bytes(png[at..at + 4].try_into().ok()?) as usize;
        let kind = &png[at + 4..at + 8];
        let body = png.get(at + 8..at + 8 + length)?;
        if kind == b"IDAT" {
            data.extend_from_slice(body);
        }
        at += 12 + length;
    }
    (!data.is_empty()).then_some(data)
}

#[cfg(test)]
mod tests;
