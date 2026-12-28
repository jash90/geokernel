// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNodeEvaluator.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Function.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyVecNode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec2D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyVecNode.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/Operation.java
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/DoubleOperation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyDouble.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MySpecialDouble.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec2D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIf.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDilate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTransformation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSequence.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSequenceRange.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoListElement.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoStats1D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoListMinMax.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoReverse.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoFirst.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLast.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSort.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoAppend.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoJoin.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Evaluation of an expression tree.
//!
//! GeoGebra evaluates a tree in two ways and the results differ in the last
//! digits and at special values, so both are kept:
//!
//! - *full* (`ExpressionNode.evaluate`), used for dependent numbers, points
//!   and vectors: the `MyDouble` operations with their special cases
//!   (`sin` snapping to zero, `tan` undefined at `π/2`, ...);
//! - *fast* (`ExpressionNode.evaluateDouble`), used for the coordinates of
//!   `(x, y)` and the parts of a fractional exponent: plain `+ - * /`,
//!   `Math.pow`, `Math.sin`, `Math.cos` and `Math.sqrt`; every other
//!   operation falls back to the full evaluation of its subtree.
//!
//! The full evaluation also does GeoGebra's exact decimal arithmetic
//! (`DoubleOperation`): `+ - * /` and whole powers of two operands that
//! both have a decimal (see [`Ex`]) are computed on decimals, so
//! `0.1 + 0.2` is `0.3`. The fast evaluation never does.
//!
//! A function is sampled by the fast evaluation with `x` set to a number
//! (`Function.value`). Inside a function, an applied function is expanded
//! (`AlgoDependentFunction.expandFunctionDerivativeNodes`): its `x` stands
//! for the argument's subtree, evaluated in place. Outside a function,
//! `f(a)` evaluates `a` and samples `f` there.
//!
//! A list is built in a scratch buffer ([`Lists`]): its elements one after
//! the other, a nested list's elements further on. What an element leaves
//! behind is dropped before the next one, and the buffer is emptied for
//! the next evaluation, so a recompute allocates nothing once it has grown.

use super::commands;
use super::complex;
use super::decimal::Dec;
use super::list::{copy_tree, List, ListShape, Slot};
use super::math::{self, PI_180};
use super::{Bin, CallOp, Elem, Entry, IfMode, ListOp, Node, Raw, Ty, Un};
use crate::algo::intersect::Hint;
use crate::algo::measure::segment_length;
use crate::algo::predicate;
use crate::algo::vector;
use crate::kernel::{Construction, Def, Id, Kind, Value};
use crate::tol::STANDARD_PRECISION;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

/// The elements one evaluation of one object may build in all, across all
/// nesting levels, lists dropped again included: a bound on memory. Every
/// loop of the list code either builds elements counted against it, reads
/// elements already counted, or counts the values of a range within what is
/// left of it; once it is crossed nothing more is built or evaluated, and
/// the result is undefined. Upstream has no such bound (see
/// `DIFFERENCES.md`).
pub const MAX_ELEMENTS: u64 = 1 << 20;

/// The work one evaluation of one object with lists may do, in the units of
/// [`work_done`]: a bound on time, about 0.3 s of a release build (a unit
/// is about 3.5 ns). Past it the evaluation stops (see [`Lists::step`])
/// and the result is undefined. Upstream has no such bound (see
/// `DIFFERENCES.md`).
pub const MAX_EVALUATION_WORK: u64 = 80_000_000;

/// The work a command call in a function may do at one sample (`Sum(x^k,
/// k, 1, n)` sampled for a plot): a share of [`MAX_EVALUATION_WORK`], past
/// which the sample is undefined. Upstream has no such bound (see
/// `DIFFERENCES.md`).
pub const SAMPLE_CALL_WORK: u64 = MAX_EVALUATION_WORK / 1024;

/// How far past [`MAX_EVALUATION_WORK`] the work of an evaluation may go:
/// a node is checked before it runs, so the last one to run may add its
/// visit and its exact decimal operations, which are charged when done:
/// the decimals of its two operands, the operation and the double of its
/// result.
pub const MAX_OVERRUN: u64 = FULL_VISIT + 4 * super::decimal::MAX_CHARGE;

/// The units of visiting a node in the full evaluation (which carries an
/// exact decimal along) and in `evaluateDouble`, and the extra units of a
/// power or a function of a number (`Math.pow`, `Math.sin`, ...), measured.
pub(super) const FULL_VISIT: u64 = 3;
const FAST_VISIT: u64 = 1;
const POWER: u64 = 8;
pub(super) const FUNCTION: u64 = 4;

#[cfg(test)]
thread_local! {
    /// The work bound the tests evaluate with: [`MAX_EVALUATION_WORK`], or
    /// none, to compare a result with the unbounded one.
    static LIMIT: Cell<u64> = const { Cell::new(MAX_EVALUATION_WORK) };
}

/// Evaluates `f` without a work bound (the element bound stays).
#[cfg(test)]
pub(super) fn unbounded<T>(f: impl FnOnce() -> T) -> T {
    with_work_limit(u64::MAX, f)
}

#[cfg(test)]
pub(crate) fn with_work_limit<T>(limit: u64, f: impl FnOnce() -> T) -> T {
    let old = LIMIT.with(|l| l.replace(limit));
    let r = f();
    LIMIT.with(|l| l.set(old));
    r
}

#[inline]
fn limit() -> u64 {
    #[cfg(test)]
    return LIMIT.with(Cell::get);
    #[cfg(not(test))]
    MAX_EVALUATION_WORK
}

thread_local! {
    /// The work done on this thread (see [`work_done`]).
    static WORK: Cell<u64> = const { Cell::new(0) };
    static WORK_DEADLINE: Cell<u64> = const { Cell::new(u64::MAX) };
    static SHARED_WORK_REFUSALS: Cell<u64> = const { Cell::new(0) };
    // Kernel commands can read conditional shape records on behalf of an
    // expression. Those reads spend the same allowance as the expression.
    static COMMAND_END: Cell<u64> = const { Cell::new(u64::MAX) };
}

thread_local! {
    /// Set when an evaluation met a case where the reference throws from
    /// its compute: the line that creates the object fails, an update
    /// leaves the result undefined.
    static THROWN: Cell<bool> = const { Cell::new(false) };
}

/// Marks that the reference throws for the current evaluation.
pub(crate) fn throw() {
    THROWN.with(|t| t.set(true));
}

/// Whether [`throw`] was called since the last call; clears the mark.
pub(crate) fn take_thrown() -> bool {
    THROWN.with(|t| t.replace(false))
}

pub(crate) fn carrier_deadline() -> u64 {
    COMMAND_END
        .with(Cell::get)
        .min(work_done().saturating_add(limit()))
        .min(work_deadline())
}

pub(crate) fn charge_carrier(end: u64) -> bool {
    charge_carrier_units(end, 1)
}

/// [`charge_carrier`] for a step of `units`.
pub(crate) fn charge_carrier_units(end: u64, units: u64) -> bool {
    if work_done() >= end {
        // An enclosing expression must see that this command ran out of
        // work, even if it would normally consume an undefined argument.
        if COMMAND_END.with(Cell::get) == end {
            work(1);
        }
        return false;
    }
    work(units);
    true
}

/// Runs a routine of the math library under the allowance of the
/// evaluation it is part of, or its own one outside a metered evaluation.
/// Its nested loops share the bound (see [`carrier_deadline`]).
pub(super) fn with_library_budget<T>(meter: Option<&Lists>, f: impl FnOnce() -> T) -> T {
    let end = meter.map_or(u64::MAX, |meter| meter.end.get());
    let _restore = CommandEnd(COMMAND_END.with(|c| c.replace(end.min(carrier_deadline()))));
    f()
}

/// Puts the command allowance back.
struct CommandEnd(u64);

impl Drop for CommandEnd {
    fn drop(&mut self) {
        COMMAND_END.with(|end| end.set(self.0));
    }
}

pub(super) fn with_command_budget<T>(meter: Option<&Lists>, f: impl FnOnce() -> T) -> T {
    let Some(meter) = meter else {
        return f();
    };
    let _restore = CommandEnd(COMMAND_END.with(|end| end.replace(end.get().min(meter.end.get()))));
    f()
}

/// Shares a work deadline across otherwise independent evaluations.
pub(crate) fn with_work_deadline<T>(end: u64, f: impl FnOnce() -> T) -> T {
    struct Restore(u64);

    impl Drop for Restore {
        fn drop(&mut self) {
            WORK_DEADLINE.set(self.0);
        }
    }

    let previous = WORK_DEADLINE.get();
    WORK_DEADLINE.set(end.min(previous));
    let _restore = Restore(previous);
    f()
}

pub(crate) fn work_deadline() -> u64 {
    WORK_DEADLINE.get()
}

/// The deadline of an evaluation that started when [`work_done`] was
/// `start`: the limit in force, never past a deadline already shared.
pub(crate) fn deadline_from(start: u64) -> u64 {
    WORK_DEADLINE.get().min(start.saturating_add(limit()))
}

/// Changes whenever a bulk charge cannot fit under a shared deadline.
pub(crate) fn shared_work_refusals() -> u64 {
    SHARED_WORK_REFUSALS.get()
}

/// Reserves shared work for an operation that must finish even on rollback.
pub(crate) fn reserve_work(units: u64) -> bool {
    if work_done().saturating_add(units) > work_deadline() {
        return false;
    }
    work(units);
    true
}

/// The evaluation work done on this thread so far, in units of about 3.5
/// ns of a release build: a node of an expression tree visited in an
/// metered evaluation (including sampled or expanded functions and the
/// list helpers of inactive `If` branches), a loop step of the list code (an
/// element built, copied or read, a step of counting a range), and every
/// exact decimal operation by its measured cost. Only the difference
/// between two readings means anything; tests use it to check that an
/// evaluation does bounded work without a clock.
#[doc(hidden)]
pub fn work_done() -> u64 {
    WORK.with(Cell::get)
}

/// Adds `n` to [`work_done`].
#[inline]
pub(super) fn work(n: u64) {
    WORK.with(|w| w.set(w.get().wrapping_add(n)));
}

/// The addresses of the elements of a list object read in place (see
/// [`Lists::read`]): the object in the high bits, the element in the low
/// ones. The scratch buffer stays below `1 << OBJECT_SHIFT` (at most about
/// [`MAX_ELEMENTS`] elements are ever built in it), and so does a list
/// object.
pub(super) const OBJECT_SHIFT: u32 = 24;
const OFFSET: u32 = (1 << OBJECT_SHIFT) - 1;
const MAX_OBJECTS: usize = 32;

/// The scratch buffer of the lists of one evaluation (see the module
/// documentation), the elements built so far, and where its work ends.
pub(super) struct Lists {
    pub(super) calls: RefCell<Option<Box<super::FunctionCalls>>>,
    step_cache: std::cell::OnceCell<Box<StepCache>>,
    arena: RefCell<Vec<Slot>>,
    /// The list objects read in place (`AlgoDependentList` and the commands
    /// read a list object without copying it): the elements of the `k`th
    /// are at the addresses `(k + 1) << OBJECT_SHIFT` on (see
    /// [`Lists::read`]). Kept inline, so that an evaluation allocates
    /// nothing for them.
    objects: RefCell<([Id; MAX_OBJECTS], usize)>,
    built: Cell<u64>,
    nested_transforms: RefCell<super::NestedTransforms>,
    /// An active root output, first addressed in the arena, then in Entry::items.
    pub(super) root_transform: RefCell<Option<super::TransformActive>>,
    pub(super) invalid_transform_list: Cell<bool>,
    /// Whether the last list call `l(n)` picked past the end of its list.
    pub(super) missing_row: Cell<bool>,
    /// The reading of [`work_done`] past which the evaluation is over.
    end: Cell<u64>,
    helper_remaining: Cell<u64>,
    helper_built: Cell<u64>,
    updating_helpers: Cell<bool>,
    helpers_share_deadline: bool,
}

/// Only a live increment keeps this across changes of its inputs.
/// The coordinates and function values are always read afresh.
#[derive(Clone, Default)]
pub(super) struct StepMemory {
    pub(super) shaded: std::collections::BTreeSet<u32>,
    pub(super) derivatives: std::collections::BTreeSet<(Id, u32)>,
}

/// Storage needed only for a saved point step, scoped to one read.
/// No borrowed entry or sampled value survives a parameter edit.
#[derive(Default)]
pub(super) struct StepCache {
    pub(super) memory: RefCell<Option<StepMemory>>,
    derivatives: RefCell<std::collections::BTreeMap<(Id, u32), std::rc::Rc<Entry>>>,
    symbolic: RefCell<std::collections::BTreeMap<Id, bool>>,
    pub(super) area: Cell<Option<(u32, f64, f64, f64)>>,
}

impl Lists {
    pub(super) fn step_cache(&self) -> &StepCache {
        self.step_cache.get_or_init(Box::default)
    }

    pub(super) fn new(mut arena: Vec<Slot>) -> Lists {
        arena.clear();
        Lists {
            arena: RefCell::new(arena),
            step_cache: std::cell::OnceCell::new(),
            calls: RefCell::new(None),
            objects: RefCell::new(([Id(0); MAX_OBJECTS], 0)),
            built: Cell::new(0),
            nested_transforms: RefCell::new(super::NestedTransforms::new()),
            root_transform: RefCell::new(None),
            invalid_transform_list: Cell::new(false),
            missing_row: Cell::new(false),
            end: Cell::new(carrier_deadline()),
            helper_remaining: Cell::new(limit()),
            helper_built: Cell::new(0),
            updating_helpers: Cell::new(false),
            helpers_share_deadline: false,
        }
    }

    pub(super) fn remember_transform(
        &self,
        node: u32,
        start: u32,
        len: u32,
        mut active: super::TransformActive,
        root: bool,
    ) {
        if root {
            // root_list flattens the result into Entry::items.
            self.root_transform.replace(Some(active));
            return;
        }
        let mut items = Vec::new();
        active.index = copy_tree(&self.arena.borrow(), start, len, &mut items, active.index);
        self.nested_transforms
            .borrow_mut()
            .insert(node, super::TransformOutput { len, items, active });
    }

    pub(super) fn take_nested_transforms(&self) -> super::NestedTransforms {
        if self.over() {
            super::NestedTransforms::new()
        } else {
            self.nested_transforms.take()
        }
    }

    /// Independently updated AlgoIf arguments share a helper budget across
    /// the whole expression, including nested If commands.
    pub(super) fn update_helpers(&self, update: impl FnOnce()) {
        // A command that lends its allowance to an inner evaluation
        // also pays for that evaluation's inactive list helpers.
        if self.updating_helpers.get()
            || (!self.helpers_share_deadline && COMMAND_END.with(Cell::get) != u64::MAX)
        {
            update();
            return;
        }
        if self.helper_remaining.get() == 0 || self.helper_built.get() > MAX_ELEMENTS {
            return;
        }
        self.updating_helpers.set(true);
        let start = work_done();
        let mut helper_end = start.saturating_add(self.helper_remaining.get());
        if self.helpers_share_deadline {
            helper_end = helper_end.min(self.end.get());
        }
        let end = self.end.replace(helper_end);
        let built = self.built.replace(self.helper_built.get());
        update();
        let spent = work_done().saturating_sub(start);
        self.helper_remaining
            .set(self.helper_remaining.get().saturating_sub(spent));
        self.helper_built.set(self.built.replace(built));
        self.end.set(if self.helpers_share_deadline {
            end
        } else {
            end.saturating_add(spent)
        });
        self.updating_helpers.set(false);
    }

    pub(super) fn into_arena(self) -> Vec<Slot> {
        self.arena.into_inner()
    }

    pub(super) fn len(&self) -> u32 {
        self.arena.borrow().len() as u32
    }

    pub(super) fn truncate(&self, mark: u32) {
        self.arena.borrow_mut().truncate(mark as usize);
    }

    /// The element at `i`: in the scratch buffer, or in a list object read
    /// in place, whose nested lists are given addresses in it too.
    pub(super) fn read(&self, c: &Construction, i: u32) -> Slot {
        let object = i >> OBJECT_SHIFT;
        if object == 0 {
            return self.arena.borrow()[i as usize].clone();
        }
        let id = self.objects.borrow().0[object as usize - 1];
        let mut slot =
            super::list_slots(c, id).expect("readable list slots")[(i & OFFSET) as usize].clone();
        if slot.run().is_some() {
            slot.start |= object << OBJECT_SHIFT;
        }
        slot
    }

    /// Where the elements of the list object `id` are read in place, `None`
    /// when too many list objects are read already.
    pub(super) fn object(&self, id: Id) -> Option<u32> {
        let (ids, len) = &mut *self.objects.borrow_mut();
        let k = match ids[..*len].iter().position(|&o| o == id) {
            Some(k) => k,
            None if *len < MAX_OBJECTS => {
                ids[*len] = id;
                *len += 1;
                *len - 1
            }
            None => return None,
        };
        Some((k as u32 + 1) << OBJECT_SHIFT)
    }

    /// Copies the list of `len` elements at `start`, with the lists nested
    /// in it, to `out`. Lists read in place are copied there, and counted
    /// as built then; `false` past the element bound.
    fn copy_out(&self, c: &Construction, start: u32, len: u32, out: &mut Vec<Slot>) -> bool {
        if self.objects.borrow().1 == 0 {
            copy_tree(&self.arena.borrow(), start, len, out, None);
            return true;
        }
        let copy = |from: u32, n: u32, out: &mut Vec<Slot>| {
            if from >> OBJECT_SHIFT != 0 && !(self.build(u64::from(n)) && self.charge(u64::from(n)))
            {
                return false;
            }
            out.extend((from..from + n).map(|k| self.read(c, k)));
            true
        };
        if !copy(start, len, out) {
            return false;
        }
        let mut i = 0;
        while i < out.len() {
            if let Some((s, n)) = out[i].run() {
                out[i].start = out.len() as u32;
                if !copy(s, n, out) {
                    return false;
                }
            }
            i += 1;
        }
        true
    }

    /// Borrows a list as a flattened tree, copying only when nested entries
    /// may point into other list objects.
    pub(super) fn with_list<T>(
        &self,
        c: &Construction,
        start: u32,
        len: u32,
        f: impl FnOnce(List<'_>) -> Option<T>,
    ) -> Option<T> {
        if self.objects.borrow().1 == 0 {
            return f(List::from_run(&self.arena.borrow(), start, len));
        }
        if start >> OBJECT_SHIFT != 0 {
            let id = self.objects.borrow().0[(start >> OBJECT_SHIFT) as usize - 1];
            return f(List::from_run(
                super::list_slots(c, id)?,
                start & OFFSET,
                len,
            ));
        }
        let mut items = Vec::new();
        if !self.copy_out(c, start, len, &mut items) {
            return None;
        }
        f(List::new(&items, len))
    }

    pub(super) fn set(&self, i: u32, slot: Slot) {
        self.arena.borrow_mut()[i as usize] = slot;
    }

    /// Counts `n` more elements; false past [`MAX_ELEMENTS`].
    fn build(&self, n: u64) -> bool {
        let built = self.built.get().saturating_add(n);
        self.built.set(built);
        built <= MAX_ELEMENTS
    }

    /// Charges the visit of one node, `n` units; true when the evaluation
    /// is past its bound, and the node is not evaluated. Every node is
    /// checked before it runs, and every loop of the list code before it
    /// runs (see [`Lists::charge`]), so the evaluation does at most
    /// [`MAX_OVERRUN`] more work than [`MAX_EVALUATION_WORK`] in all.
    #[inline]
    fn step(&self, n: u64) -> bool {
        WORK.with(|w| {
            let done = w.get();
            let over = done > self.end.get() || self.built.get() > MAX_ELEMENTS;
            if !over {
                w.set(done.wrapping_add(n));
            }
            over
        })
    }

    /// Charges a loop of the list code of `n` units before it runs; false,
    /// and the evaluation is over, when it would go past the bound.
    pub(super) fn charge(&self, n: u64) -> bool {
        if self.over() {
            self.give_up();
            return false;
        }
        let shared = work_deadline();
        let end = self.end.get().min(shared);
        if work_done().saturating_add(n) > end {
            if end == shared {
                SHARED_WORK_REFUSALS.set(SHARED_WORK_REFUSALS.get().wrapping_add(1));
            }
            self.give_up();
            return false;
        }
        work(n);
        true
    }

    /// Whether this evaluation went past [`MAX_ELEMENTS`] or [`MAX_EVALUATION_WORK`]:
    /// its result is undefined, so nothing more is built or evaluated.
    pub(super) fn over(&self) -> bool {
        self.built.get() > MAX_ELEMENTS || work_done() > self.end.get()
    }

    pub(super) fn remaining_work(&self) -> u64 {
        self.end
            .get()
            .min(work_deadline())
            .saturating_sub(work_done())
    }

    /// Puts this evaluation past its bound.
    pub(super) fn give_up(&self) {
        self.built.set(MAX_ELEMENTS + 1);
    }

    /// `n` undefined slots at the end, where they start.
    pub(super) fn reserve(&self, n: u32) -> Option<u32> {
        if !self.build(u64::from(n)) {
            return None;
        }
        let mut arena = self.arena.borrow_mut();
        let start = arena.len();
        arena.resize(start + n as usize, Slot::undefined(Kind::Number));
        Some(start as u32)
    }
}

/// The values that `Sum` and `Product` give their variable
/// (`AlgoFoldExpression`): the exact lower bound, then a Java int counter.
/// `None` for a bound that is not finite.
pub(super) fn fold_values(from: f64, to: f64) -> Option<impl Iterator<Item = f64>> {
    if !from.is_finite() || !to.is_finite() {
        return None;
    }
    let next = (from as i32).wrapping_add(1);
    let remaining = std::iter::successors(Some(next), |i| Some(i.wrapping_add(1)))
        .map(f64::from)
        .take_while(move |&i| i <= to);
    Some(std::iter::once(from).chain(remaining))
}

/// The element the variable of a `Sequence` or `Zip` holds, inside those
/// around it.
pub(super) struct Local<'a> {
    pub(super) depth: u32,
    pub(super) value: Val,
    pub(super) run: Option<(u32, u32)>,
    /// whether the element is a vector: a `Zip` binds the element itself
    /// (`updateLocalVar`), which keeps its class
    pub(super) vector: bool,
    /// the text of a text element that a `Zip` binds
    pub(super) text: Option<&'a str>,
    /// The typed seed or intermediate object of an iteration.
    pub(super) object: Option<&'a Slot>,
    pub(super) up: Option<&'a Local<'a>>,
    /// The position of the element in the walk that binds the variable,
    /// from 0; 0 for a variable that no walk binds.
    pub(super) position: u32,
}

