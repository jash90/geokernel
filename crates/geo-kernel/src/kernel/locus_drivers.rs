//! A new locus puts its moving point on the path again: the constructors of
//! `AlgoLocusND` and `AlgoLocusList` end with `path.pointChanged(P)`. A point at
//! a parameter stays where that puts it until it is computed again.

use std::collections::{BTreeMap, BTreeSet};

use super::locus::{path_of, LocusDef};
use super::tangent_pairs::Names;
use super::{Construction, Def, DirtySet, Id, Kind, Propagation, Value};
use crate::algo::path::{PathDef, PathState};

/// How many deleted loci can have moved a saved point.
const MAX_DELETED_LOCI: usize = 100;

/// The coordinates written to XML before an undo or a file read.
/// A free point is placed on its circle while its centre is still at
/// the projection of the saved coordinates, before the final update.
#[derive(Clone, Debug, PartialEq)]
pub struct LocusReader {
    label: String,
    point: [f64; 2],
    center: [f64; 2],
}

impl Construction {
    /// Where the parameter of the point `id` puts it.
    fn place_at_parameter(&self, id: Id) -> Option<PathState> {
        match self.def(id) {
            Def::Path(d @ PathDef::OnParam { .. }) => Some(d.update(self, &self.path_state(id)?)),
            _ => None,
        }
    }

    /// The circle of a free point whose centre is set by a parameter on
    /// a locus. Reading the centre's coordinates projects it back onto the
    /// locus before the file's final update applies the parameter again.
    fn circle_on_locus(&self, id: Id) -> Option<(Id, Id)> {
        let circle = match self.def(id) {
            Def::Path(PathDef::On { path }) => path,
            Def::Path(PathDef::InRegion { region }) => region,
            _ => return None,
        };
        let center = match self.def(circle) {
            Def::CircleRadius { center, .. }
            | Def::Conic(super::ConicDef::LiteralRadius { center, .. }) => center,
            _ => return None,
        };
        let Def::Path(PathDef::OnParam { path, .. }) = self.def(center) else {
            return None;
        };
        (self.kind(path) == Kind::Locus).then_some((center, path))
    }

    /// The coordinates that XML saves independently of the journal lines
    /// that first put these points on their paths or in their regions.
    pub fn locus_reader_positions(
        &self,
        saved: impl Fn(&str) -> Option<[f64; 2]>,
    ) -> Vec<LocusReader> {
        if self.loci.is_empty() {
            return Vec::new();
        }
        let position = |id| saved(self.label(id)).or_else(|| self.point(id).map(|(x, y)| [x, y]));
        self.paths
            .iter()
            .filter_map(|&(i, _)| {
                let id = Id(i);
                let (center, _) = self.circle_on_locus(id)?;
                Some(LocusReader {
                    label: self.label(id).to_owned(),
                    point: position(id)?,
                    center: position(center)?,
                })
            })
            .collect()
    }

    /// The free points of the saved circles that still have their paths.
    fn free_on_circles(&self, saved: &[LocusReader]) -> BTreeMap<Id, [f64; 2]> {
        saved
            .iter()
            .filter_map(|reader| {
                let id = self.id(&reader.label)?;
                self.circle_on_locus(id)?;
                Some((id, reader.point))
            })
            .collect()
    }

    /// Read the points at their saved coordinates on the temporary circles,
    /// then update the centres from their parameters. In particular a point
    /// in a disc follows a change in radius as well as a change in centre.
    pub fn read_locus_reader_positions(&mut self, saved: &[LocusReader]) {
        if saved.is_empty() {
            return;
        }
        let mut points = self.free_on_circles(saved);
        let mut centers = BTreeSet::new();
        for reader in saved {
            if let Some((center, _)) = self
                .id(&reader.label)
                .and_then(|id| self.circle_on_locus(id))
            {
                points.insert(center, reader.center);
                centers.insert(center);
            }
        }
        self.apply_locus_places(&BTreeMap::new(), &points);
        if !centers.is_empty() {
            // Compute each centre after its locus. The path of a later
            // centre can itself have changed when the first point moved.
            let dirty = self.locus_place_updates(centers);
            self.resample_loci(dirty);
        }
    }

