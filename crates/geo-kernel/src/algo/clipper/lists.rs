// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/DefaultClipper.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The lists the sweep works on: the active edge list (AEL, the edges that
//! cross the current scanbeam, from left to right), the sorted edge list
//! (SEL, its copy while the order is fixed up or while horizontals are
//! processed) and the winding counts.

use super::edge::e2_inserts_before_e1;
use super::point::points_equal;
use super::{Clipper, RECORD_WORK, SWAP_WORK};

impl Clipper<'_> {
    /// `DefaultClipper.insertEdgeIntoAEL`: puts `edge` into the active edge
    /// list in the order of the current scanbeam, behind `start_edge` when
    /// the order allows it.
    pub(super) fn insert_edge_into_ael(
        &mut self,
        edge: usize,
        start_edge: Option<usize>,
    ) -> Option<()> {
        if self.active_edges.is_none() {
            self.edges[edge].prev_in_ael = None;
            self.edges[edge].next_in_ael = None;
            self.active_edges = Some(edge);
            return Some(());
        }
        if start_edge.is_none()
            && e2_inserts_before_e1(&self.edges[self.active_edges?], &self.edges[edge])
        {
            let head = self.active_edges?;
            self.edges[edge].prev_in_ael = None;
            self.edges[edge].next_in_ael = Some(head);
            self.edges[head].prev_in_ael = Some(edge);
            self.active_edges = Some(edge);
            return Some(());
        }
        let mut start = match start_edge {
            Some(start) => start,
            None => self.active_edges?,
        };
        while let Some(next) = self.edges[start].next_in_ael {
            self.step()?;
            if e2_inserts_before_e1(&self.edges[next], &self.edges[edge]) {
                break;
            }
            start = next;
        }
        self.edges[edge].next_in_ael = self.edges[start].next_in_ael;
        if let Some(next) = self.edges[start].next_in_ael {
            self.edges[next].prev_in_ael = Some(edge);
        }
        self.edges[edge].prev_in_ael = Some(start);
        self.edges[start].next_in_ael = Some(edge);
        Some(())
    }

    /// `DefaultClipper.deleteFromAEL`
    pub(super) fn delete_from_ael(&mut self, e: usize) {
        let ael_prev = self.edges[e].prev_in_ael;
        let ael_next = self.edges[e].next_in_ael;
        if ael_prev.is_none() && ael_next.is_none() && self.active_edges != Some(e) {
            return; // already deleted
        }
        match ael_prev {
            Some(prev) => self.edges[prev].next_in_ael = ael_next,
            None => self.active_edges = ael_next,
        }
        if let Some(next) = ael_next {
            self.edges[next].prev_in_ael = ael_prev;
        }
        self.edges[e].next_in_ael = None;
        self.edges[e].prev_in_ael = None;
    }

    /// `DefaultClipper.deleteFromSEL`
    pub(super) fn delete_from_sel(&mut self, e: usize) {
        let sel_prev = self.edges[e].prev_in_sel;
        let sel_next = self.edges[e].next_in_sel;
        if sel_prev.is_none() && sel_next.is_none() && self.sorted_edges != Some(e) {
            return; // already deleted
        }
        match sel_prev {
            Some(prev) => self.edges[prev].next_in_sel = sel_next,
            None => self.sorted_edges = sel_next,
        }
        if let Some(next) = sel_next {
            self.edges[next].prev_in_sel = sel_prev;
        }
        self.edges[e].next_in_sel = None;
        self.edges[e].prev_in_sel = None;
    }

    /// `DefaultClipper.addEdgeToSEL`: `edge` becomes the first of the sorted
    /// edge list.
    ///
    /// SEL pointers in PEdge are reused to build a list of horizontal edges.
    /// However, we don't need to worry about order with horizontal edge
    /// processing.
    pub(super) fn add_edge_to_sel(&mut self, edge: usize) -> Option<()> {
        self.charge(RECORD_WORK)?;
        if let Some(head) = self.sorted_edges {
            self.edges[edge].next_in_sel = Some(head);
            self.edges[edge].prev_in_sel = None;
            self.edges[head].prev_in_sel = Some(edge);
        } else {
            self.edges[edge].prev_in_sel = None;
            self.edges[edge].next_in_sel = None;
        }
        self.sorted_edges = Some(edge);
        Some(())
    }

    /// `DefaultClipper.copyAELToSEL`: the sorted edge list becomes a copy of
    /// the active edge list.
    pub(super) fn copy_ael_to_sel(&mut self) -> Option<()> {
        let mut e = self.active_edges;
        self.sorted_edges = e;
        while let Some(edge) = e {
            self.step()?;
            self.edges[edge].prev_in_sel = self.edges[edge].prev_in_ael;
            self.edges[edge].next_in_sel = self.edges[edge].next_in_ael;
            e = self.edges[edge].next_in_ael;
        }
        Some(())
    }

    /// `DefaultClipper.swapPositionsInAEL`: exchange two edges of the active
    /// edge list, keeping their neighbours. Edges not in the list are left
    /// alone.
    pub(super) fn swap_positions_in_ael(&mut self, edge1: usize, edge2: usize) -> Option<()> {
        // check that one or other edge hasn't already been removed from AEL ...
        if self.edges[edge1].next_in_ael == self.edges[edge1].prev_in_ael
            || self.edges[edge2].next_in_ael == self.edges[edge2].prev_in_ael
        {
            return Some(());
        }
        self.charge(SWAP_WORK)?;
        if self.edges[edge1].next_in_ael == Some(edge2) {
            let next = self.edges[edge2].next_in_ael;
            let prev = self.edges[edge1].prev_in_ael;
            if let Some(next) = next {
                self.edges[next].prev_in_ael = Some(edge1);
            }
            if let Some(prev) = prev {
                self.edges[prev].next_in_ael = Some(edge2);
            }
            self.edges[edge2].prev_in_ael = prev;
            self.edges[edge2].next_in_ael = Some(edge1);
            self.edges[edge1].prev_in_ael = Some(edge2);
            self.edges[edge1].next_in_ael = next;
        } else if self.edges[edge2].next_in_ael == Some(edge1) {
            let next = self.edges[edge1].next_in_ael;
            let prev = self.edges[edge2].prev_in_ael;
            if let Some(next) = next {
                self.edges[next].prev_in_ael = Some(edge2);
            }
            if let Some(prev) = prev {
                self.edges[prev].next_in_ael = Some(edge1);
            }
            self.edges[edge1].prev_in_ael = prev;
            self.edges[edge1].next_in_ael = Some(edge2);
            self.edges[edge2].prev_in_ael = Some(edge1);
            self.edges[edge2].next_in_ael = next;
        } else {
            let next = self.edges[edge1].next_in_ael;
            let prev = self.edges[edge1].prev_in_ael;
            self.edges[edge1].next_in_ael = self.edges[edge2].next_in_ael;
            if let Some(n) = self.edges[edge1].next_in_ael {
                self.edges[n].prev_in_ael = Some(edge1);
            }
            self.edges[edge1].prev_in_ael = self.edges[edge2].prev_in_ael;
            if let Some(p) = self.edges[edge1].prev_in_ael {
                self.edges[p].next_in_ael = Some(edge1);
            }
            self.edges[edge2].next_in_ael = next;
            if let Some(n) = self.edges[edge2].next_in_ael {
                self.edges[n].prev_in_ael = Some(edge2);
            }
            self.edges[edge2].prev_in_ael = prev;
            if let Some(p) = self.edges[edge2].prev_in_ael {
                self.edges[p].next_in_ael = Some(edge2);
            }
        }

        if self.edges[edge1].prev_in_ael.is_none() {
            self.active_edges = Some(edge1);
        } else if self.edges[edge2].prev_in_ael.is_none() {
            self.active_edges = Some(edge2);
        }
        Some(())
    }

    /// `DefaultClipper.swapPositionsInSEL`: the same exchange in the sorted
    /// edge list.
    pub(super) fn swap_positions_in_sel(&mut self, edge1: usize, edge2: usize) -> Option<()> {
        if self.edges[edge1].next_in_sel.is_none() && self.edges[edge1].prev_in_sel.is_none() {
            return Some(());
        }
        if self.edges[edge2].next_in_sel.is_none() && self.edges[edge2].prev_in_sel.is_none() {
            return Some(());
        }
        self.charge(SWAP_WORK)?;
        if self.edges[edge1].next_in_sel == Some(edge2) {
            let next = self.edges[edge2].next_in_sel;
            let prev = self.edges[edge1].prev_in_sel;
            if let Some(next) = next {
                self.edges[next].prev_in_sel = Some(edge1);
            }
            if let Some(prev) = prev {
                self.edges[prev].next_in_sel = Some(edge2);
            }
            self.edges[edge2].prev_in_sel = prev;
            self.edges[edge2].next_in_sel = Some(edge1);
            self.edges[edge1].prev_in_sel = Some(edge2);
            self.edges[edge1].next_in_sel = next;
        } else if self.edges[edge2].next_in_sel == Some(edge1) {
            let next = self.edges[edge1].next_in_sel;
            let prev = self.edges[edge2].prev_in_sel;
            if let Some(next) = next {
                self.edges[next].prev_in_sel = Some(edge2);
            }
            if let Some(prev) = prev {
                self.edges[prev].next_in_sel = Some(edge1);
            }
            self.edges[edge1].prev_in_sel = prev;
            self.edges[edge1].next_in_sel = Some(edge2);
            self.edges[edge2].prev_in_sel = Some(edge1);
            self.edges[edge2].next_in_sel = next;
        } else {
            let next = self.edges[edge1].next_in_sel;
            let prev = self.edges[edge1].prev_in_sel;
            self.edges[edge1].next_in_sel = self.edges[edge2].next_in_sel;
            if let Some(n) = self.edges[edge1].next_in_sel {
                self.edges[n].prev_in_sel = Some(edge1);
            }
            self.edges[edge1].prev_in_sel = self.edges[edge2].prev_in_sel;
            if let Some(p) = self.edges[edge1].prev_in_sel {
                self.edges[p].next_in_sel = Some(edge1);
            }
            self.edges[edge2].next_in_sel = next;
            if let Some(n) = self.edges[edge2].next_in_sel {
                self.edges[n].prev_in_sel = Some(edge2);
            }
            self.edges[edge2].prev_in_sel = prev;
            if let Some(p) = self.edges[edge2].prev_in_sel {
                self.edges[p].next_in_sel = Some(edge2);
            }
        }

        if self.edges[edge1].prev_in_sel.is_none() {
            self.sorted_edges = Some(edge1);
        } else if self.edges[edge2].prev_in_sel.is_none() {
            self.sorted_edges = Some(edge2);
        }
        Some(())
    }

    /// `DefaultClipper.updateEdgeIntoAEL`: the edge `e` has reached its top;
    /// the next edge of its bound takes its place in the active edge list and
    /// is returned.
    pub(super) fn update_edge_into_ael(&mut self, e: usize) -> Option<usize> {
        let next_in_lml = self.edges[e].next_in_lml?; // where the reference throws
        let ael_prev = self.edges[e].prev_in_ael;
        let ael_next = self.edges[e].next_in_ael;
        let out_idx = self.edges[e].out_idx;
        self.edges[next_in_lml].out_idx = out_idx;
        match ael_prev {
            Some(prev) => self.edges[prev].next_in_ael = Some(next_in_lml),
            None => self.active_edges = Some(next_in_lml),
        }
        if let Some(next) = ael_next {
            self.edges[next].prev_in_ael = Some(next_in_lml);
        }
        let (side, wind_delta, wind_cnt, wind_cnt2) = {
            let edge = &self.edges[e];
            (edge.side, edge.wind_delta, edge.wind_cnt, edge.wind_cnt2)
        };
        let promoted = &mut self.edges[next_in_lml];
        promoted.side = side;
        promoted.wind_delta = wind_delta;
        promoted.wind_cnt = wind_cnt;
        promoted.wind_cnt2 = wind_cnt2;
        promoted.cur = promoted.bot;
        promoted.prev_in_ael = ael_prev;
        promoted.next_in_ael = ael_next;
        if !self.edges[next_in_lml].is_horizontal() {
            let top_y = self.edges[next_in_lml].top.1;
            self.insert_scanbeam(top_y)?;
        }
        Some(next_in_lml)
    }

    /// `DefaultClipper.updateWindingCount`: the winding counts of `edge`
    /// from the edges of the same polygon before it in the active edge list,
    /// and from those of the other polygon in between. Both polygons fill
    /// even-odd.
    pub(super) fn update_winding_count(&mut self, edge: usize) -> Option<()> {
        let poly_type = self.edges[edge].poly_type;
        let mut e = self.edges[edge].prev_in_ael;
        // find the edge of the same polyType that immediately precedes 'edge' in AEL
        while let Some(prev) = e {
            self.step()?;
            if self.edges[prev].poly_type == poly_type {
                break;
            }
            e = self.edges[prev].prev_in_ael;
        }
        let mut e = match e {
            None => {
                self.edges[edge].wind_cnt = self.edges[edge].wind_delta;
                self.edges[edge].wind_cnt2 = 0;
                self.active_edges // ie get ready to calc WindCnt2
            }
            Some(prev) => {
                // EvenOdd filling ...
                self.edges[edge].wind_cnt = self.edges[edge].wind_delta;
                self.edges[edge].wind_cnt2 = self.edges[prev].wind_cnt2;
                self.edges[prev].next_in_ael // ie get ready to calc WindCnt2
            }
        };
        // update WindCnt2 ...
        // EvenOdd filling ...
        loop {
            self.step()?;
            let current = e?; // where the reference would dereference null
            if current == edge {
                break;
            }
            self.edges[edge].wind_cnt2 = if self.edges[edge].wind_cnt2 == 0 {
                1
            } else {
                0
            };
            e = self.edges[current].next_in_ael;
        }
        Some(())
    }

    /// `DefaultClipper.setHoleState`: the new output record `out_rec` is a
    /// hole when an odd number of output polygons lie to the left of `e`;
    /// the first of them contains it.
    pub(super) fn set_hole_state(&mut self, e: usize, out_rec: usize) -> Option<()> {
        let mut is_hole = false;
        let mut e2 = self.edges[e].prev_in_ael;
        while let Some(edge) = e2 {
            self.step()?;
            if self.edges[edge].out_idx >= 0 {
                is_hole = !is_hole;
                if self.poly_outs[out_rec].first_left.is_none() {
                    self.poly_outs[out_rec].first_left = Some(self.edges[edge].out_idx as usize);
                }
            }
            e2 = self.edges[edge].prev_in_ael;
        }
        if is_hole {
            self.poly_outs[out_rec].is_hole = true;
        }
        Some(())
    }

    /// `DefaultClipper.insertScanbeam`: the scanbeams keep descending `y`
    /// (the sweep starts at the top of the plane); a `y` that is in already
    /// is ignored.
    pub(super) fn insert_scanbeam(&mut self, y: f64) -> Option<()> {
        // The first scanbeam at or below `y` is where the reference stops
        // walking its list.
        let i = self
            .scanbeam
            .iter()
            .position(|&v| v <= y)
            .unwrap_or(self.scanbeam.len());
        self.charge(self.scanbeam.len() as u64 + 1)?;
        if self.scanbeam.get(i).is_none_or(|&v| v != y) {
            self.scanbeam.insert(i, y);
        }
        Some(())
    }

    /// `DefaultClipper.popScanbeam`
    pub(super) fn pop_scanbeam(&mut self) -> Option<f64> {
        self.scanbeam.pop_front()
    }

    /// `DefaultClipper.isParam1RightOfParam2`: whether `out_rec2` is one of
    /// the records that contain `out_rec0`.
    pub(super) fn is_param1_right_of_param2(
        &self,
        out_rec0: usize,
        out_rec2: usize,
    ) -> Option<bool> {
        let mut out_rec1 = Some(out_rec0);
        loop {
            self.step()?;
            out_rec1 = self.poly_outs[out_rec1?].first_left;
            match out_rec1 {
                Some(out_rec) if out_rec == out_rec2 => return Some(true),
                Some(_) => {}
                None => return Some(false),
            }
        }
    }

    /// `Edge.getMaximaPair`: the edge that shares the top of `e` and ends
    /// its bound there, if it is not alone in the active edge list.
    pub(super) fn maxima_pair(&self, e: usize) -> Option<usize> {
        let top = self.top(e);
        let next = self.next(e);
        let prev = self.prev(e);
        let mut result = None;
        if points_equal(self.top(next), top) && self.edges[next].next_in_lml.is_none() {
            result = Some(next);
        } else if points_equal(self.top(prev), top) && self.edges[prev].next_in_lml.is_none() {
            result = Some(prev);
        }
        if let Some(result) = result {
            if self.edges[result].next_in_ael == self.edges[result].prev_in_ael
                && !self.edges[result].is_horizontal()
            {
                return None;
            }
        }
        result
    }
}
