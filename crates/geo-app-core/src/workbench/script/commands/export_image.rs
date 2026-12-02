// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdExportImage.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/plugin/GgbAPID.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ExportImage`: the forms that record an animation are read and write
//! nothing, as in the reference's desktop program (`GgbAPID.exportGIF` and
//! `exportWebM` are empty). A PNG picture is asked of the window, which
//! draws the view and writes the file or copies the picture
//! ([`PictureRequest`]).

use super::{argument_error, count_error, Command};
use crate::views::ViewId;
use crate::workbench::Workbench;
use std::collections::BTreeMap;

pub(crate) const COMMAND: Command = Command {
    name: "ExportImage",
    run,
};

const KEYS: [&str; 18] = [
    "type",
    "view",
    "time",
    "transparent",
    "clipboard",
    "grayscale",
    "greyscale",
    "loop",
    "width",
    "height",
    "rotate",
    "corner",
    "corner2",
    "slider",
    "filename",
    "dpi",
    "scale",
    "scalecm",
];

/// Where a picture goes.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureTarget {
    /// `api.writePNGtoFile`: a PNG file of this name.
    File(String),
    /// `copyImageToClipboard`, also what the desktop program does with a
    /// picture that has no file (`AppD.handleImageExport`).
    Clipboard,
}

/// A PNG picture of a graphics view that `ExportImage` asked for; the
/// window draws it (`EuclidianView.getExportImage`).
#[derive(Clone, Debug, PartialEq)]
pub struct PictureRequest {
    pub view: ViewId,
    /// The size asked for in pixels; `-1` for none.
    pub width: i32,
    pub height: i32,
    pub dpi: i32,
    /// The scale asked for, `NaN` for none.
    pub scale: f64,
    pub scale_cm: f64,
    pub transparent: bool,
    /// Only a file is grey: the picture for the clipboard is made without
    /// it (`GgbAPIJre.base64encodePNG`).
    pub grayscale: bool,
    pub target: PictureTarget,
}

impl PictureRequest {
    /// The scale of the picture and the resolution written in it, for a
    /// view whose export area is `width` by `height` pixels and whose
    /// x scale is `x_scale` pixels a unit (`CmdExportImage.perform`).
    pub fn export_scale(&self, width: f64, height: f64, x_scale: f64) -> (f64, i32) {
        let width_rw = width / x_scale;
        let mut dpi = self.dpi;
        let mut scale = self.scale;
        if self.width > 0 {
            if self.scale_cm > 0.0 {
                let dpcm = f64::from(self.width) / (width_rw * self.scale_cm);
                dpi = (dpcm * 2.54) as i32;
            }
            scale = f64::from(self.width) / width;
        } else if self.height > 0 {
            scale = f64::from(self.height) / height;
        } else if self.scale_cm > 0.0 {
            if dpi < 0 {
                dpi = 300;
            }
            let dpcm = f64::from(dpi) / 2.54;
            let pixel_width = java_round(dpcm * width_rw * self.scale_cm);
            scale = pixel_width / width;
        }
        if scale <= 0.0 || !scale.is_finite() {
            scale = 1.0;
        }
        (scale, dpi)
    }
}

/// `Math.round` of a double.
fn java_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    w.set_script_selection(Vec::new());
    let (pairs, []) = args.as_chunks::<2>() else {
        return Err(count_error("ExportImage", "an even number of"));
    };
    // `argMap`: a key given twice keeps its last value
    let mut values = BTreeMap::new();
    for [name, value] in pairs {
        let key = w.read(name)?.text(&w.construction);
        let key = key.ok_or_else(|| argument_error(name))?.to_lowercase();
        if !KEYS.contains(&key.as_str()) {
            return Err(argument_error(&key));
        }
        let value = w.read(value)?;
        values.insert(key, value);
    }
    let c = &w.construction;
    let text = |key: &str| values.get(key).map(|v| v.text(c).unwrap_or_default());
    let number = |key: &str, fallback: f64| {
        values
            .get(key)
            .map_or(fallback, |v| v.number(c).unwrap_or(f64::NAN))
    };
    let boolean = |key: &str| values.get(key).and_then(|v| v.boolean(c)) == Some(true);
    let kind = text("type").unwrap_or_default().to_lowercase();
    let view = match number("view", 1.0) as i32 {
        2 => ViewId::Second,
        _ => ViewId::First,
    };
    let mut scale = number("scale", f64::NAN);
    let mut scale_cm = number("scalecm", f64::NAN);
    if scale_cm > 0.0 {
        scale = f64::NAN;
    } else if scale.is_nan() {
        scale_cm = 1.0;
    }
    let request = PictureRequest {
        view,
        width: number("width", -1.0) as i32,
        height: number("height", -1.0) as i32,
        dpi: number("dpi", -1.0) as i32,
        scale,
        scale_cm,
        transparent: boolean("transparent"),
        grayscale: values
            .get("greyscale")
            .or(values.get("grayscale"))
            .and_then(|v| v.boolean(c))
            == Some(true),
        target: match text("filename") {
            Some(name) => PictureTarget::File(name),
            None => PictureTarget::Clipboard,
        },
    };
    // the picture is of the active view, and it stays the active one
    w.set_active_view(view);
    match kind.as_str() {
        "gif" | "webm" => Ok(()),
        "svg" | "pdf" => Err(format!("`ExportImage` does not write {kind}")),
        // Only the window draws the pictures; until it does they wait.
        _ if w.picture_requests.len() >= MAX_WAITING_PICTURES => {
            Err("too many pictures wait to be drawn".into())
        }
        _ => {
            w.picture_requests.push(request);
            Ok(())
        }
    }
}

