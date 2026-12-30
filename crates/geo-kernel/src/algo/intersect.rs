//! Intersection points of lines, circles and general conics.
//!
//! Line/conic intersections share the permutation of the computed roots.
//! A point that lies on both objects by construction starts in slot one.
//! A labelled second slot survives when the roots coincide.

// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersect.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectConics.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectLineConic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectPathPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectSingle.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoAngularBisectorPoints.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoCircleTwoPoints.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoCircleThreePoints.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDispatcher.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectLines.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoJoinPoints.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLinePointLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoOrthoLinePointLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdIntersect.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTangentLineND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTangentPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTangentPointND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec3D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoQuadricND.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use crate::algo::arc::ArcDef;
use crate::algo::conic_nd::{ConicData, ConicType};
use crate::algo::conic_parts::ConicPartDef;
use crate::algo::general_conic::GeneralConicDef;
use crate::algo::lines::{self, LineDef};
use crate::algo::path::PathDef;
use crate::algo::point::PointDef;
use crate::algo::{conic::ConicDef, Group};
use crate::kernel::{point_at_infinity, Construction, Def, Id, Kind, Value};
use crate::tol::{MAX_PRECISION, MIN_PRECISION, STANDARD_PRECISION};

#[path = "intersect_boundary.rs"]
pub(crate) mod boundary;
pub use boundary::BoundaryDef;
#[path = "intersect_common_tangents.rs"]
pub(crate) mod common_tangents;
#[path = "intersect_conics.rs"]
pub(super) mod conics;
pub(crate) use conics::polynomial_roots;
pub(super) use conics::{bracketed_root, complex_roots, graph_roots, polynomial_analysis_roots};
#[path = "intersect_curves.rs"]
pub(crate) mod curves;
#[path = "intersect_function_roots.rs"]
pub(super) mod function_roots;
#[path = "intersect_functions.rs"]
pub(crate) mod functions;
#[path = "intersect_growth.rs"]
pub(crate) mod growth;
#[path = "intersect_line_conic.rs"]
pub(crate) mod line_conic_state;
#[path = "intersect_pair.rs"]
pub(crate) mod pair;
#[path = "intersect_tangent_state.rs"]
pub(crate) mod tangent_state;

/// `Kernel.INV_MAX_DOUBLE_PRECISION`.
const INV_MAX_DOUBLE_PRECISION: f64 = 1e15;

/// Line/line intersection ignores a numeric third argument in GeoGebra.
pub(crate) fn parse_lines(
    c: &Construction,
    first: Id,
    second: Id,
    index: Option<&str>,
) -> Option<Result<Def, String>> {
    let (a, b) = (c.kind(first), c.kind(second));
    if !(super::CARRIERS.contains(&a) && super::CARRIERS.contains(&b)) {
        return None;
    }
    if let Some(text) = index {
        let valid = crate::expr::plain_number(text).is_some()
            || c.id(text).is_some_and(|id| c.kind(id).is_number());
        if !valid {
            return Some(Err(format!("intersection index `{text}` is not a number")));
        }
    }
    Some(Ok(if (a, b) == (Kind::Line, Kind::Line) {
        Def::IntersectLines(first, second)
    } else {
        Def::Point(PointDef::LineIntersection { first, second })
    }))
}

/// The points of two objects, one for every one of `count` labels, where the
/// command makes fewer: the roots of a function and the points of a curve keep
/// a point for each name of a file (`OutputHandler.adjustOutputSize`,
/// `AlgoRootsPolynomial.setLabels`). `None` for any other command.
pub(crate) fn named_points(
    c: &Construction,
    name: &str,
    args: &[&str],
    count: usize,
) -> Option<Vec<Def>> {
    if args.len() != 2 || count > curves::CurveIntersection::MAX_SAVED_SLOTS {
        return None;
    }
    if let Some(curve) = curves::CurveIntersection::unseeded_pair(c, name, args) {
        return (curve.root_count(c) <= count).then(|| curve.saved_slots(count));
    }
    if let Some(defs) = functions::FunctionIntersection::named(c, name, args, count) {
        return Some(
            defs.into_iter()
                .map(boundary::BoundaryDef::function)
                .collect(),
        );
    }
    let mut defs = boundary::parse_multi(c, name, args)?;
    let first = *defs.first().filter(|def| def.is_implicit())?;
    if defs.len() > count {
        return None;
    }
    for slot in defs.len()..count {
        defs.push(first.grown_slot(slot)?);
    }
    Some(defs.into_iter().map(Def::IntersectBoundary).collect())
}

/// Output slots for an unindexed line/conic intersection in either order.
pub(crate) fn parse_multi(c: &Construction, name: &str, args: &[&str]) -> Option<Vec<Def>> {
    if let Some(defs) = common_tangents::parse_multi(c, name, args) {
        return Some(defs);
    }
    if let Some(defs) = functions::FunctionIntersection::multi(c, name, args) {
        return Some(
            defs.into_iter()
                .map(boundary::BoundaryDef::function)
                .collect(),
        );
    }
    if let Some(def) = pair::PairDef::multi(c, name, args) {
        return Some(
            (0..4)
                .map(|slot| Def::IntersectConics(def.with_slot(slot)))
                .collect(),
        );
    }
    if let Some(defs) = boundary::parse_multi(c, name, args) {
        return Some(defs.into_iter().map(Def::IntersectBoundary).collect());
    }
    let ("Intersect", [first, second]) = (name, args) else {
        return None;
    };
    let (first, second) = (c.id(first)?, c.id(second)?);
    let d = line_conic_state::LineConicDef::pair(c, first, second)?;
    let mut defs = vec![Def::IntersectLineConic(d)];
    if d.tangent(c).is_none() {
        defs.push(Def::IntersectLineConic(
            line_conic_state::LineConicDef::new(d.line, d.conic, pair::Output::Slot(1)),
        ));
    }
    Some(defs)
}

pub(crate) fn saved_interval(
    c: &mut Construction,
    args: &[&str],
) -> Option<Result<BoundaryDef, String>> {
    if args.len() != 4 {
        return None;
    }
    let defs = functions::FunctionIntersection::selected(c, args)?;
    Some(defs.and_then(|defs| {
        let Some(Def::IntersectBoundary(def)) =
            defs.first().copied().map(boundary::BoundaryDef::function)
        else {
            return Err("invalid interval intersection".into());
        };
        Ok(def)
    }))
}

/// Whether this line/circle output has coordinates at creation.
pub(crate) fn probe_line_circle(c: &Construction, line: Id, circle: Id, which: u8) -> bool {
    line_circle(c, line, circle, which, Hint::Lookup).is_some()
}

fn selector_kind(c: &mut Construction, text: &str) -> Result<Kind, String> {
    if let Some(id) = c.id(text) {
        return Ok(c.kind(id));
    }
    // The expression parser checks the input's type even when its value
    // happens to be undefined. The probe leaves no construction object.
    let at = c.checkpoint();
    let result = crate::expr::define(c, "\0intersect-selector", text, false).map(|id| c.kind(id));
    c.discard_since(at);
    result
}

pub(crate) fn parse_selected(
    c: &Construction,
    func: &str,
    args: &[&str],
) -> Option<Result<Def, String>> {
    if let Some(result) = pair::PairDef::parse(c, func, args) {
        return Some(result.map(Def::IntersectConics));
    }
    if let Some(result) = line_conic_state::LineConicDef::parse(c, func, args) {
        return Some(result.map(Def::IntersectLineConic));
    }
    boundary::BoundaryDef::parse(c, func, args).map(|result| result.map(Def::IntersectBoundary))
}

/// Attach a selector to a shared intersection, or test incidence by
/// projecting onto a path.
pub(crate) fn exec_selected(
    c: &mut Construction,
    label: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    if !rhs.starts_with("Intersect") {
        return None;
    }
    let ("Intersect", args) = crate::script::split_call(rhs)? else {
        return None;
    };
    let [first, second, tail @ ..] = args.as_slice() else {
        return None;
    };
    if let Some(result) =
        super::implicit::intersection::Intersection::exec_selected(c, label, &args)
    {
        return Some(result);
    }
    let checkpoint = c.checkpoint();
    if let Some(def) = curves::CurveIntersection::selected(c, &args) {
        let result = def.and_then(|d| crate::script::add_outputs(c, label, vec![d]));
        if result.is_err() {
            c.discard_since(checkpoint);
        }
        return Some(result.map(Some));
    }
    if let Some(defs) = functions::FunctionIntersection::selected(c, &args) {
        let result = defs.and_then(|defs| {
            crate::script::add_outputs(
                c,
                label,
                defs.into_iter()
                    .map(boundary::BoundaryDef::function)
                    .collect(),
            )
        });
        if result.is_err() {
            c.discard_since(checkpoint);
        }
        return Some(result.map(Some));
    }
    let (first_id, second_id) = (c.id(first)?, c.id(second)?);
    let (a, b) = (c.kind(first_id), c.kind(second_id));
    if let ([selector], Some(d)) = (
        tail,
        line_conic_state::LineConicDef::pair(c, first_id, second_id),
    ) {
        let result = (|| {
            let d = if let Some(n) = crate::expr::plain_number(selector) {
                line_conic_state::LineConicDef::new(
                    d.line,
                    d.conic,
                    pair::Output::Index(pair::index(n)),
                )
            } else {
                let id = match c.id(selector) {
                    Some(id) => id,
                    None => {
                        let aux = format!("\0intersect-selector-{}", c.len());
                        crate::expr::define(c, &aux, selector, false)?
                    }
                };
                d.single(c, id)?
            };
            c.add(label, d.definition(c))
                .map(Some)
                .map_err(|e| e.to_string())
        })();
        if result.is_err() {
            c.discard_since(checkpoint);
        }
        return Some(result);
    }

    if let [selector] = tail {
        if let Some(def) = parse_lines(c, first_id, second_id, None) {
            return Some((|| {
                let kind = selector_kind(c, selector)?;
                if !(kind.is_number() || (a, b, kind) == (Kind::Line, Kind::Line, Kind::Point)) {
                    return Err(format!("invalid line intersection selector `{selector}`"));
                }
                c.add(label, def?).map(Some).map_err(|e| e.to_string())
            })());
        }
    }
    let expression = match tail {
        [] => {
            let (path, point) = match (a, b) {
                (kind, Kind::Point) if super::point::CLOSEST_PATH.contains(&kind) => {
                    (first, second)
                }
                (Kind::Point, kind) if super::point::CLOSEST_PATH.contains(&kind) => {
                    (second, first)
                }
                _ => return None,
            };
            let closest = format!("ClosestPoint({path}, {point})");
            format!("If({closest} == {point}, {closest})")
        }
        [selector]
            if (a, b) == (Kind::Circle, Kind::Circle)
                && c.id(selector).is_none()
                && crate::expr::plain_number(selector).is_none() =>
        {
            if matches!(*selector, "1" | "2") {
                return None;
            }
            let p = format!("Intersect({first}, {second}, 1)");
            let q = format!("Intersect({first}, {second}, 2)");
            match selector_kind(c, selector) {
                Ok(Kind::Point) => format!(
                    "If(x({p}) == x({p}), If(abs({q} - {selector})^2 < abs({p} - {selector})^2, {q}, {p}), {q})"
                ),
                Ok(kind) if kind.is_number() => {
                    // The Java cast saturates at the minimum signed int.
                    // Subtracting one then wraps, so that index is out of range.
                    // Close to 2 and 3, the reciprocal tests the sign without
                    // the comparison tolerance rounding across the threshold.
                    let s = format!("({selector})");
                    format!(
                        "If({s} + 2147483648 <= 0, If(false, {p}), \
                         If({s} >= 2 && !(1 / ({s} - 2) < 0), \
                         If({s} < 3 || 1 / ({s} - 3) < 0, {q}), {p}))"
                    )
                }
                Ok(_) => return Some(Err(format!("invalid intersection selector `{selector}`"))),
                Err(e) => return Some(Err(e)),
            }
        }
        _ => return None,
    };
    Some(crate::expr::define(c, label, &expression, false).map(Some))
}

