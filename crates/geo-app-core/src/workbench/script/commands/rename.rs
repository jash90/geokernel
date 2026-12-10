// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdRename.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Rename`: the object gets a new label.

use super::{count_error, Command};
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;

pub(crate) const COMMAND: Command = Command {
    name: "Rename",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target, name] = args else {
        return Err(count_error("Rename", "2"));
    };
    let target_arg = w
        .read(target)
        .map_err(|_| format!("undefined variable `{target}`"))?;
    let text = w
        .read(name)?
        .text(&w.construction)
        .ok_or_else(|| super::argument_error(name))?;
    match target_arg {
        Arg::Object(id) => {
            let label = w.construction.label(id).to_owned();
            w.rename(&label, &text)
        }
        // `geo.rename` of the object the argument made gives it its first
        // label (`Rename(6*7, "a")`).
        _ => {
            let new = text.split_whitespace().next().unwrap_or_default();
            let valid = geo_kernel::script::assignment_label(&format!("{new} = 1"))
                .is_some_and(|l| l == new);
            if !valid {
                return Err(format!("`{text}` is not a valid object name"));
            }
            if w.construction.id(new).is_some() {
                return Err(format!("object `{new}` already exists"));
            }
            w.define(&format!("{new} = {target}"))
        }
    }
}
