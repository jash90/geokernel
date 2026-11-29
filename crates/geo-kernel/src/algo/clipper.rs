// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoPolygonOperation.java
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/Clipper.java
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/ClipperBase.java
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/DefaultClipper.java
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/Join.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The polygon clipper of `AlgoPolygonOperation`: a port of GeoGebra's
//! Clipper, so that the result has GeoGebra's contours in GeoGebra's order,
//! each from GeoGebra's first vertex.
//!
//! `AlgoPolygonOperation.compute` adds the clip path, then the subject path,
//! both closed, and executes the clip with even-odd filling for both and the
//! `STRICTLY_SIMPLE` option. The paths are stored in index-based arenas
//! instead of linked Java objects. Left out, as unreachable from that call:
//! open paths (edges that never contribute, `SKIP` outputs, `isOpen`), the
//! other fill types, `PolyTree` output, `ClipperOffset`, and the path list
//! that `ClipperBase` keeps for the garbage collector. The `PRESERVE_COLLINEAR`
//! and `REVERSE_SOLUTION` options are off, so their conditions are folded in.
//!
//! GeoGebra does not flip the plane: the sweep starts at the greatest `y`, so
//! the "bottom" of an edge is its end with the greater `y`.
//!
//! As in the reference, two points within `1e-8` of each other in both
//! coordinates are the same point (`Point.equals` uses `DoubleUtil.isEqual`),
//! nearly parallel edges count as parallel (`Edge.slopesEqual`), and the
//! intersection list is sorted stably by the height of the crossing. The
//! lists of local minima and of scanbeams are sorted vectors with the order
//! of the reference's linked lists.
//!
//! Every loop charges the evaluation work budget through
//! [`IntersectionWork`], so an adversarial input ends with an undefined result
//! instead of running without bound. A failure of the reference (an exception,
//! or `execute` returning false) is `None` as well.

use crate::expr::IntersectionWork;
use std::collections::VecDeque;

mod base;
mod edge;
mod fixup;
mod join;
mod lists;
mod out;
mod point;
mod records;
mod scanbeam;
mod sweep;
#[cfg(test)]
mod tests;

use edge::Edge;
use out::{OutPt, OutRec};
use point::{math_max, math_min};

/// A point of the clipper: `Point.DoublePoint`, which holds two doubles.
pub(super) type Pt = (f64, f64);

/// `Clipper.ClipType`. GeoGebra's `XOR` is the symmetric difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClipType {
    Intersection,
    /// No kernel command clips two polygons with a union yet
    /// (`Union(list, list)` is the set operation), so only the tests of this
    /// module reach the variant that the reference's sweep has.
    #[allow(dead_code)]
    Union,
    Difference,
    Xor,
}

/// `Clipper.PolyType`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum PolyType {
    #[default]
    Subject,
    Clip,
}

/// `Clipper.Edge.Side`: on which side of its output polygon an edge lies.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Side {
    #[default]
    Left,
    Right,
}

/// `Clipper.Direction`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    RightToLeft,
    LeftToRight,
}

/// `Edge.UNASSIGNED`: no output polygon uses the edge yet.
pub(super) const UNASSIGNED: i32 = -1;
/// `Edge.HORIZONTAL`: the inverted slope of a horizontal edge, compared
/// exactly (`MyDouble.exactEqual`).
const HORIZONTAL: f64 = -3.4E+38;

/// `ClipperBase.LOW_RANGE` and `HI_RANGE`: a coordinate beyond the larger
/// range makes the reference throw.
const LOW_RANGE: f64 = 0x3FFFFFFF as f64;
const HI_RANGE: f64 = 0x3FFF_FFFF_FFFF_FFFF_u64 as f64;

/// Work units of one step of a loop: a few comparisons and pointer reads.
const STEP: u64 = 1;
/// Work units of one edge of an input path.
const EDGE_WORK: u64 = 8;
/// Work units of one output point: its allocation, its links and the later
/// passes over it.
const OUT_PT_WORK: u64 = 8;
/// Work units of one output record, join or ghost join.
const RECORD_WORK: u64 = 4;
/// Work units of one intersection: the point, the node and the winding
/// counts (its output points are charged where they are made).
const INTERSECTION_WORK: u64 = 16;
/// Work units of swapping two edges in a list.
const SWAP_WORK: u64 = 4;