/// Completes a new intersection with what GeoGebra decides when it is
/// created.
///
/// A second intersection of the same two circles, in either order, reuses
/// the algorithm of the first (`AlgoDispatcher.getIntersectionAlgorithm`),
/// so it takes over the order of the circles and the special-case flag.
/// Otherwise the flag records whether `AlgoIntersectConics.handleSpecialCase`
/// applies at creation (`possibleSpecialCase`); GeoGebra never checks it again
/// when it was false. A flag that is already decided belongs to an
/// intersection created earlier (a definition read back from a
/// construction) and is kept, like the state of GeoGebra's algorithm object;
/// only `None` is decided from the current positions.
pub(crate) fn prepare(c: &Construction, def: Def) -> Def {
    if let Def::IntersectConics(pair) = def {
        return Def::IntersectConics(pair.oriented(c));
    }
    let Def::IntersectCircles {
        c1,
        c2,
        which,
        special: given,
    } = def
    else {
        return def;
    };
    if c1 == c2 && incidence_search_over_budget(c, c1) {
        return def;
    }
    for s in c.construction_children(c1) {
        if let Def::IntersectCircles {
            c1: a,
            c2: b,
            special,
            ..
        } = c.def(s)
        {
            if (a, b) == (c1, c2) || (a, b) == (c2, c1) {
                return Def::IntersectCircles {
                    c1: a,
                    c2: b,
                    which,
                    special,
                };
            }
        }
    }
    let special = given.unwrap_or_else(|| circles_special_point(c, c1, c2, Hint::Lookup).is_some());
    Def::IntersectCircles {
        c1,
        c2,
        which,
        special: Some(special),
    }
}

pub(crate) fn circles_special_point(c: &Construction, c1: Id, c2: Id, hint: Hint) -> Option<Id> {
    let (x1, y1, r1) = c.circle(c1)?;
    let (x2, y2, r2) = c.circle(c2)?;
    let a = Conic::new(x1, y1, r1);
    let b = Conic::new(x2, y2, r2);
    shared_circles_point(c, c1, c2, &a, &b, hint)
}

/// What an intersection needs from the definitions of other objects.
/// Ordinary moves reuse the hint. A redefinition refreshes the hints of
/// affected line intersections before recomputing their slots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Hint {
    /// Nothing to remember: not an intersection, or one without a tangent
    /// and without a point on both by construction.
    #[default]
    None,
    /// The line is a tangent of the circle (`isDefinedAsTangent`).
    Tangent,
    /// The point on both by construction that `handleSpecialCase` makes
    /// intersection 1: for a line and a circle see
    /// [`existing_line_circle_point`], for a circle with itself
    /// [`first_point_on`].
    Point(u32),
    /// Decided on every update, for a point whose index does not fit `Point`.
    Lookup,
}

impl Hint {
    /// Whether a previously selected intersection is still incident.
    pub(crate) fn keeps_line_circle_point(self, c: &Construction, circle: Id) -> bool {
        matches!(self, Hint::Point(i) if on_circle_by_construction(c, Id(i as usize), circle))
    }
}

/// Decides the [`Hint`] of a new object.
pub(crate) fn hint(c: &Construction, def: &Def) -> Hint {
    let existing = match *def {
        Def::IntersectLineConic(d) if c.kind(d.conic) == Kind::Circle => {
            return hint(
                c,
                &Def::IntersectLineCircle {
                    line: d.line,
                    circle: d.conic,
                    which: 0,
                },
            );
        }
        Def::IntersectLineCircle { line, circle, .. } => {
            let line_def = c.def(line);
            if defined_as_tangent(line_def, circle) {
                return Hint::Tangent;
            }
            existing_line_circle_point(c, line, line_def, circle)
        }
        Def::IntersectCircles { c1, c2, .. } if c1 == c2 => first_point_on(c, c1),
        _ => None,
    };
    point_hint(existing)
}

pub(crate) fn point_hint(existing: Option<Id>) -> Hint {
    match existing {
        None => Hint::None,
        Some(s) => u32::try_from(s.index()).map_or(Hint::Lookup, Hint::Point),
    }
}

/// The point a hint names; `None` for a hint that names no point, and the
/// result of `lookup` for [`Hint::Lookup`].
fn hinted_point(hint: Hint, lookup: impl FnOnce() -> Option<Id>) -> Option<Id> {
    match hint {
        Hint::Point(s) => Some(Id(s as usize)),
        Hint::None | Hint::Tangent => None,
        Hint::Lookup => lookup(),
    }
}

/// Whether the line is a tangent of the circle, so that the intersection is
/// the tangent's own point (`lines::tangent_point_on` gives `Some`).
fn defined_as_tangent(line_def: Def, circle: Id) -> bool {
    matches!(
        line_def,
        Def::Lines(
            LineDef::TangentPoint { circle: k, .. } | LineDef::TangentLine { circle: k, .. }
        ) if k == circle
    ) || matches!(line_def, Def::Lines(LineDef::CommonTangent(d)) if d.first == circle)
}

/// Points that an intersection reads besides its line and circles.
///
/// A point on both objects by construction becomes intersection 1 with its
/// own coordinates, and a tangent point is computed from the tangent's own
/// parents. The intersection must be recomputed when such a point moves even
/// if the line and the circles keep their values, for example when a vertex
/// of a three-point circle slides along the circle.
pub(crate) fn hidden_parents(c: &Construction, def: &Def) -> Vec<Id> {
    if let Def::Point(PointDef::Closest { path, .. }) = *def {
        if matches!(c.kind(path), Kind::Polygon | Kind::PolyLine) {
            return super::polygon::inputs(c, path);
        }
    }
    let mut ids = Vec::new();
    let mut push = |s: Option<Id>| {
        if let Some(s) = s {
            if !ids.contains(&s) {
                ids.push(s);
            }
        }
    };
    match *def {
        Def::IntersectConics(d) => return d.common_points(c).into_iter().flatten().collect(),
        Def::IntersectLineConic(d) => return d.hidden_parents(c),
        Def::IntersectBoundary(d) => return d.hidden_parents(c),
        Def::IntersectLineCircle { line, circle, .. } => {
            let line_def = c.def(line);
            let (first, second) = line_points(line_def);
            push(first);
            push(second);
            push(start_point(line_def));
            for point in circle_points(c, circle) {
                push(point);
            }
            match line_def {
                // the tangent point is computed from these (see
                // `lines::tangent_point_on`)
                Def::Lines(LineDef::TangentPoint {
                    point, circle: k, ..
                }) if k == circle => push(Some(point)),
                Def::Lines(LineDef::TangentLine {
                    line: g, circle: k, ..
                }) if k == circle => push(Some(g)),
                Def::Lines(LineDef::CommonTangent(d)) if d.first == circle => {
                    push(Some(d.second));
                }
                _ => {}
            }
        }
        Def::ConicPart(ConicPartDef::IntersectLine { line, conic, .. }) => {
            let line_def = c.def(line);
            push(existing_line_conic_point(c, line, line_def, conic));
            if let Def::Lines(LineDef::CommonTangent(d)) = line_def {
                if d.first == conic {
                    push(Some(d.second));
                }
            }
        }
        // AlgoIntersectConics registers only the two conics as inputs.
        // For a self-intersection the incident point supplies a position
        // when the conic updates, but moving the point alone has no effect.
        Def::IntersectCircles { c1, c2, .. } if c1 == c2 => {
            // A defining point still counts when its move leaves the
            // circle's centre and radius numerically unchanged.
            push(circle_points(c, c1)[0]);
        }
        Def::IntersectCircles { c1, c2, .. } => {
            for s in points_on_both(c, c1, c2) {
                push(s);
            }
        }
        _ => {}
    }
    ids
}

