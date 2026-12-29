//! The construction protocol: the order of the construction elements, the
//! range each may be moved in and the current step. The order is only how
//! the construction is shown and stepped through; nothing is recomputed in
//! another order because of it.

use super::{Construction, Def, Id, Kind, ProtocolEntry, TangentDef};
use crate::algo::lines::LineDef;
use std::collections::BTreeSet;

impl Construction {
    /// The objects that open the construction elements (`ceList`), in
    /// protocol order. Further outputs of a command share its element.
    pub fn protocol_elements(&self) -> impl ExactSizeIterator<Item = Id> + '_ {
        self.elements.iter().map(|&id| Id(id as usize))
    }

    /// The position of the element `id` belongs to; `None` for a helper
    /// that is in no element.
    pub fn protocol_index(&self, id: Id) -> Option<usize> {
        usize::try_from(self.element_of(id)).ok()
    }

    /// Whether `id` exists at the current step (`isAvailableAtConstructionStep`).
    pub fn available_at_step(&self, id: Id) -> bool {
        self.protocol_index(id)
            .is_none_or(|index| index < self.step)
    }

    /// Whether the current step is the last one.
    pub fn at_last_step(&self) -> bool {
        self.step == self.elements.len()
    }

    /// `Construction.setStep`: a step outside the construction is ignored.
    /// Returns whether the step changed.
    pub fn go_to_step(&mut self, step: i32) -> bool {
        let Ok(count) = usize::try_from(i64::from(step) + 1) else {
            return false;
        };
        if count > self.elements.len() || count == self.step {
            return false;
        }
        self.step = count;
        self.update_protocol();
        true
    }

    /// The smallest and the largest position the element at `index` may
    /// have (`getMinConstructionIndex`, `getMaxConstructionIndex`): after
    /// everything it reads and before everything that reads it. The range
    /// is empty when the element is fixed by a side or helper of its own.
    pub fn protocol_range(&self, index: usize) -> Option<(usize, usize)> {
        let owner = Id(*self.elements.get(index)? as usize);
        let min = if self.reads_nothing(owner) {
            0
        } else {
            self.after_reads(owner)
        };
        let last = self.elements.len() - 1;
        let mut max = last;
        for member in self.element_members(owner) {
            // The reference makes the sides of a polygon with algorithms of
            // their own that share the polygon's position.
            if self.kind(owner) == Kind::Polygon && member != owner {
                max = max.min(index.saturating_sub(1));
            }
            for child in self.children(member) {
                if !self.defs[child.0].is_free() {
                    max = max.min(self.last_before(member, index, child));
                }
            }
        }
        Some((min, max))
    }

    /// The last position of `member`, whose element is at `index`, that its
    /// reader `child` allows.
    fn last_before(&self, member: Id, index: usize, child: Id) -> usize {
        if self.element_of(child) == index as i32 {
            return usize::MAX;
        }
        // `AlgoTangentFunctionPoint` reads a line itself, where the kernel has
        // a function of it between them.
        if self.kind(member) == Kind::Line && self.is_tangent_function(child) {
            return self
                .children(child)
                .map(|tangent| self.last_before(child, index, tangent))
                .min()
                .unwrap_or(usize::MAX);
        }
        let at = self.position_of_reader(child);
        let last = usize::try_from(at - 1).unwrap_or(0);
        // AlgoTangentPoint and AlgoTangentLine register an unlisted
        // intersection of the conic with an anonymous line. Its
        // construction index is the conic's own index, so the conic's row
        // cannot move to a later position.
        if TangentDef::of(self.defs[child.0]).is_some_and(|tangent| tangent.conic == member) {
            return last.min(index);
        }
        last
    }

    /// Whether `id` is a function in no element that only tangents read.
    fn is_tangent_function(&self, id: Id) -> bool {
        let is_tangent = |reader: Id| {
            matches!(self.defs[reader.0],
                Def::Lines(
                    LineDef::TangentFunctionPoint { function, .. }
                    | LineDef::TangentFunctionNumber { function, .. },
                ) if function == id)
        };
        self.element_of(id) == -1
            && self.kind(id) == Kind::Function
            && self.children(id).all(is_tangent)
    }

    /// The outputs of the element `owner` opens, `owner` first. An output
    /// may have been added long after its owner.
    fn element_members(&self, owner: Id) -> impl Iterator<Item = Id> + '_ {
        let outputs = (owner.0 + 1..self.defs.len()).map(Id).filter(move |id| {
            matches!(self.element_of[id.0], ProtocolEntry::Output(of) if of as usize == owner.0)
        });
        std::iter::once(owner).chain(outputs)
    }

    /// No algorithm made `id`: a free object, or one given by a constant
    /// expression.
    fn reads_nothing(&self, id: Id) -> bool {
        !matches!(self.defs[id.0], super::Def::Measure(_)) && self.predecessors(id).is_empty()
    }

    /// What must come before `id`. A slider only listens to its ends
    /// (`GeoNumeric.minMaxListeners`), which bind no place. An axis has no
    /// definition.
    fn predecessors(&self, id: Id) -> Vec<Id> {
        match self.defs.get(id.0) {
            Some(def) if !def.is_free() => self.reads(id),
            _ => Vec::new(),
        }
    }

    /// One more than the largest position of what `id` reads, at least 1.
    fn after_reads(&self, id: Id) -> usize {
        let own = self.element_of(id);
        self.largest_read_index(id, own).max(0) as usize + 1
    }

    /// A reader outside the protocol is as late as the latest object it
    /// reads (`AlgoElement.getConstructionIndex`).
    fn position_of_reader(&self, id: Id) -> i32 {
        match self.element_of(id) {
            -1 => self.largest_read_index(id, -1),
            index => index,
        }
    }

    /// Whether every element comes after all it reads, so that a file with
    /// the elements in this order can be read.
    pub fn protocol_can_be_read_in_order(&self) -> bool {
        self.protocol_elements()
            .enumerate()
            .all(|(index, id)| self.largest_read_index(id, index as i32) < index as i32)
    }

    /// The largest position among what `id` reads, looking through helpers
    /// and leaving out the element `own` itself.
    fn largest_read_index(&self, id: Id, own: i32) -> i32 {
        self.largest_index(self.predecessors(id), own)
    }

    fn largest_index(&self, mut pending: Vec<Id>, own: i32) -> i32 {
        let mut largest = -1;
        let mut seen = std::collections::HashSet::new();
        while let Some(read) = pending.pop() {
            if !seen.insert(read) {
                continue;
            }
            match self.element_of(read) {
                -1 => pending.extend(self.reads(read)),
                index if index == own => {}
                index => largest = largest.max(index),
            }
        }
        largest
    }

    /// `Construction.moveInConstructionList` within the allowed range.
    /// Returns whether the element moved.
    pub fn move_protocol_element(&mut self, from: usize, to: usize) -> bool {
        match self.protocol_range(from) {
            Some((min, max)) if from != to && min <= to && to <= max => {
                self.place_protocol_element(from, to)
            }
            _ => false,
        }
    }

    /// The reordering that goes with a new definition of `id`
    /// (`Construction.replace`): an object nothing reads is added anew at the
    /// current step, another one moves behind what it reads now, or what it
    /// reads moves before it. Returns whether an element moved.
    pub fn replace_protocol_element(&mut self, id: Id) -> bool {
        let Some(from) = self.protocol_index(id) else {
            return false;
        };
        if self.algorithm_dependents(id).next().is_none() {
            return from < self.step && self.place_protocol_element(from, self.step - 1);
        }
        self.place_behind_inputs(id, self.predecessors(id), &BTreeSet::new())
    }

    /// `Construction.updateConstructionOrder`: puts the element of `id`,
    /// which has readers, as far behind as they allow when its new
    /// definition reads `inputs`, and those of them that still follow before
    /// it. A definition that reads nothing counts as the newest element. The
    /// objects of `gone` go with the old definition: they hold no place.
    pub fn place_behind_inputs(&mut self, id: Id, inputs: Vec<Id>, gone: &BTreeSet<Id>) -> bool {
        let Some(from) = self.protocol_index(id) else {
            return false;
        };
        let latest = self.largest_index(inputs.clone(), from as i32);
        let latest = usize::try_from(latest).unwrap_or(self.elements.len());
        if from > latest {
            return false;
        }
        // The sides of a polygon stand in its element and hold it there, also
        // when they go with the old definition.
        let mut max = match self.kind(id) {
            Kind::Polygon => from,
            _ => self.elements.len() - 1,
        };
        for child in self.children(id) {
            if !self.defs[child.0].is_free() && !gone.contains(&child) {
                max = max.min(self.last_before(id, from, child));
            }
        }
        let mut moved = self.place_protocol_element(from, max.max(from).min(latest));
        let mut seen = BTreeSet::new();
        let mut pending = inputs;
        while let Some(read) = pending.pop() {
            if seen.insert(read) {
                pending.extend(self.predecessors(read));
            }
        }
        // The reference makes everything anew in this order before.
        let mut seen: Vec<Id> = seen.into_iter().collect();
        seen.sort_by_key(|&read| self.protocol_index(read));
        for read in seen {
            let (Some(own), Some(at)) = (self.protocol_index(id), self.protocol_index(read)) else {
                continue;
            };
            if at > own {
                let min = self.protocol_range(at).map_or(0, |(min, _)| min);
                moved |= self.place_protocol_element(at, min.max(own));
            }
        }
        moved
    }

    /// Moves an element without looking at its range. The step goes along
    /// as in `moveInConstructionList`.
    pub fn place_protocol_element(&mut self, from: usize, to: usize) -> bool {
        if from == to || from.max(to) >= self.elements.len() {
            return false;
        }
        let id = self.elements.remove(from);
        self.elements.insert(to, id);
        self.reindex_elements_from(from.min(to));
        let step = self.step as i64 - 1;
        if (from as i64) <= step && step < to as i64 {
            self.step -= 1;
        } else if (to as i64) <= step && step < from as i64 {
            self.step += 1;
        }
        self.update_protocol();
        true
    }

    /// Puts the elements opened by `order` into that order. An element it
    /// does not name stays after the one that comes before it. The number
    /// of elements through the current step stays.
    pub fn arrange_protocol(&mut self, order: &[Id]) {
        let mut named = Vec::with_capacity(order.len());
        let mut in_order = vec![false; self.defs.len()];
        for &id in order {
            if matches!(self.element_of.get(id.0), Some(ProtocolEntry::Element(_)))
                && !std::mem::replace(&mut in_order[id.0], true)
            {
                named.push(id.0 as u32);
            }
        }
        // The elements not named, by the named element they follow.
        let mut first = Vec::new();
        let mut after = std::collections::HashMap::<u32, Vec<u32>>::new();
        let mut anchor = None;
        for &id in &self.elements {
            if in_order[id as usize] {
                anchor = Some(id);
            } else {
                anchor
                    .map_or(&mut first, |anchor| after.entry(anchor).or_default())
                    .push(id);
            }
        }
        let mut arranged = first;
        for id in named {
            arranged.push(id);
            arranged.extend(after.remove(&id).into_iter().flatten());
        }
        debug_assert_eq!(arranged.len(), self.elements.len());
        if arranged != self.elements {
            self.elements = arranged;
            self.reindex_elements_from(0);
            self.update_protocol();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::script::load;

    fn labels(c: &crate::Construction) -> Vec<&str> {
        c.protocol_elements().map(|id| c.label(id)).collect()
    }

    #[test]
    fn elements_move_within_their_range_only() {
        let mut c =
            load("A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nf = Line(A, B)\ng = Line(B, C)\n").unwrap();
        assert_eq!(c.protocol_range(2), Some((0, 3)));
        assert!(c.move_protocol_element(2, 0));
        assert_eq!(labels(&c), ["C", "A", "B", "f", "g"]);
        assert!(!c.move_protocol_element(4, 0));
        assert!(c.move_protocol_element(3, 4));
        assert_eq!(labels(&c), ["C", "A", "B", "g", "f"]);
        assert_eq!(c.protocol_range(9), None);
        assert!(!c.move_protocol_element(9, 0) && !c.place_protocol_element(0, 5));
    }

    #[test]
    fn the_step_follows_the_moved_element_and_rejects_bad_targets() {
        let mut c = load("A = (0, 0)\nB = (4, 0)\nC = (1, 3)\n").unwrap();
        assert!(c.at_last_step() && !c.go_to_step(2));
        assert!(!c.go_to_step(3) && !c.go_to_step(-2) && !c.go_to_step(i32::MAX));
        assert!(!c.go_to_step(i32::MIN));
        assert!(c.go_to_step(0));
        let [a, c_] = ["A", "C"].map(|l| c.id(l).unwrap());
        assert!(c.available_at_step(a) && !c.available_at_step(c_));
        assert!(c.move_protocol_element(2, 0));
        assert_eq!(c.step(), 1);
        assert!(c.available_at_step(a) && c.available_at_step(c_));
        assert!(c.go_to_step(-1));
        assert!(!c.available_at_step(a));
    }

    #[test]
    fn arranging_keeps_unnamed_elements_behind_their_neighbours() {
        let mut c = load("A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nD = (2, 2)\n").unwrap();
        let [a, d] = ["A", "D"].map(|l| c.id(l).unwrap());
        c.arrange_protocol(&[d, a, d]);
        assert_eq!(labels(&c), ["D", "A", "B", "C"]);
        c.arrange_protocol(&[]);
        assert_eq!(labels(&c), ["D", "A", "B", "C"]);
    }
}
