//! The files `ExportImage` writes are read back.

use crate::headless::{Headless, Profile};
use geo_app_core::workbench::Workbench;
use std::path::PathBuf;

const DT: f64 = 1.0 / 30.0;

struct Png {
    width: u32,
    height: u32,
    per_metre: Option<u32>,
    pixels: Vec<u8>,
}

fn read(path: &PathBuf) -> Png {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let per_metre = reader.info().pixel_dims.map(|dims| dims.xppu);
    Png {
        width: info.width,
        height: info.height,
        per_metre,
        pixels,
    }
}

/// Runs `line` as a script and draws the next frame.
fn export(line: &str, name: &str) -> (Png, (f32, f32, f64)) {
    let path = std::env::temp_dir().join(format!(
        "geokernel-picture-{}-{name}.png",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let wb = Workbench::from_script("A = (1, 1)\nc = Circle(A, 2)").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (900.0, 600.0), 1.0);
    h.app.wb.set_scripts_allowed(true);
    h.frame(DT, vec![]);
    let (rect, transform) = h.app.view.unwrap();
    let line = line.replace("FILE", &path.display().to_string());
    h.app.wb.run_command(&line).unwrap();
    h.frame(DT, vec![]);
    assert_eq!(h.app.load_error, None);
    let png = read(&path);
    std::fs::remove_file(&path).unwrap();
    (png, (rect.width(), rect.height(), transform.xscale()))
}

#[test]
fn the_size_follows_width_height_and_scale() {
    let (png, (w, h, _)) = export(
        "ExportImage(\"filename\", \"FILE\", \"width\", 300)",
        "width",
    );
    assert_eq!(png.width, 300);
    assert_eq!(
        png.height,
        (f64::from(h) * 300.0 / f64::from(w)).floor() as u32
    );
    let (png, (w, h, _)) = export(
        "ExportImage(\"filename\", \"FILE\", \"height\", 200)",
        "height",
    );
    assert_eq!(png.height, 200);
    assert_eq!(
        png.width,
        (f64::from(w) * 200.0 / f64::from(h)).floor() as u32
    );
    let (png, (w, h, _)) = export(
        "ExportImage(\"filename\", \"FILE\", \"scale\", 0.5)",
        "scale",
    );
    assert_eq!(
        (png.width, png.height),
        ((w * 0.5).floor() as u32, (h * 0.5).floor() as u32)
    );
    // `writePNGtoFile` writes 72 dpi when none is given
    assert_eq!(png.per_metre, Some(2835));
}

#[test]
fn one_centimetre_a_unit_at_a_resolution() {
    // the default: 1 cm a unit at 300 dpi
    let (png, (w, _, xscale)) = export("ExportImage(\"filename\", \"FILE\")", "default");
    let pixels = (300.0 / 2.54 * f64::from(w) / xscale + 0.5).floor();
    let scale = pixels / f64::from(w);
    assert_eq!(png.width, (f64::from(w) * scale).floor() as u32);
    assert_eq!(png.per_metre, Some((300.0f64 / 0.0254).round() as u32));
    let (png, (w, _, xscale)) = export(
        "ExportImage(\"filename\", \"FILE\", \"dpi\", 72, \"scalecm\", 2)",
        "scalecm",
    );
    let pixels = (72.0 / 2.54 * f64::from(w) / xscale * 2.0 + 0.5).floor();
    assert_eq!(
        png.width,
        (f64::from(w) * pixels / f64::from(w)).floor() as u32
    );
    assert_eq!(png.per_metre, Some(2835));
}

#[test]
fn a_transparent_picture_lets_the_background_through() {
    let (png, _) = export(
        "ExportImage(\"filename\", \"FILE\", \"scale\", 1)",
        "opaque",
    );
    assert!(png.pixels.chunks(4).all(|p| p[3] == 255));
    let (png, _) = export(
        "ExportImage(\"filename\", \"FILE\", \"scale\", 1, \"transparent\", true)",
        "transparent",
    );
    // near the corner nothing is drawn, and the circle is
    let at = ((5 * png.width + 5) * 4 + 3) as usize;
    assert_eq!(png.pixels[at], 0);
    assert!(png.pixels.chunks(4).any(|p| p[3] == 255));
    let (png, _) = export(
        "ExportImage(\"filename\", \"FILE\", \"scale\", 1, \"greyscale\", true)",
        "grey",
    );
    assert!(png.pixels.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]));
}

#[test]
fn an_existing_file_is_refused_and_kept() {
    let path = std::env::temp_dir().join(format!(
        "geokernel-picture-existing-{}.png",
        std::process::id()
    ));
    std::fs::write(&path, b"kept").unwrap();
    let wb = Workbench::from_script("A = (1, 1)").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (900.0, 600.0), 1.0);
    h.app.wb.set_scripts_allowed(true);
    h.frame(DT, vec![]);
    h.app
        .wb
        .run_command(&format!(
            "ExportImage(\"filename\", \"{}\")",
            path.display()
        ))
        .unwrap();
    h.frame(DT, vec![]);
    assert!(h.app.load_error.is_some(), "the export reported nothing");
    assert_eq!(std::fs::read(&path).unwrap(), b"kept");
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    assert!(!std::path::Path::new(&part).exists(), "a part file is left");
    std::fs::remove_file(&path).unwrap();
}