/// `AlgoIntersectLines`: the cross product of the raw coefficients
/// (`GeoVec3D.cross`), kept only when it lies on both lines
/// (`GeoLine.isOnFullLine`).
pub(crate) fn lines(c: &Construction, l: Id, m: Id) -> Option<Value> {
    cross_lines(
        line_intersection_carrier(c, l)?,
        line_intersection_carrier(c, m)?,
    )
}

pub(crate) fn closest_lines(c: &Construction, l: Id, m: Id) -> Option<Value> {
    let point = cross_lines(
        line_intersection_carrier(c, l)?,
        line_intersection_carrier(c, m)?,
    )?;
    if c.kind(l) != Kind::Line || c.kind(m) != Kind::Line {
        let Value::Point { x, y } = point.cartesian() else {
            return None;
        };
        if !(within_carrier(c, l, (x, y)) && within_carrier(c, m, (x, y))) {
            return None;
        }
    }
    let (x, y, z) = point.point_coords()?;
    // Keep the homogeneous weight and canonicalize zero as before.
    let zero = |v: f64| if v == 0.0 { 0.0 } else { v };
    Some(match point {
        Value::NormalizedPointAtInfinity { .. } => Value::NormalizedPointAtInfinity {
            x: zero(x),
            y: zero(y),
        },
        _ => Value::homogeneous_point(zero(x), zero(y), z),
    })
}

/// AlgoIntersectLines crosses the raw coefficients even when GeoLine
/// marks a direction with a very small magnitude as undefined.
fn line_intersection_carrier(c: &Construction, id: Id) -> Option<(f64, f64, f64)> {
    match c.stored_value(id) {
        Value::Ray { a, b, c, .. } | Value::UndefinedLine { a, b, c } => Some((a, b, c)),
        _ => c.raw_carrier(id),
    }
}

/// GeoSegment and GeoRay compare the projected path parameter to the bounds
/// (`isOnPath`). With outlying intersections allowed the full carrier takes
/// the point (`isIntersectionPointIncident`).
fn within_carrier(c: &Construction, id: Id, (x, y): (f64, f64)) -> bool {
    if c.allow_outlying_intersections(id) {
        return true;
    }
    let (sx, sy, a, b, z, max) = match c.stored_value(id) {
        Value::Line { .. } | Value::UndefinedLine { .. } => return true,
        Value::Ray { x, y, a, b, c } => (x, y, a, b, c, f64::INFINITY),
        Value::Segment { x1, y1, .. } => {
            let (a, b, z) = c.raw_carrier(id).expect("a segment has a raw carrier");
            (x1, y1, a, b, z, 1.0 + MIN_PRECISION)
        }
        _ => return false,
    };
    let offset = -(z + a * x + b * y) / (a * a + b * b);
    let t = if a.abs() <= b.abs() {
        (x + offset * a - sx) / b
    } else {
        (sy - (y + offset * b)) / a
    };
    (-MIN_PRECISION..=max).contains(&t)
}

fn cross_lines((a1, b1, c1): (f64, f64, f64), (a2, b2, c2): (f64, f64, f64)) -> Option<Value> {
    let point = Value::homogeneous_point(b1 * c2 - c1 * b2, c1 * a2 - a1 * c2, a1 * b2 - b1 * a2);
    let (mut x, mut y, mut z) = point.point_coords()?;
    // GeoVec3D.cross calls GeoPoint.setCoords before normalizing the triple.
    // GeoLine.isOnFullLine uses that classification with the resulting fields.
    let infinite = point_at_infinity(x, y, z);
    if (z.is_finite() && z.abs() > INV_MAX_DOUBLE_PRECISION)
        || (z != 0.0 && z.abs() < MAX_PRECISION)
    {
        x /= z;
        y /= z;
        z = 1.0;
    }
    let incident = |(a, b, cc): (f64, f64, f64)| {
        let residual = if infinite {
            a * x + b * y
        } else {
            a * (x / z) + b * (y / z) + cc
        };
        residual.abs() < MIN_PRECISION * (a.abs() + b.abs())
    };
    (incident((a1, b1, c1)) && incident((a2, b2, c2))).then(|| {
        if infinite && z == 1.0 {
            Value::NormalizedPointAtInfinity { x, y }
        } else {
            Value::homogeneous_point(x, y, z)
        }
    })
}

/// `DoubleUtil.isEpsilon(e, x, y)`: whether `e` is zero compared with
/// `STANDARD_PRECISION` and with `x` and `y` (a point at infinity).
fn is_epsilon(e: f64, x: f64, y: f64) -> bool {
    let ea = e.abs();
    !(ea > STANDARD_PRECISION
        || ea > x.abs() * STANDARD_PRECISION
        || ea > y.abs() * STANDARD_PRECISION)
}

/// A point, or `None` where GeoGebra's point is undefined or at infinity.
pub(crate) type Pt = Option<(f64, f64)>;

/// `which` is 0 or 1: GeoGebra's intersection 1 or 2 (`AlgoIntersectLineConic`).
/// `hint` is the intersection's [`Hint`].
pub(crate) fn line_circle(
    c: &Construction,
    line: Id,
    circle: Id,
    which: u8,
    hint: Hint,
) -> Option<Value> {
    let existing = match hint {
        Hint::None => None,
        Hint::Point(s) => Some(Id(s as usize)),
        Hint::Tangent | Hint::Lookup => {
            let line_def = c.def(line);
            if let Def::Lines(d) = line_def {
                // A tangent of this circle has one point, the tangent
                // algorithm's own (`isDefinedAsTangent`).
                if let Some(t) = c
                    .tangent_contact(line, circle)
                    .or_else(|| lines::tangent_point_on(c, d, circle))
                {
                    return if which == 0 { to_value(t) } else { None };
                }
            }
            existing_line_circle_point(c, line, line_def, circle)
        }
    };
    let (cx, cy, r) = c.circle(circle)?;
    let (a, b, cc) = c.raw_line(line)?;
    let g = [a, b, cc];
    let conic = Conic::new(cx, cy, r);

    let p = match existing {
        // A point on both by construction is intersection 1 (`handleSpecialCase`).
        Some(s) => {
            let first = c.point(s);
            let q = intersect_line_conic(g, &conic);
            [first, other_point(&q, first)]
        }
        None => {
            let mut p = intersect_line_conic(g, &conic);
            avoid_double_tangent_point(&mut p);
            p
        }
    };
    to_value(p[usize::from(which)])
}

/// `which` is 0 or 1: GeoGebra's intersection 1 or 2 (`AlgoIntersectLineConic`)
/// of a line and a general conic.
///
/// A point on both by construction is intersection 1 (`handleSpecialCase`),
/// even when the line or the conic is undefined. Otherwise the points keep
/// the order of `intersectLineConic`, with the defined points first, as
/// GeoGebra fills them while it has not yet seen two distinct points
/// (`computeContinuous` with `firstIntersection`); a tangent point is only
/// intersection 1.
pub(crate) fn line_general_conic(
    c: &Construction,
    line: Id,
    conic: Id,
    which: u8,
) -> Option<Value> {
    let line_def = c.def(line);
    // A tangent of this conic has one point, the tangent algorithm's own.
    let tangent = c.tangent_contact(line, conic).or_else(|| match line_def {
        Def::ConicPart(d) => super::conic_parts::tangent_point_on(c, d, conic),
        Def::Lines(d @ LineDef::CommonTangent(_)) => lines::tangent_point_on(c, d, conic),
        _ => None,
    });
    if let Some(point) = tangent {
        return if which == 0 { to_value(point) } else { None };
    }
    let q = match (c.raw_line(line), c.conic(conic)) {
        (Some((a, b, cc)), Some(data)) if data.defined => {
            intersect_line_general_conic([a, b, cc], &data)
        }
        _ => [None, None],
    };
    let p = match existing_line_conic_point(c, line, line_def, conic) {
        Some(s) => {
            let first = c.point(s);
            [first, other_point(&q, first)]
        }
        None => {
            let mut p = q;
            if p[0].is_none() {
                p = [p[1], None];
            }
            avoid_double_tangent_point(&mut p);
            p
        }
    };
    to_value(p[usize::from(which)])
}

/// The points of the helper `AlgoIntersectLineConic` that a tangent
/// algorithm makes for the raw line `g` and the conic: in the order of
/// `intersectLineConic`, the defined points first, a tangent point only
/// once. Both are undefined when the line or the conic is.
pub(crate) fn helper_line_conic_points(g: [f64; 3], conic: &ConicData) -> [Pt; 2] {
    let mut p = raw_helper_candidates(g, conic);
    if p[0].is_none() {
        p = [p[1], None];
    }
    avoid_double_tangent_point(&mut p);
    p
}

fn raw_helper_candidates(g: [f64; 3], conic: &ConicData) -> [Pt; 2] {
    let defined_line = !(g.iter().any(|v| v.is_nan()) || (is_zero(g[0]) && is_zero(g[1])));
    if conic.defined && defined_line {
        intersect_line_general_conic(g, conic)
    } else {
        [None; 2]
    }
}

/// Whether the point `s` lies on the general conic `conic` by construction
/// (it is in the conic's incidence list).
pub(crate) fn on_general_conic_by_construction(c: &Construction, s: Id, conic: Id) -> bool {
    // the ends of a semicircle do not say that they are on it
    let semicircle = matches!(c.def(conic), Def::Arc(ArcDef::Semicircle { .. }));
    !semicircle && general_conic_points(c, conic).contains(&Some(s))
        || intersection_on_general_conic(c, s, conic)
}

/// `AlgoIntersectLineConic.intersect` for a general conic: retries with a
/// growing epsilon until one point lies on both the line and the conic
/// (`testPoints`).
fn intersect_line_general_conic(g: [f64; 3], conic: &ConicData) -> [Pt; 2] {
    let normalized = normalized_coefficients(g);
    let double_line = conic.ty == ConicType::DoubleLine;
    let mut eps = 1e-15;
    while eps <= MIN_PRECISION {
        let mut sol = line_conic_points(normalized, &conic.matrix, double_line, eps);
        let mut found = false;
        for p in sol.iter_mut() {
            if let Some(q) = *p {
                if conic.on_full_conic(q, MIN_PRECISION) && on_full_line(g, q, MIN_PRECISION) {
                    found = true;
                } else {
                    *p = None;
                }
            }
        }
        if found {
            return sol;
        }
        eps *= 10.0;
    }
    [None, None]
}

