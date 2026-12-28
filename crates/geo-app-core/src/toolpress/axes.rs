// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HitDetector.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Hits.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! What a construction tool does with the coordinate axes under the
//! pointer. The axes are no objects of the construction: a press looks for
//! them here, after the objects (`HitDetector.setHits`).
//!
//! - A shown axis is hit within the threshold of the pointer, for a finger
//!   within the larger one when the first square meets nothing at all.
//! - A tool takes an axis as the line it is, but only when no other object
//!   it could take there is hit (`chooseGeo`: `removeAxes`): of an axis and
//!   a line on it, the line. At the origin both axes are hit, so the tool
//!   takes neither, unless one of them is picked already.
//! - An axis under the pointer makes the click one on something: the tools
//!   that place a point on empty space only place none there.

use super::*;
use crate::options::{Opt, Plane};

/// What a press hits when it hits an axis.
pub(super) struct AxisHits {
    /// The objects hit with the axes, in the order of `Hits`, without the
    /// polygons and lists, which give way to an axis.
    pub(super) others: Vec<Id>,
    /// The axes that are hit; none where another object takes their place.
    pub(super) axes: Vec<Id>,
    /// The reach that hits the same objects: an axis within the first
    /// square of a finger leaves no second one.
    pub(super) reach: Reach,
}

fn linear(kind: Kind) -> bool {
    matches!(kind, Kind::Line | Kind::Segment | Kind::Ray)
}

/// The bits of `GeoLine.getSlope`, by which `Hits.removeParallelLines`
/// tells the lines apart: a line drawn from right to left has the slope 0,
/// the x-axis -0.
fn slope_bits(c: &geo_kernel::Construction, id: Id) -> Option<u64> {
    let (a, b) = match c.value(id) {
        Value::Line { a, b, .. } | Value::Ray { a, b, .. } => (a, b),
        Value::Segment { x1, y1, x2, y2 } => (y1 - y2, x2 - x1),
        _ => return None,
    };
    let slope = if b.abs() <= geo_kernel::tol::STANDARD_PRECISION {
        f64::NAN
    } else {
        -a / b
    };
    Some(slope.to_bits())
}

