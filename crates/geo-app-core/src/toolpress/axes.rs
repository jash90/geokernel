// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianControllerCompanion.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HitDetector.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Hits.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The coordinate axes under the pointer. They are no objects of the
//! construction: a press looks for them after the objects
//! (`HitDetector.setHits`, see `hits`), and a tool takes one as the line it
//! is, but not beside another object that it could take (`chooseGeo`:
//! `removeAxes`). At the origin both are hit, so the tool takes neither,
//! unless one of them is picked already.

use super::*;
use crate::options::{Opt, Plane};

/// The axes under a press of the move tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisToMove {
    /// Nothing else is hit: a click selects the axis, at the origin none,
    /// and a drag moves the view.
    Alone(Option<Id>),
    /// A click selects the polygon around the pointer, a drag the axis, and
    /// moves nothing.
    OnPolygon(Id),
    /// A click selects nothing, a drag moves the polygon.
    OriginOnPolygon,
}

pub(super) fn linear(kind: Kind) -> bool {
    matches!(kind, Kind::Line | Kind::Segment | Kind::Ray)
}

/// `isGeoConic`: the parts of a conic are conics too.
pub(super) fn is_conic(kind: Kind) -> bool {
    matches!(kind, Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector)
}

impl App {
    /// The shown axes that a square of half-width `threshold` around `pos`
    /// meets, the x-axis first (`HitDetector.addXAxis`, `addYAxis`).
    pub(super) fn axes_at(&self, t: &ViewTransform, pos: (f64, f64), threshold: f64) -> Vec<Id> {
        let options = self.wb.options();
        let plane = Plane::of(options);
        let shown = plane.shown_axes().map(|shown| shown && self.decor.axes);
        let near = plane.axis_distances(t, crate::describe::font_size(), pos, threshold);
        [("xAxis", Opt::XSelectable), ("yAxis", Opt::YSelectable)]
            .into_iter()
            .zip(shown.into_iter().zip(near))
            .filter(|((_, option), (shown, near))| {
                *shown && near.is_some() && option.is_on(options)
            })
            .filter_map(|((label, _), _)| self.wb.construction().id(label))
            .collect()
    }

    /// The objects and then the axes that a press hits when it hits an axis,
    /// else nothing (`view.getHits()`).
    pub fn hits_with_axis(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> Vec<Id> {
        let hits = self.tool_hits(t, pos, reach);
        let axis = hits.axes().next().is_some();
        let ids = hits.list.iter().filter(|_| axis);
        ids.map(|hit| hit.id).collect()
    }

    /// What a press of the move tool takes when it hits an axis
    /// (`handleMousePressedForMoveMode`), `None` when it hits none or when
    /// another object is taken first.
    pub fn axis_to_move(
        &self,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
    ) -> Option<AxisToMove> {
        let hits = self.tool_hits(t, pos, reach);
        let axes: Vec<Id> = hits.axes().collect();
        let polygons = hits.of(|hit| hit.kind == Kind::Polygon).len();
        match (&axes[..], hits.list.len() - axes.len()) {
            ([], _) => None,
            (&[axis], 0) => Some(AxisToMove::Alone(Some(axis))),
            (_, 0) => Some(AxisToMove::Alone(None)),
            (_, others) if others > polygons => None,
            (&[axis], _) => Some(AxisToMove::OnPolygon(axis)),
            _ => Some(AxisToMove::OriginOnPolygon),
        }
    }

    /// The show/hide tool hides an axis that is hit alone; at the origin
    /// neither is (`showHideObject`: `chooseGeo`). Whether it did.
    pub fn hide_axis_at(&mut self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> bool {
        match self.tool_hits(t, pos, reach).list[..] {
            [only] if only.axis => {
                let x_axis = self.wb.construction().label(only.id) == "xAxis";
                self.show_hide_axis(x_axis)
            }
            _ => false,
        }
    }

    /// Whether a press of the tool at `pos` hits an axis.
    pub fn hits_axis(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> bool {
        self.tool_hits(t, pos, reach).axes().next().is_some()
    }

    /// Whether an axis under the pointer keeps the object `id` from being
    /// hit: a finger does not look farther than the axis, and polygons and
    /// lists give way to it.
    pub fn behind_axis(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach, id: Id) -> bool {
        let hits = self.tool_hits(t, pos, reach);
        let axis = hits.axes().next().is_some();
        axis && !hits.list.iter().any(|hit| hit.id == id)
    }
}
