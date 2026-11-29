// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/ClipperBase.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ClipperBase.addPath` and the bound finding behind it.

use super::edge::Edge;
use super::point::{points_equal, slopes_equal3};
use super::{is_horizontal_dx, Clipper, LocalMinima, PolyType, Pt, Side, EDGE_WORK, UNASSIGNED};

impl Clipper<'_> {
    /// `ClipperBase.addPath` for a closed path: drop repeated points and
    /// collinear edges, orient the edges and find the local minima.
    /// `Some(false)` when nothing remains of the path, `None` where the
    /// reference throws.
    pub(super) fn add_path(&mut self, pg: &[Pt], poly_type: PolyType) -> Option<bool> {
        let Some(&first_point) = pg.first() else {
            // no point: highI is -1
            return Some(false);
        };
        let mut high_i = pg.len() - 1;
        while high_i > 0 && points_equal(pg[high_i], first_point) {
            self.step()?;
            high_i -= 1;
        }
        while high_i > 0 && points_equal(pg[high_i], pg[high_i - 1]) {
            self.step()?;
            high_i -= 1;
        }
        // (a closed path needs three points)
        if high_i < 2 {
            return Some(false);
        }

        // create a new edge array ...
        self.charge(EDGE_WORK * (high_i as u64 + 1))?;
        let first = self.edges.len();
        self.edges.resize(first + high_i + 1, Edge::default());

        // 1. Basic (first) edge initialization ...
        self.edges[first + 1].cur = pg[1];
        Self::range_test(pg[0])?;
        Self::range_test(pg[high_i])?;
        self.init_edge(first, first + 1, first + high_i, pg[0]);
        self.init_edge(first + high_i, first, first + high_i - 1, pg[high_i]);
        for i in (1..high_i).rev() {
            Self::range_test(pg[i])?;
            self.init_edge(first + i, first + i + 1, first + i - 1, pg[i]);
        }
        let mut e_start = first;

        // 2. Remove duplicate vertices, and (when closed) collinear edges ...
        let mut e = e_start;
        let mut e_loop_stop = e_start;
        loop {
            self.step()?;
            // nb: allows matching start and end points when not Closed ...
            if points_equal(self.cur(e), self.cur(self.next(e))) {
                if e == self.next(e) {
                    break;
                }
                if e == e_start {
                    e_start = self.next(e);
                }
                e = self.remove_edge(e);
                e_loop_stop = e;
                continue;
            }
            if self.prev(e) == self.next(e) {
                // only two vertices
                break;
            } else if slopes_equal3(self.cur(self.prev(e)), self.cur(e), self.cur(self.next(e))) {
                // Collinear edges are allowed for open paths but in closed
                // paths the default is to merge adjacent collinear edges into
                // a single edge.
                if e == e_start {
                    e_start = self.next(e);
                }
                e = self.remove_edge(e);
                e = self.prev(e);
                e_loop_stop = e;
                continue;
            }
            e = self.next(e);
            if e == e_loop_stop {
                break;
            }
        }
        if self.prev(e) == self.next(e) {
            return Some(false);
        }

        // 3. Do second stage of edge initialization ...
        let mut e = e_start;
        let mut is_flat = true;
        loop {
            self.step()?;
            self.init_edge2(e, poly_type);
            e = self.next(e);
            if is_flat && self.cur(e).1 != self.cur(e_start).1 {
                is_flat = false;
            }
            if e == e_start {
                break;
            }
        }

        // 4. Finally, add edge bounds to LocalMinima list ...
        // Totally flat paths must be handled differently when adding them
        // to LocalMinima list to avoid endless loops etc ...
        if is_flat {
            // (a closed flat path is dropped)
            return Some(false);
        }

        let mut e_min: Option<usize> = None;

        // workaround to avoid an endless loop in the while loop below when
        // open paths have matching start and end points ...
        if points_equal(self.bot(self.prev(e)), self.top(self.prev(e))) {
            e = self.next(e);
        }

        loop {
            self.step()?;
            e = self.find_next_loc_min(e)?;
            if Some(e) == e_min {
                break;
            } else if e_min.is_none() {
                e_min = Some(e);
            }

            // E and E.Prev now share a local minima (left aligned if
            // horizontal).
            // Compare their slopes to find which starts which bound ...
            let loc_min_y = self.bot(e).1;
            let (left_bound, right_bound, left_bound_is_forward) =
                if self.dx(e) < self.dx(self.prev(e)) {
                    // Q.nextInLML = Q.prev
                    (self.prev(e), e, false)
                } else {
                    // Q.nextInLML = Q.next
                    (e, self.prev(e), true)
                };
            self.edges[left_bound].side = Side::Left;
            self.edges[right_bound].side = Side::Right;

            self.edges[left_bound].wind_delta = if self.next(left_bound) == right_bound {
                -1
            } else {
                1
            };
            self.edges[right_bound].wind_delta = -self.edges[left_bound].wind_delta;

            e = self.process_bound(left_bound, left_bound_is_forward)?;
            let e2 = self.process_bound(right_bound, !left_bound_is_forward)?;

            self.insert_local_minima(LocalMinima {
                y: loc_min_y,
                left_bound: Some(left_bound),
                right_bound: Some(right_bound),
            })?;
            if !left_bound_is_forward {
                e = e2;
            }
        }
        Some(true)
    }

    /// `ClipperBase.initEdge`
    fn init_edge(&mut self, e: usize, next: usize, prev: usize, pt: Pt) {
        let edge = &mut self.edges[e];
        edge.next = next;
        edge.prev = prev;
        edge.cur = pt;
        edge.out_idx = UNASSIGNED;
    }

    /// `ClipperBase.initEdge2`: orient the edge from `bot`, its end with the
    /// greater `y`, to `top`.
    fn init_edge2(&mut self, e: usize, poly_type: PolyType) {
        let next_cur = self.cur(self.next(e));
        let edge = &mut self.edges[e];
        if edge.cur.1 >= next_cur.1 {
            edge.bot = edge.cur;
            edge.top = next_cur;
        } else {
            edge.top = edge.cur;
            edge.bot = next_cur;
        }
        edge.update_delta_x();
        edge.poly_type = poly_type;
    }

    /// `ClipperBase.removeEdge`: removes `e` from the double-linked ring
    /// and returns the edge after it.
    fn remove_edge(&mut self, e: usize) -> usize {
        let (prev, next) = (self.edges[e].prev, self.edges[e].next);
        self.edges[prev].next = next;
        self.edges[next].prev = prev;
        next
    }

    /// `ClipperBase.insertLocalMinima`: the list keeps descending `y`, and a
    /// new minimum comes before the ones with the same `y`.
    fn insert_local_minima(&mut self, new_lm: LocalMinima) -> Option<()> {
        let i = self
            .minima
            .iter()
            .position(|lm| lm.y <= new_lm.y)
            .unwrap_or(self.minima.len());
        self.charge(self.minima.len() as u64 + 1)?;
        self.minima.insert(i, new_lm);
        Some(())
    }

    /// `Edge.findNextLocMin`: starting from `start`, the first edge that
    /// leaves a local minimum of the path ring upwards.
    fn find_next_loc_min(&self, start: usize) -> Option<usize> {
        let mut e = start;
        loop {
            self.step()?;
            while !points_equal(self.bot(e), self.bot(self.prev(e)))
                || points_equal(self.cur(e), self.top(e))
            {
                self.step()?;
                e = self.next(e);
            }
            if !is_horizontal_dx(self.dx(e)) && !is_horizontal_dx(self.dx(self.prev(e))) {
                break;
            }
            while is_horizontal_dx(self.dx(self.prev(e))) {
                self.step()?;
                e = self.prev(e);
            }
            let e2 = e;
            while is_horizontal_dx(self.dx(e)) {
                self.step()?;
                e = self.next(e);
            }
            if self.top(e).1 == self.bot(self.prev(e)).1 {
                // ie just an intermediate horz.
                continue;
            }
            if self.bot(self.prev(e2)).0 < self.bot(e).0 {
                e = e2;
            }
            break;
        }
        Some(e)
    }

    /// `ClipperBase.processBound`: links the edges of the bound that starts
    /// with `e0` into the same local minimum, from the minimum up to its
    /// top, and returns the edge just beyond the bound.
    fn process_bound(&mut self, e0: usize, left_bound_is_forward: bool) -> Option<usize> {
        let mut e = e0;
        let mut result = e0;

        if is_horizontal_dx(self.dx(e)) {
            // We need to be careful with open paths because this may not be a
            // true local minima (ie E may be following a skip edge).
            // Also, consecutive horz. edges may start heading left before going
            // right.
            let bound_start = if left_bound_is_forward {
                self.prev(e)
            } else {
                self.next(e)
            };
            self.check_reverse_horizontal(bound_start, e);
        }

        let e_start = e;
        if left_bound_is_forward {
            while self.top(result).1 == self.bot(self.next(result)).1 {
                self.step()?;
                result = self.next(result);
            }
            if is_horizontal_dx(self.dx(result)) {
                // nb: at the top of a bound, horizontals are added to the bound
                // only when the preceding edge attaches to the horizontal's
                // left vertex
                let mut horz = result;
                while is_horizontal_dx(self.dx(self.prev(horz))) {
                    self.step()?;
                    horz = self.prev(horz);
                }
                // TODO handle equality?
                if self.top(self.prev(horz)).0 > self.top(self.next(result)).0 {
                    result = self.prev(horz);
                }
            }
            while e != result {
                self.step()?;
                self.edges[e].next_in_lml = Some(self.next(e));
                if is_horizontal_dx(self.dx(e))
                    && e != e_start
                    && self.bot(e).0 != self.top(self.prev(e)).0
                {
                    self.edges[e].reverse_horizontal();
                }
                e = self.next(e);
            }
            if is_horizontal_dx(self.dx(e))
                && e != e_start
                && self.bot(e).0 != self.top(self.prev(e)).0
            {
                self.edges[e].reverse_horizontal();
            }
            result = self.next(result); // move to the edge just beyond current bound
        } else {
            while self.top(result).1 == self.bot(self.prev(result)).1 {
                self.step()?;
                result = self.prev(result);
            }
            if is_horizontal_dx(self.dx(result)) {
                let mut horz = result;
                while is_horizontal_dx(self.dx(self.next(horz))) {
                    self.step()?;
                    horz = self.next(horz);
                }
                // (the reference tests equality first, then the greater case)
                if self.top(self.next(horz)).0 >= self.top(self.prev(result)).0 {
                    result = self.next(horz);
                }
            }
            while e != result {
                self.step()?;
                self.edges[e].next_in_lml = Some(self.prev(e));
                if is_horizontal_dx(self.dx(e))
                    && e != e_start
                    && self.bot(e).0 != self.top(self.next(e)).0
                {
                    self.edges[e].reverse_horizontal();
                }
                e = self.prev(e);
            }
            if is_horizontal_dx(self.dx(e))
                && e != e_start
                && self.bot(e).0 != self.top(self.next(e)).0
            {
                self.edges[e].reverse_horizontal();
            }
            result = self.prev(result); // move to the edge just beyond current bound
        }
        Some(result)
    }

    /// `ClipperBase.checkReverseHorizontal`: a horizontal edge `e` that
    /// follows the edge `bound_start` runs from the end where it attaches.
    fn check_reverse_horizontal(&mut self, bound_start: usize, e: usize) {
        if is_horizontal_dx(self.dx(bound_start)) {
            // ie an adjoining horizontal skip edge
            if self.bot(bound_start).0 != self.bot(e).0 && self.top(bound_start).0 != self.bot(e).0
            {
                self.edges[e].reverse_horizontal();
            }
        } else if self.bot(bound_start).0 != self.bot(e).0 {
            self.edges[e].reverse_horizontal();
        }
    }
}
