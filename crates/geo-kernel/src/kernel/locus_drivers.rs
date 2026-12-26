//! A new locus puts its moving point on the path again: the constructors of
//! `AlgoLocusND` and `AlgoLocusList` end with `path.pointChanged(P)`. A point at
//! a parameter stays where that puts it until it is computed again. A point on
//! a list has its own rules.

use std::collections::BTreeSet;

use super::locus::{path_of, LocusDef};
use super::tangent_pairs::Names;
use super::{Construction, Def, DirtySet, Id, Kind};
use crate::algo::path::{PathDef, PathState};

/// How many deleted loci can have moved a saved point.
const MAX_DELETED_LOCI: usize = 100;

impl Construction {
    /// Where the parameter of the point `id` puts it.
    fn place_at_parameter(&self, id: Id) -> Option<PathState> {
        match self.def(id) {
            Def::Path(d @ PathDef::OnParam { path, .. }) if self.kind(path) != Kind::List => {
                Some(d.update(self, &self.path_state(id)?))
            }
            _ => None,
        }
    }

    /// The points that a new locus put on their path again.
    pub fn placed_locus_drivers(&self) -> BTreeSet<Id> {
        let placements = self.list_paths.placements.iter();
        placements.map(|&(_, driver, _)| driver).collect()
    }

    /// Those that this moved away from their parameter.
    pub fn moved_locus_drivers(&self) -> Vec<Id> {
        let mut drivers: Vec<_> = self.placed_locus_drivers().into_iter().collect();
        drivers.retain(|&id| {
            let place = self.place_at_parameter(id).zip(self.path_state(id));
            place.is_some_and(|(place, now)| !place.same(&now))
        });
        drivers
    }

    /// Whether `fits` accepts the point `driver` at a place where one of its
    /// loci found it or left it, or where more of them, deleted now, did.
    pub fn fits_a_locus_driver_place(
        &mut self,
        driver: Id,
        fits: impl Fn(&Construction) -> bool,
    ) -> bool {
        let (Some(_), Some(now), Some(path)) = (
            self.place_at_parameter(driver),
            self.path_state(driver),
            path_of(self, driver),
        ) else {
            return false;
        };
        let fits_at = |c: &mut Self, place: PathState| {
            c.values[driver.0] = c.store_point_coordinates(driver.0, PathDef::value(&place));
            fits(c)
        };
        let placements = self.list_paths.placements.clone().into_iter();
        let mut before = placements.filter(|placement| placement.1 == driver);
        let mut found = before.any(|placement| fits_at(self, placement.2));
        let mut place = now;
        for _ in 0..=MAX_DELETED_LOCI {
            found = found || fits_at(self, place);
            let next = self.project_locus_driver(path, place);
            if found || next.same(&place) {
                break;
            }
            place = next;
        }
        self.values[driver.0] = self.store_point_coordinates(driver.0, PathDef::value(&now));
        found
    }

    /// `updateCascade` of `id` computes everything below it again, also where a
    /// value on the way stays the same. That can change something only when a
    /// point was moved, so `dirty` gets it only then.
    pub(super) fn enqueue_below_moved_drivers(&self, id: Id, dirty: &mut DirtySet) -> bool {
        let moved = !self.moved_locus_drivers().is_empty();
        if moved {
            let below = self.tangents_below(id).1;
            for id in (0..below.len()).filter(|&id| below[id]) {
                dirty.insert(self.evaluation_rank(Id(id)));
            }
        }
        moved
    }

    /// `updateCascade` of `id`, which keeps its value.
    pub fn update_locus_drivers(&mut self, id: Id) {
        let mut dirty = self.dirty_loci([]);
        if self.enqueue_below_moved_drivers(id, &mut dirty) {
            self.resample_loci(dirty);
        } else {
            self.dirty = dirty;
        }
    }

    /// What `Construction.updateConstruction` computes again when a point was
    /// moved: the point and every locus that samples one, as a locus does not
    /// follow everything that its point reads.
    pub(crate) fn locus_driver_updates(&self) -> Vec<usize> {
        let mut again: Vec<_> = self.moved_locus_drivers().iter().map(|id| id.0).collect();
        if !again.is_empty() {
            let loci = self.loci.iter().map(|&(owner, _)| owner);
            again.extend(loci.filter(|&owner| self.sampled_point(owner).is_some()));
        }
        again
    }

    /// `Construction.updateConstruction` computes these points again.
    pub fn restore_locus_drivers(&mut self) {
        let again = self.locus_driver_updates();
        if !again.is_empty() {
            let dirty = self.dirty_loci(again);
            self.resample_loci(dirty);
        }
    }

