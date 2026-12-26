//! A new locus puts its moving point on the path again: the constructors of
//! `AlgoLocusND` and `AlgoLocusList` end with `path.pointChanged(P)`. A point at
//! a parameter stays where that puts it until it is computed again. A point on
//! a list has its own rules.

use std::collections::BTreeSet;

use super::locus::{path_of, LocusDef};
use super::{Construction, Def, Id, Kind};
use crate::algo::path::{PathDef, PathState};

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
    /// loci found it or left it, or where one that is deleted now did.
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
        let placements = self.list_paths.placements.iter();
        let mut places: Vec<_> = placements
            .filter(|placement| placement.1 == driver)
            .map(|placement| placement.2)
            .collect();
        if places.is_empty() {
            places.push(self.project_locus_driver(path, now));
        }
        // The last one, where the point stays.
        places.push(now);
        let mut found = false;
        for place in places {
            self.values[driver.0] = self.store_point_coordinates(driver.0, PathDef::value(&place));
            found |= fits(self);
        }
        found
    }

    /// `updateCascade` of `id` computes everything below it again. That can
    /// change it only when a point was moved.
    pub(super) fn update_locus_drivers(&mut self, id: Id) {
        if !self.moved_locus_drivers().is_empty() {
            let below = self.tangents_below(id).1;
            let dirty = self.dirty_loci((0..below.len()).filter(|&id| below[id]));
            self.resample_loci(dirty);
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

    /// A point that a new locus had moved in `old` stays there. Any other one
    /// is at its parameter.
    pub(super) fn carry_locus_drivers_from(&mut self, old: &Construction) {
        let renamed = self.len() == old.len();
        let before = |c: &Self, id: Id| old.id(c.label(id)).or(renamed.then_some(id));
        let (placed, placed_before) = (self.placed_locus_drivers(), old.placed_locus_drivers());
        if placed.is_empty() && placed_before.is_empty() {
            return;
        }
        let mut again = Vec::new();
        for slot in 0..self.paths.len() {
            let (owner, now) = self.paths[slot];
            let driver = Id(owner);
            let was = before(self, driver).filter(|was| placed_before.contains(was));
            if was.is_none() && !placed.contains(&driver) {
                continue;
            }
            let Some(place) = self.place_at_parameter(driver) else {
                continue;
            };
            // The curves of the loci that sample a point below this one.
            let below = self.tangents_below(driver).1;
            let changed = self.loci.iter().filter(|&&(id, ref now)| {
                self.sampled_point(id).is_some_and(|point| below[point.0])
                    && before(self, Id(id))
                        .and_then(|was| old.locus(was))
                        .is_none_or(|was| was.points != now.points)
            });
            again.extend(changed.map(|&(id, _)| id));
            let moved = was.and_then(|was| {
                let (place_before, state) = (old.place_at_parameter(was)?, old.path_state(was)?);
                let mut placements = old.list_paths.placements.iter().rev();
                let &(locus, ..) = placements.find(|placement| placement.1 == was)?;
                (!place_before.same(&state)).then_some((locus, state))
            });
            let Some((locus, state)) = moved else {
                if !place.same(&now) {
                    again.push(owner);
                }
                continue;
            };
            let carried = !state.same(&now);
            if carried {
                self.paths[slot].1 = state;
                self.values[owner] = self.store_point_coordinates(owner, PathDef::value(&state));
            }
            // What was made after the locus, or updated since, has read the
            // point there.
            let older = |id: Id| {
                let named = !self.label(id).starts_with('\0');
                before(self, id).filter(|&was| named && was <= locus)
            };
            let last = self.ids().filter(|&id| older(id).is_some()).last();
            let last = last.unwrap_or(driver);
            let has_read = |id: Id| match older(id) {
                Some(was) => !self.is_the_same(id, old, was),
                None => carried && id > last,
            };
            let reads = self.children(driver);
            let reads = reads.filter(|&id| self.or_a_named_reader(id, &has_read));
            again.extend(reads.map(|id| id.0));
            if carried {
                self.list_paths.placements.push((last, driver, now));
            }
        }
        let dirty = self.dirty_loci(again);
        self.resample_loci(dirty);
    }

    /// Whether `test` holds for `id` or, when that is a hidden argument, for an
    /// object it is written in.
    fn or_a_named_reader(&self, id: Id, test: &dyn Fn(Id) -> bool) -> bool {
        let mut readers = self.children(id);
        let hidden = self.label(id).starts_with('\0');
        test(id) || hidden && readers.any(|id| self.or_a_named_reader(id, test))
    }

    /// Whether `id` is what `was` is in `old`. The value of a conic, a text or
    /// an implicit curve does not tell.
    fn is_the_same(&self, id: Id, old: &Construction, was: Id) -> bool {
        let matrix = |c: &Self, id| c.conic(id).map(|conic| conic.matrix.map(f64::to_bits));
        old.values[was.0].identical(&self.values[id.0])
            && matrix(old, was) == matrix(self, id)
            && old.text(was) == self.text(id)
            && old.implicit_coefficients(was) == self.implicit_coefficients(id)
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
