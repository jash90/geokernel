// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdAreCollinear.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdAreParallel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdArePerpendicular.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdAreConcurrent.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdAreConcyclic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdAreEqual.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdAreCongruent.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdIsTangent.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreCollinear.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreParallel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoArePerpendicular.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreConcurrent.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreConcyclic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreEqual.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreCongruent.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoIsTangent.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectLineConic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoRay.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoSegment.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPolygon.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPolyLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec3D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoQuadricND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/matrix/Coords.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Boolean tests on objects: `AreCollinear`, `AreParallel`,
//! `ArePerpendicular`, `AreConcurrent`, `AreConcyclic`, `AreEqual`,
//! `AreCongruent` and `IsTangent`.
//!
//! Only GeoGebra's numeric `compute()` is ported, with the same tolerance
//! tests (`DoubleUtil.isZero`, `isEqual`, `Kernel.MIN_PRECISION`). The
//! symbolic prover is not part of the kernel.
//!
//! An input that is undefined in the kernel is read the way GeoGebra holds
//! an undefined object: NaN coordinates, so that every test fails, except a
//! line that degenerated to all-zero coefficients (see [`raw_line`]).

pub(crate) mod relation;
pub use relation::Report as RelationReport;

use super::general_conic::GeneralConicDef;
use super::measure::segment_length;
use super::vector::VectorDef;
use super::{normalized_coefficients, Group, Parents, POINT};
use crate::expr::{Element, List, MAX_EVALUATION_WORK};
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use crate::script::object;
use crate::tol::{MIN_PRECISION, STANDARD_PRECISION};

/// Everything a `GeoLine` can be: a line, a segment or a ray.
const LINE_LIKE: &[Kind] = &[Kind::Line, Kind::Segment, Kind::Ray];
/// Every kind of object `AreEqual` and `AreCongruent` compare.
const ANY: &[Kind] = &[
    Kind::Point,
    Kind::Line,
    Kind::Segment,
    Kind::Ray,
    Kind::Circle,
    Kind::Vector,
    Kind::Number,
    Kind::Boolean,
    Kind::Angle,
    Kind::Polygon,
    Kind::PolyLine,
    Kind::Conic,
    Kind::Arc,
    Kind::Sector,
    Kind::List,
    Kind::Function,
    Kind::Locus,
    Kind::Curve,
];

/// Boolean tests on objects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PredicateDef {
    /// `AreCollinear(A, B, C)`.
    Collinear(Id, Id, Id),
    /// `AreParallel(g, h)` for lines, segments and rays.
    Parallel(Id, Id),
    /// `ArePerpendicular(g, h)` for lines, segments and rays.
    Perpendicular(Id, Id),
    /// `AreConcurrent(g, h, i)` for lines, segments and rays.
    Concurrent(Id, Id, Id),
    /// `AreConcyclic(A, B, C, D)`.
    Concyclic(Id, Id, Id, Id),
    /// `AreEqual(a, b)` for objects of any kind.
    Equal(Id, Id),
    /// `AreCongruent(a, b)` for objects of any kind.
    Congruent(Id, Id),
    /// `IsTangent(line, circle)`.
    Tangent {
        line: Id,
        circle: Id,
    },
    InRegion(Id, Id),
}

/// `-eps < v < eps` (`DoubleUtil.isZero`).
fn is_zero(v: f64) -> bool {
    -STANDARD_PRECISION < v && v < STANDARD_PRECISION
}

/// `DoubleUtil.isZero(v, eps)`.
fn is_zero_eps(v: f64, eps: f64) -> bool {
    -eps < v && v < eps
}

/// `DoubleUtil.isEqual(a, b)`.
fn is_equal(a: f64, b: f64) -> bool {
    a == b || ((a - STANDARD_PRECISION) <= b && b <= (a + STANDARD_PRECISION))
}

/// `DoubleUtil.isEqual(x, y, eps)`.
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

type Line3 = (f64, f64, f64);
const NAN3: Line3 = (f64::NAN, f64::NAN, f64::NAN);

/// A point as GeoGebra holds it: NaN coordinates when it is undefined.
fn point(c: &Construction, id: Id) -> (f64, f64) {
    c.point(id).unwrap_or((f64::NAN, f64::NAN))
}

/// The raw coefficients `(x, y, z)` of a line, segment or ray, as the
/// `GeoLine` holds them. A line that degenerated to all-zero coefficients is
/// undefined in the kernel, but GeoGebra keeps the zeros, and so do the
/// parallel and perpendicular lines made from it. They are rebuilt here from
/// the points and lines they are made from; any other undefined line has NaN
/// coefficients.
fn raw_line(c: &Construction, id: Id) -> Line3 {
    super::vector::raw_or_undefined(c, id).unwrap_or(NAN3)
}

