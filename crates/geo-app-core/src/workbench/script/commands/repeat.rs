// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdRepeat.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Repeat`: the scripting commands run this many times in order.

use super::super::call;
use super::{argument_error, Command};
use crate::workbench::Workbench;

pub(crate) const COMMAND: Command = Command {
    name: "Repeat",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [count, commands @ ..] = args else {
        return Err("`Repeat` takes 2 or more argument(s)".into());
    };
    // `(int) arg[0].evaluateDouble()`; a count below 1 is an error.
    let rounds = w.number(count)? as i64;
    if rounds < 1 {
        return Err(argument_error(count));
    }
    if commands.is_empty() {
        return Err("`Repeat` takes 2 or more argument(s)".into());
    }
    w.nested(|w| {
        for _ in 0..rounds {
            for command in commands {
                w.charged_line()?;
                // Every later argument is a scripting command (`GeoScriptAction`).
                if call(command).is_none() {
                    return Err(argument_error(command));
                }
                w.script_line(command)?;
            }
        }
        Ok(())
    })
}
