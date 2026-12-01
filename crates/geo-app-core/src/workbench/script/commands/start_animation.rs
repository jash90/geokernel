// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdStartAnimation.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `StartAnimation`: objects start or stop moving, and the timer with them.

use super::{argument_error, Command};
use crate::properties::Field;
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;
use geo_kernel::Id;

pub(crate) const COMMAND: Command = Command {
    name: "StartAnimation",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let mut values = Vec::with_capacity(args.len());
    for argument in args {
        values.push(w.read(argument)?);
    }
    match values.as_slice() {
        [] => w.set_animation_running(true),
        [only] => {
            if let Some(id) = w.animatable(only) {
                w.set_animating(id, true)?;
                w.set_animation_running(true);
            } else if let Some(running) = only.boolean(&w.construction) {
                w.set_animation_running(running);
            } else {
                return Err(argument_error(args[0]));
            }
        }
        [objects @ .., last] => {
            let (objects, start) = match last.boolean(&w.construction) {
                Some(start) => (objects, start),
                None => (values.as_slice(), true),
            };
            let mut targets = Vec::with_capacity(objects.len());
            for (value, argument) in objects.iter().zip(args) {
                targets.push(
                    w.animatable(value)
                        .ok_or_else(|| argument_error(argument))?,
                );
            }
            for id in targets {
                w.set_animating(id, start)?;
            }
            if start {
                w.set_animation_running(true);
            }
        }
    }
    Ok(())
}

impl Workbench {
    fn animatable(&self, value: &Arg) -> Option<Id> {
        match value {
            Arg::Object(id) if self.construction.is_animatable(*id) => Some(*id),
            _ => None,
        }
    }

    /// `setAnimating`, as the Animation On item sets it.
    fn set_animating(&mut self, id: Id, playing: bool) -> Result<(), String> {
        let label = self.construction.label(id).to_owned();
        self.edit_property(
            std::slice::from_ref(&label),
            Field::Animating,
            if playing { "true" } else { "false" },
            None,
        )
        .map_err(|_| argument_error(&label))
    }
}