/// `which` is 0 or 1: GeoGebra's intersection 1 or 2 (`AlgoIntersectConics`).
/// `special` is the flag decided at creation (see [`prepare`]).
/// `hint` is the intersection's [`Hint`].
pub(crate) fn circles(
    c: &Construction,
    c1: Id,
    c2: Id,
    which: u8,
    special: bool,
    hint: Hint,
) -> Option<Value> {
    if c1 == c2 && incidence_search_over_budget(c, c1) {
        return None;
    }
    let (x1, y1, r1) = c.circle(c1)?;
    let (x2, y2, r2) = c.circle(c2)?;
    let a = Conic::new(x1, y1, r1);
    let b = Conic::new(x2, y2, r2);

    let shared = if special {
        shared_circles_point(c, c1, c2, &a, &b, hint)
    } else {
        None
    };
    let p = match shared {
        Some(s) => {
            let first = c.point(s);
            let q = shared_point_case(&a, &b);
            [first, other_point(&q, first)]
        }
        None => {
            let mut p = intersect_conics(&a, &b);
            match_existing_intersections(c, c1, c2, &mut p);
            avoid_double_tangent_point(&mut p);
            p
        }
    };
    to_value(p[usize::from(which)])
}

pub(crate) fn to_value(p: Pt) -> Option<Value> {
    p.map(|(x, y)| Value::Point { x, y })
}

/// The first of `q` that differs from `first`, or `first` when there is none.
/// An undefined point differs from every point.
fn other_point(q: &[Pt; 2], first: Pt) -> Pt {
    for &p in q {
        if !points_equal(p, first) {
            return p;
        }
    }
    first
}

/// `AlgoIntersect.avoidDoubleTangentPoint`: a tangent point is only intersection 1.
fn avoid_double_tangent_point(p: &mut [Pt; 2]) {
    if points_equal(p[0], p[1]) {
        p[1] = None;
    }
}

/// `GeoPoint.isEqual` for finite points.
pub(crate) fn points_equal(p: Pt, q: Pt) -> bool {
    match (p, q) {
        (Some((x1, y1)), Some((x2, y2))) => is_equal(x1, x2) && is_equal(y1, y2),
        _ => false,
    }
}

// ------------------------------------------------------------ DoubleUtil

fn is_zero(v: f64) -> bool {
    -STANDARD_PRECISION < v && v < STANDARD_PRECISION
}

fn is_zero_eps(v: f64, eps: f64) -> bool {
    -eps < v && v < eps
}

fn is_equal(a: f64, b: f64) -> bool {
    a == b || ((a - STANDARD_PRECISION) <= b && b <= (a + STANDARD_PRECISION))
}

fn is_equal_eps(x: f64, y: f64, eps: f64) -> bool {
    x == y || ((x - eps) < y && y < (x + eps))
}

/// `Math.min` and `Math.max` of Java propagate NaN, unlike `f64::min`/`max`.
fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `Math.round`: the closest integer, ties towards positive infinity.
fn java_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 {
        f + 1.0
    } else {
        f
    }
}

/// `DoubleUtil.checkDecimalFraction(val, 1e8)`: with that precision the
/// tolerance is 1, so the value is always rounded to five decimals.
pub(crate) fn check_decimal_fraction(val: f64) -> f64 {
    const INV_MIN_PRECISION: f64 = 1e5;
    let frac = val * INV_MIN_PRECISION;
    let round = java_round(frac);
    if is_equal_eps(frac, round, STANDARD_PRECISION * 1e8) {
        round / INV_MIN_PRECISION
    } else {
        val
    }
}

/// `MyMath.length`.
fn my_length(x: f64, y: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0.0 {
        ay
    } else if ay == 0.0 {
        ax
    } else if ax > ay {
        let t = ay / ax;
        ax * (1.0 + t * t).sqrt()
    } else {
        let t = ax / ay;
        ay * (1.0 + t * t).sqrt()
    }
}

/// A point with homogeneous coordinates, as `GeoPoint.setCoords` stores it.
fn hom_point(x: f64, y: f64, z: f64) -> Pt {
    if x.is_nan() || y.is_nan() || z.is_nan() {
        return None;
    }
    if is_epsilon(z, x, y) {
        // a point at infinity
        return None;
    }
    let (x, y, z) = if z < 0.0 { (-x, -y, -z) } else { (x, y, z) };
    if z == 1.0 {
        Some((x, y))
    } else {
        Some((x / z, y / z))
    }
}

fn point(x: f64, y: f64) -> Pt {
    hom_point(x, y, 1.0)
}

// ----------------------------------------------------------------- lines

/// `GeoLine.getNormalizedCoefficients(ret, 2, 0.5)`.
pub(crate) fn normalized_coefficients(g: [f64; 3]) -> [f64; 3] {
    let (x, y, z) = super::normalized_coefficients((g[0], g[1], g[2]), 2.0, 0.5);
    [x, y, z]
}

/// `GeoLine.isOnFullLine` for a finite point.
pub(super) fn on_full_line(g: [f64; 3], (x, y): (f64, f64), eps: f64) -> bool {
    let simple_length = g[0].abs() + g[1].abs();
    (g[0] * x + g[1] * y + g[2]).abs() < eps * simple_length
}

// ---------------------------------------------------------------- conics

/// A circle as a GeoGebra conic: its flat matrix
/// `[A0, A1, A2, A3, A4, A5]` of `A0 x² + A1 y² + A2 + 2 A3 xy + 2 A4 x + 2 A5 y = 0`.
struct Conic {
    m: [f64; 6],
    cx: f64,
    cy: f64,
    r: f64,
}

impl Conic {
    /// `GeoQuadricND.setSphereNDMatrix`.
    fn new(cx: f64, cy: f64, r: f64) -> Self {
        let mut m2 = -r * r;
        m2 += cx * cx;
        m2 += cy * cy;
        Conic {
            m: [1.0, 1.0, m2, 0.0, -cx, -cy],
            cx,
            cy,
            r,
        }
    }

    /// GeoGebra's conic type is a circle from `STANDARD_PRECISION` on and a
    /// single point below it.
    fn is_circle(&self) -> bool {
        self.r >= STANDARD_PRECISION
    }

    /// `GeoConicND.isOnFullConic`.
    fn on_full_conic(&self, (x, y): (f64, f64), eps: f64) -> bool {
        if !self.is_circle() {
            return my_length(x - self.cx, y - self.cy) < eps;
        }
        let px = x - self.cx;
        let py = y - self.cy;
        let radius2 = self.r * self.r;
        is_equal_eps(px * px / radius2 + py * py / radius2, 1.0, eps)
    }

    /// `GeoConicND.distance(x, y, closestPoint)`: distance to the closest point
    /// of the conic found by `pointChangedUnlimited`.
    fn distance(&self, x: f64, y: f64) -> f64 {
        if !self.is_circle() {
            return my_length(x - self.cx, y - self.cy);
        }
        // Eigenvectors of a circle are (1, 0) and (-0, 1).
        let px = x - self.cx;
        let py = y - self.cy;
        let (ex, ey) = (px * 1.0 + py * 0.0, px * -0.0 + py * 1.0);
        let t = libm::atan2(self.r * ey, self.r * ex);
        let (qx, qy) = (self.r * libm::cos(t), self.r * libm::sin(t));
        let rx = qx * 1.0 + qy * -0.0 + self.cx;
        let ry = qx * 0.0 + qy * 1.0 + self.cy;
        my_length(x - rx, y - ry)
    }
}

/// `GeoConicND.evaluate(matrix, x, y)`.
fn evaluate(m: &[f64; 6], x: f64, y: f64) -> f64 {
    m[2] + m[4] * x + m[5] * y + y * (m[5] + m[3] * x + m[1] * y) + x * (m[4] + m[0] * x + m[3] * y)
}

/// `AlgoIntersectLineConic.intersectLineConic(double[] g, double[] A, type, ...)`.
/// `g` holds normalised coefficients; `double_line` is whether the conic's
/// type is a double line.
pub(crate) fn line_conic_points(g: [f64; 3], m: &[f64; 6], double_line: bool, eps: f64) -> [Pt; 2] {
    let [x, y, z] = g;
    // an arbitrary point of the line
    let (px, py) = if x.abs() > y.abs() {
        (-z / x, 0.0)
    } else {
        (0.0, -z / y)
    };
    // u t² + 2 d t + w = 0 for X = p + t (y, -x)
    let sv_x = m[0] * y - m[3] * x;
    let sv_y = m[3] * y - m[1] * x;
    let u = y * sv_x - x * sv_y;
    let d = px * sv_x + py * sv_y + m[4] * y - m[5] * x;
    let w = evaluate(m, px, py);
    let delta = java_min(
        MIN_PRECISION,
        java_max(1.0, (2.0 * d).abs() + u.abs() + w.abs()) * eps,
    );

    if is_zero_eps(u, eps) {
        if is_zero_eps(d, eps) {
            return [None, None]; // the line lies on the conic or is an asymptote
        }
        let t0 = -w / (2.0 * d);
        let p = point(px + t0 * y, py - t0 * x);
        return if d < 0.0 { [p, None] } else { [None, p] };
    }
    let mut dis = d * d - u * w;
    if is_equal_eps(dis, 0.0, delta) {
        // tangent
        let t1 = -d / u;
        let p = point(px + t1 * y, py - t1 * x);
        return [p, p];
    }
    if double_line {
        // a secant of a double line meets it once
        let t1 = -d / u;
        let p = point(px + t1 * y, py - t1 * x);
        return [p, p];
    }
    if dis > 0.0 {
        dis = dis.sqrt();
        // one root from (-d ± dis) / u, the other from w / (-d ± dis),
        // with the sign that makes d + dis larger in magnitude
        let swap = d < 0.0;
        if swap {
            dis = -dis;
        }
        let q = -(d + dis);
        let t1 = if swap { w / q } else { q / u };
        let t2 = if swap { q / u } else { w / q };
        return [
            point(px + t1 * y, py - t1 * x),
            point(px + t2 * y, py - t2 * x),
        ];
    }
    [None, None]
}

