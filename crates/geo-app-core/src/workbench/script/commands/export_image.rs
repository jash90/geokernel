// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdExportImage.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/plugin/GgbAPID.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ExportImage`: the forms that record an animation are read and write
//! nothing, as in the reference's desktop program (`GgbAPID.exportGIF` and
//! `exportWebM` are empty). A script writes no picture file here.

use super::{argument_error, count_error, Command};
use crate::views::ViewId;
use crate::workbench::Workbench;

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

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    w.set_script_selection(Vec::new());
    let (pairs, []) = args.as_chunks::<2>() else {
        return Err(count_error("ExportImage", "an even number of"));
    };
    let mut kind = String::new();
    let mut view = ViewId::First;
    for [name, value] in pairs {
        let key = w.read(name)?.text(&w.construction);
        let key = key.ok_or_else(|| argument_error(name))?.to_lowercase();
        if !KEYS.contains(&key.as_str()) {
            return Err(argument_error(&key));
        }
        let value = w.read(value)?;
        if key == "type" {
            kind = value
                .text(&w.construction)
                .unwrap_or_default()
                .to_lowercase();
        } else if key == "view" {
            let number = value.number(&w.construction).unwrap_or(f64::NAN);
            view = match number as i32 {
                2 => ViewId::Second,
                _ => ViewId::First,
            };
        }
    }
    // the picture is of the active view, and it stays the active one
    w.set_active_view(view);
    match kind.as_str() {
        "gif" | "webm" => Ok(()),
        "svg" | "pdf" => Err(format!("`ExportImage` does not write {kind}")),
        _ => Err("`ExportImage` does not write png".into()),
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
            "ExportImage(\"type\", \"png\", \"filename\", \"x.png\")",
            "ExportImage()",
        ] {
            assert!(w.run_command(line).is_err(), "{line}");
        }
        assert!(!std::path::Path::new("x.gif").exists());
        assert!(!std::path::Path::new("x.png").exists());
    }
}