/// The start point of a ray, also when the kernel holds the ray as
/// undefined (`Ray(A, A)`): GeoGebra keeps the start point.
fn ray_start(c: &Construction, id: Id) -> Option<(f64, f64)> {
    if let Value::Ray { x, y, .. } = c.value(id) {
        return Some((x, y));
    }
    match c.def(id) {
        Def::Vector(VectorDef::RayPoints(p, _) | VectorDef::RayVector(p, _)) => c.point(p),
        _ => None,
    }
}

/// Objects that a predicate reads besides its arguments: for a line the
/// kernel holds as undefined, the objects its zero coefficients come from.
pub(crate) fn hidden_parents(c: &Construction, def: &Def) -> Vec<Id> {
    let mut ids = Vec::new();
    if let Def::Predicate(p) = *def {
        let args: Vec<Id> = p.parents().as_slice().to_vec();
        for id in args {
            if LINE_LIKE.contains(&c.kind(id)) {
                super::vector::line_hidden(c, id, &mut ids);
            }
            if matches!(p, PredicateDef::Equal(..) | PredicateDef::Congruent(..))
                && matches!(c.kind(id), Kind::Polygon | Kind::PolyLine)
            {
                ids.extend(super::polygon::inputs(c, id));
            }
        }
    }
    ids
}

/// `GeoPoint.collinearND`: the cross product of `A - B` and `A - C` vanishes.
fn collinear(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    let (bx, by) = (a.0 - b.0, a.1 - b.1);
    let (cx, cy) = (a.0 - c.0, a.1 - c.1);
    is_zero(bx * cy - by * cx)
}

/// `GeoLine.concurrent`: the determinant of the three coefficient triples.
fn concurrent(l1: Line3, l2: Line3, l3: Line3) -> bool {
    let det = l1.0 * l2.1 * l3.2 + l2.0 * l3.1 * l1.2 + l3.0 * l1.1 * l2.2
        - l3.0 * l2.1 * l1.2
        - l2.0 * l1.1 * l3.2
        - l1.0 * l3.1 * l2.2;
    is_zero(det)
}

/// `GeoPoint.concyclic`: Ptolemy's theorem with raw homogeneous coordinates.
fn concyclic(c: &Construction, points: [Id; 4]) -> bool {
    let [(ax, ay, az), (bx, by, bz), (cx, cy, cz), (dx, dy, dz)] = points.map(|id| {
        c.stored_value(id)
            .point_coords()
            .unwrap_or((f64::NAN, f64::NAN, f64::NAN))
    });
    let ab = (bx * az - ax * bz).hypot(by * az - ay * bz);
    let ac = (cx * az - ax * cz).hypot(cy * az - ay * cz);
    let ad = (dx * az - ax * dz).hypot(dy * az - ay * dz);
    let bc = (cx * bz - bx * cz).hypot(cy * bz - by * cz);
    let bd = (dx * bz - bx * dz).hypot(dy * bz - by * dz);
    let cd = (dx * cz - cx * dz).hypot(dy * cz - cy * dz);
    is_zero_eps(ab * cd + bc * ad - ac * bd, MIN_PRECISION)
        || is_zero_eps(ab * cd + ac * bd - bc * ad, MIN_PRECISION)
        || is_zero_eps(bc * ad + ac * bd - ab * cd, MIN_PRECISION)
}

/// `GeoPoint.isEqualPoint2D` for finite points: both coordinates agree.
fn same_point(p: (f64, f64), q: (f64, f64)) -> bool {
    is_equal(p.0, q.0) && is_equal(p.1, q.1)
}

/// `GeoVec3D.linDep`: the coefficient triples are proportional.
fn lin_dep(g: Line3, h: Line3) -> bool {
    let n1 = java_max(g.0.abs(), java_max(g.1.abs(), g.2.abs()));
    let n2 = java_max(h.0.abs(), java_max(h.1.abs(), h.2.abs()));
    let (x1, y1, z1) = (g.0 / n1, g.1 / n1, g.2 / n1);
    let (x2, y2, z2) = (h.0 / n2, h.1 / n2, h.2 / n2);
    is_equal(x1 * y2, x2 * y1) && is_equal(z1 * y2, z2 * y1) && is_equal(x1 * z2, x2 * z1)
}

/// Whether the kind is a line, a segment or a ray: a `GeoLine`.
pub(crate) fn is_line_kind(kind: Kind) -> bool {
    matches!(kind, Kind::Line | Kind::Segment | Kind::Ray)
}

/// `GeoLine.isParallel`: `this` is `g`, the argument `h`.
pub(crate) fn parallel(g: Line3, h: Line3) -> bool {
    is_equal(h.0 * g.1, h.1 * g.0)
}

/// `GeoLine.isPerpendicular`.
pub(crate) fn perpendicular(g: Line3, h: Line3) -> bool {
    is_equal(h.0 * g.0, -h.1 * g.1)
}