/// `AlgoIntersectLineConic.intersect`: retries with a growing epsilon until
/// one point lies on both the line and the conic.
fn intersect_line_conic(g: [f64; 3], conic: &Conic) -> [Pt; 2] {
    let normalized = normalized_coefficients(g);
    let mut eps = 1e-15;
    while eps <= MIN_PRECISION {
        let mut sol = line_conic_points(normalized, &conic.m, false, eps);
        // testPoints
        let mut found = false;
        for p in sol.iter_mut() {
            if let Some(q) = *p {
                if conic.on_full_conic(q, MIN_PRECISION) && on_full_line(g, q, MIN_PRECISION) {
                    found = true;
                } else {
                    *p = None;
                }
            }
        }
        if found {
            return sol;
        }
        eps *= 10.0;
    }
    [None, None]
}

/// `AlgoIntersectConics.testPoints` for two circles.
fn test_conic_points(a: &Conic, b: &Conic, points: &mut [Pt; 2], eps: f64) -> bool {
    let mut found = false;
    for p in points.iter_mut() {
        let Some((x, y)) = *p else { continue };
        let mut q = (x, y);
        // a nearby decimal fraction replaces the point if it is at least as
        // close to both conics
        let x2 = check_decimal_fraction(x);
        let y2 = check_decimal_fraction(y);
        if (x != x2 || y != y2)
            && b.distance(x, y) >= b.distance(x2, y2)
            && a.distance(x, y) >= a.distance(x2, y2)
        {
            q = (x2, y2);
        }
        if a.on_full_conic(q, eps) && b.on_full_conic(q, eps) {
            *p = Some(q);
            found = true;
        } else {
            *p = None;
        }
    }
    found
}

/// `AlgoIntersectConics.intersectConicsWithEqualSubmatrixS`: intersects the
/// radical line with each circle in turn.
fn intersect_equal_submatrix(a: &Conic, b: &Conic, points: &mut [Pt; 2], eps: f64) -> bool {
    let (c1, c2) = (&a.m, &b.m);
    let line = [
        2.0 * (c1[4] * c2[0] - c1[0] * c2[4]),
        2.0 * (c1[5] * c2[0] - c1[0] * c2[5]),
        c1[2] * c2[0] - c1[0] * c2[2],
    ];
    let normalized = normalized_coefficients(line);
    *points = line_conic_points(normalized, c1, false, eps);
    if test_conic_points(a, b, points, MIN_PRECISION) {
        return true;
    }
    *points = line_conic_points(normalized, c2, false, eps);
    test_conic_points(a, b, points, MIN_PRECISION)
}

/// `AlgoIntersectConics.intersectConics` for two circles, with the defined
/// points moved to the front as in the non-continuous mode.
fn intersect_conics(a: &Conic, b: &Conic) -> [Pt; 2] {
    let mut points = [None, None];
    let mut ok = false;
    let mut eps = MAX_PRECISION;
    while !ok && eps <= MIN_PRECISION {
        ok = intersect_equal_submatrix(a, b, &mut points, eps);
        eps *= 10.0;
    }
    if !ok {
        return [None, None];
    }
    if points[0].is_none() {
        points = [points[1], None];
    }
    points
}

/// The intersection of two circles through a common point, computed by
/// `AlgoIntersectConics.handleSpecialCase` without that point.
fn shared_point_case(a: &Conic, b: &Conic) -> [Pt; 2] {
    touching_point(a, b).unwrap_or_else(|| {
        let mut q = [None, None];
        intersect_equal_submatrix(a, b, &mut q, STANDARD_PRECISION);
        q
    })
}

/// The one intersection of [`shared_point_case`] where the circles touch.
fn touching_point(a: &Conic, b: &Conic) -> Option<[Pt; 2]> {
    let (r1, x1, y1) = (a.r, a.cx, a.cy);
    let (r2, x2, y2) = (b.r, b.cx, b.cy);
    let dist = (x1 - x2).hypot(y1 - y2);
    let point = if is_zero(r1 + r2 - dist) {
        // from outside
        hom_point(r1 * x2 + r2 * x1, r1 * y2 + r2 * y1, r1 + r2)
    } else if is_zero((r1 - r2).abs() - dist) {
        // from inside
        hom_point(r1 * x2 - r2 * x1, r1 * y2 - r2 * y1, r1 - r2)
    } else {
        return None;
    };
    Some([point, None])
}

/// `AlgoIntersectConics.matchExistingIntersections`: a computed point that
/// is close to a point on both circles by construction becomes that point.
fn match_existing_intersections(c: &Construction, c1: Id, c2: Id, p: &mut [Pt; 2]) {
    // preexistPoints: the points on c1 whose incidence list contains c2
    let existing = points_on_both(c, c1, c2);
    if existing.iter().all(Option::is_none) || p.iter().all(Option::is_none) {
        return;
    }
    let gap = match (p[0], p[1]) {
        (Some((x1, y1)), Some((x2, y2))) => my_length(x1 - x2, y1 - y2),
        _ => f64::INFINITY,
    };
    let mut closest = None;
    for slot in p.iter_mut() {
        let Some((x, y)) = *slot else { continue };
        let mut min_distance = f64::INFINITY;
        for s in existing.iter().flatten() {
            if let Some((sx, sy)) = c.point(*s) {
                let d = ((x - sx) * (x - sx) + (y - sy) * (y - sy)).sqrt();
                if d < min_distance {
                    min_distance = d;
                    closest = Some((sx, sy));
                }
            }
        }
        // DoubleUtil.isGreaterEqual(gap / 2, minDistance)
        if gap / 2.0 + STANDARD_PRECISION > min_distance {
            *slot = closest;
        }
    }
}

// ----------------------------------------------- incidence by construction

/// The points a line was drawn through (`AlgoJoinPoints`,
/// `AlgoOrthoLinePointLine` and `AlgoLinePointLine` add them to the line's
/// incidence).
fn line_points(line_def: Def) -> (Option<Id>, Option<Id>) {
    match line_def {
        Def::Line(p, q) | Def::Segment(p, q) => (Some(p), Some(q)),
        Def::Vector(super::vector::VectorDef::RayPoints(start, through)) => {
            (Some(start), Some(through))
        }
        Def::Perpendicular { through, .. } | Def::Parallel { through, .. } => (Some(through), None),
        _ => (None, None),
    }
}

/// Whether `s` is an intersection point of `line` and another object.
fn intersection_on_line(c: &Construction, s: Id, line: Id) -> bool {
    match c.def(s) {
        Def::IntersectLines(l, m) => l == line || m == line,
        Def::IntersectLineCircle { line: l, .. } => l == line,
        Def::IntersectLineConic(d) => d.line == line,
        Def::ConicPart(ConicPartDef::IntersectLine { line: l, .. }) => l == line,
        _ => false,
    }
}

/// Whether `s` is an intersection point of `circle` and another object.
fn intersection_on_circle(c: &Construction, s: Id, circle: Id) -> bool {
    match c.def(s) {
        Def::IntersectLineCircle { circle: k, .. } => k == circle,
        Def::IntersectLineConic(d) => d.conic == circle,
        Def::IntersectCircles { c1, c2, .. } => c1 == circle || c2 == circle,
        _ => false,
    }
}

/// The points a circle was drawn through, in the order in which GeoGebra
/// adds them to the circle's points on the conic (`AlgoCircleTwoPoints`,
/// `AlgoCircleThreePoints`). The other circles add none.
fn circle_points(c: &Construction, circle: Id) -> [Option<Id>; 3] {
    match c.def(circle) {
        Def::CircleThrough { through, .. } => [Some(through), None, None],
        Def::Conic(ConicDef::ThroughThree(a, b, d)) => [
            Some(a),
            Some(b).filter(|&b| b != a),
            Some(d).filter(|&d| d != a && d != b),
        ],
        _ => [None; 3],
    }
}

/// Whether `s` lies on `circle` by construction.
fn on_circle_by_construction(c: &Construction, s: Id, circle: Id) -> bool {
    circle_points(c, circle).contains(&Some(s))
        || intersection_on_circle(c, s, circle)
        || matches!(c.def(s),
            Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) if path == circle)
}

/// The point that `AlgoIntersectLineConic.handleSpecialCase` makes
/// intersection 1: the first point on the circle by construction (the points
/// it was drawn through, then other incident points in dependency order)
/// that also lies on the line by construction. The intersection points of
/// this line and this circle themselves belong to this intersection and are
/// never chosen.
fn existing_line_circle_point(c: &Construction, line: Id, line_def: Def, circle: Id) -> Option<Id> {
    let (p, q) = line_points(line_def);
    for t in circle_points(c, circle).into_iter().flatten() {
        if Some(t) == p || Some(t) == q || intersection_on_line(c, t, line) {
            return Some(t);
        }
    }
    // Also consider points placed directly on the circle.
    let on = |s: Option<Id>| s.filter(|&s| on_circle_by_construction(c, s, circle));
    let drawn_through = match (on(p), on(q)) {
        (Some(p), Some(q)) => [p, q].into_iter().min_by_key(|&id| c.evaluation_rank(id)),
        (p, q) => p.or(q),
    };
    // handleSpecialCasePoint(g.getStartPoint()): a labelled point the line
    // starts at, which does not have the line in its incidence list.
    drawn_through
        .or_else(|| start_point(line_def).filter(|&s| on_circle_by_construction(c, s, circle)))
}

/// Whether `s` is an intersection point of the general conic `conic` and
/// another object.
fn intersection_on_general_conic(c: &Construction, s: Id, conic: Id) -> bool {
    match c.def(s) {
        Def::ConicPart(ConicPartDef::IntersectLine { conic: k, .. }) => k == conic,
        Def::IntersectLineConic(d) => d.conic == conic,
        _ => false,
    }
}

