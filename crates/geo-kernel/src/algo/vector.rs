// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawVectorModel.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DefaultVectorShape.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/BasicCommandProcessorFactory.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/Commands.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdRay.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdTranslate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdOrthogonalLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdUnitVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdOrthogonalVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdUnitOrthogonalVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdLength.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoVectorPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectLines.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoDimension.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTranslate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTranslateVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoJoinPointsRay.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRayPointVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLinePointVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoOrthoLinePointVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLinePointLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoOrthoLinePointLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoUnitVector2D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoUnitVectorLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoUnitVectorVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoOrthoVectorLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoOrthoVectorVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoUnitOrthoVectorLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoUnitOrthoVectorVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLengthVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec3D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoRay.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoSegment.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/LimitedPath.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/Operation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Transform.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/TransformTranslate.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Vectors and rays: `Vector`, free vectors, `Ray`, `Translate`, lines
//! through a point with a direction vector, `Direction`, `UnitVector`,
//! `OrthogonalVector`, `UnitOrthogonalVector` and `Length` of a vector.
//!
//! GeoGebra makes a line or a ray from raw coefficients `(x, y, z)` of
//! `x*X + y*Y + z = 0` whose scale the algorithm decides, and calls the
//! line undefined when both `x` and `y` are zero within
//! `STANDARD_PRECISION`. `Value::Line` and `Value::Ray` hold those raw
//! coefficients (see [`stored_line`]).
//!
//! `Direction(l)` is `(y, -x)` and `OrthogonalVector(l)` is `(x, y)` of the
//! raw coefficients, so their length depends on the raw scale.

use super::lines::LineDef;
use super::point::CoordMode;
use super::{Group, Parents, POINT};
use crate::expr::{Element, List};
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use crate::script::object;
use crate::tol::STANDARD_PRECISION;

#[path = "vector_matrix.rs"]
pub(crate) mod matrix;

const VECTOR: &[Kind] = &[Kind::Vector];
const COORDS: &[Kind] = &[Kind::Point, Kind::Vector];
const DIRECTED: &[Kind] = &[
    Kind::Point,
    Kind::Vector,
    Kind::Line,
    Kind::Segment,
    Kind::Ray,
];
const MATRIX_TARGET: &[Kind] = &[
    Kind::Point,
    Kind::Vector,
    Kind::Line,
    Kind::Polygon,
    Kind::PolyLine,
    Kind::Curve,
    Kind::Function,
    Kind::Image,
];
const LIST: &[Kind] = &[Kind::List];
/// CmdTranslate reads the first two coordinates of any GeoVec3D. A
/// line, segment or ray contributes its normal.
pub(super) const OFFSETS: &[Kind] = &[
    Kind::Vector,
    Kind::Point,
    Kind::Line,
    Kind::Segment,
    Kind::Ray,
];

pub(super) fn translation(c: &Construction, id: Id) -> Option<(f64, f64)> {
    match c.kind(id) {
        Kind::Point => point(c, id),
        Kind::Vector => vector(c, id),
        _ => c.raw_carrier(id).map(|(a, b, _)| (a, b)),
    }
}

/// Kinds of object `Translate` moves here. A circle is translated by
/// [`crate::algo::general_conic::GeneralConicDef`], which keeps its axes,
/// and a part of a conic by [`crate::algo::arc::ArcDef`].
const TRANSLATABLE: &[Kind] = &[
    Kind::Point,
    Kind::Line,
    Kind::Segment,
    Kind::Ray,
    Kind::Vector,
    Kind::Polygon,
    Kind::PolyLine,
    Kind::Image,
];

/// Screen geometry from DrawVectorModel and DefaultVectorShape.
pub fn vector_head(
    from: (f64, f64),
    tip: (f64, f64),
    thickness: f64,
    open: bool,
) -> Option<[(f64, f64); 3]> {
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let length = dx.hypot(dy);
    if length <= 0.0 || !length.is_finite() {
        return None;
    }
    let (depth, half_width) = if open {
        (thickness, thickness)
    } else {
        let depth = length.min(if thickness < 8.0 {
            12.0 + thickness
        } else {
            3.0 * thickness
        });
        (depth, depth / 4.0)
    };
    let (ux, uy) = (dx / length, dy / length);
    let (bx, by) = (tip.0 - depth * ux, tip.1 - depth * uy);
    Some([
        (bx - half_width * uy, by + half_width * ux),
        tip,
        (bx + half_width * uy, by - half_width * ux),
    ])
}

fn only(kind: Kind) -> &'static [Kind] {
    match kind {
        Kind::Point => &[Kind::Point],
        Kind::Line => &[Kind::Line],
        Kind::Segment => &[Kind::Segment],
        Kind::Circle => &[Kind::Circle],
        Kind::Number | Kind::Angle => &[Kind::Number],
        Kind::Vector => &[Kind::Vector],
        Kind::Ray => &[Kind::Ray],
        Kind::Boolean => &[Kind::Boolean],
        Kind::Function => &[Kind::Function],
        Kind::Text => &[Kind::Text],
        Kind::FunctionNVar => &[Kind::FunctionNVar],
        Kind::Polygon => &[Kind::Polygon],
        Kind::PolyLine => &[Kind::PolyLine],
        Kind::List => &[Kind::List],
        Kind::Conic => &[Kind::Conic],
        Kind::Arc => &[Kind::Arc],
        Kind::Sector => &[Kind::Sector],
        Kind::Locus => &[Kind::Locus],
        Kind::Curve => &[Kind::Curve],
        Kind::Image => &[Kind::Image],
        Kind::Button | Kind::InputBox | Kind::PieChart | Kind::ImplicitCurve | Kind::PenStroke => {
            &[]
        }
    }
}

