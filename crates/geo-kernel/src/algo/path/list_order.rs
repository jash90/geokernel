// Translated from GeoList.java at GeoGebra commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{Geom, PathDef, PathState};
use crate::expr::{carrier_deadline, charge_carrier, Element, List};
use crate::kernel::{Construction, Def, Id, Kind};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Order {
    members: Vec<(usize, bool)>,
    positions: Vec<(usize, bool)>,
}

impl Order {
    pub(super) fn member(&self, position: usize) -> (usize, bool) {
        self.members[position]
    }

    pub(super) fn position(&self, member: usize) -> (usize, bool) {
        self.positions[member]
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ListPaths {
    /// The first locus to ask for ordering, and the current order, if closed.
    paths: BTreeMap<Id, (Id, Option<Order>)>,
    independent_loci: BTreeSet<Id>,
    /// The constructor moves the driver without refreshing its children.
    pending_drivers: BTreeMap<Id, Id>,
    /// The new locus, the point it moved and where that was before.
    pub(crate) placements: Vec<(Id, Id, PathState)>,
    /// How many placements there were when each object was computed last. An
    /// object past the end is newer than all of them.
    pub(crate) seen: Vec<usize>,
}

impl ListPaths {
    pub(super) fn order(&self, path: Id, size: usize) -> Option<&Order> {
        let order = self.paths.get(&path)?.1.as_ref()?;
        (order.members.len() == size).then_some(order)
    }

    pub(crate) fn discard_since(&mut self, len: usize) {
        self.paths.retain(|_, (owner, _)| owner.0 < len);
        self.independent_loci.retain(|owner| owner.0 < len);
        self.pending_drivers.retain(|_, owner| owner.0 < len);
        self.seen.truncate(len);
    }

    pub(crate) fn samples_independently(&self, owner: Id) -> bool {
        self.independent_loci.contains(&owner)
    }

    pub(crate) fn place_driver(&mut self, driver: Id, owner: Id) {
        self.pending_drivers.entry(driver).or_insert(owner);
    }

    pub(crate) fn take_driver_update(&mut self, driver: Id) -> bool {
        self.pending_drivers.remove(&driver).is_some()
    }

    /// `driver` waits for an update when `was` does in `old`.
    pub(crate) fn carry_driver_update(&mut self, driver: Id, old: &Self, was: Id) {
        self.pending_drivers.remove(&driver);
        if old.pending_drivers.contains_key(&was) {
            self.pending_drivers.insert(driver, driver);
        }
    }

    /// The object `i` is computed with the points where they are now.
    pub(crate) fn mark_seen(&mut self, i: usize) {
        if let Some(seen) = self.seen.get_mut(i) {
            *seen = self.placements.len();
        }
    }
}

impl Construction {
    /// The path of the moving point `driver` of the locus `owner`. A list is
    /// registered as the path of a locus.
    pub(crate) fn register_locus_path(&mut self, driver: Id, owner: Id) -> Option<Id> {
        let Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) = self.def(driver)
        else {
            return None;
        };
        if self.kind(path) == Kind::List {
            self.track_locus_list_path(path, owner);
            if self.list_paths.paths[&path].1.is_none() {
                self.list_paths.independent_loci.insert(owner);
            }
        }
        Some(path)
    }

    pub(crate) fn track_locus_list_path(&mut self, path: Id, owner: Id) {
        if !self.list_paths.paths.contains_key(&path) {
            let order = self
                .elements(path)
                .and_then(|list| ordered_loop(self, list));
            self.list_paths.paths.insert(path, (owner, order));
        }
    }

    pub(crate) fn refresh_locus_list_path(&mut self, path: Id) -> bool {
        let Some((_, previous)) = self.list_paths.paths.get(&path) else {
            return false;
        };
        let order = self
            .elements(path)
            .and_then(|list| ordered_loop(self, list));
        if *previous == order {
            return false;
        }
        self.list_paths
            .paths
            .get_mut(&path)
            .expect("registered path")
            .1 = order;
        true
    }

    /// The constructors of `AlgoLocusND` and `AlgoLocusList` end with
    /// `path.pointChanged(P)`: the point gets the parameter of its place anew.
    /// On conics, implicit curves, loci and lists it also shows the place of
    /// that parameter. On a list without an order the sampling of the new
    /// locus has already placed the point.
    pub(crate) fn project_locus_driver(&self, path: Id, previous: PathState) -> PathState {
        let geom = super::geom(self, path);
        if !previous.is_defined() || matches!(geom, Geom::List { order: None, .. }) {
            return previous;
        }
        let mut state = previous;
        geom.point_changed(&mut state);
        state.update_coords();
        if !state.is_defined() {
            // a point at infinity on a line, whose locus is drawn all the same
            return previous;
        }
        let shown = matches!(
            geom,
            Geom::Conic(_)
                | Geom::Arc(_)
                | Geom::Implicit { .. }
                | Geom::Locus { .. }
                | Geom::List { .. }
        );
        if !shown {
            (state.x, state.y, state.z) = (previous.x, previous.y, previous.z);
        }
        state
    }
}

type Point = (f64, f64);

/// GeoList.shouldUseAlgoLocusList merges pairs of endpoints to recognize a
/// single closed walk. It then follows the original endpoints from member 0.
pub(crate) fn ordered_loop(c: &Construction, list: List<'_>) -> Option<Order> {
    let deadline = carrier_deadline();
    let mut ends = Vec::new();
    for (index, element) in list.iter().enumerate() {
        if !charge_carrier(deadline) {
            return None;
        }
        ends.push(endpoints(c, list, index, element)?);
    }
    let mut joined = ends.clone();
    for j in 0..joined.len().saturating_sub(1) {
        let [start, end] = joined[j];
        let mut matched = false;
        for pair in &mut joined[j + 1..] {
            if !charge_carrier(deadline) {
                return None;
            }
            if let Some((index, next)) =
                [(start, end), (end, start)]
                    .into_iter()
                    .find_map(|(at, next)| {
                        pair.iter()
                            .position(|&point| same(at, point))
                            .map(|index| (index, next))
                    })
            {
                pair[index] = next;
                matched = true;
                break;
            }
        }
        if !matched {
            return None;
        }
    }
    let &[start, end] = joined.last()?;
    if !same(start, end) {
        return None;
    }

    let mut members = Vec::with_capacity(ends.len());
    let mut positions = vec![(usize::MAX, true); ends.len()];
    let mut member = 0;
    let mut forward = true;
    for position in 0..ends.len() {
        members.push((member, forward));
        positions[member].0 = positions[member].0.min(position);
        positions[member].1 = forward;
        let previous = position.checked_sub(1).map(|p| members[p].0);
        let exit = ends[member][usize::from(forward)];
        for (next, &[start, end]) in ends.iter().enumerate() {
            if !charge_carrier(deadline) {
                return None;
            }
            if next != member && Some(next) != previous {
                if same(exit, start) {
                    (member, forward) = (next, true);
                    break;
                }
                if same(exit, end) {
                    (member, forward) = (next, false);
                    break;
                }
            }
        }
    }
    for (member, (position, _)) in positions.iter_mut().enumerate() {
        if *position == usize::MAX {
            *position = member;
        }
    }
    for (member, forward) in &mut members {
        *forward = positions[*member].1;
    }
    Some(Order { members, positions })
}

fn same(a: Point, b: Point) -> bool {
    super::my_length(a.0 - b.0, a.1 - b.1) < super::STANDARD_PRECISION
}

fn endpoints(
    c: &Construction,
    list: List<'_>,
    index: usize,
    element: Element<'_>,
) -> Option<[Point; 2]> {
    use crate::algo::arc::ArcDef;
    if !matches!(
        element,
        Element::Value(
            Kind::Segment | Kind::Line | Kind::Ray | Kind::Arc | Kind::Sector,
            _
        )
    ) {
        return None;
    }
    if let Some(id) = list.object(index) {
        let pair = match c.def(id) {
            Def::Line(a, b) | Def::Vector(crate::algo::vector::VectorDef::RayPoints(a, b)) => {
                Some((a, b))
            }
            Def::Arc(ArcDef::Circle { start, end, .. }) => Some((start, end)),
            Def::Arc(ArcDef::ConicPoints { p, q, .. }) => Some((p, q)),
            Def::Arc(ArcDef::Circum { a, c, .. }) => Some((a, c)),
            Def::Arc(ArcDef::Semicircle { a, b }) => Some((b, a)),
            _ => None,
        };
        if let Some((a, b)) = pair {
            return Some([c.point(a)?, c.point(b)?]);
        }
    }
    let geom = super::list_element_path(c, list, index, element, 0, carrier_deadline())?;
    match geom {
        Geom::Segment(segment) => Some([segment.start, segment.end]),
        Geom::Arc(arc) => {
            let at = |t| {
                let mut state = PathState::new();
                arc.path_changed(&mut state);
                state.put_t(t);
                arc.path_changed(&mut state);
                state.update_coords();
                let (x, y, z) = state.coords();
                state.is_defined().then_some((x / z, y / z))
            };
            Some([at(0.0)?, at(1.0)?])
        }
        _ => None,
    }
}