/// The points a general conic or a part of one was drawn through, in the
/// order in which GeoGebra adds them to its points on the conic
/// (`AlgoConicFivePoints`, `AlgoEllipseHyperbolaFociPointND`,
/// `AlgoConicPartCircumcircleND`). The other conics add none.
fn general_conic_points(c: &Construction, conic: Id) -> [Option<Id>; 5] {
    let mut out = [None; 5];
    match c.def(conic) {
        Def::GeneralConic(GeneralConicDef::FivePoints(list)) => {
            let mut n = 0;
            for &s in c.list(list) {
                if !out[..n].contains(&Some(s)) && n < 5 {
                    out[n] = Some(s);
                    n += 1;
                }
            }
        }
        Def::GeneralConic(GeneralConicDef::FociPoint { through, .. }) => out[0] = Some(through),
        Def::Arc(part) => return part.points(),
        _ => {}
    }
    out
}

/// [`existing_line_circle_point`] for a general conic: the first point on
/// the conic by construction that also lies on the line by construction.
fn existing_line_conic_point(c: &Construction, line: Id, line_def: Def, conic: Id) -> Option<Id> {
    let (p, q) = line_points(line_def);
    let drawn = general_conic_points(c, conic);
    for t in drawn.into_iter().flatten() {
        if Some(t) == p || Some(t) == q || intersection_on_line(c, t, line) {
            return Some(t);
        }
    }
    let on = |s: Option<Id>| s.filter(|&s| intersection_on_general_conic(c, s, conic));
    let drawn_through = match (on(p), on(q)) {
        (Some(p), Some(q)) => [p, q].into_iter().min_by_key(|&id| c.evaluation_rank(id)),
        (p, q) => p.or(q),
    };
    drawn_through.or_else(|| {
        start_point(line_def).filter(|&s| on_general_conic_by_construction(c, s, conic))
    })
}

/// The labelled point a line starts at without being incident with it:
/// the vertex of `AngularBisector(A, B, C)` (`AlgoAngularBisectorPoints`)
/// and the point of `Tangent(P, c)` (`AlgoTangentPoint`). Other lines start
/// at no point or at an unlabelled one.
fn start_point(line_def: Def) -> Option<Id> {
    match line_def {
        Def::Lines(LineDef::AngleBisectorPoints { vertex, .. }) => Some(vertex),
        Def::Lines(LineDef::TangentPoint { point, .. }) => Some(point),
        _ => None,
    }
}

/// The points on circle `a` whose incidence list contains circle `b`, in the
/// order of `a`'s points on the conic: the points `a` was drawn through that
/// lie on `b` by construction, then, in dependency order, the points `b` was
/// drawn through that are intersection points of `a`.
fn points_on_both(c: &Construction, a: Id, b: Id) -> [Option<Id>; 6] {
    let mut out = [None; 6];
    let mut n = 0;
    for t in circle_points(c, a).into_iter().flatten() {
        if on_circle_by_construction(c, t, b) {
            out[n] = Some(t);
            n += 1;
        }
    }
    let mut later = circle_points(c, b);
    for t in later.iter_mut() {
        *t = t.filter(|&t| intersection_on_circle(c, t, a) && !out[..n].contains(&Some(t)));
    }
    later.sort_by_key(|t| t.map_or(usize::MAX, |id| c.evaluation_rank(id)));
    for t in later.into_iter().flatten() {
        out[n] = Some(t);
        n += 1;
    }
    out
}

/// The first labelled point of a circle's points on the conic, which
/// `AlgoIntersectConics.getPointFrom1on2(A, A)` checks for a circle
/// intersected with itself: every point on the circle has the circle in its
/// incidence list. Those are the points the circle was drawn through, then
/// the intersection points of the circle in dependency order
/// (`AlgoIntersectSingle` adds its point to the conic).
fn incidence_search_over_budget(c: &Construction, circle: Id) -> bool {
    const MAX_CHILDREN: usize = 250_000;
    c.child_count(circle) > MAX_CHILDREN && circle_points(c, circle)[0].is_none()
}

pub(crate) fn first_point_on(c: &Construction, circle: Id) -> Option<Id> {
    circle_points(c, circle)[0].or_else(|| {
        if incidence_search_over_budget(c, circle) {
            return None;
        }
        c.construction_children(circle)
            .filter(|&s| {
                intersection_on_circle(c, s, circle)
                    && !matches!(c.def(s), Def::IntersectCircles { c1, c2, .. } if c1 == c2)
            })
            .min_by_key(|&s| c.evaluation_rank(s))
    })
}

/// The point that `AlgoIntersectConics.handleSpecialCase` makes
/// intersection 1, for two circles (not single points) through a common
/// point by construction.
/// `hint` is the intersection's [`Hint`] (only used for a circle with itself).
fn shared_circles_point(
    c: &Construction,
    c1: Id,
    c2: Id,
    a: &Conic,
    b: &Conic,
    hint: Hint,
) -> Option<Id> {
    if !(a.is_circle() && b.is_circle()) {
        return None;
    }
    // getPointFrom1on2: only the first candidate is checked numerically.
    let check = |s: Id| {
        let p = c.point(s)?;
        (a.on_full_conic(p, STANDARD_PRECISION) && b.on_full_conic(p, STANDARD_PRECISION))
            .then_some(s)
    };
    if c1 == c2 {
        if incidence_search_over_budget(c, c1) {
            return None;
        }
        return hinted_point(hint, || first_point_on(c, c1)).and_then(check);
    }
    let from = |x: Id, y: Id| points_on_both(c, x, y)[0].and_then(check);
    from(c1, c2).or_else(|| from(c2, c1))
}

#[cfg(test)]
mod tests {
    use super::{first_point_on, line_conic_state, pair};
    use crate::algo::measure::MeasureDef;
    use crate::kernel::{Construction, Value};
    use crate::script::load;
    use crate::Def;

    #[test]
    fn a_partial_circle_incidence_search_returns_undefined() {
        let mut c = load("O = (0, 0)\nc = Circle(O, 2)\nX = Intersect(xAxis, c, 1)").unwrap();
        let circle = c.id("c").unwrap();
        let point = c.id("X").unwrap();
        for i in 0..249_999 {
            c.add(&format!("n{i}"), Def::Measure(MeasureDef::Radius(circle)))
                .unwrap();
        }
        assert_eq!(first_point_on(&c, circle), Some(point));
        c.add("overflow", Def::Measure(MeasureDef::Radius(circle)))
            .unwrap();
        assert_eq!(first_point_on(&c, circle), None);
        crate::script::exec(&mut c, "H = Intersect(c, c, 1)").unwrap();
        assert_eq!(xy(&c, "H"), None);
    }

    fn xy(c: &Construction, label: &str) -> Option<(f64, f64)> {
        match c.value(c.id(label).unwrap()) {
            Value::Point { x, y } => Some((x, y)),
            Value::Undefined => None,
            other => panic!("{label} is not a point: {other:?}"),
        }
    }

    #[test]
    fn segment_intersection_uses_the_path_parameter_at_the_endpoint() {
        let c = load(
            "A = (0, 0)\nB = (100, 0)\nC = (100.0005, -1)\nD = (100.0005, 1)\n\
             g = Segment(A, B)\nh = Segment(C, D)\nR = Intersect(g, h)",
        )
        .unwrap();
        assert!(close(xy(&c, "R"), 100.0005, 0.0));
    }

    #[test]
    fn bounded_carriers_compact_the_first_intersection() {
        // The bounded segment in CommandsTest clips the negative root of
        // its 3D sphere. Exercise the same construction in the 2D kernel.
        for carrier in ["Segment", "Ray"] {
            let c = load(&format!(
                "O = (0, 0)\nA = (0, 0)\nB = (0, 5)\nk = Circle(O, 2)\n\
                 g = {carrier}(A, B)\nR = Intersect(k, g)\nS = Intersect(g, k, 2)"
            ))
            .unwrap();
            assert!(close(xy(&c, "R"), 0.0, 2.0));
            assert_eq!(xy(&c, "S"), None);
        }
    }

    #[test]
    fn a_labelled_intersection_and_reversed_index_share_slots() {
        let mut c = load(
            "O = (0, 0)\nk = Circle(O, 5)\nn = 0\nA = (-6, n)\nB = (6, n)\n\
             g = Segment(A, B)\nR = Intersect(g, k)\nS = Intersect(k, g, 2)",
        )
        .unwrap();
        assert!(close(xy(&c, "S"), 5.0, 0.0));
        c.set_number(c.id("n").unwrap(), 5.0).unwrap();
        assert!(close(xy(&c, "R_{2}"), 0.0, 5.0));
        assert_eq!(xy(&c, "S"), xy(&c, "R_{2}"));
    }

    #[test]
    fn rolling_back_a_labelled_slot_restores_tangent_suppression() {
        let mut c = load(
            "O = (0, 0)\nk = Circle(O, 5)\nn = 0\nA = (-6, n)\nB = (6, n)\n\
             g = Line(A, B)\nP = Intersect(g, k, 1)",
        )
        .unwrap();
        let g = c.id("g").unwrap();
        let k = c.id("k").unwrap();
        let n = c.id("n").unwrap();
        let before = c.checkpoint();
        c.add(
            "Q",
            Def::IntersectLineConic(line_conic_state::LineConicDef::new(
                g,
                k,
                pair::Output::Slot(1),
            )),
        )
        .unwrap();
        c.set_number(n, 5.0).unwrap();
        assert_eq!(xy(&c, "Q"), xy(&c, "P"));
        c.rollback(before).unwrap();
        c.add(
            "S",
            Def::IntersectLineCircle {
                line: g,
                circle: k,
                which: 1,
            },
        )
        .unwrap();
        assert_eq!(xy(&c, "S"), None);
    }

