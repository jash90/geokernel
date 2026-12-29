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
//! - A tool that puts new points on objects puts them on an axis too, see
//!   `axis_points`.

use super::axis_points::takes_points;
use super::*;
use crate::options::{Opt, Plane};

/// What a press hits when it hits an axis.
pub(super) struct AxisHits {
    /// The first of all the hits; none where that is an axis.
    first: Option<Id>,
    /// The objects hit with the axes, in the order of `Hits`, without the
    /// lists, which give way to an axis, and the polygons for the tools that
    /// do not keep them (`switchModeForRemovePolygons`).
    pub(super) others: Vec<Id>,
    /// The axes that are hit; none where another object takes their place.
    pub(super) axes: Vec<Id>,
    /// Whether a point, a text or a number takes the place of all the other
    /// hits in a tool that asks for `Hits.getTopHits`.
    pub(super) covered: bool,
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

pub(super) fn linear(kind: Kind) -> bool {
    matches!(kind, Kind::Line | Kind::Segment | Kind::Ray)
}

/// `isGeoConic`: the parts of a conic are conics too.
pub(super) fn is_conic(kind: Kind) -> bool {
    matches!(kind, Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector)
}

/// What `distance` measures alone, whatever line it has.
pub(super) fn has_own_length(kind: Kind) -> bool {
    is_conic(kind) || kind == Kind::PolyLine
}

/// The objects that `Hits.getTopHits` returns without the others.
pub(super) fn hides_others(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Point | Kind::Text | Kind::Number | Kind::Angle | Kind::InputBox
    )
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
            first: None,
            others: Vec::new(),
            axes: Vec::new(),
            covered: false,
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
        others.retain(|&id| c.kind(id) != Kind::List);
        // the outlines, then the insides
        others.sort_by_cached_key(|&id| (self.hit_inside(id, t, pos, &used), c.drawing_order(id)));
        let pressed = others.first().copied();
        others.retain(|&id| polygons || c.kind(id) != Kind::Polygon);
        // the press of the parabola tool sees the polygons too
        let first = match self.tool.tool() {
            Tool::Parabola => pressed,
            _ => others.first().copied(),
        };
        let mut covered = false;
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
            | Tool::Translate
            | Tool::AttachDetach => {
                covered = others.iter().any(|&id| hides_others(c.kind(id)));
                others.retain(|&id| !covered || hides_others(c.kind(id)));
            }
            _ => {}
        }
        AxisHits {
            first,
            others,
            axes,
            covered,
            reach: used,
        }
    }

    /// Whether the press hits the inside of `id` and not its outline
    /// (`getLastHitType`).
    pub(super) fn hit_inside(
        &self,
        id: Id,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
    ) -> bool {
        let c = self.wb.construction();
        let hit = |threshold| hit::hit(c, id, t, pos, threshold, reach);
        matches!(c.kind(id), Kind::Text | Kind::FunctionNVar)
            || hit(reach.threshold).or_else(|| hit(reach.retry?)) == Some(hit::HitType::Filling)
    }

    /// Whether a click that hits `seen` makes a point there although the
    /// axis is not picked (`switchModeForMousePressedND`).
    fn places_point_over_axis(&self, seen: &AxisHits) -> bool {
        let c = self.wb.construction();
        let tool = self.tool.tool();
        let picks = self.tool.picks();
        match tool {
            Tool::Midpoint | Tool::AngleFixed | Tool::RigidPolygon | Tool::VectorPolygon => true,
            // the focus, where the first hit is no line
            Tool::Parabola => {
                self.presses_focus(seen) && !picks.iter().any(|pick| pick.kind() == Kind::Point)
            }
            Tool::Parallel | Tool::Perpendicular => {
                new_points_on_objects(tool, picks)
                    && seen.first.is_none_or(|id| takes_points(c, id))
            }
            _ => new_points_on_objects(tool, picks),
        }
    }

    /// Whether the parabola tool, which has its focus, makes another free
    /// point: its press does not ask for the focus.
    pub(super) fn spares_focus(&self, seen: &AxisHits) -> bool {
        let mut picks = self.tool.picks().iter();
        self.tool.tool() == Tool::Parabola
            && self.presses_focus(seen)
            && picks.any(|pick| pick.kind() == Kind::Point)
    }

    /// Whether a press of the parabola tool on an axis makes a free point:
    /// the first hit is no line, and no point is hit.
    fn presses_focus(&self, seen: &AxisHits) -> bool {
        let c = self.wb.construction();
        seen.first.is_some_and(|id| !linear(c.kind(id)))
            && !seen.others.iter().any(|&id| c.kind(id) == Kind::Point)
    }

    /// Whether a click on `id`, which the tool has picked or could pick,
    /// makes a point there instead: with a line picked, a click on that line
    /// too makes the point of the parallel (`createNewPointForModeOther`).
    pub(super) fn makes_point_over(&self, id: Id, seen: &AxisHits) -> bool {
        let kind = self.wb.construction().kind(id);
        match self.tool.tool() {
            tool @ (Tool::Parallel | Tool::Perpendicular | Tool::Compasses) => {
                kind != Kind::Point
                    && self.is_picked(id)
                    && new_points_on_objects(tool, self.tool.picks())
            }
            Tool::Parabola => self.places_point_over_axis(seen),
            _ => false,
        }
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
        if seen.covered {
            return None;
        }
        if let (Tool::Intersect, Some(first)) = (tool, picks.first()) {
            // One line of the hits is taken, then one conic, one function;
            // two objects of a kind are intersected before a line.
            let same = |id| {
                cut_of(c.kind(id)) == cut_of(first.kind())
                    && (is_conic(first.kind()) || first.kind() == Kind::Function)
                    && !self.is_picked(id)
            };
            let good = |id| {
                !matches!(c.kind(id), Kind::Curve | Kind::ImplicitCurve)
                    && cut_of(c.kind(id)).is_some()
            };
            let taken =
                |&id: &Id| linear(c.kind(id)) || same(id) || self.is_picked(nearest) && good(id);
            return (!seen.others.iter().any(taken)).then_some(nearest);
        }
        if self.places_point_over_axis(seen) && !matches!(tool, Tool::Custom(_)) {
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
                // taken with the axis, which gives the direction
                (Tool::Polar, Kind::Vector) => false,
                (Tool::Tangents, Kind::Function | Kind::Curve | Kind::ImplicitCurve) => true,
                (Tool::Distance, _) if has_own_length(kind) => {
                    picks.is_empty() || seen.axes.iter().all(|&axis| self.is_picked(axis))
                }
                // `GeoFunctionNVar` is `Transformable`
                (_, Kind::FunctionNVar) if tool.is_transform() => {
                    self.tool.accepts_object(c.label(id), Kind::Function)
                }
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

    /// Picks what the tool takes along with the axis: a vector, which
    /// `polarLine` selects first, or the conic that `intersect` cuts with
    /// the axis rather than an object of a later branch picked before.
    pub(super) fn pick_with_axis(&mut self, seen: &AxisHits) {
        let c = self.wb.construction();
        let hit = |wanted: fn(Kind) -> bool| {
            let id = seen.others.iter().copied().find(|&id| wanted(c.kind(id)))?;
            Some(Pick::Object {
                label: c.label(id).to_owned(),
                kind: c.kind(id),
            })
        };
        let along = match (self.tool.tool(), self.tool.picks()) {
            (Tool::Polar, []) => hit(|kind| kind == Kind::Vector),
            (Tool::Intersect, [first]) if cut_of(first.kind()) > cut_of(Kind::Conic) => {
                hit(is_conic)
            }
            _ => None,
        };
        if let Some(pick) = along {
            self.tool.keep_only(pick);
        }
    }

    /// Whether a click that hits an axis the tool does not take, and the
    /// object `id`, does nothing at all.
    pub(super) fn axis_blocks(&self, id: Option<Id>, seen: &AxisHits) -> bool {
        let tool = self.tool.tool();
        if tool == Tool::Intersect {
            return false;
        }
        let c = self.wb.construction();
        // A point of the radius can be the centre of the circle too.
        let center = tool == Tool::Compasses && self.tool.picks().len() == 2;
        // A circle picked to be inverted is its mirror then, which ends it.
        let given_back = |id| seen.covered || tool == Tool::ReflectCircle && is_conic(c.kind(id));
        if let Some(id) = id.filter(|&id| self.is_picked(id) && !given_back(id)) {
            // `addToSelectionList`: hit with an axis nothing is given back
            return !center && !self.tool.closes_on(c.label(id));
        }
        if self.places_point_over_axis(seen) {
            return false;
        }
        id.is_none_or(|id| {
            !self.accepts_tool_hit(id)
                && !matches!(tool, Tool::Compasses | Tool::Parabola)
                && !(tool == Tool::Distance && has_own_length(c.kind(id)))
        })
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

    /// The show/hide tool hides an axis that is hit alone; at the origin
    /// neither is (`showHideObject`: `chooseGeo`). Whether it did.
    pub fn hide_axis_at(&mut self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> bool {
        let seen = self.axis_hits(t, pos, reach);
        let c = self.wb.construction();
        match (&seen.others[..], &seen.axes[..]) {
            ([], &[axis]) => self.show_hide_axis(c.label(axis) == "xAxis"),
            _ => false,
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
