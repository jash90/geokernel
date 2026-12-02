// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdRunClickScript.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdRunUpdateScript.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `RunClickScript` and `RunUpdateScript`: the script of another object
//! runs, whatever the block on update scripts.

use super::super::args::Arg;
use super::super::{Event, Workbench};
use super::{count_error, Command};
use geo_kernel::kernel::control::{CLICK, UPDATE};
use geo_kernel::Kind;

pub(crate) const RUN_CLICK_SCRIPT: Command = Command {
    name: "RunClickScript",
    run: run_click,
};

pub(crate) const RUN_UPDATE_SCRIPT: Command = Command {
    name: "RunUpdateScript",
    run: run_update,
};

/// The label of the object whose script runs. `None` for an object the
/// argument made (`RunClickScript((1, 1))`): it has no script.
fn target(w: &mut Workbench, command: &str, args: &[&str]) -> Result<Option<String>, String> {
    let [target] = args else {
        return Err(count_error(command, "1"));
    };
    match w.read(target) {
        Ok(Arg::Object(id)) => Ok(Some(w.construction.label(id).to_owned())),
        Ok(_) => Ok(None),
        Err(_) => Err(format!("undefined variable `{target}`")),
    }
}

fn run_click(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let Some(label) = target(w, "RunClickScript", args)? else {
        return Ok(());
    };
    // An object without a click script is unchanged.
    if w.construction.ggbscript(&label, CLICK).is_none() {
        return Ok(());
    }
    // An input box submits its text (`GeoInputBox.textSubmitted`).
    let text = (w
        .construction
        .kind(w.construction.id(&label).expect("resolved above"))
        == Kind::InputBox)
        .then(|| {
            w.construction
                .input_box_text(w.construction.id(&label).expect("resolved above"))
                .into_owned()
        });
    w.dispatch(Event::Click, &label, text.as_deref(), true);
    Ok(())
}

fn run_update(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let Some(label) = target(w, "RunUpdateScript", args)? else {
        return Ok(());
    };
    if w.construction.ggbscript(&label, UPDATE).is_none() {
        return Ok(());
    }
    w.dispatch(Event::Update, &label, None, true);
    Ok(())
}