/// The most pictures that wait for the window to draw them.
const MAX_WAITING_PICTURES: usize = 16;

impl Workbench {
    /// The pictures scripts asked for since the last call, oldest first.
    pub fn take_picture_requests(&mut self) -> Vec<PictureRequest> {
        std::mem::take(&mut self.picture_requests)
    }
}

#[cfg(test)]
mod tests {
    use crate::views::ViewId;
    use crate::workbench::Workbench;

    #[test]
    fn the_view_of_the_picture_becomes_the_active_one() {
        let mut w = Workbench::from_script("a = Slider(0, 1)").unwrap();
        w.set_scripts_allowed(true);
        w.run_command("SetPerspective(\"GD\")").unwrap();
        for (line, view) in [
            (
                "ExportImage(\"type\", \"gif\", \"view\", 2)",
                ViewId::Second,
            ),
            ("ExportImage(\"type\", \"gif\")", ViewId::First),
        ] {
            assert_eq!(w.run_command(line), Ok(()), "{line}");
            assert_eq!(w.active_view(), view, "{line}");
        }
    }

    #[test]
    fn a_png_is_asked_of_the_window() {
        use super::{PictureRequest, PictureTarget};
        let mut w = Workbench::from_script("a = Slider(0, 1)").unwrap();
        w.set_scripts_allowed(true);
        for line in [
            "ExportImage(\"type\", \"png\")",
            "ExportImage(\"scale\", 0.5)",
            "ExportImage(\"dpi\", 72, \"scalecm\", 2)",
            "ExportImage(\"width\", 300, \"filename\", \"x.png\", \"transparent\", true)",
            "ExportImage(\"height\", 300, \"greyscale\", true, \"view\", 1)",
        ] {
            assert_eq!(w.run_command(line), Ok(()), "{line}");
        }
        let requests = w.take_picture_requests();
        assert!(w.take_picture_requests().is_empty());
        // pictures nobody draws do not pile up
        for _ in 0..super::MAX_WAITING_PICTURES {
            w.run_command("ExportImage(\"scale\", 1)").unwrap();
        }
        assert!(w.run_command("ExportImage(\"scale\", 1)").is_err());
        assert_eq!(w.take_picture_requests().len(), super::MAX_WAITING_PICTURES);
        let scales: Vec<(f64, i32)> = requests
            .iter()
            .map(|r| r.export_scale(800.0, 600.0, 50.0))
            .collect();
        // 1 cm a unit at 300 dpi: 16 units are 1890 pixels
        assert_eq!(scales[0], (1890.0 / 800.0, 300));
        assert_eq!(scales[1], (0.5, -1));
        assert_eq!(
            scales[2],
            ((72.0f64 / 2.54 * 16.0 * 2.0 + 0.5).floor() / 800.0, 72)
        );
        // a width with the default 1 cm a unit sets the resolution
        assert_eq!(scales[3], (300.0 / 800.0, 47));
        assert_eq!(scales[4], (0.5, -1));
        assert_eq!(requests[3].target, PictureTarget::File("x.png".into()));
        assert!(requests[3].transparent);
        assert!(requests[4].grayscale && !requests[4].transparent);
        assert_eq!(requests[0].target, PictureTarget::Clipboard);
        let none = PictureRequest {
            scale: -2.0,
            scale_cm: f64::NAN,
            ..requests[1].clone()
        };
        assert_eq!(none.export_scale(800.0, 600.0, 50.0), (1.0, -1));
    }

    #[test]
    fn the_animation_forms_are_read_and_write_nothing() {
        let mut w = Workbench::from_script("a = Slider(0, 1)\nA = (1, 1)").unwrap();
        w.set_scripts_allowed(true);
        for line in [
            "ExportImage(\"type\", \"gif\", \"slider\", a, \"time\", 50, \"loop\", false)",
            "ExportImage(\"TYPE\", \"GIF\", \"filename\", \"x.gif\", \"rotate\", 1, \"scale\", 2)",
            "ExportImage(\"type\", \"webm\", \"slider\", \"a\", \"corner\", A)",
        ] {
            assert_eq!(w.run_command(line), Ok(()), "{line}");
        }
        for line in [
            "ExportImage(\"type\")",
            "ExportImage(\"type\", \"gif\", \"size\", 3)",
            "ExportImage(1, \"gif\")",
            "ExportImage(\"type\", \"svg\")",
        ] {
            assert!(w.run_command(line).is_err(), "{line}");
        }
        // no arguments make a picture for the clipboard
        assert_eq!(w.run_command("ExportImage()"), Ok(()));
        assert!(!std::path::Path::new("x.gif").exists());
        assert!(!std::path::Path::new("x.png").exists());
    }
}
