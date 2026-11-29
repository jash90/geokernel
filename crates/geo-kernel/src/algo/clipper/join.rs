// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/DefaultClipper.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! After the sweep: the joins of the polygons that share an edge or touch.

use super::point::{points_equal, slopes_equal3};
use super::{get_overlap, Clipper, Direction, Join, Pt};

impl Clipper<'_> {
    /// `DefaultClipper.joinCommonEdges`: join the polygons that share an
    /// edge, and split a polygon that touches itself into two.
    pub(super) fn join_common_edges(&mut self) -> Option<()> {
        for i in 0..self.joins.len() {
            self.step()?;
            let mut join = self.joins[i];

            let out_rec1 = self.get_out_rec(self.points[join.out_pt1].idx)?;
            let out_rec2 = self.get_out_rec(self.points[join.out_pt2].idx)?;

            if self.poly_outs[out_rec1].pts.is_none() || self.poly_outs[out_rec2].pts.is_none() {
                continue;
            }

            // get the polygon fragment with the correct hole state (FirstLeft)
            // before calling JoinPoints() ...
            let hole_state_rec = if out_rec1 == out_rec2 {
                out_rec1
            } else if self.is_param1_right_of_param2(out_rec1, out_rec2)? {
                out_rec2
            } else if self.is_param1_right_of_param2(out_rec2, out_rec1)? {
                out_rec1
            } else {
                self.get_lower_most_rec(out_rec1, out_rec2)?
            };

            if !self.join_points(&mut join, out_rec1, out_rec2)? {
                continue;
            }

            if out_rec1 == out_rec2 {
                // instead of joining two polygons, we've just created a new one
                // by splitting one polygon into two.
                self.poly_outs[out_rec1].pts = Some(join.out_pt1);
                self.poly_outs[out_rec1].bottom_pt = None;
                let out_rec2 = self.create_out_rec()?;
                self.poly_outs[out_rec2].pts = Some(join.out_pt2);
                self.update_out_pt_idxs(out_rec2)?;

                // (the FirstLeft pointers of a PolyTree are not kept)

                let (pts1, pts2) = (join.out_pt1, join.out_pt2);
                if self.poly2_contains_poly1(pts2, pts1)? {
                    // outRec2 is contained by outRec1 ...
                    self.poly_outs[out_rec2].is_hole = !self.poly_outs[out_rec1].is_hole;
                    self.poly_outs[out_rec2].first_left = Some(out_rec1);

                    // (the solution is not reversed)
                    if self.poly_outs[out_rec2].is_hole == (self.out_rec_area(out_rec2)? > 0.0) {
                        self.reverse_poly_pt_links(pts2)?;
                    }
                } else if self.poly2_contains_poly1(pts1, pts2)? {
                    // outRec1 is contained by outRec2 ...
                    self.poly_outs[out_rec2].is_hole = self.poly_outs[out_rec1].is_hole;
                    self.poly_outs[out_rec1].is_hole = !self.poly_outs[out_rec2].is_hole;
                    self.poly_outs[out_rec2].first_left = self.poly_outs[out_rec1].first_left;
                    self.poly_outs[out_rec1].first_left = Some(out_rec2);

                    if self.poly_outs[out_rec1].is_hole == (self.out_rec_area(out_rec1)? > 0.0) {
                        self.reverse_poly_pt_links(pts1)?;
                    }
                } else {
                    // the 2 polygons are completely separate ...
                    self.poly_outs[out_rec2].is_hole = self.poly_outs[out_rec1].is_hole;
                    self.poly_outs[out_rec2].first_left = self.poly_outs[out_rec1].first_left;
                }
            } else {
                // joined 2 polygons together ...

                self.poly_outs[out_rec2].pts = None;
                self.poly_outs[out_rec2].bottom_pt = None;
                self.poly_outs[out_rec2].idx = self.poly_outs[out_rec1].idx;

                self.poly_outs[out_rec1].is_hole = self.poly_outs[hole_state_rec].is_hole;
                if hole_state_rec == out_rec2 {
                    self.poly_outs[out_rec1].first_left = self.poly_outs[out_rec2].first_left;
                }
                self.poly_outs[out_rec2].first_left = Some(out_rec1);
            }
        }
        Some(())
    }

    /// `DefaultClipper.joinPoints`: join the rings of the two points of `j`
    /// where they share the edge up to `j.off_pt`. On success `j` holds the
    /// two points the rings end with now.
    fn join_points(&mut self, j: &mut Join, out_rec1: usize, out_rec2: usize) -> Option<bool> {
        let mut op1 = j.out_pt1;
        let mut op2 = j.out_pt2;

        // There are 3 kinds of joins for output polygons ...
        // 1. Horizontal joins where Join.OutPt1 & Join.OutPt2 are a vertices
        // anywhere along (horizontal) collinear edges (& Join.OffPt is on the
        // same horizontal).
        // 2. Non-horizontal joins where Join.OutPt1 & Join.OutPt2 are at the
        // same location at the Bottom of the overlapping segment (&
        // Join.OffPt is above).
        // 3. StrictlySimple joins where edges touch but are not collinear and
        // where Join.OutPt1, Join.OutPt2 & Join.OffPt all share the same
        // point.
        let is_horizontal = self.pt(j.out_pt1).1 == j.off_pt.1;

        if is_horizontal
            && points_equal(j.off_pt, self.pt(j.out_pt1))
            && points_equal(j.off_pt, self.pt(j.out_pt2))
        {
            // Strictly Simple join ...
            if out_rec1 != out_rec2 {
                return Some(false);
            }
            let mut op1b = self.next_pt(op1);
            while op1b != op1 && points_equal(self.pt(op1b), j.off_pt) {
                self.step()?;
                op1b = self.next_pt(op1b);
            }
            let reverse1 = self.pt(op1b).1 > j.off_pt.1;
            let mut op2b = self.next_pt(op2);
            while op2b != op2 && points_equal(self.pt(op2b), j.off_pt) {
                self.step()?;
                op2b = self.next_pt(op2b);
            }
            let reverse2 = self.pt(op2b).1 > j.off_pt.1;
            if reverse1 == reverse2 {
                return Some(false);
            }
            let (op1b, op2b) = if reverse1 {
                (self.duplicate(op1, false)?, self.duplicate(op2, true)?)
            } else {
                (self.duplicate(op1, true)?, self.duplicate(op2, false)?)
            };
            if reverse1 {
                self.points[op1].prev = op2;
                self.points[op2].next = op1;
                self.points[op1b].next = op2b;
                self.points[op2b].prev = op1b;
            } else {
                self.points[op1].next = op2;
                self.points[op2].prev = op1;
                self.points[op1b].prev = op2b;
                self.points[op2b].next = op1b;
            }
            j.out_pt1 = op1;
            j.out_pt2 = op1b;
            return Some(true);
        } else if is_horizontal {
            // treat horizontal joins differently to non-horizontal joins since
            // with them we're not yet sure where the overlapping is. OutPt1.Pt &
            // OutPt2.Pt may be anywhere along the horizontal edge.
            let mut op1b = op1;
            while self.pt(self.prev_pt(op1)).1 == self.pt(op1).1
                && self.prev_pt(op1) != op1b
                && self.prev_pt(op1) != op2
            {
                self.step()?;
                op1 = self.prev_pt(op1);
            }
            while self.pt(self.next_pt(op1b)).1 == self.pt(op1b).1
                && self.next_pt(op1b) != op1
                && self.next_pt(op1b) != op2
            {
                self.step()?;
                op1b = self.next_pt(op1b);
            }
            if self.next_pt(op1b) == op1 || self.next_pt(op1b) == op2 {
                return Some(false);
            } // a flat 'polygon'

            let mut op2b = op2;
            while self.pt(self.prev_pt(op2)).1 == self.pt(op2).1
                && self.prev_pt(op2) != op2b
                && self.prev_pt(op2) != op1b
            {
                self.step()?;
                op2 = self.prev_pt(op2);
            }
            while self.pt(self.next_pt(op2b)).1 == self.pt(op2b).1
                && self.next_pt(op2b) != op2
                && self.next_pt(op2b) != op1
            {
                self.step()?;
                op2b = self.next_pt(op2b);
            }
            if self.next_pt(op2b) == op2 || self.next_pt(op2b) == op1 {
                return Some(false);
            } // a flat 'polygon'

            // Op1 -. Op1b & Op2 -. Op2b are the extremities of the horizontal
            // edges
            let Some((left, right)) = get_overlap(
                self.pt(op1).0,
                self.pt(op1b).0,
                self.pt(op2).0,
                self.pt(op2b).0,
            ) else {
                return Some(false);
            };

            // DiscardLeftSide: when overlapping edges are joined, a spike will
            // created which needs to be cleaned up. However, we don't want Op1
            // or Op2 caught up on the discard Side as either may still be
            // needed for other joins ...
            let (pt, discard_left_side) = if self.pt(op1).0 >= left && self.pt(op1).0 <= right {
                (self.pt(op1), self.pt(op1).0 > self.pt(op1b).0)
            } else if self.pt(op2).0 >= left && self.pt(op2).0 <= right {
                (self.pt(op2), self.pt(op2).0 > self.pt(op2b).0)
            } else if self.pt(op1b).0 >= left && self.pt(op1b).0 <= right {
                (self.pt(op1b), self.pt(op1b).0 > self.pt(op1).0)
            } else {
                (self.pt(op2b), self.pt(op2b).0 > self.pt(op2).0)
            };
            j.out_pt1 = op1;
            j.out_pt2 = op2;
            return self.join_horz((op1, op1b), (op2, op2b), pt, discard_left_side);
        }
        // nb: For non-horizontal joins ...
        // 1. Jr.OutPt1.getPt().getY() == Jr.OutPt2.getPt().getY()
        // 2. Jr.OutPt1.Pt > Jr.OffPt.getY()

        // make sure the polygons are correctly oriented ...
        let mut op1b = self.next_pt(op1);
        while points_equal(self.pt(op1b), self.pt(op1)) && op1b != op1 {
            self.step()?;
            op1b = self.next_pt(op1b);
        }
        let reverse1 = self.pt(op1b).1 > self.pt(op1).1
            || !slopes_equal3(self.pt(op1), self.pt(op1b), j.off_pt);
        if reverse1 {
            op1b = self.prev_pt(op1);
            while points_equal(self.pt(op1b), self.pt(op1)) && op1b != op1 {
                self.step()?;
                op1b = self.prev_pt(op1b);
            }
            if self.pt(op1b).1 > self.pt(op1).1
                || !slopes_equal3(self.pt(op1), self.pt(op1b), j.off_pt)
            {
                return Some(false);
            }
        }

        let mut op2b = self.next_pt(op2);
        while points_equal(self.pt(op2b), self.pt(op2)) && op2b != op2 {
            self.step()?;
            op2b = self.next_pt(op2b);
        }
        let reverse2 = self.pt(op2b).1 > self.pt(op2).1
            || !slopes_equal3(self.pt(op2), self.pt(op2b), j.off_pt);
        if reverse2 {
            op2b = self.prev_pt(op2);
            while points_equal(self.pt(op2b), self.pt(op2)) && op2b != op2 {
                self.step()?;
                op2b = self.prev_pt(op2b);
            }
            if self.pt(op2b).1 > self.pt(op2).1
                || !slopes_equal3(self.pt(op2), self.pt(op2b), j.off_pt)
            {
                return Some(false);
            }
        }

        if op1b == op1
            || op2b == op2
            || op1b == op2b
            || out_rec1 == out_rec2 && reverse1 == reverse2
        {
            return Some(false);
        }

        let (op1b, op2b) = if reverse1 {
            (self.duplicate(op1, false)?, self.duplicate(op2, true)?)
        } else {
            (self.duplicate(op1, true)?, self.duplicate(op2, false)?)
        };
        if reverse1 {
            self.points[op1].prev = op2;
            self.points[op2].next = op1;
            self.points[op1b].next = op2b;
            self.points[op2b].prev = op1b;
        } else {
            self.points[op1].next = op2;
            self.points[op2].prev = op1;
            self.points[op1b].prev = op2b;
            self.points[op2b].next = op1b;
        }
        j.out_pt1 = op1;
        j.out_pt2 = op1b;
        Some(true)
    }

    /// `DefaultClipper.joinHorz`: join the horizontal edges `start` and `end`
    /// (each its two end points) at `pt`, dropping the side of the spike that
    /// `discard_left` names.
    fn join_horz(
        &mut self,
        start: (usize, usize),
        end: (usize, usize),
        pt: Pt,
        discard_left: bool,
    ) -> Option<bool> {
        let dir1 = if self.pt(start.0).0 > self.pt(start.1).0 {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        };
        let dir2 = if self.pt(end.0).0 > self.pt(end.1).0 {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        };
        if dir1 == dir2 {
            return Some(false);
        }

        // When DiscardLeft, we want Op1b to be on the Left of Op1, otherwise we
        // want Op1b to be on the Right. (And likewise with Op2 and Op2b.)
        // So, to facilitate this while inserting Op1b and Op2b ...
        // when DiscardLeft, make sure we're AT or RIGHT of Pt before adding
        // Op1b, otherwise make sure we're AT or LEFT of Pt. (Likewise with Op2b.)
        let (op1, op1b) = self.join_horz_side(start, dir1, pt, discard_left)?;
        let (op2, op2b) = self.join_horz_side(end, dir2, pt, discard_left)?;

        let is_left_to_right = dir1 == Direction::LeftToRight;
        if is_left_to_right == discard_left {
            self.points[op1].prev = op2;
            self.points[op2].next = op1;
            self.points[op1b].next = op2b;
            self.points[op2b].prev = op1b;
        } else {
            self.points[op1].next = op2;
            self.points[op2].prev = op1;
            self.points[op1b].prev = op2b;
            self.points[op2b].next = op1b;
        }
        Some(true)
    }

    /// One side of `joinHorz`: move the first point of the horizontal edge
    /// `(op, opb)` along the edge up to `pt`, and split the edge there into
    /// the two points returned, the new one before `op` when `discard_left`
    /// for a left-to-right edge (mirrored for the other direction).
    fn join_horz_side(
        &mut self,
        side: (usize, usize),
        dir: Direction,
        pt: Pt,
        discard_left: bool,
    ) -> Option<(usize, usize)> {
        let mut op = side.0;
        let mut opb;
        if dir == Direction::LeftToRight {
            while self.pt(self.next_pt(op)).0 <= pt.0
                && self.pt(self.next_pt(op)).0 >= self.pt(op).0
                && self.pt(self.next_pt(op)).1 == pt.1
            {
                self.step()?;
                op = self.next_pt(op);
            }
            if discard_left && self.pt(op).0 != pt.0 {
                op = self.next_pt(op);
            }
            opb = self.duplicate(op, !discard_left)?;
            if !points_equal(self.pt(opb), pt) {
                op = opb;
                self.points[op].pt = pt;
                opb = self.duplicate(op, !discard_left)?;
            }
        } else {
            while self.pt(self.next_pt(op)).0 >= pt.0
                && self.pt(self.next_pt(op)).0 <= self.pt(op).0
                && self.pt(self.next_pt(op)).1 == pt.1
            {
                self.step()?;
                op = self.next_pt(op);
            }
            if !discard_left && self.pt(op).0 != pt.0 {
                op = self.next_pt(op);
            }
            opb = self.duplicate(op, discard_left)?;
            if !points_equal(self.pt(opb), pt) {
                op = opb;
                self.points[op].pt = pt;
                opb = self.duplicate(op, discard_left)?;
            }
        }
        Some((op, opb))
    }
}
