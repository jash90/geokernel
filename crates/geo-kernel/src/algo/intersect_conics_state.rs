//! Output slots and the near-to permutation for one conic pair.

// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectConics.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/PointPairList.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{
    compact, distinct, pack_order, points_equal, solve, unpack_order, ConicData, Parts, Points, Pt,
    RawScratch, IDENTITY,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    First,
    Assign,
    Fixed,
}

/// The compact part of the branch state needed to rebuild the current slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SavedSlots {
    order: u8,
    scratch_order: u8,
    phase: Phase,
    labelled_second: bool,
}

/// The pencil and output slots of one conic pair. State belongs to the
/// pair, shared by its full, indexed and nearest-point outputs.
#[derive(Clone, Debug)]
pub(crate) struct Intersection {
    pencil: ConicData,
    scratch: RawScratch,
    restored_scratch: Option<u8>,
    current: Points,
    /// The second point that `avoidDoubleTangentPoint` dropped last.
    suppressed: Pt,
    previous: Points,
    age: [u32; 4],
    labelled: [bool; 4],
    alive: [bool; 4],
    order: [usize; 4],
    first: bool,
    needs_permutation: bool,
}

impl Default for Intersection {
    fn default() -> Self {
        Self {
            pencil: ConicData::new(),
            scratch: RawScratch::default(),
            restored_scratch: None,
            current: [None; 4],
            suppressed: None,
            previous: [None; 4],
            age: [0; 4],
            labelled: [false; 4],
            alive: [false; 4],
            order: IDENTITY,
            first: true,
            needs_permutation: true,
        }
    }
}

impl Intersection {
    pub(crate) fn fixed_order(&mut self) {
        self.first = false;
        self.needs_permutation = false;
    }

    /// Slots alone do not describe the next solve. At a double
    /// intersection even an earlier pencil or candidate can decide
    /// whether the fourth point repeats the third.
    pub(crate) fn same_history(&self, other: &Self) -> bool {
        let bits = |p: Pt| p.map(|(x, y)| (x.to_bits(), y.to_bits()));
        self.pencil.same(&other.pencil)
            && self.scratch.order == other.scratch.order
            && self.scratch.points.map(bits) == other.scratch.points.map(bits)
            && self.restored_scratch == other.restored_scratch
            && self.current.map(bits) == other.current.map(bits)
            && bits(self.suppressed) == bits(other.suppressed)
            && self.previous.map(bits) == other.previous.map(bits)
            && self.age == other.age
            && self.labelled == other.labelled
            && self.alive == other.alive
            && self.order == other.order
            && self.first == other.first
            && self.needs_permutation == other.needs_permutation
    }

    pub(crate) fn saved_slots(&self) -> SavedSlots {
        SavedSlots {
            order: pack_order(self.order),
            scratch_order: self.scratch.order,
            phase: if self.first {
                Phase::First
            } else if self.needs_permutation {
                Phase::Assign
            } else {
                Phase::Fixed
            },
            labelled_second: self.labelled[1],
        }
    }

    pub(crate) fn restore_slots(&mut self, saved: SavedSlots) {
        self.order = unpack_order(saved.order);
        self.restored_scratch = Some(saved.scratch_order);
        self.first = saved.phase != Phase::Fixed;
        self.needs_permutation = self.first;
        self.labelled[1] = saved.labelled_second;
    }

    /// Transfer the restored output order, leaving the raw pencil and
    /// candidate scratch in solver order.
    pub(crate) fn swap_circle_slots(&mut self) {
        self.current.swap(0, 1);
        self.previous.swap(0, 1);
        self.order.swap(0, 1);
        self.age.swap(0, 1);
        self.alive.swap(0, 1);
    }

    pub(crate) fn current(&self) -> Points {
        self.current
    }

    pub(crate) fn undefined(&mut self) -> Points {
        self.restored_scratch = None;
        self.current = [None; 4];
        self.suppressed = None;
        self.current
    }

    pub(crate) fn label(&mut self, slot: usize) {
        self.labelled[slot] = true;
    }

    /// Once the second output has its label, it keeps the tangent duplicate
    /// that the update before dropped.
    pub(crate) fn keep_labelled_duplicate(&mut self) {
        if self.labelled[1] && self.current[1].is_none() {
            self.current[1] = self.suppressed.take();
        }
    }

    /// AlgoCommonTangents.initForNearToRelationship replaces the
    /// intersection outputs with the poles of its saved lines.
    pub(crate) fn init_from_poles(&mut self, poles: Points) {
        self.current = poles;
        self.reset_permutation();
    }

    pub(crate) fn reset_permutation(&mut self) {
        self.age = [0; 4];
        self.alive = [false; 4];
        self.needs_permutation = true;
    }