pub(super) struct ZipSources<'a> {
    /// Local depth and the input list's start and length.
    pub(super) bindings: &'a [(u32, u32, u32)],
    pub(super) up: Option<&'a ZipSources<'a>>,
}

#[derive(Clone, Copy)]
pub(super) enum Val {
    N(f64),
    V(f64, f64),
    /// A complex number: a `GeoVec2D` in the coordinate style
    /// `COORD_COMPLEX`, which the operations of `GeoVec2D` treat as a
    /// complex number (`Ty::Complex`).
    C(f64, f64),
    /// A `MyBoolean`: its value and whether it is defined. A comparison
    /// of an infinite or undefined number is false and undefined; the flag
    /// only travels through the logical operators.
    B(bool, bool),
}

impl Val {
    pub(super) fn num(self) -> f64 {
        match self {
            Val::N(v) => v,
            Val::V(..) | Val::C(..) => f64::NAN,
            Val::B(b, _) => bool_number(b),
        }
    }

    /// The coordinates of a point, a vector or a complex number.
    pub(super) fn coordinates(self) -> Option<(f64, f64, bool)> {
        match self {
            Val::V(x, y) => Some((x, y, false)),
            Val::C(x, y) => Some((x, y, true)),
            _ => None,
        }
    }
}

/// `MyBoolean.getDouble`.
pub(super) fn bool_number(b: bool) -> f64 {
    if b {
        1.0
    } else {
        0.0
    }
}

/// A boolean operand of a numeric operation is the plain number 1 or 0
/// (`MyBoolean.getNumber`). A boolean result never carries a decimal, so
/// only its value and flags change, and nothing is dropped.
#[inline(always)]
fn as_number(x: &mut Ex) {
    if let Val::B(b, _) = x.val {
        debug_assert!(x.dec.is_none());
        x.val = Val::N(bool_number(b));
        x.special = false;
        x.obj = false;
    }
}

/// A result of the full evaluation with what GeoGebra's value object knows
/// besides its value: whether it is a `MySpecialDouble` (`special`), which
/// keeps a decimal, and that decimal (`toDecimal`). An object operand
/// (`obj`) is a `GeoNumeric`: as a right operand its decimal is its
/// `exactValue`; as a left operand GeoGebra takes `getNumber()`, which keeps
/// the decimal only for a free number that was never changed (`special`).
#[derive(Clone)]
pub(super) struct Ex {
    pub(super) val: Val,
    pub(super) dec: Option<Exact>,
    pub(super) special: bool,
    pub(super) obj: bool,
}

impl Ex {
    pub(super) fn plain(val: Val) -> Ex {
        Ex {
            val,
            dec: None,
            special: false,
            obj: false,
        }
    }

    /// `set(double)` on a copy of an operand: the class stays, the decimal
    /// goes.
    fn kept(special: bool, v: f64) -> Ex {
        Ex {
            val: Val::N(v),
            dec: None,
            special,
            obj: false,
        }
    }

    /// `MySpecialDouble.set(BigDecimal)`; an infinite value has no decimal.
    fn exact(d: Dec) -> Ex {
        let v = d.to_f64();
        Ex {
            val: Val::N(v),
            dec: v.is_finite().then_some(Exact::Dec(d)),
            special: true,
            obj: false,
        }
    }

    /// `getNumber()`: the class and decimal of the copy an operation works on.
    fn left(&self) -> (bool, Option<&Exact>) {
        if self.obj && !self.special {
            (false, None)
        } else {
            (self.special, self.dec.as_ref())
        }
    }

    pub(super) fn num(&self) -> f64 {
        self.val.num()
    }
}

/// The exact decimal of a number: a decimal, or the exact decimal of its
/// double, which is only written out when an exact operation reads it (a
/// double such as `12.35` has about 50 digits).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Exact {
    Dec(Dec),
    Double,
}

impl Exact {
    /// The decimal of a number whose double is `v`.
    pub(super) fn get(&self, v: f64) -> Option<Cow<'_, Dec>> {
        match self {
            Exact::Dec(d) => Some(Cow::Borrowed(d)),
            Exact::Double => Dec::from_f64(v).map(Cow::Owned),
        }
    }
}

/// `MySpecialDouble.setPrecise`: a `MySpecialDouble` takes the exact
/// decimal of a finite result.
fn precise(special: bool, v: f64) -> Ex {
    if special && v.is_finite() && v != 0.0 {
        return Ex {
            val: Val::N(v),
            dec: Some(Exact::Double),
            special: true,
            obj: false,
        };
    }
    match special.then(|| Dec::from_f64(v)).flatten() {
        Some(d) => Ex::exact(d),
        None => Ex::kept(special, v),
    }
}

/// The decimal of `°` (`MySpecialDouble.DEGREE`).
fn degree() -> &'static Dec {
    static DEGREE: OnceLock<Dec> = OnceLock::new();
    DEGREE.get_or_init(|| Dec::parse("0.017453292519943295769").expect("a decimal"))
}

/// What the variable `x` stands for.
pub(super) enum Env<'a, const M: bool> {
    None,
    Value(f64),
    Pair(f64, f64),
    /// A complex number: a function applied to one (`Function.evalComplex`)
    /// evaluates its whole body in the complex arithmetic.
    Complex(f64, f64),
    /// A subtree of the caller: the argument of an expanded function.
    Arg(&'a Ctx<'a, M>, u32),
}

/// An evaluation. `M` enables the work meter for lists, derivatives, and
/// function inverses.
#[derive(Clone, Copy)]
pub(super) struct Ctx<'a, const M: bool> {
    pub(super) c: &'a Construction,
    pub(super) e: &'a Entry,
    pub(super) env: &'a Env<'a, M>,
    /// A direct expression or the initial evaluation of a new function.
    /// Calling an already expanded body must not change its sources.
    pub(super) records_full_calls: bool,
    /// The scratch of a tree with lists; `None` for a tree without.
    pub(super) lists: Option<&'a Lists>,
    /// The budget when `M`, charged for every node visited (see [`Lists::step`]),
    /// including the functions sampled or expanded.
    pub(super) meter: Option<&'a Lists>,
    /// The variables of the `Sequence`s around the node being evaluated.
    pub(super) locals: Option<&'a Local<'a>>,
    /// The enclosing list row already performed its preliminary random draws.
    pub(super) sequence_list_draws_prepared: bool,
    pub(super) zip_sources: Option<&'a ZipSources<'a>>,
    pub(super) use_zip_templates: bool,
    /// Each term of an expanded function fold uses the enclosing parameter.
    pub(super) fold_variable: Option<&'a Entry>,
    /// A saved template override for the text being evaluated.
    pub(super) text_latex_override: Option<bool>,
    /// Whether a dependent text's template allows symbolic fractions.
    pub(super) text_symbolic: bool,
    /// The rounding of the numbers of a text: the text's own, else the
    /// document's; `None` is the default of two places.
    pub(super) text_rounding: Option<crate::kernel::text::TextRounding>,
    /// The depth left for the trees that can grow after a dependent was
    /// parsed ([`Ctx::enter`]). The parser bounds an expanded tree by
    /// [`super::MAX_DEPTH`], with the trees of records and lines as they
    /// were then; what these trees may add to a recursion at run time is
    /// bounded by as much again.
    pub(super) budget: u32,
}

#[derive(Clone, Copy)]
enum ListFunction<'a> {
    Tree(&'a Entry),
    Sample(Id),
}

impl<'a, const M: bool> Ctx<'a, M> {
    pub(super) fn new(c: &'a Construction, e: &'a Entry, env: &'a Env<'a, M>) -> Ctx<'a, M> {
        Ctx {
            c,
            e,
            env,
            records_full_calls: matches!(env, Env::None),
            lists: None,
            meter: None,
            locals: None,
            sequence_list_draws_prepared: false,
            zip_sources: None,
            use_zip_templates: false,
            fold_variable: None,
            text_latex_override: None,
            text_symbolic: false,
            text_rounding: c.document_text_rounding(),
            budget: super::MAX_DEPTH,
        }
    }

    /// The depth budget of an evaluation inside the tree `e` of an applied
    /// function: a tree that can grow takes its depth. `None` when the
    /// budget is spent; the caller answers `NaN` then.
    pub(super) fn enter(&self, e: &Entry) -> Option<u32> {
        if e.grows {
            self.budget.checked_sub(e.depth)
        } else {
            Some(self.budget)
        }
    }

    /// Evaluates in the context of the function's `caller`, for an argument
    /// that replaces the variable here: below the trees entered so far.
    fn in_caller<R>(&self, caller: &Ctx<'_, M>, f: impl FnOnce(&Ctx<'_, M>) -> R) -> R {
        if caller.budget == self.budget {
            f(caller)
        } else {
            f(&Ctx {
                budget: self.budget,
                ..*caller
            })
        }
    }

    pub(super) fn text_latex(&self) -> bool {
        self.text_latex_override
            .unwrap_or_else(|| self.e.text_latex())
    }
}

/// Evaluates an entry's tree (full evaluation), with the exact decimal of
/// a number result (`toDecimal`).
#[inline]
pub(super) fn root(c: &Construction, e: &Entry, lists: Option<&Lists>) -> (Raw, Option<Exact>) {
    let scalar_meter = (lists.is_none()
        && (e.inverts || c.has_assigned_functions() || work_deadline() != u64::MAX))
        .then(|| Lists::new(Vec::new()));
    let x = match lists.or(scalar_meter.as_ref()) {
        None => Ctx::<false>::new(c, e, &Env::None).full(e.root),
        Some(meter) => {
            let ctx = Ctx::<true> {
                lists,
                meter: Some(meter),
                ..Ctx::new(c, e, &Env::None)
            };
            // Labelled point images keep the scale for commands that read
            // their homogeneous coordinates. Scalar expressions use x/z, y/z.
            if let Node::ListOp(ListOp::ApplyMatrixCoordinates { vector: false }, matrix, src) =
                e.nodes[e.root as usize]
            {
                let point = commands::apply_matrix_coordinates(&ctx, matrix, src, false);
                let raw = match point.filter(|_| !meter.over()) {
                    Some(Value::Point { x, y }) => Raw::Vec(x, y),
                    Some(Value::HomogeneousPoint { x, y, z }) => Raw::Homogeneous([x, y, z]),
                    _ => Raw::Num(f64::NAN),
                };
                return (raw, None);
            }
            let x = ctx.full(e.root);
            if meter.over() {
                return (Raw::Num(f64::NAN), None);
            }
            x
        }
    };
    match x.val {
        Val::N(v) => (Raw::Num(v), x.dec),
        Val::V(x, y) => (Raw::Vec(x, y), None),
        Val::C(x, y) => (Raw::Complex(x, y), None),
        Val::B(false, false)
            if matches!(
                e.nodes[e.root as usize],
                Node::Algebra(super::AlgebraOp::IsPrime, ..)
                    | Node::Cas(super::cas::Op::IsFactored, ..)
            ) =>
        {
            (Raw::Num(f64::NAN), None)
        }
        Val::B(b, _) => (Raw::Num(bool_number(b)), None),
    }
}

pub(super) fn cell_lookup_addresses(
    c: &Construction,
    e: &Entry,
) -> Vec<crate::spreadsheet::Address> {
    super::with_evaluation_budget(super::parse::MAX_COST, || {
        let meter = Lists::new(Vec::new());
        let context = Ctx::<true> {
            lists: Some(&meter),
            meter: Some(&meter),
            ..Ctx::new(c, e, &Env::None)
        };
        e.nodes
            .iter()
            .filter_map(|node| match *node {
                Node::CellLookup(column, row, _) => context.cell_address(column, row),
                _ => None,
            })
            .collect()
    })
}

pub(super) fn text_root(
    c: &Construction,
    e: &Entry,
    latex: Option<bool>,
    symbolic: bool,
    rounding: Option<crate::kernel::text::TextRounding>,
) -> (super::TextResult, super::NestedTransforms, bool) {
    let meter = Lists::new(Vec::new());
    let ctx = Ctx::<true> {
        lists: Some(&meter),
        meter: Some(&meter),
        text_latex_override: latex,
        text_symbolic: symbolic,
        text_rounding: rounding,
        ..Ctx::new(c, e, &Env::None)
    };
    let (text, empty_simplify) =
        if let Some(argument) = super::commands::text::simplify_argument(&e.nodes, e.root) {
            let input = ctx.text(argument);
            let empty = input.as_deref().is_none_or(str::is_empty) && !meter.over();
            let result = input.and_then(|text| ctx.simplified_text(&text));
            (result.map(Cow::Owned), empty)
        } else {
            (ctx.text(e.root), false)
        };
    let presentation = match ctx.node(e.root) {
        Node::TextCmd(op, first, count) => ctx.text_style(op, first, count),
        _ => crate::kernel::text::TextPresentation::default(),
    };
    let text = text.filter(|_| !meter.over()).map(|text| {
        let mut text = text.into_owned();
        while text.len() > 1 && text.ends_with('\n') {
            text.pop();
        }
        if !latex.unwrap_or(presentation.latex) && text.contains(r"\\n") {
            text = text.replace(r"\\n", "\n");
        }
        text
    });
    (
        super::TextResult {
            text,
            presentation,
            invalid_transform_list: meter.invalid_transform_list.get(),
        },
        meter.take_nested_transforms(),
        empty_simplify,
    )
}

/// CmdIf resolves its command arguments before selecting a branch.
pub(super) fn validate_dilations(
    c: &Construction,
    e: &Entry,
    lists: &Lists,
) -> Result<super::NestedTransforms, crate::Error> {
    let ctx = Ctx::<true> {
        lists: Some(lists),
        meter: Some(lists),
        ..Ctx::new(c, e, &Env::None)
    };
    // Children precede their parents. Track the outermost local each node
    // needs so dilation can wait until the sequence or other binder runs.
    let mut free_locals = Vec::new();
    for (i, node) in e.nodes.iter().enumerate() {
        if !lists.charge(1) {
            return Err(crate::Error::EvaluationLimit);
        }
        let depth = outermost_local(node, &free_locals);
        free_locals.push(depth);
        if depth == super::NONE
            && matches!(node, Node::Dilate(..) | Node::Transform(..))
            && matches!(e.tys[i], Ty::List(_))
        {
            ctx.list(i as u32);
            if lists.invalid_transform_list.get() {
                return Err(crate::Error::InvalidTransformList);
            }
            if lists.over() {
                return Err(crate::Error::EvaluationLimit);
            }
            lists.truncate(0);
        }
    }
    Ok(lists.take_nested_transforms())
}

fn outermost_local(node: &Node, free_locals: &[u32]) -> u32 {
    use super::{IterationMode, NONE};

    if let Node::Local(depth, _) = *node {
        return depth;
    }
    super::children(node)
        .enumerate()
        .filter_map(|(argument, child)| {
            let depth = free_locals[child as usize];
            let first_bound = match (*node, argument) {
                (Node::Seq(.., local), 0) | (Node::Filter { local, .. }, 1) => local,
                (
                    Node::Iteration {
                        mode: IterationMode::Local { first, .. },
                        ..
                    },
                    0,
                ) => first,
                (Node::Call(CallOp::Zip, first, _), 0) => free_locals[first as usize + 1],
                (Node::Call(CallOp::Zip, ..), k) if k % 2 == 1 => return None,
                (Node::Call(CallOp::Fold | CallOp::SumFold, first, _), 0) => {
                    free_locals[first as usize + 1]
                }
                (Node::Call(CallOp::Fold | CallOp::SumFold, ..), 1) => return None,
                _ => NONE,
            };
            (depth < first_bound).then_some(depth)
        })
        .min()
        .unwrap_or(NONE)
}

pub(super) fn reads_outer_local(nodes: &[Node], root: u32) -> bool {
    let mut depths = Vec::with_capacity(root as usize + 1);
    for node in &nodes[..=root as usize] {
        depths.push(outermost_local(node, &depths));
    }
    depths[root as usize] != super::NONE
}

pub(super) fn root_list_first_kind(
    c: &Construction,
    e: &Entry,
) -> Result<super::parse::ListHead, ()> {
    use super::parse::ListHead;
    // Inactive helpers spend probe work without consuming the active list's element cap.
    let lists = Lists {
        helpers_share_deadline: true,
        ..Lists::new(Vec::new())
    };
    let ctx = Ctx::<true> {
        lists: Some(&lists),
        meter: Some(&lists),
        ..Ctx::new(c, e, &Env::None)
    };
    let refusals = shared_work_refusals();
    let head = match ctx.list(e.root) {
        Some((_, 0)) => ListHead::Empty,
        Some((start, _)) if lists.charge(1) => ListHead::First(lists.read(c, start).kind),
        _ => ListHead::Unknown,
    };
    if work_done() > lists.end.get() || shared_work_refusals() != refusals {
        return Err(());
    }
    // The element cap makes this input undefined, just like a named list.
    Ok(if lists.over() {
        ListHead::Unknown
    } else {
        head
    })
}

pub(super) fn root_element_kind(c: &Construction, e: &Entry) -> Result<Option<Kind>, ()> {
    let Node::ListOp(op @ (ListOp::Element(None) | ListOp::ObjectIndex(None)), list, index) =
        e.nodes[e.root as usize]
    else {
        return Ok(None);
    };
    let lists = Lists::new(Vec::new());
    let ctx = Ctx::<true> {
        lists: Some(&lists),
        meter: Some(&lists),
        ..Ctx::new(c, e, &Env::None)
    };
    enum RowOrigin<'a> {
        Literal(Ctx<'a, true>, u32, Option<bool>), // node, reversal parity if copied by Reverse
        Copied,
        NamedCopy,
    }
    type TemplateRow<'a> = ((u32, u32), Option<RowOrigin<'a>>);

    fn row_origin(mut ctx: Ctx<'_, true>, mut node: u32, outer: bool) -> Option<RowOrigin<'_>> {
        let mut reversed = None;
        while ctx.lists?.charge(1) {
            match ctx.node(node) {
                Node::List(..) => return Some(RowOrigin::Literal(ctx, node, reversed)),
                Node::Item(child) => node = child,
                Node::Obj(id) | Node::ItemObject(id) => {
                    let Def::Expr(def) = ctx.c.def(id) else {
                        return None;
                    };
                    ctx.e = super::entry(ctx.c, def);
                    node = ctx.e.root;
                    // A dependent list expression rebuilds its nested rows as anonymous lists.
                    if matches!(ctx.node(node), Node::Obj(_)) {
                        return Some(if outer {
                            RowOrigin::Copied
                        } else {
                            RowOrigin::NamedCopy
                        });
                    }
                }
                Node::ListOp(ListOp::Reverse, source, _) if outer => {
                    reversed = Some(!reversed.unwrap_or(false));
                    node = source;
                }
                _ => return None,
            }
        }
        None
    }

    fn selected_origin<'a>(origin: RowOrigin<'a>, offset: u32, len: u32) -> Option<RowOrigin<'a>> {
        let RowOrigin::Literal(ctx, node, reversed) = origin else {
            return Some(RowOrigin::Copied);
        };
        let Node::List(first, width) = ctx.node(node) else {
            return None;
        };
        if width != len || !ctx.lists?.charge(1) {
            return None;
        }
        let offset = if reversed == Some(true) {
            len - 1 - offset
        } else {
            offset
        };
        let index = first + offset;
        if reversed.is_some()
            && matches!(ctx.node(index), Node::Item(child) if matches!(ctx.node(child),
                Node::List(..) | Node::ListOp(ListOp::Reverse, ..)))
        {
            return Some(RowOrigin::Copied);
        }
        row_origin(ctx, index, false)
    }

    fn independent_number(origin: RowOrigin<'_>) -> bool {
        match origin {
            RowOrigin::Copied => true,
            RowOrigin::NamedCopy => false,
            RowOrigin::Literal(ctx, node, _) => {
                matches!(ctx.node(node), Node::List(first, len) if len != 0
                    && ctx.lists.is_some_and(|lists| lists.charge(1))
                    && matches!(ctx.node(first), Node::Item(item) if !ctx.dependent_list_item(item)))
            }
        }
    }

    fn template_row<'a>(
        ctx: Ctx<'a, true>,
        list: u32,
        track_origin: bool,
    ) -> Option<TemplateRow<'a>> {
        let Node::ListOp(ListOp::ElementRow, source, index) = ctx.node(list) else {
            return Some((
                ctx.list(list)?,
                track_origin.then(|| row_origin(ctx, list, true)).flatten(),
            ));
        };
        let lists = ctx.lists?;
        let mark = lists.len();
        // GeoGebra chooses the template with round(x) - 1, but reads the live row with round(x - 1).
        let index = math::element_index(ctx.full_number(index)).max(0) as u32;
        lists.truncate(mark);
        let ((start, len), origin) = template_row(ctx, source, true)?;
        if len == 0 || !lists.charge(1) {
            return None;
        }
        let offset = if index < len { index } else { 0 };
        let row = lists.read(ctx.c, start + offset).run()?;
        let origin = origin.and_then(|origin| selected_origin(origin, offset, len));
        Some((row, origin))
    }

    let refusals = shared_work_refusals();
    let nested = matches!(ctx.node(list), Node::ListOp(ListOp::ElementRow, ..));
    // A nested Element starts with the first item in the selected row.
    let index = if nested {
        0
    } else {
        math::element_index(ctx.full_number(index)).max(0) as u32
    };
    lists.truncate(0);
    let kind = template_row(ctx, list, nested).and_then(|((start, len), origin)| {
        if len == 0 || !lists.charge(1) {
            return None;
        }
        let offset = if index < len { index } else { 0 };
        let slot = lists.read(c, start + offset);
        // AlgoListElement.getGenericElement promotes a literal scalar
        // to the first point or function able to hold it. Direct indexing
        // and a value reading an object in {a, x} keep the numeric class.
        if !nested
            && matches!(op, ListOp::Element(_))
            && slot.kind == Kind::Number
            && matches!(ctx.e.tys[list as usize], Ty::List(Elem::Any))
        {
            if let Some(RowOrigin::Literal(source, node, None)) = row_origin(ctx, list, false) {
                if let Node::List(first, width) = source.node(node) {
                    if offset < width
                        && matches!(source.node(first + offset), Node::Item(item) if !source.dependent_list_item(item))
                        && lists.charge(u64::from(len))
                    {
                        for i in start..start + len {
                            let kind = lists.read(c, i).kind;
                            if matches!(kind, Kind::Function | Kind::Point) {
                                return Some(kind);
                            }
                        }
                    }
                }
            }
        }
        // Only an independent numeric template in a literal or rebuilt row may promote.
        if slot.kind == Kind::Number
            && origin.is_some_and(independent_number)
            && lists.charge(u64::from(len))
            && (start..start + len).any(|i| lists.read(c, i).kind == Kind::Point)
        {
            return Some(Kind::Point);
        }
        Some(slot.kind)
    });
    // When a selected row is temporarily missing, the first row
    // remains its template. A mapped function preserves this nesting.
    // The value lookup still uses the requested index.
    let kind = kind.or_else(|| {
        let mut source = list;
        while let Node::Apply(_, arg) = ctx.node(source) {
            if !lists.charge(1) {
                return None;
            }
            source = arg;
        }
        let Node::ListOp(ListOp::Element(_), outer, _) = ctx.node(source) else {
            return None;
        };
        if ctx.e.tys[outer as usize] != Ty::List(Elem::List) || !lists.charge(2) {
            return None;
        }
        lists.truncate(0);
        let (first, count) = ctx.list(outer)?;
        if count == 0 {
            return None;
        }
        let (row, len) = lists.read(c, first).run()?;
        if len == 0 {
            return None;
        }
        let slot = lists.read(c, row + if index < len { index } else { 0 });
        (slot.kind == Kind::List).then_some(Kind::List)
    });
    if work_done() > lists.end.get() || shared_work_refusals() != refusals {
        return Err(());
    }
    Ok(kind.filter(|kind| {
        !lists.over()
            && (matches!(
                kind,
                Kind::Point | Kind::Vector | Kind::Angle | Kind::Text | Kind::List
            ) || nested && *kind == Kind::Number
                || super::list::is_element_object(*kind))
    }))
}