/// Vectors, rays and the objects made from them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VectorDef {
    /// `v = (x, y)` with a lower-case label: a vector the user can change.
    Free { x: f64, y: f64 },
    /// `Vector(A, B)`: from `A` to `B`.
    Between(Id, Id),
    /// `Vector(A)`: the position vector of `A`.
    Position(Id),
    /// `Vector(v)` used inside an expression: carry through the vector.
    Same(Id),
    /// `Ray(A, B)`: from `A` through `B`.
    RayPoints(Id, Id),
    /// `Ray(A, v)`: from `A` in the direction of the vector `v`.
    RayVector(Id, Id),
    /// `Line(A, v)`: through `A` with direction `v`.
    LineVector(Id, Id),
    /// `OrthogonalLine(A, v)` and `PerpendicularLine(A, v)`.
    OrthoLineVector(Id, Id),
    /// `Translate(object, v)`; `kind` is the kind of `src` and so of the image.
    Translate { kind: Kind, src: Id, by: Id },
    /// `Translate(v, A)`: the vector `v` drawn from `A`.
    TranslateTo { vector: Id, start: Id },
    /// `Direction(l)` of a line, segment or ray.
    Direction(Id),
    /// `UnitVector(v)` of a vector, line, segment or ray.
    Unit(Id),
    /// `ToComplex(v)`, `ToPolar(v)` and `ToPoint(v)`: a copy of the vector
    /// that only shows in another coordinate style (`AlgoToComplexPolar`).
    Convert { source: Id, mode: CoordMode },
    /// `OrthogonalVector(v)` and `PerpendicularVector(v)`.
    Ortho(Id),
    /// `UnitOrthogonalVector(v)` and `UnitPerpendicularVector(v)`.
    UnitOrtho(Id),
    /// `Length(v)` of a vector.
    Length(Id),
    /// `Dimension(A)` and `Dimension(v)`.
    Dimension(Id),
    /// `ApplyMatrix(matrix, object)`, storing the source kind. A function
    /// becomes a Cartesian curve.
    ApplyMatrix { matrix: Id, src: Id, kind: Kind },
    /// `Determinant(matrix)` of a square matrix.
    Determinant(Id),
    /// `MatrixRank(matrix)` of a rectangular matrix.
    MatrixRank(Id),
    /// `Dot(list, list)` uses each entry's numeric value.
    DotLists(Id, Id),
}

impl VectorDef {
    pub(crate) fn vector_result(name: &str) -> bool {
        matches!(
            name,
            "Vector"
                | "Direction"
                | "UnitVector"
                | "OrthogonalVector"
                | "PerpendicularVector"
                | "UnitOrthogonalVector"
                | "UnitPerpendicularVector"
        )
    }
}

/// `DoubleUtil.isZero`.
fn is_zero(v: f64) -> bool {
    -STANDARD_PRECISION < v && v < STANDARD_PRECISION
}

/// `MyMath.length(x, y)`: scales by the larger component.
fn ggb_length(x: f64, y: f64) -> f64 {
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

/// GeoGebra's raw coefficients `(x, y, z)` as `Value::Line` and `Value::Ray`
/// store them; `None` where GeoGebra's `GeoLine.isDefined` is false or a
/// coefficient is not finite. Every line and ray value of this group comes
/// from here.
pub(crate) fn stored_line(x: f64, y: f64, z: f64) -> Option<(f64, f64, f64)> {
    if !(x.is_finite() && y.is_finite() && z.is_finite()) || is_zero(x) && is_zero(y) {
        return None;
    }
    Some((x, y, z))
}

fn point(c: &Construction, id: Id) -> Option<(f64, f64)> {
    match c.value(id) {
        Value::Point { x, y } => Some((x, y)),
        _ => None,
    }
}

fn vector(c: &Construction, id: Id) -> Option<(f64, f64)> {
    match c.value(id) {
        Value::Vector { x, y } => Some((x, y)),
        _ => None,
    }
}

fn coords(c: &Construction, id: Id) -> Option<(f64, f64)> {
    match c.value(id) {
        Value::Point { x, y } | Value::Vector { x, y } => Some((x, y)),
        _ => None,
    }
}

fn dot_lists(a: List<'_>, b: List<'_>) -> Option<f64> {
    if a.len() != b.len() {
        return None;
    }
    let number = |element| match element {
        Element::Value(_, Value::Number(x)) => Some(x),
        Element::Value(_, Value::Bool(b)) => Some(f64::from(u8::from(b))),
        _ => None,
    };
    a.iter()
        .zip(b.iter())
        .try_fold(0.0, |sum, (x, y)| Some(sum + number(x)? * number(y)?))
}

/// `GeoVec3D.lineThroughPointVector`: through `p` with direction `v`.
fn raw_along(p: (f64, f64), v: (f64, f64)) -> (f64, f64, f64) {
    (-v.1, v.0, p.0 * v.1 - p.1 * v.0)
}

/// `AlgoOrthoLinePointVector`: `GeoVec3D.cross(P, -v.y, v.x, 0)`.
fn raw_ortho(c: &Construction, p: Id, v: Id) -> Option<(f64, f64, f64)> {
    let (x, y) = vector(c, v)?;
    Some(super::basic::cross_direction(
        c.stored_value(p).point_coords()?,
        (-y, x),
    ))
}

/// The raw `(x, y)` of a line, segment or ray, also when the kernel holds
/// the line undefined (see [`undefined_raw`]).
fn normal_of(c: &Construction, id: Id) -> Option<(f64, f64)> {
    let (x, y, _) = raw_or_undefined(c, id)?;
    Some((x, y))
}

pub(crate) fn raw_or_undefined(c: &Construction, id: Id) -> Option<(f64, f64, f64)> {
    c.raw_carrier(id).or_else(|| undefined_raw(c, id))
}

/// The raw coefficients of a direction line, or of a function taken as one.
fn raw_or_function(c: &Construction, id: Id) -> Option<(f64, f64, f64)> {
    raw_or_undefined(c, id).or_else(|| super::basic::function_carrier(c, id))
}

/// GeoGebra's raw coefficients of a line or ray that the kernel holds as
/// undefined.
///
/// GeoGebra calls a line undefined when its `x` and `y` are both below
/// `STANDARD_PRECISION`, but it keeps them, and `Direction`,
/// `OrthogonalVector` and the unit vectors read them (a tiny or zero
/// vector, or a unit vector of the tiny one). `Value::Undefined` carries no
/// coefficients. A fit stores its raw triple, so successive edits can update
/// its direction while it stays undefined. The coefficients are recomputed for the
/// lines made from points and directions: `AlgoJoinPoints`,
/// `AlgoJoinPointsRay`, `AlgoRayPointVector`, `AlgoLinePointVector`,
/// `AlgoOrthoLinePointVector`, and parallels, perpendiculars and
/// translations of these. `None` when an input is undefined (GeoGebra's
/// coefficients are then NaN) or the line is made otherwise.
fn undefined_raw(c: &Construction, id: Id) -> Option<(f64, f64, f64)> {
    if let Value::UndefinedLine { a, b, c } = c.stored_value(id) {
        return Some((a, b, c));
    }
    undefined_definition(c, &c.def(id))
}

/// [`undefined_raw`] for a definition rather than an object: the
/// coefficients GeoGebra keeps for a line an inline command gives as
/// undefined (`Line(A, A)`).
pub(crate) fn undefined_definition(c: &Construction, def: &Def) -> Option<(f64, f64, f64)> {
    match *def {
        Def::Line(p, q) | Def::Vector(VectorDef::RayPoints(p, q)) => {
            super::basic::raw_line_through(c, p, q)
        }
        Def::Vector(VectorDef::RayVector(p, v) | VectorDef::LineVector(p, v)) => {
            Some(raw_along(point(c, p)?, vector(c, v)?))
        }
        Def::Vector(VectorDef::OrthoLineVector(p, v)) => raw_ortho(c, p, v),
        Def::Lines(LineDef::BisectorPoints(p, q)) => {
            // `AlgoLineBisector`.
            let (a, b) = (point(c, p)?, point(c, q)?);
            let (gx, gy) = (a.0 - b.0, a.1 - b.1);
            Some((gx, gy, -((a.0 + b.0) * gx + (a.1 + b.1) * gy) / 2.0))
        }
        Def::Parallel { through, to } => {
            super::basic::raw_parallel(c, through, raw_or_function(c, to)?)
        }
        Def::Perpendicular { through, to } => {
            super::basic::raw_perpendicular(c, through, raw_or_function(c, to)?)
        }
        Def::Vector(VectorDef::Translate { src, by, .. }) => {
            // `GeoLine.translate`.
            let (dx, dy) = translation(c, by)?;
            let (x, y, z) = raw_or_undefined(c, src)?;
            Some((x, y, z - (x * dx + y * dy)))
        }
        _ => None,
    }
}

/// Objects that a direction vector reads besides its argument.
///
/// For a line the kernel holds as undefined, [`undefined_raw`] reads the
/// objects of the line's definition: the points and vectors it is made from,
/// and the line, ray or segment that a parallel, perpendicular or
/// translation is made from. The line stays undefined while they change, so
/// the vector must be recomputed from them directly.
pub(crate) fn hidden_parents(c: &Construction, def: &Def) -> Vec<Id> {
    let mut ids = Vec::new();
    if let Def::Vector(
        VectorDef::Direction(l)
        | VectorDef::Unit(l)
        | VectorDef::Ortho(l)
        | VectorDef::UnitOrtho(l)
        | VectorDef::Dimension(l),
    ) = *def
    {
        if c.kind(l) != Kind::Point {
            line_hidden(c, l, &mut ids);
        }
    }
    ids
}

/// The objects [`undefined_raw`] reads for the line `l`, added to `ids`.
pub(crate) fn line_hidden(c: &Construction, l: Id, ids: &mut Vec<Id>) {
    let mut push = |s: Id| {
        if !ids.contains(&s) {
            ids.push(s);
        }
    };
    let mut id = l;
    loop {
        match c.def(id) {
            Def::Line(p, q)
            | Def::Lines(LineDef::BisectorPoints(p, q))
            | Def::Vector(
                VectorDef::RayPoints(p, q)
                | VectorDef::RayVector(p, q)
                | VectorDef::LineVector(p, q)
                | VectorDef::OrthoLineVector(p, q),
            ) => {
                push(p);
                push(q);
                return;
            }
            Def::Parallel { through, to } | Def::Perpendicular { through, to } => {
                push(through);
                push(to);
                id = to;
            }
            Def::Vector(VectorDef::Translate { src, by, .. }) => {
                push(by);
                push(src);
                id = src;
            }
            _ => return,
        }
    }
}

/// The `(x, y)` of a vector, or the raw direction `(y, -x)` of a line,
/// segment or ray (`AlgoUnitVectorVector`, `AlgoUnitVectorLine`).
fn direction_of(c: &Construction, id: Id) -> Option<(f64, f64)> {
    match c.kind(id) {
        // The direction algorithms read the raw fields, including at infinity.
        Kind::Point => c.stored_value(id).point_coords().map(|(x, y, _)| (x, y)),
        Kind::Vector => vector(c, id),
        _ => {
            let (x, y) = normal_of(c, id)?;
            Some((y, -x))
        }
    }
}

/// `(x, y)` divided by its length; `None` for a zero vector.
fn unit(x: f64, y: f64) -> Option<Value> {
    let len = ggb_length(x, y);
    let (ux, uy) = (x / len, y / len);
    (ux.is_finite() && uy.is_finite()).then_some(Value::Vector { x: ux, y: uy })
}

/// A line of this group: `GeoLine.isDefined` refuses NaN and a zero normal
/// only, so a line along a vector with an infinite coordinate is defined.
fn line_value((x, y, z): (f64, f64, f64)) -> Option<Value> {
    super::line_value(x, y, z)
}

fn ray_value(start: (f64, f64), (x, y, z): (f64, f64, f64)) -> Option<Value> {
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        return None;
    }
    Some(Value::Ray {
        x: start.0,
        y: start.1,
        a: x,
        b: y,
        c: z,
    })
}

