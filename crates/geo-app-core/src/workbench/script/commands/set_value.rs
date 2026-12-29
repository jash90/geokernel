// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetValue.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/GeoImplicitCurve.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `SetValue`: a free object takes the value of another.

use super::{argument_error, count_error, Command};
use crate::workbench::input_box::equation_of_value;
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;
use geo_kernel::script::{saved::Property, text::literal};
use geo_kernel::{Construction, Def, Id, Kind};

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
        self.update_unsettled_below(list);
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
        if self.scripting.input_box_resets.len() < super::super::MAX_LINES {
            self.scripting.input_box_resets.insert(label.clone());
        }
        // `GeoInputBox.updateLinkedGeo` keeps a wrong text in the box
        if self.construction.editable_input_box_link(id).is_some() {
            if let Some(text) = value.text(&self.construction) {
                let _ = self.enter_in_input_box(id, &text, false);
                return Ok(());
            }
        }
        // A number selects an element of a drop-down list.
        if kind == Kind::List {
            // a boolean is a number here (`NumberValue`)
            let boolean = value.boolean(&self.construction).map(f64::from);
            let number = boolean.or_else(|| value.number(&self.construction));
            if let Some(n) = number.filter(|n| !n.is_nan()) {
                return self.select_element(id, n);
            }
        }
        // `P = RandomElement(L)` takes the first element of `L` equal to
        // the value (`AlgoRandomElement.setRandomValue`)
        let element = match &value {
            Arg::Object(from) => Some(self.construction.value(*from)),
            Arg::Number(n) => Some(geo_kernel::Value::Number(*n)),
            Arg::Point(x, y) => Some(geo_kernel::Value::Point { x: *x, y: *y }),
            _ => None,
        };
        if let Some(element) = &element {
            if self.set_random(id, |c| c.set_random_element(id, element)) {
                return Ok(());
            }
        }
        // `a = RandomBetween(0, 10)`: the command keeps the number when it
        // fits (`SetRandomValue`)
        if self.construction.random_root_values(id).is_some() {
            // a `Sequence` of a random command takes a list
            let c = &self.construction;
            let values = match value.list(c) {
                Some(items) if kind == Kind::List => Some(
                    items
                        .iter()
                        .map(|item| item.number(c).unwrap_or(f64::NAN))
                        .collect(),
                ),
                // `RandomPointIn` takes a point (`setRandomValue`)
                _ if kind == Kind::Point => match element {
                    Some(geo_kernel::Value::Point { x, y }) => Some(vec![x, y]),
                    Some(geo_kernel::Value::HomogeneousPoint { x, y, z }) => {
                        Some(vec![x / z, y / z])
                    }
                    _ => None,
                },
                _ if kind != Kind::List => value.number(c).map(|v| vec![v]),
                _ => None,
            };
            if let Some(values) = values {
                self.set_random(id, |c| c.set_random_root_values(id, &values, false));
            }
            return Ok(());
        }
        // A number, a boolean, a text or a function that reads no object is
        // independent in the reference (`isIndependent`), also when the
        // kernel keeps it as a constant expression: setting it then defines
        // it anew as a free object.
        let independent = def.is_free()
            || self.construction.is_independent_list(id)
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
        // GeoImplicitCurve.set accepts an equation or another implicit
        // curve. A function (also y = sin(x)) has no equation definition.
        // setUndefined keeps the live expression, but the XML writer omits
        // it, leaving an implicit element with no coefficients on reload.
        if kind == Kind::ImplicitCurve
            && matches!(def, Def::ImplicitCurve(_))
            && self.construction.reads(id).is_empty()
            && (matches!(value, Arg::Unnamed(Kind::Function))
                || matches!(value, Arg::Object(source) if self.construction.kind(source) == Kind::Function))
        {
            self.charge_items(self.construction.len())?;
            let saved = format!("$implicitCoefficients({label}, [])");
            let next = self
                .log
                .replaced(&label, &saved)
                .ok_or_else(|| argument_error(target))?;
            self.note_change();
            self.construction.set_undefined_until_computed(id);
            self.construction.retain_file_definition(id, &saved);
            self.log = next;
            self.version += 1;
            self.fire_update(&[id]);
            return Ok(());
        }
        if matches!(def, Def::Equation(_)) && self.construction.reads(id).is_empty() {
            let equation = match value {
                Arg::Object(source) => equation_of_value(&self.construction, kind, source),
                Arg::Unnamed(Kind::Line | Kind::Conic | Kind::Circle) => {
                    self.with_temporary(from, |c, source, _| equation_of_value(c, kind, source))?
                }
                _ => None,
            };
            if let Some(equation) = equation {
                let marker = geo_kernel::script::EQUATION_VALUE;
                return self.define(&format!("{label}: {equation} {marker}"));
            }
        }
        if !independent {
            if kind == Kind::Text && !self.is_fixed(id) {
                if let Some(text) = value.text(&self.construction) {
                    let latex = matches!(value, Arg::Object(source) if self.construction
                        .text_presentation(source).is_some_and(|style| style.latex));
                    if self
                        .construction
                        .set_text_until_computed(id, text, latex)
                        .is_some()
                    {
                        self.version += 1;
                        self.fire_update(&[id]);
                    }
                    return Ok(());
                }
            }
            let undefined = value.number(&self.construction).is_some_and(f64::is_nan);
            if undefined && matches!((kind, def), (Kind::List, Def::Expr(_))) {
                return self.define(&format!("{label} = If(false, {{}})"));
            }
            if undefined
                && matches!(
                    (kind, def),
                    (
                        Kind::Line | Kind::Conic,
                        Def::Equation(_) | Def::GeneralConic(_)
                    )
                )
            {
                if self.construction.set_undefined_until_computed(id).is_some() {
                    self.version += 1;
                    self.fire_update(&[id]);
                }
                return Ok(());
            }
            // An expression given the undefined number becomes undefined
            // for good (`undefine`); any other dependent object is left alone.
            if undefined && matches!(def, Def::Expr(_)) {
                match kind {
                    Kind::Number | Kind::Angle => {
                        return self.define(&format!("{label} = ?"));
                    }
                    Kind::Point => return self.define(&format!("{label} = $point(?, ?)")),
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
                // `setValueIndependent`: a numeric target (an angle is a
                // `GeoNumeric` too) takes `evaluateDouble` of any
                // `NumberValue`. A boolean is one (`GeoBoolean` implements
                // `GeoNumberValue`, `MyBoolean.isNumberValue`), and its
                // `getDouble` is 1 for true and 0 for false. It never reads
                // the defined flag and `setUndefined` leaves the value
                // false, so an undefined boolean is 0 and not `?`. A number
                // is read first, exactly as before; the written `true`, a
                // named boolean and a boolean expression all come here.
                let v = value
                    .number(&self.construction)
                    .or_else(|| value.boolean(&self.construction).map(f64::from))
                    .ok_or_else(|| argument_error(from))?;
                if v.is_nan() || !def.is_free() {
                    // `setValue(?)` leaves a free number undefined.
                    let number = if v.is_nan() {
                        "?".to_owned()
                    } else {
                        v.to_string()
                    };
                    // Define the double directly. Passing through a typed
                    // decimal first would run the dependents twice, including
                    // random draws and scripts that read the new value.
                    if !v.is_finite() {
                        return self.define(&format!("{label} = {number}"));
                    }
                    let rhs = format!("$double({number})");
                    self.define(&format!("{label} = {rhs}"))?;
                    // A loaded formula can suppress the layer and label
                    // mode. Restore them unless an update script has
                    // already installed another definition.
                    if let Some(new_id) = self.construction.id(&label) {
                        if self.log.rhs_of(&label) == Some(rhs.as_str()) {
                            self.discard_number_literal(new_id, &label);
                        }
                    }
                    return Ok(());
                }
                if self.has_immediate_root_update(id) {
                    self.put_number_with_root_update(id, v, true);
                } else {
                    self.changed(&[id], |w| w.set_number(id, v));
                }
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
                    // `GeoBoolean.set` goes through `setValue`, which calls
                    // `setDefinition(null)` first (112919f): a Boolean typed
                    // as `k = false` loses its `<expression>` with the first
                    // set, also `SetValue(k, false)`, `SetValue(k, 0)` or
                    // `SetValue(k, 7)`, and that is an undo step. A second
                    // set to the same value finds no definition and changes
                    // nothing, as a free number without its decimal does.
                    self.changed(&[id], |w| w.set_boolean_value(id, b));
                } else {
                    // The checkbox of the toolbar makes a free boolean; its
                    // definition delivers the update event.
                    self.define(&format!("{label} = $checkBox({b}, _)"))?;
                    // the new object has no literal of the file either
                    self.discard_boolean_literal(&label);
                }
                Ok(())
            }
            // `setValueIndependent` of the undefined number: `setUndefined`.
            (Kind::Point, value) if value.number(&self.construction).is_some_and(f64::is_nan) => {
                self.define(&format!("{label} = $point(?, ?)"))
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
                // `GeoList.set`: a value that is no list leaves the list
                // undefined.
                let Some(items) = value.list(&self.construction) else {
                    return self.define(&format!("{label} = ?"));
                };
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

    /// Runs `set`, which gives the random object `id` numbers, and tells
    /// whether it is one. Its update is journaled as an update when it
    /// settled something or an exception of a spline ended it: the numbers
    /// alone repeat neither.
    fn set_random(&mut self, id: Id, set: impl FnOnce(&mut Construction) -> bool) -> bool {
        let settles = self.construction.update_settles(id);
        // A step writes new numbers into the journal, here too early.
        let early = self.construction.has_splines();
        if early {
            self.note_change();
        }
        if !set(&mut self.construction) {
            return false;
        }
        if !early {
            self.note_change();
        }
        let c = &self.construction;
        if c.random_update_ran() && (settles || c.update_fault(id).is_some()) {
            if let Some(values) = c.random_root_values(id) {
                let label = c.label(id).to_owned();
                self.log.record_saved_property(Property::Update {
                    below: Some(label.clone()),
                    drawn: vec![(label, values)],
                });
            }
        }
        self.log.record_random_values(&self.construction);
        self.version += 1;
        self.fire_update(&[id]);
        true
    }

    /// `CmdSetValue.setValue3`: the element of a free list at a place, or
    /// the one after its last, becomes a copy of a value.
    fn set_list_element(
        &mut self,
        list: &str,
        index: &str,
        value_source: &str,
    ) -> Result<(), String> {
        let target = self.read(list)?;
        let place = self.read(index)?;
        let value = self.read_for_copy(value_source)?;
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
        let c = &self.construction;
        let mut pending = c.reads(id);
        let mut visited = std::collections::HashSet::new();
        let independent = loop {
            let Some(member) = pending.pop() else {
                break true;
            };
            if !c.label(member).starts_with('\0') {
                break false;
            }
            if visited.insert(member) {
                pending.extend(c.reads(member));
            }
        };
        let items = c
            .elements(id)
            .filter(|_| independent && c.kind(id) == Kind::List)
            .ok_or_else(|| argument_error(list))?;
        let len = items.len();
        let place = self
            .number_value(&place)
            .ok_or_else(|| argument_error(index))? as i32;
        let place = usize::try_from(place)
            .ok()
            .filter(|place| (1..=len + 1).contains(place))
            .ok_or_else(|| argument_error(index))?;
        let numeric = place <= len
            && super::super::args::element(&items, place - 1, super::super::MAX_DEPTH)
                .number(c)
                .is_some();
        let line = self.with_copy_buffer(|w, copy| {
            copy.push(&format!("{} = ", w.construction.label(id)))?;
            copy.list(len.max(place), |copy, k| {
                if k + 1 == place {
                    if numeric {
                        let number = w.number_value(&value).unwrap_or(f64::NAN);
                        return copy.push(&super::super::copy_number(number));
                    }
                    return w.freeze_copy_argument(value_source, &value, 0, copy);
                }
                let c = &w.construction;
                let list = c.elements(id).ok_or("the list cannot be copied")?;
                if let Some(member) = list.object(k) {
                    let label = c.label(member);
                    if !label.starts_with('\0') {
                        return copy.push(label);
                    }
                }
                copy.member(c, list, k, 0)
            })
        })?;
        self.define(&line)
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