/// Evaluates a direct object copy or a copy of a list element: the
/// selected slot goes to `out`, and the raw result is what it shows, the
/// parameter range of a curve and the area of a polygon. An element of
/// another class than the one the object was made for leaves it undefined
/// but keeps the copy it had: `AlgoListElement` only flags its element, and
/// `AlgoLengthCurve` still measures the expressions of that copy.
pub(super) fn root_element(c: &Construction, e: &Entry, lists: &Lists, out: &mut Vec<Slot>) -> Raw {
    let ctx = Ctx::<true> {
        lists: Some(lists),
        meter: Some(lists),
        ..Ctx::new(c, e, &Env::None)
    };
    out.clear();
    let slot = match e.nodes[e.root as usize] {
        Node::ItemObject(id) => Some(Slot::object(c, id)),
        Node::Iteration {
            mode,
            formula,
            initial,
            count,
            kind: Some(_),
            collect: false,
        } => ctx.iteration_object(mode, formula, initial, count),
        Node::ListOp(
            op @ (ListOp::Element(_) | ListOp::ObjectIndex(_) | ListOp::SelectedElement(_)),
            list,
            index,
        ) => ctx.pick(op, list, index),
        _ => return Raw::Num(f64::NAN),
    };
    if e.indexes_conic() {
        if let Some(slot) = slot.filter(|slot| slot.value.is_defined() && !lists.over()) {
            if let Some(conic) = super::equation::implicit::selected_conic(c, &slot) {
                let value = crate::algo::general_conic::value(Kind::Conic, &conic);
                out.push(Slot::with_conic(conic, Kind::Conic, value));
                return slot_element_raw(&out[0]);
            }
        }
        return Raw::Num(f64::NAN);
    }
    let Some(slot) = slot else {
        out.extend(e.items.iter().cloned());
        return Raw::Num(f64::NAN);
    };
    // a copy of a copy takes over what that one holds
    let slot = match slot.object_id().and_then(|id| super::element_slot(c, id)) {
        Some(copied) => copied.clone(),
        None => slot,
    };
    out.push(slot);
    slot_element_raw(&out[0])
}

/// What a list element shows when an object copies it.
fn slot_element_raw(slot: &Slot) -> Raw {
    match (slot.kind, slot.value) {
        (Kind::Curve, Value::Curve { start, end }) => Raw::Curve(start, end),
        (Kind::Function, Value::Function) => Raw::Num(0.0),
        (Kind::FunctionNVar, Value::FunctionNVar) => Raw::Num(0.0),
        (Kind::Polygon, Value::Polygon { area }) => Raw::Num(area),
        (Kind::PolyLine, Value::PolyLine { length }) => Raw::Num(length),
        (Kind::Arc, Value::Arc { length }) => Raw::Num(length),
        (Kind::Sector, Value::Sector { area }) => Raw::Num(area),
        // the value is the slot's own (`copy_value`)
        (Kind::Circle | Kind::Conic | Kind::Segment | Kind::Line | Kind::Ray, value)
            if value.is_defined() =>
        {
            Raw::Num(0.0)
        }
        _ => Raw::Num(f64::NAN),
    }
}

/// Evaluates an entry whose result is a list: its elements go to `out`,
/// compacted (the top level first); its length, `None` when undefined.
pub(super) fn root_list(
    c: &Construction,
    e: &Entry,
    lists: &Lists,
    out: &mut Vec<Slot>,
) -> Option<u32> {
    root_list_with_rounding(c, e, lists, out, None)
}

pub(super) fn root_list_with_rounding(
    c: &Construction,
    e: &Entry,
    lists: &Lists,
    out: &mut Vec<Slot>,
    rounding: Option<crate::kernel::text::TextRounding>,
) -> Option<u32> {
    let ctx = Ctx::<true> {
        lists: Some(lists),
        meter: Some(lists),
        ..Ctx::new(c, e, &Env::None)
    };
    let (start, len) = match (rounding, ctx.node(e.root)) {
        (Some(_), Node::List(first, len)) => ctx.literal_list(first, len, rounding)?,
        _ => ctx.list(e.root)?,
    };
    if matches!(e.root_ty(), Ty::List(Elem::List))
        && ctx.constant_undefined_matrix(e.root, start, len)
    {
        return None;
    }
    if lists.over() {
        return None;
    }
    out.clear();
    if let Some(active) = lists.root_transform.borrow_mut().as_mut() {
        // A transformation writes the entire output, including its nested
        // lists, to the arena. Keep the active slot's address after copying.
        active.index = copy_tree(&lists.arena.borrow(), start, len, out, active.index);
        return Some(len);
    }
    lists.copy_out(c, start, len, out).then_some(len)
}

/// `Function.value`: a function entry at `x`, using the `y = 0` slice
/// for a two-variable slope.
pub(super) fn sample(c: &Construction, e: &Entry, x: f64) -> f64 {
    sample_at(c, e, e.root, (x, 0.0), e.inverts)
}

/// [`sample`] of a function of `x` and `y`.
pub(super) fn sample_xy(c: &Construction, e: &Entry, x: f64, y: f64) -> f64 {
    sample_at(c, e, e.root, (x, y), e.inverts)
}

fn sample_at(c: &Construction, e: &Entry, node: u32, (x, y): (f64, f64), metered: bool) -> f64 {
    if !metered && !c.has_assigned_functions() && work_deadline() == u64::MAX {
        return Ctx::<false>::new(c, e, &Env::Pair(x, y)).fast(node);
    }
    let meter = Lists::new(Vec::new());
    let y = Ctx::<true> {
        meter: Some(&meter),
        ..Ctx::new(c, e, &Env::Pair(x, y))
    }
    .fast(node);
    if meter.over() {
        f64::NAN
    } else {
        y
    }
}

/// `GeoFunction.value` of the subtree `i` of a function's tree at `x`,
/// on the `y = 0` slice: a branch of a conditional function the
/// conditional integral integrates
/// (`AlgoIntegralDefinite.computeConditional`).
pub(super) fn sample_subtree(c: &Construction, e: &Entry, i: u32, x: f64) -> f64 {
    sample_at(c, e, i, (x, 0.0), false)
}

/// The full-evaluator value of the subtree `i` of a function's tree at
/// `x`: the condition of a branch bound (`Bounds.addRestriction`).
pub(super) fn subtree(c: &Construction, e: &Entry, i: u32, x: f64) -> Val {
    if work_deadline() == u64::MAX {
        return Ctx::<false>::new(c, e, &Env::Pair(x, 0.0)).full(i).val;
    }
    let env = Env::Pair(x, 0.0);
    let meter = Lists::new(Vec::new());
    let value = Ctx::<true> {
        meter: Some(&meter),
        ..Ctx::new(c, e, &env)
    }
    .full(i)
    .val;
    if meter.over() {
        Val::N(f64::NAN)
    } else {
        value
    }
}

pub(super) fn system_locals(ctx: &Ctx<'_, true>, root: u32, depth: u32, values: &[f64]) -> Val {
    if let Some((&x, rest)) = values.split_first() {
        let local = Local {
            depth,
            value: Val::N(x),
            run: None,
            vector: false,
            text: None,
            object: None,
            up: ctx.locals,
            position: 0,
        };
        system_locals(
            &Ctx {
                locals: Some(&local),
                ..*ctx
            },
            root,
            depth + 1,
            rest,
        )
    } else if ctx.e.tys[root as usize] == Ty::Bool {
        ctx.full(root).val
    } else {
        Val::N(ctx.fast(root))
    }
}

/// The tree of the function object `f`, when it is defined and has one: an
/// object that copies a list element is sampled instead.
pub(super) fn function_entry(c: &Construction, f: Id) -> Option<&Entry> {
    (c.value(f) == Value::Function)
        .then(|| super::function_object_entry(c, f))
        .flatten()
}

