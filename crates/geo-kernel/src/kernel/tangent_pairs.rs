//! The order of two tangents when the construction is built again. A replay
//! knows neither the frames of an animation nor the continuity of the live
//! document, which both can decide which tangent is the first.

use super::{
    ConicIntersectionOrder, Construction, Def, Id, Kind, PolygonDef, SavedOrder, TangentDef,
    TangentOutput, TangentState, Value,
};
use crate::algo::intersect::tangent_state::TangentInputs;
use crate::expr::independent_definition;
use crate::script::saved::Property;
use std::collections::BTreeMap;

/// The old name of each object that has a new one.
pub(crate) type Names<'a> = BTreeMap<&'a str, &'a str>;

/// The pairs of tangents while an object gets a new definition.
pub struct TangentsBefore {
    target: String,
    /// The kind of an object that takes the target's place without a new
    /// document: of a free target, or of a polygon that only its sides read.
    kept: Option<Kind>,
    /// The pair the target is a tangent of.
    own: Option<usize>,
    /// By the first slot, with the labels of what the pair is taken from.
    pairs: BTreeMap<usize, (TangentState, [String; 2], TangentInputs)>,
    /// The pair and the line of every tangent.
    lines: BTreeMap<String, (usize, Value)>,
}

impl Construction {
    /// The first line of every pair, which tells its order as it does in a file.
    pub(super) fn tangent_order(&self) -> impl Iterator<Item = (usize, SavedOrder)> + '_ {
        let pairs = self.tangent_outputs.iter().enumerate();
        pairs
            .filter(|&(slot, output)| output.helper == slot)
            .map(|(_, output)| {
                (
                    output.owner,
                    SavedOrder::Tangents(self.values[output.owner]),
                )
            })
    }

    /// The pairs of tangents as a file has them, for the end of the file. A
    /// pair comes before the pairs that depend on it. No point is on an
    /// undefined line.
    pub fn first_tangents(&self) -> impl Iterator<Item = Property> + '_ {
        self.tangent_order().filter_map(|(owner, order)| {
            let label = &self.labels[owner];
            let line = match order {
                SavedOrder::Tangents(Value::Line { a, b, c }) => [a, b, c],
                _ => [f64::NAN; 3],
            };
            (self.id(label) == Some(Id(owner))).then(|| Property::FirstTangent {
                label: label.clone(),
                line,
            })
        })
    }

    /// Reads the order of a pair, with `id` as one of its tangents, from a file.
    pub(crate) fn read_tangent_order(&mut self, id: Id, [a, b, c]: [f64; 3]) {
        self.put_tangents_on(id, Value::Line { a, b, c }, true);
    }

    /// What `id` was in `old`, where `names` tells the old name of what has a
    /// new one. The condition to show an object is called after it.
    pub(crate) fn counterpart(&self, id: usize, old: &Construction, names: &Names) -> Option<Id> {
        let label = &self.labels[id];
        let name = label.find(':').map_or(0, |at| at + 1);
        match names.get(&label[name..]) {
            Some(was) => old.id(&format!("{}{was}", &label[..name])),
            None => old.id(label),
        }
    }

    /// The pairs of tangents go on as they are in `old`, when they are still
    /// at the same place, where the last frame took them. `pairs` holds the old
    /// and the new name of what is called otherwise, and no old name for what
    /// the edit changed.
    pub fn carry_tangents_from(&mut self, old: &Construction, pairs: &[(String, String)]) {
        self.carry_animations_from(old);
        let (edited, pairs): (Vec<_>, Vec<_>) = pairs.iter().partition(|(was, _)| was.is_empty());
        let names = pairs.iter().map(|(was, now)| (&**now, &**was)).collect();
        self.carry_common_tangents_from(old, &names);
        let renamed = self.tangent_outputs.len() == old.tangent_outputs.len();
        let mut carried = BTreeMap::new();
        // The slots after a deleted pair move together.
        let mut shift = 0;
        for slot in 0..self.tangent_outputs.len() {
            if self.tangent_outputs[slot].helper != slot {
                continue;
            }
            let was = self.counterpart(self.tangent_outputs[slot].owner, old, &names);
            let near = slot.wrapping_add(shift);
            let same = old.tangent_outputs.get(near);
            let from = if same.is_some_and(|same| was == Some(Id(same.owner))) {
                Some(near)
            } else {
                was.map_or(renamed.then_some(slot), |id| old.tangent_slot(id.0))
            };
            let Some(from) = from.map(|from| old.tangent_outputs[from].helper) else {
                continue;
            };
            shift = from.wrapping_sub(slot);
            carried.insert(from, slot);
            let state = old.tangent_outputs[from].state;
            if state.same_place(&self.tangent_outputs[slot].state) {
                self.set_tangents(slot, state);
            }
        }
        self.carry_locus_copies_from(old, &names, &carried);
        let edited: Vec<_> = edited.iter().map(|(_, now)| &**now).collect();
        self.carry_locus_drivers_from(old, &names, &edited);
    }

    /// The first slots of the pairs of tangents that depend on `id`, and the
    /// objects that do.
    pub(super) fn tangents_below(&self, id: Id) -> (Vec<usize>, Vec<bool>) {
        let mut seen = vec![false; self.len()];
        let mut pairs = Vec::new();
        let mut stack: Vec<_> = self.direct_dependents(id).collect();
        while let Some(id) = stack.pop() {
            if std::mem::replace(&mut seen[id.0], true) {
                continue;
            }
            stack.extend(self.direct_dependents(id));
            let slot = self.tangent_slot(id.0);
            pairs.extend(slot.map(|slot| self.tangent_outputs[slot].helper));
        }
        pairs.sort_unstable();
        pairs.dedup();
        (pairs, seen)
    }

    /// `updateCascade` of the objects `ids` with the values they have.
    pub fn update_again(&mut self, ids: &[Id]) {
        for &id in ids {
            self.settle_tangents(id);
        }
        self.recalculate_loci(|c| {
            let below = ids.iter().map(|&id| c.tangents_below(id).1);
            let below: Vec<_> = below.collect();
            move |locus| below.iter().any(|below| below[locus])
        });
    }

    /// Decides the order of the pairs below `id` that is still open, as its
    /// `updateCascade` does, and puts the points that a locus moved back.
    pub fn settle_tangents(&mut self, id: Id) {
        self.update_locus_drivers(id);
        let mut outputs = self.tangent_outputs.iter().enumerate();
        if !outputs.any(|(slot, output)| output.helper == slot && output.state.is_open()) {
            return;
        }
        let (pairs, below) = self.tangents_below(id);
        for slot in pairs {
            self.settle_pair(slot, |conic| conic == id || below[conic.0]);
        }
    }

    /// `Construction.updateConstruction` updates every pair and locus once.
    pub fn settle_all_tangents(&mut self) {
        self.restore_locus_drivers();
        for slot in 0..self.tangent_outputs.len() {
            if self.tangent_outputs[slot].helper == slot {
                self.settle_pair(slot, |_| false);
            }
        }
        // shortcut: a locus below a random number, which the caller draws
        // again, is recalculated twice; count both as one when it matters
        self.recalculate_all_loci();
    }

    fn settle_pair(&mut self, slot: usize, over_conic: impl Fn(Id) -> bool) {
        let TangentOutput {
            owner, mut state, ..
        } = self.tangent_outputs[slot];
        if let Some(d) = TangentDef::of(self.defs[owner]).filter(|_| state.is_open()) {
            state.repeat(self, d, over_conic(d.conic));
            self.set_tangents(slot, state);
        }
    }

    /// The second line of a nested command is a conditional list
    /// member. A named line written explicitly is always a member.
    pub(crate) fn is_nested_second_tangent(&self, id: Id) -> bool {
        self.label(id).starts_with('\0')
            && self
                .tangent_slot(id.0)
                .is_some_and(|slot| self.tangent_outputs[slot].helper != slot)
    }

    pub fn is_first_tangent(&self, id: Id) -> bool {
        self.tangent_slot(id.0)
            .is_some_and(|slot| self.tangent_outputs[slot].helper == slot)
    }

    /// Whether `id` is or depends on a second tangent of a pair that has only
    /// the first one now.
    pub fn reads_missing_tangent(&self, id: Id) -> bool {
        let missing = |id: Id| {
            self.tangent_slot(id.0).is_some_and(|slot| {
                let first = self.tangent_outputs[self.tangent_outputs[slot].helper].owner;
                self.values[first].is_defined() && !self.value(id).is_defined()
            })
        };
        let mut outputs = self.tangent_outputs.iter();
        if !outputs.any(|output| missing(Id(output.owner))) {
            return false;
        }
        let mut seen = vec![false; self.len()];
        let mut stack = vec![id];
        while let Some(id) = stack.pop() {
            if missing(id) {
                return true;
            }
            if !std::mem::replace(&mut seen[id.0], true) {
                stack.extend(self.reads(id));
            }
        }
        false
    }

    /// Replacing an object with dependents can rebuild the entire
    /// document, including pairs that do not depend on the object.
    pub fn has_tangents(&self) -> bool {
        !self.tangent_outputs.is_empty()
    }

    /// The XML gives no line for a nested Tangent. Check whether a single
    /// choice of its lines explains *all* the saved values below it, including
    /// the readers that already agreed. Only for a disposable import kernel:
    /// testing a choice moves the objects and can change intersection history.
    pub fn check_nested_tangents(
        &mut self,
        mismatches: &[Id],
        reader_cost: impl Fn(&str) -> usize,
        agrees: impl Fn(&Self, Id) -> bool,
    ) -> std::collections::BTreeSet<Id> {
        use std::collections::BTreeSet;
        let mut verified = BTreeSet::new();
        if self.tangent_outputs.is_empty() || mismatches.is_empty() {
            return verified;
        }
        let hidden = |slot: usize| self.labels[self.tangent_outputs[slot].owner].starts_with('\0');
        let mut pending: Vec<_> = self
            .tangent_outputs
            .iter()
            .filter(|output| hidden(output.helper))
            .map(|output| Id(output.owner))
            .collect();
        if pending.is_empty() {
            return verified;
        }
        let mut below = vec![false; self.len()];
        while let Some(id) = pending.pop() {
            if !std::mem::replace(&mut below[id.0], true) {
                pending.extend(self.direct_dependents(id));
            }
        }

        // Two pairs belong together when they share even one reader. A
        // disagreement in a separate component must still be reported.
        let work = crate::expr::IntersectionWork::new();
        for &start in mismatches {
            if !below.get(start.0).copied().unwrap_or(false) {
                continue;
            }
            pending.push(start);
            let mut group = Vec::new();
            while let Some(id) = pending.pop() {
                if !std::mem::replace(&mut below[id.0], false) {
                    continue;
                }
                group.push(id);
                // Built-in axes are parents with IDs outside the object array.
                pending.extend(self.reads(id).into_iter().filter(|id| id.0 < below.len()));
                pending.extend(self.direct_dependents(id));
                if let Some(slot) = self.tangent_slot(id.0) {
                    let first = self.tangent_outputs[slot].helper;
                    for output in self.tangent_outputs[first..]
                        .iter()
                        .take_while(|o| o.helper == first)
                    {
                        pending.push(Id(output.owner));
                    }
                }
            }
            group.sort_unstable_by_key(|&id| self.evaluation_rank(id));
            let costs: Vec<_> = group
                .iter()
                .map(|&id| reader_cost(self.label(id)) as u64)
                .collect();
            if self.try_nested_orders(&group, &costs, &work, &agrees) {
                verified.extend(group);
            }
        }
        verified
    }

    /// Walk the possible orders in construction order. Stop at the first
    /// conflicting saved reader, before trying any unrelated suffix. Derive
    /// each pair anew from the current inputs (an outer pair can appear or
    /// disappear when an inner one changes). No recursive descent.
    fn try_nested_orders(
        &mut self,
        group: &[Id],
        costs: &[u64],
        work: &crate::expr::IntersectionWork,
        agrees: &impl Fn(&Self, Id) -> bool,
    ) -> bool {
        let mut alternatives = Vec::new();
        let mut next = 0;
        while let Some(&id) = group.get(next) {
            if !work.charge(1u64.saturating_add(costs[next])) {
                return false;
            }
            next += 1;
            if self.label(id).starts_with('\0') && self.is_first_tangent(id) {
                let Some(d) = TangentDef::of(self.def(id)) else {
                    return false;
                };
                let Some(slot) = self.tangent_slot(id.0) else {
                    return false;
                };
                if !work.charge(group.len() as u64) {
                    return false;
                }
                let line = self.evaluate(self.def(id)).unwrap_or(Value::Undefined);
                let state = TangentState::read(self, d, [None; 2], line, self.continuous());
                self.set_tangents(slot, state);
                let mut other = d;
                other.which = 1 - d.which;
                if let Some(line) = state.value(other) {
                    let mut swapped = state;
                    swapped.put_on(d, line);
                    if swapped.value(d) != state.value(d) {
                        alternatives.push((next, slot, swapped));
                    }
                }
            } else if !agrees(self, id) {
                let Some((resume, slot, state)) = alternatives.pop() else {
                    return false;
                };
                if !work.charge(group.len() as u64) {
                    return false;
                }
                self.set_tangents(slot, state);
                next = resume;
            }
        }
        true
    }

    /// The pairs of tangents before another object takes the place of
    /// `target`. When nothing reads `target`, the document stays and its pairs
    /// go on: `None`. The sides of a polygon read it.
    pub fn tangents_before(&self, target: Id) -> Option<TangentsBefore> {
        let unread = self.children(target).next().is_none() && !self.is_sampled_point(target);
        let has_sides = matches!(self.def(target), Def::Polygon(PolygonDef::Polygon(_)));
        if unread && !has_sides {
            return None;
        }
        let mut before = TangentsBefore {
            target: self.label(target).to_owned(),
            kept: (unread || independent_definition(self, self.def(target)))
                .then(|| self.kind(target)),
            own: self
                .tangent_slot(target.0)
                .map(|slot| self.tangent_outputs[slot].helper),
            pairs: BTreeMap::new(),
            lines: BTreeMap::new(),
        };
        for (slot, output) in self.tangent_outputs.iter().enumerate() {
            let line = (output.helper, self.values[output.owner]);
            let label = self.labels[output.owner].clone();
            before.lines.insert(label, line);
            let d = TangentDef::of(self.defs[output.owner]);
            if let Some(d) = d.filter(|_| output.helper == slot) {
                let labels = [d.input, d.conic].map(|id| self.label(id).to_owned());
                let inputs = TangentInputs::kept(self, d);
                before.pairs.insert(slot, (output.state, labels, inputs));
            }
        }
        Some(before)
    }

    /// The pairs of tangents after another object took the place of the target
    /// of `old`. The reference then reads the document from a file
    /// (`Construction.replace`), where an object keeps its old place until it is
    /// updated: a pair is made at its old place, and right at the new one when
    /// it reads the target itself. With `same_algorithm` the document stays and
    /// its pairs go on, as they do when a free object takes the values of
    /// another one of its kind.
    pub fn read_tangents_from(&mut self, old: &TangentsBefore, same_algorithm: bool) {
        let kept = |id| {
            let kind = self.kind(id);
            Some(kind) == old.kept
                && (kind == Kind::Polygon || independent_definition(self, self.def(id)))
        };
        let same_algorithm = same_algorithm || self.id(&old.target).is_some_and(kept);
        let made_anew = self.made_anew(&old.target);
        let continuous = self.continuous();
        // Once, and not for every pair in `set_tangents`.
        self.set_conic_intersections_continuous(false);
        for slot in 0..self.tangent_outputs.len() {
            let TangentOutput { owner, helper, .. } = self.tangent_outputs[slot];
            let Some(d) = TangentDef::of(self.defs[owner]).filter(|_| helper == slot) else {
                continue;
            };
            let Some(&(saved, line)) = old.lines.get(&self.labels[owner]) else {
                continue;
            };
            let (state, labels, inputs) = &old.pairs[&saved];
            let mut state = *state;
            if same_algorithm {
                state.refresh(self, d, continuous);
            } else if old.own == Some(saved) {
                state = TangentState::read(self, d, [None; 2], Value::Undefined, continuous);
            } else {
                // An axis is no object of the document and stays.
                let made = labels.each_ref().map(|label| {
                    self.id(label)
                        .is_some_and(|id| made_anew.get(id.0) != Some(&true))
                        .then_some(*inputs)
                });
                let line = self.tangent_line_on_read(Id(owner), line);
                state = TangentState::read(self, d, made, line, continuous);
            }
            self.set_tangents(slot, state);
        }
        self.set_conic_intersections_continuous(continuous);
        if !same_algorithm {
            self.restart_locus_copies();
        }
    }

    /// The objects that a file with a new definition of `target` makes at their
    /// new places: a named point, line or vector gets its old coordinates at
    /// once, anything else is computed from the objects before it
    /// (`ConsElementXMLHandler.needsValuesFromXML`).
    fn made_anew(&self, target: &str) -> Vec<bool> {
        let mut anew = vec![false; self.len()];
        if let Some(id) = self.id(target) {
            // An intersection starts from the old point (`doReplaceInXML`).
            anew[id.0] =
                !self.is_intersection(id) || matches!(self.def(id), Def::IntersectLines(..));
        }
        for i in (0..self.len()).map(|rank| self.evaluation_id(rank)) {
            if !anew[i] {
                continue;
            }
            for child in self.children[i].iter() {
                let has_coordinates = matches!(
                    self.kind(child),
                    Kind::Point | Kind::Line | Kind::Segment | Kind::Ray | Kind::Vector
                );
                anew[child.0] |= !has_coordinates || self.labels[child.0].starts_with('\0');
            }
        }
        anew
    }

    /// Gives the pairs of tangents alone the order they have in `saved`.
    pub fn restore_tangent_order(
        &mut self,
        saved: &[(String, ConicIntersectionOrder)],
        read: bool,
    ) {
        for (label, order) in saved.iter().rev() {
            if let (Some(id), SavedOrder::Tangents(line)) = (self.id(label), order.0) {
                self.put_tangents_on(id, line, read);
            }
        }
    }

    /// A nested pair is a command in the XML. It has no saved line
    /// of its own. Its inputs may themselves include a nested pair.
    fn tangent_line_on_read(&self, id: Id, saved: Value) -> Value {
        if self.label(id).starts_with('\0') {
            self.evaluate(self.def(id)).unwrap_or(Value::Undefined)
        } else {
            saved
        }
    }

    /// The tangent `id` was the line `line`: it takes the other tangent point
    /// when only that one is on it. With `read` the pair is made anew first, as
    /// by reading a file: with its point on the conic it then has one tangent
    /// until the point leaves.
    pub(super) fn put_tangents_on(&mut self, id: Id, line: Value, read: bool) {
        let (Some(slot), Some(d)) = (self.tangent_slot(id.0), TangentDef::of(self.defs[id.0]))
        else {
            return;
        };
        let helper = self.tangent_outputs[slot].helper;
        let mut state = self.tangent_outputs[helper].state;
        if read {
            let line = self.tangent_line_on_read(id, line);
            state = TangentState::read(self, d, [None; 2], line, self.continuous());
        } else {
            state.put_on(d, line);
        }
        self.set_tangents(helper, state);
    }

    /// Gives the pair of tangents in `slot` the state `state`. Both lines move
    /// at once: one after the other would show the same line twice to an
    /// object that depends on both.
    fn set_tangents(&mut self, slot: usize, state: TangentState) {
        self.tangent_outputs[slot].state = state;
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for output in &self.tangent_outputs[slot..] {
            if output.helper != slot {
                break;
            }
            let i = output.owner;
            self.list_paths.mark_seen(i);
            let d = TangentDef::of(self.defs[i]);
            let value = d.and_then(|d| state.value(d)).unwrap_or(Value::Undefined);
            if !value.identical(&self.values[i]) {
                self.values[i] = value;
                for child in self.children[i].iter() {
                    dirty.insert(self.evaluation_rank(child));
                }
            }
        }
        if dirty.len == 0 {
            self.dirty = dirty;
            return;
        }
        // What follows them takes its order as in a replay, which runs
        // without continuity.
        let continuous = self.continuous();
        self.set_conic_intersections_continuous(false);
        self.resample_loci(dirty);
        self.set_conic_intersections_continuous(continuous);
    }
}

