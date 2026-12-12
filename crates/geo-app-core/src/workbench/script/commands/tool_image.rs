// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdToolImage.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ToolImage`: the mode -1 makes a free text, the mode of a tool an image
//! with the icon this program draws for it.

use super::{argument_error, count_error};
use crate::labels::{next_label, next_numbered};
use crate::options::{Opt, GUI_FONTS};
use crate::scriptlog::{check_names, exec_definition};
use crate::toolbar::{self, Item};
use crate::workbench::script::args::{Arg, MAX_ARGUMENT_BYTES};
use crate::workbench::Workbench;
use geo_kernel::kernel::image::{ImageCorner, ImagePlacement, ImageStyle};
use geo_kernel::kernel::tools::Tools;
use geo_kernel::kernel::Construction;
use geo_kernel::script::image;
use geo_kernel::script::saved::Property;
use geo_kernel::{Kind, Value};
use std::sync::Arc;

/// `App.getVersionString` of the desktop application at that commit.
const VERSION: &str = "GeoGebra 5.4.936.0-d";

/// The object of the line `label = ToolImage(args)`, or of the line without a
/// label. `None` for any other command.
pub(super) fn construct(
    w: &mut Workbench,
    label: Option<&str>,
    name: &str,
    args: &[&str],
) -> Option<Result<(), String>> {
    name.eq_ignore_ascii_case("ToolImage")
        .then(|| tool_image(w, label, args))
}

fn tool_image(w: &mut Workbench, label: Option<&str>, args: &[&str]) -> Result<(), String> {
    let [mode, corners @ ..] = args else {
        return Err(count_error("ToolImage", "1, 2 or 3"));
    };
    if corners.len() > 2 {
        return Err(count_error("ToolImage", "1, 2 or 3"));
    }
    let mut places = Vec::with_capacity(2);
    for corner in corners {
        places.push(tool_corner(w, corner)?);
    }
    let value = w.read(mode)?.number(&w.construction);
    let value = value.ok_or_else(|| argument_error(mode))?;
    // a Java cast to int
    let number = value as i32;
    if number == -1 {
        let label = label.map_or_else(
            || next_label(Kind::Text, |label| w.construction.id(label).is_some()),
            str::to_owned,
        );
        return w.define(&format!("{label} = \"{VERSION}\""));
    }
    // the icon of a custom tool has no mode
    let item = toolbar::item(number, &Tools::default()).ok_or_else(|| argument_error(mode))?;
    place_icon(w, label, item, &places)
}

fn tool_corner(w: &mut Workbench, source: &str) -> Result<ImageCorner<String>, String> {
    if let Some(id) = w.construction.id(source) {
        return place(&w.construction, &Arg::Object(id)).ok_or_else(|| argument_error(source));
    }
    if source.len() > MAX_ARGUMENT_BYTES {
        return Err("the argument is too long".into());
    }
    w.with_temporary(source, |c, id, _| {
        if c.kind(id) != Kind::Point {
            return Err(argument_error(source));
        }
        match c.value(id) {
            Value::Point { x, y } if c.def(id).is_free() => Ok(ImageCorner::Coordinates([x, y])),
            _ => Ok(ImageCorner::Point(source.to_owned())),
        }
    })?
}

/// Where a corner is: at a labelled point, or at coordinates of its own.
pub(super) fn place(c: &Construction, value: &Arg) -> Option<ImageCorner<String>> {
    match value {
        Arg::Point(x, y) => Some(ImageCorner::Coordinates([*x, *y])),
        Arg::Object(id) if c.kind(*id) == Kind::Point => {
            let label = c.label(*id);
            match c.value(*id) {
                _ if !crate::scriptlog::is_internal_label(label) => {
                    Some(ImageCorner::Point(label.to_owned()))
                }
                Value::Point { x, y } => Some(ImageCorner::Coordinates([x, y])),
                _ => None,
            }
        }
        _ => None,
    }
}