/// The coefficients a `GeoLine` holds for the value of a line, a ray or a
/// segment (the line through its end points, also when they coincide), as
/// `Operation.PARALLEL` and `PERPENDICULAR` read an inline command; NaN
/// for anything else.
pub(crate) fn line_of_value(value: &Value) -> Line3 {
    match value {
        Value::Line { a, b, c } | Value::Ray { a, b, c, .. } | Value::UndefinedLine { a, b, c } => {
            (*a, *b, *c)
        }
        Value::Segment { x1, y1, x2, y2 } => super::join((*x1, *y1), (*x2, *y2)),
        _ => NAN3,
    }
}

/// `GeoLine.isDegenerate`: all-zero direction with a finite offset.
fn degenerate(g: Line3) -> bool {
    g.0 == 0.0 && g.1 == 0.0 && g.2.is_finite()
}

/// `GeoLine.isEqualExtended` for two lines (not rays or segments).
fn lines_equal(c: &Construction, a: Id, b: Id) -> bool {
    let (ga, gb) = (raw_line(c, a), raw_line(c, b));
    if !c.value(a).is_defined() || !c.value(b).is_defined() {
        return degenerate(ga) && degenerate(gb);
    }
    lin_dep(ga, gb)
}

/// `GeoQuadricND.hasEqualMatrix`: the matrices are proportional.
fn equal_matrix(a: &[f64; 6], b: &[f64; 6]) -> bool {
    let mut lambda1 = 0.0;
    let mut equal = true;
    for i in 0..6 {
        let a_zero = is_zero(a[i]);
        let b_zero = is_zero(b[i]);
        if a_zero != b_zero {
            equal = false;
        } else if !a_zero && !b_zero {
            if lambda1 == 0.0 {
                lambda1 = a[i] / b[i];
            } else {
                equal = is_equal(a[i], lambda1 * b[i]);
            }
        }
        if !equal {
            break;
        }
    }
    equal
}

fn truth(v: Value) -> bool {
    matches!(v, Value::Bool(true))
}

fn list_equal(c: &Construction, a: List<'_>, b: List<'_>) -> bool {
    let mut stack = vec![(a, b, 0)];
    let mut work = MAX_EVALUATION_WORK;
    while let Some((a, b, i)) = stack.last_mut() {
        if a.len() != b.len() {
            return false;
        }
        if *i == a.len() {
            stack.pop();
            continue;
        }
        let Some(left) = work.checked_sub(1) else {
            return false;
        };
        work = left;
        let (left, right) = (a.object(*i), b.object(*i));
        let pair = (a.get(*i), b.get(*i));
        *i += 1;
        match pair {
            (Some(Element::List(a)), Some(Element::List(b))) => stack.push((a, b, 0)),
            (Some(Element::Value(ka, a)), Some(Element::Value(kb, b)))
                if match (left, right) {
                    (Some(a), Some(b)) => equal(c, a, b),
                    _ => equal_value(ka, a, kb, b),
                } => {}
            _ => return false,
        }
    }
    true
}

/// The equality methods whose operands can be compared from their values.
fn equal_value(ka: Kind, a: Value, kb: Kind, b: Value) -> bool {
    match (ka, kb, a, b) {
        (ka, kb, Value::Number(a), Value::Number(b)) if ka.is_number() && kb.is_number() => {
            is_equal(a, b)
        }
        (_, _, Value::Point { x, y }, Value::Point { x: u, y: v })
        | (_, _, Value::Vector { x, y }, Value::Vector { x: u, y: v }) => {
            x.is_finite() && y.is_finite() && same_point((x, y), (u, v))
        }
        (
            _,
            _,
            Value::Segment { x1, y1, x2, y2 },
            Value::Segment {
                x1: u1,
                y1: v1,
                x2: u2,
                y2: v2,
            },
        ) => {
            let (s, e, t, f) = ((x1, y1), (x2, y2), (u1, v1), (u2, v2));
            (same_point(s, t) && same_point(e, f)) || (same_point(s, f) && same_point(e, t))
        }
        (Kind::Boolean, Kind::Boolean, _, _) => truth(a) == truth(b),
        _ => false,
    }
}

fn conics_equal(a: super::conic_nd::ConicData, b: super::conic_nd::ConicData) -> bool {
    (a.ty == super::conic_nd::ConicType::Empty && b.ty == a.ty)
        || equal_matrix(&a.matrix, &b.matrix)
}

fn polygon_equal(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    let n = a.len();
    if n < 2 || b.len() != n {
        return false;
    }
    let Some(start) = b.iter().position(|&v| same_point(a[0], v)) else {
        return false;
    };
    let forwards = same_point(a[1], b[(start + 1) % n]);
    a.iter().enumerate().skip(1).all(|(i, &v)| {
        let j = if forwards {
            (start + i) % n
        } else {
            (start + n - i) % n
        };
        same_point(v, b[j])
    })
}

