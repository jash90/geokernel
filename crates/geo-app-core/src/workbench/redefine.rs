//! A new definition of an object that is there (`Construction.replace`).

use super::Workbench;
use crate::errors::{CIRCULAR_DEFINITION, REPLACE_FAILED};
use crate::scriptlog::{Log, Protocol, Setting, Unfitted};
use geo_kernel::algo::path::PathDef;
use geo_kernel::algo::polygon::PolygonDef;
use geo_kernel::expr::Element;
use geo_kernel::kernel::{Construction, Def, EquationForm, Id, Kind, Value};
use geo_kernel::script::saved::Property;
use geo_kernel::script::{assignment_label, assignment_target};
use std::collections::BTreeSet;

/// The readers of a replaced object that a new definition looks at.
pub(super) const MAX_READERS: usize = 1 << 16;

/// The name of the new object while the old one still has its own.
const PROBE: &str = "Probe_";

/// The line of a free object named `label` with the value of `id`, as an
/// `<element>` without a command makes it.
pub(crate) fn frozen_object(c: &Construction, id: Id, label: &str) -> Option<String> {
    let kind = c.kind(id);
    if !matches!(
        kind,
        Kind::Point
            | Kind::Vector
            | Kind::Number
            | Kind::Angle
            | Kind::Boolean
            | Kind::Line
            | Kind::Text
    ) {
        return None;
    }
    if kind == Kind::Line && !c.value(id).is_defined() {
        return Some(format!("{label}: (?) * x + (?) * y = ?"));
    }
    let (sign, value) = super::script::frozen_geometry(c, id).ok()?;
    let unit = if kind == Kind::Angle { " rad" } else { "" };
    Some(match sign {
        ":" => format!("{label}: {value}"),
        _ => format!("{label} = {value}{unit}"),
    })
}

/// The value of a definition that reads its own object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum OwnValue {
    Number(f64),
    Boolean(bool),
    Point(f64, f64),
    Undefined,
}

/// What a new definition makes, computed beside the object that it replaces.
struct Probe {
    /// No algorithm makes it, though a slider names what bounds it.
    free: bool,
    kind: Kind,
    /// What `GeoElement.set` takes from it.
    value: Option<OwnValue>,
    /// The labels of everything that the definition reads.
    inputs: BTreeSet<String>,
}

/// The coordinates or the number that `GeoElement.set` takes from `id`.
fn own_value_of(c: &Construction, id: Id) -> Option<OwnValue> {
    let pair = |x: f64, y: f64| {
        if x.is_finite() && y.is_finite() {
            OwnValue::Point(x, y)
        } else {
            OwnValue::Undefined
        }
    };
    Some(match c.value(id) {
        Value::Number(v) if v.is_nan() => OwnValue::Undefined,
        Value::Number(v) => OwnValue::Number(v),
        Value::Bool(v) => OwnValue::Boolean(v),
        Value::Point { x, y } | Value::Vector { x, y } => pair(x, y),
        Value::HomogeneousPoint { x, y, z } => pair(x / z, y / z),
        Value::Line { a, b, .. } => pair(a, b),
        // `GeoPoint.set` takes the first two elements of a list.
        _ if c.kind(id) == Kind::List => {
            let list = c.elements(id)?;
            let at = |k| match (k < list.len()).then(|| list.get(k)).flatten() {
                Some(Element::Value(_, Value::Number(v))) => v,
                _ => f64::NAN,
            };
            pair(at(0), at(1))
        }
        Value::Undefined => OwnValue::Undefined,
        _ => return None,
    })
}

impl Workbench {
    /// Makes the new definition `line` of `target` under another name and
    /// takes it back. `None` when it makes nothing.
    fn probe_definition(&mut self, target: Id, line: &str) -> Option<Probe> {
        self.try_definition(target, line)?.ok()
    }

    /// The refusal of a definition that names its own object: that of the
    /// expression itself, which the reference evaluates first, or the one of
    /// `Construction.replace`. `None` when the definition, which the kernel
    /// refused with `error`, does not name it.
    pub(super) fn circular_refusal(
        &mut self,
        target: Id,
        line: &str,
        error: &str,
    ) -> Option<String> {
        // the copy of an object that the kernel cannot copy
        let is_missing = |error: &str| error == "this object cannot be assigned as an expression";
        let is_circular = ["cannot read itself", "a dependency cycle"]
            .iter()
            .any(|refusal| error.contains(refusal));
        if !is_circular && !(is_missing(error) && self.names_itself(target, line)) {
            return None;
        }
        Some(match self.try_definition(target, line) {
            Some(Err(error)) if !is_missing(&error) => error,
            _ => CIRCULAR_DEFINITION.into(),
        })
    }

