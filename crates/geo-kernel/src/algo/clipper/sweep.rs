// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/DefaultClipper.java
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/ClipperBase.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The scanline sweep: from one scanbeam to the next, the local minima are
//! inserted, horizontals are processed, the edges that cross are swapped and
//! the edges that end at the top are taken out.

use super::{Clipper, IntersectNode, Pt, Side, INTERSECTION_WORK, OUT_PT_WORK, UNASSIGNED};

impl Clipper<'_> {
    /// `DefaultClipper.execute` for closed paths with even-odd filling, as
    /// `AlgoPolygonOperation` reads it: the contours when the clip succeeded,
    /// `None` where the reference fails or `execute` returns false.
    pub(super) fn execute(&mut self) -> Option<Vec<Vec<Pt>>> {
        if !self.execute_internal()? {
            return None;
        }
        self.build_result()
    }

    /// `DefaultClipper.executeInternal`: the sweep, then the fix-ups that
    /// make the output simple polygons. `Some(false)` where the reference
    /// gives the clip up (`ProcessIntersections` finds no order for the
    /// intersections).
    fn execute_internal(&mut self) -> Option<bool> {
        self.reset()?;
        if self.current_lm >= self.minima.len() {
            return Some(false);
        }

        let mut bot_y = self.pop_scanbeam()?;

        loop {
            self.step()?;
            self.insert_local_minima_into_ael(bot_y)?;
            self.ghost_joins.clear();
            self.process_horizontals(false)?;
            let Some(top_y) = self.pop_scanbeam() else {
                break;
            };
            if !self.process_intersections(top_y)? {
                return Some(false);
            }
            self.process_edges_at_top_of_scanbeam(top_y)?;
            bot_y = top_y;
            if self.scanbeam.is_empty() && self.current_lm >= self.minima.len() {
                break;
            }
        }

        // fix orientations ...
        for i in 0..self.poly_outs.len() {
            self.step()?;
            let Some(pts) = self.poly_outs[i].pts else {
                continue;
            };
            // (the solution is not reversed: an outer polygon ends with a
            // positive signed area, a hole with a negative one)
            if self.poly_outs[i].is_hole == (self.out_rec_area(i)? > 0.0) {
                self.reverse_poly_pt_links(pts)?;
            }
        }

        self.join_common_edges()?;

        for i in 0..self.poly_outs.len() {
            if let Some(pts) = self.poly_outs[i].pts {
                self.fixup_out_polygon(i, pts)?;
            }
        }

        // STRICTLY_SIMPLE
        self.do_simple_polygons()?;
        Some(true)
    }

    /// `DefaultClipper.buildResult`: each output polygon from the point
    /// before its left-most point backwards.
    fn build_result(&mut self) -> Option<Vec<Vec<Pt>>> {
        let mut solution = Vec::new();
        self.charge(self.poly_outs.len() as u64)?;
        for i in 0..self.poly_outs.len() {
            let Some(pts) = self.poly_outs[i].pts else {
                continue;
            };
            let mut p = self.prev_pt(pts);
            let cnt = self.point_count(p)?;
            if cnt < 2 {
                continue;
            }
            self.charge(OUT_PT_WORK * cnt as u64)?;
            let mut pg = Vec::with_capacity(cnt);
            for _ in 0..cnt {
                pg.push(self.pt(p));
                p = self.prev_pt(p);
            }
            solution.push(pg);
        }
        Some(solution)
    }

    /// `ClipperBase.reset` and `DefaultClipper.reset`: every bound starts at
    /// its bottom with no output, and the scanbeams are the `y` of the local
    /// minima.
    fn reset(&mut self) -> Option<()> {
        self.current_lm = 0;
        self.charge(2 * self.minima.len() as u64)?;
        for i in 0..self.minima.len() {
            let (left_bound, right_bound) = (self.minima[i].left_bound, self.minima[i].right_bound);
            for (bound, side) in [(left_bound, Side::Left), (right_bound, Side::Right)] {
                if let Some(bound) = bound {
                    let edge = &mut self.edges[bound];
                    edge.cur = edge.bot;
                    edge.side = side;
                    edge.out_idx = UNASSIGNED;
                }
            }
        }
        self.scanbeam.clear();
        self.active_edges = None;
        self.sorted_edges = None;
        for i in 0..self.minima.len() {
            self.insert_scanbeam(self.minima[i].y)?;
        }
        Some(())
    }

    /// `DefaultClipper.buildIntersectList`: copy the active edge list into
    /// the sorted one, with every edge's `x` at `top_y`, and bubble-sort it;
    /// every swap of two edges adds their crossing to the intersection list.
    fn build_intersect_list(&mut self, top_y: f64) -> Option<()> {
        // prepare for sorting ...
        let mut e = self.active_edges;
        self.sorted_edges = e;
        while let Some(edge) = e {
            self.step()?;
            self.edges[edge].prev_in_sel = self.edges[edge].prev_in_ael;
            self.edges[edge].next_in_sel = self.edges[edge].next_in_ael;
            let x = self.edges[edge].top_x(top_y);
            self.edges[edge].cur.0 = x;
            e = self.edges[edge].next_in_ael;
        }

        // bubblesort ...
        let mut is_modified = true;
        while is_modified && self.sorted_edges.is_some() {
            self.step()?;
            is_modified = false;
            let mut e = self.sorted_edges?;
            while let Some(e_next) = self.edges[e].next_in_sel {
                self.step()?;
                if self.edges[e].cur.0 > self.edges[e_next].cur.0 {
                    let pt = self.intersect_point(e, e_next);
                    self.charge(INTERSECTION_WORK)?;
                    self.intersect_list.push(IntersectNode {
                        edge1: e,
                        edge2: e_next,
                        pt,
                    });
                    self.swap_positions_in_sel(e, e_next)?;
                    is_modified = true;
                } else {
                    e = e_next;
                }
            }
            match self.edges[e].prev_in_sel {
                Some(prev) => self.edges[prev].next_in_sel = None,
                None => break,
            }
        }
        self.sorted_edges = None;
        Some(())
    }

    /// `DefaultClipper.processIntersections`: swap the edges that cross
    /// within the scanbeam that ends at `top_y`. `Some(false)` where the
    /// reference gives up.
    fn process_intersections(&mut self, top_y: f64) -> Option<bool> {
        if self.active_edges.is_none() {
            return Some(true);
        }
        self.build_intersect_list(top_y)?;
        if self.intersect_list.is_empty() {
            return Some(true);
        }
        if self.intersect_list.len() == 1 || self.fixup_intersection_order()? {
            self.process_intersect_list()?;
        } else {
            return Some(false);
        }
        self.sorted_edges = None;
        Some(true)
    }

    /// `DefaultClipper.processIntersectList`: process the intersections in
    /// their order, swapping each pair in the active edge list.
    fn process_intersect_list(&mut self) -> Option<()> {
        for i in 0..self.intersect_list.len() {
            self.step()?;
            let node = self.intersect_list[i];
            self.intersect_edges(node.edge1, node.edge2, node.pt)?;
            self.swap_positions_in_ael(node.edge1, node.edge2)?;
        }
        self.intersect_list.clear();
        Some(())
    }

    /// `DefaultClipper.fixupIntersectionOrder`: intersections are made only
    /// between adjacent edges, so put each pair next to each other in the
    /// sorted edge list. `Some(false)` when a pair has no adjacent
    /// intersection to swap with.
    fn fixup_intersection_order(&mut self) -> Option<bool> {
        // pre-condition: intersections are sorted bottom-most first.
        // Now it's crucial that intersections are made only between adjacent edges,
        // so to ensure this the order of intersections may need adjusting ...
        self.sort_intersect_list()?;
        self.copy_ael_to_sel()?;
        let cnt = self.intersect_list.len();
        for i in 0..cnt {
            self.step()?;
            if !self.edges_adjacent(i) {
                let mut j = i + 1;
                while j < cnt && !self.edges_adjacent(j) {
                    self.step()?;
                    j += 1;
                }
                if j == cnt {
                    return Some(false);
                }

                self.intersect_list.swap(i, j);
            }
            let node = self.intersect_list[i];
            self.swap_positions_in_sel(node.edge1, node.edge2)?;
        }
        Some(true)
    }

    /// `Collections.sort(intersectList, new IntersectNode())`: descending
    /// `y` of the crossing (the sweep starts at the top of the plane), ties
    /// keep their order.
    fn sort_intersect_list(&mut self) -> Option<()> {
        let n = self.intersect_list.len() as u64;
        self.charge(n * (n.max(1).ilog2() as u64 + 1) + n)?;
        // A stable sort gives the order of the reference's stable sort. The
        // reference's comparator reads a NaN `y` as equal to every other one
        // and does not tell the zeros apart; the total order used here keeps
        // the zeros together and sorts NaN first.
        self.intersect_list.sort_by(|a, b| {
            let (y1, y2) = (zero(a.pt.1), zero(b.pt.1));
            y2.total_cmp(&y1)
        });
        Some(())
    }

    /// `DefaultClipper.edgesAdjacent`: the two edges of the intersection
    /// `i` are next to each other in the sorted edge list.
    fn edges_adjacent(&self, i: usize) -> bool {
        let node = self.intersect_list[i];
        self.edges[node.edge1].next_in_sel == Some(node.edge2)
            || self.edges[node.edge1].prev_in_sel == Some(node.edge2)
    }
}

/// A `y` for ordering: the two zeros are one value, as in the reference's
/// comparator.
fn zero(y: f64) -> f64 {
    if y == 0.0 {
        0.0
    } else {
        y
    }
}