#[cfg(test)]
mod tests {
    use crate::script::load;
    use crate::{Construction, Value};

    /// R after the undo in the recording `nestedtangent-exchange-001`.
    #[test]
    fn undo_reads_a_nested_pair_of_tangents_anew() {
        let script = |a: f64| {
            format!(
                "a = {a}\nc = Circle((0, 0), 1)\nP = (a + 2, 0.5)\nQ = (2, 1)\n\
                 R = Reflect(Q, Tangent(P, c))\n"
            )
        };
        let point = |c: &Construction| match c.value(c.id("R").unwrap()) {
            Value::Point { x, y } => (x, y),
            other => panic!("expected a point, got {other:?}"),
        };
        let mut c = load(&script(-2.0)).unwrap();
        for a in [0.0, -4.0] {
            c.set_number(c.id("a").unwrap(), a).unwrap();
        }
        let live = point(&c);
        let mut edited = load(&script(-2.0)).unwrap();
        for line in ["a = 0", "a = -4"] {
            crate::script::exec(&mut edited, line).unwrap();
        }
        assert_eq!(point(&edited), live);
        let new = point(&load(&script(-4.0)).unwrap());
        assert_ne!(live, new, "dragging exchanges the tangents");
        let order: Vec<_> = c
            .conic_intersection_order()
            .into_iter()
            .map(|(label, order)| (label.to_owned(), order))
            .collect();
        c.restore_conic_intersection_order(&order, true);
        assert_eq!(point(&c), new);
    }
}