    /// A locus can sample a point without a direct dependency edge.
    /// Both passes of a file read must update those samples as well.
    fn locus_place_updates(&mut self, changed: impl IntoIterator<Item = Id>) -> DirtySet {
        let changed: Vec<_> = changed.into_iter().collect();
        let below = self.everything_below(changed.iter().copied());
        let mut dirty = self.dirty_loci(changed.into_iter().map(|id| id.0));
        for id in below {
            if self.sampled_point(id.0).is_some() {
                dirty.insert(self.evaluation_rank(id));
            }
        }
        dirty
    }

    /// Apply all the places in dependency order. A later moving point
    /// can depend on an earlier one, and so can a circle's radius.
    fn apply_locus_places(
        &mut self,
        places: &BTreeMap<Id, PathState>,
        points: &BTreeMap<Id, [f64; 2]>,
    ) {
        if places.is_empty() && points.is_empty() {
            return;
        }
        let dirty = self.locus_place_updates(places.keys().chain(points.keys()).copied());
        let prepare = &mut |c: &mut Self, i, dirty: &mut DirtySet| {
            let id = Id(i);
            let state = places.get(&id).copied().or_else(|| {
                let &[x, y] = points.get(&id)?;
                let Def::Path(d) = c.def(id) else { return None };
                let mut place = c.path_state(id)?;
                if let PathDef::OnParam { path, .. } = d {
                    place.set_coords_2d(x, y, 1.0);
                    Some(c.project_locus_driver(path, place))
                } else {
                    d.moved(c, &place, x, y).filter(PathState::is_valid)
                }
            });
            let Some(state) = state else { return false };
            let slot = c.path_slot(i).expect("point on a path or in a region");
            c.put_path_state(id, slot, state);
            c.enqueue_updated_children(id, dirty, false, None);
            true
        };
        let resampling = std::mem::replace(&mut self.resampling_loci, true);
        self.propagate_dirty_with(dirty, 0, Propagation::Prepared(prepare));
        self.resampling_loci = resampling;
    }

