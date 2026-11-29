// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/DefaultClipper.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! After the joins: the duplicate and collinear points are removed and a
//! polygon that visits a vertex twice is split, so that the output polygons
//! are simple.

use super::point::{points_equal, slopes_equal3};
use super::{Clipper, Pt};

impl Clipper<'_> {
    /// `DefaultClipper.isPointInPolygon`: 0 when `pt` is outside the ring of
    /// `start_op`, +1 when inside, -1 when on its boundary.
    ///
    /// See "The Point in Polygon Problem for Arbitrary Polygons" by Hormann
    /// & Agathos.
    fn is_point_in_polygon(&self, pt: Pt, start_op: usize) -> Option<i32> {
        let mut result = 0;
        let mut op = start_op;
        let (ptx, pty) = pt;
        let (mut poly0x, mut poly0y) = self.pt(op);
        loop {
            self.step()?;
            op = self.next_pt(op);
            let (poly1x, poly1y) = self.pt(op);

            if poly1y == pty && (poly1x == ptx || poly0y == pty && (poly1x > ptx) == (poly0x < ptx))
            {
                return Some(-1);
            }
            if (poly0y < pty) != (poly1y < pty) && (poly0x >= ptx || poly1x > ptx) {
                if poly0x >= ptx && poly1x > ptx {
                    result = 1 - result;
                } else {
                    let d = (poly0x - ptx) * (poly1y - pty) - (poly1x - ptx) * (poly0y - pty);
                    if d == 0.0 {
                        return Some(-1);
                    }
                    if (d > 0.0) == (poly1y > poly0y) {
                        result = 1 - result;
                    }
                }
            }
            poly0x = poly1x;
            poly0y = poly1y;
            if op == start_op {
                break;
            }
        }
        Some(result)
    }

    /// `DefaultClipper.poly2ContainsPoly1`: whether the ring of `out_pt1` lies
    /// inside the ring of `out_pt2`. A point of `out_pt1` on the boundary
    /// counts for the next point.
    pub(super) fn poly2_contains_poly1(&self, out_pt1: usize, out_pt2: usize) -> Option<bool> {
        let mut op = out_pt1;
        loop {
            self.step()?;
            // nb: PointInPolygon returns 0 if false, +1 if true, -1 if pt on
            // polygon
            let res = self.is_point_in_polygon(self.pt(op), out_pt2)?;
            if res >= 0 {
                return Some(res > 0);
            }
            op = self.next_pt(op);
            if op == out_pt1 {
                break;
            }
        }
        Some(true)
    }

    /// `DefaultClipper.fixupOutPolygon`: removes duplicate points and
    /// simplifies consecutive parallel edges by removing the middle vertex
    /// (`PRESERVE_COLLINEAR` is not set). The record is dropped when fewer
    /// than three points remain.
    pub(super) fn fixup_out_polygon(&mut self, out_rec: usize, start: usize) -> Option<()> {
        let mut last_ok: Option<usize> = None;
        self.poly_outs[out_rec].bottom_pt = None;
        let mut pp = start;
        loop {
            self.step()?;
            let prev = self.prev_pt(pp);
            let next = self.next_pt(pp);
            if prev == pp || prev == next {
                self.poly_outs[out_rec].pts = None;
                return Some(());
            }
            // test for duplicate points and collinear edges ...
            if points_equal(self.pt(pp), self.pt(next))
                || points_equal(self.pt(pp), self.pt(prev))
                || slopes_equal3(self.pt(prev), self.pt(pp), self.pt(next))
            {
                last_ok = None;
                self.points[prev].next = next;
                self.points[next].prev = prev;
                pp = prev;
            } else if Some(pp) == last_ok {
                break;
            } else {
                if last_ok.is_none() {
                    last_ok = Some(pp);
                }
                pp = next;
            }
        }
        self.poly_outs[out_rec].pts = Some(pp);
        Some(())
    }

    /// `DefaultClipper.doSimplePolygons` (`STRICTLY_SIMPLE`): split every
    /// output polygon at a vertex it visits twice into two simple polygons.
    pub(super) fn do_simple_polygons(&mut self) -> Option<()> {
        let mut i = 0;
        while i < self.poly_outs.len() {
            self.step()?;
            let outrec = i;
            i += 1;
            if self.poly_outs[outrec].pts.is_none() {
                continue;
            }
            let mut op = self.poly_outs[outrec].pts?;
            // for each Pt in Polygon until duplicate found do ...
            loop {
                self.step()?;
                let mut op2 = self.next_pt(op);
                while Some(op2) != self.poly_outs[outrec].pts {
                    self.step()?;
                    if points_equal(self.pt(op), self.pt(op2))
                        && self.next_pt(op2) != op
                        && self.prev_pt(op2) != op
                    {
                        // split the polygon into two ...
                        let op3 = self.prev_pt(op);
                        let op4 = self.prev_pt(op2);
                        self.points[op].prev = op4;
                        self.points[op4].next = op;
                        self.points[op2].prev = op3;
                        self.points[op3].next = op2;

                        self.poly_outs[outrec].pts = Some(op);
                        let outrec2 = self.create_out_rec()?;
                        self.poly_outs[outrec2].pts = Some(op2);
                        // (the FirstLeft pointers of a PolyTree are not kept)
                        if self.poly2_contains_poly1(op2, op)? {
                            // OutRec2 is contained by OutRec1 ...
                            self.poly_outs[outrec2].is_hole = !self.poly_outs[outrec].is_hole;
                            self.poly_outs[outrec2].first_left = Some(outrec);
                        } else if self.poly2_contains_poly1(op, op2)? {
                            // OutRec1 is contained by OutRec2 ...
                            self.poly_outs[outrec2].is_hole = self.poly_outs[outrec].is_hole;
                            self.poly_outs[outrec].is_hole = !self.poly_outs[outrec2].is_hole;
                            self.poly_outs[outrec2].first_left = self.poly_outs[outrec].first_left;
                            self.poly_outs[outrec].first_left = Some(outrec2);
                        } else {
                            // the 2 polygons are separate ...
                            self.poly_outs[outrec2].is_hole = self.poly_outs[outrec].is_hole;
                            self.poly_outs[outrec2].first_left = self.poly_outs[outrec].first_left;
                        }
                        op2 = op; // ie get ready for the next iteration
                    }
                    op2 = self.next_pt(op2);
                }
                op = self.next_pt(op);
                if Some(op) == self.poly_outs[outrec].pts {
                    break;
                }
            }
        }
        Some(())
    }
}
