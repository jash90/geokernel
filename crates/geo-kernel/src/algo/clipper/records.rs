// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/DefaultClipper.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The output records of the sweep: where edges that contribute get their
//! output points, how two edges meet, and how a local minimum starts.

use super::edge::slopes_equal;
use super::out::OutPt;
use super::point::points_equal;
use super::{
    horz_segments_overlap, ClipType, Clipper, PolyType, Pt, Side, INTERSECTION_WORK, OUT_PT_WORK,
    UNASSIGNED,
};

impl Clipper<'_> {
    /// The output record that uses the edge: `polyOuts.get(e.outIdx)`.
    fn edge_out_rec(&self, e: usize) -> Option<usize> {
        let idx = self.edges[e].out_idx as usize;
        self.poly_outs.get(idx)?;
        Some(idx)
    }

    /// `DefaultClipper.addOutPt`: the output point of the edge `e` at `pt`.
    /// The one that is already there when the edge's side has it, else a new
    /// one: in front (the left-most point) for the left side of a polygon,
    /// at the back for the right side.
    pub(super) fn add_out_pt(&mut self, e: usize, pt: Pt) -> Option<usize> {
        let to_front = self.edges[e].side == Side::Left;
        if self.edges[e].out_idx < 0 {
            let out_rec = self.create_out_rec()?;
            let new_op = self.points.len();
            self.charge(OUT_PT_WORK)?;
            self.points.push(OutPt {
                idx: self.poly_outs[out_rec].idx,
                pt,
                next: new_op,
                prev: new_op,
            });
            self.poly_outs[out_rec].pts = Some(new_op);
            self.set_hole_state(e, out_rec)?;
            self.edges[e].out_idx = self.poly_outs[out_rec].idx as i32; // nb: do this after SetZ !
            return Some(new_op);
        }
        let out_rec = self.edge_out_rec(e)?;
        // OutRec.Pts is the 'Left-most' point & OutRec.Pts.Prev is the 'Right-most'
        let op = self.poly_outs[out_rec].pts?;
        let op_prev = self.prev_pt(op);
        if to_front && points_equal(pt, self.pt(op)) {
            return Some(op);
        }
        if !to_front && points_equal(pt, self.pt(op_prev)) {
            return Some(op_prev);
        }

        let new_op = self.points.len();
        self.charge(OUT_PT_WORK)?;
        self.points.push(OutPt {
            idx: self.poly_outs[out_rec].idx,
            pt,
            next: op,
            prev: op_prev,
        });
        self.points[op_prev].next = new_op;
        self.points[op].prev = new_op;
        if to_front {
            self.poly_outs[out_rec].pts = Some(new_op);
        }
        Some(new_op)
    }

    /// `DefaultClipper.addLocalMaxPoly`: two edges meet at the top `pt` of a
    /// bound; the polygons they belong to are joined.
    pub(super) fn add_local_max_poly(&mut self, e1: usize, e2: usize, pt: Pt) -> Option<()> {
        self.add_out_pt(e1, pt)?;
        // (an edge with windDelta 0 belongs to an open path)
        if self.edges[e1].out_idx == self.edges[e2].out_idx {
            self.edges[e1].out_idx = UNASSIGNED;
            self.edges[e2].out_idx = UNASSIGNED;
        } else if self.edges[e1].out_idx < self.edges[e2].out_idx {
            self.append_polygon(e1, e2)?;
        } else {
            self.append_polygon(e2, e1)?;
        }
        Some(())
    }

    /// `DefaultClipper.addLocalMinPoly`: two edges start a bound at the
    /// minimum `pt`; the left one in the scanbeam gets the output point, and
    /// when an edge before it has the same top, they are joined later.
    pub(super) fn add_local_min_poly(&mut self, e1: usize, e2: usize, pt: Pt) -> Option<usize> {
        // The first edge gets the output point and becomes the left side of
        // the polygon, the second one the right side.
        let (first, second) = if self.edges[e2].is_horizontal() || self.dx(e1) > self.dx(e2) {
            (e1, e2)
        } else {
            (e2, e1)
        };
        let result = self.add_out_pt(first, pt)?;
        self.edges[second].out_idx = self.edges[first].out_idx;
        self.edges[first].side = Side::Left;
        self.edges[second].side = Side::Right;
        let e = first;
        let prev_e = if self.edges[e].prev_in_ael == Some(second) {
            self.edges[second].prev_in_ael
        } else {
            self.edges[e].prev_in_ael
        };

        if let Some(prev_e) = prev_e {
            if self.edges[prev_e].out_idx >= 0
                && self.edges[prev_e].top_x(pt.1) == self.edges[e].top_x(pt.1)
                && slopes_equal(&self.edges[e], &self.edges[prev_e])
            {
                let out_pt = self.add_out_pt(prev_e, pt)?;
                let top = self.top(e);
                self.add_join(result, out_pt, top)?;
            }
        }
        Some(result)
    }

    /// `DefaultClipper.appendPolygon`: join the output polygon of `e2` onto
    /// the one of `e1` and delete the pointers to `e2`.
    fn append_polygon(&mut self, e1: usize, e2: usize) -> Option<()> {
        // get the start and ends of both output polygons ...
        let out_rec1 = self.edge_out_rec(e1)?;
        let out_rec2 = self.edge_out_rec(e2)?;

        let hole_state_rec = if self.is_param1_right_of_param2(out_rec1, out_rec2)? {
            out_rec2
        } else if self.is_param1_right_of_param2(out_rec2, out_rec1)? {
            out_rec1
        } else {
            self.get_lower_most_rec(out_rec1, out_rec2)?
        };

        let p1_lft = self.poly_outs[out_rec1].pts?;
        let p1_rt = self.prev_pt(p1_lft);
        let p2_lft = self.poly_outs[out_rec2].pts?;
        let p2_rt = self.prev_pt(p2_lft);

        // join e2 poly onto e1 poly and delete pointers to e2 ...
        let side = if self.edges[e1].side == Side::Left {
            if self.edges[e2].side == Side::Left {
                // z y x a b c
                self.reverse_poly_pt_links(p2_lft)?;
                self.points[p2_lft].next = p1_lft;
                self.points[p1_lft].prev = p2_lft;
                self.points[p1_rt].next = p2_rt;
                self.points[p2_rt].prev = p1_rt;
                self.poly_outs[out_rec1].pts = Some(p2_rt);
            } else {
                // x y z a b c
                self.points[p2_rt].next = p1_lft;
                self.points[p1_lft].prev = p2_rt;
                self.points[p2_lft].prev = p1_rt;
                self.points[p1_rt].next = p2_lft;
                self.poly_outs[out_rec1].pts = Some(p2_lft);
            }
            Side::Left
        } else {
            if self.edges[e2].side == Side::Right {
                // a b c z y x
                self.reverse_poly_pt_links(p2_lft)?;
                self.points[p1_rt].next = p2_rt;
                self.points[p2_rt].prev = p1_rt;
                self.points[p2_lft].next = p1_lft;
                self.points[p1_lft].prev = p2_lft;
            } else {
                // a b c x y z
                self.points[p1_rt].next = p2_lft;
                self.points[p2_lft].prev = p1_rt;
                self.points[p1_lft].prev = p2_rt;
                self.points[p2_rt].next = p1_lft;
            }
            Side::Right
        };
        self.poly_outs[out_rec1].bottom_pt = None;
        if hole_state_rec == out_rec2 {
            if self.poly_outs[out_rec2].first_left != Some(out_rec1) {
                self.poly_outs[out_rec1].first_left = self.poly_outs[out_rec2].first_left;
            }
            self.poly_outs[out_rec1].is_hole = self.poly_outs[out_rec2].is_hole;
        }
        self.poly_outs[out_rec2].pts = None;
        self.poly_outs[out_rec2].bottom_pt = None;

        self.poly_outs[out_rec2].first_left = Some(out_rec1);

        let ok_idx = self.edges[e1].out_idx;
        let obsolete_idx = self.edges[e2].out_idx;

        self.edges[e1].out_idx = UNASSIGNED; // nb: safe because we only get here via AddLocalMaxPoly
        self.edges[e2].out_idx = UNASSIGNED;

        let mut e = self.active_edges;
        while let Some(edge) = e {
            self.step()?;
            if self.edges[edge].out_idx == obsolete_idx {
                self.edges[edge].out_idx = ok_idx;
                self.edges[edge].side = side;
                break;
            }
            e = self.edges[edge].next_in_ael;
        }
        self.poly_outs[out_rec2].idx = self.poly_outs[out_rec1].idx;
        Some(())
    }

    /// `Edge.swapSides`
    fn swap_sides(&mut self, e1: usize, e2: usize) {
        let side = self.edges[e1].side;
        self.edges[e1].side = self.edges[e2].side;
        self.edges[e2].side = side;
    }

    /// `Edge.swapPolyIndexes`
    fn swap_poly_indexes(&mut self, e1: usize, e2: usize) {
        let out_idx = self.edges[e1].out_idx;
        self.edges[e1].out_idx = self.edges[e2].out_idx;
        self.edges[e2].out_idx = out_idx;
    }

    /// `DefaultClipper.intersectEdges`: two edges meet at `pt`; update their
    /// winding counts and the polygons they contribute to.
    pub(super) fn intersect_edges(&mut self, e1: usize, e2: usize, pt: Pt) -> Option<()> {
        self.charge(INTERSECTION_WORK)?;
        // e1 will be to the left of e2 BELOW the intersection. Therefore e1 is
        // before e2 in AEL except when e1 is being inserted at the intersection point ...

        let e1_contributing = self.edges[e1].out_idx >= 0;
        let e2_contributing = self.edges[e2].out_idx >= 0;

        // (neither edge is on an open path)

        // update winding counts...
        // assumes that e1 will be to the Right of e2 ABOVE the intersection
        if self.edges[e1].poly_type == self.edges[e2].poly_type {
            // EvenOdd filling ...
            let old_e1_wind_cnt = self.edges[e1].wind_cnt;
            self.edges[e1].wind_cnt = self.edges[e2].wind_cnt;
            self.edges[e2].wind_cnt = old_e1_wind_cnt;
        } else {
            // EvenOdd filling with the other polygon's type
            self.edges[e1].wind_cnt2 = if self.edges[e1].wind_cnt2 == 0 { 1 } else { 0 };
            self.edges[e2].wind_cnt2 = if self.edges[e2].wind_cnt2 == 0 { 1 } else { 0 };
        }

        // EvenOdd filling takes the absolute value of each count.
        let e1_wc = self.edges[e1].wind_cnt.wrapping_abs();
        let e2_wc = self.edges[e2].wind_cnt.wrapping_abs();

        if e1_contributing && e2_contributing {
            if e1_wc != 0 && e1_wc != 1
                || e2_wc != 0 && e2_wc != 1
                || self.edges[e1].poly_type != self.edges[e2].poly_type
                    && self.clip_type != ClipType::Xor
            {
                self.add_local_max_poly(e1, e2, pt)?;
            } else {
                self.add_out_pt(e1, pt)?;
                self.add_out_pt(e2, pt)?;
                self.swap_sides(e1, e2);
                self.swap_poly_indexes(e1, e2);
            }
        } else if e1_contributing {
            if e2_wc == 0 || e2_wc == 1 {
                self.add_out_pt(e1, pt)?;
                self.swap_sides(e1, e2);
                self.swap_poly_indexes(e1, e2);
            }
        } else if e2_contributing {
            if e1_wc == 0 || e1_wc == 1 {
                self.add_out_pt(e2, pt)?;
                self.swap_sides(e1, e2);
                self.swap_poly_indexes(e1, e2);
            }
        } else if (e1_wc == 0 || e1_wc == 1) && (e2_wc == 0 || e2_wc == 1) {
            // neither edge is currently contributing ...
            let e1_wc2 = self.edges[e1].wind_cnt2.wrapping_abs();
            let e2_wc2 = self.edges[e2].wind_cnt2.wrapping_abs();

            if self.edges[e1].poly_type != self.edges[e2].poly_type {
                self.add_local_min_poly(e1, e2, pt)?;
            } else if e1_wc == 1 && e2_wc == 1 {
                let starts = match self.clip_type {
                    ClipType::Intersection => e1_wc2 > 0 && e2_wc2 > 0,
                    ClipType::Union => e1_wc2 <= 0 && e2_wc2 <= 0,
                    ClipType::Difference => {
                        if self.edges[e1].poly_type == PolyType::Clip {
                            e1_wc2 > 0 && e2_wc2 > 0
                        } else {
                            e1_wc2 <= 0 && e2_wc2 <= 0
                        }
                    }
                    ClipType::Xor => true,
                };
                if starts {
                    self.add_local_min_poly(e1, e2, pt)?;
                }
            } else {
                self.swap_sides(e1, e2);
            }
        }
        Some(())
    }

    /// `DefaultClipper.intersectPoint`: where the two edges cross, moved up
    /// into the current scanbeam when the rounding puts it below.
    pub(super) fn intersect_point(&self, edge1: usize, edge2: usize) -> Pt {
        let e1 = &self.edges[edge1];
        let e2 = &self.edges[edge2];
        let mut ip: Pt = (0.0, 0.0);

        // nb: with very large coordinate values, it's possible for
        // SlopesEqual() to return false but for the edge.Dx value be equal due
        // to double precision rounding.
        if e1.delta_x == e2.delta_x {
            ip.1 = e1.cur.1;
            ip.0 = e1.top_x(ip.1);
            return ip;
        }

        if e1.delta.0 == 0.0 {
            ip.0 = e1.bot.0;
            if e2.is_horizontal() {
                ip.1 = e2.bot.1;
            } else {
                let b2 = e2.bot.1 - e2.bot.0 / e2.delta_x;
                ip.1 = ip.0 / e2.delta_x + b2;
            }
        } else if e2.delta.0 == 0.0 {
            ip.0 = e2.bot.0;
            if e1.is_horizontal() {
                ip.1 = e1.bot.1;
            } else {
                let b1 = e1.bot.1 - e1.bot.0 / e1.delta_x;
                ip.1 = ip.0 / e1.delta_x + b1;
            }
        } else {
            let b1 = e1.bot.0 - e1.bot.1 * e1.delta_x;
            let b2 = e2.bot.0 - e2.bot.1 * e2.delta_x;
            let q = (b2 - b1) / (e1.delta_x - e2.delta_x);
            ip.1 = q;
            if e1.delta_x.abs() < e2.delta_x.abs() {
                ip.0 = e1.delta_x * q + b1;
            } else {
                ip.0 = e2.delta_x * q + b2;
            }
        }

        if ip.1 < e1.top.1 || ip.1 < e2.top.1 {
            if e1.top.1 > e2.top.1 {
                ip.1 = e1.top.1;
            } else {
                ip.1 = e2.top.1;
            }
            if e1.delta_x.abs() < e2.delta_x.abs() {
                ip.0 = e1.top_x(ip.1);
            } else {
                ip.0 = e2.top_x(ip.1);
            }
        }
        // finally, don't allow 'ip' to be BELOW curr.getY() (ie bottom of the scanbeam) ...
        if ip.1 > e1.cur.1 {
            ip.1 = e1.cur.1;
            // better to use the more vertical edge to derive X ...
            if e1.delta_x.abs() > e2.delta_x.abs() {
                ip.0 = e2.top_x(ip.1);
            } else {
                ip.0 = e1.top_x(ip.1);
            }
        }
        ip
    }

    /// `DefaultClipper.insertLocalMinimaIntoAEL`: put the local minima at
    /// `bot_y` into the active edge list and start their output polygons.
    pub(super) fn insert_local_minima_into_ael(&mut self, bot_y: f64) -> Option<()> {
        while let Some(lm) = self.minima.get(self.current_lm).filter(|lm| lm.y == bot_y) {
            let (lb, rb) = (lm.left_bound?, lm.right_bound?);
            self.current_lm += 1;

            self.insert_edge_into_ael(lb, None)?;
            self.insert_edge_into_ael(rb, Some(lb))?;
            self.update_winding_count(lb)?;
            let (wind_cnt, wind_cnt2) = (self.edges[lb].wind_cnt, self.edges[lb].wind_cnt2);
            self.edges[rb].wind_cnt = wind_cnt;
            self.edges[rb].wind_cnt2 = wind_cnt2;
            let mut op1: Option<usize> = None;
            if self.is_contributing(lb) {
                op1 = Some(self.add_local_min_poly(lb, rb, self.bot(lb))?);
            }
            self.insert_scanbeam(self.top(lb).1)?;

            if self.edges[rb].is_horizontal() {
                self.add_edge_to_sel(rb)?;
            } else {
                self.insert_scanbeam(self.top(rb).1)?;
            }

            // if output polygons share an Edge with a horizontal rb, they'll
            // need joining later ...
            if let Some(op1) = op1.filter(|_| self.edges[rb].is_horizontal()) {
                let (rb_bot_x, rb_top_x) = (self.bot(rb).0, self.top(rb).0);
                for i in 0..self.ghost_joins.len() {
                    self.step()?;
                    let ghost = self.ghost_joins[i];
                    if horz_segments_overlap(
                        self.pt(ghost.out_pt1).0,
                        ghost.off_pt.0,
                        rb_bot_x,
                        rb_top_x,
                    ) {
                        // if the horizontal Rb and a 'ghost' horizontal overlap,
                        // then convert the 'ghost' join to a real join ready for later ...
                        self.add_join(ghost.out_pt1, op1, ghost.off_pt)?;
                    }
                }
            }

            let lb_prev = self.edges[lb].prev_in_ael;
            if self.edges[lb].out_idx >= 0 {
                if let Some(lb_prev) = lb_prev {
                    if self.cur(lb_prev).0 == self.bot(lb).0
                        && self.edges[lb_prev].out_idx >= 0
                        && slopes_equal(&self.edges[lb_prev], &self.edges[lb])
                    {
                        let op2 = self.add_out_pt(lb_prev, self.bot(lb))?;
                        let top = self.top(lb);
                        self.add_join(op1?, op2, top)?;
                    }
                }
            }

            if self.edges[lb].next_in_ael != Some(rb) {
                let rb_prev = self.edges[rb].prev_in_ael?;
                if self.edges[rb].out_idx >= 0
                    && self.edges[rb_prev].out_idx >= 0
                    && slopes_equal(&self.edges[rb_prev], &self.edges[rb])
                {
                    let op2 = self.add_out_pt(rb_prev, self.bot(rb))?;
                    let top = self.top(rb);
                    self.add_join(op1?, op2, top)?;
                }

                // nb: For calculating winding counts etc,
                // IntersectEdges() assumes that param1 will be to the right of param2 ABOVE the intersection ...
                let mut e = self.edges[lb].next_in_ael;
                loop {
                    self.step()?;
                    let edge = e?; // where the reference would dereference null
                    if edge == rb {
                        break;
                    }
                    let pt = self.cur(lb);
                    self.intersect_edges(rb, edge, pt)?; // order important here
                    e = self.edges[edge].next_in_ael;
                }
            }
        }
        Some(())
    }

    /// `Edge.isContributing` for even-odd filling of both polygons and no
    /// open paths: whether the edge `e` is on the boundary of the clip.
    fn is_contributing(&self, e: usize) -> bool {
        let inside_other = self.edges[e].wind_cnt2 != 0;
        match self.clip_type {
            ClipType::Intersection => inside_other,
            ClipType::Union => !inside_other,
            ClipType::Difference => inside_other != (self.edges[e].poly_type == PolyType::Subject),
            ClipType::Xor => true,
        }
    }
}
