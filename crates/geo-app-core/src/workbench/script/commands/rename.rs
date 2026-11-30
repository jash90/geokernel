// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdRename.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Rename`: the object gets a new label.

use super::{count_error, Command};
use crate::workbench::Workbench;

pub(crate) const COMMAND: Command = Command {
    name: "Rename",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target, name] = args else {
        return Err(count_error("Rename", "2"));
    };
    let id = w
        .object(target)
        .map_err(|_| format!("undefined variable `{target}`"))?;
    let label = w.construction.label(id).to_owned();
    let text = w
        .read(name)?
        .text(&w.construction)
        .ok_or_else(|| super::argument_error(name))?;
    w.rename(&label, &text)
}