/// GeoPolygon compares side lengths and interior angles in both cyclic orders.
fn polygon_congruent(c: &Construction, a: Id, b: Id) -> bool {
    let Value::Polygon { area: aa } = c.value(a) else {
        return false;
    };
    if let Value::Number(bb) = c.value(b) {
        return c.kind(b).is_number() && is_equal(aa.abs(), bb);
    }
    let Value::Polygon { area: bb } = c.value(b) else {
        return false;
    };
    if !is_equal(aa.abs(), bb.abs()) {
        return false;
    }
    let signature = |id, area| {
        let vertices: Option<Vec<_>> = c.vertices(id).collect();
        let v = vertices?;
        let n = v.len();
        (0..n)
            .map(|i| {
                let p = v[(i + n - 1) % n];
                let q = v[i];
                let r = v[(i + 1) % n];
                let (s, t) = if area > 0.0 { (r, p) } else { (p, r) };
                Some((
                    segment_length(q.0, q.1, r.0, r.1),
                    super::measure::angle_of_points(s, q, t)?,
                ))
            })
            .collect::<Option<Vec<_>>>()
    };
    let (Some(a), Some(b)) = (signature(a, aa), signature(b, bb)) else {
        return false;
    };
    let n = a.len();
    if n != b.len() || n == 0 {
        return false;
    }
    let mut work = MAX_EVALUATION_WORK;
    for reverse in [false, true] {
        for shift in 0..n {
            let mut matches = true;
            for (i, &(side, angle)) in a.iter().enumerate() {
                let Some(left) = work.checked_sub(1) else {
                    return false;
                };
                work = left;
                let j = if reverse {
                    (shift + n - i) % n
                } else {
                    (shift + i) % n
                };
                let k = if reverse { (j + 1) % n } else { j };
                if !(is_equal(side, b[j].0) && is_equal(angle, b[k].1)) {
                    matches = false;
                    break;
                }
            }
            if matches {
                return true;
            }
        }
    }
    false
}

fn poly_equal(c: &Construction, a: Id, b: Id, kind: Kind) -> bool {
    let a: Option<Vec<_>> = c.vertices(a).collect();
    let b: Option<Vec<_>> = c.vertices(b).collect();
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    match kind {
        Kind::Polygon => polygon_equal(&a, &b),
        _ => {
            a.len() == b.len()
                && a.iter()
                    .enumerate()
                    .all(|(i, &v)| same_point(v, b[i]) || same_point(v, b[b.len() - 1 - i]))
        }
    }
}

fn function_equal(c: &Construction, a: Id, b: Id) -> bool {
    let Some(signature) = crate::expr::function_signature(c, a) else {
        return false;
    };
    if Some(signature) != crate::expr::function_signature(c, b) {
        return false;
    }
    if signature.boolean {
        return c.boolean_functions_equal(a, b);
    }
    let differ_at = |x| {
        let (Some(p), Some(q)) = (c.function_value(a, x), c.function_value(b, x)) else {
            return false;
        };
        p.abs() <= 1e8 && q.abs() <= 1e8 && !is_equal_eps(p, q, MIN_PRECISION)
    };
    if differ_at(0.31) || differ_at(10.89) || !c.value(a).is_defined() || !c.value(b).is_defined() {
        return false;
    }
    match (c.function_polynomial(a), c.function_polynomial(b)) {
        (Some(a), Some(b)) => a.iter().zip(b).all(|(&a, b)| is_equal(a, b)),
        _ => a == b,
    }
}

/// `GeoLine.isEqualExtended` of a line and a function: the function is a
/// polynomial of degree at most one with the line's slope and intercept.
fn line_function_equal(c: &Construction, line: Id, function: Id) -> bool {
    if !c.value(line).is_defined() || !c.value(function).is_defined() {
        return false;
    }
    let Some(poly) = c.function_polynomial(function) else {
        return false;
    };
    if poly[2..].iter().any(|&k| k != 0.0) {
        return false;
    }
    let (x, y, z) = raw_line(c, line);
    if poly[1] == 0.0 {
        is_equal(x, 0.0) && is_equal(-z / y, poly[0])
    } else {
        is_equal(-x / y, poly[1]) && is_equal(-z / y, poly[0])
    }
}

/// `isEqual` of two objects (`IndexOf`, list equality): `isEqualExtended`,
/// with "unknown" read as false.
pub(crate) fn objects_equal(c: &Construction, a: Id, b: Id) -> bool {
    objects_equal_extended(c, a, b).unwrap_or(false)
}

/// `isEqualExtended` of two objects, for `==` of an expression: `None` is
/// "unknown", which two curves are (`GeoCurveCartesianND`), even one curve
/// compared with itself.
pub(crate) fn objects_equal_extended(c: &Construction, a: Id, b: Id) -> Option<bool> {
    if c.kind(a) == Kind::Curve {
        return (c.kind(b) != Kind::Curve).then_some(false);
    }
    Some(equal(c, a, b))
}