/// `AlgoTranslate`: the image of the value `v` under the translation by
/// `(dx, dy)`. GeoGebra moves a line by changing its constant
/// (`GeoLine.translate`), a circle by moving its centre, a segment and a ray
/// by moving the points they are made from, and leaves a vector unchanged
/// (`GeoVector.translate` does nothing).
fn translate(v: Value, dx: f64, dy: f64) -> Option<Value> {
    if let Some((x, y, z)) = v.point_coords() {
        return Some(Value::homogeneous_point(x + dx * z, y + dy * z, z));
    }
    Some(match v {
        Value::Line { a, b, c } => Value::Line {
            a,
            b,
            c: c - (a * dx + b * dy),
        },
        Value::Segment { x1, y1, x2, y2 } => Value::Segment {
            x1: x1 + dx,
            y1: y1 + dy,
            x2: x2 + dx,
            y2: y2 + dy,
        },
        Value::Ray { x, y, a, b, c } => Value::Ray {
            x: x + dx,
            y: y + dy,
            a,
            b,
            c: c - (a * dx + b * dy),
        },
        Value::Vector { .. } => v,
        // a translation moves neither a polygon's area nor a polyline's
        // length; GeoGebra recomputes them from the moved points
        Value::Polygon { .. } | Value::PolyLine { .. } => v,
        Value::Point { .. }
        | Value::HomogeneousPoint { .. }
        | Value::NormalizedPointAtInfinity { .. }
        | Value::UndefinedLine { .. }
        | Value::Circle { .. }
        | Value::Number(_)
        | Value::Bool(_)
        | Value::Function
        | Value::Text
        | Value::FunctionNVar
        | Value::List { .. }
        | Value::Conic { .. }
        | Value::Arc { .. }
        | Value::Sector { .. }
        | Value::Locus { .. }
        | Value::Curve { .. }
        | Value::Button
        | Value::InputBox
        | Value::Image
        | Value::PieChart
        | Value::PenStroke { .. }
        | Value::ImplicitCurve
        | Value::Undefined => return None,
    })
}

/// Where a vector is drawn from: the start point GeoGebra gives it, or the
/// origin when it has none. `None` when `id` is not a vector or its start
/// point is undefined.
pub fn start(c: &Construction, id: Id) -> Option<(f64, f64)> {
    start_with_vertex_work(c, id, &mut None).flatten()
}

