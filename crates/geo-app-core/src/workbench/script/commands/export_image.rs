// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdExportImage.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/plugin/GgbAPID.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ExportImage`: the forms that record an animation are read and write
//! nothing, as in the reference's desktop program (`GgbAPID.exportGIF` and
//! `exportWebM` are empty). A PNG, SVG or PDF picture is asked of the
//! window, which draws the view and writes the file, copies the picture or
//! makes it the image object of `label = ExportImage(...)`
//! ([`PictureRequest`]).

use super::tool_image::{insert_picture, place};
use super::{argument_error, count_error, Command};
use crate::labels::next_numbered;
use crate::views::ViewId;
use crate::workbench::Workbench;
use geo_kernel::kernel::image::ImageCorner;
use geo_kernel::Kind;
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

/// What `ExportImage` writes (`toExportType`): anything but `svg` and
/// `pdf` is a PNG picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFormat {
    Png,
    Svg,
    Pdf,
}

/// Where a picture goes after its file, if any, is written.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureTarget {
    /// `copyImageToClipboard`, also what the desktop program does with a
    /// picture that has no file (`AppD.handleImageExport`): the pixels of a
    /// PNG, the text of an SVG or PDF file.
    Clipboard,
    /// `addImageToConstruction`: the image object of this label, with its
    /// corners at the points given or at (0, 0) and (1, 0).
    Image {
        label: String,
        corners: [Option<ImageCorner<String>>; 2],
    },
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
    pub format: PictureFormat,
    /// The file written first: the name given, or for an SVG or PDF a file
    /// in the temporary directory (`GgbAPID.exportSVG`, `exportPDF`).
    pub file: Option<String>,
    pub target: Option<PictureTarget>,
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
    export(w, None, args)
}

/// The line `label = ExportImage(args)`; `None` for any other command.
pub(super) fn construct(
    w: &mut Workbench,
    label: Option<&str>,
    name: &str,
    args: &[&str],
) -> Option<Result<(), String>> {
    let label = label?;
    name.eq_ignore_ascii_case("ExportImage")
        .then(|| export(w, Some(label), args))
}

