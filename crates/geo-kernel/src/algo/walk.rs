// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSequence.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoZip.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIterationList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIteration.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Sequence` and `Zip` of an expression that makes a geometric object by a
//! command (`Sequence(Circle(A, k), k, 1, 3)`). The expression is a hidden
//! object that reads hidden free variables. For every value the variables
//! take, the objects between the variables and the expression are
//! recomputed, as `AlgoSequence` and `AlgoZip` update the algorithms that
//! read their local variables, and the expression is copied into the list.

use crate::expr::Slot;
use crate::kernel::locus::{chain, Saved};
use crate::kernel::{Construction, Def, Error, Id, IdList, Kind, Value};

/// `Kernel.MIN_PRECISION`, the slack of the bounds of `Sequence`.
const MIN_PRECISION: f64 = 1e-5;

/// A walk: `Sequence(element, var, from, to[, step])`, read from `args` as
/// `[element, var, from, to, step?]`, or `Zip(element, var, list, ...)`,
/// read as `[element, var, list, var, list, ...]`, or an iteration of a
/// command expression, read as `[element, var, ..., var, seeds, count]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkDef {
    pub(crate) zip: bool,
    pub(crate) iteration: Option<Iteration>,
    pub(crate) args: IdList,
}

/// Which iteration a walk runs: `AlgoIterationList` or `AlgoIteration`,
/// which start their local variables from different seeds. The walk of
/// `Iteration` holds the values up to the result, which is its last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Iteration {
    List,
    Last,
}

/// The kinds an iteration of a command expression carries from one step
/// to the next: values whose readers read nothing but the value.
const ITERATED: &[Kind] = &[
    Kind::Number,
    Kind::Boolean,
    Kind::Point,
    Kind::Vector,
    Kind::Line,
    Kind::Segment,
    Kind::Ray,
    Kind::Circle,
    Kind::Conic,
];

/// The elements a walk made.
#[derive(Clone, Debug)]
pub struct WalkData {
    pub(crate) slots: Vec<Slot>,
    len: u32,
    pub(crate) revision: u64,
    defined: bool,
}

impl WalkDef {
    pub(crate) fn check(self, c: &Construction) -> Result<(), Error> {
        const ELEMENT: &[Kind] = &[
            Kind::Number,
            Kind::Angle,
            Kind::Boolean,
            Kind::Point,
            Kind::Vector,
            Kind::Segment,
            Kind::Line,
            Kind::Ray,
            Kind::Circle,
            Kind::Conic,
            Kind::Polygon,
            Kind::PolyLine,
            Kind::Arc,
            Kind::Sector,
            Kind::Function,
            Kind::List,
        ];
        const VARIABLE: &[Kind] = &[Kind::Number, Kind::Point];
        let ids = c.list(self.args);
        let Some((&element, rest)) = ids.split_first() else {
            return Err(Error::BadIndex(0));
        };
        c.expect(element, ELEMENT)?;
        if self.iteration.is_some() {
            let [vars @ .., seeds, count] = rest else {
                return Err(Error::BadIndex(ids.len().min(255) as u8));
            };
            if vars.is_empty() {
                return Err(Error::BadIndex(1));
            }
            c.expect(element, ITERATED)?;
            // a step sets every variable to a value of the expression
            for &var in vars {
                c.expect(var, ITERATED)?;
                if c.kind(var) != c.kind(element) {
                    return Err(Error::WrongKind {
                        label: c.label(var).to_string(),
                        expected: ITERATED,
                        found: c.kind(var),
                    });
                }
            }
            c.expect(*seeds, &[Kind::List])?;
            c.expect(*count, &[Kind::Number])?;
        } else if self.zip {
            if rest.is_empty() || rest.len() % 2 != 0 {
                return Err(Error::BadIndex(ids.len().min(255) as u8));
            }
            for pair in rest.chunks(2) {
                c.expect(pair[0], VARIABLE)?;
                c.expect(pair[1], &[Kind::List])?;
            }
        } else {
            if !(3..=4).contains(&rest.len()) {
                return Err(Error::BadIndex(ids.len().min(255) as u8));
            }
            c.expect(rest[0], &[Kind::Number])?;
            for &bound in &rest[1..] {
                c.expect(bound, &[Kind::Number, Kind::Angle])?;
            }
        }
        Ok(())
    }