impl<const M: bool> Ctx<'_, M> {
    pub(super) fn node(&self, i: u32) -> Node {
        self.e.nodes[i as usize]
    }

    /// Charges the visit of a node to the evaluation with lists this one is
    /// part of (see [`Lists::step`]); true past its bound.
    #[inline]
    pub(super) fn stop(&self, n: u64) -> bool {
        self.meter.is_some_and(|m| m.step(n))
    }

    /// Charges `n` units to the evaluation with lists this one is part of.
    #[inline]
    fn charge(&self, n: u64) {
        if M {
            work(n);
        }
    }

    fn is_vec(&self, i: u32) -> bool {
        matches!(self.e.tys[i as usize], Ty::Vec | Ty::Complex)
    }

    /// Whether node `i` takes a number as a complex one (see
    /// `types::real_to_complex`).
    fn wraps_complex(&self, i: u32, node: Node) -> bool {
        self.e.tys[i as usize] == Ty::Complex && super::types::real_to_complex(node, &self.e.tys)
    }

    fn is_complex(&self, i: u32) -> bool {
        self.e.tys[i as usize] == Ty::Complex
    }

    fn is_angle(&self, i: u32) -> bool {
        self.e.tys[i as usize] == Ty::Num(1)
    }

    pub(super) fn full(&self, i: u32) -> Ex {
        use Val::N;
        if M && self.stop(FULL_VISIT) {
            return Ex::plain(N(f64::NAN));
        }
        match self.node(i) {
            Node::Un(Un::Not, a) => Ex::plain(self.not(a)),
            Node::Bin(op, a, b) if op.is_comparison() || op.is_logic() => {
                Ex::plain(self.logic(op, a, b))
            }
            Node::Bin(op @ (Bin::Element | Bin::Subset | Bin::SubsetStrict), a, b) => {
                let found = self.set_test(op, a, b);
                Ex::plain(Val::B(found == Some(true), found.is_some()))
            }
            // `Operation.PARALLEL` and `PERPENDICULAR` give a defined boolean
            Node::Bin(op @ (Bin::Parallel | Bin::Perpendicular), a, b) => {
                Ex::plain(self.line_test(op, a, b))
            }
            // `ExpressionNodeEvaluator.wrapComplex`: a number under forced
            // complex arithmetic is a complex one
            node @ Node::Un(op, a) if self.wraps_complex(i, node) => match self.operand(a).val {
                Val::N(x) => {
                    self.charge(FUNCTION);
                    Ex::plain(complex_unary(op, x, 0.0))
                }
                _ => self.unary(op, a),
            },
            Node::Un(op, a) => self.unary(op, a),
            // `Operation.NROOT` of a complex number: `GeoVec2D.complexPower`
            node @ Node::Bin(Bin::RootPow, a, b) if self.wraps_complex(i, node) => {
                match (self.operand(a).val, self.operand(b).val) {
                    (Val::N(x), Val::N(e)) => {
                        self.charge(POWER);
                        Ex::plain(complex_power_number(x, 0.0, e))
                    }
                    _ => self.power(Bin::RootPow, a, b),
                }
            }
            Node::Bin(op @ (Bin::Pow | Bin::RootPow), a, b) => self.power(op, a, b),
            Node::Bin(Bin::Round2, a, b) => self.round2(a, b),
            // only a tree with lists has a list operand
            Node::Bin(Bin::Sub, a, b)
                if self.lists.is_some()
                    && self.is_list(a) != self.is_list(b)
                    && (self.is_vec(a) || self.is_vec(b)) =>
            {
                Ex::plain(self.list_minus_vector(a, b))
            }
            Node::Bin(op, a, b) => {
                let (l, r) = (self.operand(a), self.operand(b));
                if let (Bin::Polygamma, N(x)) = (op, r.val) {
                    self.charge(math::recursion_steps(x));
                }
                match (l.val, r.val) {
                    (N(_), N(_)) if matches!(op, Bin::Add | Bin::Sub | Bin::Mul | Bin::Div) => {
                        arithmetic(op, &l, &r)
                    }
                    // the result of a command is a helper `GeoNumeric`
                    _ if op.is_command() => Ex {
                        obj: true,
                        ..Ex::plain(binary(op, l.val, r.val, false))
                    },
                    (N(_), N(_)) => Ex::kept(l.left().0, binary(op, l.val, r.val, false).num()),
                    _ => Ex::plain(binary(op, l.val, r.val, self.is_angle(a))),
                }
            }
            Node::Apply(f, a) => self.apply_full(f, a),
            node => self.full_other(i, node),
        }
    }

    // Deep derivative trees repeatedly visit unary and binary operators.
    // Keep the storage for unrelated commands off that recursive path.
    #[inline(never)]
    fn full_other(&self, i: u32, node: Node) -> Ex {
        use Val::{N, V};
        match node {
            Node::Un(..) | Node::Bin(..) | Node::Apply(..) => unreachable!("handled in full"),
            Node::Num(v) => {
                let lit = &self.e.lits[i as usize];
                Ex {
                    val: N(v),
                    dec: lit.decimal().cloned().map(Exact::Dec),
                    special: lit.special(),
                    obj: false,
                }
            }
            Node::MinusOne => Ex::plain(N(-1.0)),
            // `Kernel.getImaginaryUnit`: the complex number (0, 1)
            Node::Imaginary => Ex::plain(Val::C(0.0, 1.0)),
            Node::Bool(b) => Ex::plain(Val::B(b, true)),
            Node::Degree => Ex {
                val: N(PI_180),
                dec: Some(Exact::Dec(degree().clone())),
                special: true,
                obj: false,
            },
            Node::AngleLiteral(v) => Ex::plain(N(v)),
            Node::Var => match *self.env {
                Env::None => Ex::plain(N(f64::NAN)),
                Env::Value(x) | Env::Pair(x, _) => Ex::plain(N(x)),
                Env::Complex(x, y) => Ex::plain(Val::C(x, y)),
                // `AlgoDependentFunction.substituteFunction` puts a copy of
                // the argument in place of `x`: it keeps its decimal
                Env::Arg(caller, a) => self.in_caller(caller, |caller| caller.full(a)),
            },
            Node::VarY => Ex::plain(N(match *self.env {
                Env::Pair(_, y) => y,
                _ => f64::NAN,
            })),
            Node::Obj(id) => object_ex(self.c, id),
            Node::CellLookup(column, row, kind) => self
                .cell_lookup(column, row, kind)
                .map_or_else(|| Ex::plain(Val::N(f64::NAN)), |id| object_ex(self.c, id)),
            Node::Cmd(def, hint) => Ex {
                obj: true,
                ..Ex::plain(with_command_budget(self.meter, || {
                    command(self.c, def, hint)
                }))
            },
            // `MyVecNode.getVector`: coordinates by `evaluateDouble`.
            Node::Tuple(a, b) => Ex::plain(V(self.fast(a), self.fast(b))),
            Node::Polar(r, phi) => {
                let (r, phi) = (self.fast(r), self.fast(phi));
                Ex::plain(V(r * math::trig(phi, true), r * math::trig(phi, false)))
            }
            // `MyDouble.betaIncomplete` of the pair `(a, b)` and `x`
            Node::BetaIncomplete {
                regularized,
                a,
                b,
                x,
            } => {
                self.charge(FUNCTION);
                let value = match (
                    self.operand(a).val,
                    self.operand(b).val,
                    self.operand(x).val,
                ) {
                    (Val::N(p), Val::N(q), Val::N(t)) => {
                        super::special::beta_incomplete(regularized, p, q, t)
                    }
                    _ => f64::NAN,
                };
                Ex::plain(Val::N(value))
            }
            Node::ApplyN(f, first, n) => Ex::plain(self.call_system(f, first, n)),
            Node::Apply2(f, a, b) => {
                let (x, y) = match (self.node(a), self.node(b)) {
                    (Node::Un(Un::X, p), Node::Un(Un::Y, q)) if p == q => match self.full(p).val {
                        V(x, y) => (x, y),
                        _ => (f64::NAN, f64::NAN),
                    },
                    _ => (self.full_number(a), self.full_number(b)),
                };
                let v = self
                    .meter
                    .map(|meter| super::system_value(self.c, f, x, &[y], meter));
                Ex::plain(v.unwrap_or(N(f64::NAN)))
            }
            Node::Side(..) => Ex::plain(N(f64::NAN)),
            Node::Inverse(a) => Ex::plain(N(
                super::inverse::sample(self, a, self.variable()).unwrap_or(f64::NAN)
            )),
            Node::Dilate(src, factor, center) => {
                let (r, sx, sy) = self.dilation(factor, center);
                let f = Ctx {
                    env: &Env::Value(crate::algo::transform::dilation_preimage(
                        self.variable(),
                        r,
                        sx,
                    )),
                    ..*self
                };
                if self.e.tys[src as usize] == Ty::Bool {
                    f.full(src)
                } else {
                    Ex::plain(N(f.fast(src) * r + (-sy * r + sy)))
                }
            }
            Node::If(mode, ..) => self.conditional(i, mode),
            // a list, which `Ctx::list` builds
            Node::Transform(..) => Ex::plain(N(f64::NAN)),
            Node::VertexForm(a) => Ex::plain(self.vertex_form(a)),
            Node::Item(a) | Node::Vector(a) => self.full(a),
            // the variable of a `Sequence` is a `GeoNumeric`; the variable
            // of a `Zip` is the element it walks (`createTemplateElement`)
            Node::Local(depth, _) => Ex {
                obj: true,
                ..Ex::plain(self.local(depth).map_or(N(f64::NAN), |local| local.value))
            },
            Node::ListOp(op, l, n) => self.list_command(i, op, l, n),
            Node::Call(op, first, len) => self.call_command(op, first, len),
            Node::Algebra(op, a, _) if !op.makes_list() => Ex::plain(self.algebra_number(op, a)),
            Node::TextCmd(op, first, count) => Ex::plain(N(self.text_number(op, first, count))),
            Node::Algebra(..)
            | Node::FunctionObject(_)
            | Node::Text
            | Node::Relation { .. }
            | Node::Base { to: true, .. } => Ex::plain(N(f64::NAN)),
            Node::Base {
                to: false,
                value,
                radix,
            } => Ex::plain(N(self.read_base_number(value, radix))),
            Node::Iteration {
                mode,
                formula,
                initial,
                count,
                ..
            } => Ex::plain(
                self.iteration_value(mode, formula, initial, count)
                    .unwrap_or_else(|| {
                        if self.is_vec(i) {
                            V(f64::NAN, f64::NAN)
                        } else {
                            N(f64::NAN)
                        }
                    }),
            ),
            Node::SystemFunction(_, a) => self.full(a),
            Node::RootList(_) | Node::InequalityVertices(_) | Node::FunctionAsymptotes(_) => {
                Ex::plain(N(f64::NAN))
            }
            Node::Extremum(minimum, f, a, b) => Ex::plain(self.extremum(minimum, f, a, b)),
            Node::Financial(op, args) => Ex::plain(commands::financial::value(self, op, &args)),
            Node::Probability(op, args) => {
                Ex::plain(N(commands::probability::value(self, op, args, i)))
            }
            Node::Random(op, args) => Ex::plain(N(commands::random::value(self, op, args, i))),
            Node::PolynomialPart(..) => Ex::plain(N(self.polynomial_value())),
            Node::Cas(op, a, b) => self.cas_scalar(i, op, a, b),
            Node::CasVariable(_) => Ex::plain(N(f64::NAN)),
            Node::IntervalBound(minimum, id) => Ex::plain(N(
                crate::algo::conic::ConicDef::named_interval_bound(self.c, id, minimum),
            )),
            Node::ObjectDefined(id) => Ex::plain(
                commands::defined_object(self, id).map_or(N(f64::NAN), |b| Val::B(b, true)),
            ),
            Node::Defined(a, function) => Ex::plain(
                self.is_defined_argument(a, function)
                    .map_or(N(f64::NAN), |b| Val::B(b, true)),
            ),
            Node::Filter {
                keep: false,
                list,
                condition,
                local,
                elem,
                explicit,
            } => {
                let count = self
                    .filter(list, condition, local, elem, explicit, false)
                    .map(|(_, n)| f64::from(n));
                Ex::plain(N(count.unwrap_or(f64::NAN)))
            }
            Node::Filter { .. } => Ex::plain(N(f64::NAN)),
            // a list is only read through `list`
            Node::FnName(_)
            | Node::List(..)
            | Node::CellRange(..)
            | Node::CellItem(..)
            | Node::CellWatch(..)
            | Node::ItemObject(_)
            | Node::Range(..)
            | Node::RandomList(..)
            | Node::Seq(..) => Ex::plain(N(f64::NAN)),
        }
    }

    /// `¬a`; anything but a boolean gives an undefined false.
    #[inline(never)]
    fn not(&self, a: u32) -> Val {
        match self.full(a).val {
            Val::B(b, defined) => Val::B(!b, defined),
            _ => Val::B(false, false),
        }
    }

    /// A comparison or a logical operation, by the function `logic`.
    #[inline(never)]
    fn logic(&self, op: Bin, a: u32, b: u32) -> Val {
        if matches!(op, Bin::Equal | Bin::NotEqual) {
            let a_text = self.e.tys[a as usize] == Ty::Text;
            let b_text = self.e.tys[b as usize] == Ty::Text;
            if a_text || b_text {
                // `ExpressionNode.isEqual`: compare the two value strings.
                let equal = if a_text && b_text {
                    let left = self.text(a).unwrap_or_default();
                    let right = self.text(b).unwrap_or_default();
                    if self.stop(left.len().min(right.len()) as u64) {
                        return Val::B(false, false);
                    }
                    left == right
                } else {
                    false
                };
                return Val::B(equal == (op == Bin::Equal), true);
            }
        }
        if matches!(op, Bin::Equal | Bin::NotEqual) && (self.is_list(a) || self.is_list(b)) {
            // `ExpressionNode.isEqual`: `MyList.isEqual` for two lists, false
            // for a list and another value
            let equal = if self.is_list(a) && self.is_list(b) {
                self.set_test(Bin::Equal, a, b)
            } else {
                Some(false)
            };
            return Val::B(equal == Some(op == Bin::Equal), equal.is_some());
        }
        let (l, r) = (self.full(a).val, self.full(b).val);
        // `ExpressionNode.isEqual`: two objects that are not numbers,
        // points, vectors or Booleans compare by `isEqualExtended`.
        let object = |node: Node| match node {
            Node::Obj(id) | Node::FunctionObject(id) => Some(id),
            _ => None,
        };
        if let (Bin::Equal | Bin::NotEqual, Some(x), Some(y)) =
            (op, object(self.node(a)), object(self.node(b)))
        {
            let plain = |id: Id| {
                matches!(
                    self.c.kind(id),
                    Kind::Number
                        | Kind::Angle
                        | Kind::Segment
                        | Kind::Polygon
                        | Kind::PolyLine
                        | Kind::Arc
                        | Kind::Sector
                        | Kind::Point
                        | Kind::Vector
                        | Kind::Boolean
                        | Kind::List
                        | Kind::Text
                )
            };
            if !plain(x) || !plain(y) {
                return match crate::algo::predicate::objects_equal_extended(self.c, x, y) {
                    Some(equal) => Val::B(equal == (op == Bin::Equal), true),
                    None => Val::B(false, false),
                };
            }
        }
        logic(op, l, r)
    }

    /// Whether the subtree at `i` is a constant: no object, no `x`, no
    /// command; GeoGebra makes such an argument an independent number.
    pub(super) fn is_constant(&self, i: u32) -> bool {
        match self.node(i) {
            Node::Obj(_)
            | Node::Var
            | Node::VarY
            | Node::Cmd(..)
            | Node::Apply(..)
            | Node::If(..)
            | Node::Local(..)
            | Node::Algebra(..)
            | Node::ObjectDefined(_)
            | Node::IntervalBound(..)
            | Node::Defined(..)
            | Node::Filter { .. }
            | Node::ListOp(..)
            | Node::Range(..)
            | Node::Random(..)
            | Node::RandomList(..)
            | Node::Seq(..) => false,
            Node::Bin(op, ..) if op.is_command() => false,
            node => super::children(&node).all(|child| self.is_constant(child)),
        }
    }

    /// AlgebraProcessor.processList makes a constant matrix undefined when
    /// each of its nonempty rows contains only undefined values.
    pub(super) fn constant_undefined_matrix(&self, node: u32, start: u32, rows: u32) -> bool {
        let Some(lists) = self.lists else {
            return false;
        };
        rows > 0
            && self.is_constant(node)
            && (0..rows).all(|i| {
                lists
                    .read(self.c, start + i)
                    .run()
                    .is_some_and(|(row, len)| {
                        len > 0
                            && lists.charge(u64::from(len) + 1)
                            && (0..len).all(|j| !lists.read(self.c, row + j).value.is_defined())
                    })
            })
    }

    /// The fast path for `f(a)` inside a function, with the argument
    /// substituted into the body.
    fn apply_fast(&self, f: Id, a: u32) -> f64 {
        let Some(e) = self.application_entry(f) else {
            return self
                .sample_application(f, || self.fast(a))
                .unwrap_or(f64::NAN);
        };
        let Some(budget) = self.enter(e) else {
            return f64::NAN;
        };
        // the function's nodes are charged to the evaluation with lists
        // this one is part of, if any
        let env = Env::Arg(self, a);
        Ctx {
            meter: self.meter,
            budget,
            ..Ctx::new(self.c, e, &env)
        }
        .fast(e.root)
    }

    /// `f(a)` in the full evaluation: inside a function the expanded tree
    /// keeps its decimals; elsewhere `f` is sampled at the value of `a`.
    /// A complex argument evaluates the whole body of the function in the
    /// complex arithmetic (`Function.evalComplex`).
    fn apply_full(&self, f: Id, a: u32) -> Ex {
        if self.c.kind(f) == crate::Kind::Curve {
            // `GeoCurveCartesian.evaluateCurve`
            let t = self.full(a).val.num();
            let (x, y) = crate::algo::curve::evaluate(self.c, f, t).unwrap_or((f64::NAN, f64::NAN));
            return Ex::plain(Val::V(x, y));
        }
        let Some(e) = self.application_entry(f) else {
            if let Some(value) = self.sample_application(f, || self.argument_number(a)) {
                return Ex::plain(Val::N(value));
            }
            return Ex::plain(
                if super::function_signature(self.c, f).is_some_and(|f| f.boolean) {
                    Val::B(false, false)
                } else {
                    Val::N(f64::NAN)
                },
            );
        };
        let Some(budget) = self.enter(e) else {
            return Ex::plain(Val::N(f64::NAN));
        };
        let env: &Env<'_, M> = if self.e.function {
            // inside a function the argument is substituted (`x` reads it);
            // a complex one is read once here to learn its parts
            if self.is_complex(a) {
                let Val::C(x, y) = self.full(a).val else {
                    return Ex::plain(Val::N(f64::NAN));
                };
                return self.complex_application(e, budget, x, y);
            }
            &Env::Arg(self, a)
        } else {
            let argument = self.full(a).val;
            if let Val::C(x, y) = argument {
                return self.complex_application(e, budget, x, y);
            }
            &Env::Value(self.coordinate_number(a, argument))
        };
        let inner = Ctx {
            meter: self.meter,
            budget,
            ..Ctx::new(self.c, e, env)
        };
        if self.e.function || e.root_ty() == Ty::Bool {
            inner.full(e.root)
        } else {
            Ex::plain(Val::N(inner.fast(e.root)))
        }
    }

    /// The function of the `Zip` list item `body`: a copy of its subtree,
    /// read at the variable it leaves free.
    fn lambda_slot(&self, body: u32) -> Slot {
        let Some(entry) = self.subtree_entry(body) else {
            return Slot::undefined(Kind::Function);
        };
        Slot::function_copy(entry)
    }

    /// The entry of the subtree at `root` as a function of `x` (and `y`):
    /// its nodes from the first one it reaches, as `AlgoZip` copies the
    /// template element of its list.
    pub(super) fn subtree_entry(&self, root: u32) -> Option<Entry> {
        // Walk the contiguous range backwards, including every dependency
        // of a shared node. Charge before allocating the copy.
        let mut lo = root;
        let mut next = root + 1;
        while next > lo {
            next -= 1;
            if self.stop(1) {
                return None;
            }
            for child in super::children(&self.e.nodes[next as usize]) {
                lo = lo.min(child);
            }
        }
        let range = lo as usize..root as usize + 1;
        let mut nodes = self.e.nodes[range.clone()].to_vec();
        let mut lits = self.e.lits[range].to_vec();
        for node in &mut nodes {
            super::map_children(node, |child| child - lo);
        }
        let mut body = root - lo;
        if self.locals.is_some() {
            self.capture_sequence(lo, &mut nodes, &mut lits)?;
            if nodes.contains(&Node::VarY) {
                for node in &mut nodes {
                    match node {
                        Node::Var => *node = Node::Local(0, Elem::Num),
                        Node::VarY => *node = Node::Local(1, Elem::Num),
                        _ => {}
                    }
                }
                nodes.push(Node::SystemFunction(2, body));
                lits.push(super::Lit::Plain);
                body += 1;
            }
        }
        let parsed = super::reparse(self.c, Kind::Function, &nodes, &lits, body)?;
        Some(Entry::new(self.c, parsed, true))
    }

    /// AlgoSequence replaces the local and its children by their current
    /// values. Resolve numeric branches that read a list element or a
    /// command result, but retain arithmetic on the copied numbers.
    fn capture_sequence(&self, lo: u32, nodes: &mut [Node], lits: &mut [super::Lit]) -> Option<()> {
        let lists = self.lists?;
        if !lists.charge(3 * nodes.len() as u64) {
            return None;
        }
        let mut variable = vec![false; nodes.len()];
        let mut capture = vec![false; nodes.len()];
        for (i, node) in nodes.iter().enumerate() {
            variable[i] = matches!(node, Node::Var | Node::VarY)
                || super::children(node).any(|j| variable[j as usize]);
            capture[i] = matches!(node, Node::Local(..) | Node::ListOp(..))
                || super::children(node).any(|j| capture[j as usize]);
        }
        let mut needed = vec![false; nodes.len()];
        *needed.last_mut()? = true;
        for i in (0..nodes.len()).rev() {
            let original = lo + i as u32;
            if !needed[i] {
                // Keep indexes of argument runs stable.
                nodes[i] = Node::Num(0.0);
                lits[i] = super::Lit::Plain;
            } else if capture[i]
                && !variable[i]
                && !matches!(
                    nodes[i],
                    Node::Item(_)
                        | Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Pow, ..)
                )
                && !matches!(self.node(original), Node::Un(op, arg) if op != Un::Length
                    && matches!(self.e.tys[arg as usize], Ty::Num(_)))
                && matches!(self.e.tys[original as usize], Ty::Num(_))
            {
                let mark = lists.len();
                nodes[i] = Node::Num(self.full_number(original));
                lists.truncate(mark);
                lits[i] = super::Lit::Plain;
                if lists.over() {
                    return None;
                }
            } else {
                for child in super::children(&nodes[i]) {
                    needed[child as usize] = true;
                }
            }
        }
        Some(())
    }

    /// `f(a, b, ...)` where `f` is the variable of a `Zip` (see
    /// [`CallOp::LocalApply`]): the function the variable holds at the
    /// arguments, or the product with them when it holds a number
    /// (`MULTIPLY_OR_FUNCTION`).
    pub(super) fn local_apply(&self, first: u32, len: u32) -> Val {
        let arg = |k: u32| match self.node(first + k) {
            Node::Item(a) => a,
            _ => first + k,
        };
        let Node::Local(depth, _) = self.node(arg(0)) else {
            return Val::N(f64::NAN);
        };
        let Some(local) = self.local(depth) else {
            return Val::N(f64::NAN);
        };
        if let Some(slot) = local.object {
            let x = self.argument_number(arg(1));
            if slot.kind == Kind::Curve {
                // Operation.VEC_FUNCTION: sample both coordinates under the
                // enclosing list budget, including transformed curve slots.
                let list = List::new(std::slice::from_ref(slot), 1);
                let (x, y) = with_command_budget(self.meter, || list.curve_sample_at(self.c, 0, x))
                    .unwrap_or((f64::NAN, f64::NAN));
                return Val::V(x, y);
            }
            let y = (len == 3).then(|| self.argument_number(arg(2)));
            return Val::N(self.apply_slot(slot, x, y).unwrap_or(f64::NAN));
        }
        // a number: the product with the argument, or with the point of
        // two, as `a(b)` and `a(b, c)` read
        let value = |k: u32| self.full(arg(k)).val;
        match len {
            2 => binary(Bin::Mul, local.value, value(1), false),
            3 => match (value(1), value(2)) {
                (Val::N(b), Val::N(c)) => binary(Bin::Mul, local.value, Val::V(b, c), false),
                (b, _) => binary(Bin::Mul, local.value, b, false),
            },
            _ => Val::N(f64::NAN),
        }
    }

    /// The value of the function `slot` holds at the arguments, in the
    /// meter and the budget of this evaluation.
    pub(super) fn apply_slot(&self, slot: &Slot, x: f64, y: Option<f64>) -> Option<f64> {
        let e = match slot.object_id() {
            Some(id) => super::function_object_entry(self.c, id)?,
            None => slot.function_tree()?,
        };
        if y.is_none() {
            for node in &e.nodes {
                if self.stop(1) || matches!(node, Node::VarY) {
                    return None;
                }
            }
        }
        let budget = self.enter(e)?;
        let env: Env<'_, M> = Env::Pair(x, y.unwrap_or(0.0));
        let inner = Ctx {
            lists: self.lists,
            meter: self.meter,
            budget,
            locals: self.locals,
            zip_sources: self.zip_sources,
            ..Ctx::new(self.c, e, &env)
        };
        if let Node::SystemFunction(2, body) = e.nodes[e.root as usize] {
            let first = Local {
                depth: 0,
                value: Val::N(x),
                run: None,
                vector: false,
                text: None,
                object: None,
                up: None,
                position: 0,
            };
            let second = Local {
                depth: 1,
                value: Val::N(y?),
                up: Some(&first),
                ..first
            };
            return Some(
                Ctx {
                    locals: Some(&second),
                    ..inner
                }
                .fast(body),
            );
        }
        Some(inner.fast(e.root))
    }

    /// The number a function reads from its argument `a`: a point or a
    /// vector gives its first coordinate.
    fn argument_number(&self, a: u32) -> f64 {
        self.coordinate_number(a, self.full(a).val)
    }

    /// The number a function reads from the value `argument` of its argument
    /// `a`. A typed polar pair `(r; φ)` gives `r`: `getPointAsDouble` of a
    /// `MyVecNode` reads the pair as written.
    fn coordinate_number(&self, a: u32, argument: Val) -> f64 {
        match (self.node(a), argument) {
            (Node::Polar(r, _), _) => self.fast(r),
            (_, Val::V(x, _)) => x,
            (_, argument) => argument.num(),
        }
    }

    /// `Function.evalComplex`: the body of the function `e` evaluated in
    /// the complex arithmetic with its variable the complex number
    /// `x + iy`.
    fn complex_application(self, e: &Entry, budget: u32, x: f64, y: f64) -> Ex {
        let env: Env<'_, M> = Env::Complex(x, y);
        let inner = Ctx {
            meter: self.meter,
            budget,
            ..Ctx::new(self.c, e, &env)
        };
        inner.full(e.root)
    }

    pub(super) fn application_entry(&self, f: Id) -> Option<&Entry> {
        if super::evaluatable::is_evaluatable(self.c.kind(f)) {
            return super::evaluatable::typed_body(self.c, f).filter(|_| self.e.function);
        }
        function_entry(self.c, f)
    }

    fn sample_application(&self, source: Id, argument: impl FnOnce() -> f64) -> Option<f64> {
        if matches!(self.c.kind(source), Kind::Line | Kind::Ray | Kind::Segment) {
            let (a, b, c) = self.c.raw_carrier(source)?;
            if self.stop(1) {
                return None;
            }
            // GeoLine.getFunction supplies slope and intercept separately
            // when expanding a function. A direct call uses GeoLine.value.
            if self.e.function {
                let term = (-a / b) * argument();
                let intercept = -c / b;
                return Some(if intercept == 0.0 {
                    term
                } else {
                    term + intercept
                });
            }
            return (b.abs() >= STANDARD_PRECISION).then(|| (-a * argument() - c) / b);
        }
        if self.c.kind(source) == Kind::Conic && !self.stop(1) {
            let [constant, slope, square] = super::evaluatable::coefficients(self.c, source)?;
            let x = argument();
            return Some(square * (x * x) + slope * x + constant);
        }
        if super::is_sampled_function(self.c, source) && !self.stop(32) {
            return super::function_value(self.c, source, argument());
        }
        None
    }

    #[inline(never)]
    fn call_system(&self, id: Id, first: u32, n: u32) -> Val {
        let Some(meter) = self.meter else {
            return Val::N(f64::NAN);
        };
        if !(3..=17).contains(&n) || n as usize != super::system_arity(self.c, id) {
            return Val::N(f64::NAN);
        }
        let mut args = [0.; 17];
        for j in 0..n {
            args[j as usize] = self.full_number(first + j);
        }
        let tail = &args[2..n as usize];
        let value = super::system_value(self.c, id, args[0], &args[1..n as usize], meter);
        // Desktop expands a function body. Only direct calls and the
        // initial evaluation of the new body set the source's variables.
        if self.records_full_calls && meter.charge(u64::from(n)) {
            let mut calls = meter.calls.borrow_mut();
            let slot = calls
                .get_or_insert_with(Default::default)
                .tails
                .entry(id)
                .or_insert_with(|| tail.into());
            slot.copy_from_slice(tail);
        }
        value
    }

    pub(super) fn full_number(&self, i: u32) -> f64 {
        self.full(i).num()
    }

    pub(super) fn cas_parameter(&self, axis: u32) -> f64 {
        if let Some(local) = self.local(axis) {
            return local.value.num();
        }
        if axis == 0 {
            self.variable()
        } else if let Env::Pair(_, y) = *self.env {
            y
        } else {
            f64::NAN
        }
    }

    pub(super) fn variable(&self) -> f64 {
        match *self.env {
            Env::None | Env::Complex(..) => f64::NAN,
            Env::Value(x) | Env::Pair(x, _) => x,
            Env::Arg(caller, a) => self.in_caller(caller, |caller| caller.fast(a)),
        }
    }

    pub(super) fn dilation(&self, factor: u32, center: u32) -> (f64, f64, f64) {
        let r = self.full_number(factor);
        let (sx, sy) = if center == super::NONE {
            (0.0, 0.0)
        } else if let Val::V(x, y) = self.full(center).val {
            (x, y)
        } else {
            (f64::NAN, f64::NAN)
        };
        (r, sx, sy)
    }

    /// The full evaluation of an operand of a numeric operation (see
    /// [`as_number`]).
    #[inline(always)]
    fn operand(&self, i: u32) -> Ex {
        let mut x = self.full(i);
        as_number(&mut x);
        x
    }

    /// `ExpressionNode.evaluateDouble`.
    pub(super) fn fast(&self, i: u32) -> f64 {
        if M && self.stop(FAST_VISIT) {
            return f64::NAN;
        }
        match self.node(i) {
            Node::Num(v) => v,
            Node::MinusOne => -1.0,
            Node::Degree => PI_180,
            Node::AngleLiteral(v) => v,
            Node::Bin(Bin::Add, a, b) => self.fast(a) + self.fast(b),
            Node::Bin(Bin::Sub, a, b) => self.fast(a) - self.fast(b),
            Node::Bin(Bin::Div, a, b) => self.fast(a) / self.fast(b),
            Node::Bin(Bin::Mul, a, b) if !self.is_vec(a) && !self.is_vec(b) => {
                // `evaluateMultiplyDouble`: NaN goes the full way
                let mut v = self.fast(a);
                if !v.is_nan() {
                    v *= self.fast(b);
                }
                if v.is_nan() {
                    self.full_number(i)
                } else {
                    v
                }
            }
            Node::Bin(Bin::Pow, a, b) if !self.is_vec(a) => {
                // `evaluatePowerDouble`
                self.charge(POWER);
                let base = self.fast(a);
                if base < 0.0 {
                    if let Some(v) = self.neg_power(base, b) {
                        return v;
                    }
                }
                math::java_pow(base, self.fast(b))
            }
            Node::Un(Un::Sin, a) => {
                self.charge(FUNCTION);
                math::trig(self.fast(a), false)
            }
            Node::Un(Un::Cos, a) => {
                self.charge(FUNCTION);
                math::trig(self.fast(a), true)
            }
            Node::Un(Un::Sqrt, a) => self.fast(a).sqrt(),
            Node::Var => match *self.env {
                Env::None | Env::Complex(..) => f64::NAN,
                Env::Value(x) | Env::Pair(x, _) => x,
                Env::Arg(caller, a) => self.in_caller(caller, |caller| caller.fast(a)),
            },
            Node::VarY => match *self.env {
                Env::Pair(_, y) => y,
                _ => f64::NAN,
            },
            Node::Apply(f, a) if self.e.function && self.c.kind(f) != crate::Kind::Curve => {
                self.apply_fast(f, a)
            }
            Node::Obj(id) => object(self.c, id).num(),
            _ => self.full_number(i),
        }
    }

    /// `Operation.ROUND2`: digits that evaluate to `NaN` fall back to
    /// rounding to an integer, unless they are an object.
    fn round2(&self, a: u32, b: u32) -> Ex {
        let (x, digits) = (self.operand(a), self.operand(b));
        let object = match self.node(b) {
            Node::Obj(_) | Node::Cmd(..) => true,
            Node::Probability(op, _) => !op.is_function(),
            _ => false,
        };
        match (x.val, digits.val) {
            (Val::N(v), Val::N(d)) => {
                let d = if d.is_nan() && !object { 0.0 } else { d };
                let (special, dec) = x.left();
                round(special, dec, v, d, self.is_angle(a))
            }
            (l, r) => Ex::plain(binary(Bin::Round2, l, r, self.is_angle(a))),
        }
    }

    /// `ExpressionNodeEvaluator.handlePower` and `MyDouble.pow`: a whole
    /// exponent from 0 to below 10^6 is `DoubleOperation.INT_POWER`.
    fn power(&self, op: Bin, a: u32, b: u32) -> Ex {
        self.charge(POWER);
        let (l, r) = (self.operand(a), self.operand(b));
        match (l.val, r.val) {
            (Val::N(base), Val::N(e)) => {
                let (special, dec) = l.left();
                if op == Bin::RootPow {
                    if let Node::Bin(Bin::Div, _, degree) = self.node(b) {
                        return Ex::kept(special, math::nth_root(base, self.fast(degree)));
                    }
                }
                if math::is_euler(base) {
                    // `exponent.getNumber().exp()`
                    return Ex::kept(r.left().0, e.exp());
                }
                if base < 0.0 {
                    if let Some(v) = self.neg_power(base, b) {
                        return Ex::kept(special, v);
                    }
                }
                if (0.0..1e6).contains(&e) && math::is_integer(e) && base.is_finite() {
                    if let (Some(x), Some(_)) = (dec, r.dec.as_ref()) {
                        let d = x.get(base).and_then(|x| x.pow(math::java_round(e) as u32));
                        if let Some(d) = d {
                            return Ex::exact(d);
                        }
                    }
                }
                Ex::kept(special, math::my_pow(base, e))
            }
            // `v^2` is the scalar product of `v` with itself; a complex
            // `v`, and any `v` under `nroot`, takes the complex power
            (Val::V(x, y), Val::N(e)) => Ex::plain(if op == Bin::RootPow {
                complex_power_number(x, y, e)
            } else {
                Val::N(if e == 2.0 { x * x + y * y } else { f64::NAN })
            }),
            (Val::C(x, y), Val::N(e)) => Ex::plain(complex_power_number(x, y, e)),
            // `handlePower`: the power of two vectors, or of a number and
            // one, is a complex power whatever their style
            (base @ (Val::V(..) | Val::C(..)), exponent @ (Val::C(..) | Val::V(..)))
            | (base @ Val::N(_), exponent @ (Val::C(..) | Val::V(..))) => {
                Ex::plain(complex_power(base, exponent))
            }
            _ => Ex::plain(Val::N(f64::NAN)),
        }
    }

    /// `ExpressionNode.calculateNegPower`: a negative base with an exponent
    /// written as a fraction `a/b` (or `-(a/b)`) of integers has a real
    /// odd root. `None` when the exponent has another shape.
    fn neg_power(&self, base: f64, exponent: u32) -> Option<f64> {
        match self.node(exponent) {
            // an expanded function: the shape is the argument's
            Node::Var => match *self.env {
                Env::Arg(caller, a) => self.in_caller(caller, |caller| caller.neg_power(base, a)),
                _ => None,
            },
            Node::Bin(Bin::Div, a, b) => Some(self.neg_power_fraction(base, a, b, exponent)),
            Node::Bin(Bin::Mul, m, d) if matches!(self.node(m), Node::MinusOne) => {
                match self.node(d) {
                    Node::Bin(Bin::Div, a, b) => Some(1.0 / self.neg_power_fraction(base, a, b, d)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// `ExpressionNodeEvaluator.negPower`.
    fn neg_power_fraction(&self, base: f64, a: u32, b: u32, whole: u32) -> f64 {
        let n = self.fast(a);
        if math::is_equal(n, math::java_round(n) as f64) {
            if let Some(v) = math::neg_power_integers(base, n, self.fast(b)) {
                return v;
            }
        }
        math::my_pow(base, self.fast(whole))
    }

    /// The one-argument operations of `Operation` on a number, and `x()`,
    /// `y()` and `abs()` of a point or vector. A point or a vector is a
    /// complex number for the operations that take one (`GeoVec2D`), and
    /// so is the operand of every complex function whatever its style.
    /// The result keeps the class of the operand's `getNumber()` copy;
    /// `floor`, `ceil` and `round` of a `MySpecialDouble` are exact
    /// (`setPrecise`, `doRound`).
    fn unary(&self, op: Un, a: u32) -> Ex {
        self.charge(FUNCTION);
        if self.e.tys[a as usize] == Ty::Object && matches!(op, Un::X | Un::Y | Un::Z) {
            let (x, y, z) = self.line_coefficients(a);
            return Ex::plain(Val::N(if op == Un::X {
                x
            } else if op == Un::Y {
                y
            } else {
                z
            }));
        }
        let operand = self.operand(a);
        let x = match operand.val {
            Val::N(x) => x,
            Val::B(..) => f64::NAN,
            Val::V(x, y) | Val::C(x, y) => {
                let complex = matches!(operand.val, Val::C(..));
                let number = |op: Un| {
                    Val::N(match op {
                        Un::X | Un::Y | Un::Real | Un::Imaginary => {
                            let coord = if matches!(op, Un::X | Un::Real) { x } else { y };
                            match self.node(a) {
                                Node::Obj(id) if coord.is_nan() => match self.c.stored_value(id) {
                                    // A finite XML triple can have one Cartesian component
                                    // overflow. Divide only the requested coordinate.
                                    Value::HomogeneousPoint { x, y, z }
                                        if [x, y, z].into_iter().all(f64::is_finite)
                                            && !crate::kernel::point_at_infinity(x, y, z) =>
                                    {
                                        if matches!(op, Un::X | Un::Real) {
                                            x / z
                                        } else {
                                            y / z
                                        }
                                    }
                                    _ => coord,
                                },
                                _ => coord,
                            }
                        }
                        Un::Length => length(x, y),
                        // `GeoVec2D.complexAbs`
                        Un::Abs => complex_abs(x, y),
                        // `Operation.ARG`: `Math.atan2(y, x)`; `ALT`: 0
                        Un::Arg => y.atan2(x),
                        Un::Alt => 0.0,
                        _ => f64::NAN,
                    })
                };
                return Ex::plain(match op {
                    Un::Z => Val::N(0.0),
                    Un::X | Un::Y | Un::Real | Un::Imaginary | Un::Length | Un::Abs => number(op),
                    Un::Arg | Un::Alt => number(op),
                    Un::Floor | Un::Ceil | Un::Round => {
                        // both coordinates, and the style of the operand
                        let (x, y) = match op {
                            Un::Floor => (x.floor(), y.floor()),
                            Un::Ceil => (x.ceil(), y.ceil()),
                            _ => (coordinate_round(x), coordinate_round(y)),
                        };
                        if complex {
                            Val::C(x, y)
                        } else {
                            Val::V(x, y)
                        }
                    }
                    _ => complex_unary(op, x, y),
                });
            }
        };
        if op == Un::Psi {
            self.charge(math::recursion_steps(x));
        }
        let deg = self.is_angle(a);
        let (special, dec) = operand.left();
        let v = match op {
            Un::Floor | Un::Ceil if !deg => {
                let v = if op == Un::Floor {
                    math::floor(x, false)
                } else {
                    math::ceil(x, false)
                };
                return precise(special, v);
            }
            Un::Round => return round(special, dec, x, 0.0, deg),
            _ => scalar(op, x, deg),
        };
        Ex::kept(special, v)
    }
}

/// Lists: built in the scratch buffer, read by the list commands.
impl<const M: bool> Ctx<'_, M> {
    /// The element the variable of `depth` holds: a number for a `Sequence`
    /// (`AlgoSequence`), any element for a `Zip` (`updateLocalVar`).
    #[inline(never)]
    /// The positions of the variables around the node being evaluated,
    /// from the innermost out.
    pub(super) fn local_positions(&self) -> Vec<u32> {
        let mut positions = Vec::new();
        let mut local = self.locals;
        while let Some(l) = local {
            positions.push(l.position);
            local = l.up;
        }
        positions
    }

    pub(super) fn local(&self, depth: u32) -> Option<&Local<'_>> {
        let mut local = self.locals;
        while let Some(l) = local {
            if l.depth == depth {
                return Some(l);
            }
            local = l.up;
        }
        None
    }

    fn zip_source(&self, depth: u32) -> Option<(u32, u32)> {
        let mut sources = self.zip_sources;
        while let Some(zip) = sources {
            if let Some(&(_, start, len)) = zip.bindings.iter().find(|&(d, _, _)| *d == depth) {
                return Some((start, len));
            }
            sources = zip.up;
        }
        None
    }

    pub(super) fn is_list(&self, i: u32) -> bool {
        matches!(self.e.tys[i as usize], Ty::List(_))
    }

    /// Builds the list at `i` in the scratch buffer: where its elements
    /// start and how many there are; `None` when it is undefined.
    pub(super) fn list(&self, i: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        if lists.over() {
            return None;
        }
        let node = self.node(i);
        let run = self.list_node(i, node);
        match node {
            Node::Call(CallOp::Take, ..) => {
                if let Some(run) = run {
                    self.remember_list_shape(i, run);
                }
            }
            Node::If(IfMode::Algo, ..) => {
                let mark = lists.len();
                let initial = run.is_none()
                    && !lists.over()
                    && !self.e.list_history.records().shapes.contains_key(&i);
                if let Some(run) = run {
                    self.remember_list_shape(i, run);
                } else if initial {
                    let template = self
                        .if_list_template(i)
                        .and_then(|branch| self.list_for_arithmetic(branch));
                    self.remember_list_shape(i, template.unwrap_or((mark, 0)));
                    lists.truncate(mark);
                }
            }
            _ => {}
        }
        run
    }

    fn remember_list_shape(&self, node: u32, (start, len): (u32, u32)) {
        let Some(lists) = self.lists else {
            return;
        };
        let mut history = self.e.list_history.records();
        let old = history
            .shapes
            .get(&node)
            .map_or(0, |shape| super::list::ListShape::len(shape));
        if lists.charge(2 * u64::from(len)) {
            // the shape keeps every nested element too, within the same bound
            let budget = (MAX_ELEMENTS as usize).saturating_sub(history.elements - old);
            if let Some(shape) =
                super::list::shape_of(|i| Some(lists.read(self.c, i)), start, len, budget)
            {
                let kept = super::list::ListShape::len(&shape);
                if history.shapes.get(&node) != Some(&shape) {
                    history.shapes.insert(node, shape);
                    history.revision = history.revision.wrapping_add(1);
                }
                history.elements = history.elements - old + kept;
                return;
            }
        }
        if history.shapes.remove(&node).is_some() {
            history.elements -= old;
            history.revision = history.revision.wrapping_add(1);
        }
    }

    pub(super) fn cell_lookup(&self, column: u32, row: u32, kind: Kind) -> Option<Id> {
        let address = self.cell_address(column, row)?;
        let id = match &self.e.tool_cells {
            Some(cells) => cells
                .binary_search_by_key(&address, |&(address, _)| address)
                .ok()
                .map(|index| cells[index].1),
            None => self.c.spreadsheet_cell(address),
        }?;
        (self.c.kind(id) == kind).then_some(id)
    }

    fn cell_address(&self, column: u32, row: u32) -> Option<crate::spreadsheet::Address> {
        crate::spreadsheet::Address::from_numbers(self.full_number(column), self.full_number(row))
    }

    fn object_element(&self, id: Id) -> Option<Slot> {
        if self.c.kind(id) == Kind::List {
            let (start, len) = self.object_list(id)?;
            Some(Slot::list(start, len).with_object(id))
        } else if let Some(text) = self.c.text(id) {
            self.lists?
                .charge(text.len() as u64)
                .then(|| Slot::text(text, Some(id)))
        } else {
            Some(Slot::object(self.c, id))
        }
    }

    // GeoList.setPrintDecimals / setPrintFigures forward the list's
    // template only to unlabelled TextProperties children. Keep it out
    // of numeric expressions and of lists used as command arguments.
    fn literal_list(
        &self,
        first: u32,
        len: u32,
        rounding: Option<crate::kernel::text::TextRounding>,
    ) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let start = lists.reserve(len)?;
        let mut count = 0;
        for k in 0..len {
            lists.charge(1).then_some(())?;
            let item = first + k;
            let slot = if let (Some(_), Node::Item(i)) = (rounding, self.node(item)) {
                match self.node(i) {
                    Node::List(a, n) => {
                        let (base, count) = self.literal_list(a, n, rounding)?;
                        Slot::list(base, count)
                    }
                    Node::Obj(_) => self.element(item),
                    _ if self.e.tys[i as usize] == Ty::Text && self.dependent_list_item(i) => {
                        Self {
                            text_rounding: rounding,
                            ..*self
                        }
                        .element(item)
                    }
                    _ => self.element(item),
                }
            } else {
                self.element(item)
            };
            // AlgoDependentList keeps its input even when undefined,
            // but only includes a defined sibling of that input.
            if !slot.is_defined()
                && slot
                    .object_id()
                    .is_some_and(|id| self.c.is_nested_second_tangent(id))
            {
                continue;
            }
            lists.set(start + count, slot);
            count += 1;
        }
        Some((start, count))
    }

    fn list_node(&self, i: u32, node: Node) -> Option<(u32, u32)> {
        let lists = self.lists?;
        match node {
            // `AlgoDependentList`: one element per item
            Node::List(first, len) => self.literal_list(first, len, None),
            Node::Tuple(a, b) => self.list_coordinates(a, b),
            Node::Item(a) => self.list(a),
            Node::Local(depth, Elem::List) => {
                let local = self.local(depth)?;
                if self.use_zip_templates {
                    if let Some((start, len)) = self.zip_source(depth) {
                        let first = lists.read(self.c, start);
                        // GeoList.getGenericElement takes the last compatible
                        // element. A list template can only be set from a list.
                        let mut template = first.run()?;
                        for k in 1..len {
                            lists.charge(1).then_some(())?;
                            let Some(run) = lists.read(self.c, start + k).run() else {
                                break;
                            };
                            template = run;
                        }
                        return Some(template);
                    }
                }
                local.run
            }
            Node::Obj(id) => self.object_list(id),
            Node::CellLookup(column, row, kind) => {
                self.object_list(self.cell_lookup(column, row, kind)?)
            }
            Node::CellRange(first, len, _) => {
                if !lists.charge(u64::from(len)) {
                    return None;
                }
                let cells = (first..first + len).filter_map(|item| {
                    let Node::CellItem(id) = self.node(item) else {
                        return None;
                    };
                    (!self.c.is_blank_cell(id)).then_some(id)
                });
                let count = cells.clone().count() as u32;
                let start = lists.reserve(count)?;
                for (offset, id) in cells.enumerate() {
                    let slot = self.object_element(id)?;
                    lists.set(start + offset as u32, slot);
                }
                Some((start, count))
            }
            Node::Bin(Bin::SetDifference, a, b) => self.set_difference(a, b),
            Node::Bin(op @ (Bin::Parallel | Bin::Perpendicular), a, b) => {
                self.line_test_list(op, a, b)
            }
            Node::Bin(..) | Node::Un(..)
                if super::types::is_member_test(&self.e.nodes, i as usize) =>
            {
                let run = self.member_tests(i)?;
                if !super::types::is_independent(&self.e.nodes, i) {
                    self.booleans_to_numbers(run, super::MAX_DEPTH)?;
                }
                Some(run)
            }
            Node::Bin(op, a, b) => self.list_binary(op, a, b),
            Node::Un(op, a) => self.list_unary(op, a),
            Node::Apply(f, a) => self.list_apply(f, self.list_for_arithmetic(a)?, super::MAX_DEPTH),
            Node::RootList(a) => self.root_list(a),
            Node::InequalityVertices(a) => {
                let Node::Obj(anchor) = self.node(a) else {
                    return None;
                };
                let crate::Def::Point(crate::algo::point::PointDef::InequalityVertex {
                    source,
                    owner,
                    ..
                }) = self.c.def(anchor)
                else {
                    return None;
                };
                let points = super::inequality::vertices(self.c, source, owner);
                let count = points.len().max(1) as u32;
                let start = lists.reserve(count)?;
                if points.is_empty() {
                    lists.set(start, super::list::Slot::point(crate::Value::Undefined));
                } else {
                    for (i, &(x, y)) in points.iter().enumerate() {
                        lists.set(
                            start + i as u32,
                            super::list::Slot::point(crate::Value::Point { x, y }),
                        );
                    }
                }
                Some((start, count))
            }
            Node::FunctionAsymptotes(a) => self.function_asymptotes(a),
            Node::Iteration {
                collect: true,
                mode,
                formula,
                initial,
                count,
                ..
            } => self.iteration_list(mode, formula, initial, count),
            Node::Iteration {
                collect: false,
                mode,
                formula,
                initial,
                count,
                ..
            } => self.iteration_last_list(mode, formula, initial, count),
            Node::Range(from, to, step) => self.range(from, to, step),
            Node::RandomList(op, args) => commands::random::list(self, op, args, i),
            Node::Algebra(op, a, b) => self.algebra_list(op, a, b),
            Node::Cas(op, a, _) => self.cas_list(op, a),
            Node::TextCmd(op, first, count) => self.text_list(op, first, count),
            Node::Seq(e, from, to, step, depth) => self.sequence(e, from, to, step, depth),
            Node::Call(op, first, len) => self.call_list(op, first, len),
            Node::Filter {
                keep: true,
                list,
                condition,
                local,
                elem,
                explicit,
            } => self.filter(list, condition, local, elem, explicit, true),
            Node::ListOp(ListOp::Product, l, n) => self.product_list(i, l, n),
            Node::ListOp(op, l, n) if op.makes_list() => commands::list_fn(self, i, op, l, n),
            // an element that is a list: its elements were built with the
            // list it belongs to
            Node::ListOp(op, l, n) => self.pick(op, l, n)?.run(),
            Node::If(..) => self.list_if(i),
            Node::Dilate(src, factor, center) => {
                let (r, sx, sy) = self.dilation(factor, center);
                // an undefined list keeps its elements, undefined (`GeoList.setUndefined`)
                let source = self.list(src).or_else(|| self.kept_run(src))?;
                with_command_budget(self.meter, || {
                    commands::dilate_list(self, i, source, r, sx, sy)
                })
            }
            Node::Transform(op, src, second, third) => {
                let source = self.list(src).or_else(|| self.kept_run(src))?;
                with_command_budget(self.meter, || {
                    commands::transform_list(self, i, op, second, third, source)
                })
            }
            _ => None,
        }
    }

    /// MyVecNode.evaluate broadcasts a scalar coordinate and pairs two
    /// lists only as far as their common length.
    fn list_coordinates(&self, a: u32, b: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let mut runs = [None; 2];
        let mut scalars = [0.0; 2];
        for (index, node) in [a, b].into_iter().enumerate() {
            if self.is_list(node) {
                runs[index] = Some(self.list(node)?);
            } else {
                let mark = lists.len();
                scalars[index] = self.fast(node);
                lists.truncate(mark);
            }
        }
        let len = runs.into_iter().flatten().map(|(_, len)| len).min()?;
        if !lists.charge(u64::from(len)) {
            return None;
        }
        let start = lists.reserve(len)?;
        for i in 0..len {
            let coordinate = |index: usize| match runs[index] {
                Some((from, _)) => number_of(lists.read(self.c, from + i)).unwrap_or(f64::NAN),
                None => scalars[index],
            };
            let (x, y) = (coordinate(0), coordinate(1));
            let point = if x.is_finite() && y.is_finite() {
                Slot::coords(Kind::Point, x, y)
            } else {
                Slot::undefined(Kind::Point)
            };
            lists.set(start + i, point);
        }
        Some((start, len))
    }

    /// One element of a list being built. A list element is built after
    /// what is there and kept; anything else is evaluated, and what that
    /// built is dropped.
    pub(super) fn element(&self, i: u32) -> Slot {
        if let Node::Local(depth, _) = self.node(i) {
            // the variable of a `Zip` holds the element itself; a number
            // keeps the ordinary path, so that its work is charged as
            // before
            if let Some(local) = self.local(depth) {
                if matches!(self.e.tys[i as usize], Ty::Object | Ty::Function) {
                    if let Some(slot) = local.object {
                        return slot.clone();
                    }
                }
                if local.run.is_some() || !matches!(local.value, Val::N(_)) {
                    return match local.run {
                        Some((start, len)) => Slot::list(start, len),
                        None => match local.value {
                            Val::V(x, y) => Slot::coords(
                                if local.vector {
                                    Kind::Vector
                                } else {
                                    Kind::Point
                                },
                                x,
                                y,
                            ),
                            Val::C(x, y) => Slot::complex(x, y),
                            Val::B(b, _) => Slot::boolean(b),
                            Val::N(v) => Slot::number(v),
                        },
                    };
                }
            }
        }
        let literal_item = matches!(self.node(i), Node::Item(_));
        let i = match self.node(i) {
            Node::Item(a) => a,
            Node::ItemObject(id) => return Slot::object(self.c, id),
            _ => i,
        };
        if let Node::Call(CallOp::Lambda, first, _) = self.node(i) {
            // a function of the item, held by the list and bound by the
            // `Zip` variable
            return match self.node(first) {
                Node::Item(body) => self.lambda_slot(body),
                _ => Slot::undefined(Kind::Function),
            };
        }
        if matches!(self.e.tys[i as usize], Ty::Object | Ty::Function) {
            match self.node(i) {
                Node::Dilate(src, factor, center) => {
                    let slot = self.element(src);
                    let (r, sx, sy) = self.dilation(factor, center);
                    return commands::dilate_slot(self.c, &slot, r, sx, sy)
                        .unwrap_or_else(|| Slot::undefined(slot.kind));
                }
                Node::ListOp(
                    op @ (ListOp::Element(Some(Kind::Function))
                    | ListOp::ObjectIndex(Some(Kind::Function))),
                    list,
                    index,
                ) => {
                    let mark = self.lists.map(Lists::len);
                    let selected = self.pick(op, list, index);
                    if let (Some(lists), Some(mark)) = (self.lists, mark) {
                        lists.truncate(mark);
                    }
                    return selected.unwrap_or_else(|| Slot::undefined(Kind::Function));
                }
                Node::Local(..) if literal_item => return self.element(i),
                Node::Iteration {
                    collect: false,
                    mode,
                    formula,
                    initial,
                    count,
                    kind: Some(kind),
                } => {
                    return self
                        .iteration_object(mode, formula, initial, count)
                        .unwrap_or_else(|| Slot::undefined(kind));
                }
                Node::Obj(id) => return Slot::object(self.c, id),
                _ => {}
            }
        }
        if self.is_list(i) {
            return match self.list(i) {
                Some((start, len)) => {
                    let slot = Slot::list(start, len);
                    match self.node(i) {
                        Node::Obj(id) => slot.with_object(id),
                        _ => slot,
                    }
                }
                None => match self.node(i) {
                    Node::Obj(id) => Slot::object(self.c, id),
                    _ => self
                        .e
                        .kept_list_shape(i)
                        .map_or_else(|| Slot::undefined(Kind::List), Slot::undefined_list),
                },
            };
        }
        if let Node::FunctionObject(id) = self.node(i) {
            return Slot::object(self.c, id);
        }
        if let Node::Obj(id) = self.node(i) {
            if self.c.kind(id) == Kind::Point {
                let complex =
                    self.c.coordinate_mode(id) == Some(crate::algo::point::CoordMode::Complex);
                return Slot::point(self.c.stored_value(id))
                    .with_object(id)
                    .with_complex(complex);
            }
            if matches!(self.c.kind(id), Kind::Angle | Kind::Vector) {
                return Slot::object(self.c, id);
            }
        }
        let mark = self.lists.map(Lists::len);
        if self.e.tys[i as usize] == Ty::Text {
            let object = match self.node(i) {
                Node::Obj(id) => Some(id),
                _ => None,
            };
            let text = self.text(i);
            if let (Some(lists), Some(mark)) = (self.lists, mark) {
                lists.truncate(mark);
            }
            return text.map_or_else(|| Slot::undefined(Kind::Text), |s| Slot::text(s, object));
        }
        let x = self.full(i).val;
        if let (Some(lists), Some(mark)) = (self.lists, mark) {
            lists.truncate(mark);
        }
        match x {
            Val::N(v) => {
                use crate::algo::measure::MeasureDef;
                use crate::kernel::angle::{AngleDef, AngleSource};
                let angle = match self.node(i) {
                    Node::Cmd(crate::Def::AngleObject(angle), _) => Some(angle),
                    Node::Cmd(crate::Def::Measure(MeasureDef::Angle(a, b, d)), _) => {
                        Some(AngleDef::new(AngleSource::Points(a, b, d)))
                    }
                    _ => None,
                };
                if let Some(angle) = angle {
                    let geometry = v
                        .is_finite()
                        .then(|| angle.source.drawing(self.c, v, angle.style))
                        .flatten();
                    return Slot::with_angle(Slot::number(v).value, geometry);
                }
                let mut slot = Slot::number(v);
                if self.e.tys[i as usize] == Ty::Num(1)
                    || (matches!(
                        self.node(i),
                        Node::ListOp(
                            ListOp::Sxx { late: true, .. } | ListOp::SigmaXX { late: true, .. },
                            ..
                        )
                    ) && self.e.list_history.records().x_moment_kinds.get(&i)
                        == Some(&Kind::Angle))
                {
                    slot.kind = Kind::Angle;
                }
                if let Node::Obj(id) = self.node(i) {
                    slot.with_object(id)
                } else {
                    slot
                }
            }
            Val::V(x, y) => {
                // a `Zip` binds the element itself (`updateLocalVar`),
                // which keeps its class
                let kind = match self.node(i) {
                    Node::Local(depth, _) => {
                        if self.local(depth).is_some_and(|local| local.vector) {
                            Kind::Vector
                        } else {
                            Kind::Point
                        }
                    }
                    _ => super::types::vec_kind(self.c, &self.e.nodes, &self.e.tys, i),
                };
                if literal_item
                    && kind == Kind::Point
                    && (x.is_infinite() || y.is_infinite())
                    && self.dependent_list_item(i)
                {
                    Slot::undefined(kind)
                } else {
                    Slot::coords(kind, x, y)
                }
            }
            // a complex number is a point in the style `COORD_COMPLEX`
            Val::C(x, y) => {
                if literal_item
                    && (x.is_infinite() || y.is_infinite())
                    && self.dependent_list_item(i)
                {
                    Slot::complex(f64::NAN, f64::NAN)
                } else {
                    Slot::complex(x, y)
                }
            }
            Val::B(false, false)
                if matches!(self.node(i), Node::Algebra(super::AlgebraOp::IsPrime, ..)) =>
            {
                Slot::undefined(Kind::Boolean)
            }
            Val::B(b, _) => {
                let slot = Slot::boolean(b);
                if let Node::Obj(id) = self.node(i) {
                    slot.with_object(id)
                } else {
                    slot
                }
            }
        }
    }

    // AlgebraProcessor creates the entries of a literal list individually.
    // A point expression that reads objects is an AlgoDependentPoint.
    pub(super) fn dependent_list_item(&self, i: u32) -> bool {
        self.stop(1)
            || match self.node(i) {
                Node::Obj(_)
                | Node::Apply(..)
                | Node::Apply2(..)
                | Node::ApplyN(..)
                | Node::Local(..)
                | Node::Cmd(..) => true,
                Node::Bin(op, ..) if op.is_command() => true,
                // A list command creates a dependent result even with literal inputs.
                node if super::is_list_node(&node) => true,
                node => super::children(&node).any(|child| self.dependent_list_item(child)),
            }
    }

    /// The elements of a list object: read in place, as `AlgoDependentList`
    /// and the commands read the `GeoList` itself; copied to the scratch
    /// buffer when too many list objects are read in place already.
    fn object_list(&self, id: Id) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let Value::List { len } = self.c.value(id) else {
            return None;
        };
        if let Some(start) = lists.object(id) {
            return Some((start, len));
        }
        let items = super::list_slots(self.c, id)?;
        if !lists.build(items.len() as u64) {
            return None;
        }
        if !lists.charge(items.len() as u64) {
            return None;
        }
        let mut arena = lists.arena.borrow_mut();
        let base = arena.len() as u32;
        arena.extend(items.iter().cloned().map(|mut slot| {
            if slot.run().is_some() {
                slot.start += base;
            }
            slot
        }));
        Some((base, len))
    }

    pub(super) fn list_for_arithmetic(&self, i: u32) -> Option<(u32, u32)> {
        if let Some(run) = self.list(i) {
            return Some(run);
        }
        self.kept_run(i)
    }

    /// Keeps the elements of a transformed list that is undefined for good:
    /// the transformations of the list still read them.
    pub(super) fn hide_list(&self, node: u32, start: u32, len: u32) {
        let Some(lists) = self.lists else {
            return;
        };
        if node != self.e.root {
            // a nested output is retained already
            return;
        }
        let Some(active) = lists.root_transform.take() else {
            return;
        };
        lists.remember_transform(node, start, len, active, false);
        let hidden = lists.nested_transforms.borrow();
        let items = &hidden[&node].items;
        lists.charge(items.len() as u64);
        let old = self.e.nested_transforms.get(&node);
        if !old.is_some_and(|old| super::list::same_slots(&old.items, items)) {
            let mut history = self.e.list_history.records();
            history.revision = history.revision.wrapping_add(1);
        }
    }

    /// The elements [`Ctx::hide_list`] kept.
    fn hidden_list(&self, i: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let computed = lists.nested_transforms.borrow();
        let out = match self.node(i) {
            Node::Obj(id) => {
                let Def::Expr(d) = self.c.def(id) else {
                    return None;
                };
                let e = super::entry(self.c, d);
                e.nested_transforms
                    .get(&e.root)
                    .filter(|_| e.stuck.contains(e.root))
            }
            Node::Transform(..) => computed.get(&i).filter(|_| self.e.stuck.contains(i)),
            _ => None,
        }?;
        let count = out.items.len() as u64;
        if !lists.build(count) || !lists.charge(count) {
            return None;
        }
        let mut arena = lists.arena.borrow_mut();
        let start = arena.len() as u32;
        super::list::copy_tree(&out.items, 0, out.len, &mut arena, None);
        Some((start, out.len))
    }

    /// The elements of an undefined list as the reference keeps them: those
    /// of a mirrored list, or the shape it had, every leaf undefined
    /// (`GeoList.setUndefined`).
    pub(super) fn kept_run(&self, i: u32) -> Option<(u32, u32)> {
        if let Some(run) = self.hidden_list(i) {
            return Some(run);
        }
        let kept = match self.node(i) {
            Node::Obj(id) => super::kept_list_shape(self.c, id),
            _ => self.e.kept_list_shape(i),
        }?;
        self.undefined_list_elements(&kept)
    }

    pub(super) fn transpose_row(&self, row: Slot) -> Option<(u32, u32)> {
        if let Some(run) = row.run() {
            return Some(run);
        }
        if let Some(shape) = row.list_shape() {
            return self.undefined_list_elements(shape);
        }
        let shape = super::kept_list_shape(self.c, row.object_id()?)?;
        self.undefined_list_elements(&shape)
    }

    /// Builds the kept shape in the scratch buffer: an undefined leaf for
    /// every element, and a defined list around the run of a nested one.
    fn undefined_list_elements(&self, kept: &[ListShape]) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let len = kept.len() as u32;
        let start = lists.reserve(len)?;
        for (j, shape) in (start..start + len).zip(kept) {
            let slot = match shape {
                ListShape::Leaf(kind) => Slot::undefined(*kind),
                ListShape::List(inner) => {
                    lists.charge(1).then_some(())?;
                    let (run, n) = self.undefined_list_elements(inner)?;
                    Slot::list(run, n)
                }
            };
            lists.set(j, slot);
        }
        lists.charge(u64::from(len)).then_some(())?;
        Some((start, len))
    }

    /// The list node `i` gives with the booleans of a comparison or of logic:
    /// what a text shows.
    pub(super) fn member_tests(&self, i: u32) -> Option<(u32, u32)> {
        match self.node(i) {
            Node::Bin(op, a, b) if super::types::is_member_test(&self.e.nodes, i as usize) => {
                self.list_binary(op, a, b)
            }
            Node::Un(Un::Not, a) => self.list_unary(Un::Not, a),
            _ => self.list(i),
        }
    }

    /// `MyList.addResult` in a dependent list: `toGeoElement` of a boolean,
    /// which is a `NumberValue`, is the number 1 or 0.
    fn booleans_to_numbers(&self, (start, len): (u32, u32), depth: u32) -> Option<()> {
        let lists = self.lists?;
        let depth = depth.checked_sub(1)?;
        lists.charge(u64::from(len)).then_some(())?;
        for i in start..start + len {
            let slot = lists.read(self.c, i);
            if let Some(run) = slot.run() {
                self.booleans_to_numbers(run, depth)?;
            } else if let Value::Bool(value) = slot.value {
                lists.set(i, Slot::number(bool_number(value)));
            }
        }
        Some(())
    }

    /// `MyList.apply` of a two-operand operation: element by element, or
    /// every element with the other operand. Lists of unequal length give
    /// an empty list; a point or vector result is a point.
    fn list_binary(&self, op: Bin, a: u32, b: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        // the operand that is no list first, so that what it builds goes
        let scalar = |j: u32| {
            let mark = lists.len();
            let v = self.operand(j).val;
            lists.truncate(mark);
            v
        };
        let (la, lb) = (self.is_list(a), self.is_list(b));
        let left = (!la).then(|| scalar(a));
        let right = (!lb).then(|| scalar(b));
        let ra = if la {
            Some(self.list_for_arithmetic(a)?)
        } else {
            None
        };
        let rb = if lb {
            Some(self.list_for_arithmetic(b)?)
        } else {
            None
        };
        if op == Bin::VectorProduct {
            if let (Some(l), Some(r)) = (ra, rb) {
                return self.list_vector_product(l, r);
            }
        }
        let nested = self.e.tys[a as usize] == Ty::List(Elem::List)
            || self.e.tys[b as usize] == Ty::List(Elem::List);
        if nested {
            if let (Some(left), Some(right)) = (ra, rb) {
                return self.arithmetic_list_pair(op, left, right);
            }
            if let (Bin::Pow, Some(left), Some(power)) = (op, ra, right) {
                if let Some(result) = self.matrix_power(left, power.num()) {
                    return result;
                }
            }
        }
        let len = match (ra, rb) {
            (Some((_, n)), Some((_, m))) if n != m => return Some((lists.len(), 0)),
            (Some((_, n)), _) | (_, Some((_, n))) => n,
            (None, None) => return None,
        };
        let start = lists.reserve(len)?;
        if !lists.charge(u64::from(len)) {
            return None;
        }
        // a complex number added to the numbers of a list gives complex
        // numbers; the elements of a list of complex numbers are plain
        // coordinates here (`MyList.apply`)
        let complex_scalar =
            (!la && matches!(left, Some(Val::C(..)))) || (!lb && matches!(right, Some(Val::C(..))));
        let scalar_slot = |value| match value {
            Val::N(x) => Slot::number(x),
            Val::V(x, y) => Slot::coords(Kind::Point, x, y),
            Val::C(x, y) => Slot::complex(x, y),
            Val::B(value, _) => Slot::boolean(value),
        };
        for k in 0..len {
            if nested {
                let l = ra.map_or_else(
                    || scalar_slot(left.unwrap()),
                    |(s, _)| lists.read(self.c, s + k),
                );
                let r = rb.map_or_else(
                    || scalar_slot(right.unwrap()),
                    |(s, _)| lists.read(self.c, s + k),
                );
                let slot = self.fold_list_element(op, &l, &r, super::MAX_DEPTH)?;
                lists.set(start + k, slot);
                continue;
            }
            let x = left.unwrap_or_else(|| {
                ra.map_or(Val::N(f64::NAN), |(s, _)| {
                    slot_val(&lists.read(self.c, s + k))
                })
            });
            let y = right.unwrap_or_else(|| {
                rb.map_or(Val::N(f64::NAN), |(s, _)| {
                    slot_val(&lists.read(self.c, s + k))
                })
            });
            lists.set(start + k, combine(op, x, y, complex_scalar));
        }
        Some((start, len))
    }

    /// `MyList.vectorProduct` of two lists of length 3 (the cross product)
    /// or 2 (`{0, 0, ax by - ay bx}`), whose elements multiply as the
    /// operators do (two vectors to their scalar product). Lists of unequal
    /// length give an empty list (`MyList.apply`); other equal lengths are
    /// refused by the reference when it evaluates them: undefined here.
    fn list_vector_product(
        &self,
        (sa, na): (u32, u32),
        (sb, nb): (u32, u32),
    ) -> Option<(u32, u32)> {
        let lists = self.lists?;
        if na != nb {
            return Some((lists.len(), 0));
        }
        let read = |s: u32, k: u32| slot_val(&lists.read(self.c, s + k));
        let cross = |p: Val, q: Val, r: Val, t: Val| {
            combine(
                Bin::Sub,
                binary(Bin::Mul, p, q, false),
                binary(Bin::Mul, r, t, false),
                false,
            )
        };
        let (ax, ay, bx, by) = (read(sa, 0), read(sa, 1), read(sb, 0), read(sb, 1));
        let product = match na {
            3 => {
                let (az, bz) = (read(sa, 2), read(sb, 2));
                [
                    cross(ay, bz, az, by),
                    cross(az, bx, ax, bz),
                    cross(ax, by, ay, bx),
                ]
            }
            2 => [Slot::number(0.0), Slot::number(0.0), cross(ax, by, ay, bx)],
            _ => return None,
        };
        let start = lists.reserve(3)?;
        if !lists.charge(3) {
            return None;
        }
        for (k, slot) in (0..).zip(product) {
            lists.set(start + k, slot);
        }
        Some((start, 3))
    }

    /// `ExpressionNodeEvaluator.handleMinus` of a list and a point or
    /// vector, in either order, is not element by element: `GeoVec2D.sub`
    /// reads a list of two elements as `(x, y)` (`evaluateDouble`: a
    /// boolean is 0 or 1, a point or a list not a number); a list of any
    /// other length gives an undefined result.
    #[inline(never)]
    fn list_minus_vector(&self, a: u32, b: u32) -> Val {
        use Val::{N, V};
        let undefined = V(f64::NAN, f64::NAN);
        let Some(lists) = self.lists else {
            return undefined;
        };
        let (list, vector, reverse) = if self.is_list(a) {
            (a, b, false)
        } else {
            (b, a, true)
        };
        let coordinate = |slot: Slot| match slot_val(&slot) {
            N(v) => v,
            Val::B(b, _) => bool_number(b),
            V(..) | Val::C(..) => f64::NAN,
        };
        let mark = lists.len();
        let xy = self.list(list).and_then(|(s, n)| {
            (n == 2).then(|| {
                (
                    coordinate(lists.read(self.c, s)),
                    coordinate(lists.read(self.c, s + 1)),
                )
            })
        });
        lists.truncate(mark);
        let Some((lx, ly)) = xy else {
            return undefined;
        };
        match self.operand(vector).val {
            V(x, y) if reverse => V(x - lx, y - ly),
            V(x, y) => V(lx - x, ly - y),
            _ => undefined,
        }
    }

    fn step_derivative_source(&self, first: u32) -> Option<(Id, bool)> {
        use crate::algo::calculus::CalculusDef;
        let Node::Item(obj) = self.node(first) else {
            return None;
        };
        let Node::FunctionObject(id) = self.node(obj) else {
            return None;
        };
        let sampled = matches!(
            self.c.def(id),
            crate::Def::Calculus(CalculusDef::Data { .. } | CalculusDef::Freehand { .. })
        );
        Some((id, sampled))
    }

    /// A prime as a function uses the symbolic path except for
    /// conditionals. At a numeric argument it uses the fast rules.
    pub(super) fn step_derivative_defined(&self, first: u32, order: u32) -> Option<bool> {
        let (id, sampled) = self.step_derivative_source(first)?;
        if sampled {
            return Some(false);
        }
        let Some(entry) = self.application_entry(id) else {
            return Some(false);
        };
        let available = matches!(entry.nodes[entry.root as usize], Node::If(..))
            || self.step_symbolic_available(entry, Some(id))?;
        if !available {
            self.note_step_derivative(id, order);
        }
        Some(available && self.step_derivative_entry(first, order).is_some())
    }

    /// Record a failed symbolic request, never a result of a scalar
    /// derivative application. The request belongs to the source.
    pub(super) fn note_step_derivative(&self, id: Id, order: u32) {
        if let Some(m) = self.meter.or(self.lists).filter(|m| !m.over()) {
            if let Some(step) = m.step_cache().memory.borrow_mut().as_mut() {
                // A step can read more than one source. Each function
                // has its own result limit, regardless of reader count.
                if step.derivatives.len() < super::MAX_PRESENTATION_WORK as usize {
                    step.derivatives.insert((id, order));
                }
            }
        }
    }

    /// Check if the symbolic operation is available without starting a
    /// CAS session from a style read. The kernel-only backend expands
    /// polynomials within the work left in this expression.
    pub(super) fn step_symbolic_available(
        &self,
        entry: &Entry,
        source: Option<Id>,
    ) -> Option<bool> {
        if super::has_cas() {
            return Some(true);
        }
        let meter = self.meter.or(self.lists)?;
        if let Some(id) = source {
            if let Some(value) = meter.step_cache().symbolic.borrow().get(&id) {
                return meter.charge(1).then_some(*value);
            }
        }
        if !meter.charge(entry.nodes.len() as u64) {
            return None;
        }
        let mut b = super::equation::Builder::function(entry);
        let limit = meter.remaining_work();
        b.limit_expansion(limit);
        let polynomial = b.expand(self.c, entry.root).is_ok();
        if !meter.charge(limit - b.expansion_left()) || b.expansion_spent() {
            meter.give_up();
            return None;
        }
        if let Some(id) = source {
            meter
                .step_cache()
                .symbolic
                .borrow_mut()
                .insert(id, polynomial);
        }
        Some(polynomial)
    }

    /// Build each order of the fast derivative once for this read,
    /// without creating helper objects or asking the CAS. The source,
    /// result and each later application share the enclosing meter.
    pub(super) fn step_derivative_entry(
        &self,
        first: u32,
        order: u32,
    ) -> Option<std::rc::Rc<Entry>> {
        let (id, sampled) = self.step_derivative_source(first)?;
        let meter = self.meter.or(self.lists)?;
        if let Some(tree) = meter.step_cache().derivatives.borrow().get(&(id, order)) {
            return Some(tree.clone());
        }
        if sampled {
            // DataFunction and Function(list) have no differentiable
            // formula. Their first derivative evaluates to NaN. A
            // further prime differentiates that constant to zero.
            if !meter.charge(u64::from(order)) {
                return None;
            }
            let value = if order == 1 { f64::NAN } else { 0.0 };
            let parsed = super::reparse(
                self.c,
                crate::Kind::Function,
                &[Node::Num(value)],
                &[super::Lit::default()],
                0,
            )?;
            let tree = std::rc::Rc::new(super::function_entry(self.c, parsed));
            meter
                .step_cache()
                .derivatives
                .borrow_mut()
                .insert((id, order), tree.clone());
            return Some(tree);
        }
        let source = self.application_entry(id)?;
        let mut current = None;
        for offset in 1..=order {
            if let Some(tree) = meter.step_cache().derivatives.borrow().get(&(id, offset)) {
                if !meter.charge(1) {
                    return None;
                }
                current = Some(tree.clone());
                continue;
            }
            let entry = current.as_deref().unwrap_or(source);
            if !meter.charge(entry.nodes.len() as u64) {
                return None;
            }
            let Some(parsed) = crate::algo::calculus::derivative_tree(self.c, entry, 1, false)
            else {
                // In particular a refused reservation inside a rule
                // pass must not become a successful NaN increment.
                meter.give_up();
                return None;
            };
            if !meter.charge(parsed.nodes.len() as u64) {
                return None;
            }
            let tree = std::rc::Rc::new(super::function_entry(self.c, parsed));
            meter
                .step_cache()
                .derivatives
                .borrow_mut()
                .insert((id, offset), tree.clone());
            current = Some(tree);
        }
        current
    }

    pub(super) fn step_derivative(&self, first: u32, order: u32) -> Option<f64> {
        let e = self.step_derivative_entry(first, order)?;
        let Node::Item(a) = self.node(first + 1) else {
            return None;
        };
        let env = Env::Value(self.argument_number(a));
        let inner = Ctx::<M> {
            meter: self.meter,
            budget: self.enter(&e)?,
            ..Ctx::new(self.c, &e, &env)
        };
        Some(inner.fast(e.root))
    }

    pub(super) fn step_derivative_list(&self, first: u32, order: u32) -> Option<(u32, u32)> {
        let e = self.step_derivative_entry(first, order)?;
        self.map_application(
            ListFunction::Tree(&e),
            self.list_for_arithmetic(first + 1)?,
            super::MAX_DEPTH,
        )
    }

    /// Function application to a list maps over each row. A point
    /// contributes its first coordinate, as in a scalar call. Keep
    /// the work meter and depth of the enclosing expression.
    fn list_apply(&self, f: Id, run: (u32, u32), depth: u32) -> Option<(u32, u32)> {
        self.map_application(
            self.application_entry(f)
                .map_or(ListFunction::Sample(f), ListFunction::Tree),
            run,
            depth,
        )
    }

    fn map_application(
        &self,
        function: ListFunction<'_>,
        (s, n): (u32, u32),
        depth: u32,
    ) -> Option<(u32, u32)> {
        let depth = depth.checked_sub(1)?;
        let lists = self.lists?;
        if !lists.charge(u64::from(n)) {
            return None;
        }
        let start = lists.reserve(n)?;
        for k in 0..n {
            let item = lists.read(self.c, s + k);
            if let Some(row) = item.run() {
                let (at, count) = self.map_application(function, row, depth)?;
                lists.set(start + k, Slot::list(at, count));
                continue;
            }
            let x = match slot_val(&item) {
                Val::N(x) | Val::V(x, _) => x,
                Val::B(b, _) => bool_number(b),
                _ => return None,
            };
            let value = match function {
                ListFunction::Tree(e) => {
                    let env: Env<'_, M> = Env::Value(x);
                    let inner = Ctx {
                        meter: self.meter,
                        budget: self.enter(e)?,
                        ..Ctx::new(self.c, e, &env)
                    };
                    if e.root_ty() == Ty::Bool {
                        let Val::B(b, _) = inner.full(e.root).val else {
                            return None;
                        };
                        Slot::boolean(b)
                    } else {
                        Slot::number(inner.fast(e.root))
                    }
                }
                ListFunction::Sample(f) => {
                    Slot::number(self.sample_application(f, || x).unwrap_or(f64::NAN))
                }
            };
            lists.set(start + k, value);
        }
        Some((start, n))
    }

    /// `MyList.apply` of a one-operand operation.
    fn list_unary(&self, op: Un, a: u32) -> Option<(u32, u32)> {
        self.list_unary_run(op, self.list_for_arithmetic(a)?, super::MAX_DEPTH)
    }

    fn list_unary_run(&self, op: Un, (s, n): (u32, u32), depth: u32) -> Option<(u32, u32)> {
        let depth = depth.checked_sub(1)?;
        let lists = self.lists?;
        let start = lists.reserve(n)?;
        if !lists.charge(u64::from(n)) {
            return None;
        }
        for k in 0..n {
            let item = lists.read(self.c, s + k);
            if op == Un::FractionalPart {
                if let Some(row) = item.run() {
                    let (at, count) = self.list_unary_run(op, row, depth)?;
                    lists.set(start + k, Slot::list(at, count));
                    continue;
                }
            }
            let slot = match slot_val(&item) {
                Val::B(b, _) if op == Un::Not => Slot::boolean(!b),
                Val::N(x) if op == Un::Not => Slot::boolean(x == 0.0),
                Val::B(b, _) => Slot::number(scalar(op, bool_number(b), false)),
                Val::N(x) => Slot::number(scalar(op, x, false)),
                // the element is a `GeoVec2D`: a complex number for the
                // operations that take one, whatever its style; the result
                // list holds plain points
                Val::V(x, y) | Val::C(x, y) => match op {
                    Un::X | Un::Real => Slot::number(x),
                    Un::Y | Un::Imaginary => Slot::number(y),
                    Un::Abs => Slot::number(complex_abs(x, y)),
                    Un::Arg => Slot::number(y.atan2(x)),
                    Un::Alt => Slot::number(0.0),
                    Un::Floor | Un::Ceil | Un::Round => {
                        let (x, y) = match op {
                            Un::Floor => (x.floor(), y.floor()),
                            Un::Ceil => (x.ceil(), y.ceil()),
                            _ => (coordinate_round(x), coordinate_round(y)),
                        };
                        Slot::coords(Kind::Point, x, y)
                    }
                    Un::Sin
                    | Un::Cos
                    | Un::Tan
                    | Un::Csc
                    | Un::Sec
                    | Un::Cot
                    | Un::Sinh
                    | Un::Cosh
                    | Un::Tanh
                    | Un::Csch
                    | Un::Sech
                    | Un::Coth
                    | Un::Asin
                    | Un::AsinD
                    | Un::Acos
                    | Un::AcosD
                    | Un::Atan
                    | Un::Exp
                    | Un::Ln
                    | Un::Sqrt
                    | Un::Cbrt
                    | Un::Conjugate => match complex_unary(op, x, y) {
                        Val::C(x, y) => Slot::coords(Kind::Point, x, y),
                        other => Slot::number(other.num()),
                    },
                    _ => Slot::number(f64::NAN),
                },
            };
            lists.set(start + k, slot);
        }
        Some((start, n))
    }

    /// A list command that gives a number, a point or a boolean; the result
    /// is a helper object, and what it built is dropped.
    #[inline(never)]
    fn list_command(&self, i: u32, op: ListOp, l: u32, n: u32) -> Ex {
        if matches!(op, ListOp::Sum | ListOp::Product)
            && self.e.tys[l as usize] == Ty::List(Elem::Function)
        {
            return Ex::plain(Val::N(self.function_fold(op, l, n).unwrap_or(f64::NAN)));
        }
        let Some(lists) = self.lists else {
            return Ex::plain(Val::N(f64::NAN));
        };
        let mark = lists.len();
        let val = commands::list_value(self, i, op, l, n);
        lists.truncate(mark);
        Ex {
            obj: true,
            ..Ex::plain(val)
        }
    }

    pub(super) fn function_fold_terms(&self, list: u32, limit: u32) -> Option<&[Slot]> {
        let Node::Obj(id) = self.node(list) else {
            return None;
        };
        let len = match self.c.value(id) {
            Value::List { len } => len,
            Value::Undefined => {
                let Def::Expr(d) = self.c.def(id) else {
                    return None;
                };
                let source = super::entry(self.c, d);
                if !source.retains_function_items() {
                    return None;
                }
                source.items.len() as u32
            }
            _ => return None,
        };
        let count = if limit == super::NONE {
            len
        } else {
            u32::try_from(self.full_number(limit) as i32).ok()?
        };
        if count == 0 || count > len || self.stop(u64::from(count)) {
            return None;
        }
        super::list_slots(self.c, id)?.get(..count as usize)
    }

    pub(super) fn fold_value(&self, term: &Slot, x: f64) -> Option<f64> {
        term.numeric_cell()
            .or_else(|| self.apply_slot(term, x, None))
    }

    fn function_fold(&self, op: ListOp, list: u32, limit: u32) -> Option<f64> {
        let x = self.variable();
        let mut terms = self.function_fold_terms(list, limit)?.iter();
        let mut result = self.fold_value(terms.next()?, x)?;
        for term in terms {
            let value = self.fold_value(term, x)?;
            result = if op == ListOp::Product {
                result * value
            } else {
                result + value
            };
        }
        Some(result)
    }

    /// A command of more arguments than a [`Node::ListOp`] holds that gives
    /// a number (see [`commands::list::call_value`]).
    #[inline(never)]
    fn call_command(&self, op: CallOp, first: u32, len: u32) -> Ex {
        let Some(lists) = self.lists else {
            // a function sampled without a list buffer (a fold over its
            // variable): the call gets a metered one of its own, with a
            // share of the bound of one evaluation, as a plot samples the
            // function many times
            let own = Lists::new(Vec::new());
            own.end.set(
                own.end
                    .get()
                    .min(work_done().saturating_add(SAMPLE_CALL_WORK)),
            );
            let ex = Ctx {
                lists: Some(&own),
                ..*self
            }
            .call_command(op, first, len);
            return if own.over() {
                Ex::plain(Val::N(f64::NAN))
            } else {
                ex
            };
        };
        let mark = lists.len();
        let val = commands::call_value(self, op, first, len).unwrap_or(Val::N(f64::NAN));
        lists.truncate(mark);
        Ex {
            obj: true,
            ..Ex::plain(val)
        }
    }

    /// The list an operand of a set operator reads. An undefined list
    /// object still holds elements in the reference, which the operators
    /// read as they are: the shape kept of it stands in for them, and a
    /// list without any reads as empty.
    fn set_list(&self, i: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        if let Some(run) = self.list(i) {
            return Some(run);
        }
        if lists.over() {
            return None;
        }
        let kept = match self.node(i) {
            Node::Obj(id) => super::kept_list_shape(self.c, id),
            _ => self.e.kept_list_shape(i),
        };
        match kept {
            Some(shape) => self.undefined_list_elements(&shape),
            None => Some((lists.len(), 0)),
        }
    }

    /// The left operand of `∈` as a list element is compared: an object by
    /// its object, anything else as [`Ctx::element`] builds it.
    fn set_element(&self, i: u32) -> Option<Slot> {
        if self.is_list(i) {
            return self.list(i).map(|(start, len)| Slot::list(start, len));
        }
        Some(match self.node(i) {
            Node::Obj(id) | Node::FunctionObject(id) | Node::ItemObject(id) => {
                Slot::object(self.c, id)
            }
            // `Segment(A, B) ∈ l`: an inline command is an unlabelled object
            Node::Cmd(def, hint) => Slot::with_value(
                def.kind(),
                with_command_budget(self.meter, || self.c.command_value(def, hint))?,
            ),
            _ => self.element(i),
        })
    }

    /// `Operation.IS_ELEMENT_OF`, `IS_SUBSET_OF` and `IS_SUBSET_OF_STRICT`
    /// (`MyList.isElementOf`, `listContains`, `listContainsStrict`): a
    /// defined boolean. Two values are equal as `==` finds them
    /// (`ExpressionNode.isEqual`). The empty set is a subset of every set,
    /// and a strict subset of every other set; a repeated element counts
    /// once. `None` when the evaluation is past its bounds.
    #[inline(never)]
    fn set_test(&self, op: Bin, a: u32, b: u32) -> Option<bool> {
        if let (Bin::Element, Node::Obj(point), Node::Obj(set)) = (op, self.node(a), self.node(b)) {
            if self.c.kind(point) == Kind::Point
                && crate::algo::predicate::is_element_set(self.c.kind(set))
            {
                return Some(crate::algo::predicate::point_element_of(self.c, point, set));
            }
        }
        let Some(lists) = self.lists else {
            return self.function_set_test(op, a, b);
        };
        let mark = lists.len();
        let found = self.find_in_sets(op, a, b);
        if !lists.over() {
            // the result is a boolean: what it built is dropped
            lists.truncate(mark);
        }
        found
    }

    /// [`Ctx::set_test`] in a function, whose samples have no scratch buffer:
    /// the thread keeps one, so that sampling allocates nothing.
    fn function_set_test(&self, op: Bin, a: u32, b: u32) -> Option<bool> {
        thread_local! {
            static SCRATCH: RefCell<Vec<Slot>> = const { RefCell::new(Vec::new()) };
        }
        let lists = Lists::new(SCRATCH.take());
        let found = Ctx {
            lists: Some(&lists),
            ..*self
        }
        .find_in_sets(op, a, b);
        let mut arena = lists.into_arena();
        arena.clear();
        SCRATCH.replace(arena);
        found
    }

    /// The test of [`Ctx::set_test`], which builds its operands in the
    /// scratch buffer.
    fn find_in_sets(&self, op: Bin, a: u32, b: u32) -> Option<bool> {
        let lists = self.lists?;
        if op == Bin::Equal {
            // `MyList.isEqual`: the same size and equal elements in order
            let (x, xlen) = self.set_list(a)?;
            let (y, ylen) = self.set_list(b)?;
            return lists.charge(u64::from(xlen.min(ylen)) + 2).then(|| {
                xlen == ylen
                    && (0..xlen).all(|k| {
                        self.equal_elements(&lists.read(self.c, x + k), &lists.read(self.c, y + k))
                    })
            });
        }
        if op == Bin::Element {
            let element = self.set_element(a)?;
            let (start, len) = self.set_list(b)?;
            return lists.charge(u64::from(len) + 2).then(|| {
                (0..len).any(|k| self.equal_elements(&element, &lists.read(self.c, start + k)))
            });
        }
        let (needles, nlen) = self.set_list(a)?;
        let (haystack, hlen) = self.set_list(b)?;
        // every needle scans the haystack, and a strict subset scans the
        // other way round too (`listContainsStrict`)
        let scans = u64::from(nlen).saturating_mul(u64::from(hlen));
        let scans = if op == Bin::Subset {
            scans
        } else {
            scans.saturating_mul(2)
        };
        if !lists.charge(scans + u64::from(nlen + hlen) + 2) {
            return None;
        }
        let read = |i: u32| lists.read(self.c, i);
        // `listContains` compares each haystack element with the needle,
        // in that order: at the tolerance's edge `isEqual` is not symmetric
        let mut contained = nlen == 0 && (op == Bin::Subset || hlen != 0);
        if nlen != 0 {
            contained = true;
            'needles: for k in 0..nlen {
                let needle = read(needles + k);
                for j in 0..hlen {
                    if self.equal_elements(&read(haystack + j), &needle) {
                        continue 'needles;
                    }
                }
                contained = false;
                break;
            }
            if contained && op == Bin::SubsetStrict {
                // the sets are equal when every haystack element has a needle
                contained = false;
                'haystack: for j in 0..hlen {
                    let hay = read(haystack + j);
                    for k in 0..nlen {
                        if self.equal_elements(&hay, &read(needles + k)) {
                            continue 'haystack;
                        }
                    }
                    contained = true;
                    break;
                }
            }
        }
        Some(contained)
    }

    /// Two text elements as `toValueString` compares them; an undefined
    /// text reads as the empty string.
    fn set_text_equal(&self, a: &Slot, b: &Slot) -> bool {
        let text = |s: &Slot| {
            s.text_value()
                .or_else(|| s.object_id().and_then(|id| self.c.text(id)))
                .unwrap_or("")
                .to_owned()
        };
        text(a) == text(b)
    }

    /// Whether two list elements are equal as `ExpressionNode.isEqual`
    /// finds them: numbers, booleans and segments (their lengths) within
    /// `STANDARD_PRECISION`, points and vectors per coordinate, texts as
    /// strings, lists element by element, and other objects by
    /// `isEqualExtended`. An undefined value equals nothing.
    fn equal_elements(&self, a: &Slot, b: &Slot) -> bool {
        if let (Some(x), Some(y)) = (set_number(a), set_number(b)) {
            return math::is_equal_eps(x, y, STANDARD_PRECISION);
        }
        match (a.kind, b.kind) {
            (Kind::Text, Kind::Text) => self.set_text_equal(a, b),
            (Kind::Point | Kind::Vector, Kind::Point | Kind::Vector) => {
                match (slot_val(a), slot_val(b)) {
                    (Val::V(x, y), Val::V(u, v)) => math::is_equal(x, u) && math::is_equal(y, v),
                    _ => false,
                }
            }
            // `MyList.isEqual`: as many elements, and each pair equal
            (Kind::List, Kind::List) => match (a.run(), b.run()) {
                (Some((x, n)), Some((y, m))) => {
                    let Some(lists) = self.lists else {
                        return false;
                    };
                    n == m
                        && lists.charge(u64::from(n) + 1)
                        && (0..n).all(|k| {
                            self.equal_elements(
                                &lists.read(self.c, x + k),
                                &lists.read(self.c, y + k),
                            )
                        })
                }
                _ => false,
            },
            _ => match (a.object_id(), b.object_id()) {
                (Some(x), Some(y)) => crate::algo::predicate::objects_equal(self.c, x, y),
                _ => false,
            },
        }
    }

    /// `MyList.setDifference`: the elements of the first list that equal no
    /// element of the second, as they are; `None` past the bounds.
    fn set_difference(&self, a: u32, b: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let (from, len) = self.set_list(a)?;
        let (remove, rlen) = self.set_list(b)?;
        // every element scans the second list until it finds an equal one
        let scans = u64::from(len).saturating_mul(u64::from(rlen));
        if !lists.charge(scans + u64::from(len + rlen) + 1) {
            return None;
        }
        let start = lists.reserve(len)?;
        let mut kept = 0u32;
        'elements: for k in 0..len {
            let slot = lists.read(self.c, from + k);
            for j in 0..rlen {
                if self.equal_elements(&slot, &lists.read(self.c, remove + j)) {
                    continue 'elements;
                }
            }
            // the list is a dependent list expression: a number value
            // (a segment, a polygon, ...) is stored as a number
            // (`AlgoDependentListExpression.toGeo`)
            lists.set(start + kept, number_value_slot(&slot));
            kept += 1;
        }
        lists.truncate(start + kept);
        Some((start, kept))
    }

    /// A copy of `len` elements from `from` at the end of the buffer.
    pub(super) fn copy_run(&self, from: u32, len: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let start = lists.reserve(len)?;
        if !lists.charge(u64::from(len)) {
            return None;
        }
        for k in 0..len {
            lists.set(start + k, lists.read(self.c, from + k));
        }
        Some((start, len))
    }

    /// The coefficients a `GeoLine` holds for an operand of `∥` or `⟂`: an
    /// object, also one the kernel holds undefined (NaN where GeoGebra's
    /// are NaN), or an inline command.
    fn line_coefficients(&self, i: u32) -> Line3 {
        let nan = (f64::NAN, f64::NAN, f64::NAN);
        match self.node(i) {
            Node::Obj(id) => vector::raw_or_undefined(self.c, id).unwrap_or(nan),
            Node::CellLookup(column, row, kind) => self
                .cell_lookup(column, row, kind)
                .and_then(|id| vector::raw_or_undefined(self.c, id))
                .unwrap_or(nan),
            Node::Cmd(def, hint) => {
                match with_command_budget(self.meter, || self.c.command_value(def, hint)) {
                    Some(value) => predicate::line_of_value(&value),
                    // the line is undefined: the coefficients GeoGebra
                    // keeps (`Line(A, A)`)
                    None => vector::undefined_definition(self.c, &def).unwrap_or(nan),
                }
            }
            // the line the condition picks (`If(a > 0, g, h)`); none is
            // an undefined line
            Node::If(..) => {
                let mark = self.lists.map(Lists::len);
                let chosen = self.if_alternative(i);
                if let (Some(lists), Some(mark)) = (self.lists, mark) {
                    lists.truncate(mark);
                }
                chosen.map_or(nan, |branch| self.line_coefficients(branch))
            }
            _ => nan,
        }
    }

    /// The coefficients of a list element that is a line.
    fn slot_line(&self, slot: &Slot) -> Line3 {
        slot.object_id()
            .and_then(|id| vector::raw_or_undefined(self.c, id))
            .unwrap_or_else(|| predicate::line_of_value(&slot.value))
    }

    /// `GeoLine.isParallel` and `isPerpendicular`: a defined boolean.
    #[inline(never)]
    fn line_test(&self, op: Bin, a: u32, b: u32) -> Val {
        let g = self.line_coefficients(a);
        let h = self.line_coefficients(b);
        Val::B(line_predicate(op, g, h), true)
    }

    /// `MyList.apply` of `∥` or `⟂` with a list operand: element by
    /// element, or every element with the other operand. Lists of unequal
    /// length give an empty list. The reference stores each boolean of the
    /// list as a `GeoNumeric`.
    fn line_test_list(&self, op: Bin, a: u32, b: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let mark = lists.len();
        let line = |j: u32| {
            let g = self.line_coefficients(j);
            lists.truncate(mark);
            g
        };
        let (la, lb) = (self.is_list(a), self.is_list(b));
        let left = (!la).then(|| line(a));
        let right = (!lb).then(|| line(b));
        let ra = if la {
            Some(self.list_for_arithmetic(a)?)
        } else {
            None
        };
        let rb = if lb {
            Some(self.list_for_arithmetic(b)?)
        } else {
            None
        };
        if op == Bin::VectorProduct {
            if let (Some(l), Some(r)) = (ra, rb) {
                return self.list_vector_product(l, r);
            }
        }
        let len = match (ra, rb) {
            (Some((_, n)), Some((_, m))) if n != m => return Some((lists.len(), 0)),
            (Some((_, n)), _) | (_, Some((_, n))) => n,
            (None, None) => return None,
        };
        let start = lists.reserve(len)?;
        if !lists.charge(u64::from(len) + 2) {
            return None;
        }
        let runs = (ra.map(|r| r.0), rb.map(|r| r.0));
        for k in 0..len {
            let element = |from: Option<u32>| {
                from.map_or((f64::NAN, f64::NAN, f64::NAN), |s| {
                    self.slot_line(&lists.read(self.c, s + k))
                })
            };
            let g = left.unwrap_or_else(|| element(runs.0));
            let h = right.unwrap_or_else(|| element(runs.1));
            lists.set(
                start + k,
                Slot::number(bool_number(line_predicate(op, g, h))),
            );
        }
        Some((start, len))
    }
}

