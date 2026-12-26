//! The pairs of tangents in the copy of the construction that a locus samples.
//! The copy stays from one recalculation to the next, and each one goes on
//! from the order of the tangents in which the last one ended.

// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLocusND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLocusSliderND.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::super::{TangentDef, TangentState};
use super::{is_ancestor, Branches, LocusDef};
use crate::algo::path::PathState;
use crate::kernel::tangent_pairs::Names;
use crate::kernel::{Construction, Def, DirtySet, Id, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The locus and the number of the list element it samples, zero without one.
pub(crate) type CopyKey = (usize, usize);

/// Where the copy of the moving object is.
#[derive(Clone, Copy, Debug)]
pub(super) enum Place {
    Number(f64),
    Path(PathState),
}

#[derive(Clone, Debug)]
pub(crate) struct LocusCopy {
    pairs: Vec<CopiedPair>,
    /// Where the last recalculation ended, `None` before its end.
    place: Option<Place>,
    /// Where the last curve began.
    begin: Option<Place>,
}

#[derive(Clone, Debug)]
struct CopiedPair {
    /// The first slot of the live pair.
    slot: usize,
    /// The state in which the last recalculation began to sample.
    start: TangentState,
    /// The state in which it ended.
    end: TangentState,
}

impl Construction {
    /// Begins a recalculation of the copy `key`: gives the pairs of `chain`
    /// the states of the copy. `put` puts the moving object at a place of the
    /// copy or, with `None`, at its live place. `false` when the work ran out.
    pub(super) fn start_copy(
        &mut self,
        key: CopyKey,
        chain: &[usize],
        put: impl Fn(&mut Self, Option<Place>),
    ) -> bool {
        let mut slots: Vec<_> = chain
            .iter()
            .filter_map(|&i| self.tangent_slot(i))
            .map(|slot| self.tangent_outputs[slot].helper)
            .collect();
        if slots.is_empty() {
            return true;
        }
        slots.sort_unstable();
        slots.dedup();
        let old = self.locus_copies.remove(&key).filter(|copy| {
            copy.place.is_some()
                && copy
                    .pairs
                    .iter()
                    .map(|pair| pair.slot)
                    .eq(slots.iter().copied())
        });
        if self.resampling_loci {
            if let Some(copy) = old {
                for pair in &copy.pairs {
                    self.tangent_outputs[pair.slot].state = pair.start;
                }
                self.locus_copies.insert(key, copy);
                return true;
            }
        }
        let begin = old.as_ref().and_then(|copy| copy.begin);
        // The first tangent of the live pair, before the copy moves.
        let first: Vec<_> = slots
            .iter()
            .map(|&slot| {
                let owner = self.tangent_outputs[slot].owner;
                let d = TangentDef::of(self.defs[owner]).expect("tangent output");
                (d, self.values[owner])
            })
            .collect();
        if let Some(copy) = old {
            for pair in &copy.pairs {
                self.tangent_outputs[pair.slot].state = pair.end;
            }
            // What changed outside the copy updates it where it is.
            put(self, copy.place);
            if !self.update_copy(chain, BTreeMap::new()) {
                return false;
            }
        } else {
            for (&slot, &(d, line)) in slots.iter().zip(&first) {
                self.tangent_outputs[slot].state =
                    TangentState::read(self, d, [None; 2], line, self.continuous());
            }
        }
        // `updateConstruction` with the coordinates of the live objects.
        for (&slot, &(d, line)) in slots.iter().zip(&first) {
            self.tangent_outputs[slot].state.near_to(d, line);
        }
        put(self, None);
        if !self.update_copy(chain, slots.iter().copied().zip(first).collect()) {
            return false;
        }
        let pairs = slots.into_iter().map(|slot| {
            let start = self.tangent_outputs[slot].state;
            CopiedPair {
                slot,
                start,
                end: start,
            }
        });
        let copy = LocusCopy {
            pairs: pairs.collect(),
            place: None,
            begin,
        };
        self.locus_copies.insert(key, copy);
        true
    }

    /// Updates the objects of the copy once, the pairs in `read` with the line
    /// of their first tangent.
    fn update_copy(
        &mut self,
        chain: &[usize],
        mut read: BTreeMap<usize, (TangentDef, Value)>,
    ) -> bool {
        let Some(mut branches) = Branches::start(self, chain) else {
            return false;
        };
        for &i in chain {
            if !crate::expr::reserve_work(1) {
                return false;
            }
            if matches!(self.defs[i], Def::Number(_)) {
                continue;
            }
            let slot = self.tangent_slot(i);
            let slot = slot.map(|slot| self.tangent_outputs[slot].helper);
            if let Some((slot, (d, line))) = slot.and_then(|slot| read.remove_entry(&slot)) {
                let mut state = self.tangent_outputs[slot].state;
                state.read_again(self, d, line, self.continuous());
                self.tangent_outputs[slot].state = state;
            }
            branches.step(self, i);
        }
        true
    }

    /// Where the last curve of the copy `key` began, if that is a copy.
    pub(super) fn copy_begin(&self, key: CopyKey) -> Option<Option<Place>> {
        self.locus_copies.get(&key).map(|copy| copy.begin)
    }

    /// Ends the recalculation of the copy `key`, whose curve began at `begin`,
    /// with the moving object at `place`.
    pub(super) fn finish_copy(&mut self, key: CopyKey, begin: Place, place: Place) {
        let copy = self.locus_copies.get_mut(&key);
        let Some(copy) = copy.filter(|copy| copy.place.is_none()) else {
            return;
        };
        for pair in &mut copy.pairs {
            pair.end = self.tangent_outputs[pair.slot].state;
        }
        copy.place = Some(place);
        copy.begin = Some(begin);
    }

    /// Updates `dirty` where the reference recalculates no locus: the loci in
    /// it are sampled from the states in which their copies began the last time.
    pub(crate) fn resample_loci(&mut self, dirty: DirtySet) {
        let resampling = std::mem::replace(&mut self.resampling_loci, true);
        self.propagate_dirty(dirty, 0);
        self.resampling_loci = resampling;
    }

    /// The copies go on as they are in `old`, where the pair in the slot
    /// `slots[slot]` had the slot `slot`.
    pub(crate) fn carry_locus_copies_from(
        &mut self,
        old: &Construction,
        names: &Names,
        slots: &BTreeMap<usize, usize>,
    ) {
        let in_order = self.len() == old.len();
        let mut owners = Vec::new();
        let mut copies = std::mem::take(&mut self.locus_copies);
        for (&(owner, part), copy) in &mut copies {
            let was = self.counterpart(owner, old, names).map(|id| id.0);
            let was = was.or(in_order.then_some(owner));
            let Some(kept) = was.and_then(|was| old.locus_copies.get(&(was, part))) else {
                continue;
            };
            let mut kept = kept.clone();
            for pair in &mut kept.pairs {
                pair.slot = slots.get(&pair.slot).copied().unwrap_or(usize::MAX);
            }
            let slots = |copy: &LocusCopy| copy.pairs.iter().map(|pair| pair.slot).collect();
            let [now, before]: [Vec<_>; 2] = [slots(copy), slots(&kept)];
            if now == before {
                *copy = kept;
                owners.push(owner);
            }
        }
        self.locus_copies = copies;
        if !owners.is_empty() {
            let dirty = self.dirty_loci(owners);
            self.resample_loci(dirty);
        }
    }

    pub(crate) fn dirty_loci(&mut self, owners: impl IntoIterator<Item = usize>) -> DirtySet {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for owner in owners {
            dirty.insert(self.evaluation_rank(Id(owner)));
        }
        dirty
    }

    /// Recalculates the loci through tangents that `of` picks. Any other
    /// locus stays the same.
    pub(crate) fn recalculate_loci<F: Fn(usize) -> bool>(
        &mut self,
        of: impl FnOnce(&Self) -> F,
    ) -> bool {
        if self.locus_copies.is_empty() {
            return false;
        }
        let picked = of(self);
        let mut owners: Vec<_> = self.locus_copies.keys().map(|&(owner, _)| owner).collect();
        owners.retain(|&owner| picked(owner));
        if owners.is_empty() {
            return false;
        }
        let dirty = self.dirty_loci(owners);
        self.propagate_dirty(dirty, 0);
        true
    }

    /// `updateCascade` of every locus through tangents, as after a move of
    /// the view. Whether there is one.
    pub fn recalculate_all_loci(&mut self) -> bool {
        self.recalculate_loci(|_| |_| true)
    }

    /// The point that the locus `owner` samples.
    pub(crate) fn sampled_point(&self, owner: usize) -> Option<Id> {
        match self.defs[owner] {
            Def::Locus(LocusDef::Slider { point, .. } | LocusDef::Path { point, .. }) => {
                Some(point)
            }
            _ => None,
        }
    }

    /// Whether reading the document from a file can change a locus or the
    /// point that a new one moved.
    pub fn has_locus_copies(&self) -> bool {
        !self.locus_copies.is_empty() || !self.moved_locus_drivers().is_empty()
    }

    /// The loci that sample `id`. A locus has no edge from its point.
    pub(crate) fn loci_sampling(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let loci = self.loci.iter().map(|&(owner, _)| owner);
        loci.filter(move |&owner| self.sampled_point(owner) == Some(id))
            .map(Id)
    }

    /// What reads one of `ids`, directly or not, or samples a point that does.
    pub fn everything_below(&self, ids: impl IntoIterator<Item = Id>) -> BTreeSet<Id> {
        let mut pending: Vec<_> = ids.into_iter().collect();
        let mut found = BTreeSet::new();
        while let Some(id) = pending.pop() {
            let below = self.children(id).chain(self.loci_sampling(id));
            pending.extend(below.filter(|&child| found.insert(child)));
        }
        found
    }

    /// Whether a new definition of `id` reads such a document again, as a
    /// locus samples the object.
    pub(crate) fn is_copied_point(&self, id: Id) -> bool {
        self.has_locus_copies() && self.loci_sampling(id).next().is_some()
    }

    /// `updateCascade` of the locus `id`, or of those that sample `id`.
    pub fn recalculate_loci_over(&mut self, id: Id) {
        self.recalculate_loci(|c| {
            let over = |&owner: &usize| {
                let point = c.sampled_point(owner);
                owner == id.0 || point.is_some_and(|q| q == id || is_ancestor(c, id, q))
            };
            let owners = c.locus_copies.keys().map(|&(owner, _)| owner);
            let owners: Vec<_> = owners.filter(over).collect();
            move |owner| owners.contains(&owner)
        });
    }

    /// A new locus took the place of `id`, which nothing read.
    pub fn restart_locus_copy(&mut self, id: Id) {
        if self.locus_copies.keys().any(|&(owner, _)| owner == id.0) {
            self.forget_locus_copy(id);
            let dirty = self.dirty_loci([id.0]);
            self.propagate_dirty(dirty, 0);
        }
    }

    /// The reference reads the document from a file, which makes the copies
    /// anew and recalculates each locus three times. A point that a new locus
    /// moved is at its parameter again.
    pub fn restart_locus_copies(&mut self) {
        let copies = std::mem::take(&mut self.locus_copies);
        let mut changed: Vec<_> = copies.into_keys().map(|(owner, _)| owner).collect();
        changed.extend(self.locus_driver_updates());
        if !changed.is_empty() {
            let dirty = self.dirty_loci(changed);
            self.propagate_dirty(dirty, 0);
            for _ in 0..3 {
                self.recalculate_all_loci();
            }
        }
    }

    /// A new locus takes the place of `id`.
    pub(crate) fn forget_locus_copy(&mut self, id: Id) {
        self.locus_copies.retain(|&(owner, _), _| owner != id.0);
    }
}
