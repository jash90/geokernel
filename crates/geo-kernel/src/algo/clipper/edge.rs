// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/Edge.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Clipper.Edge` and its static comparisons.

use super::point::equal;
use super::{PolyType, Pt, Side, HORIZONTAL};

/// `Clipper.Edge`: an edge of an input path, oriented from `bot` to `top`.
#[derive(Clone, Copy, Default)]
pub(super) struct Edge {
    pub bot: Pt,
    /// `current`: the point the scanline has reached on the edge.
    pub cur: Pt,
    pub top: Pt,
    /// `delta`: `top - bot`.
    pub delta: Pt,
    /// `deltaX`: `delta.x / delta.y`, or `HORIZONTAL`.
    pub delta_x: f64,
    pub poly_type: PolyType,
    /// Whether the edge is on the left or on the right of the output polygon
    /// it belongs to.
    pub side: Side,
    /// 1 or -1 depending on the winding direction.
    pub wind_delta: i32,
    pub wind_cnt: i32,
    /// The winding count of the opposite polytype.
    pub wind_cnt2: i32,
    /// The index of the output record using the edge, or `UNASSIGNED`.
    pub out_idx: i32,
    /// The ring of the edges of the path.
    pub next: usize,
    pub prev: usize,
    /// The next edge of the same bound (`nextInLML`), `None` at the top of
    /// the bound.
    pub next_in_lml: Option<usize>,
    /// The active edge list, in the order of the current scanbeam.
    pub next_in_ael: Option<usize>,
    pub prev_in_ael: Option<usize>,
    /// The sorted edge list: the active edges while their order is fixed up.
    pub next_in_sel: Option<usize>,
    pub prev_in_sel: Option<usize>,
}

impl Edge {
    /// `Edge.topX`: the `x` of the edge at `current_y`. Only exact: the top
    /// when the scanline is there, else the line through `bot` with the
    /// inverted slope `deltaX`.
    pub(super) fn top_x(&self, current_y: f64) -> f64 {
        if current_y == self.top.1 {
            return self.top.0;
        }
        self.bot.0 + self.delta_x * (current_y - self.bot.1)
    }

    /// `Edge.updateDeltaX`
    pub(super) fn update_delta_x(&mut self) {
        self.delta.0 = self.top.0 - self.bot.0;
        self.delta.1 = self.top.1 - self.bot.1;
        self.delta_x = if self.delta.1 == 0.0 {
            HORIZONTAL
        } else {
            self.delta.0 / self.delta.1
        };
    }

    /// `Edge.reverseHorizontal`: swap horizontal edges' top and bottom x's
    /// so they follow the natural progression of the bounds - ie so their
    /// xbots will align with the adjoining lower edge. (Helpful in the
    /// ProcessHorizontal() method.)
    pub(super) fn reverse_horizontal(&mut self) {
        std::mem::swap(&mut self.top.0, &mut self.bot.0);
    }

    /// `Edge.isHorizontal`
    pub(super) fn is_horizontal(&self) -> bool {
        self.delta.1 == 0.0
    }

    /// `Edge.isIntermediate`: the edge ends at `y`, where its bound goes on.
    pub(super) fn is_intermediate(&self, y: f64) -> bool {
        self.top.1 == y && self.next_in_lml.is_some()
    }

    /// `Edge.isMaxima`: the edge ends at `y`, where its bound ends too.
    pub(super) fn is_maxima(&self, y: f64) -> bool {
        self.top.1 == y && self.next_in_lml.is_none()
    }
}

/// `Edge.doesE2InsertBeforeE1`
pub(super) fn e2_inserts_before_e1(e1: &Edge, e2: &Edge) -> bool {
    if e2.cur.0 == e1.cur.0 {
        if e2.top.1 > e1.top.1 {
            return e2.top.0 < e1.top_x(e2.top.1);
        }
        return e1.top.0 > e2.top_x(e1.top.1);
    }
    e2.cur.0 < e1.cur.0
}

/// `Edge.slopesEqual(e1, e2)`: `DoubleUtil.isEqual` on the cross products
/// of the deltas, so nearly parallel edges count as parallel.
pub(super) fn slopes_equal(e1: &Edge, e2: &Edge) -> bool {
    equal(e1.delta.1 * e2.delta.0, e1.delta.0 * e2.delta.1)
}
