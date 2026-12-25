//! The order of two tangents when the construction is built again. A replay
//! knows neither the frames of an animation nor the continuity of the live
//! document, which both can decide which tangent is the first.

use super::{
    ConicIntersectionOrder, Construction, Id, SavedOrder, TangentDef, TangentState, Value,
};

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
            state = TangentState::default();
            state.refresh(self, d, self.continuous());
        }
        if let Value::Line { a, b, c } = line {
            state.put_on(d, (a, b, c));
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
