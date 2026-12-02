// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdToolImage.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ToolImage`: the mode -1 makes a free text, the mode of a tool an image
//! with the icon this program draws for it.

use super::{argument_error, count_error};
use crate::labels::{next_label, next_numbered};
use crate::scriptlog::{check_names, exec_definition};
use crate::toolbar::{self, Item};
use crate::workbench::script::args::Arg;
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
        let value = w.read(corner)?;
        places.push(place(&w.construction, &value).ok_or_else(|| argument_error(corner))?);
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

/// Where a corner is: at a labelled point, or at coordinates of its own.
fn place(c: &Construction, value: &Arg) -> Option<ImageCorner<String>> {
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
    let bytes = w
        .tool_pictures
        .and_then(|picture| picture(item))
        .ok_or("there is no icon of the tool here")?;
    let c = &w.construction;
    if c.image_asset_count() >= geo_import::export::MAX_INSERTED_IMAGE_ASSETS {
        return Err("too many image assets to save this construction".into());
    }
    let label = label.map_or_else(
        || next_numbered("pic", |label| c.id(label).is_some()),
        str::to_owned,
    );
    let name: Arc<str> = next_numbered("icon", |name| c.has_image_asset(name)).into();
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
    w.define(&line)?;
    let id = w.construction.id(&label).ok_or("the image was not made")?;
    // TOOLTIP_OFF
    w.edit_appearance(id, |style| style.tooltip = Some(2))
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
        assert!(wb.run_command("ToolImage(2, A)").is_err(), "no window");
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
}