    /// The point itself and a segment's endpoints are shared objects in
    /// GeoGebra. A number calculated from them, even inside the same list,
    /// keeps its old value until the next update.
    pub(super) fn refresh_driver_members(&mut self, driver: Id) {
        let mut changed = BTreeMap::from([(driver, self.stored_value(driver))]);
        let mut lists = BTreeSet::new();
        for child in self.children(driver) {
            if self.kind(child) == Kind::List {
                lists.insert(child);
            } else if let Some((a, b)) = self.segment_endpoints(child) {
                let value = crate::algo::basic::segment(self, a, b).unwrap_or(Value::Undefined);
                changed.insert(child, value);
                lists.extend(
                    self.children(child)
                        .filter(|&id| self.kind(id) == Kind::List),
                );
            }
        }
        for (&id, &value) in &changed {
            if id != driver {
                self.values[id.0] = value;
            }
        }
        for list in lists {
            crate::expr::refresh_list_members(self, list, &changed);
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
            place.is_some_and(|(place, now)| !place.same(&now)) && self.is_near_parameter(id)
        });
        drivers
    }

    /// Whether no more than new loci moved the point `driver` from where its
    /// parameter puts it. A view that traces an implicit curve anew does: the
    /// parameter means another place there.
    pub(super) fn is_near_parameter(&self, driver: Id) -> bool {
        let Some(place) = self.place_at_parameter(driver) else {
            return true;
        };
        let placements = self.list_paths.placements.iter();
        let before = placements.filter(|placement| placement.1 == driver);
        let mut states = before.map(|placement| placement.2);
        let there = |state: PathState| state.coords() == place.coords();
        self.path_state(driver).is_some_and(there) || states.any(there)
    }

    /// The place of the moving point accepted by `fits`, including a place
    /// that a locus deleted before saving the file could have left it at.
    fn saved_locus_driver_place(
        &mut self,
        driver: Id,
        fits: &impl Fn(&Construction, Id) -> bool,
    ) -> Option<PathState> {
        self.place_at_parameter(driver)?;
        let now = self.path_state(driver)?;
        let path = path_of(self, driver)?;
        let fits_at = |c: &mut Self, place: PathState| {
            c.values[driver.0] = c.store_point_coordinates(driver.0, PathDef::value(&place));
            fits(c, driver)
        };
        let before = self
            .list_paths
            .placements
            .iter()
            .filter(|placement| placement.1 == driver)
            .map(|placement| placement.2)
            .collect::<Vec<_>>();
        let mut found = before.into_iter().find(|&place| fits_at(self, place));
        let mut place = now;
        for _ in 0..=MAX_DELETED_LOCI {
            if found.is_some() {
                break;
            }
            if fits_at(self, place) {
                found = Some(place);
                break;
            }
            let next = self.project_locus_driver(path, place);
            if next.same(&place) {
                break;
            }
            place = next;
        }
        self.values[driver.0] = self.store_point_coordinates(driver.0, PathDef::value(&now));
        found
    }

    /// Check saved values in a scratch construction both after the final
    /// update of a file and with the moving points at their saved places.
    /// A valid displacement alone says nothing about a reader's saved value.
    pub fn check_locus_driver_places(
        &mut self,
        candidates: &BTreeSet<Id>,
        circles: &[LocusReader],
        fits: impl Fn(&Construction, Id) -> bool,
        mut check: impl FnMut(&Construction, &BTreeSet<Id>),
    ) {
        let saved: Vec<_> = candidates
            .iter()
            .filter_map(|&id| {
                self.saved_locus_driver_place(id, &fits)
                    .map(|place| (id, place))
            })
            .collect();
        self.restore_locus_drivers();
        let mut readers = self.everything_below(saved.iter().map(|&(id, _)| id));
        readers.extend(saved.iter().map(|&(id, _)| id));
        check(self, &readers);

        // A free point made while the centre was displaced was
        // projected onto the wrong circle by the replay of the script.
        // Put it on the circle from the file and check every value again.
        let mut points = self.free_on_circles(circles);
        points.retain(|&id, _| readers.contains(&id) && !fits(self, id));
        let places: BTreeMap<_, _> = saved
            .into_iter()
            .filter(|&(id, _)| !fits(self, id))
            .collect();
        let previous: BTreeMap<_, _> = places
            .keys()
            .chain(points.keys())
            .filter_map(|&id| self.path_state(id).map(|state| (id, state)))
            .collect();
        if !points.is_empty() {
            self.apply_locus_places(&BTreeMap::new(), &points);
            check(self, &readers);
        }
        if !places.is_empty() {
            self.apply_locus_places(&places, &points);
            check(self, &readers);
        }
        // Conversion can still replay spreadsheet edits on this kernel.
        self.apply_locus_places(&previous, &BTreeMap::new());
    }

    /// `updateCascade` of `id` computes everything below it again, also where a
    /// value on the way stays the same. That can change something only when a
    /// point was moved, so `dirty` gets it only then.
    pub(super) fn enqueue_below_moved_drivers(&self, id: Id, dirty: &mut DirtySet) -> bool {
        let moved = !self.moved_locus_drivers().is_empty();
        if moved {
            let mut above = self.everything_below([id]);
            above.insert(id);
            // A locus that only samples one of them stays, what reads it not.
            for child in above.into_iter().flat_map(|id| self.children(id)) {
                dirty.insert(self.evaluation_rank(child));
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
    /// moved: the point, what has read it at another place than its parameter,
    /// and every locus that samples one, as a locus does not follow everything
    /// that its point reads.
    pub(crate) fn locus_driver_updates(&mut self) -> Vec<usize> {
        let mut again = Vec::new();
        for id in self.moved_locus_drivers() {
            let place = self.place_at_parameter(id).expect("point at a parameter");
            again.push(id.0);
            again.extend(self.children(id).map(|id| id.0).filter(|&i| {
                let seen = self.list_paths.seen.get(i).copied().unwrap_or(NOW);
                !self
                    .read_place(id, seen)
                    .is_some_and(|read| read.same(&place))
            }));
            let slot = self.path_slot(id.0).expect("state of a point on a path");
            self.put_path_state(id, slot, place);
            self.refresh_driver_members(id);
            self.list_paths.take_driver_update(id);
        }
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
                self.put_path_state(driver, slot, state);
                self.refresh_driver_members(driver);
            }
        }
        let len = self.list_paths.placements.len();
        for seen in &mut self.list_paths.seen {
            *seen = len.min(*seen);
        }
    }

    /// The points that a new locus moved, and what reads them, go on as they
    /// are in `old`. An edit changed the objects `edited` and made those that
    /// `old` does not have: they, and what is below them, are computed with the
    /// points where these are now. Anything else keeps the place it has read.
    pub(super) fn carry_locus_drivers_from(
        &mut self,
        old: &Construction,
        names: &Names,
        edited: &[&str],
    ) {
        let (placed, placed_before) = (self.placed_locus_drivers(), old.placed_locus_drivers());
        // A file read can have changed a free point even after the
        // locus that moved its centre was deleted.
        if placed.is_empty()
            && placed_before.is_empty()
            && (self.loci.is_empty()
                || !self
                    .paths
                    .iter()
                    .any(|&(i, _)| self.circle_on_locus(Id(i)).is_some()))
        {
            return;
        }
        // The next frame would sample the loci with the points moved.
        self.carry_sampling_views_from(old, names);
        let mut carry = Carry::new(self, old, names, edited);
        for slot in 0..self.paths.len() {
            let id = Id(self.paths[slot].0);
            let Some(was) = carry.origins[id.0] else {
                continue;
            };
            if (placed.contains(&id) || placed_before.contains(&was))
                && self.place_at_parameter(id).is_some()
                && old.place_at_parameter(was).is_some()
            {
                carry.drivers.push(CarriedDriver {
                    id,
                    was,
                    slot,
                    replayed: self.paths[slot].1,
                    below: self.everything_below([id]),
                    changed: carry.edited[id.0],
                    rule: None,
                });
            }
        }
        let dirty = self.dirty_loci(carry.outdated(self));
        let resampling = std::mem::replace(&mut self.resampling_loci, true);
        let prepare = &mut |c: &mut Self, i, dirty: &mut DirtySet| carry.prepare(c, i, dirty);
        self.propagate_dirty_with(dirty, 0, Propagation::Prepared(prepare));
        self.resampling_loci = resampling;
        carry.finish(self);
    }

    /// Where the object with the mark `seen` has read the point `driver`.
    fn read_place(&self, driver: Id, seen: usize) -> Option<PathState> {
        let later = self.list_paths.placements.get(seen..).unwrap_or_default();
        let next = later.iter().find(|placement| placement.1 == driver);
        next.map(|placement| placement.2)
            .or_else(|| self.path_state(driver))
    }

    /// The objects that read `driver`, with the loci `below` it, which sample
    /// what reads it.
    fn driver_readers<'a>(
        &'a self,
        driver: Id,
        below: &'a BTreeSet<Id>,
    ) -> impl Iterator<Item = usize> + 'a {
        let loci = below.iter().map(|id| id.0);
        let loci = loci.filter(|&owner| self.sampled_point(owner).is_some());
        self.children(driver).map(|id| id.0).chain(loci)
    }

    /// A new locus took the place of `id`, which nothing read: it moves its
    /// point once more. With `same` its definition is the old one.
    pub fn make_locus_again(&mut self, id: Id, same: bool) {
        if let Def::Locus(LocusDef::Path { mover, .. }) = self.def(id) {
            if let Some(path) = path_of(self, mover) {
                self.reproject_locus_driver(path, mover, id);
            }
        }
        if !same {
            self.restart_locus_copy(id);
        }
    }
}

