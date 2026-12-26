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
use geo_kernel::{Def, Id, Kind};

pub(crate) const COMMAND: Command = Command {
    name: "SetCoords",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, x, y, z) = match args {
        [target, x, y] => (*target, *x, *y, None),
        [target, x, y, z] => (*target, *x, *y, Some(*z)),
        _ => return Err(count_error("SetCoords", "3 or 4")),
    };
    let x = w.number(x)?;
    let y = w.number(y)?;
    if let Some(z) = z {
        w.number(z)?;
    }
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
        let finite = x.is_finite() && y.is_finite();
        if !finite && c.is_movable(id) && matches!(c.def(id), Def::Path(_)) {
            self.save_property(Property::PathPoint { label, x, y })?;
            self.fire_update(&[id]);
            return Ok(());
        }
        let expression = matches!(c.def(id), Def::Expr(_)) && c.reads(id).is_empty();
        if matches!(kind, Kind::Point | Kind::Vector)
            && (expression || (!finite && c.def(id).is_free()))
        {
            let coordinate = |value: f64| {
                if value.is_nan() {
                    "?".to_owned()
                } else if value == f64::INFINITY {
                    "Infinity".to_owned()
                } else if value == f64::NEG_INFINITY {
                    "-Infinity".to_owned()
                } else {
                    value.to_string()
                }
            };
            let form = if kind == Kind::Point {
                "$point"
            } else {
                "$vector"
            };
            return self.define(&format!(
                "{label} = {form}({}, {})",
                coordinate(x),
                coordinate(y)
            ));
        }
        if c.is_movable(id) && matches!(kind, Kind::Point | Kind::Vector) {
            self.changed(&[id], |w| w.move_point(id, x, y));
            return Ok(());
        }
        // `AbsoluteScreenLocateable.setAbsoluteScreenLoc`: Java's `(int)`.
        let [ix, iy] = [x as i32, y as i32];
        let moved = match kind {
            Kind::Image => return self.set_image_coords(id, x, y),
            Kind::Number | Kind::Angle if c.def(id).free_scalar().is_some() => {
                // `setAbsoluteScreenLoc` truncates; a world position keeps its coordinates.
                let mut style = c.slider_style(id).clone();
                style.position = Some(if style.absolute {
                    (f64::from(ix).max(0.0), f64::from(iy).max(0.0))
                } else {
                    (x, y)
                });
                self.save_property(Property::SliderStyle {
                    label: label.clone(),
                    style,
                })?;
                true
            }
            Kind::Boolean if c.checkbox_position(id).is_some() => {
                self.place_checkbox(id, [ix, iy]);
                true
            }
            Kind::Button | Kind::InputBox if crate::start_point::tag(c, id).is_some() => {
                let mut style = c.appearance(id).clone();
                let screen = crate::widget::placement(c, id).0;
                let point = if screen {
                    (f64::from(ix), f64::from(iy))
                } else {
                    (x, y)
                };
                style.file_tags.insert(
                    "startPoint".into(),
                    crate::widget::anchor_attributes(screen, point),
                );
                self.save_property(Property::Appearance {
                    label: label.clone(),
                    style: Box::new(style),
                })?;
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