    /// The bounds of the variable of `Sequence`: `from`, `to` and `step`.
    /// `None` when a bound is undefined or the values are too many.
    fn sequence_bounds(c: &Construction, bounds: &[Id]) -> Option<(f64, f64, f64)> {
        let number = |id: Id| c.number(id).unwrap_or(f64::NAN);
        let (f, t) = (number(bounds[0]), number(bounds[1]));
        let s = bounds.get(2).map_or(1.0, |&id| number(id));
        if f.is_nan() || t.is_nan() || s.is_nan() {
            return None;
        }
        if (t - f) * s <= -MIN_PRECISION {
            // no value: a step of 0 takes none
            return Some((f, t, 0.0));
        }
        if ((t - f) / s).is_infinite() || ((t - f) / s).abs() > crate::expr::MAX_ELEMENTS as f64 {
            return None;
        }
        Some((f, t, s))
    }

    /// The value the variable of a walk takes at `k` for the list `list`.
    fn zip_value(c: &Construction, list: Id, var: Id, k: usize) -> Value {
        let value = c
            .elements(list)
            .and_then(|l| l.get(k))
            .map_or(Value::Undefined, |e| match e {
                crate::expr::Element::Value(_, value) => value,
                _ => Value::Undefined,
            });
        match (c.kind(var), value) {
            (Kind::Number, Value::Number(_)) | (Kind::Point, Value::Point { .. }) => value,
            _ => Value::Undefined,
        }
    }