    /// Compute one update. The non-continuous mode initializes a
    /// permutation once, then uses it on subsequent updates. The
    /// continuous mode keeps the closest available branches.
    pub(crate) fn update(
        &mut self,
        a: &ConicData,
        b: &ConicData,
        parts: Parts,
        continuous: bool,
        on_paths: impl Fn((f64, f64)) -> bool,
    ) -> Points {
        if !a.defined || !b.defined {
            return self.undefined();
        }
        let mut candidates = solve(a, b, parts, &mut self.pencil, &mut self.scratch, continuous);
        if let Some(order) = self.restored_scratch.take() {
            // The stored branch permutation expects the parent's raw
            // scratch order, which can differ from a fresh solution.
            candidates = unpack_order(order).map(|slot| candidates[slot]);
            self.scratch.order = order;
        }
        self.scratch.points = candidates;
        let on_path = candidates.map(|p| p.is_some_and(&on_paths));

        if self.first {
            self.current = compact(std::array::from_fn(|i| {
                candidates[i].filter(|_| on_path[i])
            }));
            if self.current[0].is_some() {
                self.previous = self.current;
                self.first = false;
            }
        } else {
            if continuous || self.needs_permutation {
                self.remember();
                let close = candidates.iter().enumerate().any(|(i, &p)| {
                    candidates[i + 1..]
                        .iter()
                        .any(|&q| distance_squared(p, q) <= 0.0004)
                });
                if self.needs_permutation || !close {
                    self.order = self.nearest(candidates, on_path);
                }
                self.needs_permutation = false;
            }

            let p = self.order.map(|i| candidates[i]);
            self.current = self.order.map(|i| candidates[i].filter(|_| on_path[i]));
            if continuous {
                for (i, candidate) in p.into_iter().enumerate() {
                    if self.current[i].is_none() && candidate.is_some() {
                        self.previous[i] = candidate;
                        self.age[i] = 0;
                    }
                }
            }
        }
        self.suppressed = None;
        if !self.labelled[1] {
            let second = self.current[1];
            self.current = distinct(self.current);
            if self.current[1].is_none() {
                self.suppressed = second;
            }
        }
        self.current
    }

    fn remember(&mut self) {
        let mut finite = self.current.into_iter().flatten();
        let singular = match (finite.next(), finite.next(), finite.next()) {
            (Some(p), Some(q), None) => points_equal(Some(p), Some(q)),
            _ => false,
        };
        for i in 0..4 {
            let current = self.current[i];
            if current.is_some() && !singular {
                self.previous[i] = current;
                self.age[i] = 0;
            } else {
                self.age[i] = self.age[i].saturating_add(1);
            }
            self.alive[i] |= current.is_some() || self.labelled[i];
        }
    }

    fn nearest(&self, candidates: Points, on_path: [bool; 4]) -> [usize; 4] {
        nearest(self.previous, self.age, self.alive, candidates, on_path)
    }
}

/// The ordered point pairs of distanceTable and setNearTo. Both solvers
/// prefer alive slots and incident points before comparing distances.
pub(in crate::algo::intersect) fn nearest<const N: usize, Age: Into<f64> + Copy>(
    previous: [Pt; N],
    age: [Age; N],
    alive: [bool; N],
    candidates: [Pt; N],
    on_path: [bool; N],
) -> [usize; N] {
    let mut rows: [[_; N]; N] = std::array::from_fn(|old| {
        std::array::from_fn(|new| {
            (
                old,
                new,
                distance_squared(previous[old], candidates[new]) + age[old].into(),
            )
        })
    });
    let pairs = rows.as_flattened_mut();
    let max = pairs
        .iter()
        .map(|p| p.2)
        .filter(|d| d.is_finite())
        .fold(-1.0, f64::max);
    for pair in pairs.iter_mut() {
        if !pair.2.is_finite() {
            pair.2 = max + 1.0;
        }
    }
    pairs.sort_by(|a, b| {
        alive[b.0]
            .cmp(&alive[a.0])
            .then_with(|| on_path[b.1].cmp(&on_path[a.1]))
            .then_with(|| a.2.total_cmp(&b.2))
    });
    let mut used = [false; N];
    let mut order = [usize::MAX; N];
    for &(old, new, _) in pairs.iter() {
        if order[old] == usize::MAX && !used[new] {
            order[old] = new;
            used[new] = true;
        }
    }
    order
}

pub(in crate::algo::intersect) fn distance_squared(a: Pt, b: Pt) -> f64 {
    match (a, b) {
        (Some((x, y)), Some((u, v))) => (x - u) * (x - u) + (y - v) * (y - v),
        _ => f64::INFINITY,
    }
}
