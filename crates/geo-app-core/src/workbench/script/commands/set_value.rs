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
        [list, index, value] => w.set_list_element(list, index, value),
        _ => Err(count_error("SetValue", "2 or 3")),
    }
}

impl Workbench {
    /// The index of a list as a command or its file set it.
    fn saved_index(&self, list: Id) -> i32 {
        let edited = self.construction.appearance(list).selected_index;
        edited
            .or_else(|| {
                let style = self.saved_style(self.construction.label(list))?;
                style.preserved.as_ref()?.selected_index()
            })
            .unwrap_or(0)
    }

    /// The selected element of a list, from 0 (`GeoList.getSelectedIndex`).
    pub fn selected_index(&self, list: Id) -> i32 {
        let count = self.construction.elements(list).map_or(0, |e| e.len());
        let index = self.saved_index(list);
        if usize::try_from(index).is_ok_and(|index| index < count) {
            index
        } else {
            0
        }
    }

    fn save_index(&mut self, list: Id, index: i32) -> Result<(), String> {
        self.edit_appearance(list, |appearance| {
            appearance.selected_index = Some(index);
        })
    }

    /// The element `index` chosen from the options of the drop-down list
    /// `list` (`DrawOptions.chooseItem`, `GeoList.setSelectedIndexUpdate`):
    /// one undo step with what its update script does.
    pub fn choose_list_item(&mut self, list: Id, index: usize) -> Result<(), String> {
        self.run_grouped(|wb| wb.select_element(list, index as f64 + 1.0))
    }

    /// `GeoList.setSelectedIndex` of a drop-down list: the element `n`, from
    /// 1, or the first one when there is no such element.
    fn select_element(&mut self, list: Id, n: f64) -> Result<(), String> {
        // `(int) Math.round(n) - 1`
        let index = ((n + 0.5).floor() as i64 as i32).wrapping_sub(1);
        if self.selected_index(list) == index {
            return Ok(());
        }
        let count = self.construction.elements(list).map_or(0, |e| e.len());
        let index = match usize::try_from(index) {
            Ok(inside) if inside < count => index,
            _ => 0,
        };
        if self.saved_index(list) != index {
            self.save_index(list, index)?;
        }
        self.fire_update(&[list]);
        Ok(())
    }