    /// The elements for the current construction, and the list value. The
    /// values of the variables are made one step at a time, as
    /// `AlgoSequence` steps them: from `from` by `step` while within `to`, a
    /// value close to a whole number made whole; every step, and every
    /// element it copies, is charged to the work of the evaluation.
    pub(crate) fn record(self, c: &mut Construction) -> WalkData {
        if let Some(form) = self.iteration {
            return self.record_iteration(c, form);
        }
        let ids = c.list(self.args).to_vec();
        let element = ids[0];
        let kind = c.kind(element);
        let vars: Vec<Id> = if self.zip {
            ids[1..].iter().step_by(2).copied().collect()
        } else {
            vec![ids[1]]
        };
        let lists: Vec<Id> = if self.zip {
            ids[2..].iter().step_by(2).copied().collect()
        } else {
            Vec::new()
        };
        let undefined = WalkData {
            slots: Vec::new(),
            len: 0,
            revision: crate::expr::new_list_value_revision(),
            defined: false,
        };
        // a zip walks the shortest list; a sequence its range
        let (zip_len, bounds) = if self.zip {
            let Some(n) = lists
                .iter()
                .map(|&l| c.elements(l).map(|l| l.len()))
                .min()
                .flatten()
            else {
                return undefined;
            };
            (n, (0.0, 0.0, 0.0))
        } else {
            let Some(bounds) = Self::sequence_bounds(c, &ids[2..]) else {
                return undefined;
            };
            (0, bounds)
        };
        // the objects a value of a variable changes, in evaluation order
        let mut order: Vec<usize> = vars.iter().flat_map(|&v| chain(c, element, v)).collect();
        order.sort_unstable_by_key(|&i| c.evaluation_rank(Id(i)));
        order.dedup();
        let mut saved_ids = order.clone();
        saved_ids.extend(vars.iter().map(|v| v.0));
        // a function copy reads these as the values of the step
        let mut fixed: Vec<Id> = saved_ids.iter().map(|&i| Id(i)).collect();
        fixed.sort_unstable();
        let end = crate::expr::deadline_from(crate::expr::work_done());
        let slots = crate::expr::with_work_deadline(end, || {
            let saved = Saved::with_expression_results(c, &saved_ids)?;
            let mut slots = Vec::new();
            let mut rows = Vec::new();
            let (from, to, step) = bounds;
            let mut v = from;
            let mut complete = true;
            for k in 0.. {
                if self.zip {
                    if k >= zip_len {
                        break;
                    }
                } else if !((step > 0.0 && v <= to + MIN_PRECISION)
                    || (step < 0.0 && v >= to - MIN_PRECISION))
                {
                    break;
                }
                crate::expr::charge(1 + order.len() as u64);
                if crate::expr::work_done() >= end
                    || slots.len() as u64 >= crate::expr::MAX_ELEMENTS
                {
                    complete = false;
                    break;
                }
                if self.zip {
                    for (&var, &list) in vars.iter().zip(&lists) {
                        let value = Self::zip_value(c, list, var, k);
                        c.set_walk_variable(var, value);
                    }
                } else {
                    c.set_walk_variable(vars[0], Value::Number(v));
                    v += step;
                    if crate::expr::math::is_integer(v) {
                        v = crate::expr::math::java_round(v) as f64;
                    }
                }
                for &i in &order {
                    recompute(c, i);
                }
                let slot = match kind {
                    Kind::Function => function_copy(c, element, &fixed),
                    Kind::List => match copy_row(c, element, &mut rows, &fixed) {
                        Some(row) => Some(row),
                        None => {
                            complete = false;
                            break;
                        }
                    },
                    _ => detached(c, element),
                }
                .unwrap_or_else(|| Slot::undefined(kind));
                crate::expr::charge(slot.copy_cost());
                slots.push(slot);
            }
            restore(c, saved, &order);
            if !complete || crate::expr::work_done() >= end {
                return None;
            }
            let len = slots.len() as u32;
            for slot in slots.iter_mut().chain(&mut rows) {
                if slot.run().is_some() {
                    slot.start += len;
                }
            }
            slots.append(&mut rows);
            Some((slots, len))
        });
        match slots {
            Some((slots, len)) => WalkData {
                slots,
                len,
                revision: crate::expr::new_list_value_revision(),
                defined: true,
            },
            None => undefined,
        }
    }
}