/// `ClipperBase` and `DefaultClipper` while one `execute` runs, with
/// `Clipper.STRICTLY_SIMPLE` set.
pub(super) struct Clipper<'w> {
    /// The local minima of both paths (`minimaList`), greatest `y` first;
    /// among equal `y` the last inserted comes first.
    minima: Vec<LocalMinima>,
    /// The next minimum to insert (`currentLM`): its index in `minima`, or
    /// past the end when there is none.
    current_lm: usize,
    edges: Vec<Edge>,
    /// `polyOuts`
    poly_outs: Vec<OutRec>,
    /// Every output point ever made; the rings link them by index.
    points: Vec<OutPt>,
    /// `clipType`
    clip_type: ClipType,
    /// The `y` of the scanbeams still to come (`scanbeam`), greatest first.
    scanbeam: VecDeque<f64>,
    /// The first edge of the active edge list.
    active_edges: Option<usize>,
    /// The first edge of the sorted edge list.
    sorted_edges: Option<usize>,
    intersect_list: Vec<IntersectNode>,
    joins: Vec<Join>,
    ghost_joins: Vec<Join>,
    work: &'w IntersectionWork,
}

/// `ClipperBase.LocalMinima`: a local minimum of a path with the first edge
/// of its left and its right bound.
#[derive(Clone, Copy)]
struct LocalMinima {
    y: f64,
    left_bound: Option<usize>,
    right_bound: Option<usize>,
}

/// `DefaultClipper.IntersectNode`: two edges that cross at `pt`.
#[derive(Clone, Copy)]
pub(super) struct IntersectNode {
    pub edge1: usize,
    pub edge2: usize,
    pub pt: Pt,
}

/// `Clipper.Join`: two output points whose rings are to be joined at `off_pt`.
#[derive(Clone, Copy)]
pub(super) struct Join {
    pub out_pt1: usize,
    pub out_pt2: usize,
    pub off_pt: Pt,
}

/// `AlgoPolygonOperation.compute`: the contours of the clip of the subject
/// polygon `subject` with the clip polygon `clip`, in the order the reference
/// returns them and each from its first vertex. A contour that is a hole runs
/// clockwise. `None` when a coordinate is not finite, when the reference
/// fails (it throws, or `execute` returns false), or when the work allowance
/// runs out; the outputs are then undefined.
pub(super) fn overlay(
    subject: &[Pt],
    clip: &[Pt],
    clip_type: ClipType,
    work: &IntersectionWork,
) -> Option<Vec<Vec<Pt>>> {
    if subject
        .iter()
        .chain(clip)
        .any(|p| !p.0.is_finite() || !p.1.is_finite())
    {
        return None;
    }
    let mut clipper = Clipper::new(work, clip_type);
    // initializing clipper
    clipper.add_path(clip, PolyType::Clip)?;
    clipper.add_path(subject, PolyType::Subject)?;
    clipper.execute()
}

impl<'w> Clipper<'w> {
    fn new(work: &'w IntersectionWork, clip_type: ClipType) -> Self {
        Self {
            minima: Vec::new(),
            current_lm: 0,
            edges: Vec::new(),
            poly_outs: Vec::new(),
            points: Vec::new(),
            clip_type,
            scanbeam: VecDeque::new(),
            active_edges: None,
            sorted_edges: None,
            intersect_list: Vec::new(),
            joins: Vec::new(),
            ghost_joins: Vec::new(),
            work,
        }
    }

    /// Charges `units` of work; `None` when that passes the allowance.
    fn charge(&self, units: u64) -> Option<()> {
        self.work.charge(units).then_some(())
    }

    /// Charges one step of a loop.
    fn step(&self) -> Option<()> {
        self.charge(STEP)
    }

    /// `ClipperBase.rangeTest`: `None` where the reference throws
    /// "Coordinate outside allowed range".
    fn range_test(pt: Pt) -> Option<()> {
        let beyond = |range: f64| pt.0 > range || pt.1 > range || -pt.0 > range || -pt.1 > range;
        if beyond(LOW_RANGE) && beyond(HI_RANGE) {
            return None;
        }
        Some(())
    }

    // Short reads of the arenas.

    fn bot(&self, e: usize) -> Pt {
        self.edges[e].bot
    }

    fn cur(&self, e: usize) -> Pt {
        self.edges[e].cur
    }

    fn top(&self, e: usize) -> Pt {
        self.edges[e].top
    }