    /// [`Self::probe_definition`] with the refusal of the definition.
    fn try_definition(&mut self, target: Id, line: &str) -> Option<Result<Probe, String>> {
        let c = &mut self.construction;
        let label = assignment_label(line)?;
        let start = line.find(label)? + label.len();
        // `(1, 2)` is a point or a vector by the first letter of the name.
        let name = match c.label(target).starts_with(char::is_lowercase) {
            true => PROBE.to_lowercase(),
            false => PROBE.to_owned(),
        };
        if c.id(&name).is_some() {
            return None;
        }
        let at = c.checkpoint();
        let made = geo_kernel::script::exec(c, &format!("{name}{}", &line[start..]));
        let probe = made.transpose().map(|made| {
            let made = made?;
            let mut inputs = BTreeSet::new();
            let mut open = c.reads(made);
            let mut seen = BTreeSet::new();
            while let Some(id) = open.pop() {
                if seen.insert(id) {
                    open.extend(c.reads(id));
                    inputs.insert(c.label(id).to_owned());
                }
            }
            Ok(Probe {
                free: c.def(made).is_free(),
                kind: c.kind(made),
                value: own_value_of(c, made),
                inputs,
            })
        });
        c.rollback(at).ok()?;
        probe
    }

    /// Whether the definition of `line` names `target` or an object that
    /// reads it.
    fn names_itself(&self, target: Id, line: &str) -> bool {
        let c = &self.construction;
        let Some(label) = assignment_label(line) else {
            return false;
        };
        let Some(start) = line.find(label).map(|at| at + label.len()) else {
            return false;
        };
        let names: BTreeSet<Id> = geo_kernel::expr::expression_names(&line[start..])
            .into_iter()
            .filter_map(|name| c.resolve_label(name))
            .collect();
        names.contains(&target)
            || names.iter().any(|&id| !c.reads(id).is_empty())
                && self
                    .dependents(&[target])
                    .iter()
                    .any(|label| c.id(label).is_some_and(|id| names.contains(&id)))
    }

    /// The object of `line` and the value it takes when the new definition
    /// reads the object itself: `Construction.replace` gives a free number,
    /// point, vector or Boolean the value once, and refuses any other
    /// object. `None` when the definition does not read the object.
    pub(super) fn own_value(&mut self, line: &str) -> Option<Result<(String, OwnValue), String>> {
        let target = assignment_target(&self.construction, line)?;
        if !self.names_itself(target, line) {
            return None;
        }
        let probe = self.probe_definition(target, line)?;
        let c = &self.construction;
        let label = c.label(target).to_owned();
        if probe.free || !probe.inputs.contains(&label) {
            return None;
        }
        let refused = |message: &str| Some(Err(message.to_owned()));
        if !c.is_independent(target) {
            return refused(CIRCULAR_DEFINITION);
        }
        let number = matches!(probe.kind, Kind::Number | Kind::Angle);
        let probe = match (c.slider_interval(target), probe.value) {
            // `GeoNumeric.extendMinMax` cuts a value below the interval while
            // it widens the other end, and the definition reads that one.
            (Some((min, max)), Some(OwnValue::Number(v)))
                if number && v < min && max.is_finite() =>
            {
                let old = c.value(target);
                self.construction.set_number(target, min).ok();
                let probe = self.probe_definition(target, line)?;
                if let Value::Number(old) = old {
                    self.construction.set_number(target, old).ok();
                }
                probe
            }
            _ => probe,
        };
        let c = &self.construction;
        let point = matches!(probe.kind, Kind::Point | Kind::Vector);
        let value = match (c.kind(target), probe.value) {
            (Kind::Number | Kind::Angle, value) if number => value,
            // `GeoBoolean.set`: 1 is true, any other number is false.
            (Kind::Boolean, Some(OwnValue::Number(v))) => Some(OwnValue::Boolean(v == 1.0)),
            (Kind::Boolean, Some(OwnValue::Undefined)) if number => Some(OwnValue::Boolean(false)),
            (Kind::Boolean, value) if probe.kind == Kind::Boolean => value,
            // `GeoPoint.set`: a number is a complex number, a list gives the
            // coordinates, and anything else throws.
            (Kind::Point, _) if probe.kind == Kind::Line => None,
            (Kind::Point, Some(OwnValue::Number(x))) => Some(OwnValue::Point(x, 0.0)),
            (Kind::Point, value) if point || number || probe.kind == Kind::List => value,
            // `GeoVector.set`: a line is a `GeoVec3D` too.
            (Kind::Vector, value) if point || probe.kind == Kind::Line => value,
            (Kind::Vector, _) => Some(OwnValue::Undefined),
            (Kind::Point | Kind::Boolean, _) => None,
            _ => return refused(CIRCULAR_DEFINITION),
        };
        match value {
            Some(value) => Some(Ok((label, value))),
            None => refused(REPLACE_FAILED),
        }
    }