impl WalkDef {
    /// The values of an iteration (`AlgoIterationList.createNewList`,
    /// `AlgoIteration.updateListItems`): the seeds up to `n + 1` values, then
    /// one value of the expression per step, with the local variables
    /// shifted by one each step and the last one set to the latest value.
    fn record_iteration(self, c: &mut Construction, form: Iteration) -> WalkData {
        let ids = c.list(self.args).to_vec();
        let (element, vars, seeds_id, count) = match ids.as_slice() {
            [element, vars @ .., seeds, count] => (*element, vars.to_vec(), *seeds, *count),
            _ => unreachable!("checked iteration arguments"),
        };
        let kind = c.kind(element);
        let undefined = WalkData {
            slots: Vec::new(),
            len: 0,
            revision: crate::expr::new_list_value_revision(),
            defined: false,
        };
        let seeds: Vec<Value> = match c.elements(seeds_id) {
            Some(list) => (0..list.len())
                .map(|k| match list.get(k) {
                    Some(crate::expr::Element::Value(_, value)) => value,
                    _ => Value::Undefined,
                })
                .collect(),
            None => return undefined,
        };
        let Some(n) = c.number(count).filter(|n| n.is_finite()) else {
            return undefined;
        };
        let iterations = crate::expr::math::java_round(n) as i32;
        if iterations < 0 || vars.len() > seeds.len() {
            return undefined;
        }
        let size = iterations as usize + 1;
        if size as u64 > crate::expr::MAX_ELEMENTS {
            return undefined;
        }
        let slot = |value: Value| match value {
            Value::Undefined => Slot::undefined(kind),
            _ if kind == Kind::Point => Slot::point(value),
            _ => Slot::with_value(kind, value),
        };
        // circles and conics carry their records from step to step
        let conic = matches!(kind, Kind::Circle | Kind::Conic);
        let mut slots: Vec<Slot> = seeds
            .iter()
            .enumerate()
            .take(size)
            .map(|(k, &v)| match crate::expr::list_element(c, seeds_id, k) {
                Some((seed, _)) if conic && seed.kind == kind => seed,
                _ => slot(v),
            })
            .collect();
        if size <= seeds.len() {
            return WalkData {
                len: slots.len() as u32,
                slots,
                revision: crate::expr::new_list_value_revision(),
                defined: true,
            };
        }
        // the window of the local variables before the first shift
        let k = vars.len();
        let mut window: Vec<Value> = vec![Value::Undefined; k];
        match form {
            Iteration::List => {
                window[1..].copy_from_slice(&seeds[..k - 1]);
            }
            Iteration::Last => {
                for j in 1..k {
                    window[j] = seeds[seeds.len() - k + j - 1];
                }
            }
        }
        let record = |c: &Construction, k: usize| {
            conic
                .then(|| crate::expr::list_element(c, seeds_id, k))
                .flatten()
                .and_then(|(_, record)| record)
        };
        let mut records: Vec<_> = match form {
            Iteration::List => (0..k)
                .map(|j| j.checked_sub(1).and_then(|j| record(c, j)))
                .collect(),
            Iteration::Last => (0..k)
                .map(|j| {
                    (j >= 1)
                        .then(|| record(c, seeds.len() - k + j - 1))
                        .flatten()
                })
                .collect(),
        };
        let mut latest_record = record(c, seeds.len() - 1);
        let mut latest = seeds[seeds.len() - 1];
        let mut order: Vec<usize> = vars.iter().flat_map(|&v| chain(c, element, v)).collect();
        order.sort_unstable_by_key(|&i| c.evaluation_rank(Id(i)));
        order.dedup();
        let mut saved_ids = order.clone();
        saved_ids.extend(vars.iter().map(|v| v.0));
        let end = crate::expr::deadline_from(crate::expr::work_done());
        let made = crate::expr::with_work_deadline(end, || {
            let saved = Saved::with_expression_results(c, &saved_ids)?;
            let mut complete = true;
            for _ in seeds.len()..size {
                crate::expr::charge(1 + order.len() as u64);
                if crate::expr::work_done() >= end {
                    complete = false;
                    break;
                }
                window.rotate_left(1);
                window[k - 1] = latest;
                records.rotate_left(1);
                records[k - 1] = latest_record;
                for ((&var, &value), &record) in vars.iter().zip(&window).zip(&records) {
                    c.set_walk_variable(var, value);
                    if conic {
                        c.set_walk_conic(var, record);
                    }
                }
                for &i in &order {
                    recompute(c, i);
                }
                latest = c.value(element);
                latest_record = if conic { c.conic(element) } else { None };
                let made = detached(c, element).unwrap_or_else(|| Slot::undefined(kind));
                crate::expr::charge(made.copy_cost());
                slots.push(made);
            }
            for &var in &vars {
                c.set_walk_conic(var, None);
            }
            restore(c, saved, &order);
            (complete && crate::expr::work_done() < end).then_some(())
        });
        match made {
            Some(()) => WalkData {
                len: slots.len() as u32,
                slots,
                revision: crate::expr::new_list_value_revision(),
                defined: true,
            },
            None => undefined,
        }
    }
}

impl WalkData {
    pub(crate) fn value(&self) -> Value {
        if self.defined {
            Value::List { len: self.len }
        } else {
            Value::Undefined
        }
    }

    pub(crate) fn same(&self, other: &WalkData) -> bool {
        self.defined == other.defined
            && self.len == other.len
            && crate::expr::same_slots(&self.slots, &other.slots)
    }
}