type Line3 = (f64, f64, f64);

/// `GeoLine.isParallel` (for `∥`) or `isPerpendicular` (for `⟂`): `g` is
/// the line on the left, `h` the one on the right.
fn line_predicate(op: Bin, g: Line3, h: Line3) -> bool {
    if op == Bin::Parallel {
        predicate::parallel(g, h)
    } else {
        predicate::perpendicular(g, h)
    }
}

/// The value of an element as `AlgoStats1D` reads it (`NumberValue`): a
/// number (NaN when undefined) or a boolean as 0 or 1; `None` for anything
/// else.
pub(super) fn number_of(slot: Slot) -> Option<f64> {
    match (slot.kind, slot.value) {
        (_, Value::Number(v)) => Some(v),
        (_, Value::Bool(b)) => Some(bool_number(b)),
        (Kind::Number | Kind::Angle, _) => Some(f64::NAN),
        _ => None,
    }
}

/// How many values `values` gives, `None` when they do not fit in what is
/// left of [`MAX_ELEMENTS`] or [`MAX_EVALUATION_WORK`]. Counting stops there, and the
/// evaluation is then past its bound, so that no loop around this one goes
/// on.
pub(super) fn count(lists: &Lists, values: impl Fn(&mut dyn FnMut(f64) -> bool)) -> Option<u32> {
    let room = MAX_ELEMENTS
        .saturating_sub(lists.built.get())
        .min(lists.end.get().saturating_sub(work_done()));
    let mut n: u64 = 0;
    values(&mut |_| {
        n += 1;
        n <= room
    });
    work(n);
    if n > room {
        lists.give_up();
        return None;
    }
    Some(n as u32)
}