    #[test]
    fn a_bounded_conic_call_rejects_a_fourth_argument() {
        let mut c =
            load("O = (0, 0)\nk = Circle(O, 5)\nA = (-6, 0)\nB = (6, 0)\ng = Segment(A, B)")
                .unwrap();
        assert!(crate::script::exec(&mut c, "R = Intersect(g, k, B, 1)").is_err());
        assert!(c.id("R").is_none());
    }

    #[test]
    fn a_live_index_overflows_when_subtracting_one_from_the_java_minimum() {
        let mut c =
            load("O = (0, 0)\nr = 5\nk = Circle(O, r)\nn = 1\nR = Intersect(xAxis, k, n)").unwrap();
        let n = c.id("n").unwrap();
        assert!(xy(&c, "R").is_some());
        c.set_number(n, -2147483647.0).unwrap();
        assert!(xy(&c, "R").is_some());
        c.set_number(n, -2147483648.0).unwrap();
        assert_eq!(xy(&c, "R"), None);
    }

    #[test]
    fn both_labelled_intersections_survive_tangency() {
        let mut c = load(
            "O = (0, 0)\nr = 5\nk = Circle(O, r)\nn = 0\nA = (-6, n)\nB = (6, n)\ng = Line(A, B)\n\
             R = Intersect(g, k)",
        )
        .unwrap();
        assert_eq!(xy(&c, "R_{1}"), Some((-5.0, 0.0)));
        assert_eq!(xy(&c, "R_{2}"), Some((5.0, 0.0)));
        c.set_number(c.id("n").unwrap(), 5.0).unwrap();
        assert_eq!(xy(&c, "R_{1}"), Some((0.0, 5.0)));
        assert_eq!(xy(&c, "R_{2}"), Some((0.0, 5.0)));
    }

    fn close(p: Option<(f64, f64)>, x: f64, y: f64) -> bool {
        matches!(p, Some((px, py)) if (px - x).abs() < 1e-9 && (py - y).abs() < 1e-9)
    }

    fn mv(c: &mut Construction, label: &str, x: f64, y: f64) {
        c.move_point(c.id(label).unwrap(), x, y).unwrap();
    }

    const LINE_CIRCLE: &str = "A = (0, 0)\nr = 5\nk = Circle(A, r)\n\
        C = (-10, 3)\nD = (10, 3)\nf = Line(C, D)\n\
        P = Intersect(f, k, 1)\nQ = Intersect(f, k, 2)\n";

    #[test]
    fn line_points_follow_the_line_direction() {
        let mut c = load(LINE_CIRCLE).unwrap();
        assert!(close(xy(&c, "P"), -4.0, 3.0));
        assert!(close(xy(&c, "Q"), 4.0, 3.0));
        // Swapping the two points reverses the line and the order.
        mv(&mut c, "C", 10.0, 3.0);
        mv(&mut c, "D", -10.0, 3.0);
        assert!(close(xy(&c, "P"), 4.0, 3.0));
        assert!(close(xy(&c, "Q"), -4.0, 3.0));
    }

    #[test]
    fn a_tangent_point_is_only_the_first_intersection() {
        let mut c = load(LINE_CIRCLE).unwrap();
        mv(&mut c, "C", -10.0, 5.0);
        mv(&mut c, "D", 10.0, 5.0);
        assert!(close(xy(&c, "P"), 0.0, 5.0));
        assert_eq!(xy(&c, "Q"), None);
        mv(&mut c, "C", -10.0, 5.5);
        mv(&mut c, "D", 10.0, 5.5);
        assert_eq!(xy(&c, "P"), None);
        assert_eq!(xy(&c, "Q"), None);
    }

    #[test]
    fn a_point_on_line_and_circle_by_construction_comes_first() {
        let mut c = load(
            "A = (0, 0)\nB = (3, 4)\nC = (-3, -4)\nk = Circle(A, B)\nf = Line(C, B)\n\
             P = Intersect(f, k, 1)\nQ = Intersect(f, k, 2)\n",
        )
        .unwrap();
        // Along the line C comes before B, but B is on k by construction.
        assert!(close(xy(&c, "P"), 3.0, 4.0));
        assert!(close(xy(&c, "Q"), -3.0, -4.0));
        // Tangent at B: both are B.
        mv(&mut c, "C", 7.0, 1.0);
        assert!(close(xy(&c, "P"), 3.0, 4.0));
        assert!(close(xy(&c, "Q"), 3.0, 4.0));
    }

