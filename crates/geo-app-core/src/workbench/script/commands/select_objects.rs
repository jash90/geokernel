// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSelectObjects.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `SelectObjects`: the selection becomes the objects named.

use super::Command;
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;
use geo_kernel::Kind;

pub(crate) const COMMAND: Command = Command {
    name: "SelectObjects",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    w.set_script_selection(Vec::new());
    if args.is_empty() {
        w.cancel_script_drag();
        return Ok(());
    }
    let read: Vec<Arg> = args
        .iter()
        .map(|text| w.read(text))
        .collect::<Result<_, _>>()?;
    let mut labels: Vec<String> = Vec::new();
    let mut focus = None;
    for arg in read {
        // An object without a label is selected for nobody.
        if let Arg::Object(id) = arg {
            let label = w.construction.label(id);
            if !label.starts_with('\0') {
                if w.construction.kind(id) == Kind::InputBox {
                    focus = Some(label.to_owned());
                } else if !labels.iter().any(|l| l == label) {
                    labels.push(label.to_owned());
                }
            }
        }
    }
    w.set_script_selection(labels);
    w.focus_script_input_box(focus);
    Ok(())
}
