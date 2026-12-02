// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdExecute.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Execute`: every text of a list runs as if it was typed in the input bar.

use super::Command;
use crate::workbench::script::substituted;
use crate::workbench::Workbench;

pub(crate) const COMMAND: Command = Command {
    name: "Execute",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    // `n > 10 || n == 0`: a list and up to nine parameters.
    let [list, parameters @ ..] = args else {
        return Err("`Execute` takes 1 to 10 argument(s)".into());
    };
    if parameters.len() > 9 {
        return Err("`Execute` takes 1 to 10 argument(s)".into());
    }
    // An empty or undefined list does nothing.
    let Some(texts) = w.list_texts(list)? else {
        return Ok(());
    };
    w.nested(|w| execute(w, texts, parameters))
}

fn execute(w: &mut Workbench, texts: Vec<String>, parameters: &[&str]) -> Result<(), String> {
    for text in texts {
        let mut command = text;
        for (index, parameter) in parameters.iter().enumerate() {
            // `%1`, `%2`, ... give way to the label of the parameter.
            let label = w.argument_label(parameter)?;
            command = substituted(&command, &format!("%{}", index + 1), &label)
                .ok_or("the command is too long to run")?;
        }
        w.charged_line()?;
        // The reference shows the error of a command and stops there, and
        // `Execute` itself succeeds; a stopped event still fails.
        if let Err(error) = w.script_line(command.trim()) {
            if w.stopped() {
                return Err(error);
            }
            w.show_error(&error);
            break;
        }
    }
    Ok(())
}
