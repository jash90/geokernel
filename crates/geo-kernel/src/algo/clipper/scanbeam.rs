// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/DefaultClipper.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The top of each scanbeam: the edges that end there are taken out, the
//! horizontal ones are processed and the others are moved on to their next
//! edge.

use super::edge::slopes_equal;
use super::{horz_direction, horz_segments_overlap, Clipper, Direction, UNASSIGNED};

impl Clipper<'_> {
    /// `DefaultClipper.processEdgesAtTopOfScanbeam`
    pub(super) fn process_edges_at_top_of_scanbeam(&mut self, top_y: f64) -> Option<()> {
        let mut e = self.active_edges;
        while let Some(edge) = e {
            self.step()?;
            // 1. process maxima, treating them as if they're 'bent' horizontal
            // edges, but exclude maxima with horizontal edges. nb: e can't be a
            // horizontal.
            let mut is_maxima_edge = self.edges[edge].is_maxima(top_y);
            if is_maxima_edge {
                let e_max_pair = self.maxima_pair(edge);
                is_maxima_edge = e_max_pair.is_none_or(|p| !self.edges[p].is_horizontal());
            }

            if is_maxima_edge {
                let e_prev = self.edges[edge].prev_in_ael;
                self.do_maxima(edge)?;
                e = match e_prev {
                    None => self.active_edges,
                    Some(prev) => self.edges[prev].next_in_ael,
                };
            } else {
                // 2. promote horizontal edges, otherwise update Curr.getX() and
                // Curr.getY() ...
                let edge = if self.edges[edge].is_intermediate(top_y)
                    && self.edges[self.edges[edge].next_in_lml?].is_horizontal()
                {
                    let promoted = self.update_edge_into_ael(edge)?;
                    if self.edges[promoted].out_idx >= 0 {
                        let bot = self.bot(promoted);
                        self.add_out_pt(promoted, bot)?;
                    }
                    self.add_edge_to_sel(promoted)?;
                    promoted
                } else {
                    let x = self.edges[edge].top_x(top_y);
                    self.edges[edge].cur.0 = x;
                    self.edges[edge].cur.1 = top_y;
                    edge
                };

                // STRICTLY_SIMPLE: where two output polygons touch without
                // sharing an edge, their touching points are joined later
                let e_prev = self.edges[edge].prev_in_ael;
                if self.edges[edge].out_idx >= 0 {
                    if let Some(e_prev) = e_prev {
                        if self.edges[e_prev].out_idx >= 0 && self.cur(e_prev).0 == self.cur(edge).0
                        {
                            let ip = self.cur(edge);
                            let op = self.add_out_pt(e_prev, ip)?;
                            let op2 = self.add_out_pt(edge, ip)?;
                            self.add_join(op, op2, ip)?; // StrictlySimple (type-3) join
                        }
                    }
                }

                e = self.edges[edge].next_in_ael;
            }
        }

        // 3. Process horizontals at the Top of the scanbeam ...
        self.process_horizontals(true)?;

        // 4. Promote intermediate vertices ...
        let mut e = self.active_edges;
        while let Some(edge) = e {
            self.step()?;
            if self.edges[edge].is_intermediate(top_y) {
                let mut op: Option<usize> = None;
                if self.edges[edge].out_idx >= 0 {
                    op = Some(self.add_out_pt(edge, self.top(edge))?);
                }
                let edge = self.update_edge_into_ael(edge)?;

                // if output polygons share an edge, they'll need joining later ...
                let e_prev = self.edges[edge].prev_in_ael;
                let e_next = self.edges[edge].next_in_ael;
                if let Some(op) = op {
                    let mut joined = false;
                    if let Some(e_prev) = e_prev {
                        joined = self.add_shared_edge_join(edge, e_prev, op)?;
                    }
                    if !joined {
                        if let Some(e_next) = e_next {
                            self.add_shared_edge_join(edge, e_next, op)?;
                        }
                    }
                }
            }
            e = self.edges[edge].next_in_ael;
        }
        Some(())
    }

    /// The joins of `processEdgesAtTopOfScanbeam` and `processHorizontal`:
    /// when the active edge `other` starts where the promoted `edge` starts
    /// and has its slope, their output points there are joined later.
    /// Whether a join was added (the reference tries the edge before `edge`
    /// first and the one after only then).
    fn add_shared_edge_join(&mut self, edge: usize, other: usize, op: usize) -> Option<bool> {
        let bot = self.bot(edge);
        if self.cur(other).0 == bot.0
            && self.cur(other).1 == bot.1
            && self.edges[other].out_idx >= 0
            && self.cur(other).1 > self.top(other).1
            && slopes_equal(&self.edges[edge], &self.edges[other])
        {
            let op2 = self.add_out_pt(other, bot)?;
            let top = self.top(edge);
            self.add_join(op, op2, top)?;
            return Some(true);
        }
        Some(false)
    }

    /// `DefaultClipper.doMaxima`: the edge `e` ends here together with its
    /// maxima pair; the edges between them are moved across.
    fn do_maxima(&mut self, e: usize) -> Option<()> {
        let Some(e_max_pair) = self.maxima_pair(e) else {
            if self.edges[e].out_idx >= 0 {
                let top = self.top(e);
                self.add_out_pt(e, top)?;
            }
            self.delete_from_ael(e);
            return Some(());
        };

        let mut e_next = self.edges[e].next_in_ael;
        while let Some(next) = e_next {
            self.step()?;
            if next == e_max_pair {
                break;
            }
            // (the reference copies the top of e around the call, which
            // leaves it as it is)
            let tmp = self.top(e);
            self.intersect_edges(e, next, tmp)?;
            self.swap_positions_in_ael(e, next)?;
            e_next = self.edges[e].next_in_ael;
        }

        if self.edges[e].out_idx == UNASSIGNED && self.edges[e_max_pair].out_idx == UNASSIGNED {
            self.delete_from_ael(e);
            self.delete_from_ael(e_max_pair);
        } else if self.edges[e].out_idx >= 0 && self.edges[e_max_pair].out_idx >= 0 {
            let top = self.top(e);
            self.add_local_max_poly(e, e_max_pair, top)?;
            self.delete_from_ael(e);
            self.delete_from_ael(e_max_pair);
        } else {
            // where the reference throws "DoMaxima error"
            return None;
        }
        Some(())
    }

    /// `DefaultClipper.processHorizontals`: the horizontal edges of the
    /// sorted edge list, each from the start of the list as it then is.
    pub(super) fn process_horizontals(&mut self, is_top_of_scanbeam: bool) -> Option<()> {
        let mut horz_edge = self.sorted_edges;
        while let Some(horz) = horz_edge {
            self.step()?;
            self.delete_from_sel(horz);
            self.process_horizontal(horz, is_top_of_scanbeam)?;
            horz_edge = self.sorted_edges;
        }
        Some(())
    }

    /// `DefaultClipper.processHorizontal`: the horizontal edge `horz_edge0`
    /// and the horizontal edges that follow it in its bound, with the active
    /// edges they run into.
    fn process_horizontal(&mut self, horz_edge0: usize, is_top_of_scanbeam: bool) -> Option<()> {
        let mut horz_edge = horz_edge0;
        let (mut dir, mut horz_left, mut horz_right) =
            horz_direction(self.bot(horz_edge), self.top(horz_edge));

        let mut e_last_horz = horz_edge;
        let mut e_max_pair = None;
        while self.edges[e_last_horz]
            .next_in_lml
            .is_some_and(|n| self.edges[n].is_horizontal())
        {
            self.step()?;
            e_last_horz = self.edges[e_last_horz].next_in_lml?;
        }
        if self.edges[e_last_horz].next_in_lml.is_none() {
            e_max_pair = self.maxima_pair(e_last_horz);
        }

        loop {
            self.step()?;
            let is_last_horz = horz_edge == e_last_horz;
            let mut e = self.next_in_ael_dir(horz_edge, dir);
            while let Some(edge) = e {
                self.step()?;
                // Break if we've got to the end of an intermediate horizontal
                // edge ...
                // nb: Smaller Dx's are to the right of larger Dx's ABOVE the
                // horizontal.
                if self.cur(edge).0 == self.top(horz_edge).0 {
                    if let Some(next_in_lml) = self.edges[horz_edge].next_in_lml {
                        if self.dx(edge) < self.dx(next_in_lml) {
                            break;
                        }
                    }
                }

                let e_next = self.next_in_ael_dir(edge, dir); // saves eNext for later

                let in_range = dir == Direction::LeftToRight && self.cur(edge).0 <= horz_right
                    || dir == Direction::RightToLeft && self.cur(edge).0 >= horz_left;
                if in_range {
                    // so far we're still in range of the horizontal Edge but
                    // make sure we're at the last of consec. horizontals when
                    // matching with eMaxPair
                    if Some(edge) == e_max_pair && is_last_horz {
                        if self.edges[horz_edge].out_idx >= 0 {
                            let op1 = self.add_out_pt(horz_edge, self.top(horz_edge))?;
                            let mut e_next_horz = self.sorted_edges;
                            while let Some(horz) = e_next_horz {
                                self.step()?;
                                if self.edges[horz].out_idx >= 0
                                    && horz_segments_overlap(
                                        self.bot(horz_edge).0,
                                        self.top(horz_edge).0,
                                        self.bot(horz).0,
                                        self.top(horz).0,
                                    )
                                {
                                    let op2 = self.add_out_pt(horz, self.bot(horz))?;
                                    let top = self.top(horz);
                                    self.add_join(op2, op1, top)?;
                                }
                                e_next_horz = self.edges[horz].next_in_sel;
                            }
                            let bot = self.bot(horz_edge);
                            self.add_ghost_join(op1, bot)?;
                            let top = self.top(horz_edge);
                            self.add_local_max_poly(horz_edge, e_max_pair?, top)?;
                        }
                        self.delete_from_ael(horz_edge);
                        self.delete_from_ael(e_max_pair?);
                        return Some(());
                    } else if dir == Direction::LeftToRight {
                        let pt = (self.cur(edge).0, self.cur(horz_edge).1);
                        self.intersect_edges(horz_edge, edge, pt)?;
                    } else {
                        let pt = (self.cur(edge).0, self.cur(horz_edge).1);
                        self.intersect_edges(edge, horz_edge, pt)?;
                    }
                    self.swap_positions_in_ael(horz_edge, edge)?;
                } else if dir == Direction::LeftToRight && self.cur(edge).0 >= horz_right
                    || dir == Direction::RightToLeft && self.cur(edge).0 <= horz_left
                {
                    break;
                }
                e = e_next;
            } // end while

            if self.edges[horz_edge]
                .next_in_lml
                .is_some_and(|n| self.edges[n].is_horizontal())
            {
                horz_edge = self.update_edge_into_ael(horz_edge)?;
                if self.edges[horz_edge].out_idx >= 0 {
                    let bot = self.bot(horz_edge);
                    self.add_out_pt(horz_edge, bot)?;
                }
                (dir, horz_left, horz_right) =
                    horz_direction(self.bot(horz_edge), self.top(horz_edge));
            } else {
                break;
            }
        } // end for (;;)

        if self.edges[horz_edge].next_in_lml.is_some() {
            if self.edges[horz_edge].out_idx >= 0 {
                let op1 = self.add_out_pt(horz_edge, self.top(horz_edge))?;
                if is_top_of_scanbeam {
                    let bot = self.bot(horz_edge);
                    self.add_ghost_join(op1, bot)?;
                }
                horz_edge = self.update_edge_into_ael(horz_edge)?;

                // nb: HorzEdge is no longer horizontal here
                let e_prev = self.edges[horz_edge].prev_in_ael;
                let e_next = self.edges[horz_edge].next_in_ael;
                let mut joined = false;
                if let Some(e_prev) = e_prev {
                    joined = self.add_shared_edge_join(horz_edge, e_prev, op1)?;
                }
                if !joined {
                    if let Some(e_next) = e_next {
                        self.add_shared_edge_join(horz_edge, e_next, op1)?;
                    }
                }
            } else {
                self.update_edge_into_ael(horz_edge)?;
            }
        } else {
            if self.edges[horz_edge].out_idx >= 0 {
                let top = self.top(horz_edge);
                self.add_out_pt(horz_edge, top)?;
            }
            self.delete_from_ael(horz_edge);
        }
        Some(())
    }
}