pub(super) const START_WORK: usize = 4096;

/// Whether the command of the vector `id` gives it a start point.
pub fn has_own_start(c: &Construction, id: Id) -> bool {
    path_start_parent(c, id).is_some()
}

/// Reads the start point with a budget shared by the caller's hit query.
pub fn start_with_work(c: &Construction, id: Id, work: &mut usize) -> Option<(f64, f64)> {
    start_with_vertex_work(c, id, &mut Some(work)).flatten()
}

pub(super) fn path_start_parent(c: &Construction, id: Id) -> Option<Id> {
    start_reference(c, id, &mut Some(&mut { START_WORK })).flatten()
}

/// The outer None reports budget exhaustion, the inner None an undefined start.
pub fn start_with_vertex_work(
    c: &Construction,
    id: Id,
    work: &mut Option<&mut usize>,
) -> Option<Option<(f64, f64)>> {
    if c.kind(id) != Kind::Vector {
        return Some(None);
    }
    if let Some(start) = c.given_vector_start(id) {
        return Some(start);
    }
    Some(start_value(c, start_reference(c, id, work)?))
}

/// The start point of an anonymous vector.
pub(crate) fn start_of_def(c: &Construction, def: Def) -> Option<(f64, f64)> {
    start_value(
        c,
        match next_start(c, def) {
            Ok(start) => start,
            Err(source) => start_reference(c, source, &mut Some(&mut { START_WORK }))?,
        },
    )
}

fn start_value(c: &Construction, start: Option<Id>) -> Option<(f64, f64)> {
    let Some(id) = start else {
        return Some((0.0, 0.0));
    };
    match c.value(id) {
        Value::Point { x, y } => Some((x, y)),
        Value::Ray { x, y, .. } => Some((x, y)),
        Value::Segment { x1, y1, .. } => Some((x1, y1)),
        _ => None,
    }
}

/// Follows start references without reading the referenced point's value.
fn start_reference(
    c: &Construction,
    mut id: Id,
    work: &mut Option<&mut usize>,
) -> Option<Option<Id>> {
    loop {
        if let Some(left) = work {
            **left = left.checked_sub(1)?;
        }
        match next_start(c, c.def(id)) {
            Ok(start) => return Some(start),
            Err(source) => id = source,
        }
    }
}