    /// Gives the object the value of its new definition (see `own_value`).
    pub(super) fn take_own_value(&mut self, label: &str, value: OwnValue) -> Result<(), String> {
        let c = &self.construction;
        let id = c.id(label).ok_or(REPLACE_FAILED)?;
        let kind = c.kind(id);
        match value {
            OwnValue::Point(x, y) => {
                self.changed(&[id], |w| w.move_point(id, x, y));
                Ok(())
            }
            OwnValue::Boolean(value) => {
                self.changed(&[id], |w| w.set_boolean_value(id, value));
                Ok(())
            }
            OwnValue::Undefined => match kind {
                Kind::Vector => self.define(&format!("{label} = $vector(?, ?)")),
                Kind::Point => self.define(&format!("{label} = $point(?, ?)")),
                _ => self.set_value(label, "?"),
            },
            OwnValue::Number(v) => {
                let value = match v.is_infinite() {
                    true => format!("{}1 / 0", if v < 0.0 { "-" } else { "" }),
                    false => v.to_string(),
                };
                if !c.has_slider_bounds(id) {
                    return self.set_value(label, &value);
                }
                // `GeoNumeric.extendMinMax` widens the interval of a slider.
                let unit = if kind == Kind::Angle { " rad" } else { "" };
                self.define(&format!("{label} = {value}{unit}"))?;
                if let Some(id) = self.construction.id(label) {
                    self.discard_number_literal(id, label);
                }
                Ok(())
            }
        }
    }

    /// [`Self::own_value`] of a typed line, which is one undo step also when
    /// the value stays.
    pub(super) fn type_own_value(&mut self, line: &str) -> Option<Result<(), String>> {
        let (label, value) = match self.own_value(line)? {
            Ok(taken) => taken,
            Err(error) => return Some(Err(error)),
        };
        let group = self.begin_group();
        let result = self.take_own_value(&label, value);
        match result {
            Ok(()) => self.end_group_storing(group, true),
            Err(_) => self.abandon_group(group),
        }
        Some(result)
    }

    /// The labels of everything that the new definition `line` of `target`
    /// reads (`GeoElement.getAllPredecessors`).
    pub(super) fn new_inputs(&mut self, target: Id, line: &str) -> BTreeSet<String> {
        self.probe_definition(target, line)
            .map(|probe| probe.inputs)
            .unwrap_or_default()
    }

    /// The journals with `line`, a new definition of `target`, in the place
    /// of the old one and what it reads before it. The file that the reference
    /// reads again has only the last values, so the first journal has those of
    /// the inputs before the object too. Another object that needs an earlier
    /// value to be made again is there with the second one. `None` when the
    /// line cannot take that place.
    pub(super) fn replacements(
        &mut self,
        snapshot: &Log,
        target: Id,
        line: &str,
        inputs: &BTreeSet<String>,
        order: Option<Protocol>,
    ) -> Option<Vec<Log>> {
        let c = &self.construction;
        let label = c.label(target);
        let mut nexts: Vec<Log> = Vec::new();
        for values in [true, false] {
            let moved = snapshot.with_inputs_first(label, inputs, values);
            let reorders = moved.as_ref().is_some_and(|moved| moved.reorders);
            let mut ordered = moved.map_or_else(|| snapshot.clone(), |moved| moved.log);
            if let Some(order) = &order {
                ordered.protocol = order.clone();
            } else if reorders {
                ordered.protocol.keep_order(c);
            }
            if let Some((_, outputs)) = snapshot.define_entry(label) {
                ordered.protocol.exchange(outputs, &[label.to_owned()]);
            }
            nexts.extend(ordered.replaced(label, line));
        }
        if nexts.is_empty() {
            let (_, rhs) = line.split_once('=')?;
            let rhs = rhs.trim();
            let group = matches!(c.def(target), Def::Analysis(def) if def.removable_slot().is_some())
                || snapshot
                    .define_entry(label)
                    .is_some_and(|(_, outputs)| outputs.len() > 1)
                || line.starts_with('{')
                || geo_kernel::script::multi_output_count(c, rhs)
                    .is_some_and(|count| count.is_ok_and(|count| count > 1));
            if !group {
                return None;
            }
            let arguments = match geo_kernel::script::split_call(rhs) {
                Some((_, arguments)) => arguments,
                None => geo_kernel::expr::expression_names(rhs),
            };
            let named: Vec<_> = arguments
                .into_iter()
                .filter_map(|arg| c.resolve_label(arg))
                .map(|id| c.label(id))
                .collect();
            nexts.push(snapshot.replaced_after_inputs(label, line, &named)?);
        }
        // A new definition is a new algorithm with a registry of its own: it
        // makes its own constant and the old one stays a plain number.
        if let Some(constant) = c.arbitrary_constant_of(target) {
            for next in &mut nexts {
                next.release_arbitrary_constant(c.label(constant));
            }
        }
        Some(nexts)
    }