/// What every object has read when it is newer than all placements.
const NOW: usize = usize::MAX;

/// Where a point stands for the objects that read it.
#[derive(Clone, Copy)]
enum Rule {
    /// Where they have read it in the old document.
    Old,
    /// The edit computed it again, at its parameter.
    Parameter(PathState),
    /// On another path it stays where the replay put it.
    Replay,
}

struct CarriedDriver {
    id: Id,
    was: Id,
    slot: usize,
    replayed: PathState,
    below: BTreeSet<Id>,
    changed: bool,
    rule: Option<Rule>,
}

/// How the replay of an edit goes on as the document `old`.
struct Carry<'a> {
    old: &'a Construction,
    drivers: Vec<CarriedDriver>,
    /// What each object was in `old`.
    origins: Vec<Option<Id>>,
    /// What the edit changed or made, and what is below that.
    edited: Vec<bool>,
    /// The mark of each object in `old` and in the replay.
    wanted: Vec<usize>,
    seen: Vec<usize>,
    placements: Vec<(Id, Id, PathState)>,
}

impl<'a> Carry<'a> {
    fn new(c: &Construction, old: &'a Construction, names: &Names, edited: &[&str]) -> Self {
        let command = |id: Id| c.output_owner(id).unwrap_or(id);
        let commands = edited.iter().filter_map(|label| c.id(label));
        let commands: BTreeSet<_> = commands.map(command).collect();
        let hidden = |i: usize| c.label(Id(i)).starts_with('\0');
        let mut origins = vec![None; c.len()];
        let mut changed = vec![false; c.len()];
        let mark = |marks: &[usize], i: usize| marks.get(i).copied().unwrap_or(NOW);
        let replayed = &c.list_paths;
        let seen: Vec<_> = (0..c.len()).map(|i| mark(&replayed.seen, i)).collect();
        let mut wanted = vec![NOW; c.len()];
        // By the command, the mark of an output with a name.
        let mut siblings = BTreeMap::new();
        for i in (0..c.len()).map(|rank| c.evaluation_id(rank)) {
            // The condition to show an object is called after it.
            let named = !hidden(i) || c.label(Id(i)).contains(':');
            origins[i] = c.counterpart(i, old, names).filter(|_| named);
            changed[i] = commands.contains(&command(Id(i)))
                || named && origins[i].is_none()
                || c.reads(Id(i)).iter().any(|parent| changed[parent.0]);
            if let Some(was) = origins[i].filter(|_| !changed[i]) {
                wanted[i] = mark(&old.list_paths.seen, was.0);
                siblings.entry(command(Id(i))).or_insert(wanted[i]);
            }
        }
        for i in (0..c.len()).rev().map(|rank| c.evaluation_id(rank)) {
            if let Some(was) = origins[i].filter(|_| !commands.contains(&command(Id(i)))) {
                // Its hidden arguments are those that it has read before.
                let (now, before) = (c.reads(Id(i)), old.reads(was));
                if now.len() == before.len() {
                    for (now, before) in now.into_iter().zip(before) {
                        let both = hidden(now.0) && old.label(before).starts_with('\0');
                        if both && origins[now.0].is_none() {
                            origins[now.0] = Some(before);
                        }
                    }
                }
                if !changed[i] {
                    wanted[i] = mark(&old.list_paths.seen, was.0);
                }
            }
            if changed[i] || origins[i].is_some() {
                continue;
            }
            let sibling = siblings.get(&command(Id(i))).copied();
            let reader = || c.children(Id(i)).map(|id| wanted[id.0]).min();
            // shortcut: what has no named reader counts the placements as the
            // replay did, which is wrong when a locus before it went
            let alone = || (seen[i] < replayed.placements.len()).then_some(seen[i]);
            wanted[i] = sibling.or_else(reader).or_else(alone).unwrap_or(NOW);
        }
        Carry {
            old,
            drivers: Vec::new(),
            origins,
            edited: changed,
            wanted,
            seen,
            placements: replayed.placements.clone(),
        }
    }