    #[test]
    fn a_free_point_on_the_circle_is_not_preferred() {
        let c = load(
            "A = (0, 0)\nr = 5\nk = Circle(A, r)\nB = (3, 4)\nC = (-3, -4)\nf = Line(C, B)\n\
             P = Intersect(f, k, 1)\nQ = Intersect(f, k, 2)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "P"), -3.0, -4.0));
        assert!(close(xy(&c, "Q"), 3.0, 4.0));
    }

    #[test]
    fn sliding_a_point_along_the_line_recomputes_the_intersections() {
        // The line stays the same, but the raw coefficients of Line(C, D)
        // change, so P and Q are recomputed with them.
        let mut c = load(LINE_CIRCLE).unwrap();
        let moved = c.move_point(c.id("C").unwrap(), -20.0, 3.0).unwrap();
        assert_eq!(moved, 3); // f, P and Q
        assert!(close(xy(&c, "P"), -4.0, 3.0));
        assert!(close(xy(&c, "Q"), 4.0, 3.0));
    }

    const CIRCLES: &str = "A = (0, 0)\nB = (8, 0)\nr = 5\nq = 5\n\
        k = Circle(A, r)\nc = Circle(B, q)\nP = Intersect(k, c, 1)\nQ = Intersect(k, c, 2)\n";

    #[test]
    fn circle_points_are_left_then_right_of_the_centres() {
        let mut c = load(CIRCLES).unwrap();
        assert!(close(xy(&c, "P"), 4.0, 3.0));
        assert!(close(xy(&c, "Q"), 4.0, -3.0));
        mv(&mut c, "B", -8.0, 0.0);
        assert!(close(xy(&c, "P"), -4.0, -3.0));
        assert!(close(xy(&c, "Q"), -4.0, 3.0));
    }

    #[test]
    fn touching_circles_have_one_intersection() {
        let mut c = load(CIRCLES).unwrap();
        mv(&mut c, "B", 10.0, 0.0);
        assert!(close(xy(&c, "P"), 5.0, 0.0));
        assert_eq!(xy(&c, "Q"), None);
        // Same centre: no intersection, whether the radii agree or not.
        mv(&mut c, "B", 0.0, 0.0);
        assert_eq!(xy(&c, "P"), None);
        c.set_number(c.id("q").unwrap(), 3.0).unwrap();
        assert_eq!(xy(&c, "P"), None);
    }

    #[test]
    fn identical_circles_through_a_common_point_meet_there() {
        let mut c = load(
            "A = (0, 0)\nB = (3, 4)\nC = (6, 0)\nk = Circle(A, B)\nc = Circle(C, B)\n\
             P = Intersect(k, c, 1)\nQ = Intersect(k, c, 2)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "P"), 3.0, 4.0));
        assert!(close(xy(&c, "Q"), 3.0, -4.0));
        mv(&mut c, "C", 0.0, 0.0);
        assert!(close(xy(&c, "P"), 3.0, 4.0));
        assert_eq!(xy(&c, "Q"), None);
    }

    #[test]
    fn the_common_point_is_followed_when_the_circles_keep_their_values() {
        // c = Circle(M, S) with M = A is k itself; moving the line moves S
        // along k, so k and c keep their values while P must follow S.
        let mut c = load(
            "A = (0, 0)\nB = (5, 0)\nk = Circle(A, B)\nG = (-9, 3)\nH = (9, 3)\n\
             h = Line(G, H)\nS = Intersect(h, k, 1)\nM = (0, 0)\nc = Circle(M, S)\n\
             P = Intersect(k, c, 1)\nQ = Intersect(k, c, 2)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "P"), -4.0, 3.0));
        mv(&mut c, "G", -9.0, -3.0);
        mv(&mut c, "H", 9.0, -3.0);
        assert!(close(xy(&c, "S"), -4.0, -3.0));
        assert!(close(xy(&c, "P"), -4.0, -3.0));
        assert_eq!(xy(&c, "Q"), None);
    }

    #[test]
    fn a_vertex_of_a_three_point_circle_comes_first() {
        let mut c = load(
            "A = (3, 4)\nB = (-3, 4)\nC = (0, -5)\nk = Circle(A, B, C)\nD = (3, -4)\n\
             f = Line(D, A)\nP = Intersect(f, k, 1)\nQ = Intersect(f, k, 2)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "P"), 3.0, 4.0));
        assert!(close(xy(&c, "Q"), 3.0, -4.0));
        // A slides along k: k keeps its value, P follows A.
        mv(&mut c, "A", 5.0, 0.0);
        assert!(close(xy(&c, "P"), 5.0, 0.0));
    }

    #[test]
    fn the_second_argument_order_reuses_the_first() {
        let c = load(
            "A = (0, 0)\nB = (8, 0)\nr = 5\nq = 5\nk = Circle(A, r)\nc = Circle(B, q)\n\
             P = Intersect(k, c, 1)\nR = Intersect(c, k, 1)\n",
        )
        .unwrap();
        assert_eq!(xy(&c, "P"), xy(&c, "R"));
    }

    #[test]
    fn the_special_case_is_decided_at_creation() {
        // k has radius 0 at creation, so the common point A is not preferred
        // later; with the circles created apart it is.
        let script = |m: &str| {
            format!(
                "M = {m}\nA = (2, 1)\nN = (5, 5)\nk = Circle(M, A)\nc = Circle(N, A)\n\
                 P = Intersect(k, c, 1)\n"
            )
        };
        let mut late = load(&script("(2, 1)")).unwrap();
        let mut early = load(&script("(0, 0)")).unwrap();
        mv(&mut late, "M", 0.0, 0.0);
        assert!(close(xy(&early, "P"), 2.0, 1.0));
        assert!(!close(xy(&late, "P"), 2.0, 1.0));
        mv(&mut early, "M", 4.0, -3.0);
        assert!(close(xy(&early, "P"), 2.0, 1.0));
    }

    #[test]
    fn a_tangent_of_the_circle_has_only_its_tangent_point() {
        let mut c = load(
            "A = (0, 0)\nr = 5\nk = Circle(A, r)\nP = (0, 6.25)\nt = Tangent(P, k)\n\
             X = Intersect(t_{1}, k, 1)\nY = Intersect(k, t_{2}, 1)\nZ = Intersect(t_{1}, k, 2)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "X"), -3.0, 4.0) || close(xy(&c, "X"), 3.0, 4.0));
        assert!(close(xy(&c, "Y"), -xy(&c, "X").unwrap().0, 4.0));
        assert_eq!(xy(&c, "Z"), None);
        mv(&mut c, "P", 1.0, 1.0);
        assert_eq!(xy(&c, "X"), None);
    }

    #[test]
    fn a_vertex_shared_by_a_three_point_circle_is_the_first_circle_point() {
        let mut c = load(
            "A = (3, 4)\nB = (-3, 4)\nC = (0, -5)\nk = Circle(A, B, C)\nM = (6, 6)\n\
             c = Circle(M, A)\nP = Intersect(k, c, 1)\nQ = Intersect(c, k, 2)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "P"), 3.0, 4.0));
        assert!(!close(xy(&c, "Q"), 3.0, 4.0));
        // A slides along k: k keeps its value, P follows A.
        mv(&mut c, "A", 4.0, -3.0);
        assert!(close(xy(&c, "P"), 4.0, -3.0));
    }

    #[test]
    fn a_tangent_parallel_to_a_line_has_only_its_tangent_point() {
        let mut c = load(
            "A = (0, 0)\nr = 5\nk = Circle(A, r)\nB = (-1, 1)\nC = (1, 1)\ng = Line(B, C)\n\
             t = Tangent(g, k)\nX = Intersect(t_{1}, k, 1)\nY = Intersect(k, t_{2}, 1)\n\
             Z = Intersect(t_{1}, k, 2)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "X"), 0.0, 5.0) || close(xy(&c, "X"), 0.0, -5.0));
        assert!(close(xy(&c, "Y"), 0.0, -xy(&c, "X").unwrap().1));
        assert_eq!(xy(&c, "Z"), None);
        // the line is the tangent's hidden parent
        let (g, x) = (c.id("g").unwrap(), c.id("X").unwrap());
        assert!(c.children(g).any(|child| child == x));
        mv(&mut c, "C", 1.0, 3.0);
        mv(&mut c, "B", -1.0, 3.0);
        assert!(close(xy(&c, "X"), 0.0, 5.0) || close(xy(&c, "X"), 0.0, -5.0));
    }

    #[test]
    fn the_point_of_a_tangent_is_its_hidden_parent() {
        let c = load(
            "A = (0, 0)\nr = 5\nk = Circle(A, r)\nP = (0, 6.25)\nt = Tangent(P, k)\n\
             X = Intersect(t_{1}, k)\n",
        )
        .unwrap();
        let (p, x) = (c.id("P").unwrap(), c.id("X").unwrap());
        assert!(c.children(p).any(|child| child == x));
    }

    #[test]
    fn the_vertex_of_an_angle_bisector_on_the_circle_comes_first() {
        let mut c = load(
            "A = (-4, 3)\nB = (1, 1)\nC = (5, 4)\nM = (2, -3)\nk = Circle(M, B)\n\
             f = AngularBisector(A, B, C)\nP = Intersect(f, k, 1)\nR = Intersect(k, f, 1)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "P"), 1.0, 1.0));
        assert!(close(xy(&c, "R"), 1.0, 1.0));
        mv(&mut c, "B", 0.0, 2.0);
        assert!(close(xy(&c, "P"), 0.0, 2.0));
    }

    #[test]
    fn the_point_of_a_tangent_on_another_circle_comes_first() {
        let mut c = load(
            "A = (0, 0)\nr = 2\nk = Circle(A, r)\nP = (5, 1)\nM = (4, 4)\nc = Circle(M, P)\n\
             t = Tangent(P, k)\nX = Intersect(t_{1}, c, 1)\nY = Intersect(c, t_{2}, 1)\n",
        )
        .unwrap();
        assert!(close(xy(&c, "X"), 5.0, 1.0));
        assert!(close(xy(&c, "Y"), 5.0, 1.0));
        mv(&mut c, "P", 6.0, -1.0);
        assert!(close(xy(&c, "X"), 6.0, -1.0));
    }

    #[test]
    fn the_second_argument_order_reuses_the_first_for_index_2() {
        let mut c = load(
            "A = (0, 0)\nB = (8, 0)\nr = 5\nq = 5\nk = Circle(A, r)\nc = Circle(B, q)\n\
             P = Intersect(k, c, 2)\nR = Intersect(c, k, 2)\nS = Intersect(c, k, 1)\n",
        )
        .unwrap();
        assert_eq!(xy(&c, "P"), xy(&c, "R"));
        assert_ne!(xy(&c, "P"), xy(&c, "S"));
        mv(&mut c, "B", -6.0, 1.0);
        assert_eq!(xy(&c, "P"), xy(&c, "R"));
    }

    #[test]
    fn the_hint_gives_what_the_definitions_give() {
        use super::{line_circle, Hint};
        use crate::kernel::Def;
        let scripts = [
            LINE_CIRCLE,
            "A = (0, 0)\nB = (3, 4)\nC = (-3, -4)\nk = Circle(A, B)\nf = Line(C, B)\n\
             P = Intersect(f, k, 1)\nQ = Intersect(f, k, 2)\n",
            "A = (3, 4)\nB = (-3, 4)\nC = (0, -5)\nk = Circle(A, B, C)\nD = (3, -4)\n\
             f = Line(D, A)\nP = Intersect(f, k, 1)\nQ = Intersect(f, k, 2)\n",
            "A = (0, 0)\nr = 5\nk = Circle(A, r)\nP = (0, 6.25)\nt = Tangent(P, k)\n\
             X = Intersect(t_{1}, k, 1)\nY = Intersect(k, t_{2}, 1)\nZ = Intersect(t_{1}, k, 2)\n",
            "A = (0, 0)\nr = 5\nk = Circle(A, r)\nB = (-1, 1)\nC = (1, 1)\ng = Line(B, C)\n\
             t = Tangent(g, k)\nX = Intersect(t_{1}, k, 1)\nZ = Intersect(t_{1}, k, 2)\n",
            "A = (-4, 3)\nB = (1, 1)\nC = (5, 4)\nM = (2, -3)\nk = Circle(M, B)\n\
             f = AngularBisector(A, B, C)\nP = Intersect(f, k, 1)\nR = Intersect(k, f, 2)\n",
            "A = (0, 0)\nB = (5, 0)\nk = Circle(A, B)\nG = (-9, 3)\nH = (9, 3)\n\
             h = Line(G, H)\nS = Intersect(h, k, 1)\nT = (1, 7)\nm = Line(T, S)\n\
             U = Intersect(m, k, 2)\n",
        ];
        let (mut checked, mut hinted) = (0, 0);
        for script in scripts {
            let c = load(script).unwrap();
            for id in c.ids() {
                if let Def::IntersectLineCircle {
                    line,
                    circle,
                    which,
                } = c.def(id)
                {
                    let hint = super::hint(&c, &c.def(id));
                    let cached = line_circle(&c, line, circle, which, hint);
                    let looked_up = line_circle(&c, line, circle, which, Hint::Lookup);
                    assert_eq!(cached, looked_up, "{script}{}", c.label(id));
                    checked += 1;
                    hinted += usize::from(hint != Hint::None);
                }
            }
        }
        assert_eq!((checked, hinted), (15, 12));

        // A circle with itself: the first point on it, by construction.
        let c = load(
            "A = (0, 0)\nB = (5, 0)\nk = Circle(A, B)\nP = Intersect(k, k, 1)\n\
             E = (4, 3)\nc = Circle(E, B)\nX = Intersect(c, k, 2)\nQ = Intersect(c, c, 1)\n\
             r = 2\nm = Circle(E, r)\nR = Intersect(m, m, 1)\nS = Intersect(m, m, 2)\n",
        )
        .unwrap();
        let mut checked = 0;
        for id in c.ids() {
            if let Def::IntersectCircles {
                c1,
                c2,
                which,
                special,
            } = c.def(id)
            {
                let special = special == Some(true);
                let hint = super::hint(&c, &c.def(id));
                let cached = super::circles(&c, c1, c2, which, special, hint);
                let looked_up = super::circles(&c, c1, c2, which, special, Hint::Lookup);
                assert_eq!(cached, looked_up, "{}", c.label(id));
                checked += 1;
            }
        }
        assert_eq!(checked, 5);
    }

    #[test]
    fn the_stored_definition_takes_the_order_and_flag_of_the_first() {
        use crate::kernel::Def;
        let c = load(
            "A = (0, 0)\nB = (8, 0)\nE = (4, 3)\nk = Circle(A, E)\nc = Circle(B, E)\n\
             r = 5\nm = Circle(A, r)\nP = Intersect(k, c, 1)\nR = Intersect(c, k, 2)\n\
             S = Intersect(m, c, 1)\nT = Intersect(c, m, 1)\n",
        )
        .unwrap();
        let id = |l: &str| c.id(l).unwrap();
        let (k, cc, m) = (id("k"), id("c"), id("m"));
        assert_eq!(
            c.def(id("P")),
            Def::IntersectCircles {
                c1: k,
                c2: cc,
                which: 0,
                special: Some(true)
            }
        );
        assert_eq!(
            c.def(id("R")),
            Def::IntersectCircles {
                c1: k,
                c2: cc,
                which: 1,
                special: Some(true)
            }
        );
        assert_eq!(
            c.def(id("T")),
            Def::IntersectCircles {
                c1: m,
                c2: cc,
                which: 0,
                special: Some(false)
            }
        );
    }
}
