// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdTurtleCommand.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdTurtleForward.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoTurtle.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The commands of a turtle, and what the document keeps of it: the
//! coordinates alone.

use super::{argument_error, count_error, Command};
use crate::views::ViewId;
use crate::workbench::script::{args::Arg, call};
use crate::workbench::Workbench;
use geo_kernel::kernel::turtle::TurtleCommand;
use geo_kernel::script::saved::Property;
use geo_kernel::Id;

pub(crate) const TURTLE_FORWARD: Command = Command {
    name: "TurtleForward",
    run: |w, args| measured(w, args, "TurtleForward", TurtleCommand::Forward),
};
pub(crate) const TURTLE_BACK: Command = Command {
    name: "TurtleBack",
    run: |w, args| measured(w, args, "TurtleBack", |v| TurtleCommand::Forward(-v)),
};
pub(crate) const TURTLE_LEFT: Command = Command {
    name: "TurtleLeft",
    run: |w, args| measured(w, args, "TurtleLeft", |v| TurtleCommand::Turn(degrees(v))),
};
pub(crate) const TURTLE_RIGHT: Command = Command {
    name: "TurtleRight",
    run: |w, args| measured(w, args, "TurtleRight", |v| TurtleCommand::Turn(-degrees(v))),
};
pub(crate) const TURTLE_UP: Command = Command {
    name: "TurtleUp",
    run: |w, args| pen(w, args, "TurtleUp", false),
};
pub(crate) const TURTLE_DOWN: Command = Command {
    name: "TurtleDown",
    run: |w, args| pen(w, args, "TurtleDown", true),
};

fn degrees(angle: f64) -> f64 {
    angle * 180.0 / std::f64::consts::PI
}

fn measured(
    w: &mut Workbench,
    args: &[&str],
    name: &str,
    command: fn(f64) -> TurtleCommand,
) -> Result<(), String> {
    let first = args.first().ok_or_else(|| count_error(name, "2"))?;
    let turtle = turtle_argument(w, first)?;
    let [_, amount] = args else {
        return Err(count_error(name, "2"));
    };
    let value = w
        .read(amount)?
        .number(&w.construction)
        .ok_or_else(|| argument_error(amount))?;
    match turtle {
        Some(id) => w.command_turtle(id, command(value)),
        None => Ok(()),
    }
}

fn pen(w: &mut Workbench, args: &[&str], name: &str, down: bool) -> Result<(), String> {
    let first = args.first().ok_or_else(|| count_error(name, "1"))?;
    match turtle_argument(w, first)? {
        Some(id) => w.command_turtle(id, TurtleCommand::Pen(down)),
        None => Ok(()),
    }
}

/// The turtle the first argument names; `None` for a `Turtle()` without a
/// label, which nothing sees.
fn turtle_argument(w: &mut Workbench, text: &str) -> Result<Option<Id>, String> {
    if let Some((name, args)) = call(text) {
        if is_turtle(name, &args) {
            return Ok(None);
        }
    }
    match w.read(text)? {
        Arg::Object(id) if w.construction.turtle(id).is_some() => Ok(Some(id)),
        _ => Err(argument_error(text)),
    }
}

/// A turtle under `label` or the next free label `turtle1`, `turtle2`, ...
pub(crate) fn construct(
    w: &mut Workbench,
    label: Option<&str>,
    name: &str,
    args: &[&str],
) -> Option<Result<(), String>> {
    if !is_turtle(name, args) {
        return None;
    }
    let line = match label {
        Some(label) => format!("{label} = Turtle()"),
        None => format!("{} = Turtle()", w.construction.next_turtle_label()),
    };
    Some(w.exec_lines(std::slice::from_ref(&line), false))
}

fn is_turtle(name: &str, args: &[&str]) -> bool {
    name.eq_ignore_ascii_case("Turtle") && args.iter().all(|arg| arg.is_empty())
}