/// The start reference of a vector, or the vector whose start it shares.
fn next_start(c: &Construction, def: Def) -> Result<Option<Id>, Id> {
    match def {
        Def::Analysis(super::analysis::AnalysisDef::Curvature {
            point,
            output: super::analysis::CurvatureKind::Vector,
            ..
        }) => Ok(Some(point)),
        Def::Vector(VectorDef::Between(p, _)) => Ok(Some(p)),
        Def::Vector(VectorDef::TranslateTo { start, .. }) => Ok(Some(start)),
        Def::Vector(
            VectorDef::Translate { src, .. }
            | VectorDef::Same(src)
            | VectorDef::ApplyMatrix { src, .. }
            | VectorDef::Convert { source: src, .. },
        ) => Err(src),
        Def::Vector(
            VectorDef::Direction(l)
            | VectorDef::Unit(l)
            | VectorDef::Ortho(l)
            | VectorDef::UnitOrtho(l),
        ) => match (c.kind(l), c.def(l)) {
            (Kind::Vector, _) => Err(l),
            (_, Def::Line(p, _)) => Ok(Some(p)),
            (Kind::Segment | Kind::Ray, _) => Ok(Some(l)),
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

impl Group for VectorDef {
    fn kind(&self) -> Kind {
        match *self {
            VectorDef::Free { .. }
            | VectorDef::Between(..)
            | VectorDef::Position(_)
            | VectorDef::Same(_)
            | VectorDef::TranslateTo { .. }
            | VectorDef::Direction(..)
            | VectorDef::Unit(..)
            | VectorDef::Ortho(..)
            | VectorDef::UnitOrtho(..)
            | VectorDef::Convert { .. } => Kind::Vector,
            VectorDef::RayPoints(..) | VectorDef::RayVector(..) => Kind::Ray,
            VectorDef::LineVector(..) | VectorDef::OrthoLineVector(..) => Kind::Line,
            VectorDef::ApplyMatrix {
                kind: Kind::Function,
                ..
            } => Kind::Curve,
            VectorDef::Translate { kind, .. } | VectorDef::ApplyMatrix { kind, .. } => kind,
            VectorDef::Length(_)
            | VectorDef::Dimension(_)
            | VectorDef::Determinant(_)
            | VectorDef::MatrixRank(_)
            | VectorDef::DotLists(..) => Kind::Number,
        }
    }

    fn parents(&self) -> Parents {
        match *self {
            VectorDef::Free { .. } => Parents::none(),
            VectorDef::Between(p, q)
            | VectorDef::RayPoints(p, q)
            | VectorDef::RayVector(p, q)
            | VectorDef::LineVector(p, q)
            | VectorDef::OrthoLineVector(p, q)
            | VectorDef::DotLists(p, q) => Parents::of(&[p, q]),
            VectorDef::Translate { src, by, .. } => Parents::of(&[src, by]),
            VectorDef::TranslateTo { vector, start } => Parents::of(&[vector, start]),
            VectorDef::ApplyMatrix { matrix, src, .. } => Parents::of(&[matrix, src]),
            VectorDef::Position(p)
            | VectorDef::Same(p)
            | VectorDef::Length(p)
            | VectorDef::Dimension(p)
            | VectorDef::Determinant(p)
            | VectorDef::MatrixRank(p)
            | VectorDef::Direction(p)
            | VectorDef::Unit(p)
            | VectorDef::Ortho(p)
            | VectorDef::UnitOrtho(p)
            | VectorDef::Convert { source: p, .. } => Parents::of(&[p]),
        }
    }

    fn check(&self, c: &Construction) -> Result<(), Error> {
        match *self {
            VectorDef::Free { x, y } => {
                if x.is_finite() && y.is_finite() {
                    Ok(())
                } else {
                    Err(Error::NotFinite)
                }
            }
            VectorDef::Between(p, q) | VectorDef::RayPoints(p, q) => {
                c.expect(p, POINT)?;
                c.expect(q, POINT)
            }
            VectorDef::Position(p) => c.expect(p, POINT),
            VectorDef::Same(v) => c.expect(v, VECTOR),
            VectorDef::Convert { source, .. } => c.expect(source, VECTOR),
            VectorDef::RayVector(p, v)
            | VectorDef::LineVector(p, v)
            | VectorDef::OrthoLineVector(p, v) => {
                c.expect(p, POINT)?;
                c.expect(v, VECTOR)
            }
            VectorDef::Translate { kind, src, by } => {
                c.expect(src, TRANSLATABLE)?;
                c.expect(src, only(kind))?;
                // `CmdTranslate` takes any `GeoVec3D` as the offset:
                // `Translate[obj, (1, 1)]` moves by a point's coordinates.
                c.expect(by, OFFSETS)
            }
            VectorDef::TranslateTo { vector, start } => {
                c.expect(vector, VECTOR)?;
                c.expect(start, POINT)
            }
            VectorDef::Direction(v)
            | VectorDef::Unit(v)
            | VectorDef::Ortho(v)
            | VectorDef::UnitOrtho(v) => c.expect(v, DIRECTED),
            VectorDef::Length(v) => c.expect(v, VECTOR),
            VectorDef::Dimension(v) => c.expect(v, COORDS),
            VectorDef::ApplyMatrix { matrix, src, kind } => {
                c.expect(matrix, LIST)?;
                if matches!(kind, Kind::Ray | Kind::PenStroke)
                    && super::attach::is_matrix(c, matrix)
                {
                    return c.expect(
                        src,
                        if kind == Kind::PenStroke {
                            &[Kind::PenStroke]
                        } else {
                            only(kind)
                        },
                    );
                }
                c.expect(src, MATRIX_TARGET)?;
                c.expect(src, only(kind))
            }
            VectorDef::Determinant(l) | VectorDef::MatrixRank(l) => c.expect(l, LIST),
            VectorDef::DotLists(a, b) => {
                c.expect(a, LIST)?;
                c.expect(b, LIST)
            }
        }
    }

    fn compute(&self, c: &Construction) -> Option<Value> {
        match *self {
            VectorDef::Free { x, y } => Some(Value::Vector { x, y }),
            VectorDef::Between(p, q) => {
                // `AlgoVector`: `P.vectorTo(Q)`.
                let (p, q) = (point(c, p)?, point(c, q)?);
                Some(Value::Vector {
                    x: q.0 - p.0,
                    y: q.1 - p.1,
                })
            }
            VectorDef::Position(p) | VectorDef::Same(p) => {
                let (x, y) = coords(c, p)?;
                Some(Value::Vector { x, y })
            }
            VectorDef::Convert { source, .. } => match c.value(source) {
                Value::Vector { x, y } => Some(Value::Vector { x, y }),
                _ => None,
            },
            VectorDef::RayPoints(p, q) => {
                // Keep the carrier even when there is no Cartesian start.
                let start = point(c, p).or_else(|| {
                    c.stored_value(p)
                        .point_coords()
                        .map(|_| (f64::INFINITY, f64::INFINITY))
                })?;
                ray_value(start, super::basic::raw_line_through(c, p, q)?)
            }
            VectorDef::RayVector(p, v) => {
                let p = point(c, p)?;
                ray_value(p, raw_along(p, vector(c, v)?))
            }
            VectorDef::LineVector(p, v) => line_value(raw_along(point(c, p)?, vector(c, v)?)),
            VectorDef::OrthoLineVector(p, v) => line_value(raw_ortho(c, p, v)?),
            VectorDef::Translate { src, by, kind } => {
                if kind == Kind::Image {
                    return c.transformed_image_value(Def::Vector(*self));
                }
                let offset = translation(c, by);
                let (dx, dy) = match offset {
                    Some(v) => v,
                    // `transformPoly` builds a polyline from the images of its
                    // points: an undefined vector leaves them undefined, and
                    // `GeoPolyLine` stays defined, its length 0
                    None if kind == Kind::PolyLine => return Some(Value::PolyLine { length: 0.0 }),
                    None => return None,
                };
                translate(c.stored_value(src), dx, dy)
            }
            // `AlgoTranslateVector` copies the coordinates and does not read
            // the start point.
            VectorDef::TranslateTo { vector: v, .. } => {
                let (x, y) = vector(c, v)?;
                Some(Value::Vector { x, y })
            }
            VectorDef::Direction(l) => {
                let (x, y) = direction_of(c, l)?;
                Some(Value::Vector { x, y })
            }
            VectorDef::Unit(v) => {
                let (x, y) = direction_of(c, v)?;
                unit(x, y)
            }
            VectorDef::Ortho(v) | VectorDef::UnitOrtho(v) => {
                let (x, y) = direction_of(c, v)?;
                if matches!(self, VectorDef::UnitOrtho(_)) {
                    unit(-y, x)
                } else {
                    Some(Value::Vector { x: -y, y: x })
                }
            }
            VectorDef::Length(v) => {
                let (x, y) = vector(c, v)?;
                Some(Value::Number(ggb_length(x, y)))
            }
            VectorDef::Dimension(v) => c.stored_value(v).is_defined().then_some(Value::Number(2.0)),
            VectorDef::ApplyMatrix { matrix, src, kind } => {
                if kind == Kind::Image {
                    return c.transformed_image_value(Def::Vector(*self));
                }
                // `MyList.getCellAsDouble`: an undefined entry of a curve or
                // a graph reads as NaN
                let transform = c.elements(matrix).and_then(|matrix| match kind {
                    Kind::Curve | Kind::Function => matrix::Matrix::read_numbers(matrix),
                    _ => matrix::Matrix::read(matrix),
                });
                match kind {
                    Kind::Ray if super::attach::is_matrix(c, matrix) => {
                        attached_ray(transform?, c.stored_value(src))
                    }
                    Kind::Polygon | Kind::PolyLine => {
                        let area = super::attach::is_matrix(c, matrix).then(|| c.value(src));
                        super::polygon::apply_matrix(c, src, kind, transform).map(|image| {
                            // `AlgoAttachCopyToView.getAreaScaleFactor` is 1.
                            match area {
                                Some(area @ Value::Polygon { .. }) => area,
                                _ => image,
                            }
                        })
                    }
                    Kind::Function => {
                        transform?;
                        super::curve::function_graph_range(c, src)
                    }
                    Kind::Curve => {
                        transform?;
                        Some(c.value(src))
                    }
                    _ => transform?.apply(c.stored_value(src)),
                }
            }
            VectorDef::Determinant(l) => {
                matrix::determinant(c.elements(l)?, matrix::budget()).map(Value::Number)
            }
            VectorDef::MatrixRank(l) => {
                matrix::rank(c.elements(l)?, matrix::budget()).map(Value::Number)
            }
            VectorDef::DotLists(a, b) => {
                dot_lists(c.elements(a)?, c.elements(b)?).map(Value::Number)
            }
        }
    }

    fn parse(c: &Construction, func: &str, args: &[&str]) -> Option<Result<Self, String>> {
        // Commands shared with other groups and the built-in commands: only
        // the forms whose last argument is a vector are handled here.
        let vector_arg = |label: &str| c.id(label).filter(|&id| c.kind(id) == Kind::Vector);
        match func {
            "Line" | "OrthogonalLine" | "PerpendicularLine" => {
                if args.len() != 2 {
                    return None;
                }
                let v = vector_arg(args[1])?;
                let p = c.id(args[0])?;
                return Some(Ok(if func == "Line" {
                    VectorDef::LineVector(p, v)
                } else {
                    VectorDef::OrthoLineVector(p, v)
                }));
            }
            "Length" => {
                if args.len() != 1 {
                    return None;
                }
                let id = vector_arg(args[0])?;
                return Some(Ok(VectorDef::Length(id)));
            }
            "Dot" => {
                let &[a, b] = args else { return None };
                let (a, b) = (c.id(a)?, c.id(b)?);
                return (c.kind(a) == Kind::List && c.kind(b) == Kind::List)
                    .then_some(Ok(VectorDef::DotLists(a, b)));
            }
            _ => {}
        }
        let arity = match func {
            "Vector" => 1..=2,
            "Ray" | "Translate" | "ApplyMatrix" => 2..=2,
            "Direction"
            | "Dimension"
            | "Determinant"
            | "MatrixRank"
            | "UnitVector"
            | "OrthogonalVector"
            | "PerpendicularVector"
            | "UnitOrthogonalVector"
            | "UnitPerpendicularVector" => 1..=1,
            _ => return None,
        };
        if !arity.contains(&args.len()) {
            return Some(Err(format!(
                "`{func}` does not take {} argument(s)",
                args.len()
            )));
        }
        let ids: Result<Vec<Id>, String> = args.iter().map(|a| object(c, a)).collect();
        let ids = match ids {
            Ok(ids) => ids,
            Err(e) => return Some(Err(e)),
        };
        Some(Ok(match (func, ids.as_slice()) {
            ("Vector", &[p]) if c.kind(p) == Kind::Vector => VectorDef::Same(p),
            ("Vector", &[p]) => VectorDef::Position(p),
            ("Vector", &[p, q]) => VectorDef::Between(p, q),
            ("Ray", &[p, q]) => {
                if c.kind(q) == Kind::Vector {
                    VectorDef::RayVector(p, q)
                } else {
                    VectorDef::RayPoints(p, q)
                }
            }
            ("Translate", &[src, by]) => {
                // a part of a conic is translated by `ArcDef`
                if matches!(c.kind(src), Kind::Arc | Kind::Sector) {
                    return None;
                }
                // `CmdTranslate`: a vector and a point give the vector drawn
                // from the point; otherwise the first object is moved by the
                // coordinates of the second.
                if c.kind(src) == Kind::Vector && c.kind(by) == Kind::Point {
                    VectorDef::TranslateTo {
                        vector: src,
                        start: by,
                    }
                } else {
                    VectorDef::Translate {
                        kind: c.kind(src),
                        src,
                        by,
                    }
                }
            }
            ("Direction", &[l]) => VectorDef::Direction(l),
            ("UnitVector", &[v]) => VectorDef::Unit(v),
            ("OrthogonalVector" | "PerpendicularVector", &[v]) => VectorDef::Ortho(v),
            ("UnitOrthogonalVector" | "UnitPerpendicularVector", &[v]) => VectorDef::UnitOrtho(v),
            ("Dimension", &[p]) => VectorDef::Dimension(p),
            ("Determinant", &[l]) => VectorDef::Determinant(l),
            ("MatrixRank", &[l]) => VectorDef::MatrixRank(l),
            ("ApplyMatrix", &[matrix, src]) => VectorDef::ApplyMatrix {
                matrix,
                src,
                kind: c.kind(src),
            },
            _ => unreachable!("argument count checked above"),
        }))
    }
}

pub(crate) fn attached_ray(transform: matrix::Matrix, src: Value) -> Option<Value> {
    let Value::Ray { x, y, a, b, c } = src else {
        return None;
    };
    let (x, y, z) = transform.curve_coordinates((x, y), 1.0);
    let Value::Line { a, b, c } = transform.apply(Value::Line { a, b, c })? else {
        return None;
    };
    ray_value((x / z, y / z), (a, b, c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{exec, load};

    const BASE: &str = "A = (1, 2)\nB = (4, 6)\nC = (0, 1)\nu = (3, -1)\nr = 2\n\
                        l = Line(A, B)\ns = Segment(A, B)\nk = Circle(A, r)\n";

    fn base() -> Construction {
        load(BASE).unwrap()
    }

    fn value(c: &Construction, label: &str) -> Value {
        c.value(c.id(label).unwrap())
    }

    fn def(c: &Construction, label: &str) -> Def {
        c.def(c.id(label).unwrap())
    }

    #[test]
    fn lines_along_an_infinite_vector_keep_their_raw_coefficients() {
        // `GeoVec3D.lineThroughPointVector` and `GeoVec3D.cross(P, -v.y, v.x, 0)`
        // with v = (1, inf): GeoLine.isDefined refuses NaN only.
        let c = load(
            "a = 0\nc = 1 / a\nA = (1, 2)\nu = (1, c)\ng = Line(A, u)\n\
                      k = PerpendicularLine(A, u)\nw = (c, c)\nh = Line(A, w)\n",
        )
        .unwrap();
        let inf = f64::INFINITY;
        assert_eq!(
            value(&c, "g"),
            Value::Line {
                a: -inf,
                b: 1.0,
                c: inf
            }
        );
        assert_eq!(
            value(&c, "k"),
            Value::Line {
                a: -1.0,
                b: -inf,
                c: inf
            }
        );
        // inf - inf is NaN, which leaves the line undefined
        assert_eq!(value(&c, "h"), Value::Undefined);
    }

    #[test]
    fn wrapping_a_labelled_vector_reuses_the_object() {
        let mut c = base();
        let size = c.len();
        assert!(exec(&mut c, "copy = Vector(u)").unwrap().is_none());
        assert_eq!(c.len(), size);
        assert!(c.id("copy").is_none());
    }

    #[test]
    fn an_inline_point_argument_creates_one_vector() {
        let mut c = base();
        let size = c.len();
        let id = exec(&mut c, "V = PerpendicularVector((r, 4))")
            .unwrap()
            .unwrap();
        assert_eq!(id.index(), size);
        assert_eq!(c.len(), size + 1);
        assert_eq!(value(&c, "V"), Value::Vector { x: -4.0, y: 2.0 });
        c.set_number(c.id("r").unwrap(), 3.0).unwrap();
        assert_eq!(value(&c, "V"), Value::Vector { x: -4.0, y: 3.0 });
        let id = exec(&mut c, "W = UnitVector((3, 4))").unwrap().unwrap();
        assert_eq!(c.kind(id), Kind::Vector);
        assert!(!c.def(id).is_free());
    }

    fn vec_of(c: &Construction, label: &str) -> (f64, f64) {
        match value(c, label) {
            Value::Vector { x, y } => (x, y),
            other => panic!("{label} is {other:?}"),
        }
    }

    fn close(p: (f64, f64), q: (f64, f64)) {
        assert!(
            (p.0 - q.0).abs() < 1e-12 && (p.1 - q.1).abs() < 1e-12,
            "{p:?} != {q:?}"
        );
    }

    fn err(c: &mut Construction, line: &str) -> String {
        exec(c, line).unwrap_err()
    }

    #[test]
    fn lower_case_coordinates_make_a_free_vector() {
        let mut c = base();
        assert_eq!(c.kind(c.id("u").unwrap()), Kind::Vector);
        assert_eq!(c.kind(c.id("A").unwrap()), Kind::Point);
        assert!(def(&c, "u").is_free());
        exec(&mut c, "_p = (1, 1)").unwrap();
        assert_eq!(c.kind(c.id("_p").unwrap()), Kind::Point);
        exec(&mut c, "w = Vector(A)").unwrap();
        let u = c.id("u").unwrap();
        c.move_point(u, 0.5, 0.25).unwrap();
        assert_eq!(value(&c, "u"), Value::Vector { x: 0.5, y: 0.25 });
        let w = c.id("w").unwrap();
        assert!(c.move_point(w, 1.0, 1.0).is_err());
    }

    #[test]
    fn every_syntax_parses() {
        let mut c = base();
        for line in [
            "v = Vector(A, B)",
            "w = Vector(A)",
            "g = Ray(A, B)",
            "h = Ray(A, u)",
            "m = Line(A, u)",
            "n = OrthogonalLine(A, u)",
            "n2 = PerpendicularLine(A, u)",
            "d = Direction(l)",
            "d2 = Direction(s)",
            "d3 = Direction(g)",
            "q = UnitVector(u)",
            "q2 = UnitVector(l)",
            "o = OrthogonalVector(u)",
            "o2 = PerpendicularVector(s)",
            "t = UnitOrthogonalVector(u)",
            "t2 = UnitPerpendicularVector(g)",
            "len = Length(u)",
            "P = Translate(A, u)",
            "tbp = Translate(A, B)",
            "tl = Translate(l, u)",
            "ts = Translate(s, u)",
            "tk = Translate(k, u)",
            "tg = Translate(g, u)",
            "tu = Translate(u, v)",
            "tv = Translate(u, A)",
        ] {
            exec(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        let kind = |l: &str| c.kind(c.id(l).unwrap());
        assert_eq!(kind("g"), Kind::Ray);
        assert_eq!(kind("m"), Kind::Line);
        assert_eq!(kind("len"), Kind::Number);
        assert_eq!(kind("P"), Kind::Point);
        assert_eq!(kind("tbp"), Kind::Point);
        assert_eq!(kind("ts"), Kind::Segment);
        assert_eq!(kind("tk"), Kind::Circle);
        assert_eq!(kind("tg"), Kind::Ray);
        assert_eq!(kind("tv"), Kind::Vector);
        assert!(matches!(
            def(&c, "tv"),
            Def::Vector(VectorDef::TranslateTo { .. })
        ));
        assert!(matches!(
            def(&c, "n2"),
            Def::Vector(VectorDef::OrthoLineVector(..))
        ));
    }

    #[test]
    fn shared_command_names_keep_their_old_handlers() {
        let mut c = base();
        exec(&mut c, "P = (5, 1)").unwrap();
        exec(&mut c, "a = Line(A, B)").unwrap();
        exec(&mut c, "b = Line(P, l)").unwrap();
        exec(&mut c, "p = PerpendicularLine(P, l)").unwrap();
        exec(&mut c, "p2 = OrthogonalLine(P, s)").unwrap();
        exec(&mut c, "len = Length(s)").unwrap();
        assert!(matches!(def(&c, "a"), Def::Line(..)));
        assert!(matches!(def(&c, "b"), Def::Parallel { .. }));
        assert!(matches!(def(&c, "p"), Def::Perpendicular { .. }));
        assert!(matches!(def(&c, "p2"), Def::Perpendicular { .. }));
        assert!(matches!(def(&c, "len"), Def::Measure(..)));
        // Errors of the built-in commands are unchanged.
        assert!(err(&mut c, "x1 = Line(A)").contains("`Line` does not take 1"));
        assert!(err(&mut c, "x2 = Line(A, Z)").contains("unknown object `Z`"));
        assert!(err(&mut c, "x3 = Line(A, u, B)").contains("does not take 3"));
    }

    #[test]
    fn wrong_counts_and_kinds_are_rejected() {
        let mut c = base();
        assert!(err(&mut c, "a = Vector(A, B, C)").contains("`Vector` does not take 3"));
        assert!(err(&mut c, "a = Ray(A)").contains("`Ray` does not take 1"));
        assert!(err(&mut c, "a = Translate(A)").contains("`Translate` does not take 1"));
        assert!(err(&mut c, "a = Direction(l, s)").contains("`Direction` does not take 2"));
        assert!(err(&mut c, "a = UnitVector(Z)").contains("unknown object `Z`"));
        assert!(err(&mut c, "a = Vector(l)").contains("expected a point"));
        assert!(err(&mut c, "a = Direction(r)").contains("`r` is a number"));
        assert!(err(&mut c, "a = UnitVector(k)").contains("`k` is a circle"));
        assert!(err(&mut c, "a = Translate(A, r)").contains("expected a vector or point"));
        assert!(err(&mut c, "a = Translate(r, u)").contains("`r` is a number"));
        assert!(err(&mut c, "a = Ray(A, l)").contains("expected a point"));
        assert!(err(&mut c, "a = Length(l)").contains("expected a segment"));
        // Nothing was added by the failed lines.
        assert_eq!(c.len(), load(BASE).unwrap().len());
    }

    #[test]
    fn vectors_follow_geogebra() {
        let c = load(&format!(
            "{BASE}v = Vector(A, B)\nw = Vector(A)\nd = Direction(l)\no = OrthogonalVector(l)\n\
             q = UnitVector(l)\nt = UnitOrthogonalVector(u)\nn = Length(v)\nov = OrthogonalVector(u)\n"
        ))
        .unwrap();
        close(vec_of(&c, "v"), (3.0, 4.0));
        close(vec_of(&c, "w"), (1.0, 2.0));
        close(vec_of(&c, "d"), (3.0, 4.0));
        close(vec_of(&c, "o"), (-4.0, 3.0));
        close(vec_of(&c, "q"), (0.6, 0.8));
        close(vec_of(&c, "ov"), (1.0, 3.0));
        let s10 = 10f64.sqrt();
        close(vec_of(&c, "t"), (1.0 / s10, 3.0 / s10));
        assert_eq!(value(&c, "n"), Value::Number(5.0));
    }

    #[test]
    fn degenerate_lines_give_zero_directions_but_no_unit_vectors() {
        let mut c = load(&format!(
            "{BASE}g = Ray(A, B)\nd = Direction(g)\nq = UnitVector(g)\no = OrthogonalVector(l)\n"
        ))
        .unwrap();
        let b = c.id("B").unwrap();
        c.move_point(b, 1.0, 2.0).unwrap();
        assert_eq!(value(&c, "g"), Value::Undefined);
        close(vec_of(&c, "d"), (0.0, 0.0));
        close(vec_of(&c, "o"), (0.0, 0.0));
        assert_eq!(value(&c, "q"), Value::Undefined);
    }

    #[test]
    fn rays_point_along_their_direction() {
        let c = load(&format!(
            "{BASE}g = Ray(A, B)\nh = Ray(A, u)\nm = Line(A, u)\n"
        ))
        .unwrap();
        let Value::Ray { x, y, a, b, .. } = value(&c, "g") else {
            panic!()
        };
        assert_eq!((x, y), (1.0, 2.0));
        close((b, -a), (3.0, 4.0));
        let Value::Ray { a, b, c: k, .. } = value(&c, "h") else {
            panic!()
        };
        close((b, -a), (3.0, -1.0));
        // The ray and the line through A with direction u share coefficients.
        assert_eq!(value(&c, "m"), Value::Line { a, b, c: k });
    }

    #[test]
    fn translation_moves_each_kind_and_keeps_vectors() {
        let c = load(&format!(
            "{BASE}g = Ray(A, B)\nP = Translate(A, u)\ntl = Translate(l, u)\nts = Translate(s, u)\n\
             tk = Translate(k, u)\ntg = Translate(g, u)\nv = Vector(A, B)\ntv = Translate(v, u)\n\
             tw = Translate(v, C)\n"
        ))
        .unwrap();
        assert_eq!(value(&c, "P"), Value::Point { x: 4.0, y: 1.0 });
        assert_eq!(
            value(&c, "ts"),
            Value::Segment {
                x1: 4.0,
                y1: 1.0,
                x2: 7.0,
                y2: 5.0
            }
        );
        assert_eq!(
            value(&c, "tk"),
            Value::Circle {
                cx: 4.0,
                cy: 1.0,
                r: 2.0
            }
        );
        let Value::Line { a, b, c: k } = value(&c, "tl") else {
            panic!()
        };
        assert!((a * 4.0 + b * 1.0 + k).abs() < 1e-12);
        let Value::Ray { x, y, .. } = value(&c, "tg") else {
            panic!()
        };
        assert_eq!((x, y), (4.0, 1.0));
        assert_eq!(value(&c, "tv"), value(&c, "v"));
        assert_eq!(value(&c, "tw"), value(&c, "v"));
        assert_eq!(start(&c, c.id("tw").unwrap()), Some((0.0, 1.0)));
        assert_eq!(start(&c, c.id("v").unwrap()), Some((1.0, 2.0)));
        assert_eq!(start(&c, c.id("u").unwrap()), Some((0.0, 0.0)));
        assert_eq!(start(&c, c.id("A").unwrap()), None);
    }

    #[test]
    fn the_direction_of_an_undefined_parallel_follows_its_segment() {
        let mut c = load(
            "A = (0, 0)\nB = (0.000000001, 0)\ns = Segment(A, B)\nP = (0, 1)\n\
             p = Line(P, s)\nd = Direction(p)\n",
        )
        .unwrap();
        assert_eq!(value(&c, "p"), Value::Undefined);
        assert_eq!(vec_of(&c, "d"), (1e-9, 0.0));
        let b = c.id("B").unwrap();
        c.move_point(b, 3e-9, 0.0).unwrap();
        assert_eq!(value(&c, "p"), Value::Undefined);
        assert_eq!(vec_of(&c, "d"), (3e-9, 0.0));
    }

    #[test]
    fn a_new_raw_scale_alone_updates_the_vectors() {
        let mut c = load(&format!(
            "{BASE}d = Direction(l)\no = OrthogonalVector(l)\nP = (5, 1)\np = Line(P, l)\n\
             dp = Direction(p)\ng = Ray(A, u)\ntg = Translate(g, u)\ndg = Direction(tg)\n"
        ))
        .unwrap();
        // B moves along l: the line stays the same, its raw scale doubles.
        let b = c.id("B").unwrap();
        let before = value(&c, "l").unit_line();
        c.move_point(b, 7.0, 10.0).unwrap();
        assert_eq!(value(&c, "l").unit_line(), before);
        close(vec_of(&c, "d"), (6.0, 8.0));
        close(vec_of(&c, "o"), (-8.0, 6.0));
        close(vec_of(&c, "dp"), (6.0, 8.0));
        let u = c.id("u").unwrap();
        c.move_point(u, 6.0, -2.0).unwrap();
        close(vec_of(&c, "dg"), (6.0, -2.0));
    }

    #[test]
    fn rays_and_vectors_are_drawn() {
        let c = load(&format!("{BASE}g = Ray(A, B)\nv = Vector(A, B)\n")).unwrap();
        let view = crate::svg::View::fit(&c);
        let svg = crate::svg::render(&c, view, 400, 300);
        // An arrow head for each of the vectors u and v.
        assert_eq!(svg.matches("<polygon").count(), 2);
        assert!(view.xmax >= 4.0 && view.ymax >= 6.0);
    }

    #[test]
    fn directions_of_translated_lines_keep_the_raw_scale() {
        let c = load(&format!(
            "{BASE}g = Ray(A, u)\ntg = Translate(g, u)\nd = Direction(tg)\nP = (5, 1)\n\
             p = Line(P, l)\ndp = Direction(p)\n"
        ))
        .unwrap();
        close(vec_of(&c, "d"), (3.0, -1.0));
        close(vec_of(&c, "dp"), (3.0, 4.0));
    }
}

#[cfg(test)]
#[test]
fn bounded_vector_start_charges_each_reference() {
    let mut c = crate::script::load("A = (1, 2)\nB = (5, 4)\nu = Vector(A, B)").unwrap();
    let u = c.id("u").unwrap();
    let v = c.add("v", Def::Vector(VectorDef::Same(u))).unwrap();
    let id = c.add("w", Def::Vector(VectorDef::Same(v))).unwrap();
    assert_eq!(start_with_work(&c, id, &mut 3), Some((1.0, 2.0)));
    assert_eq!(start_with_work(&c, id, &mut 2), None);
}
