// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdCopyFreeObject.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `CopyFreeObject`: an independent copy of an object.

use super::{count_error, Command};
use crate::workbench::Workbench;
use geo_kernel::script::split_call;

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
pub(crate) fn construct(w: &mut Workbench, line: &str) -> Option<Result<(), String>> {
    let (label, rhs) = line.split_once('=')?;
    let (name, args) = split_call(rhs.trim())?;
    if !name.eq_ignore_ascii_case("CopyFreeObject") {
        return None;
    }
    Some(match args.as_slice() {
        [source] => w.copy_free_object(Some(label), source),
        _ => Err(count_error("CopyFreeObject", "1")),
    })
}