impl Workbench {
    /// Gives a turtle a command (`GeoTurtle.addCommand`): each of its steps
    /// is an update of the turtle.
    pub(crate) fn command_turtle(&mut self, id: Id, command: TurtleCommand) -> Result<(), String> {
        let coords = |w: &Self| w.construction.turtle(id).map(|t| t.coords());
        let bits = |coords: Option<[f64; 2]>| coords.map(|c| c.map(f64::to_bits));
        let before = coords(self);
        if self.has_drawing(id) {
            self.construction.draw_turtle(id);
        }
        if !self.construction.command_turtle(id, command)? {
            return Err(format!(
                "the turtles of a construction keep at most {} steps",
                geo_kernel::kernel::turtle::MAX_TURTLE_COMMANDS
            ));
        }
        if self.has_drawing(id) {
            self.construction.draw_turtle(id);
        }
        let after = coords(self);
        if bits(before) != bits(after) {
            if let Some([x, y]) = after {
                // the journal still holds the old coordinates
                self.note_change();
                self.log.record_saved_property(Property::TurtleCoords {
                    label: self.construction.label(id).to_owned(),
                    x,
                    y,
                });
                self.version += 1;
            }
        }
        self.trace_updates(&[id]);
        self.update_turtle(id, command.steps());
        Ok(())
    }

    /// The update event of a turtle for each of `steps` steps of its path.
    fn update_turtle(&mut self, id: Id, steps: usize) {
        let label = self.construction.label(id).to_owned();
        for _ in 0..steps {
            // a script may have rebuilt the construction
            let Some(id) = self.construction.id(&label) else {
                return;
            };
            self.fire_update(&[id]);
        }
    }

    /// Whether a graphics view has a drawable of the object.
    fn has_drawing(&self, id: Id) -> bool {
        self.is_visible(id)
            && (self.in_view(id, ViewId::First)
                || (self.shows_view(ViewId::Second) && self.in_view(id, ViewId::Second)))
    }

    /// `SetVisibleInView` of a turtle: the view draws it again from where it
    /// is, or drops its drawing.
    pub(crate) fn turtle_shown(&mut self, id: Id, shown: bool) {
        if id.index() >= self.construction.len() || self.construction.turtle(id).is_none() {
            return;
        }
        if !shown && !self.has_drawing(id) {
            self.construction.forget_turtle_drawing(id);
        } else if shown && self.has_drawing(id) && self.construction.draw_turtle(id) {
            self.update_turtle(id, 5);
        }
    }

    /// `setAnimating` of a turtle, which nothing saves. `false` for any
    /// other object.
    pub(crate) fn set_turtle_animating(&mut self, id: Id, playing: bool) -> bool {
        if self.construction.turtle(id).is_none() {
            return false;
        }
        if self.construction.animation(id).map(|a| a.playing) != Some(playing) {
            self.construction.set_animation_playing(id, playing);
        }
        true
    }

    /// The turtles no view draws, as the reference has them after it read
    /// the construction.
    pub(crate) fn reset_undrawn_turtles(&mut self) {
        let turtles: Vec<Id> = self.construction.turtles().collect();
        for id in turtles {
            let defined = self.construction.value(id).is_defined();
            if !defined || !self.has_drawing(id) {
                self.construction.reset_undrawn_turtle(id);
            }
        }
    }

    /// Draws the turtles that are shown for the first time: their paths go
    /// on from where they are.
    pub fn draw_shown_turtles(&mut self) {
        let undrawn = |w: &Self, id: &Id| w.construction.turtle(*id).is_some_and(|t| !t.drawn());
        if !self.construction.turtles().any(|id| undrawn(self, &id)) {
            return;
        }
        let turtles: Vec<Id> = self.construction.turtles().collect();
        for id in turtles {
            if undrawn(self, &id) && self.has_drawing(id) && self.construction.draw_turtle(id) {
                self.update_turtle(id, 5);
            }
        }
    }
}
