// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdCopyFreeObject.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `CopyFreeObject`: an independent copy of an object.

use super::{count_error, Command};
use crate::workbench::Workbench;

pub(crate) const COMMAND: Command = Command {
    name: "CopyFreeObject",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    // Without a label the copy takes the next free label of its kind.
    let [source] = args else {
        return Err(count_error("CopyFreeObject", "1"));
    };
    w.copy_free_object(None, source)
}

/// The construction line `label = CopyFreeObject(source)`. `None` for any
/// other line.
pub(crate) fn construct(
    w: &mut Workbench,
    label: &str,
    name: &str,
    args: &[&str],
) -> Option<Result<(), String>> {
    if !name.eq_ignore_ascii_case(COMMAND.name) {
        return None;
    }
    Some(match args {
        [source] => w.copy_free_object(Some(label), source),
        _ => Err(count_error(COMMAND.name, "1")),
    })
}