    /// `CmdSetValue.setValue2`: `target` takes the value of `from` and its
    /// update event is delivered.
    pub(crate) fn set_value(&mut self, target: &str, from: &str) -> Result<(), String> {
        let id = match self.read(target) {
            Ok(Arg::Object(id)) => id,
            // `setValue2` of an object the argument made: it goes away
            // with the command.
            Ok(_) => return self.read(from).map(drop),
            Err(_) => return Err(format!("undefined variable `{target}`")),
        };
        let label = self.construction.label(id).to_owned();
        let kind = self.construction.kind(id);
        let def = self.construction.def(id);
        let value = self.read(from)?;
        // A number selects an element of a drop-down list.
        if kind == Kind::List {
            // a boolean is a number here (`NumberValue`)
            let boolean = value.boolean(&self.construction).map(f64::from);
            let number = boolean.or_else(|| value.number(&self.construction));
            if let Some(n) = number.filter(|n| !n.is_nan()) {
                return self.select_element(id, n);
            }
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
            // An expression given the undefined number becomes undefined
            // for good (`undefine`); any other dependent object is left alone.
            if value.number(&self.construction).is_some_and(f64::is_nan)
                && matches!(def, Def::Expr(_))
            {
                match kind {
                    Kind::Number | Kind::Angle => {
                        return self.define(&format!("{label} = ?"));
                    }
                    Kind::Point => return self.define(&format!("{label} = (?, ?)")),
                    Kind::Function => {
                        let variable = self.construction.function_variable(id).unwrap_or("x");
                        return self.define(&format!("{label}({variable}) = ?"));
                    }
                    _ => {}
                }
            }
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
            // `setValueIndependent` of the undefined number: `setUndefined`.
            (Kind::Point, value) if value.number(&self.construction).is_some_and(f64::is_nan) => {
                self.define(&format!("{label} = (?, ?)"))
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
                self.define(&format!("{label} = {{{}}}", parts.join(", ")))?;
                // `ensureSelectedIndexInRange`
                if parts.len() <= self.saved_index(id).unsigned_abs() as usize {
                    self.save_index(id, 0)?;
                }
                Ok(())
            }
            (Kind::Function, Arg::Object(source)) => {
                // `GeoFunction.set`: the function takes the expression of the other.
                let source_label = self.construction.label(source).to_owned();
                let variable = self.construction.function_variable(source).unwrap_or("x");
                let rhs = match self.definition(&source_label) {
                    Some(rhs) if !rhs.starts_with('$') => rhs.to_owned(),
                    _ => format!("{source_label}({variable})"),
                };
                let line = format!("{label}({variable}) = {rhs}");
                self.define(&line)
            }
            // `setValueIndependent` of a number: the undefined one leaves the
            // object undefined (`SetValue(interval, ?)`), another makes a
            // constant function (`SetValue(f, 1)`).
            (Kind::Function, Arg::Number(n)) => {
                let variable = self.construction.function_variable(id).unwrap_or("x");
                let value = match n {
                    // an undefined inequality is false everywhere
                    n if n.is_nan() && self.construction.is_boolean_function(id) => {
                        format!("? < {variable}")
                    }
                    n if n.is_nan() => "?".into(),
                    n if n.is_infinite() => format!("{}1/0", if n < 0.0 { "-" } else { "" }),
                    n => n.to_string(),
                };
                self.define(&format!("{label}({variable}) = {value}"))
            }
            // A function written in the argument (`SetValue(f, x^2)`): the
            // function takes its expression, or is undefined when it does
            // not validate.
            (Kind::Function, Arg::Unnamed(Kind::Function)) => {
                let variable = self
                    .construction
                    .function_variable(id)
                    .unwrap_or("x")
                    .to_owned();
                match self.define(&format!("{label}({variable}) = {from}")) {
                    Ok(()) => Ok(()),
                    Err(_) => self.define(&format!("{label}({variable}) = ?")),
                }
            }
            _ => Err(argument_error(from)),
        }
    }

    /// `CmdSetValue.setValue3`: the element of a free list at a place, or
    /// the one after its last, becomes a copy of a value.
    fn set_list_element(&mut self, list: &str, index: &str, value: &str) -> Result<(), String> {
        let target = self.read(list)?;
        let place = self.read(index)?;
        let value = self.read(value)?;
        let Arg::Object(id) = target else {
            // A list written in the argument (`setValue3` of a list that
            // goes away with the command): only the index is checked.
            let size = match target {
                Arg::List(items) => items.len(),
                _ => return Err(argument_error(list)),
            };
            let place = self
                .number_value(&place)
                .ok_or_else(|| argument_error(index))? as i32;
            return usize::try_from(place)
                .ok()
                .filter(|place| (1..=size + 1).contains(place))
                .map(drop)
                .ok_or_else(|| argument_error(index));
        };
        let independent = self.construction.reads(id).is_empty();
        let items = target.list(&self.construction).filter(|_| independent);
        let mut items = items.ok_or_else(|| argument_error(list))?;
        let place = self
            .number_value(&place)
            .ok_or_else(|| argument_error(index))? as i32;
        let place = usize::try_from(place)
            .ok()
            .filter(|place| (1..=items.len() + 1).contains(place))
            .ok_or_else(|| argument_error(index))?;
        let value = value.copied(&self.construction)?;
        match items.get_mut(place - 1) {
            Some(item) => *item = value,
            None => items.push(value),
        }
        let parts: Vec<String> = items
            .iter()
            .map(|item| item.definition_text(&self.construction))
            .collect::<Result<_, _>>()?;
        let label = self.construction.label(id).to_owned();
        self.define(&format!("{label} = {{{}}}", parts.join(", ")))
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