    /// Where the replay put `driver` for the object `i`.
    fn replayed(&self, driver: &CarriedDriver, i: usize) -> PathState {
        let later = self.placements.get(self.seen[i]..).unwrap_or_default();
        let next = later.iter().find(|placement| placement.1 == driver.id);
        next.map_or(driver.replayed, |placement| placement.2)
    }

    /// The state in `old` of a point on a path below a driver that the edit did
    /// not change. The user can have moved it, or it can depend on the places
    /// that the point has had, as on another branch of a hyperbola.
    fn kept_state(&self, c: &Construction, i: usize) -> Option<(PathDef, PathDef, PathState)> {
        let mut drivers = self.drivers.iter();
        let below = drivers.any(|driver| driver.below.contains(&Id(i)));
        let was = self.origins[i].filter(|_| !self.edited[i])?;
        if !below && (c.circle_on_locus(Id(i)).is_none() || self.old.circle_on_locus(was).is_none())
        {
            return None;
        }
        if self.drivers.iter().any(|driver| driver.id.0 == i) {
            return None;
        }
        let state = self.old.path_state(was)?;
        match (c.def(Id(i)), self.old.def(was)) {
            (Def::Path(now), Def::Path(before)) => Some((now, before, state)),
            _ => None,
        }
    }

    /// The objects that are not as they were in `old`.
    fn outdated(&self, c: &Construction) -> Vec<usize> {
        let mut outdated = Vec::new();
        for driver in &self.drivers {
            if driver.changed {
                outdated.push(driver.id.0);
            }
            outdated.extend(c.driver_readers(driver.id, &driver.below).filter(|&i| {
                let place = self.old.read_place(driver.was, self.wanted[i]);
                place.is_none_or(|place| !place.same(&self.replayed(driver, i)))
            }));
        }
        outdated.extend(c.paths.iter().filter_map(|&(i, state)| {
            let (.., before) = self.kept_state(c, i)?;
            (!before.same(&state)).then_some(i)
        }));
        outdated
    }

