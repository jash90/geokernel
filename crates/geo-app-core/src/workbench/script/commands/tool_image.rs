// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdToolImage.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ToolImage`: the mode -1 makes a free text. The images of the other modes
//! are the icons of the reference, which are not part of this program.

use super::{argument_error, count_error};
use crate::labels::next_label;
use crate::workbench::Workbench;
use geo_kernel::Kind;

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
    for corner in corners {
        let value = w.read(corner)?;
        if value.coordinates(&w.construction).is_none() {
            return Err(argument_error(corner));
        }
    }
    let value = w.read(mode)?.number(&w.construction);
    let value = value.ok_or_else(|| argument_error(mode))?;
    // a Java cast to int
    if value as i32 != -1 {
        return Err("the icons of the tools are not part of this program".into());
    }
    let label = label.map_or_else(
        || next_label(Kind::Text, |label| w.construction.id(label).is_some()),
        str::to_owned,
    );
    w.define(&format!("{label} = \"{VERSION}\""))
}