/// The `NumberValue` of a list element: the area of a polygon, the length
/// of a polyline, an arc or a sector, or the length of a segment
/// (`GeoNumberValue`); `None` for anything else.
pub(super) fn geometry_number(slot: &Slot) -> Option<f64> {
    geometry_value(slot.kind, slot.value)
}

fn geometry_value(kind: Kind, value: Value) -> Option<f64> {
    Some(match (kind, value) {
        (Kind::Segment, Value::Segment { x1, y1, x2, y2 }) => segment_length(x1, y1, x2, y2),
        (Kind::Polygon, Value::Polygon { area }) => area.abs(),
        (Kind::Sector, Value::Sector { area }) => area,
        (Kind::PolyLine, Value::PolyLine { length }) | (Kind::Arc, Value::Arc { length }) => length,
        _ => return None,
    })
}

/// The `NumberValue` of a list element for `ExpressionNode.isEqual`: a
/// number, an angle, a boolean (1 or 0), or the number of a segment or
/// another number-valued object; `None` for anything else. An undefined
/// one is NaN, and a boolean 0.
fn set_number(slot: &Slot) -> Option<f64> {
    match (slot.kind, slot.value) {
        (_, Value::Number(v)) => Some(v),
        (_, Value::Bool(b)) => Some(bool_number(b)),
        (Kind::Number | Kind::Angle, _) => slot.numeric_cell(),
        (Kind::Segment | Kind::Polygon | Kind::PolyLine | Kind::Arc | Kind::Sector, _) => {
            Some(geometry_number(slot).unwrap_or(f64::NAN))
        }
        (Kind::Boolean, _) => Some(0.0),
        _ => None,
    }
}

