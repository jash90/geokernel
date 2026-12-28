// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianControllerCompanion.java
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
//! - A tool that puts new points on objects puts one on the axis, or at its
//!   crossing with another object or the other axis
//!   (`getSingleIntersectionPoint`), when no other path is hit.

use super::*;
use crate::options::{Opt, Plane};

/// What a press hits when it hits an axis.
pub(super) struct AxisHits {
    /// The objects hit with the axes, in the order of `Hits`, without the
    /// lists, which give way to an axis, and the polygons for the tools that
    /// do not keep them (`switchModeForRemovePolygons`).
    pub(super) others: Vec<Id>,
    /// The axes that are hit; none where another object takes their place.
    pub(super) axes: Vec<Id>,
    /// The reach that hits the same objects: an axis within the first
    /// square of a finger leaves no second one.
    pub(super) reach: Reach,
}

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

fn linear(kind: Kind) -> bool {
    matches!(kind, Kind::Line | Kind::Segment | Kind::Ray)
}

/// `isGeoConic`: the parts of a conic are conics too.
fn is_conic(kind: Kind) -> bool {
    matches!(kind, Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector)
}

/// The objects a new point can be put on (`TestGeo.PATH_NO_FILL_HIT`).
fn takes_points(c: &geo_kernel::Construction, id: Id) -> bool {
    match c.kind(id) {
        Kind::Vector | Kind::Curve | Kind::ImplicitCurve => true,
        Kind::Function => geo_kernel::algo::path::function_is_path(c, id),
        _ => is_path(c, id),
    }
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
        let polygons = matches!(
            self.tool.tool(),
            Tool::Move | Tool::PointOnObject | Tool::AttachDetach
        );
        others.retain(|&id| match c.kind(id) {
            Kind::List => false,
            Kind::Polygon => polygons,
            _ => true,
        });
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
        if tool == Tool::Intersect {
            return false;
        }
        // A point of the radius can be the centre of the circle too.
        let center = tool == Tool::Compasses && self.tool.picks().len() == 2;
        if let Some(id) = id.filter(|&id| self.is_picked(id)) {
            // `addToSelectionList`: hit with an axis nothing is given back
            return !center && !self.tool.closes_on(self.wb.construction().label(id));
        }
        if self.places_point_over_axis() {
            return false;
        }
        id.is_none_or(|id| {
            !self.accepts_tool_hit(id) && !matches!(tool, Tool::Compasses | Tool::Parabola)
        })
    }

    /// Where a press that hits an axis puts a new point (`updateNewPoint`):
    /// at the crossing of the first two objects hit, the axes last, else on
    /// the path hit, else on the axis at `(x, y)`; `None` when it hits no
    /// axis.
    pub(super) fn new_point_on_axis(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
        (x, y): (f64, f64),
    ) -> Option<NewPoint> {
        let AxisHits {
            others,
            axes,
            reach,
        } = self.axis_hits(t, pos, reach);
        if axes.is_empty() {
            return None;
        }
        let c = self.wb.construction();
        let tool = self.tool.tool();
        let inside = |&id: &Id| {
            let hit = |threshold| hit::hit(c, id, t, pos, threshold, &reach);
            hit(reach.threshold).or_else(|| hit(reach.retry?)) == Some(hit::HitType::Filling)
        };
        // `Hits`: the outlines, then the insides, then the axes.
        let (mut hits, mut insides): (Vec<Id>, Vec<Id>) = others
            .into_iter()
            .filter(|&id| !matches!(c.kind(id), Kind::Point | Kind::Number | Kind::Angle))
            .partition(|id| !inside(id));
        hits.sort_by_key(|&id| c.drawing_order(id));
        insides.sort_by_key(|&id| c.drawing_order(id));
        let outlines = hits.len();
        if matches!(tool, Tool::Point | Tool::ComplexNumber) {
            // `Hits.removeConicsHitOnFilling`
            insides.retain(|&id| !is_conic(c.kind(id)));
        }
        let side_of = insides.iter().copied().find(|&id| {
            tool == Tool::PointOnObject
                && c.kind(id) == Kind::Polygon
                && hit::polygon_boundary(c, id, t, pos, &reach)
        });
        hits.append(&mut insides);
        hits.extend(&axes);
        if let [a, b, ..] = hits[..] {
            if let Some(crossing) = self.single_crossing(a, b, t, (x, y)) {
                return Some(crossing);
            }
        }
        let c = self.wb.construction();
        let path = side_of.or_else(|| {
            hit::pick(c, t, pos, &reach, None, |id| {
                hits[..outlines].contains(&id) && takes_points(c, id)
            })
        });
        Some(match (path, &axes[..]) {
            (Some(path), _) | (None, &[path]) => NewPoint::OnPath {
                path: c.label(path).to_owned(),
                x,
                y,
            },
            _ => NewPoint::Free(x, y),
        })
    }

    /// The crossing of `a` and `b` nearest `at`
    /// (`EuclidianControllerCompanion.getSingleIntersectionPoint`), if they
    /// have one that is defined.
    fn single_crossing(
        &mut self,
        a: Id,
        b: Id,
        t: &ViewTransform,
        at: (f64, f64),
    ) -> Option<NewPoint> {
        let c = self.wb.construction();
        let pair = [c.kind(a), c.kind(b)];
        let other = match pair {
            [line, other] | [other, line] if linear(line) => other,
            [a, b] if a == b || is_conic(a) && is_conic(b) => a,
            _ => return None,
        };
        if !linear(other) && !is_conic(other) && !matches!(other, Kind::Function | Kind::Curve) {
            return None;
        }
        let single = cuts_single(pair[0], pair[1]) || is_conic(other);
        // the command names a conic before a line, and a line before a curve
        let turned =
            linear(pair[0]) && is_conic(pair[1]) || pair[0] == Kind::Curve && linear(pair[1]);
        let (a, b) = if turned { (b, a) } else { (a, b) };
        let definition = self.crossing_definition(a, b, single, t, at);
        self.wb.probe_point(&definition)?;
        Some(NewPoint::Crossing(definition))
    }

    /// The objects and then the axes that a press hits when it hits an axis,
    /// else nothing (`view.getHits()`).
    pub fn hits_with_axis(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> Vec<Id> {
        let AxisHits { others, axes, .. } = self.axis_hits(t, pos, reach);
        if axes.is_empty() {
            return Vec::new();
        }
        others.into_iter().chain(axes).collect()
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
        let AxisHits { others, axes, .. } = self.axis_hits(t, pos, reach);
        let c = self.wb.construction();
        let polygons = others.iter().all(|&id| c.kind(id) == Kind::Polygon);
        match (&axes[..], others.is_empty()) {
            ([], _) => None,
            (&[axis], true) => Some(AxisToMove::Alone(Some(axis))),
            (_, true) => Some(AxisToMove::Alone(None)),
            (&[axis], false) if polygons => Some(AxisToMove::OnPolygon(axis)),
            (_, false) if polygons => Some(AxisToMove::OriginOnPolygon),
            _ => None,
        }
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
