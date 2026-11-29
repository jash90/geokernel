// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/OutPt.java
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/OutRec.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The output polygons: their records and the rings of their points.

use super::point::{delta_x, points_equal};
use super::{Clipper, Pt, OUT_PT_WORK};

/// `Clipper.OutPt`: a vertex of an output polygon. The vertices of one
/// polygon form a ring through `next` and `prev`.
#[derive(Clone, Copy)]
pub(super) struct OutPt {
    /// The index of the output record the point belonged to when it was
    /// made or last relabelled.
    pub idx: usize,
    pub pt: Pt,
    pub next: usize,
    pub prev: usize,
}

/// `Clipper.OutRec`: an output polygon, or a fragment of one before the
/// joins.
#[derive(Clone, Copy)]
pub(super) struct OutRec {
    /// Its own index, or that of the record it was merged into.
    pub idx: usize,
    pub is_hole: bool,
    /// The output record that contains this one (see the comments in
    /// clipper.pas).
    pub first_left: Option<usize>,
    /// Its left-most point, `None` once the record was merged into another.
    pub pts: Option<usize>,
    /// The cached lowest point, as far as it was looked up.
    pub bottom_pt: Option<usize>,
}

impl OutRec {
    pub(super) fn new(idx: usize) -> Self {
        Self {
            idx,
            is_hole: false,
            first_left: None,
            pts: None,
            bottom_pt: None,
        }
    }
}

