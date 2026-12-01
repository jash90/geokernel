// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetValue.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoBoolean.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `SetValue`: a free object takes the value of another.

use super::{argument_error, count_error, Command};
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;
use geo_kernel::script::text::literal;
use geo_kernel::{Def, Id, Kind};

pub(crate) const COMMAND: Command = Command {
    name: "SetValue",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    match args {
        [target, from] => w.set_value(target, from),
        // `setValue3` replaces one element of a free list.
        [_, _, _] => Err("setting one element of a list is not supported".into()),
        _ => Err(count_error("SetValue", "2 or 3")),
    }
}

impl Workbench {
    /// `CmdSetValue.setValue2`: `target` takes the value of `from` and its
    /// update event is delivered.
    pub(crate) fn set_value(&mut self, target: &str, from: &str) -> Result<(), String> {
        let id = self
            .object(target)
            .map_err(|_| format!("undefined variable `{target}`"))?;
        let label = self.construction.label(id).to_owned();
        let kind = self.construction.kind(id);
        let def = self.construction.def(id);
        let value = self.read(from)?;
        // A number selects an element of a drop-down list.
        if kind == Kind::List
            && value
                .number(&self.construction)
                .is_some_and(|n| !n.is_nan())
        {
            return Err(format!(
                "`{label}` is not a drop-down list: its element cannot be selected"
            ));
        }
        // A number, a boolean, a text or a function that reads no object is
        // independent in the reference (`isIndependent`), also when the
        // kernel keeps it as a constant expression: setting it then defines
        // it anew as a free object.
        let independent = def.is_free()
            || self.construction.is_movable(id)
            || self.construction.reads(id).is_empty()
                && matches!(
                    kind,
                    Kind::Number
                        | Kind::Angle
                        | Kind::Boolean
                        | Kind::Text
                        | Kind::Function
                        | Kind::List
                );
        if !independent {
            // `GeoInputBox.updateLinkedGeo`
            if let (Def::InputBox(Some(link)), Some(text)) = (def, value.text(&self.construction)) {
                return self.set_from_text(link, &text);
            }
            // A dependent object is left alone (`setValue2`).
            return Ok(());
        }
        match (kind, value) {
            (Kind::Number | Kind::Angle, value) => {
                let v = value
                    .number(&self.construction)
                    .ok_or_else(|| argument_error(from))?;
                if v.is_nan() || !def.is_free() {
                    // `setValue(?)` leaves a free number undefined.
                    let number = if v.is_nan() {
                        "?".to_owned()
                    } else {
                        v.to_string()
                    };
                    return self.define(&format!("{label} = {number}"));
                }
                self.changed(&[id], |w| w.set_number(id, v));
                Ok(())
            }
            (Kind::Boolean, value) => {
                let b = value
                    .boolean(&self.construction)
                    .or_else(|| {
                        // 1 is true, every other number is false (`GeoBoolean.set`).
                        value.number(&self.construction).map(|n| n == 1.0)
                    })
                    .ok_or_else(|| argument_error(from))?;
                if def.is_free() {
                    self.changed(&[id], |w| w.set_boolean(id, b));
                } else {
                    // The checkbox of the toolbar makes a free boolean; its
                    // definition delivers the update event.
                    self.define(&format!("{label} = $checkBox({b}, _)"))?;
                }
                Ok(())
            }
            (Kind::Point | Kind::Vector, value) => {
                let (x, y) = value
                    .coordinates(&self.construction)
                    .ok_or_else(|| argument_error(from))?;
                self.changed(&[id], |w| w.move_point(id, x, y));
                Ok(())
            }
            (Kind::Text, value) => {
                let text = value
                    .text(&self.construction)
                    .ok_or_else(|| argument_error(from))?;
                self.define(&format!("{label} = {}", literal(&text)))
            }
            (Kind::List, value) => {
                let items = value
                    .list(&self.construction)
                    .ok_or_else(|| argument_error(from))?;
                let parts: Vec<String> = items
                    .iter()
                    .map(|item| item.definition_text(&self.construction))
                    .collect::<Result<_, _>>()?;
                self.define(&format!("{label} = {{{}}}", parts.join(", ")))
            }
            (Kind::Function, Arg::Object(source)) => {
                // `GeoFunction.set`: the function takes the expression of the other.
                let source_label = self.construction.label(source).to_owned();
                let rhs = match self.definition(&source_label) {
                    Some(rhs) if !rhs.starts_with('$') => rhs.to_owned(),
                    _ => format!("{source_label}(x)"),
                };
                self.define(&format!("{label}(x) = {rhs}"))
            }
            _ => Err(argument_error(from)),
        }
    }

    /// Changes the linked object of an input box from the text typed in it
    /// (`InputBoxProcessor.updateLinkedGeo`).
    pub(crate) fn set_from_text(&mut self, id: Id, text: &str) -> Result<(), String> {
        let label = self.construction.label(id).to_owned();
        match self.construction.def(id) {
            Def::Number(_) | Def::Angle(_) => {
                let number = text.trim().trim_end_matches('°');
                let value = self
                    .read(number)?
                    .number(&self.construction)
                    .ok_or_else(|| format!("`{text}` is not a number"))?;
                self.set_value(&label, &value.to_string())
            }
            Def::Boolean(_) => {
                let value = text
                    .trim()
                    .parse::<bool>()
                    .map_err(|_| format!("`{text}` is not a boolean"))?;
                self.set_value(&label, &value.to_string())
            }
            _ if self.construction.is_independent_text(id) => {
                self.set_value(&label, &literal(text))
            }
            _ => Err(format!("`{label}` cannot be set from a text")),
        }
    }

    /// Runs `change` on the free object `id` and delivers its update event
    /// (`updateRepaint`): also when the value is the same, as the reference
    /// recomputes the cascade then.
    pub(crate) fn changed(&mut self, ids: &[Id], change: impl FnOnce(&mut Self) -> bool) {
        if !change(self) {
            self.fire_update(ids);
        }
    }
}