fn place_icon(
    w: &mut Workbench,
    label: Option<&str>,
    item: Item,
    corners: &[ImageCorner<String>],
) -> Result<(), String> {
    let menu_font = Opt::GuiFontSize.code(w.options_for(Opt::GuiFontSize));
    let points = GUI_FONTS
        .get(menu_font)
        .and_then(|font| font.parse::<i32>().ok())
        .filter(|&points| points > 0)
        .unwrap_or_else(|| w.font_size());
    let pixels = if points > 16 || w.tool_pictures_hidpi {
        64
    } else {
        32
    };
    let bytes = w
        .tool_pictures
        .and_then(|picture| picture(item))
        .or_else(|| {
            w.tool_picture_renderer
                .and_then(|picture| picture(item, pixels))
        })
        .or_else(geo_kernel::kernel::image::empty_image_png)
        .ok_or("cannot encode the tool image")?;
    let label = label.map_or_else(
        || next_numbered("pic", |label| w.construction.id(label).is_some()),
        str::to_owned,
    );
    insert_picture(w, &label, "icon", bytes, corners)?;
    let id = w.construction.id(&label).ok_or("the image was not made")?;
    // TOOLTIP_OFF
    w.edit_appearance(id, |style| style.tooltip = Some(2))
}

/// The image object `label = Image(...)` of the picture `bytes`, its
/// first corner at `corners[0]` or the origin, as one new asset named
/// after `prefix`. An image of that label takes the new picture.
pub(super) fn insert_picture(
    w: &mut Workbench,
    label: &str,
    prefix: &str,
    bytes: Vec<u8>,
    corners: &[ImageCorner<String>],
) -> Result<(), String> {
    let c = &w.construction;
    if c.image_asset_count() >= geo_import::export::MAX_INSERTED_IMAGE_ASSETS {
        return Err("too many image assets to save this construction".into());
    }
    let name: Arc<str> = next_numbered(prefix, |name| c.has_image_asset(name)).into();
    let corner = |at: usize| {
        corners.get(at).map(|corner| match corner {
            ImageCorner::Coordinates(at) => ImageCorner::Coordinates(*at),
            ImageCorner::Point(label) => ImageCorner::Point(label.as_str()),
        })
    };
    let first = corner(0).unwrap_or(ImageCorner::Coordinates([0.0, 0.0]));
    let definition = image::definition(
        &name,
        ImagePlacement::World {
            corners: [Some(first), corner(1), None],
            centered: false,
            screen_coords: false,
        },
        ImageStyle::default(),
    );
    let line = format!("{label} = {definition}");
    check_names(&line)?;
    w.check_step(&line)?;
    // a refused object leaves no asset behind
    if let Ok((mut scratch, _)) = w.replay(&w.log) {
        scratch.decode_image_asset(name.clone(), bytes.clone())?;
        exec_definition(&mut scratch, &line)?;
    }
    let c = &mut w.construction;
    c.reserve_image_input(bytes.len() as u64)?;
    let asset = c
        .decode_image_asset(name.clone(), bytes)?
        .ok_or("the image is already there")?;
    w.log
        .record_saved_property(Property::ImageAsset { name, asset });
    w.define(&line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(_: Item) -> Option<Vec<u8>> {
        geo_kernel::kernel::image::encode_png(1, 1, &[1, 2, 3])
    }

    #[test]
    fn an_icon_is_one_step_of_undo() {
        let mut wb = Workbench::from_script("A = (1, 2)").unwrap();
        wb.set_scripts_allowed(true);
        wb.tool_pictures = Some(picture);
        wb.run_command("ToolImage(2, A)").unwrap();
        wb.run_command("i = ToolImage(2)").unwrap();
        assert_eq!(wb.construction().images().len(), 2);
        assert!(wb.construction().id("i").is_some());
        assert!(wb.undo());
        assert!(wb.construction().id("i").is_none());
        assert!(wb.construction().id("pic1").is_some());
        assert!(wb.undo());
        assert_eq!(wb.construction().images().len(), 0);
        assert!(wb.redo());
        assert!(wb.construction().id("pic1").is_some());
        for line in ["ToolImage(2, (1, 2), pic1)", "ToolImage(2, Vector((1, 2)))"] {
            assert!(wb.run_command(line).is_err(), "{line}");
        }
        assert_eq!(wb.construction().images().len(), 1);
    }

    #[test]
    fn headless_tool_images_and_the_toolbar_resource_sizes_are_saved() {
        let mut wb = Workbench::from_script("A = (1, 2)").unwrap();
        wb.set_scripts_allowed(true);
        wb.run_line("p = ToolImage(2, A)").unwrap();
        let draw = |_, pixels| {
            geo_kernel::kernel::image::encode_png(pixels, pixels, &vec![123; pixels * pixels * 3])
        };
        wb.set_tool_picture_renderer(draw, false);
        wb.run_line("q = ToolImage(2, A)").unwrap();
        wb.set_tool_picture_renderer(draw, true);
        wb.run_line("r = ToolImage(2, A)").unwrap();

        let check = |wb: &Workbench| {
            let c = wb.construction();
            for (label, pixels) in [("p", 1), ("q", 32), ("r", 64)] {
                let image = c.image(c.id(label).unwrap()).unwrap();
                assert_eq!(image.asset.size(), [pixels; 2]);
                if label == "p" {
                    assert_eq!(image.asset.rgba(), &[0; 4]);
                }
            }
        };
        check(&wb);
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "tool-images.ggb")
            .unwrap();
        assert_eq!(reopened.file_import_losses(), (0, 0));
        check(&reopened);
    }

    #[test]
    fn a_refused_icon_leaves_nothing() {
        let mut wb = Workbench::from_script("A = (1, 2)\ns = Segment(A, (3, 4))").unwrap();
        wb.set_scripts_allowed(true);
        wb.tool_pictures = Some(picture);
        let before = wb.snapshot_text();
        for line in ["A = ToolImage(2)", "x = ToolImage(2)", "B 1 = ToolImage(2)"] {
            assert!(wb.run_command(line).is_err(), "{line}");
            assert_eq!(wb.snapshot_text(), before, "{line}");
            assert_eq!(wb.construction().image_asset_count(), 0, "{line}");
            assert!(!wb.undo(), "{line}");
        }
    }

    #[test]
    fn other_documents_have_icons_too() {
        let mut wb = Workbench {
            tool_pictures: Some(picture),
            ..Workbench::default()
        };
        let bytes = wb.export_ggb(None).unwrap();
        wb.load_bytes(&bytes, "a.ggb").unwrap();
        wb.load_script("A = (1, 2)").unwrap();
        wb.set_scripts_allowed(true);
        wb.run_command("ToolImage(2, A)").unwrap();
    }

    #[test]
    fn an_icon_corner_follows_a_point_expression_after_reopening() {
        let mut wb = Workbench::from_script("A = (1, 2)\nB = (3, 4)").unwrap();
        wb.set_scripts_allowed(true);
        wb.tool_pictures = Some(picture);
        wb.run_line("pic = ToolImage(2, Midpoint(A, B))").unwrap();

        let bytes = wb.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        assert!(xml.contains("exp=\"Midpoint(A, B)\""));
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "icon.ggb").unwrap();
        for w in [&mut wb, &mut reopened] {
            let a = w.construction().id("A").unwrap();
            w.begin_gesture();
            assert!(w.move_point(a, 5.0, 6.0));
            w.end_gesture();
            let c = w.construction();
            let image = c.image(c.id("pic").unwrap()).unwrap();
            let ImagePlacement::World {
                corners: [Some(ImageCorner::Point(point)), ..],
                ..
            } = image.placement
            else {
                panic!("expected an image anchored to a point");
            };
            assert_eq!(c.value(point), Value::Point { x: 4.0, y: 5.0 });
        }
    }
}
