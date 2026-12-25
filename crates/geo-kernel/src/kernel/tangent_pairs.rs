//! The order of two tangents when the construction is built again. A replay
//! knows neither the frames of an animation nor the continuity of the live
//! document, which both can decide which tangent is the first.

use super::{
    ConicIntersectionOrder, Construction, Def, Id, Kind, SavedOrder, TangentDef, TangentOutput,
    TangentState, Value,
};
use crate::script::saved::Property;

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

    /// The pairs of tangents go on as they are in `old`, when they are still
    /// at the same place, where the last frame took them. A pair with a new
    /// name has its old slot.
    pub fn carry_tangents_from(&mut self, old: &Construction) {
        self.carry_animations_from(old);
        let renamed = self.tangent_outputs.len() == old.tangent_outputs.len();
        for slot in 0..self.tangent_outputs.len() {
            if self.tangent_outputs[slot].helper != slot {
                continue;
            }
            let label = &self.labels[self.tangent_outputs[slot].owner];
            let from = old
                .id(label)
                .map_or(renamed.then_some(slot), |id| old.tangent_slot(id.0));
            let Some(from) = from.map(|from| old.tangent_outputs[from].helper) else {
                continue;
            };
            let state = old.tangent_outputs[from].state;
            if state.same_place(&self.tangent_outputs[slot].state) {
                self.set_tangents(slot, state);
            }
        }
    }

    /// Whether a pair of tangents depends on the object `id`.
    pub fn moves_tangents(&self, id: Id) -> bool {
        let mut seen = vec![false; self.len()];
        let mut stack: Vec<_> = self.direct_dependents(id).collect();
        while let Some(id) = stack.pop() {
            if self.tangent_slot(id.0).is_some() {
                return true;
            }
            if !std::mem::replace(&mut seen[id.0], true) {
                stack.extend(self.direct_dependents(id));
            }
        }
        false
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

    /// The pairs of tangents after another object took the place of `target` in
    /// `old`. The reference then reads the document from a file
    /// (`Construction.replace`), where an object keeps its old place until it is
    /// updated: a pair is made at its old place, and right at the new one when
    /// it reads `target` itself. With `same_algorithm`, or when nothing reads
    /// `target`, the document stays and its pairs go on.
    pub fn read_tangents_from(&mut self, old: &Construction, target: Id, same_algorithm: bool) {
        if old.direct_dependents(target).next().is_none() {
            return;
        }
        let made_anew = self.made_anew(old.label(target));
        let continuous = self.continuous();
        for slot in 0..self.tangent_outputs.len() {
            let TangentOutput { owner, helper, .. } = self.tangent_outputs[slot];
            let Some(d) = TangentDef::of(self.defs[owner]).filter(|_| helper == slot) else {
                continue;
            };
            let from = old.id(&self.labels[owner]);
            let Some((id, from, saved)) = from.and_then(|id| {
                let slot = old.tangent_outputs[old.tangent_slot(id.0)?].helper;
                Some((id, TangentDef::of(old.defs[id.0])?, slot))
            }) else {
                continue;
            };
            let state = if same_algorithm {
                let mut state = old.tangent_outputs[saved].state;
                state.refresh(self, d, continuous);
                state
            } else if old
                .tangent_slot(target.0)
                .is_some_and(|slot| old.tangent_outputs[slot].helper == saved)
            {
                TangentState::read([(&*self, d); 2], self, d, Value::Undefined, continuous)
            } else {
                let made = [from.input, from.conic].map(|id| {
                    let new = self
                        .id(old.label(id))
                        .is_none_or(|id| made_anew.get(id.0) == Some(&true));
                    if new {
                        (&*self, d)
                    } else {
                        (old, from)
                    }
                });
                TangentState::read(made, self, d, old.values[id.0], continuous)
            };
            self.set_tangents(slot, state);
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
            state = TangentState::read([(&*self, d); 2], self, d, line, self.continuous());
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
        self.propagate_dirty(dirty, 0);
        self.set_conic_intersections_continuous(continuous);
    }
}