    /// Puts every point where the object `i` reads it. Tells whether `i`
    /// itself has its place from `old`.
    fn prepare(&mut self, c: &mut Construction, i: usize, dirty: &mut DirtySet) -> bool {
        if let Some(driver) = self.drivers.iter_mut().find(|driver| driver.id.0 == i) {
            driver.changed = true;
            for reader in c.driver_readers(driver.id, &driver.below) {
                dirty.insert(c.evaluation_rank(Id(reader)));
            }
        }
        for index in 0..self.drivers.len() {
            if self.drivers[index].below.contains(&Id(i)) {
                self.put(c, index, Some(i));
            }
        }
        let Some((now, before, state)) = self.kept_state(c, i) else {
            return false;
        };
        let place = |state: PathState| {
            let (x, y, z) = state.coords();
            [x, y, z].map(f64::to_bits)
        };
        if place(now.update(c, &state)) != place(before.update(self.old, &state)) {
            return false;
        }
        let slot = c.path_slot(i).expect("state of a point on a path");
        if !state.same(&c.paths[slot].1) {
            c.put_path_state(Id(i), slot, state);
            c.enqueue_updated_children(Id(i), dirty, false, None);
        }
        true
    }

    /// Puts a point where `reader` reads it or, without one, where it stays.
    /// What the place of the point depends on is computed already.
    fn put(&mut self, c: &mut Construction, index: usize, reader: Option<usize>) {
        let driver = &mut self.drivers[index];
        let (id, was, changed) = (driver.id, driver.was, driver.changed);
        let rule = *driver.rule.get_or_insert_with(|| {
            let place = c.place_at_parameter(id).expect("point at a parameter");
            let before = self.old.place_at_parameter(was);
            if !self.edited[id.0] && before.is_some_and(|b| b.coords() == place.coords()) {
                Rule::Old
            } else if changed {
                Rule::Parameter(place)
            } else {
                Rule::Replay
            }
        });
        let driver = &self.drivers[index];
        let state = match (rule, reader) {
            (Rule::Old, _) => {
                let seen = reader.map_or(NOW, |i| self.wanted[i]);
                let place = self.old.read_place(was, seen);
                place.expect("point at a parameter")
            }
            (Rule::Parameter(place), _) => place,
            (Rule::Replay, Some(i)) => self.replayed(driver, i),
            (Rule::Replay, None) => driver.replayed,
        };
        c.put_path_state(id, driver.slot, state);
    }

    /// The points stay where they are in `old`, and every object keeps its
    /// mark for the next edit.
    fn finish(mut self, c: &mut Construction) {
        for index in 0..self.drivers.len() {
            self.put(c, index, None);
        }
        for driver in &self.drivers {
            c.refresh_driver_members(driver.id);
        }
        // By the old name, the points that go on.
        let mut carried = BTreeMap::new();
        for driver in &self.drivers {
            if matches!(driver.rule, Some(Rule::Old)) {
                carried.insert(driver.was, driver.id);
                let paths = &self.old.list_paths;
                c.list_paths
                    .carry_driver_update(driver.id, paths, driver.was);
            }
        }
        let replaced = |id| {
            let mut drivers = self.drivers.iter();
            drivers.any(|driver| driver.id == id && !matches!(driver.rule, Some(Rule::Replay)))
        };
        let old = &self.old.list_paths.placements;
        // The kept placements; the mark of an object tells for those of `old`
        // how many it has seen, that of the replay for the others.
        let first: Vec<_> = (0..old.len())
            .filter(|&at| carried.contains_key(&old[at].1))
            .collect();
        let others: Vec<_> = (0..self.placements.len())
            .filter(|&at| !replaced(self.placements[at].1))
            .collect();
        let count = |kept: &[usize], mark: usize| kept.partition_point(|&at| at < mark);
        let seen = (0..c.len()).map(|i| {
            let (wanted, seen) = match self.edited[i] {
                true => (NOW, NOW),
                false => (self.wanted[i], self.seen[i]),
            };
            match count(&first, wanted) {
                // shortcut: one mark cannot tell that `i` is newer than some
                // of the other placements, which matters when it reads both
                older if older < first.len() => older,
                all => all + count(&others, seen),
            }
        });
        // The locus can be gone.
        let placements = first.iter().map(|&at| {
            let driver = carried[&old[at].1];
            (driver, driver, old[at].2)
        });
        let placements = placements.chain(others.iter().map(|&at| self.placements[at]));
        c.list_paths.placements = placements.collect();
        c.list_paths.seen = seen.collect();
    }
}