/// `isEqualExtended` of the first object, called with the second. Kinds added
/// later are equal to nothing until they are handled here.
#[allow(unreachable_patterns)]
fn equal(c: &Construction, a: Id, b: Id) -> bool {
    let (ka, kb) = (c.kind(a), c.kind(b));
    match ka {
        Kind::Point if kb == Kind::Point => {
            match (c.point_at_infinity(a), c.point_at_infinity(b)) {
                (Some(a), Some(b)) => lin_dep(a, b),
                (None, None) => equal_value(ka, c.value(a), kb, c.value(b)),
                _ => false,
            }
        }
        Kind::Segment | Kind::Vector | Kind::Number | Kind::Angle | Kind::Boolean => {
            equal_value(ka, c.value(a), kb, c.value(b))
        }
        Kind::Line => match kb {
            Kind::Line => lines_equal(c, a, b),
            Kind::Function => line_function_equal(c, a, b),
            // A segment or ray is never equal to a line, but a line that
            // is undefined is equal to every degenerate line-like object.
            Kind::Segment | Kind::Ray => {
                (!c.value(a).is_defined() || !c.value(b).is_defined())
                    && degenerate(raw_line(c, a))
                    && degenerate(raw_line(c, b))
            }
            _ => false,
        },
        // `GeoRay.isEqualExtended` has no check that the rays are defined.
        Kind::Ray => {
            kb == Kind::Ray && {
                let (g, h) = (raw_line(c, a), raw_line(c, b));
                // `GeoLine.isSameDirection`
                let same_direction = h.0 * g.0 >= 0.0 && h.1 * g.1 >= 0.0 && parallel(g, h);
                same_direction
                    && match (ray_start(c, a), ray_start(c, b)) {
                        (Some(s), Some(t)) => same_point(t, s),
                        _ => false,
                    }
            }
        }
        Kind::Circle | Kind::Conic => {
            // GeoConicND.isEqualExtended reads the matrices with no definedness check.
            let second = c.conic_fields(b).or_else(|| c.arc(b).map(|arc| arc.conic));
            match (c.conic_fields(a), second) {
                (Some(a), Some(b)) => conics_equal(a, b),
                (None, None) => ka == Kind::Circle && kb == Kind::Circle,
                _ => false,
            }
        }
        Kind::Arc | Kind::Sector if ka == kb => match (c.arc(a), c.arc(b)) {
            (Some(a), Some(b)) => {
                a.positive == b.positive
                    && is_equal(a.start, b.start)
                    && is_equal(a.end, b.end)
                    && conics_equal(a.conic, b.conic)
            }
            _ => false,
        },
        Kind::Polygon | Kind::PolyLine => ka == kb && poly_equal(c, a, b, ka),
        Kind::List => match (c.elements(a), c.elements(b)) {
            (Some(a), Some(b)) => list_equal(c, a, b),
            _ => false,
        },
        // `c == f` of a function and a line is the line's answer
        Kind::Function if kb == Kind::Line => line_function_equal(c, b, a),
        Kind::Function => kb == Kind::Function && function_equal(c, a, b),
        Kind::Locus => a == b,
        _ => false,
    }
}

/// GeoConicND uses the parent inputs of a parabola, ellipse, hyperbola
/// or double line only when both algorithms have the expected arity.
fn conic_congruence_inputs(c: &Construction, id: Id) -> Option<usize> {
    match c.def(id) {
        Def::Equation(_) => {
            let inputs = c.read_ids(&c.def(id)).len();
            (inputs > 0).then_some(inputs)
        }
        Def::GeneralConic(GeneralConicDef::CoefficientExpr { .. }) => Some(1),
        _ => Some(c.inputs(id).count()),
    }
}

pub(crate) fn invalid_conic_congruence(c: &Construction, a: Id, b: Id) -> bool {
    use super::conic_nd::ConicType;

    let (Some(first), Some(second)) = (super::conic_object(c, a), super::conic_object(c, b)) else {
        return false;
    };
    let (arity, supported): (usize, fn(Def) -> bool) = match (first.ty, second.ty) {
        (ConicType::Parabola, ConicType::Parabola) => (2, |def| {
            matches!(def, Def::GeneralConic(GeneralConicDef::Parabola { .. }))
        }),
        (ConicType::Ellipse, ConicType::Ellipse)
        | (ConicType::Hyperbola, ConicType::Hyperbola)
        | (ConicType::DoubleLine, ConicType::DoubleLine) => (3, |def| {
            matches!(def, Def::GeneralConic(GeneralConicDef::FociPoint { .. }))
        }),
        _ => return false,
    };
    // A free conic has no parent algorithm. With the expected arity,
    // a different algorithm can provide inputs of incompatible classes.
    match (conic_congruence_inputs(c, a), conic_congruence_inputs(c, b)) {
        (None, _) | (_, None) => true,
        (Some(n), Some(m)) => {
            n == arity && m == arity && !(supported(c.def(a)) && supported(c.def(b)))
        }
    }
}