/// [`recompute`](crate::kernel::locus::recompute), which leaves the record of
/// an equation (`x^2 + y^2 = Distance(A, B)`) as it is.
fn recompute(c: &mut Construction, i: usize) {
    let Def::Equation(d) = c.def(Id(i)) else {
        return crate::kernel::locus::recompute(c, i);
    };
    let record = c.conic(Id(i)).unwrap_or_default();
    let (changed, value, record) = crate::expr::equation::recompute(c, d, record);
    if changed {
        c.set_walk_variable(Id(i), value);
        c.set_walk_conic(Id(i), record);
    }
}

fn restore(c: &mut Construction, saved: Saved, order: &[usize]) {
    saved.restore(c, order);
    for &i in order {
        if matches!(c.def(Id(i)), Def::Equation(_)) {
            recompute(c, i);
            c.set_walk_conic(Id(i), None);
        }
    }
}

/// The list `id` with its elements as they are now: one that a variable
/// changes (`fixed`) is no longer the object when the walk goes on.
fn copy_row(c: &Construction, id: Id, rows: &mut Vec<Slot>, fixed: &[Id]) -> Option<Slot> {
    let Value::List { len } = c.value(id) else {
        return Some(Slot::undefined(Kind::List));
    };
    let source = crate::expr::list_slots(c, id)?;
    if (rows.len() + source.len()) as u64 > crate::expr::MAX_ELEMENTS
        || !crate::expr::reserve_work(source.len() as u64)
    {
        return None;
    }
    let start = rows.len() as u32;
    crate::expr::list::copy_tree(source, 0, len, rows, None);
    for slot in &mut rows[start as usize..] {
        let changed = |id: &Id| fixed.binary_search(id).is_ok();
        if let Some(id) = slot.object_id().filter(changed) {
            let copy = match slot.kind {
                Kind::Function => function_copy(c, id, fixed),
                Kind::Text => slot.text_value().map(|text| Slot::text(text, None)),
                _ => detached(c, id),
            };
            *slot = copy.unwrap_or_else(|| Slot::undefined(slot.kind));
        }
    }
    Some(Slot::list(start, len))
}

/// The current state of `id` as a list element of its own, which reads no
/// object (`AlgoSequence` copies the expression).
fn detached(c: &Construction, id: Id) -> Option<Slot> {
    crate::expr::list::Slot::detached(c, id)
}

/// The function `id` as a list element of its own (`AlgoSequence` copies
/// the expression): its tree, reading the objects of the walk as the values
/// they hold now.
fn function_copy(c: &Construction, id: Id, fixed: &[Id]) -> Option<Slot> {
    if !c.value(id).is_defined() {
        return None;
    }
    let tree = crate::expr::function_object_entry(c, id)?;
    crate::expr::frozen_function(c, tree, fixed).map(Slot::function_copy)
}

#[cfg(test)]
mod tests {
    use crate::expr::{with_work_limit, work_done, MAX_OVERRUN};
    use crate::kernel::Value;
    use crate::script;

    /// A walk charges every step and every copy: past the work limit of
    /// the update it stops, and the list is undefined.
    #[test]
    fn a_walk_stops_at_the_work_limit() {
        let mut c = script::load("A = (1, 2)\nn = 2\nl = Sequence(Circle(A, k), k, 1, n)").unwrap();
        let (n, l) = (c.id("n").unwrap(), c.id("l").unwrap());
        const LIMIT: u64 = 20_000;
        let before = work_done();
        with_work_limit(LIMIT, || c.set_number(n, 900_000.0)).unwrap();
        assert!(work_done() - before <= 4 * (LIMIT + MAX_OVERRUN));
        assert_eq!(c.value(l), Value::Undefined);
        // within the limit the walk is made again
        with_work_limit(LIMIT, || c.set_number(n, 3.0)).unwrap();
        assert_eq!(c.value(l), Value::List { len: 3 });
    }
}