impl App {
    /// The shown axes that a square of half-width `threshold` around `pos`
    /// meets, the x-axis first (`HitDetector.addXAxis`, `addYAxis`).
    fn axes_at(&self, t: &ViewTransform, pos: (f64, f64), threshold: f64) -> Vec<Id> {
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

    /// The axes under the pointer and what is hit with them, as the active
    /// tool sees them.
    pub(super) fn axis_hits(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> AxisHits {
        let none = AxisHits {
            others: Vec::new(),
            axes: Vec::new(),
            reach: *reach,
        };
        let farthest = reach.retry.unwrap_or(reach.threshold);
        if self.axes_at(t, pos, farthest).is_empty() {
            return none;
        }
        let c = self.wb.construction();
        let hittable = |id| self.hittable(id) && self.wb.selection_allowed(id);
        let square = |threshold: f64| {
            let reach = Reach {
                threshold,
                retry: None,
                ..*reach
            };
            let mut others = hit::hits(c, t, pos, &reach, |id| {
                c.kind(id) != Kind::Text && hittable(id)
            });
            others.extend(self.text_at(pos, None, hittable));
            (others, self.axes_at(t, pos, threshold))
        };
        let (mut others, mut axes) = square(reach.threshold);
        let mut used = Reach {
            retry: None,
            ..*reach
        };
        if let (true, true, Some(retry)) = (others.is_empty(), axes.is_empty(), reach.retry) {
            (others, axes) = square(retry);
            used = *reach;
        }
        let covered = |&id: &Id| c.kind(id) == Kind::Image || c.drawing_style(id).layer > 0;
        if axes.is_empty() || others.iter().any(covered) {
            return none;
        }
        others.retain(|&id| !matches!(c.kind(id), Kind::Polygon | Kind::List));
        match self.tool.tool() {
            Tool::Intersect => {
                // `intersect`: of three hits the axes go, then parallel lines
                if others.len() + axes.len() > 2 {
                    return none;
                }
                let along =
                    |id| slope_bits(c, id).is_some_and(|m| slope_bits(c, axes[0]) == Some(m));
                others.retain(|&id| !along(id));
            }
            Tool::Relation
            | Tool::Tangents
            | Tool::Polar
            | Tool::Angle
            | Tool::ReflectPoint
            | Tool::ReflectLine
            | Tool::ReflectCircle
            | Tool::Rotate
            | Tool::Dilate
            | Tool::Translate => {
                // `Hits.getTopHits`: points, texts and numbers come alone
                let top = |&id: &Id| {
                    matches!(
                        c.kind(id),
                        Kind::Point | Kind::Text | Kind::Number | Kind::Angle | Kind::InputBox
                    )
                };
                if others.iter().any(top) {
                    return none;
                }
            }
            _ => {}
        }
        AxisHits {
            others,
            axes,
            reach: used,
        }
    }

    /// Whether a click on an axis makes a point there although the axis is
    /// not picked (`switchModeForMousePressedND`).
    fn places_point_over_axis(&self) -> bool {
        let tool = self.tool.tool();
        new_points_on_objects(tool, self.tool.picks())
            || matches!(
                tool,
                Tool::Midpoint | Tool::AngleFixed | Tool::RigidPolygon | Tool::VectorPolygon
            )
    }

    fn is_picked(&self, id: Id) -> bool {
        let label = self.wb.construction().label(id);
        self.tool.picks().iter().any(|pick| pick.label() == label)
    }

    /// The axis the tool picks, or gives back, with a click that hits `seen`.
    pub(super) fn axis_pick(&self, seen: &AxisHits) -> Option<Id> {
        let c = self.wb.construction();
        let tool = self.tool.tool();
        let picks = self.tool.picks();
        let &nearest = seen.axes.first()?;
        if let (Tool::Intersect, Some(first)) = (tool, picks.first()) {
            // One line of the hits is taken, then one conic, one function;
            // two objects of a kind are intersected before a line.
            let same = |id| {
                cut_of(c.kind(id)) == cut_of(first.kind())
                    && matches!(first.kind(), Kind::Circle | Kind::Conic | Kind::Function)
                    && !self.is_picked(id)
            };
            let taken = |&id: &Id| {
                linear(c.kind(id))
                    || same(id)
                    || self.is_picked(nearest) && cut_of(c.kind(id)).is_some()
            };
            return (!seen.others.iter().any(taken)).then_some(nearest);
        }
        if self.places_point_over_axis() && !matches!(tool, Tool::Custom(_)) {
            return None;
        }
        let points = |kind| kind == Kind::Point;
        if tool == Tool::Parabola
            && !seen.others.is_empty()
            && !seen.others.iter().any(|&id| points(c.kind(id)))
            && !picks.iter().any(|pick| points(pick.kind()))
        {
            // The first hit is no line: the press made the focus there.
            return None;
        }
        if let ([], [axis]) = (&seen.others[..], &seen.axes[..]) {
            if self.is_picked(*axis) {
                // Hit alone it is given back, but the first object of these
                // transformations is not looked for again.
                let kept = tool.is_transform() && tool != Tool::ReflectLine;
                return (!kept).then_some(*axis);
            }
        }
        let rival = |&id: &Id| {
            let kind = c.kind(id);
            let taken = match (tool, kind) {
                (Tool::Relation, _) => true,
                // looked for after the lines
                (Tool::Slope | Tool::Parallel | Tool::Perpendicular, Kind::Function)
                | (Tool::Angle, Kind::Vector) => false,
                (Tool::Tangents, Kind::Function | Kind::Curve | Kind::ImplicitCurve) => true,
                (Tool::Distance, Kind::Conic | Kind::PolyLine) => picks.is_empty(),
                _ => linear(kind) || self.accepts_tool_hit(id),
            };
            taken && !self.is_picked(id)
        };
        if seen.others.iter().any(rival) {
            return None;
        }
        let mut free = seen
            .axes
            .iter()
            .copied()
            .filter(|&axis| !self.is_picked(axis) && self.accepts_tool_hit(axis));
        match (free.next(), free.next()) {
            (Some(axis), None) => Some(axis),
            _ => None,
        }
    }

    /// Whether a click that hits an axis the tool does not take, and the
    /// object `id`, does nothing at all.
    pub(super) fn axis_blocks(&self, id: Option<Id>) -> bool {
        let tool = self.tool.tool();
        if tool == Tool::Intersect || self.places_point_over_axis() {
            return false;
        }
        // A point of the radius can be the centre of the circle too.
        let center = tool == Tool::Compasses && self.tool.picks().len() == 2;
        id.is_none_or(|id| {
            self.is_picked(id) && !center
                || !self.accepts_tool_hit(id) && !matches!(tool, Tool::Compasses | Tool::Parabola)
        })
    }

    /// Whether a press of the tool at `pos` hits an axis.
    pub fn hits_axis(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> bool {
        !self.axis_hits(t, pos, reach).axes.is_empty()
    }

    /// Whether an axis under the pointer keeps the object `id` from being
    /// hit: a finger does not look farther than the axis, and polygons and
    /// lists give way to it.
    pub fn behind_axis(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach, id: Id) -> bool {
        let seen = self.axis_hits(t, pos, reach);
        !seen.axes.is_empty() && !seen.others.contains(&id)
    }
}
