// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdDelete.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Delete`: the object and everything that depends on it goes.

use super::{count_error, Command};
use crate::workbench::Workbench;

pub(crate) const COMMAND: Command = Command {
    name: "Delete",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target] = args else {
        return Err(count_error("Delete", "1"));
    };
    // An argument that does not name an object is ignored (`CmdDelete`).
    if let Ok(id) = w.object(target) {
        w.charge_items(w.construction.len())?;
        if !w.delete(id) {
            return Err(format!("`{target}` cannot be deleted"));
        }
    }
    Ok(())
}