/// The element a set difference keeps, as `AlgoDependentListExpression`
/// stores it: a number value is a plain number.
fn number_value_slot(slot: &Slot) -> Slot {
    match geometry_number(slot) {
        Some(v) => Slot::number(v),
        None => slot.clone(),
    }
}

/// An element as an operand. A complex element keeps its style
/// (`GeoPoint.getVector`).
pub(super) fn slot_val(s: &Slot) -> Val {
    match (s.kind, s.shown()) {
        (_, Value::Number(v)) => Val::N(v),
        (_, Value::Point { x, y } | Value::Vector { x, y }) => {
            if s.complex {
                Val::C(x, y)
            } else {
                Val::V(x, y)
            }
        }
        (_, Value::Bool(b)) => Val::B(b, true),
        (Kind::Point | Kind::Vector, _) => {
            if s.complex {
                Val::C(f64::NAN, f64::NAN)
            } else {
                Val::V(f64::NAN, f64::NAN)
            }
        }
        (Kind::Boolean, _) => Val::B(false, true),
        _ => Val::N(f64::NAN),
    }
}

/// One element of `MyList.apply` of a two-operand operation. The result
/// is a plain point in the coordinate style `COORD_CARTESIAN`: the list
/// algorithms copy the values into new points. Only a complex number that
/// is not an element (`complex_scalar`) makes a number into one.
pub(super) fn combine(op: Bin, x: Val, y: Val, complex_scalar: bool) -> Slot {
    let number = |v: Val| match v {
        Val::B(b, _) => Val::N(bool_number(b)),
        v => v,
    };
    if op.is_comparison() || op.is_logic() {
        // a member of a dependent list of booleans is the number 1 or 0
        let boolean = |v: Val| match v {
            Val::N(v) if op.is_logic() => Val::B(v != 0.0, true),
            v => v,
        };
        return match logic(op, boolean(x), boolean(y)) {
            Val::B(value, _) => Slot::boolean(value),
            _ => Slot::undefined(Kind::Boolean),
        };
    }
    let (x, y) = (number(x), number(y));
    let r = match (op, x, y) {
        (Bin::Pow | Bin::RootPow, Val::N(a), Val::N(e)) => Val::N(math::my_pow(a, e)),
        (Bin::Pow | Bin::RootPow, Val::V(a, b), Val::N(e)) => {
            Val::N(if e == 2.0 { a * a + b * b } else { f64::NAN })
        }
        (Bin::Pow | Bin::RootPow, Val::C(a, b), Val::N(e)) => complex_power_number(a, b, e),
        (
            Bin::Pow | Bin::RootPow,
            base @ (Val::V(..) | Val::C(..) | Val::N(_)),
            exponent @ Val::C(..),
        ) => complex_power(base, exponent),
        _ => binary(op, x, y, false),
    };
    // A number that a complex number is added to gives a complex number;
    // every other result is a plain point in the style `COORD_CARTESIAN`,
    // as the list algorithms copy their values into new points.
    let complex = complex_scalar
        && matches!(r, Val::C(..))
        && matches!((x, y), (Val::N(_), Val::C(..)) | (Val::C(..), Val::N(_)));
    match r {
        Val::N(v) => Slot::number(v),
        Val::V(a, b) => Slot::coords(Kind::Point, a, b),
        Val::C(a, b) if complex => Slot::complex(a, b),
        Val::C(a, b) => Slot::coords(Kind::Point, a, b),
        Val::B(b, _) => Slot::boolean(b),
    }
}