/// `isCongruent` of the first object, called with the second. `None` is the
/// prover's "unknown".
fn congruent(c: &Construction, a: Id, b: Id) -> Option<bool> {
    let (ka, kb) = (c.kind(a), c.kind(b));
    let (ka_id, kb_id) = (a, b);
    Some(match ka {
        Kind::Point => kb == Kind::Point,
        Kind::Line | Kind::Ray => LINE_LIKE.contains(&kb),
        Kind::Segment => match (c.value(a), c.value(b)) {
            (
                Value::Segment { x1, y1, x2, y2 },
                Value::Segment {
                    x1: u1,
                    y1: v1,
                    x2: u2,
                    y2: v2,
                },
            ) => is_equal(
                segment_length(x1, y1, x2, y2),
                segment_length(u1, v1, u2, v2),
            ),
            _ => false,
        },
        Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector => {
            use super::conic_nd::ConicType;
            let (Some(a), Some(b)) = (super::conic_object(c, a), super::conic_object(c, b)) else {
                return Some(false);
            };
            return Some(match (a.ty, b.ty) {
                (ConicType::Circle, ConicType::Circle) => is_equal(a.half_axes[0], b.half_axes[0]),
                (ConicType::Parabola, ConicType::Parabola) => {
                    match (parabola_parameter(c, ka_id), parabola_parameter(c, kb_id)) {
                        (Some(d1), Some(d2)) => is_equal(d1, d2),
                        _ => false,
                    }
                }
                (ConicType::Ellipse, ConicType::Ellipse)
                | (ConicType::Hyperbola, ConicType::Hyperbola)
                | (ConicType::DoubleLine, ConicType::DoubleLine) => {
                    let ellipse = a.ty == ConicType::Ellipse;
                    match (
                        foci_lengths(c, ka_id, ellipse),
                        foci_lengths(c, kb_id, ellipse),
                    ) {
                        (Some((d1, d2)), Some((e1, e2))) => is_equal(d1, e1) && is_equal(d2, e2),
                        _ => false,
                    }
                }
                _ => false,
            });
        }
        Kind::Polygon => polygon_congruent(c, a, b),
        _ => equal(c, a, b),
    })
}

/// `GeoConicND.isCongruent` of two parabolas: the distance of the focus
/// from the closest point of the directrix, read from `Parabola(F, d)`.
fn parabola_parameter(c: &Construction, id: Id) -> Option<f64> {
    let Def::GeneralConic(GeneralConicDef::Parabola { focus, directrix }) = c.def(id) else {
        return None;
    };
    let f = point(c, focus);
    match super::path::project(c, directrix, f)? {
        Value::Point { x, y } => Some((x - f.0).hypot(y - f.1)),
        _ => None,
    }
}

/// `GeoConicND.isCongruent` of two ellipses, hyperbolas or double lines
/// made from two foci and a point: the distance of the foci and the sum
/// (ellipse) or the absolute difference of the distances to the point.
fn foci_lengths(c: &Construction, id: Id, ellipse: bool) -> Option<(f64, f64)> {
    let Def::GeneralConic(GeneralConicDef::FociPoint {
        f1, f2, through, ..
    }) = c.def(id)
    else {
        return None;
    };
    let (f1, f2, p) = (point(c, f1), point(c, f2), point(c, through));
    let dist = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    let (r1, r2) = (dist(f1, p), dist(f2, p));
    Some((
        dist(f1, f2),
        if ellipse { r1 + r2 } else { (r1 - r2).abs() },
    ))
}

/// `AlgoIsTangent.compute`: a tangent of the circle by construction, or a
/// line that meets it in exactly one point (`AlgoIntersectLineConic`).
fn tangent(c: &Construction, line: Id, circle: Id) -> bool {
    if let Def::Lines(d) = c.def(line) {
        if super::lines::tangent_point_on(c, d, circle).is_some() {
            return true;
        }
    }
    if let Def::ConicPart(d) = c.def(line) {
        if super::conic_parts::tangent_point_on(c, d, circle).is_some() {
            return true;
        }
    }
    // AlgoIsTangent.java uses the stored matrix via AlgoIntersectLineConic.java.
    let Some(d) = c
        .conic_fields(circle)
        .or_else(|| c.arc(circle).map(|a| a.conic))
    else {
        return false;
    };
    let g = raw_line(c, line);
    let (x, y, z) = normalized_coefficients(g, 2.0, 0.5);
    let m = d.matrix;
    // An arbitrary point of the line.
    let (px, py) = if x.abs() > y.abs() {
        (-z / x, 0.0)
    } else {
        (0.0, -z / y)
    };
    let sv_x = m[0] * y - m[3] * x;
    let sv_y = m[3] * y - m[1] * x;
    let u = y * sv_x - x * sv_y;
    let d = px * sv_x + py * sv_y + m[4] * y - m[5] * x;
    let w = m[2]
        + m[4] * px
        + m[5] * py
        + py * (m[5] + m[3] * px + m[1] * py)
        + px * (m[4] + m[0] * px + m[3] * py);
    let delta = java_min(
        MIN_PRECISION,
        java_max(1.0, (2.0 * d).abs() + u.abs() + w.abs()) * STANDARD_PRECISION,
    );
    if is_zero(u) {
        // A line meeting the circle once is not a tangent.
        return false;
    }
    is_equal_eps(d * d - u * w, 0.0, delta)
}

