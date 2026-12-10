// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSequence.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoZip.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Sequence` and `Zip` of an expression that makes a geometric object by a
//! command (`Sequence(Circle(A, k), k, 1, 3)`). The expression is a hidden
//! object that reads hidden free variables. For every value the variables
//! take, the objects between the variables and the expression are
//! recomputed, as `AlgoSequence` and `AlgoZip` update the algorithms that
//! read their local variables, and the expression is copied into the list.

use crate::expr::Slot;
use crate::kernel::locus::{chain, recompute, Saved};
use crate::kernel::{Construction, Error, Id, IdList, Kind, Value};

/// `Kernel.MIN_PRECISION`, the slack of the bounds of `Sequence`.
const MIN_PRECISION: f64 = 1e-5;

/// A walk: `Sequence(element, var, from, to[, step])`, read from `args` as
/// `[element, var, from, to, step?]`, or `Zip(element, var, list, ...)`,
/// read as `[element, var, list, var, list, ...]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkDef {
    pub(crate) zip: bool,
    pub(crate) args: IdList,
}

/// The elements a walk made.
#[derive(Clone, Debug)]
pub struct WalkData {
    pub(crate) slots: Vec<Slot>,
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
        ];
        const VARIABLE: &[Kind] = &[Kind::Number, Kind::Point];
        let ids = c.list(self.args);
        let Some((&element, rest)) = ids.split_first() else {
            return Err(Error::BadIndex(0));
        };
        c.expect(element, ELEMENT)?;
        if self.zip {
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

    /// The values of the variable of `Sequence`, as `AlgoSequence` steps
    /// them: from `from` by `step` while within `to`, a value close to a
    /// whole number made whole. `None` when a bound is undefined or there
    /// are too many.
    fn sequence_values(c: &Construction, bounds: &[Id]) -> Option<Vec<f64>> {
        let number = |id: Id| c.number(id).unwrap_or(f64::NAN);
        let (f, t) = (number(bounds[0]), number(bounds[1]));
        let s = bounds.get(2).map_or(1.0, |&id| number(id));
        if f.is_nan() || t.is_nan() || s.is_nan() {
            return None;
        }
        if (t - f) * s <= -MIN_PRECISION {
            return Some(Vec::new());
        }
        if ((t - f) / s).is_infinite() || ((t - f) / s).abs() > crate::expr::MAX_ELEMENTS as f64 {
            return None;
        }
        let mut values = Vec::new();
        let mut v = f;
        while (s > 0.0 && v <= t + MIN_PRECISION) || (s < 0.0 && v >= t - MIN_PRECISION) {
            if values.len() as u64 >= crate::expr::MAX_ELEMENTS {
                return None;
            }
            values.push(v);
            v += s;
            if crate::expr::math::is_integer(v) {
                v = crate::expr::math::java_round(v) as f64;
            }
        }
        Some(values)
    }

    /// The elements for the current construction, and the list value.
    pub(crate) fn record(self, c: &mut Construction) -> WalkData {
        let ids = c.list(self.args).to_vec();
        let element = ids[0];
        let kind = c.kind(element);
        let vars: Vec<Id> = if self.zip {
            ids[1..].iter().step_by(2).copied().collect()
        } else {
            vec![ids[1]]
        };
        let undefined = WalkData {
            slots: Vec::new(),
            revision: crate::expr::new_list_value_revision(),
            defined: false,
        };
        // one value per variable and step: a number, or a point of a list
        let steps: Vec<Vec<Value>> = if self.zip {
            let lists: Vec<_> = ids[2..].iter().step_by(2).map(|&l| c.elements(l)).collect();
            let Some(n) = lists
                .iter()
                .map(|l| l.as_ref().map(|l| l.len()))
                .min()
                .flatten()
            else {
                return undefined;
            };
            (0..n)
                .map(|k| {
                    lists
                        .iter()
                        .zip(&vars)
                        .map(|(list, &var)| {
                            let value = list.as_ref().and_then(|l| l.get(k)).map_or(
                                Value::Undefined,
                                |e| match e {
                                    crate::expr::Element::Value(_, value) => value,
                                    _ => Value::Undefined,
                                },
                            );
                            match (c.kind(var), value) {
                                (Kind::Number, Value::Number(_)) => value,
                                (Kind::Point, Value::Point { .. }) => value,
                                _ => Value::Undefined,
                            }
                        })
                        .collect()
                })
                .collect()
        } else {
            let Some(values) = Self::sequence_values(c, &ids[2..]) else {
                return undefined;
            };
            values.into_iter().map(|v| vec![Value::Number(v)]).collect()
        };
        // the objects a value of a variable changes, in evaluation order
        let mut order: Vec<usize> = vars.iter().flat_map(|&v| chain(c, element, v)).collect();
        order.sort_unstable_by_key(|&i| c.evaluation_rank(Id(i)));
        order.dedup();
        let mut saved_ids = order.clone();
        saved_ids.extend(vars.iter().map(|v| v.0));
        let end = crate::expr::work_done().saturating_add(crate::expr::MAX_EVALUATION_WORK);
        let slots = crate::expr::with_work_deadline(end, || {
            let saved = Saved::with_expression_results(c, &saved_ids)?;
            let mut slots = Vec::with_capacity(steps.len());
            for step in &steps {
                crate::expr::charge(1 + order.len() as u64);
                if crate::expr::work_done() >= end {
                    break;
                }
                for (&var, &value) in vars.iter().zip(step) {
                    c.set_walk_variable(var, value);
                }
                for &i in &order {
                    recompute(c, i);
                }
                slots.push(detached(c, element).unwrap_or_else(|| Slot::undefined(kind)));
            }
            saved.restore(c, &order);
            (crate::expr::work_done() < end).then_some(slots)
        });
        match slots {
            Some(slots) => WalkData {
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
            Value::List {
                len: self.slots.len() as u32,
            }
        } else {
            Value::Undefined
        }
    }

    pub(crate) fn same(&self, other: &WalkData) -> bool {
        self.defined == other.defined && crate::expr::same_slots(&self.slots, &other.slots)
    }
}

/// The current state of `id` as a list element of its own, which reads no
/// object (`AlgoSequence` copies the expression).
fn detached(c: &Construction, id: Id) -> Option<Slot> {
    crate::expr::list::Slot::detached(c, id)
}
