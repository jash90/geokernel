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
            if let Some(target) = w.animatable(only, args[0]) {
                w.set_animating(target, true)?;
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
                    w.animatable(value, argument)
                        .ok_or_else(|| argument_error(argument))?,
                );
            }
            for target in targets {
                w.set_animating(target, start)?;
            }
            if start {
                w.set_animation_running(true);
            }
        }
    }
    Ok(())
}

/// What an animatable argument names.
enum Target {
    Object(Id),
    /// An object without a label (`Point(c)`): it goes away with the
    /// command, and the reference's animation manager keeps it playing.
    /// `constant_speed`: its speed is no number object.
    Unlabelled {
        constant_speed: bool,
    },
}

impl Workbench {
    /// `isAnimatable` of an argument.
    fn animatable(&mut self, value: &Arg, argument: &str) -> Option<Target> {
        match value {
            Arg::Object(id) => self
                .construction
                .is_animatable(*id)
                .then_some(Target::Object(*id)),
            // a boolean is the switch of the animation, not an object
            Arg::Boolean(_) => None,
            _ => self
                .with_temporary(argument, |c, id, _| {
                    c.is_animatable(id).then(|| Target::Unlabelled {
                        constant_speed: c
                            .animation(id)
                            .is_none_or(|animation| animation.speed_object.is_none()),
                    })
                })
                .ok()
                .flatten(),
        }
    }

    /// `setAnimating`, as the Animation On item sets it. An object without
    /// a label stays playing until the construction is cleared; stopping
    /// one changes nothing.
    fn set_animating(&mut self, target: Target, playing: bool) -> Result<(), String> {
        let id = match target {
            Target::Object(id) => id,
            Target::Unlabelled { constant_speed } => {
                if playing {
                    self.construction.start_unlabelled_animation(constant_speed);
                    self.version += 1;
                }
                return Ok(());
            }
        };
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