/// Whether `point ∈ object` takes the object as a region or a path
/// (`Operation.IS_ELEMENT_OF`): conics, their parts, polygons and functions
/// are regions, lines, segments, rays and polylines paths.
pub(crate) fn is_element_set(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Circle
            | Kind::Conic
            | Kind::Arc
            | Kind::Sector
            | Kind::Polygon
            | Kind::Function
            | Kind::Line
            | Kind::Segment
            | Kind::Ray
            | Kind::PolyLine
    )
}

/// `point ∈ object` for a point object (`Operation.IS_ELEMENT_OF`): a region
/// first (`Region.isInRegion`), else a path (`Path.isOnPath` at
/// `STANDARD_PRECISION`). The result is a defined boolean, false for an
/// undefined point or object.
pub(crate) fn point_element_of(c: &Construction, point: Id, object: Id) -> bool {
    match c.kind(object) {
        Kind::Line | Kind::Segment | Kind::Ray | Kind::PolyLine => c
            .point(point)
            .and_then(|p| relation::on_path(c, object, p, &|_| false))
            .unwrap_or(false),
        _ => in_region(c, point, object),
    }
}

/// The coordinates `GeoFunction.isInRegion` reads: the point's separately
/// stored `x2D`, `y2D`. A new point holds (0, 0), and only a region that
/// places the point refreshes them from its coordinates (`updateCoords2D` in
/// `pointChangedForRegion` of a polygon, a conic or a conic part, and in
/// `GeoFunctionNVar.isInRegion` of a Boolean function of x and y); a moved,
/// dependent or set point keeps the stale pair, so `IsInRegion(P, f)` of a
/// function `f` reads f at x = 0 for every other point.
fn coords_2d(c: &Construction, point: Id) -> (f64, f64) {
    let region = match c.def(point) {
        Def::Path(super::path::PathDef::InRegion { region })
        | Def::Point(super::point::PointDef::ClosestInRegion { region, .. }) => region,
        _ => return (0.0, 0.0),
    };
    if super::path::boolean_region(c, region) == Some(false) {
        (0.0, 0.0)
    } else {
        c.point(point).unwrap_or((0.0, 0.0))
    }
}

/// Numeric region membership (AlgoIsInRegion).
fn in_region(c: &Construction, point: Id, region: Id) -> bool {
    use super::path::{conic_contains, part_contains, polygon_contains};

    let Some(p) = c.point(point) else {
        return false;
    };
    if super::path::boolean_region(c, region) == Some(true) {
        return c.function_value_xy(region, p.0, p.1) == Some(1.0);
    }
    if let Some(signature) = crate::expr::function_signature(c, region) {
        let p = coords_2d(c, point);
        let coordinate = if signature.of_y { p.1 } else { p.0 };
        return signature.boolean && c.function_value(region, coordinate) == Some(1.0);
    }
    if c.kind(region) == Kind::Polygon {
        let work = crate::expr::IntersectionWork::new();
        let vertices = c
            .vertices(region)
            .map(|p| work.charge(2).then_some(p).flatten());
        return vertices
            .collect::<Option<Vec<_>>>()
            .is_some_and(|vertices| polygon_contains(&vertices, p));
    }
    super::conic_object(c, region).is_some_and(|d| {
        conic_contains(&d, p)
            && c.arc(region)
                .is_none_or(|arc| arc.defined && part_contains(&arc, p))
    })
}

impl Group for PredicateDef {
    fn kind(&self) -> Kind {
        Kind::Boolean
    }

    fn parents(&self) -> Parents {
        match *self {
            PredicateDef::Collinear(a, b, d) | PredicateDef::Concurrent(a, b, d) => {
                Parents::of(&[a, b, d])
            }
            PredicateDef::Parallel(a, b)
            | PredicateDef::Perpendicular(a, b)
            | PredicateDef::Equal(a, b)
            | PredicateDef::Congruent(a, b)
            | PredicateDef::InRegion(a, b) => Parents::of(&[a, b]),
            PredicateDef::Concyclic(a, b, d, e) => Parents::of(&[a, b, d, e]),
            PredicateDef::Tangent { line, circle } => Parents::of(&[line, circle]),
        }
    }