/// A one-argument operation on a number (`deg`: the argument is an angle).
pub(super) fn scalar(op: Un, x: f64, deg: bool) -> f64 {
    match op {
        Un::Factorial => math::factorial(x),
        Un::Sin => math::sin(x),
        Un::Cos => math::cos(x),
        Un::Tan => math::tan(x),
        Un::Csc => math::csc(x),
        Un::Sec => math::sec(x),
        Un::Cot => math::cot(x),
        Un::Sinh => x.sinh(),
        Un::Cosh => x.cosh(),
        Un::Tanh => x.tanh(),
        Un::Csch => math::csch(x),
        Un::Sech => 1.0 / x.cosh(),
        Un::Coth => 1.0 / x.tanh(),
        Un::Asin | Un::AsinD => math::asin(x),
        Un::Acos | Un::AcosD => math::acos(x),
        Un::Atan | Un::AtanD => x.atan(),
        Un::Asinh => super::special::asinh(x),
        Un::Acosh => super::special::acosh(x),
        Un::Atanh => super::special::atanh(x),
        Un::Sqrt => x.sqrt(),
        Un::Cbrt => math::cbrt(x),
        Un::Abs => x.abs(),
        Un::Length => f64::NAN,
        Un::Sgn => math::sgn(x),
        // MyDouble.fractionalPart uses the raw value, in radians for
        // angles. It does not round a value close to an integer.
        Un::FractionalPart => x - x.trunc(),
        Un::Floor => math::floor(x, deg),
        Un::Ceil => math::ceil(x, deg),
        Un::Round => math::round(x, 0.0, deg),
        Un::Exp => x.exp(),
        Un::Ln => x.ln(),
        Un::Log10 => math::log10(x),
        Un::Log2 => math::log2(x),
        // `Operation.REAL`, `IMAGINARY` and `CONJUGATE` of a number
        Un::Real | Un::Conjugate => x,
        Un::Imaginary => 0.0,
        // `Operation.ARG` of a number: 0, or π below zero; `ALT`: 0
        Un::Arg => {
            if x.is_finite() {
                if x < 0.0 {
                    std::f64::consts::PI
                } else {
                    0.0
                }
            } else {
                f64::NAN
            }
        }
        Un::Alt => 0.0,
        Un::Gamma => super::special::gamma(x),
        // `MyDouble.erf`, `psi`, `sineIntegral`, `cosineIntegral` and
        // `expIntegral`: `MyMath2`
        Un::Erf => super::special::erf(x),
        Un::Psi => math::digamma(x),
        Un::Zeta => super::zeta::zeta(x),
        Un::LambertW => super::zeta::lambert_w(x, 0.0),
        Un::Si => math::si(x),
        Un::Ci => math::ci(x),
        Un::Ei => math::ei(x),
        // `MyDouble.dirac` and `heaviside`
        Un::Dirac => {
            if x == 0.0 {
                f64::INFINITY
            } else {
                0.0
            }
        }
        Un::Heaviside => {
            if x < 0.0 {
                0.0
            } else {
                1.0
            }
        }
        Un::X | Un::Y | Un::Z | Un::Not => f64::NAN,
    }
}

/// The complex functions of `Operation` on the complex number `x + iy`
/// (`GeoVec2D.complex*`), whose result is a complex number; anything else
/// is an illegal argument, which the type check refuses.
fn complex_unary(op: Un, x: f64, y: f64) -> Val {
    use complex::Complex;
    let z = Complex::new(x, y);
    let result = match op {
        Un::Sin => z.sin(),
        Un::Cos => z.cos(),
        Un::Tan => z.tan(),
        Un::Csc => z.csc(),
        Un::Sec => z.sec(),
        Un::Cot => z.cot(),
        Un::Sinh => z.sinh(),
        Un::Cosh => z.cosh(),
        Un::Tanh => z.tanh(),
        Un::Csch => z.csch(),
        Un::Sech => z.sech(),
        Un::Coth => z.coth(),
        // the degree variants give the same complex value
        Un::Asin | Un::AsinD => z.asin(),
        Un::Acos | Un::AcosD => z.acos(),
        Un::Atan => z.atan(),
        Un::Exp => z.exp(),
        Un::Ln => z.log(),
        Un::Sqrt => z.sqrt(),
        // `GeoVec2D.complexCbrt`: `pow(new Complex(1 / 3d, 0))`
        Un::Cbrt => z.pow(Complex::new(1.0 / 3.0, 0.0)),
        Un::Conjugate => z.conjugate(),
        _ => return Val::N(f64::NAN),
    };
    from_complex(result)
}

/// `GeoVec2D.complexPower(GeoVec2D, NumberValue, GeoVec2D)`: a positive
/// whole exponent below 6 multiplies in place, the zero number to a
/// positive power stays zero, everything else is `Complex.pow(double)`.
fn complex_power_number(x: f64, y: f64, power: f64) -> Val {
    if x == 0.0 && y == 0.0 && power > 0.0 {
        return Val::C(0.0, 0.0);
    }
    if power == math::java_round(power) as f64 && power < 6.0 && power > 0.0 {
        let (mut cx, mut cy) = (x, y);
        for _ in 1..power as i32 {
            let next = cx * x - cy * y;
            cy = cy * x + cx * y;
            cx = next;
        }
        return Val::C(cx, cy);
    }
    from_complex(complex::Complex::new(x, y).pow_real(power))
}

/// `GeoVec2D.complexPower` of a base that is a point or a vector and an
/// exponent that is a complex number, or of a number and a complex one:
/// the number `e` to a complex power is `Complex.exp`.
fn complex_power(base: Val, exponent: Val) -> Val {
    let Some((u, v, _)) = exponent.coordinates() else {
        return Val::N(f64::NAN);
    };
    let exponent = complex::Complex::new(u, v);
    match base {
        Val::N(a) if math::is_euler(a) => from_complex(exponent.exp()),
        Val::N(a) => from_complex(complex::Complex::new(a, 0.0).pow(exponent)),
        Val::V(x, y) | Val::C(x, y) => from_complex(complex::Complex::new(x, y).pow(exponent)),
        _ => Val::N(f64::NAN),
    }
}

/// `Operation.LESS` and the other comparisons, `EQUAL_BOOLEAN`,
/// `NOT_EQUAL`, `AND`, `OR`, `XOR` and `IMPLICATION`. Comparisons are on
/// doubles with `Kernel.STANDARD_PRECISION`, never on exact decimals:
/// `0.1 + 0.2 == 0.3` holds because the doubles are within 1e-8. Both
/// operands are always evaluated, as upstream.
fn logic(op: Bin, l: Val, r: Val) -> Val {
    use Val::{B, N, V};
    let number = |v: Val| match v {
        N(x) => Some(x),
        B(b, _) => Some(bool_number(b)),
        V(..) | Val::C(..) => None,
    };
    match op {
        Bin::And | Bin::Or | Bin::Xor | Bin::Implies => match (l, r) {
            (B(a, da), B(b, db)) => B(
                match op {
                    Bin::And => a && b,
                    Bin::Or => a || b,
                    Bin::Xor => a ^ b,
                    _ => !a || b,
                },
                da && db,
            ),
            _ => B(false, false),
        },
        // `ExpressionNode.isEqual`: numbers by `isEqual(a, b, eps)`, points
        // and vectors by `GeoVec2D.isEqual`, anything else is not equal;
        // always defined
        Bin::Equal | Bin::NotEqual => {
            let equal = match (number(l), number(r), l.coordinates(), r.coordinates()) {
                (Some(a), Some(b), ..) => math::is_equal_eps(a, b, STANDARD_PRECISION),
                (_, _, Some((a, b, _)), Some((c, d, _))) => {
                    math::is_equal(a, c) && math::is_equal(b, d)
                }
                _ => false,
            };
            B(equal == (op == Bin::Equal), true)
        }
        _ => {
            let (a, b) = (number(l).unwrap_or(f64::NAN), number(r).unwrap_or(f64::NAN));
            let value = match op {
                Bin::Less => math::is_greater(b, a),
                Bin::Greater => math::is_greater(a, b),
                Bin::LessEqual => math::is_greater_equal(b, a),
                _ => math::is_greater_equal(a, b),
            };
            B(value, a.is_finite() && b.is_finite())
        }
    }
}

/// `DoubleOperation.apply` for `+ - * /` (with the checks of `MyDouble.mult`
/// and `MyDouble.div` first): on decimals when both operands have one and
/// neither is infinite, else on doubles.
fn arithmetic(op: Bin, l: &Ex, r: &Ex) -> Ex {
    let (special, ldec) = l.left();
    let (a, b) = (l.num(), r.num());
    let double = match op {
        Bin::Add => a + b,
        Bin::Sub => a - b,
        Bin::Mul => a * b,
        _ => a / b,
    };
    let skip = match op {
        // `? * anything = ?`
        Bin::Mul => a.is_nan() || b.is_nan(),
        // a division by zero is an imprecise double
        Bin::Div => b == 0.0,
        _ => false,
    };
    if !skip && a.is_finite() && b.is_finite() {
        if let (Some(x), Some(y)) = (ldec, r.dec.as_ref()) {
            let (Some(x), Some(y)) = (x.get(a), y.get(b)) else {
                return Ex::kept(special, double);
            };
            let (x, y) = (x.as_ref(), y.as_ref());
            let d = match op {
                Bin::Add => x.add(y),
                Bin::Sub => x.sub(y),
                Bin::Mul => x.mul(y),
                _ => x.div(y),
            };
            if let Some(d) = d {
                return Ex::exact(d);
            }
        }
    }
    Ex::kept(special, double)
}

/// `MyDouble.round(digits)` and `doRound`: digits that are not whole give
/// `NaN`; an angle in degrees rounds its degrees; a `MySpecialDouble` with a
/// decimal uses `setScale(digits, HALF_UP)`; otherwise the double is
/// rounded and, for a `MySpecialDouble`, made exact (`setPrecise`).
fn round(special: bool, dec: Option<&Exact>, x: f64, digits: f64, deg: bool) -> Ex {
    let v = math::round(x, digits, deg);
    if deg || !math::is_integer(digits) {
        return Ex::kept(special, v);
    }
    if let Some(d) = dec.filter(|_| special).and_then(|d| d.get(x)) {
        if let Some(r) = d.set_scale_half_up(i64::from(digits as i32)) {
            return Ex::exact(r);
        }
    }
    precise(special, v)
}

/// An object as an operand, with its decimal (see [`Ex`]).
fn object_ex(c: &Construction, id: Id) -> Ex {
    let val = object(c, id);
    if !c.kind(id).is_number() {
        return Ex::plain(val);
    }
    let (dec, special) = match c.def(id) {
        Def::Expr(d) if d.angle_style == super::AngleStyle::Unbounded => {
            (super::entry(c, d).extra.exact(), false)
        }
        Def::Number(_) => {
            let d = super::free_decimal(c, id).cloned().map(Exact::Dec);
            let special = d.is_some();
            (d, special)
        }
        // `GeoAngle.getNumber()` is a plain number
        Def::Angle(_) => (super::free_decimal(c, id).cloned().map(Exact::Dec), false),
        _ => (None, false),
    };
    Ex {
        val,
        dec,
        special,
        obj: true,
    }
}

/// The complex result of an operation, in the coordinate style `COORD_COMPLEX`
/// (`GeoVec2D.fromComplex`).
fn from_complex(z: complex::Complex) -> Val {
    Val::C(z.re, z.im)
}

/// `Math.round(double)`, whose result is a `long`: it saturates at the
/// range of one, and `NaN` gives 0.
fn coordinate_round(x: f64) -> f64 {
    math::java_round(x) as f64
}

/// `handlePlus`, `handleMinus`, `handleMult`, `handleDivide` and the
/// two-argument functions. A number added to a vector is added to both
/// coordinates; the product of two vectors is their scalar product. A
/// complex number (a `GeoVec2D` in the style `COORD_COMPLEX`) takes the
/// operations of the complex arithmetic: a sum or a difference with a
/// number moves the real part only, the product of two is a complex
/// product, and the quotient of two vectors, or of a number and a vector,
/// is a complex quotient whatever their style.
fn binary(op: Bin, l: Val, r: Val, left_angle: bool) -> Val {
    use Val::{N, V};
    if op == Bin::VectorProduct {
        // `handleVectorProduct`: the coordinates of any two points, vectors
        // or complex numbers
        if let (Some((a, b, _)), Some((c, d, _))) = (l.coordinates(), r.coordinates()) {
            return N(a * d - b * c);
        }
    }
    // the result is a complex number when an operand is one (`getToStringMode`)
    let complex = matches!(l, Val::C(..)) || matches!(r, Val::C(..));
    if let (Some((a, b, _)), Some((c, d, _))) = (l.coordinates(), r.coordinates()) {
        let quotient = matches!(op, Bin::Div | Bin::Pow | Bin::RootPow);
        if complex || quotient {
            return match op {
                // `GeoVec2D.add` and `sub`: coordinate by coordinate
                Bin::Add => Val::C(a + c, b + d),
                Bin::Sub => Val::C(a - c, b - d),
                // `complexMultiply` and `complexDivide`
                Bin::Mul => {
                    from_complex(complex::Complex::new(a, b).multiply(complex::Complex::new(c, d)))
                }
                Bin::Div => {
                    from_complex(complex::Complex::new(a, b).divide(complex::Complex::new(c, d)))
                }
                Bin::Pow | Bin::RootPow => complex_power(l, r),
                // `ROUND2` of a vector works on both coordinates and keeps
                // the style (`GeoVec2D.round`)
                Bin::Round2 => Val::C(coordinate_round(a), coordinate_round(b)),
                _ => N(f64::NAN),
            };
        }
    }
    if complex {
        return match (l, r) {
            (Val::C(a, b), N(n)) => match op {
                // `GeoVec2D.add` and `sub` of a vector and a number: the
                // real part only
                Bin::Add => Val::C(a + n, b),
                Bin::Sub => Val::C(a - n, b),
                // `GeoVec2D.mult` and `div`: both coordinates
                Bin::Mul => Val::C(a * n, b * n),
                Bin::Div => Val::C(a / n, b / n),
                Bin::Round2 => Val::C(coordinate_round(a), coordinate_round(b)),
                _ => N(f64::NAN),
            },
            (N(n), Val::C(c, d)) => match op {
                Bin::Add => Val::C(c + n, d),
                // `GeoVec2D.sub(NumberValue, GeoVec2D)`: `(b - a.x, -a.y)`
                Bin::Sub => Val::C(n - c, -d),
                Bin::Mul => Val::C(c * n, d * n),
                // `complexDivide(NumberValue, GeoVec2D)`
                Bin::Div => {
                    from_complex(complex::Complex::new(n, 0.0).divide(complex::Complex::new(c, d)))
                }
                _ => N(f64::NAN),
            },
            _ => N(f64::NAN),
        };
    }
    match (op, l, r) {
        (Bin::Add, N(a), N(b)) => N(a + b),
        (Bin::Add, V(a, b), V(c, d)) => V(a + c, b + d),
        (Bin::Add, V(a, b), N(n)) => V(a + n, b + n),
        (Bin::Add, N(n), V(a, b)) => V(a + n, b + n),
        (Bin::Sub, N(a), N(b)) => N(a - b),
        (Bin::Sub, V(a, b), V(c, d)) => V(a - c, b - d),
        (Bin::Sub, V(a, b), N(n)) => V(a - n, b - n),
        (Bin::Sub, N(n), V(a, b)) => V(n - a, n - b),
        (Bin::Mul, N(a), N(b)) => N(a * b),
        (Bin::Mul, N(n), V(a, b)) | (Bin::Mul, V(a, b), N(n)) => V(a * n, b * n),
        (Bin::Mul, V(a, b), V(c, d)) => N(a * c + b * d),
        // `GeoVec2D.vectorProduct`
        (Bin::VectorProduct, V(a, b), V(c, d)) => N(a * d - b * c),
        (Bin::Div, N(a), N(b)) => N(a / b),
        (Bin::Div, V(a, b), N(n)) => V(a / n, b / n),
        // `complexDivide`: a number divided by a vector is a complex number
        // whatever its style (two vectors are divided above)
        (Bin::Div, N(n), V(c, d)) => {
            from_complex(complex::Complex::new(n, 0.0).divide(complex::Complex::new(c, d)))
        }
        (Bin::Atan2 | Bin::Atan2D, N(y), N(x)) => N(y.atan2(x)),
        // `MyDouble.log(base)`
        (Bin::LogB, N(base), N(x)) => N(x.ln() / base.ln()),
        (Bin::Round2, N(x), N(digits)) => N(math::round(x, digits, left_angle)),
        // `MyDouble.polygamma`, `gammaIncomplete`, `gammaIncompleteRegularized`
        // and `beta`: `MyMath2`
        (Bin::Polygamma, N(order), N(x)) => N(math::polygamma(order, x)),
        (Bin::GammaIncomplete, N(a), N(x)) => N(super::special::gamma_incomplete(a, x)),
        (Bin::LambertW, N(x), N(branch)) => N(super::zeta::lambert_w(x, branch)),
        (Bin::GammaRegularized, N(a), N(x)) => {
            N(super::special::regularized_gamma_p(a, x).unwrap_or(f64::NAN))
        }
        (Bin::Beta, N(a), N(b)) => N(super::special::beta(a, b)),
        (Bin::FoldCount, N(from), N(to)) => N(math::fold_count(from, to)),
        (Bin::Ncr | Bin::Npr, N(a), N(b)) => N(commands::binary(op, a, b)),
        (op, N(a), N(b)) if op.is_command() => N(commands::binary(op, a, b)),
        _ => N(f64::NAN),
    }
}

/// The coordinates of an object as an operand: a point or vector in the
/// coordinate style `COORD_COMPLEX` is a complex number
/// (`GeoPoint.getVector` keeps the style).
fn object_coordinates(c: &Construction, id: Id, x: f64, y: f64) -> Val {
    if c.coordinate_mode(id) == Some(crate::algo::point::CoordMode::Complex) {
        Val::C(x, y)
    } else {
        Val::V(x, y)
    }
}

/// An object as an operand: an expression object gives its raw result
/// (infinities kept); an undefined object gives `NaN`.
fn object(c: &Construction, id: Id) -> Val {
    let nan = f64::NAN;
    match (c.kind(id), c.def(id), c.value(id)) {
        (Kind::Number | Kind::Vector, Def::Expr(d), _) => match super::raw(c, d) {
            Raw::Num(v) => Val::N(v),
            Raw::Vec(x, y) | Raw::Complex(x, y) => object_coordinates(c, id, x, y),
            Raw::List(_) | Raw::Homogeneous(_) | Raw::Curve(..) => Val::N(nan),
        },
        (Kind::Angle, Def::Expr(d), Value::Undefined)
            if d.angle_style == super::AngleStyle::Unbounded =>
        {
            match super::raw(c, d) {
                Raw::Num(v) => Val::N(v),
                _ => Val::N(nan),
            }
        }
        (Kind::Number | Kind::Angle, _, Value::Number(v)) => Val::N(v),
        (Kind::Number | Kind::Angle, _, _) => Val::N(nan),
        (Kind::Point, _, Value::Point { x, y }) | (Kind::Vector, _, Value::Vector { x, y }) => {
            object_coordinates(c, id, x, y)
        }
        (Kind::Point | Kind::Vector, _, _) => object_coordinates(c, id, nan, nan),
        // `GeoBoolean.getMyBoolean`: the value, defined
        (Kind::Boolean, _, Value::Bool(b)) => Val::B(b, true),
        (Kind::Boolean, _, _) => Val::B(false, true),
        (kind, _, value) => Val::N(geometry_value(kind, value).unwrap_or(nan)),
    }
}

/// A command computed in place.
fn command(c: &Construction, def: Def, hint: Hint) -> Val {
    let nan = f64::NAN;
    match c.command_value(def, hint) {
        Some(Value::Number(v)) => Val::N(v),
        Some(Value::Point { x, y } | Value::Vector { x, y }) => Val::V(x, y),
        Some(Value::Bool(b)) => Val::B(b, true),
        Some(Value::Segment { x1, y1, x2, y2 }) => Val::N(segment_length(x1, y1, x2, y2)),
        _ if def.kind() == Kind::Boolean => Val::B(false, true),
        _ if def.kind().is_number() => Val::N(nan),
        _ => Val::V(nan, nan),
    }
}

/// `GeoVec2D.complexAbs`, the modulus of `x + iy` (Apache Commons Math's
/// `Complex.abs`, which documents `NaN` when a part is `NaN`, else
/// infinity when a part is infinite); finite parts give `MyMath.length`.
fn complex_abs(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        f64::NAN
    } else if x.is_infinite() || y.is_infinite() {
        f64::INFINITY
    } else {
        length(x, y)
    }
}

/// `MyMath.length`: the length of `(x, y)` without overflow.
pub(in crate::expr) fn length(x: f64, y: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0.0 {
        ay
    } else if ay == 0.0 {
        ax
    } else if ax > ay {
        let t = ay / ax;
        ax * (1.0 + t * t).sqrt()
    } else {
        let t = ax / ay;
        ay * (1.0 + t * t).sqrt()
    }
}