    /// The points that the loci from the slot `len` on moved are where they were.
    pub fn take_back_locus_drivers(&mut self, len: usize) {
        while let Some(&(owner, driver, state)) = self.list_paths.placements.last() {
            if owner.0 < len {
                break;
            }
            self.list_paths.placements.pop();
            if let Some(slot) = self.path_slot(driver.0) {
                self.paths[slot].1 = state;
                self.values[driver.0] =
                    self.store_point_coordinates(driver.0, PathDef::value(&state));
            }
        }
    }

    /// The points that a new locus moved, and what reads them, go on as they
    /// are in `old`.
    pub(super) fn carry_locus_drivers_from(&mut self, old: &Construction, names: &Names) {
        let (placed, placed_before) = (self.placed_locus_drivers(), old.placed_locus_drivers());
        if placed.is_empty() && placed_before.is_empty() {
            return;
        }
        for slot in 0..self.paths.len() {
            let owner = self.paths[slot].0;
            let driver = Id(owner);
            let Some(before) = self.counterpart(owner, old, names) else {
                continue;
            };
            if !placed.contains(&driver) && !placed_before.contains(&before) {
                continue;
            }
            let (Some(place), Some(place_before), Some(state)) = (
                self.place_at_parameter(driver),
                old.place_at_parameter(before),
                old.path_state(before),
            ) else {
                continue;
            };
            // On another path the point stays where the replay put it.
            if place.coords() != place_before.coords() {
                continue;
            }
            let below = self.tangents_below(driver).1;
            let samples = |id| self.sampled_point(id).is_some_and(|point| below[point.0]);
            let loci = self.loci.iter().map(|&(id, _)| id);
            let mut again: Vec<_> = loci.filter(|&id| samples(id)).collect();
            again.extend(self.children(driver).map(|id| id.0));
            let placements = old.list_paths.placements.iter();
            let placements = placements.filter(|placement| placement.1 == before);
            let mut places: Vec<_> = placements.map(|placement| placement.2).collect();
            let kept = places.iter().map(|&place| (driver, driver, place));
            let placements = &mut self.list_paths.placements;
            placements.retain(|placement| placement.1 != driver);
            placements.extend(kept);
            // What is not as in `old` has read the point at another of the
            // places where it was. The last one is where it stays.
            places.push(state);
            for place in places {
                let differs = |id: Id| {
                    let was = self.counterpart(id.0, old, names);
                    was.is_none_or(|was| !self.is_the_same(id, old, was))
                };
                again.retain(|&id| self.or_a_named_reader(Id(id), &differs));
                self.paths[slot].1 = place;
                self.values[owner] = self.store_point_coordinates(owner, PathDef::value(&place));
                let dirty = self.dirty_loci(again.iter().copied());
                self.resample_loci(dirty);
            }
        }
    }

    /// Whether `test` holds for `id` or, when that is a hidden argument, for an
    /// object it is written in. No object reads the condition to show one.
    fn or_a_named_reader(&self, id: Id, test: &dyn Fn(Id) -> bool) -> bool {
        let mut readers = self.children(id).peekable();
        if !self.label(id).starts_with('\0') || readers.peek().is_none() {
            return test(id);
        }
        readers.any(|id| self.or_a_named_reader(id, test))
    }

    /// Whether `id` is what `was` is in `old`. The value alone does not tell
    /// for an object that keeps its data elsewhere.
    fn is_the_same(&self, id: Id, old: &Construction, was: Id) -> bool {
        let matrix = |c: &Self, id| c.conic(id).map(|conic| conic.matrix.map(f64::to_bits));
        let points = |c: &Self, id| c.locus(id).map(|locus| locus.points.clone());
        let same_list = match (old.elements(was), self.elements(id)) {
            (Some(before), Some(now)) => before.is_the_same(&now),
            (before, now) => before.is_none() && now.is_none(),
        };
        same_list
            && old.values[was.0].identical(&self.values[id.0])
            && matrix(old, was) == matrix(self, id)
            && old.text(was) == self.text(id)
            && old.implicit_coefficients(was) == self.implicit_coefficients(id)
            && points(old, was) == points(self, id)
    }

    /// A new locus took the place of `id`, which nothing read: it moves its
    /// point once more. With `same` its definition is the old one.
    pub fn make_locus_again(&mut self, id: Id, same: bool) {
        if let Def::Locus(LocusDef::Path { mover, .. }) = self.def(id) {
            if let Some(path) = path_of(self, mover) {
                if self.kind(path) != Kind::List {
                    self.reproject_locus_driver(path, mover, id);
                }
            }
        }
        if !same {
            self.restart_locus_copy(id);
        }
    }
}