    /// [`Self::restore_redefined`] with the first journal that can be read,
    /// also with a reader that makes other outputs from the new object.
    pub(super) fn restore_replaced(
        &mut self,
        mut nexts: Vec<Log>,
        target: Id,
        line: &str,
        whole: bool,
        by_slider: &mut bool,
    ) -> Result<(), Option<String>> {
        nexts.dedup();
        let notice = self.notice.clone();
        for next in &nexts {
            self.notice.clone_from(&notice);
            match self.restore_redefined_noting(next.clone(), target, line, whole, by_slider) {
                Err(None) => {}
                done => return done,
            }
        }
        let lost = self.lost_commands(target, line);
        let mut refused = false;
        for mut next in nexts {
            next.drop_labels(&lost);
            let fitted = match next.refitted(&self.construction) {
                Ok(fitted) => fitted,
                Err(reason) => {
                    refused |= matches!(reason, Unfitted::Refused);
                    continue;
                }
            };
            self.notice.clone_from(&notice);
            match self.restore_redefined_noting(fitted, target, line, whole, by_slider) {
                Err(None) => {}
                done => return done,
            }
        }
        // The reference takes a definition that only the journal cannot have,
        // so the document stays as it is.
        Err((!refused).then(|| REPLACE_FAILED.to_owned()))
    }

    /// The labels of the protocol after `Construction.prepareReplace`: the
    /// object goes as far behind as its readers allow, and the `inputs` of
    /// its new definition go before it. `None` when nothing moves.
    pub(super) fn order_with_inputs(
        &mut self,
        target: Id,
        inputs: &BTreeSet<String>,
    ) -> Option<Protocol> {
        let gone = match self.is_read_side(target) {
            true => BTreeSet::new(),
            false => self.log.siblings_of(&self.construction, target),
        };
        let c = &mut self.construction;
        let inputs = inputs.iter().filter_map(|label| c.id(label)).collect();
        let before: Vec<Id> = c.protocol_elements().collect();
        let step = c.step();
        if !c.place_behind_inputs(target, inputs, &gone) {
            return None;
        }
        let mut order = self.log.protocol.clone();
        order.keep_order(c);
        c.arrange_protocol(&before);
        c.go_to_step(step);
        Some(order)
    }

    /// The points on paths and in regions that depend on `target`, with their
    /// places.
    pub(super) fn path_points_over(&self, target: Id) -> Vec<(String, f64, f64)> {
        let readers = self.dependent_ids(&[target], &mut { MAX_READERS });
        self.placed_points(readers.into_iter())
    }

    /// All points on paths and in regions, with their places.
    pub(super) fn path_points(&self) -> Vec<(String, f64, f64)> {
        self.placed_points(self.construction.ids())
    }

    fn placed_points(&self, ids: impl Iterator<Item = Id>) -> Vec<(String, f64, f64)> {
        let c = &self.construction;
        ids.filter(|&id| {
            matches!(
                c.def(id),
                Def::Path(PathDef::On { .. } | PathDef::InRegion { .. })
            )
        })
        .filter_map(|id| match c.value(id) {
            Value::Point { x, y } => Some((c.label(id).to_owned(), x, y)),
            _ => None,
        })
        .collect()
    }

