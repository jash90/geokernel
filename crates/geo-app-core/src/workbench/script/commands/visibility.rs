// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdShowHideLayer.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetConditionToShowObject.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetVisibleInView.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ShowLayer`, `HideLayer`, `SetConditionToShowObject` and
//! `SetVisibleInView`.

use super::style::MAX_LAYER;
use super::{argument_error, count_error, Command};
use crate::views::ViewId;
use crate::workbench::Workbench;
use geo_kernel::Id;

pub(crate) const SHOW_LAYER: Command = Command {
    name: "ShowLayer",
    run: |w, args| w.set_layer_shown("ShowLayer", args, true),
};

pub(crate) const HIDE_LAYER: Command = Command {
    name: "HideLayer",
    run: |w, args| w.set_layer_shown("HideLayer", args, false),
};

pub(crate) const SET_CONDITION: Command = Command {
    name: "SetConditionToShowObject",
    run: set_condition,
};

pub(crate) const SET_VISIBLE_IN_VIEW: Command = Command {
    name: "SetVisibleInView",
    run: set_visible_in_view,
};

fn set_condition(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target, condition] = args else {
        return Err(count_error("SetConditionToShowObject", "2"));
    };
    let target = w.target(target)?;
    w.boolean_argument(condition)?;
    // Only an object that is its own condition is circular in the reference.
    if target.is_some() && w.construction.id(condition) == target {
        return Err(argument_error(condition));
    }
    let Some(id) = target else {
        return Ok(());
    };
    let label = w.construction.label(id).to_owned();
    w.show_under_condition(&label, condition)?;
    w.update_unsettled_below(id);
    w.construction.update_again(&[id]);
    Ok(())
}

/// `setShowObjectCondition` with an expression that has been read.
fn set_condition_of(w: &mut Workbench, label: &str, condition: &str) -> Result<(), String> {
    condition_of(w, label, condition, true)
}

/// `note`: the change records its own step; a tool use records its one
/// step when it ends.
fn condition_of(w: &mut Workbench, label: &str, condition: &str, note: bool) -> Result<(), String> {
    let id = w.object(label)?;
    if w.log.condition_source(label) == Some(condition) {
        w.fire_update(&[id]);
        return Ok(());
    }
    let before = w.construction.len();
    if note {
        w.note_change();
    }
    w.log.edit_condition(&mut w.construction, label, "")?;
    w.log
        .set_condition(&mut w.construction, label, condition)
        .map_err(|_| argument_error(condition))?;
    w.settle_output_labels();
    if w.construction.len() != before {
        w.objects_changed();
    }
    w.version += 1;
    w.initialise_slider_drawing(id);
    w.fire_update(&[id]);
    Ok(())
}

fn set_visible_in_view(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target, view, shown] = args else {
        return Err(count_error("SetVisibleInView", "3"));
    };
    let target = w.target(target)?;
    let view = w.number_argument(view)? as i32;
    let shown = w.boolean_argument(shown)?;
    let graphics = match view {
        1 => ViewId::First,
        2 => ViewId::Second,
        // The 3D view does not exist.
        -1 if target.is_some() => return Err(format!("there is no view {view}")),
        _ => return Ok(()),
    };
    if let Some(id) = target {
        if shown {
            w.set_shown(id, true);
        }
        w.put_in_view(id, graphics, shown);
        // CmdSetVisibleInView only adds a drawable when this view
        // exists. Merely adding the view flag does not paint a track.
        if shown && w.shows_view(graphics) {
            w.draw_shown_slider(id);
        }
        w.update_repaint(id);
        w.turtle_shown(id, shown);
    }
    Ok(())
}

impl Workbench {
    /// The expression that decides whether the object is drawn.
    pub fn visibility_condition(&self, label: &str) -> Option<&str> {
        self.log.condition_source(label)
    }

    /// The object is drawn while `condition` is true.
    pub(super) fn show_under_condition(
        &mut self,
        label: &str,
        condition: &str,
    ) -> Result<(), String> {
        set_condition_of(self, label, condition)
    }

    /// The tool line `SetConditionToShowObject(object, condition)` of the
    /// checkbox tool (`CheckboxCreationDialog.apply`), inside its tool use.
    pub(crate) fn condition_line_in_tool(&mut self, line: &str) -> Option<Result<(), String>> {
        let args = line
            .strip_prefix("SetConditionToShowObject(")?
            .strip_suffix(')')?;
        let (label, condition) = args.split_once(',')?;
        Some(condition_of(self, label.trim(), condition.trim(), false))
    }

    /// The show flag and membership can both be unchanged when
    /// drawing is the only change made by this command.
    fn draw_shown_slider(&mut self, id: Id) {
        if self.needs_slider_drawing(id) {
            self.note_change();
            self.initialise_slider_drawing(id);
            self.version += 1;
        }
    }

    fn set_layer_shown(&mut self, command: &str, args: &[&str], shown: bool) -> Result<(), String> {
        let [layer] = args else {
            return Err(count_error(command, "1"));
        };
        let layer = self.number_argument(layer)? as i32;
        if !(0..=MAX_LAYER).contains(&layer) {
            return Ok(());
        }
        let objects: Vec<Id> = self
            .object_ids()
            .filter(|&id| i32::from(self.construction.drawing_style(id).layer) == layer)
            .collect();
        for &id in &objects {
            self.set_shown(id, shown);
            if shown {
                self.draw_shown_slider(id);
            }
        }
        self.fire_update(&objects);
        Ok(())
    }
}