impl Clipper<'_> {
    /// `OutRec.area`: the signed area of the ring, positive when it runs
    /// counter-clockwise in the plane.
    pub(super) fn out_rec_area(&self, out_rec: usize) -> Option<f64> {
        let Some(pts) = self.poly_outs[out_rec].pts else {
            return Some(0.0);
        };
        let mut a = 0.0;
        let mut op = pts;
        loop {
            self.step()?;
            let prev = self.prev_pt(op);
            a += (self.pt(prev).0 + self.pt(op).0) * (self.pt(prev).1 - self.pt(op).1);
            op = self.next_pt(op);
            if op == pts {
                break;
            }
        }
        Some(a * 0.5)
    }

    /// `OutPt.reversePolyPtLinks`: reverse the ring of the point `start`.
    pub(super) fn reverse_poly_pt_links(&mut self, start: usize) -> Option<()> {
        let mut pp1 = start;
        loop {
            self.step()?;
            let pp2 = self.next_pt(pp1);
            self.points[pp1].next = self.prev_pt(pp1);
            self.points[pp1].prev = pp2;
            pp1 = pp2;
            if pp1 == start {
                break;
            }
        }
        Some(())
    }

    /// `OutPt.getPointCount`: the number of points in the ring of `start`.
    pub(super) fn point_count(&self, start: usize) -> Option<usize> {
        let mut result = 0;
        let mut p = start;
        loop {
            self.step()?;
            result += 1;
            p = self.next_pt(p);
            if p == start {
                break;
            }
        }
        Some(result)
    }

    /// `OutPt.duplicate`: a new point at the position of `op`, with its
    /// record index, inserted after or before it.
    pub(super) fn duplicate(&mut self, op: usize, insert_after: bool) -> Option<usize> {
        self.charge(OUT_PT_WORK)?;
        let result = self.points.len();
        let point = self.points[op];
        self.points.push(OutPt {
            idx: point.idx,
            pt: point.pt,
            next: 0,
            prev: 0,
        });
        if insert_after {
            self.points[result].next = point.next;
            self.points[result].prev = op;
            self.points[point.next].prev = result;
            self.points[op].next = result;
        } else {
            self.points[result].prev = point.prev;
            self.points[result].next = op;
            self.points[point.prev].next = result;
            self.points[op].prev = result;
        }
        Some(result)
    }

    /// `OutPt.isFirstBottomPt`: whether the first of two points at the same
    /// lowest position starts the flatter turn.
    fn is_first_bottom_pt(&self, btm_pt1: usize, btm_pt2: usize) -> Option<bool> {
        let mut p = self.prev_pt(btm_pt1);
        while points_equal(self.pt(p), self.pt(btm_pt1)) && p != btm_pt1 {
            self.step()?;
            p = self.prev_pt(p);
        }
        let dx1p = delta_x(self.pt(btm_pt1), self.pt(p)).abs();
        p = self.next_pt(btm_pt1);
        while points_equal(self.pt(p), self.pt(btm_pt1)) && p != btm_pt1 {
            self.step()?;
            p = self.next_pt(p);
        }
        let dx1n = delta_x(self.pt(btm_pt1), self.pt(p)).abs();

        p = self.prev_pt(btm_pt2);
        while points_equal(self.pt(p), self.pt(btm_pt2)) && p != btm_pt2 {
            self.step()?;
            p = self.prev_pt(p);
        }
        let dx2p = delta_x(self.pt(btm_pt2), self.pt(p)).abs();
        // The reference compares the points with `p.equals(btmPt2)` here,
        // where the other loops negate it, so this one steps only through a
        // ring of a single point.
        p = self.next_pt(btm_pt2);
        while points_equal(self.pt(p), self.pt(btm_pt2)) && p == btm_pt2 {
            self.step()?;
            p = self.next_pt(p);
        }
        let dx2n = delta_x(self.pt(btm_pt2), self.pt(p)).abs();
        Some(dx1p >= dx2p && dx1p >= dx2n || dx1n >= dx2p && dx1n >= dx2n)
    }

    /// `OutPt.getBottomPt`: the point of the ring of `start` with the
    /// greatest `y` and, among those, the least `x`; where that position is
    /// duplicated, the point that starts the flatter turn.
    pub(super) fn get_bottom_pt(&self, start: usize) -> Option<usize> {
        let mut dups: Option<usize> = None;
        let mut p = self.next_pt(start);
        let mut pp = start;
        while p != pp {
            self.step()?;
            if self.pt(p).1 > self.pt(pp).1 {
                pp = p;
                dups = None;
            } else if self.pt(p).1 == self.pt(pp).1 && self.pt(p).0 <= self.pt(pp).0 {
                if self.pt(p).0 < self.pt(pp).0 {
                    dups = None;
                    pp = p;
                } else if self.next_pt(p) != pp && self.prev_pt(p) != pp {
                    dups = Some(p);
                }
            }
            p = self.next_pt(p);
        }
        if let Some(mut dups) = dups {
            // there appears to be at least 2 vertices at bottomPt so ...
            while dups != p {
                self.step()?;
                if !self.is_first_bottom_pt(p, dups)? {
                    pp = dups;
                }
                dups = self.next_pt(dups);
                while !points_equal(self.pt(dups), self.pt(pp)) {
                    self.step()?;
                    dups = self.next_pt(dups);
                }
            }
        }
        Some(pp)
    }

    /// `OutPt.getLowerMostRec`: the record whose hole state is the right one
    /// for joining `out_rec1` and `out_rec2`.
    pub(super) fn get_lower_most_rec(&mut self, out_rec1: usize, out_rec2: usize) -> Option<usize> {
        // work out which polygon fragment has the correct hole state ...
        if self.poly_outs[out_rec1].bottom_pt.is_none() {
            let bottom = self.get_bottom_pt(self.poly_outs[out_rec1].pts?)?;
            self.poly_outs[out_rec1].bottom_pt = Some(bottom);
        }
        if self.poly_outs[out_rec2].bottom_pt.is_none() {
            let bottom = self.get_bottom_pt(self.poly_outs[out_rec2].pts?)?;
            self.poly_outs[out_rec2].bottom_pt = Some(bottom);
        }
        let b_pt1 = self.poly_outs[out_rec1].bottom_pt?;
        let b_pt2 = self.poly_outs[out_rec2].bottom_pt?;
        let (p1, p2) = (self.pt(b_pt1), self.pt(b_pt2));
        if p1.1 > p2.1 {
            Some(out_rec1)
        } else if p1.1 < p2.1 {
            Some(out_rec2)
        } else if p1.0 < p2.0 {
            Some(out_rec1)
        } else if p1.0 > p2.0 || self.next_pt(b_pt1) == b_pt1 {
            Some(out_rec2)
        } else if self.next_pt(b_pt2) == b_pt2 || self.is_first_bottom_pt(b_pt1, b_pt2)? {
            Some(out_rec1)
        } else {
            Some(out_rec2)
        }
    }

    /// `DefaultClipper.updateOutPtIdxs`: the points of `outrec` get its index.
    pub(super) fn update_out_pt_idxs(&mut self, outrec: usize) -> Option<()> {
        let pts = self.poly_outs[outrec].pts?;
        let idx = self.poly_outs[outrec].idx;
        let mut op = pts;
        loop {
            self.step()?;
            self.points[op].idx = idx;
            op = self.prev_pt(op);
            if op == pts {
                break;
            }
        }
        Some(())
    }
}