    /// `Construction.replace` reads the construction again: a point on a path
    /// gets the place that its `<element>` has and goes from there to the
    /// path as it is now.
    pub(super) fn keep_path_points(&mut self, points: Vec<(String, f64, f64)>) {
        for (label, x, y) in points {
            let c = &mut self.construction;
            let Some(id) = c.id(&label).filter(|&id| {
                matches!(
                    c.def(id),
                    Def::Path(PathDef::On { .. } | PathDef::InRegion { .. })
                )
            }) else {
                continue;
            };
            if c.value(id) != (Value::Point { x, y }) && c.move_point(id, x, y).is_ok() {
                self.log
                    .record_update(&self.construction, &label, Setting::Point(x, y));
                self.version += 1;
            }
        }
    }

    /// Whether algorithms read `target` (`GeoElement.hasChildren`), as those
    /// of its sides do a polygon.
    pub(super) fn has_children(&self, target: Id) -> bool {
        let c = &self.construction;
        c.kind(target) == Kind::Polygon || c.algorithm_dependents(target).next().is_some()
    }

    /// Whether `target` is the side of a polygon and others read it. The file
    /// has no command for the side alone, so the construction with its new
    /// definition cannot be read.
    pub(super) fn is_read_side(&self, target: Id) -> bool {
        let c = &self.construction;
        c.kind(target) == Kind::Segment
            && c.output_owner(target)
                .is_some_and(|owner| c.kind(owner) == Kind::Polygon)
            && c.algorithm_dependents(target).next().is_some()
    }

    /// The regular polygon with the vertex `target`.
    pub(super) fn regular_polygon_of(&self, target: Id) -> Option<Id> {
        let c = &self.construction;
        matches!(
            c.def(target),
            Def::Polygon(PolygonDef::RegularVertex { .. })
        )
        .then(|| c.output_owner(target))
        .flatten()
    }

    /// A line keeps the form of its equation in another line, and a conic
    /// (`GeoElement.setAllVisualProperties`).
    pub(super) fn carry_equation_form(
        &mut self,
        label: &str,
        kind: Kind,
        form: Option<EquationForm>,
    ) {
        let c = &mut self.construction;
        let conic = |kind| matches!(kind, Kind::Conic | Kind::Circle);
        // the line of a command shows its implicit equation
        let default = (kind == Kind::Line).then_some(EquationForm::Implicit);
        let form = form.or_else(|| default.clone());
        let Some((id, form)) = c.id(label).zip(form).filter(|(id, form)| {
            let new = c.kind(*id);
            (kind == Kind::Line && new == Kind::Line || conic(kind) && conic(new))
                && c.equation_form(*id).or(default.as_ref()) != Some(form)
        }) else {
            return;
        };
        let property = Property::EquationForm {
            label: c.label(id).to_owned(),
            form,
        };
        if property.apply(c).is_ok() {
            self.log.record_saved_property(property);
            self.version += 1;
        }
    }

    /// A new definition that the construction cannot be read with: the object
    /// keeps its definition, in the order that was made for the new one, and
    /// loses the other outputs of its command (`prepareReplace`). No step is
    /// stored.
    pub(super) fn fail_redefinition(&mut self, target: Id, inputs: &BTreeSet<String>) -> String {
        if let Some(polygon) = self.regular_polygon_of(target) {
            // The file read after the failure has no polygon for the vertex.
            self.without_checkpoint(|w| w.delete(polygon));
            return REPLACE_FAILED.into();
        }
        if self.has_children(target) {
            let order = self.order_with_inputs(target, inputs);
            // the sides of a polygon have commands of their own
            let line = (!self.is_read_side(target))
                .then(|| self.log.line_without_siblings(&self.construction, target))
                .flatten()
                .and_then(|line| {
                    let label = self.construction.label(target);
                    Some((self.log.replaced(label, &line)?, line))
                });
            if order.is_some() || line.is_some() {
                self.without_checkpoint(|w| w.keep_definition(target, order, line));
            }
        }
        REPLACE_FAILED.into()
    }

    fn keep_definition(
        &mut self,
        target: Id,
        order: Option<Protocol>,
        line: Option<(Log, String)>,
    ) {
        if let Some((mut next, line)) = line {
            if let Some(order) = &order {
                next.protocol = order.clone();
            }
            let label = self.construction.label(target);
            if let Some((_, old)) = self.log.define_entry(label) {
                let first = next.define_entry(label).map(|(_, new)| new[..1].to_vec());
                next.protocol.exchange(old, &first.unwrap_or_default());
            }
            if self.restore_redefined(next, target, &line, true).is_ok() {
                self.view_ids = None;
                return;
            }
        }
        if let Some(order) = order {
            self.log.protocol = order;
            self.log.protocol.arrange(&mut self.construction);
        }
        // the reference reads the construction again
        self.view_ids = None;
        self.objects_changed();
        self.version += 1;
    }
}