    /// `Edge.deltaX`
    fn dx(&self, e: usize) -> f64 {
        self.edges[e].delta_x
    }

    /// The next edge of the path ring.
    fn next(&self, e: usize) -> usize {
        self.edges[e].next
    }

    /// The previous edge of the path ring.
    fn prev(&self, e: usize) -> usize {
        self.edges[e].prev
    }

    /// `Edge.getNextInAEL`
    fn next_in_ael_dir(&self, e: usize, direction: Direction) -> Option<usize> {
        if direction == Direction::LeftToRight {
            self.edges[e].next_in_ael
        } else {
            self.edges[e].prev_in_ael
        }
    }

    fn pt(&self, op: usize) -> Pt {
        self.points[op].pt
    }

    fn next_pt(&self, op: usize) -> usize {
        self.points[op].next
    }

    fn prev_pt(&self, op: usize) -> usize {
        self.points[op].prev
    }

    /// `DefaultClipper.addJoin`: the rings of `out_pt1` and `out_pt2` share
    /// an edge up to `off_pt`.
    fn add_join(&mut self, out_pt1: usize, out_pt2: usize, off_pt: Pt) -> Option<()> {
        self.charge(RECORD_WORK)?;
        self.joins.push(Join {
            out_pt1,
            out_pt2,
            off_pt,
        });
        Some(())
    }

    /// `DefaultClipper.addGhostJoin`: `out_pt` lies on a horizontal edge that
    /// may later overlap another one.
    fn add_ghost_join(&mut self, out_pt: usize, off_pt: Pt) -> Option<()> {
        self.charge(RECORD_WORK)?;
        self.ghost_joins.push(Join {
            out_pt1: out_pt,
            out_pt2: out_pt,
            off_pt,
        });
        Some(())
    }

    /// `DefaultClipper.createOutRec`
    fn create_out_rec(&mut self) -> Option<usize> {
        self.charge(RECORD_WORK)?;
        let idx = self.poly_outs.len();
        self.poly_outs.push(OutRec::new(idx));
        Some(idx)
    }

    /// `DefaultClipper.getOutRec`: the record that `idx` leads to.
    fn get_out_rec(&self, idx: usize) -> Option<usize> {
        let mut outrec = idx;
        while outrec != self.poly_outs[outrec].idx {
            self.step()?;
            outrec = self.poly_outs[outrec].idx;
        }
        Some(outrec)
    }
}

/// `DefaultClipper.getHorzDirection`: the direction of the horizontal edge
/// from `bot` to `top`, with the smallest and the greatest `x` it spans.
fn horz_direction(bot: Pt, top: Pt) -> (Direction, f64, f64) {
    if bot.0 < top.0 {
        (Direction::LeftToRight, bot.0, top.0)
    } else {
        (Direction::RightToLeft, top.0, bot.0)
    }
}

/// `DefaultClipper.getOverlap`: the overlap of the intervals `a1`–`a2` and
/// `b1`–`b2` as its ends from left to right; `None` when they do not overlap.
fn get_overlap(a1: f64, a2: f64, b1: f64, b2: f64) -> Option<(f64, f64)> {
    let (left, right) = if a1 < a2 {
        if b1 < b2 {
            (math_max(a1, b1), math_min(a2, b2))
        } else {
            (math_max(a1, b2), math_min(a2, b1))
        }
    } else if b1 < b2 {
        (math_max(a2, b1), math_min(a1, b2))
    } else {
        (math_max(a2, b2), math_min(a1, b1))
    };
    (left < right).then_some((left, right))
}

/// `DefaultClipper.doHorzSegmentsOverlap`
fn horz_segments_overlap(seg1a: f64, seg1b: f64, seg2a: f64, seg2b: f64) -> bool {
    let (mut seg1min, mut seg2min, mut seg1max, mut seg2max) = (seg1a, seg2a, seg1b, seg2b);
    if seg1a > seg1b {
        seg1min = seg1b;
        seg1max = seg1a;
    }
    if seg2a > seg2b {
        seg2min = seg2b;
        seg2max = seg2a;
    }
    seg1min < seg2max && seg2min < seg1max
}

/// `MyDouble.exactEqual(d, Edge.HORIZONTAL)`: the inverted slope flags a
/// horizontal edge.
fn is_horizontal_dx(d: f64) -> bool {
    d == HORIZONTAL
}