    fn check(&self, c: &Construction) -> Result<(), Error> {
        match *self {
            PredicateDef::Collinear(a, b, d) => {
                c.expect(a, POINT)?;
                c.expect(b, POINT)?;
                c.expect(d, POINT)
            }
            PredicateDef::Concyclic(a, b, d, e) => {
                c.expect(a, POINT)?;
                c.expect(b, POINT)?;
                c.expect(d, POINT)?;
                c.expect(e, POINT)
            }
            PredicateDef::Parallel(a, b) | PredicateDef::Perpendicular(a, b) => {
                c.expect(a, LINE_LIKE)?;
                c.expect(b, LINE_LIKE)
            }
            PredicateDef::Concurrent(a, b, d) => {
                c.expect(a, LINE_LIKE)?;
                c.expect(b, LINE_LIKE)?;
                c.expect(d, LINE_LIKE)
            }
            PredicateDef::Equal(a, b) | PredicateDef::Congruent(a, b) => {
                c.expect(a, ANY)?;
                c.expect(b, ANY)
            }
            PredicateDef::InRegion(point, region) => {
                c.expect(point, POINT)?;
                super::path::check_region(c, region)
            }
            PredicateDef::Tangent { line, circle } => {
                c.expect(line, super::CARRIERS)?;
                c.expect(circle, super::CONIC_OBJECTS)
            }
        }
    }

    fn compute(&self, c: &Construction) -> Option<Value> {
        let answer = |b: bool| Some(Value::Bool(b));
        match *self {
            PredicateDef::Collinear(a, b, d) => {
                answer(collinear(point(c, a), point(c, b), point(c, d)))
            }
            PredicateDef::Parallel(a, b) => answer(parallel(raw_line(c, a), raw_line(c, b))),
            PredicateDef::Perpendicular(a, b) => {
                answer(perpendicular(raw_line(c, a), raw_line(c, b)))
            }
            PredicateDef::Concurrent(a, b, d) => {
                answer(concurrent(raw_line(c, a), raw_line(c, b), raw_line(c, d)))
            }
            PredicateDef::Concyclic(a, b, d, e) => answer(concyclic(c, [a, b, d, e])),
            PredicateDef::Equal(a, b) => answer(equal(c, a, b)),
            PredicateDef::Congruent(a, b) => congruent(c, a, b).map(Value::Bool),
            PredicateDef::Tangent { line, circle } => answer(tangent(c, line, circle)),
            PredicateDef::InRegion(point, region) => answer(in_region(c, point, region)),
        }
    }

    fn parse(c: &Construction, func: &str, args: &[&str]) -> Option<Result<Self, String>> {
        let wanted = match func {
            "AreCollinear" | "AreConcurrent" => 3,
            "AreConcyclic" => 4,
            "AreParallel" | "ArePerpendicular" | "AreEqual" | "AreCongruent" | "IsTangent"
            | "IsInRegion" => 2,
            _ => return None,
        };
        let n = args.len();
        if n != wanted {
            return Some(Err(format!("`{func}` does not take {n} argument(s)")));
        }
        let mut ids = [Id(0); 4];
        for (slot, arg) in ids.iter_mut().zip(args) {
            match object(c, arg) {
                Ok(id) => *slot = id,
                Err(e) => return Some(Err(e)),
            }
        }
        let [a, b, d, e] = ids;
        if func == "AreCongruent" && invalid_conic_congruence(c, a, b) {
            return Some(Err("Invalid input".into()));
        }

        Some(Ok(match func {
            "AreCollinear" => PredicateDef::Collinear(a, b, d),
            "AreConcurrent" => PredicateDef::Concurrent(a, b, d),
            "AreConcyclic" => PredicateDef::Concyclic(a, b, d, e),
            "AreParallel" => PredicateDef::Parallel(a, b),
            "ArePerpendicular" => PredicateDef::Perpendicular(a, b),
            "AreEqual" => PredicateDef::Equal(a, b),
            "AreCongruent" => PredicateDef::Congruent(a, b),
            "IsInRegion" => PredicateDef::InRegion(a, b),
            _ => PredicateDef::Tangent { line: a, circle: b },
        }))
    }
}
#[cfg(test)]
mod tests {
    use crate::{script, Value};

    #[test]
    fn conic_congruence_checks_the_parent_algorithm_inputs() {
        let mut c = script::load(
            "A = (-1, 0)\nB = (1, 0)\nP = (0, 2)\ne = Ellipse(A, B, P)\nf = Ellipse(A, B, 3)\ng: x^2 + 4y^2 = 4",
        )
        .unwrap();
        for input in ["t = AreCongruent(e, f)", "t = AreCongruent(e, g)"] {
            assert_eq!(script::exec(&mut c, input).unwrap_err(), "Invalid input");
            assert!(c.id("t").is_none());
        }
        let t = script::exec(&mut c, "t = AreCongruent(e, e)")
            .unwrap()
            .unwrap();
        assert_eq!(c.value(t), Value::Bool(true));
    }

    #[test]
    fn a_failed_live_congruence_comparison_keeps_the_boolean() {
        let mut c = script::load(
            "a = 1\nb = 1\nr = 4\ne: a*x^2 + b*y^2 = r\nf: a*x^2 + b*y^2 = r\nt = AreCongruent(e, f)",
        )
        .unwrap();
        let t = c.id("t").unwrap();
        assert_eq!(c.value(t), Value::Bool(true));
        c.set_number(c.id("b").unwrap(), 4.0).unwrap();
        assert_eq!(c.value(t), Value::Bool(true));
    }
}