fn export(w: &mut Workbench, label: Option<&str>, args: &[&str]) -> Result<(), String> {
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
    // `getCorner`: a corner that is no point is no corner
    let corner = |key: &str| values.get(key).and_then(|v| place(c, v));
    let corners = [corner("corner"), corner("corner2")];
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
        format: PictureFormat::Png,
        file: text("filename"),
        target: None,
    };
    let image = label.map(|label| PictureTarget::Image {
        label: label.to_owned(),
        corners,
    });
    let temporary = |name: &str| std::env::temp_dir().join(name).display().to_string();
    let request = match kind.as_str() {
        // the file, then the image object, else the clipboard without a file
        "svg" => PictureRequest {
            format: PictureFormat::Svg,
            target: image.or(request.file.is_none().then_some(PictureTarget::Clipboard)),
            file: request
                .file
                .clone()
                .or_else(|| Some(temporary("geogebra.svg"))),
            ..request
        },
        // a label makes no image of a PDF file
        "pdf" => PictureRequest {
            format: PictureFormat::Pdf,
            target: request.file.is_none().then_some(PictureTarget::Clipboard),
            file: request
                .file
                .clone()
                .or_else(|| Some(temporary("geogebra.pdf"))),
            ..request
        },
        // a file, else the clipboard when asked for, else the image object
        _ if request.file.is_some() => request,
        _ if boolean("clipboard") => PictureRequest {
            target: Some(PictureTarget::Clipboard),
            ..request
        },
        _ => PictureRequest {
            target: Some(image.unwrap_or(PictureTarget::Clipboard)),
            ..request
        },
    };
    // the picture is of the active view, and it stays the active one
    w.set_active_view(view);
    match kind.as_str() {
        "gif" | "webm" => Ok(()),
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

    /// `addImageToConstruction`: the PNG picture `png` as the image object
    /// of `target`, one undo step. An image of that label takes the
    /// picture; a label of another kind of object gives the image a label
    /// of its own.
    pub fn add_exported_image(
        &mut self,
        target: &PictureTarget,
        png: Vec<u8>,
    ) -> Result<(), String> {
        let PictureTarget::Image { label, corners } = target else {
            return Ok(());
        };
        let c = &self.construction;
        let label = match c.id(label) {
            Some(id) if c.kind(id) != Kind::Image => {
                next_numbered("pic", |label| c.id(label).is_some())
            }
            _ => label.clone(),
        };
        // the corners the command makes: unlabelled points at (0, 0) and (1, 0)
        let corners = [
            corners[0]
                .clone()
                .unwrap_or(ImageCorner::Coordinates([0.0, 0.0])),
            corners[1]
                .clone()
                .unwrap_or(ImageCorner::Coordinates([1.0, 0.0])),
        ];
        self.outside_tool_use(|w| {
            let top = w.start();
            let group = w.begin_group();
            let result = insert_picture(w, &label, "export", png, &corners);
            w.end_group(group);
            w.finish(top);
            result
        })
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
        assert_eq!(requests[3].file.as_deref(), Some("x.png"));
        assert_eq!(requests[3].target, None);
        assert!(requests[3].transparent);
        assert!(requests[4].grayscale && !requests[4].transparent);
        assert_eq!(requests[0].file, None);
        assert_eq!(requests[0].target, Some(PictureTarget::Clipboard));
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
        ] {
            assert!(w.run_command(line).is_err(), "{line}");
        }
        // no arguments make a picture for the clipboard
        assert_eq!(w.run_command("ExportImage()"), Ok(()));
        assert!(!std::path::Path::new("x.gif").exists());
        assert!(!std::path::Path::new("x.png").exists());
    }

    #[test]
    fn svg_pdf_and_labels_ask_for_files_images_and_the_clipboard() {
        use super::{PictureFormat, PictureTarget};
        use geo_kernel::kernel::image::ImageCorner;
        let mut w = Workbench::from_script("A = (1, 2)\nn = 3").unwrap();
        w.set_scripts_allowed(true);
        for line in [
            "ExportImage(\"type\", \"svg\")",
            "ExportImage(\"type\", \"SVG\", \"filename\", \"a.svg\")",
            "s = ExportImage(\"type\", \"svg\", \"corner\", A, \"corner2\", (3, 4))",
            "ExportImage(\"type\", \"pdf\", \"filename\", \"a.pdf\")",
            "p = ExportImage(\"type\", \"pdf\")",
            "i = ExportImage(\"corner\", n)",
            "j = ExportImage(\"clipboard\", true)",
            "k = ExportImage(\"filename\", \"k.png\")",
        ] {
            assert_eq!(w.run_command(line), Ok(()), "{line}");
        }
        let requests = w.take_picture_requests();
        let temporary = |name: &str| std::env::temp_dir().join(name).display().to_string();
        let shape: Vec<_> = requests
            .iter()
            .map(|r| (r.format, r.file.clone(), r.target.clone()))
            .collect();
        let image = |label: &str, corners| {
            Some(PictureTarget::Image {
                label: label.into(),
                corners,
            })
        };
        assert_eq!(
            shape,
            [
                (
                    PictureFormat::Svg,
                    Some(temporary("geogebra.svg")),
                    Some(PictureTarget::Clipboard)
                ),
                (PictureFormat::Svg, Some("a.svg".into()), None),
                (
                    PictureFormat::Svg,
                    Some(temporary("geogebra.svg")),
                    image(
                        "s",
                        [
                            Some(ImageCorner::Point("A".into())),
                            Some(ImageCorner::Coordinates([3.0, 4.0]))
                        ]
                    )
                ),
                (PictureFormat::Pdf, Some("a.pdf".into()), None),
                (
                    PictureFormat::Pdf,
                    Some(temporary("geogebra.pdf")),
                    Some(PictureTarget::Clipboard)
                ),
                // a corner that is no point is none
                (PictureFormat::Png, None, image("i", [None, None])),
                (PictureFormat::Png, None, Some(PictureTarget::Clipboard)),
                (PictureFormat::Png, Some("k.png".into()), None),
            ]
        );
    }

    #[test]
    fn an_exported_picture_becomes_an_image_object() {
        use super::PictureTarget;
        use geo_kernel::kernel::image::ImageCorner;
        let png = geo_kernel::kernel::image::encode_png(1, 1, &[1, 2, 3]).unwrap();
        let mut w = Workbench::from_script("A = (1, 2)").unwrap();
        let target = |label: &str| PictureTarget::Image {
            label: label.into(),
            corners: [None, Some(ImageCorner::Point("A".into()))],
        };
        w.add_exported_image(&target("img"), png.clone()).unwrap();
        w.add_exported_image(&target("img"), png.clone()).unwrap();
        // the label of a point gives the image a label of its own
        w.add_exported_image(&target("A"), png).unwrap();
        let c = w.construction();
        assert_eq!(c.images().len(), 2);
        assert_eq!(c.kind(c.id("A").unwrap()), geo_kernel::Kind::Point);
        let img = c.id("img").unwrap();
        let a = c.id("A").unwrap();
        // the first corner at the origin, the second at the point
        assert!(matches!(
            c.image(img).unwrap().placement,
            geo_kernel::kernel::image::ImagePlacement::World {
                corners: [Some(ImageCorner::Coordinates([0.0, 0.0])), Some(ImageCorner::Point(p)), None],
                ..
            } if p == a
        ));
        assert!(w.undo());
        assert_eq!(w.construction().images().len(), 1);
        assert!(w.undo());
        assert!(w.undo());
        assert_eq!(w.construction().images().len(), 0);
    }
}
