// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianControllerCompanion.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Hits.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The new points of the tools (`updateNewPoint`): at the crossing of the
//! first two objects hit (`getSingleIntersectionPoint`), else on the path
//! hit, for Point on Object also in the region, else free. A coordinate
//! axis is a line there, the last one hit.

use super::axes::{is_conic, linear};
use super::hits::{Hit, PressHits};
use super::*;

/// The objects a new point can be put on (`GeoElement.isPath`).
pub(super) fn is_a_path(c: &geo_kernel::Construction, id: Id) -> bool {
    match c.kind(id) {
        Kind::Vector | Kind::Curve | Kind::ImplicitCurve | Kind::Locus => true,
        Kind::Function => geo_kernel::algo::path::function_is_path(c, id),
        _ => is_path(c, id),
    }
}

impl App {
    /// What a new point made by a click at `pos` (in the area, `t` the view
    /// it was made in) is (`EuclidianController.getNewPoint`; spec E2). The
    /// position is captured to the grid (`transformCoords`). Only the tools
    /// that allow it put points on objects (`new_points_on_objects`). A
    /// point under the pointer is not this function's business: the tool
    /// picks it.
    pub fn new_point_at(&mut self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> NewPoint {
        let hits = self.tool_hits(t, pos, reach);
        self.new_point(&hits, t, pos)
    }

    /// The new point of a press that hits `hits`.
    pub(super) fn new_point(
        &mut self,
        hits: &PressHits,
        t: &ViewTransform,
        pos: (f64, f64),
    ) -> NewPoint {
        let (x, y) = self
            .snap(t.xscale(), t.yscale())
            .apply(t.screen_to_world(pos.0, pos.1));
        let tool = self.tool.tool();
        if !new_points_on_objects(tool, self.tool.picks()) {
            return NewPoint::Free(x, y);
        }
        let on_object = tool == Tool::PointOnObject;
        let c = self.wb.construction();
        // `Hits.removeSliders`; an integral is a number that stays
        let mut list = hits.of(|hit| hit.kind != Kind::Point && !hit::is_slider(c, hit.id));
        let point_tool = matches!(tool, Tool::Point | Tool::ComplexNumber);
        if !on_object {
            // `Hits.keepOnlyHitsForNewPointMode`: a polygon with a side that
            // is hit too
            let sides = list.iter().filter_map(|hit| c.output_owner(hit.id));
            let owners: Vec<Id> = sides.collect();
            let stays = |hit: &Hit| !point_tool && owners.contains(&hit.id);
            list.retain(|hit| hit.kind != Kind::Polygon || stays(hit));
        }
        if point_tool {
            // `Hits.removeConicsHitOnFilling`
            list.retain(|hit| !(hit.inside && is_conic(hit.kind)));
        }
        if let [a, b, ..] = list[..] {
            if let Some(crossing) = self.single_crossing(a.id, b.id, t, pos, &hits.reach, (x, y)) {
                return crossing;
            }
        }
        let c = self.wb.construction();
        let mut region = None;
        if on_object {
            let regions = |hit: &Hit| hit.kind == Kind::Polygon || is_conic(hit.kind);
            region = self.choose(&hits.of(regions));
            let on_side = |id: &Id| {
                c.kind(*id) == Kind::Polygon && hit::polygon_boundary(c, *id, t, pos, &hits.reach)
            };
            if let Some(polygon) = region.filter(on_side) {
                let path = c.label(polygon).to_owned();
                return NewPoint::OnPath { path, x, y };
            }
            list.retain(|hit| hit.kind != Kind::Polygon);
        }
        // `TestGeo.PATH_NO_FILL_HIT`; Point on Object takes an inequality in
        // one variable for a region
        list.retain(|hit| {
            is_a_path(c, hit.id)
                && !(hit.inside && is_conic(hit.kind))
                && !(on_object && c.is_boolean_function(hit.id))
        });
        match (self.choose(&list), region) {
            (Some(path), _) => NewPoint::OnPath {
                path: c.label(path).to_owned(),
                x,
                y,
            },
            (None, Some(region)) => NewPoint::InRegion {
                region: c.label(region).to_owned(),
                x,
                y,
            },
            _ => NewPoint::Free(x, y),
        }
    }

    /// The crossing of `a` and `b` nearest `at`
    /// (`EuclidianControllerCompanion.getSingleIntersectionPoint`), if they
    /// have one that is defined; of a curve and a line every crossing.
    fn single_crossing(
        &mut self,
        a: Id,
        b: Id,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
        at: (f64, f64),
    ) -> Option<NewPoint> {
        let c = self.wb.construction();
        // `isRealValuedFunction`: a number is a constant function, an
        // inequality none
        let graph = |id| match c.kind(id) {
            Kind::Number | Kind::Angle => Some(Kind::Function),
            _ if c.is_boolean_function(id) => None,
            kind => Some(kind),
        };
        let pair = [graph(a)?, graph(b)?];
        let other = match pair {
            [line, other] | [other, line] if linear(line) => other,
            [a, b] if a == b || is_conic(a) && is_conic(b) => a,
            _ => return None,
        };
        if !linear(other) && !is_conic(other) && !matches!(other, Kind::Function | Kind::Curve) {
            return None;
        }
        if linear(pair[0]) && linear(pair[1]) && same_line(c, a, b) {
            return None;
        }
        // EuclidianControllerCompanion.getSingleIntersectionPoint skips
        // equal conics. The tool can still place a point on the top path.
        if is_conic(pair[0])
            && is_conic(pair[1])
            && geo_kernel::algo::predicate::objects_equal(c, a, b)
        {
            return None;
        }
        let single = cuts_single(pair[0], pair[1]) || is_conic(other);
        // the command names a conic before a line, and a line before a curve
        let turned =
            linear(pair[0]) && is_conic(pair[1]) || pair[0] == Kind::Curve && linear(pair[1]);
        let (a, b) = if turned { (b, a) } else { (a, b) };
        let definition = self.crossing_definition(a, b, single, t, at);
        let points = self.wb.probe_points(&definition);
        (*points.first()?)?;
        let c = self.wb.construction();
        let is_taken = |label: &str| c.id(label).is_some();
        let label = crate::labels::next_label(Kind::Point, is_taken);
        let mut line = format!("{label} = {definition}");
        label_each_output(c, std::slice::from_mut(&mut line), Kind::Point, &is_taken);
        let (names, _) = line.split_once(" = ")?;
        let names = names.trim_matches(['{', '}']).split(", ");
        let hit = names
            .zip(points)
            .find(|(_, point)| point.is_some_and(|at| self.hits_drawn_point(t, pos, reach, at)));
        let hit = hit.map(|(name, _)| name.to_owned());
        Some(NewPoint::Crossing { line, hit })
    }

    /// Whether the pointer hits `new_point` once it is made. A tool takes
    /// the point from the hits of the release, where something else is hit
    /// as well (`addPointCreatedForMouseReleased`): it does not take one that
    /// its path, its crossing or the grid puts farther away.
    pub(super) fn hits_new_point(
        &mut self,
        new_point: &NewPoint,
        hits: &PressHits,
        t: &ViewTransform,
        pos: (f64, f64),
    ) -> bool {
        let definition = match new_point {
            _ if hits.list.is_empty() => return true,
            NewPoint::Free(x, y) | NewPoint::InRegion { x, y, .. } => {
                return self.hits_drawn_point(t, pos, &hits.reach, (*x, *y))
            }
            NewPoint::Crossing { hit, .. } => return hit.is_some(),
            NewPoint::OnPath { path, x, y } => format!("ClosestPoint({path}, ({x}, {y}))"),
        };
        // the last point: the pointer can be a point of its own before it
        let at = self.wb.probe_points(&definition).pop().flatten();
        at.is_none_or(|at| self.hits_drawn_point(t, pos, &hits.reach, at))
    }

    /// Whether a press at `pos` hits a new point at `at` or its label, one
    /// letter that is drawn from 4 pixels right of it and 10 above it
    /// (`DrawPoint.addLabelOffset`, `Drawable.hitLabel`).
    fn hits_drawn_point(
        &self,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
        at: (f64, f64),
    ) -> bool {
        let (x, y) = t.world_to_screen(at.0, at.1);
        let size = f64::from(crate::describe::font_size());
        let (right, up) = (pos.0 - x - 4.0, y - 10.0 - pos.1);
        let on_label = (0.0..0.6 * size).contains(&right) && (-0.2 * size..size).contains(&up);
        let labelled = self.wb.labeling() != crate::defaults::Labeling::Off;
        on_label && labelled || hits_point(t, pos, reach, at)
    }
}

/// Whether the lines, segments or rays `a` and `b` lie on one line
/// (`GeoVec3D.linDep`).
fn same_line(c: &geo_kernel::Construction, a: Id, b: Id) -> bool {
    let line = |id| {
        let line = match c.value(id) {
            Value::Line { a, b, c } | Value::Ray { a, b, c, .. } => [a, b, c],
            Value::Segment { x1, y1, x2, y2 } => [y1 - y2, x2 - x1, x1 * y2 - x2 * y1],
            _ => return None,
        };
        let size = line.iter().fold(0.0, |size: f64, n| size.max(n.abs()));
        Some(line.map(|n| n / size))
    };
    let (Some(a), Some(b)) = (line(a), line(b)) else {
        return false;
    };
    let same = |i: usize, j: usize| {
        (a[i] * b[j] - b[i] * a[j]).abs() <= geo_kernel::tol::STANDARD_PRECISION
    };
    same(0, 1) && same(1, 2) && same(2, 0)
}

/// Whether a press at `pos` hits a new point at `at` (`DrawPoint.hit`).
fn hits_point(t: &ViewTransform, pos: (f64, f64), reach: &Reach, at: (f64, f64)) -> bool {
    let (x, y) = t.world_to_screen(at.0, at.1);
    (x - pos.0).hypot(y - pos.1) <= reach.threshold + reach.point_min
}
