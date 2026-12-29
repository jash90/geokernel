// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianControllerCompanion.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Hits.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The new points of the tools where the pointer is on a coordinate axis.
//! A tool that puts new points on objects puts one on the axis, or at its
//! crossing with another object or the other axis
//! (`getSingleIntersectionPoint`), when no other path is hit.

use super::axes::{is_conic, linear, AxisHits};
use super::*;

/// The objects a new point can be put on (`TestGeo.PATH_NO_FILL_HIT`).
pub(super) fn takes_points(c: &geo_kernel::Construction, id: Id) -> bool {
    match c.kind(id) {
        Kind::Vector | Kind::Curve | Kind::ImplicitCurve | Kind::Locus => true,
        Kind::Function => geo_kernel::algo::path::function_is_path(c, id),
        _ => is_path(c, id),
    }
}

impl App {
    /// Where a press that hits an axis puts a new point (`updateNewPoint`):
    /// at the crossing of the first two objects hit, the axes last, else on
    /// the path hit, else on the axis at `(x, y)`, at the origin in the
    /// polygon around it; `None` when it hits no axis.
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
            ..
        } = self.axis_hits(t, pos, reach);
        if axes.is_empty() {
            return None;
        }
        let c = self.wb.construction();
        let tool = self.tool.tool();
        let (mut hits, mut insides): (Vec<Id>, Vec<Id>) = others
            .into_iter()
            .filter(|&id| !matches!(c.kind(id), Kind::Point | Kind::Number | Kind::Angle))
            .partition(|&id| !self.hit_inside(id, t, pos, &reach));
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
        let polygon = |id: &Id| c.kind(*id) == Kind::Polygon;
        let region = insides.iter().copied().rev().find(polygon);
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
        Some(match (path, &axes[..], region) {
            (Some(path), ..) | (None, &[path], _) => NewPoint::OnPath {
                path: c.label(path).to_owned(),
                x,
                y,
            },
            // the origin inside a polygon (`createNewPoint` of a region)
            (.., Some(region)) => NewPoint::InRegion {
                region: c.label(region).to_owned(),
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
}
