// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetCoords.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `SetCoords`: a movable point, a vector or a screen-locatable object
//! goes to the coordinates.

use super::{count_error, Command};
use crate::interact::TextMove;
use crate::workbench::Workbench;
use geo_kernel::kernel::control::InputBoxStyle;
use geo_kernel::kernel::text::TextPosition;
use geo_kernel::kernel::turtle::TurtleCommand;
use geo_kernel::script::saved::Property;
use geo_kernel::{Id, Kind};

pub(crate) const COMMAND: Command = Command {
    name: "SetCoords",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, x, y) = match args {
        // A fourth coordinate is the weight of a movable line or a 3D point.
        [target, x, y] | [target, x, y, _] => (*target, *x, *y),
        _ => return Err(count_error("SetCoords", "3 or 4")),
    };
    let x = w.number(x)?;
    let y = w.number(y)?;
    let id = w
        .object(target)
        .map_err(|_| format!("undefined variable `{target}`"))?;
    w.set_coords(id, x, y)
}

impl Workbench {
    /// `CmdSetCoords.setCoords`: the object goes to `(x, y)` and its
    /// update event is delivered.
    pub(crate) fn set_coords(&mut self, id: Id, x: f64, y: f64) -> Result<(), String> {
        let c = &self.construction;
        let label = c.label(id).to_owned();
        let kind = c.kind(id);
        if c.turtle(id).is_some() {
            return self.command_turtle(id, TurtleCommand::Coords(x, y));
        }
        if c.is_movable(id) && matches!(kind, Kind::Point | Kind::Vector) {
            self.changed(&[id], |w| w.move_point(id, x, y));
            return Ok(());
        }
        // `AbsoluteScreenLocateable.setAbsoluteScreenLoc`: Java's `(int)`.
        let [ix, iy] = [x as i32, y as i32];
        let moved = match kind {
            Kind::Number if c.slider_interval(id).is_some() => {
                // `setAbsoluteScreenLoc` truncates; a world position keeps its coordinates.
                let mut style = c.slider_style(id).clone();
                if style.fixed {
                    false
                } else {
                    style.position = Some(if style.absolute {
                        (f64::from(ix).max(0.0), f64::from(iy).max(0.0))
                    } else {
                        (x, y)
                    });
                    let property = Property::SliderStyle {
                        label: label.clone(),
                        style,
                    };
                    self.note_change();
                    property.apply(&mut self.construction)?;
                    self.log.record_saved_property(property);
                    self.version += 1;
                    true
                }
            }
            Kind::Boolean if c.checkbox_position(id).is_some() => {
                self.move_checkbox(id, [ix, iy]);
                true
            }
            Kind::InputBox => {
                let style = InputBoxStyle {
                    position: [ix, iy],
                    ..c.input_box_style(id)
                };
                let property = Property::InputBoxStyle {
                    label: label.clone(),
                    style,
                };
                self.note_change();
                property.apply(&mut self.construction)?;
                self.log.record_saved_property(property);
                self.version += 1;
                true
            }
            Kind::Button => {
                self.set_label_offset(id, (x, y));
                true
            }
            Kind::Text => {
                let screen = c
                    .text_presentation(id)
                    .is_some_and(|style| matches!(style.position, TextPosition::Screen { .. }));
                self.move_text(
                    id,
                    if screen {
                        TextMove::Screen { x: ix, y: iy }
                    } else {
                        TextMove::World { x, y }
                    },
                );
                true
            }
            _ => false,
        };
        if !moved {
            return Err(format!("`{label}` cannot be moved"));
        }
        self.fire_update(&[id]);
        Ok(())
    }
}
