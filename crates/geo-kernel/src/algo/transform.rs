// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdMirror.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdRotate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdDilate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdShear.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdStretch.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoMirror.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRotate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRotatePoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDilate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoShearOrStretch.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Transform.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoConic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoSegment.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec2D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec3D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoPointND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoQuadricND.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Images of points, lines, segments, rays, vectors, polygons and
//! polylines under reflection in a point or a line, rotation, dilation,
//! shear and stretch, and inversion of a point in a circle. Images of
//! circles and conics keep a conic record with the circle's axes and are
//! made by [`crate::algo::general_conic`]; the inversion of a line is a
//! conic and is made there too, and the parts of conics (arcs and sectors)
//! keep their record in [`crate::algo::arc`].
//!
//! GeoGebra transforms a line by transforming its raw coefficients. A
//! segment whose end points have labels is transformed through its end
//! points, so the image keeps the order of the end points; the same holds
//! for a ray and for the vertices of a polygon, whose image also gets the
//! images of its sides. The formulas below follow `GeoPoint`, `GeoLine`,
//! `GeoVector` and `GeoConic`, including the sign flips of the line
//! coefficients, so that an image line has the same orientation.
//!
//! Not covered here: `Shear` or `Stretch` of a polyline (GeoGebra rejects
//! it too). Functions and curves, and polygons, polylines and rays
//! inverted in a circle, are mapped by `crate::script::single_image`.

use super::arc::ArcDef;
use super::general_conic::GeneralConicDef;
use super::polygon::{area_of, has_fixed_vertices};
use super::vector::VectorDef;
use super::{line_value, Group, Parents, CIRCLE, LINE_LIKE, NUMBER, NUMBER_OR_ANGLE, POINT};
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use crate::script::object;
use crate::tol::STANDARD_PRECISION;

/// Kinds of object this group transforms. Circles are transformed by
/// [`crate::algo::general_conic::GeneralConicDef`], which keeps their axes.
const TRANSFORMABLE: &[Kind] = &[
    Kind::Point,
    Kind::Line,
    Kind::Segment,
    Kind::Ray,
    Kind::Vector,
    Kind::Polygon,
    Kind::PolyLine,
];
const DILATABLE_CURVE_OR_IMAGE: &[Kind] = &[Kind::Curve, Kind::Image];
/// An image is mirrored in a point or a line, rotated and dilated
/// (`GeoImage` is `Mirrorable`, `Transformable` and `Dilateable`, not
/// `ConicMirrorable`).
const IMAGE: &[Kind] = &[Kind::Image];

/// The kinds a mirror in a point or a line and a rotation take besides
/// `kind` itself.
fn transformable(kind: Kind) -> &'static [Kind] {
    if kind == Kind::Image {
        IMAGE
    } else {
        TRANSFORMABLE
    }
}
const VECTOR: &[Kind] = &[Kind::Vector];
pub(crate) fn shear_axis(shear: bool) -> &'static [Kind] {
    if shear {
        &[Kind::Line, Kind::Segment, Kind::Ray, Kind::Vector]
    } else {
        LINE_LIKE
    }
}

/// What `Shear` and `Stretch` accept: no polyline (`isMatrixTransformable`).
const SHEARABLE: &[Kind] = &[
    Kind::Point,
    Kind::Line,
    Kind::Segment,
    Kind::Ray,
    Kind::Vector,
    Kind::Polygon,
];

fn of_kind(kind: Kind) -> &'static [Kind] {
    match kind {
        Kind::Point => POINT,
        Kind::Line => &[Kind::Line],
        Kind::Segment => &[Kind::Segment],
        Kind::Circle => &[Kind::Circle],
        Kind::Number | Kind::Angle => NUMBER,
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

/// Images of objects under reflection, rotation and dilation. `kind` is the
/// kind of `src` and so of the image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransformDef {
    /// `Mirror(object, point)`.
    MirrorPoint { kind: Kind, src: Id, center: Id },
    /// `Mirror(object, line or segment)`.
    MirrorLine { kind: Kind, src: Id, mirror: Id },
    /// `Mirror(point, circle)`, or the inversion tool's undefined vector.
    Invert { kind: Kind, src: Id, circle: Id },
    /// `Rotate(object, angle)` and `Rotate(object, angle, point)`.
    Rotate {
        kind: Kind,
        src: Id,
        angle: Id,
        center: Option<Id>,
    },
    /// `Dilate(object, factor)` and `Dilate(object, factor, point)`.
    Dilate {
        kind: Kind,
        src: Id,
        factor: Id,
        center: Option<Id>,
    },
    /// `Shear(object, axis, ratio)` and `Stretch(object, line, ratio)`.
    /// A shear axis can also be a vector.
    ShearStretch {
        kind: Kind,
        src: Id,
        axis: Id,
        ratio: Id,
        shear: bool,
    },
    /// `Stretch(object, vector)`: stretched along the vector by its length.
    StretchVector { kind: Kind, src: Id, vector: Id },
}

/// The parameters of a transformation, without the transformed object and
/// its kind, which the definitions that hold a [`TransformDef`] inside
/// themselves carry separately (an [`crate::algo::arc::ArcDef`] image keeps
/// its own record).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransformOf {
    /// Reflection in a point.
    MirrorPoint(Id),
    /// Reflection in a line.
    MirrorLine(Id),
    /// Rotation by `angle` about `center`, or the origin. The centre is
    /// kept as an index so the whole enum stays small enough for `Def`
    /// (see the `expr_sizes` test).
    Rotate { angle: Id, center: Option<u32> },
    /// Dilation by `factor` from `center`, or the origin (as `Rotate`).
    Dilate { factor: Id, center: Option<u32> },
    /// Shear along `axis` by `ratio`.
    Shear { axis: Id, ratio: Id },
    /// Stretch along `axis` by `ratio`.
    Stretch { axis: Id, ratio: Id },
    /// Stretch along a vector by its length.
    StretchVector(Id),
    /// Inversion in a circle.
    Invert(Id),
}

/// The centre a [`TransformOf`] rotation or dilation runs about: kept as an
/// index, `None` meaning the origin.
pub(crate) fn center_of(center: Option<u32>) -> Option<Id> {
    center.map(|index| Id(index as usize))
}

/// A map of the plane that moves points, lines and circle centres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Map {
    /// Reflection in the point `(qx, qy)`.
    Point { qx: f64, qy: f64 },
    /// Reflection in the line `a*x + b*y + c = 0`.
    Line { a: f64, b: f64, c: f64 },
    /// Rotation by `phi` about `(qx, qy)`.
    Rotate { phi: f64, qx: f64, qy: f64 },
    /// Dilation by `r` from `(sx, sy)`.
    Dilate { r: f64, sx: f64, sy: f64 },
    /// The matrix `[[m0, m1], [m2, m3]]` applied after translating by
    /// `(qx, qy)` and followed by the translation back (shear and stretch).
    Matrix { qx: f64, qy: f64, m: [f64; 4] },
    /// `Translate` by `(x, y)`: a point moves, a direction does not.
    Translate { x: f64, y: f64 },
}

/// The linear part and the offset of a map, `p ↦ m p + t`.
pub(crate) type Affine = ([[f64; 2]; 2], (f64, f64));

/// The point `(x, y)` on the mirror line that GeoGebra translates by.
fn mirror_origin(a: f64, b: f64, c: f64) -> (f64, f64) {
    if a.abs() > b.abs() {
        (-c / a, 0.0)
    } else {
        (0.0, -c / b)
    }
}

/// `GeoVec2D.mirror(phi)`: the mirror transform with angle `phi`.
fn mirror_xy(x: f64, y: f64, phi: f64) -> (f64, f64) {
    let (sin, cos) = phi.sin_cos();
    (x * cos + y * sin, x * sin - y * cos)
}

/// GeoFunction.dilate does not define a function at a zero factor.
pub(crate) fn zero_dilation(factor: f64) -> bool {
    factor.abs() < STANDARD_PRECISION
}

/// `GeoFunction.dilate` substitutes this argument into the function.
pub(crate) fn dilation_preimage(x: f64, r: f64, sx: f64) -> f64 {
    (1.0 / r) * (x + (sx * r - sx))
}

/// Apply dilation to a list element or a point with raw coordinates.
pub(crate) fn dilate_element(src: Value, r: f64, sx: f64, sy: f64) -> Option<Value> {
    if let Some((x, y, z)) = src.point_coords() {
        let offset = 1.0 - r;
        return Some(Value::homogeneous_point(
            r * x + offset * sx * z,
            r * y + offset * sy * z,
            z,
        ));
    }
    let map = Map::Dilate { r, sx, sy };
    match src {
        Value::Vector { x, y } => {
            let (x, y) = map.vector(x, y);
            Some(Value::Vector { x, y })
        }
        Value::Ray { x, y, a, b, .. } => {
            let start = map.point(x, y);
            ray_value(start, (a * r, b * r, -(a * r * start.0 + b * r * start.1)))
        }
        _ => map.value(src),
    }
}

fn rotate_point(x: f64, y: f64, phi: f64, qx: f64, qy: f64) -> (f64, f64) {
    // `MyMath.cos` snaps a cosine of magnitude below 1e-16 to 0.
    let cos = phi.cos();
    let cos = if cos.abs() < 1e-16 { 0.0 } else { cos };
    let sin = phi.sin();
    (
        (x - qx) * cos + (qy - y) * sin + qx,
        (x - qx) * sin + (y - qy) * cos + qy,
    )
}

impl Map {
    /// Image of a point, or of the centre of a circle.
    pub(crate) fn point(&self, x: f64, y: f64) -> (f64, f64) {
        match *self {
            Map::Point { qx, qy } => (2.0 * qx - x, 2.0 * qy - y),
            Map::Line { a, b, c } => {
                let (qx, qy) = mirror_origin(a, b, c);
                let (x, y) = mirror_xy(x - qx, y - qy, 2.0 * (-a).atan2(b));
                (x + qx, y + qy)
            }
            Map::Rotate { phi, qx, qy } => rotate_point(x, y, phi, qx, qy),
            Map::Dilate { r, sx, sy } => {
                let temp = 1.0 - r;
                (r * x + temp * sx, r * y + temp * sy)
            }
            Map::Matrix { qx, qy, m } => {
                let (x, y) = (x + qx, y + qy);
                (m[0] * x + m[1] * y - qx, m[2] * x + m[3] * y - qy)
            }
            Map::Translate { x: dx, y: dy } => (x + dx, y + dy),
        }
    }

    /// The linear part and the offset of the map (every map of the plane
    /// is `p ↦ m p + t`).
    pub(crate) fn affine(&self) -> Affine {
        let (m, t) = match *self {
            Map::Point { qx, qy } => ([[-1.0, 0.0], [0.0, -1.0]], (2.0 * qx, 2.0 * qy)),
            Map::Line { a, b, c } => {
                // Y = S(phi) (X - Q) + Q with Q the point GeoGebra
                // translates by
                let (qx, qy) = mirror_origin(a, b, c);
                let (sin, cos) = (2.0 * (-a).atan2(b)).sin_cos();
                let m = [[cos, sin], [sin, -cos]];
                (
                    m,
                    (
                        qx - (m[0][0] * qx + m[0][1] * qy),
                        qy - (m[1][0] * qx + m[1][1] * qy),
                    ),
                )
            }
            Map::Rotate { phi, qx, qy } => {
                let cos = if phi.cos().abs() < 1e-16 {
                    0.0
                } else {
                    phi.cos()
                };
                let sin = phi.sin();
                let m = [[cos, -sin], [sin, cos]];
                (m, (qx - (cos * qx - sin * qy), qy - (sin * qx + cos * qy)))
            }
            Map::Matrix { qx, qy, m } => {
                let [[m00, m01], [m10, m11]] = [[m[0], m[1]], [m[2], m[3]]];
                (
                    [[m00, m01], [m10, m11]],
                    (m00 * qx + m01 * qy - qx, m10 * qx + m11 * qy - qy),
                )
            }
            Map::Translate { x, y } => ([[1.0, 0.0], [0.0, 1.0]], (x, y)),
            Map::Dilate { r, sx, sy } => ([[r, 0.0], [0.0, r]], ((1.0 - r) * sx, (1.0 - r) * sy)),
        };
        (m, t)
    }

    /// Image of the point `(x : y : z)`, whose scale stays: the map of
    /// `x` and `y` with its fixed points and offsets times `z`
    /// (`GeoPoint.translate`, `rotate`, `mirror`, `dilate`).
    pub(crate) fn homogeneous(&self, (x, y, z): (f64, f64, f64)) -> (f64, f64, f64) {
        let scaled = match *self {
            Map::Point { qx, qy } => Map::Point {
                qx: z * qx,
                qy: z * qy,
            },
            Map::Line { a, b, c } => Map::Line { a, b, c: z * c },
            Map::Rotate { phi, qx, qy } => Map::Rotate {
                phi,
                qx: z * qx,
                qy: z * qy,
            },
            Map::Dilate { r, sx, sy } => Map::Dilate {
                r,
                sx: z * sx,
                sy: z * sy,
            },
            Map::Matrix { qx, qy, m } => Map::Matrix {
                qx: z * qx,
                qy: z * qy,
                m,
            },
            Map::Translate { x, y } => Map::Translate { x: x * z, y: y * z },
        };
        let (x, y) = scaled.point(x, y);
        (x, y, z)
    }

    /// Image of a direction `(x, y)` (`GeoVector.mirror`, `GeoVector.rotate`
    // and friends): a translation does not turn it and the others are
    // applied without their centre.
    pub(crate) fn vector(&self, x: f64, y: f64) -> (f64, f64) {
        match *self {
            Map::Point { .. } => (-x, -y),
            Map::Line { a, b, .. } => mirror_xy(x, y, 2.0 * (-a).atan2(b)),
            // `GeoVec3D.rotateXY`: a plain rotation, without `MyMath.cos`
            Map::Rotate { phi, .. } => {
                let (sin, cos) = phi.sin_cos();
                (x * cos - y * sin, x * sin + y * cos)
            }
            Map::Dilate { r, .. } => (r * x, r * y),
            Map::Matrix { m, .. } => (m[0] * x + m[1] * y, m[2] * x + m[3] * y),
            // `GeoVector.translate` does nothing
            Map::Translate { .. } => (x, y),
        }
    }

    /// Image of the raw line `a*x + b*y + c = 0`, as GeoGebra computes it.
    pub(crate) fn line(&self, a: f64, b: f64, c: f64) -> (f64, f64, f64) {
        match *self {
            Map::Point { qx, qy } => (-a, -b, c + 2.0 * (a * qx + b * qy)),
            Map::Line {
                a: ga,
                b: gb,
                c: gc,
            } => {
                let (qx, qy) = mirror_origin(ga, gb, gc);
                let phi = 2.0 * (-ga).atan2(gb);
                let (sin, cos) = phi.sin_cos();
                let x0 = a * cos + b * sin;
                let y0 = a * sin - b * cos;
                let aqx = a * qx;
                let bqy = b * qy;
                let z = c + aqx + bqy + (bqy - aqx) * cos - (a * qy + b * qx) * sin;
                // The orientation of the line changes.
                (-x0, -y0, -z)
            }
            Map::Rotate { phi, qx, qy } => {
                let (sin, cos) = phi.sin_cos();
                let x0 = a * cos - b * sin;
                let y0 = a * sin + b * cos;
                let z = c + (a * qx + b * qy) * (1.0 - cos) + (b * qx - a * qy) * sin;
                (x0, y0, z)
            }
            Map::Dilate { r, sx, sy } => {
                let z = (r - 1.0) * (a * sx + b * sy) + r * c;
                (a * r, b * r, z * r)
            }
            Map::Matrix { qx, qy, m } => {
                // `GeoLine.matrixTransform` on the translated line.
                let z = c - (a * qx + b * qy);
                let (p, q, r, s) = (m[0], m[1], m[2], m[3]);
                let (x1, y1, z1) = if b.abs() < STANDARD_PRECISION {
                    (s * a, -q * a, -q * r * z + s * p * z)
                } else {
                    let x1 = r * b - s * a;
                    let y1 = q * a - p * b;
                    (x1 * b, y1 * b, q * z * x1 + s * z * y1)
                };
                (x1, y1, z1 + (x1 * qx + y1 * qy))
            }
            // `GeoLine.translate`: the direction stays
            Map::Translate { x, y } => (a, b, c - (a * x + b * y)),
        }
    }

    /// Image of the raw line `a*x + b*y + c = 0`, as GeoGebra computes it;
    /// `None` where `GeoLine.isDefined` is false.
    pub(crate) fn raw_line(&self, a: f64, b: f64, c: f64) -> Option<Value> {
        let (a, b, c) = self.line(a, b, c);
        line_value(a, b, c)
    }

    fn value(&self, src: Value) -> Option<Value> {
        match src {
            Value::Point { x, y } => {
                let (x, y) = self.point(x, y);
                Some(Value::Point { x, y })
            }
            Value::Segment { x1, y1, x2, y2 } => {
                let (x1, y1) = self.point(x1, y1);
                let (x2, y2) = self.point(x2, y2);
                Some(Value::Segment { x1, y1, x2, y2 })
            }
            Value::Line { a, b, c } => {
                let (a, b, c) = self.line(a, b, c);
                // undefined like `GeoLine.isDefined`
                line_value(a, b, c)
            }
            Value::Circle { .. }
            | Value::Number(_)
            | Value::Vector { .. }
            | Value::Ray { .. }
            | Value::Bool(_)
            | Value::Function
            | Value::Text
            | Value::FunctionNVar
            | Value::Polygon { .. }
            | Value::PolyLine { .. }
            | Value::List { .. }
            | Value::Conic { .. }
            | Value::Arc { .. }
            | Value::Sector { .. }
            | Value::Locus { .. }
            | Value::HomogeneousPoint { .. }
            | Value::NormalizedPointAtInfinity { .. }
            | Value::UndefinedLine { .. }
            | Value::Curve { .. }
            | Value::Button
            | Value::InputBox
            | Value::Image
            | Value::PieChart
            | Value::PenStroke { .. }
            | Value::ImplicitCurve
            | Value::Undefined => None,
        }
    }
}

/// `MyMath.length`: no overflow, no underflow.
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

/// The transformed object of a definition (every variant holds it).
pub(crate) fn source_of(d: &TransformDef) -> Id {
    match *d {
        TransformDef::MirrorPoint { src, .. }
        | TransformDef::MirrorLine { src, .. }
        | TransformDef::Invert { src, .. }
        | TransformDef::Rotate { src, .. }
        | TransformDef::Dilate { src, .. }
        | TransformDef::ShearStretch { src, .. }
        | TransformDef::StretchVector { src, .. } => src,
    }
}

/// A ray value from a start point and raw coefficients, undefined like
/// `GeoRay.isDefined`.
fn ray_value(start: (f64, f64), (x, y, z): (f64, f64, f64)) -> Option<Value> {
    let (a, b, c) = super::vector::stored_line(x, y, z)?;
    Some(Value::Ray {
        x: start.0,
        y: start.1,
        a,
        b,
        c,
    })
}

/// The image of a ray: the image of its start point and the image of its
/// direction, as `GeoRay.createTransformedObject` rebuilds it from the image
/// of the point and of the direction vector it was made from. Reading both
/// off the source's value covers an image of an image the same way: the
/// rebuilt ray is what the next transformation sees.
fn ray_image(c: &Construction, def: &TransformDef, map: &Map) -> Option<Value> {
    let Value::Ray { x, y, a, b, c: z } = c.stored_value(source_of(def)) else {
        return None;
    };
    if !x.is_finite() || !y.is_finite() {
        // The stored start marks a projective point. Its affine image still
        // has no Cartesian start, and the image of the carrier is defined.
        return ray_value((x, y), map.line(a, b, z));
    }
    let start = map.point(x, y);
    // the direction `(b, -a)` of the raw line, turned by the map's linear
    // part (`GeoVector.rotate`, `mirror`, `matrixTransform`)
    let d = map.vector(b, -a);
    ray_value(start, (-d.1, d.0, start.0 * d.1 - start.1 * d.0))
}

impl TransformDef {
    fn center(c: &Construction, center: Option<Id>) -> Option<(f64, f64)> {
        match center {
            None => Some((0.0, 0.0)),
            Some(id) => c.point(id),
        }
    }

    /// The kind and source of the transformed object and the parameters of
    /// the transformation.
    pub(crate) fn parts(self) -> (Kind, Id, TransformOf) {
        match self {
            TransformDef::MirrorPoint { kind, src, center } => {
                (kind, src, TransformOf::MirrorPoint(center))
            }
            TransformDef::MirrorLine { kind, src, mirror } => {
                (kind, src, TransformOf::MirrorLine(mirror))
            }
            TransformDef::Invert { kind, src, circle } => (kind, src, TransformOf::Invert(circle)),
            TransformDef::Rotate {
                kind,
                src,
                angle,
                center,
            } => (
                kind,
                src,
                TransformOf::Rotate {
                    angle,
                    center: center.map(|id| id.index() as u32),
                },
            ),
            TransformDef::Dilate {
                kind,
                src,
                factor,
                center,
            } => (
                kind,
                src,
                TransformOf::Dilate {
                    factor,
                    center: center.map(|id| id.index() as u32),
                },
            ),
            TransformDef::ShearStretch {
                kind,
                src,
                axis,
                ratio,
                shear,
            } => (
                kind,
                src,
                if shear {
                    TransformOf::Shear { axis, ratio }
                } else {
                    TransformOf::Stretch { axis, ratio }
                },
            ),
            TransformDef::StretchVector { kind, src, vector } => {
                (kind, src, TransformOf::StretchVector(vector))
            }
        }
    }

    /// The same transformation of another object: the sides of a transformed
    /// polygon are transformations of its sides.
    pub(crate) fn of(self, kind: Kind, src: Id) -> TransformDef {
        match self {
            TransformDef::MirrorPoint { center, .. } => {
                TransformDef::MirrorPoint { kind, src, center }
            }
            TransformDef::MirrorLine { mirror, .. } => {
                TransformDef::MirrorLine { kind, src, mirror }
            }
            TransformDef::Invert { circle, .. } => TransformDef::Invert { kind, src, circle },
            TransformDef::Rotate { angle, center, .. } => TransformDef::Rotate {
                kind,
                src,
                angle,
                center,
            },
            TransformDef::Dilate { factor, center, .. } => TransformDef::Dilate {
                kind,
                src,
                factor,
                center,
            },
            TransformDef::ShearStretch {
                axis, ratio, shear, ..
            } => TransformDef::ShearStretch {
                kind,
                src,
                axis,
                ratio,
                shear,
            },
            TransformDef::StretchVector { vector, .. } => {
                TransformDef::StretchVector { kind, src, vector }
            }
        }
    }

    /// The map of the plane this definition is: the image of every point it
    /// moves. `None` when an input is undefined (the image then is too) or
    /// for the inversion, which parts compute themselves.
    pub(crate) fn map(&self, c: &Construction) -> Option<Map> {
        self.parts().2.map(c)
    }

    pub(super) fn map_with_vertex_work(
        &self,
        c: &Construction,
        work: &mut Option<&mut usize>,
    ) -> Option<Option<Map>> {
        self.parts().2.map_with_vertex_work(c, work)
    }
}

impl TransformOf {
    /// The map of the plane this transformation is (see
    /// [`TransformDef::map`]).
    pub(crate) fn map(&self, c: &Construction) -> Option<Map> {
        self.map_with_vertex_work(c, &mut None).flatten()
    }

    fn map_with_vertex_work(
        &self,
        c: &Construction,
        work: &mut Option<&mut usize>,
    ) -> Option<Option<Map>> {
        let axis = match *self {
            TransformOf::Shear { axis, .. } if c.kind(axis) == Kind::Vector => Some(axis),
            TransformOf::StretchVector(axis) => Some(axis),
            _ => None,
        };
        if let Some(axis) = axis {
            return vector_matrix(c, axis, matches!(self, Self::Shear { .. }), work);
        }

        Some(self.map_without_vector_axis(c))
    }

    fn map_without_vector_axis(&self, c: &Construction) -> Option<Map> {
        match *self {
            TransformOf::MirrorPoint(center) => {
                let (qx, qy) = c.point(center)?;
                Some(Map::Point { qx, qy })
            }
            TransformOf::MirrorLine(mirror) => {
                let (a, b, c) = c.raw_carrier(mirror)?;
                Some(Map::Line { a, b, c })
            }
            TransformOf::Rotate { angle, center } => {
                let (qx, qy) = TransformDef::center(c, center_of(center))?;
                let phi = c.number(angle)?;
                Some(Map::Rotate { phi, qx, qy })
            }
            TransformOf::Dilate { factor, center } => {
                let (sx, sy) = TransformDef::center(c, center_of(center))?;
                let r = c.number(factor)?;
                Some(Map::Dilate { r, sx, sy })
            }
            TransformOf::Shear { axis, ratio } | TransformOf::Stretch { axis, ratio } => {
                shear_stretch_line(
                    c.raw_carrier(axis)?,
                    c.number(ratio)?,
                    matches!(self, Self::Shear { .. }),
                )
            }
            TransformOf::StretchVector(_) | TransformOf::Invert(_) => None,
        }
    }
}

/// A vector shear depends on the axis start even if the vector's coordinates
/// stay equal, such as when the point in Translate(v, P) moves.
pub(super) fn shear_start_parent(c: &Construction, def: &Def) -> Option<Id> {
    let mut axis = match *def {
        Def::Transform(TransformDef::ShearStretch {
            axis, shear: true, ..
        })
        | Def::GeneralConic(GeneralConicDef::ShearStretch {
            axis, shear: true, ..
        })
        | Def::Arc(ArcDef::Transform {
            def: TransformOf::Shear { axis, .. },
            ..
        }) => axis,
        _ => return None,
    };
    while c.kind(axis) == Kind::Vector {
        match c.def(axis) {
            Def::Vector(VectorDef::Between(start, _) | VectorDef::TranslateTo { start, .. }) => {
                return Some(start)
            }
            Def::Vector(VectorDef::Translate { src, .. }) => axis = src,
            Def::Vector(
                VectorDef::Direction(line)
                | VectorDef::Unit(line)
                | VectorDef::Ortho(line)
                | VectorDef::UnitOrtho(line),
            ) => match c.def(line) {
                Def::Line(start, _) => return Some(start),
                _ if matches!(c.kind(line), Kind::Ray | Kind::Segment) => return Some(line),
                _ => axis = line,
            },
            _ => return None,
        }
    }
    None
}

/// The vector branch of `AlgoShearOrStretch.compute`: the axis goes
/// through the vector's start point, and its length is the factor.
fn vector_matrix(
    c: &Construction,
    axis: Id,
    shear: bool,
    work: &mut Option<&mut usize>,
) -> Option<Option<Map>> {
    let Value::Vector { x, y } = c.value(axis) else {
        return Some(None);
    };
    let start = super::vector::start_with_vertex_work(c, axis, work)?;
    Some(start.and_then(|s| shear_stretch_vector((x, y), s, shear)))
}

/// `AlgoShearOrStretch.compute` for a line, a segment or a ray as the
/// axis: the point where the axis meets an axis of coordinates, the
/// cosine and sine of its direction and the ratio.
pub(crate) fn shear_stretch_line(
    (la, lb, lc): (f64, f64, f64),
    ratio: f64,
    shear: bool,
) -> Option<Map> {
    let (qx, qy) = if la.abs() > lb.abs() {
        (lc / la, 0.0)
    } else {
        (0.0, lc / lb)
    };
    let len = my_length(la, lb);
    matrix(qx, qy, lb / len, -la / len, ratio, shear)
}

/// The vector branch with its values: the axis through the start point
/// `(sx, sy)` of the vector `(x, y)`, by the vector's length.
pub(crate) fn shear_stretch_vector(
    (x, y): (f64, f64),
    (sx, sy): (f64, f64),
    shear: bool,
) -> Option<Map> {
    let len = my_length(x, y);
    matrix(-sx, -sy, -y / len, x / len, len, shear)
}

/// `AlgoShearOrStretch.compute` after moving the axis to the origin.
fn matrix(qx: f64, qy: f64, cos: f64, s: f64, n: f64, shear: bool) -> Option<Map> {
    if !cos.is_finite() || !s.is_finite() {
        return None;
    }
    let m = if shear {
        [
            1.0 - cos * s * n,
            cos * cos * n,
            -s * s * n,
            1.0 + s * cos * n,
        ]
    } else {
        [
            cos * cos + s * s * n,
            cos * s * (1.0 - n),
            cos * s * (1.0 - n),
            s * s + cos * cos * n,
        ]
    };
    Some(Map::Matrix { qx, qy, m })
}

/// Inversion of the point `p` in the circle `(cx, cy, r)`
/// (`GeoPointND.mirror(GeoConicND)`): the point itself for a circle of
/// radius 0, `None` for the centre, whose image is at infinity.
pub(crate) fn invert_point(p: (f64, f64), (cx, cy, r): (f64, f64, f64)) -> Option<(f64, f64)> {
    // A circle of radius 0 is a single point and leaves the point alone.
    if r < STANDARD_PRECISION {
        return Some(p);
    }
    let (dx, dy) = (p.0 - cx, p.1 - cy);
    let scale = r * r / (dx * dx + dy * dy);
    let out = (cx + scale * dx, cy + scale * dy);
    (out.0.is_finite() && out.1.is_finite()).then_some(out)
}

impl Group for TransformDef {
    fn kind(&self) -> Kind {
        match *self {
            TransformDef::MirrorPoint { kind, .. }
            | TransformDef::MirrorLine { kind, .. }
            | TransformDef::Invert { kind, .. }
            | TransformDef::Rotate { kind, .. }
            | TransformDef::Dilate { kind, .. }
            | TransformDef::ShearStretch { kind, .. }
            | TransformDef::StretchVector { kind, .. } => kind,
        }
    }

    fn parents(&self) -> Parents {
        match *self {
            TransformDef::MirrorPoint { src, center, .. } => Parents::of(&[src, center]),
            TransformDef::MirrorLine { src, mirror, .. } => Parents::of(&[src, mirror]),
            TransformDef::Invert { src, circle, .. } => Parents::of(&[src, circle]),
            TransformDef::ShearStretch {
                src, axis, ratio, ..
            } => Parents::of(&[src, axis, ratio]),
            TransformDef::StretchVector { src, vector, .. } => Parents::of(&[src, vector]),
            TransformDef::Rotate {
                src,
                angle: second,
                center,
                ..
            }
            | TransformDef::Dilate {
                src,
                factor: second,
                center,
                ..
            } => match center {
                Some(q) => Parents::of(&[src, second, q]),
                None => Parents::of(&[src, second]),
            },
        }
    }

    fn check(&self, c: &Construction) -> Result<(), Error> {
        match *self {
            TransformDef::MirrorPoint { kind, src, center } => {
                c.expect(src, of_kind(kind))?;
                c.expect(src, transformable(kind))?;
                c.expect(center, POINT)
            }
            TransformDef::MirrorLine { kind, src, mirror } => {
                c.expect(src, of_kind(kind))?;
                c.expect(src, transformable(kind))?;
                c.expect(mirror, LINE_LIKE)
            }
            TransformDef::Invert { kind, src, circle } => {
                c.expect(src, &[Kind::Point, Kind::Vector])?;
                c.expect(src, of_kind(kind))?;
                c.expect(circle, CIRCLE)
            }
            TransformDef::ShearStretch {
                kind,
                src,
                axis,
                ratio,
                shear,
            } => {
                c.expect(src, of_kind(kind))?;
                c.expect(src, SHEARABLE)?;
                c.expect(axis, shear_axis(shear))?;
                c.expect(ratio, NUMBER_OR_ANGLE)
            }
            TransformDef::StretchVector { kind, src, vector } => {
                c.expect(src, of_kind(kind))?;
                c.expect(src, SHEARABLE)?;
                c.expect(vector, VECTOR)
            }
            TransformDef::Rotate {
                kind,
                src,
                angle: second,
                center,
            }
            | TransformDef::Dilate {
                kind,
                src,
                factor: second,
                center,
            } => {
                c.expect(src, of_kind(kind))?;
                c.expect(
                    src,
                    if matches!(
                        self,
                        Self::Dilate {
                            kind: Kind::Curve | Kind::Image,
                            ..
                        }
                    ) {
                        DILATABLE_CURVE_OR_IMAGE
                    } else {
                        transformable(kind)
                    },
                )?;
                c.expect(second, NUMBER_OR_ANGLE)?;
                match center {
                    Some(q) => c.expect(q, POINT),
                    None => Ok(()),
                }
            }
        }
    }

    fn compute(&self, c: &Construction) -> Option<Value> {
        if self.kind() == Kind::Image {
            return c.transformed_image_value(Def::Transform(*self));
        }
        if let TransformDef::Invert { src, circle, .. } = *self {
            // `AlgoMirror.compute` makes a vector undefined, as it is not ConicMirrorable.
            let p = c.point(src)?;
            let (x, y) = invert_point(p, c.circle(circle)?)?;
            return Some(Value::Point { x, y });
        }
        if let Self::Dilate {
            kind: Kind::Curve,
            src,
            ..
        } = *self
        {
            // A dilation maps the coordinates and retains the parameter range.
            return Some(c.value(src));
        }
        let map = self.map(c);
        if let (Kind::Point, Some(Map::Dilate { r, sx, sy })) = (self.kind(), map) {
            return dilate_element(c.stored_value(source_of(self)), r, sx, sy);
        }
        if let (Kind::Point, Some(Map::Rotate { phi, qx, qy })) = (self.kind(), map) {
            let (x, y, z) = c.stored_value(source_of(self)).point_coords()?;
            let (x, y) = rotate_point(x, y, phi, z * qx, z * qy);
            return Some(Value::homogeneous_point(x, y, z));
        }
        match self.kind() {
            Kind::Ray => ray_image(c, self, &map?),
            Kind::Vector => match (c.value(source_of(self)), map) {
                (Value::Vector { x, y }, Some(map)) => {
                    let (x, y) = map.vector(x, y);
                    Some(Value::Vector { x, y })
                }
                _ => None,
            },
            Kind::Polygon => {
                let src = source_of(self);
                let map = map?;
                if has_fixed_vertices(c, src) {
                    let vertices = c.vertices(src).map(|p| p.map(|(x, y)| map.point(x, y)));
                    return Some(Value::Polygon {
                        area: area_of(vertices)?,
                    });
                }
                let Value::Polygon { area } = c.value(src) else {
                    return None;
                };
                // `GeoPolygon` flips the stored area in either mirror and
                // scales it on dilation or stretch. Fixed-vertex images
                // instead go through the polygon command.
                let scale = match (self, map) {
                    (_, Map::Point { .. } | Map::Line { .. }) => -1.0,
                    (_, Map::Dilate { r, .. }) => r * r,
                    (
                        Self::ShearStretch {
                            ratio,
                            shear: false,
                            ..
                        },
                        _,
                    ) => c.number(*ratio)?,
                    (Self::StretchVector { vector, .. }, _) => {
                        let Value::Vector { x, y } = c.value(*vector) else {
                            return None;
                        };
                        my_length(x, y)
                    }
                    _ => 1.0,
                };
                Some(Value::Polygon { area: area * scale })
            }
            Kind::PolyLine => {
                // the image runs through the points like the source
                // (`transformPoly`): an undefined input leaves a hole rather
                // than undefining the polyline (GeoPolyLine.isDefined), and
                // so does an image that is not finite (an infinite ratio)
                let mut length = 0.0;
                let mut prev: Option<(f64, f64)> = None;
                for v in c.vertices(source_of(self)) {
                    let p = v
                        .and_then(|(x, y)| map.as_ref().map(|m| m.point(x, y)))
                        .filter(|(x, y)| x.is_finite() && y.is_finite());
                    if let (Some(a), Some(b)) = (prev, p) {
                        let (dx, dy) = (a.0 - b.0, a.1 - b.1);
                        length += (dx * dx + dy * dy).sqrt();
                    }
                    prev = p;
                }
                Some(Value::PolyLine { length })
            }
            _ => map?.value(c.value(source_of(self))),
        }
    }

    fn parse(c: &Construction, func: &str, args: &[&str]) -> Option<Result<Self, String>> {
        match func {
            "$invertVector" => {
                return Some(match args {
                    [src, circle] => object(c, src).and_then(|src| {
                        Ok(Self::Invert {
                            kind: Kind::Vector,
                            src,
                            circle: object(c, circle)?,
                        })
                    }),
                    _ => Err("expected a vector and a circle".into()),
                });
            }
            "Mirror" | "Reflect" | "Rotate" | "Dilate" | "Shear" | "Stretch" => {}
            _ => return None,
        }
        Some(parse_transform(c, func, args))
    }
}

/// Parses a transformation of one of `kinds`; the parts of conics call
/// this with their own kinds and read the definition themselves.
pub(crate) fn parse_transform_for(
    c: &Construction,
    func: &str,
    args: &[&str],
    kinds: &[Kind],
) -> Result<TransformDef, String> {
    let arity_ok = match func {
        "Mirror" | "Reflect" => args.len() == 2,
        "Shear" => args.len() == 3,
        "Stretch" => args.len() == 2 || args.len() == 3,
        _ => args.len() == 2 || args.len() == 3,
    };
    if !arity_ok {
        return Err(format!("`{func}` does not take {} argument(s)", args.len()));
    }
    let src = object(c, args[0])?;
    let kind = c.kind(src);
    if !kinds.contains(&kind) {
        return Err(format!(
            "`{}` is a {kind}, which `{func}` does not transform",
            args[0]
        ));
    }
    if matches!(func, "Shear" | "Stretch") && kind == Kind::PolyLine {
        return Err(format!(
            "`{func}` of a polyline is not supported (GeoGebra rejects it too)"
        ));
    }
    let second = object(c, args[1])?;
    let second_kind = c.kind(second);

    if func == "Stretch" && args.len() == 2 {
        // `Stretch(object, vector)`: stretched along the vector by its length
        if second_kind != Kind::Vector {
            return Err(format!(
                "`{}` is a {second_kind}, expected a vector",
                args[1]
            ));
        }
        return Ok(TransformDef::StretchVector {
            kind,
            src,
            vector: second,
        });
    }

    if matches!(func, "Shear" | "Stretch") {
        let shear = func == "Shear";
        if !shear_axis(shear).contains(&second_kind) {
            let expected = if shear {
                "a line or a vector"
            } else {
                "a line"
            };
            return Err(format!(
                "`{}` is a {second_kind}, expected {expected}",
                args[1]
            ));
        }
        let ratio = object(c, args[2])?;
        if !c.kind(ratio).is_number() {
            return Err(format!(
                "`{}` is a {}, expected a number",
                args[2],
                c.kind(ratio)
            ));
        }
        return Ok(TransformDef::ShearStretch {
            kind,
            src,
            axis: second,
            ratio,
            shear,
        });
    }

    if matches!(func, "Mirror" | "Reflect") {
        return match second_kind {
            Kind::Point => Ok(TransformDef::MirrorPoint {
                kind,
                src,
                center: second,
            }),
            Kind::Line | Kind::Segment | Kind::Ray => Ok(TransformDef::MirrorLine {
                kind,
                src,
                mirror: second,
            }),
            Kind::Circle if kind == Kind::Point => Ok(TransformDef::Invert {
                kind,
                src,
                circle: second,
            }),
            Kind::Circle if matches!(kind, Kind::Vector | Kind::Image) => Err(format!(
                "a {kind} cannot be inverted in a circle (GeoGebra rejects it too)"
            )),
            Kind::Circle => Err(format!(
                "inversion of a {kind} in a circle is not supported (only a point, a line, a \
                 segment, a circle, a conic, an arc and a sector can be inverted)"
            )),
            _ => Err(format!(
                "`{}` is a {second_kind}, expected a mirror",
                args[1]
            )),
        };
    }

    if !second_kind.is_number() {
        return Err(format!(
            "`{}` is a {second_kind}, expected a number",
            args[1]
        ));
    }
    let center = match args.get(2) {
        None => None,
        Some(label) => {
            let q = object(c, label)?;
            if c.kind(q) != Kind::Point {
                return Err(format!("`{label}` is a {}, expected a point", c.kind(q)));
            }
            Some(q)
        }
    };
    Ok(if func == "Rotate" {
        TransformDef::Rotate {
            kind,
            src,
            angle: second,
            center,
        }
    } else {
        TransformDef::Dilate {
            kind,
            src,
            factor: second,
            center,
        }
    })
}

fn parse_transform(c: &Construction, func: &str, args: &[&str]) -> Result<TransformDef, String> {
    let first = args
        .first()
        .and_then(|label| c.id(label))
        .map(|id| c.kind(id));
    let kinds = if func == "Dilate" && first.is_some_and(|k| DILATABLE_CURVE_OR_IMAGE.contains(&k))
    {
        DILATABLE_CURVE_OR_IMAGE
    } else if first == Some(Kind::Image) && matches!(func, "Mirror" | "Reflect" | "Rotate") {
        IMAGE
    } else {
        TRANSFORMABLE
    };
    parse_transform_for(c, func, args, kinds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::Def;
    use crate::script::{exec, load};

    fn value(c: &Construction, label: &str) -> Value {
        c.value(c.id(label).unwrap())
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn parses_every_syntax() {
        let c = load(
            "A = (1, 0)\nB = (3, 1)\nQ = (0, 1)\nw = 0.5\nf = 2\n\
             l = Line(A, B)\ns = Segment(A, B)\nk = Circle(A, B)\n\
             p1 = Mirror(A, Q)\np2 = Reflect(l, Q)\np3 = Mirror(s, l)\np4 = Mirror(k, s)\n\
             p5 = Mirror(A, k)\np6 = Rotate(l, w)\np7 = Rotate(s, w, Q)\n\
             p8 = Dilate(k, f)\np9 = Dilate(A, f, Q)\nq1 = Shear(l, s, f)\nq2 = Stretch(A, l, w)\n",
        )
        .unwrap();
        let kind = |l: &str| c.kind(c.id(l).unwrap());
        assert_eq!(kind("p1"), Kind::Point);
        assert_eq!(kind("p2"), Kind::Line);
        assert_eq!(kind("p3"), Kind::Segment);
        assert_eq!(kind("p4"), Kind::Circle);
        assert_eq!(kind("p5"), Kind::Point);
        assert_eq!(kind("p8"), Kind::Circle);
        assert_eq!(kind("q1"), Kind::Line);
        assert_eq!(kind("q2"), Kind::Point);
        assert!(matches!(
            c.def(c.id("p5").unwrap()),
            Def::Transform(TransformDef::Invert { .. })
        ));
        assert!(matches!(
            c.def(c.id("p6").unwrap()),
            Def::Transform(TransformDef::Rotate { center: None, .. })
        ));
        assert!(matches!(
            c.def(c.id("p9").unwrap()),
            Def::Transform(TransformDef::Dilate {
                center: Some(_),
                ..
            })
        ));
    }

    #[test]
    fn rejects_wrong_arguments() {
        let mut c = load(
            "A = (1, 0)\nB = (3, 1)\nw = 0.5\nl = Line(A, B)\nk = Circle(A, B)\n\
             r = Ray(A, B)\nt = PolyLine(A, B)\n",
        )
        .unwrap();
        let mut err = |line: &str| exec(&mut c, line).unwrap_err();
        assert!(err("m = Mirror(A)").contains("`Mirror` does not take 1 argument(s)"));
        assert!(err("m = Reflect(A, B, l)").contains("does not take 3"));
        assert!(err("m = Rotate(A)").contains("`Rotate` does not take 1"));
        assert!(err("m = Dilate(A, w, B, B)").contains("`Dilate` does not take 4"));
        assert!(err("m = Rotate(A, B)").contains("expected a number"));
        assert!(err("m = Rotate(A, w, l)").contains("expected a point"));
        assert!(err("m = Mirror(w, A)").contains("does not transform"));
        assert!(err("m = Mirror(A, w)").contains("expected a mirror"));
        // a ray and a polyline are inverted as the elements of a list are
        // (`crate::script::single_image`): an arc and a curve
        exec(&mut c, "m1 = Mirror(r, k)").unwrap();
        exec(&mut c, "m2 = Mirror(t, k)").unwrap();
        assert_eq!(c.kind(c.id("m1").unwrap()), Kind::Arc);
        assert_eq!(c.kind(c.id("m2").unwrap()), Kind::Curve);
        let mut err = |line: &str| exec(&mut c, line).unwrap_err();
        assert!(err("m = Dilate(Z, w)").contains("unknown object"));
        assert!(err("m = Shear(A, l)").contains("`Shear` does not take 2"));
        assert!(err("m = Shear(A, B, w)").contains("expected a line or a vector"));
        // `Stretch(A, l)` with a line is the vector form's error: `l` is
        // not a vector
        assert!(err("m = Stretch(A, l)").contains("expected a vector"));
        assert!(err("m = Shear(t, l, w)").contains("polyline is not supported"));
        assert!(err("m = Stretch(A, w, w)").contains("expected a line"));
        assert!(err("m = Stretch(A, l, B)").contains("expected a number"));
    }

    #[test]
    fn point_images() {
        let c = load(
            "A = (3, 1)\nQ = (1, 1)\nO = (0, 0)\nB = (0, 4)\nl = Line(O, B)\n\
             w = 1.5707963267948966\nf = -2\n\
             m = Mirror(A, Q)\nn = Mirror(A, l)\nr = Rotate(A, w, Q)\nd = Dilate(A, f, Q)\n",
        )
        .unwrap();
        let at = |l: &str| match value(&c, l) {
            Value::Point { x, y } => (x, y),
            v => panic!("{v:?}"),
        };
        assert_eq!(at("m"), (-1.0, 1.0));
        assert!(close(at("n").0, -3.0) && close(at("n").1, 1.0));
        assert!(close(at("r").0, 1.0) && close(at("r").1, 3.0));
        assert_eq!(at("d"), (-3.0, 1.0));
    }

    #[test]
    fn inversion_cases() {
        let mut c =
            load("O = (1, 2)\nR = (4, 2)\nk = Circle(O, R)\nP = (3, 3)\nm = Mirror(P, k)\n")
                .unwrap();
        assert_eq!(value(&c, "m"), Value::Point { x: 4.6, y: 3.8 });
        let p = c.id("P").unwrap();
        c.move_point(p, 1.0, 2.0).unwrap();
        assert_eq!(value(&c, "m"), Value::Undefined);
        // A circle of radius 0 leaves the point where it is.
        let r = c.id("R").unwrap();
        c.move_point(p, 3.0, 3.0).unwrap();
        c.move_point(r, 1.0, 2.0).unwrap();
        assert_eq!(value(&c, "m"), Value::Point { x: 3.0, y: 3.0 });
    }

    #[test]
    fn line_images_keep_geogebra_orientation() {
        let c = load(
            "A = (0, 0)\nB = (4, 0)\nQ = (0, 1)\nf = -1\nl = Line(A, B)\n\
             m = Mirror(l, Q)\nd = Dilate(l, f)\nn = Mirror(l, l)\n",
        )
        .unwrap();
        // l is y = 0 with GeoGebra's raw coefficients (0, 4, 0); the mirror
        // in a point flips it.
        assert_eq!(
            value(&c, "m"),
            Value::Line {
                a: 0.0,
                b: -4.0,
                c: 8.0
            }
        );
        assert_eq!(
            value(&c, "d"),
            Value::Line {
                a: -0.0,
                b: -4.0,
                c: -0.0
            }
        );
        // Mirroring a line in itself keeps the line, its scale and its orientation.
        let Value::Line { a, b, c: z } = value(&c, "n") else {
            panic!()
        };
        assert!(close(a, 0.0) && close(b, 4.0) && close(z, 0.0));
    }

    #[test]
    fn dilation_by_zero() {
        let mut c = load(
            "A = (0, 0)\nB = (4, 1)\nl = Line(A, B)\ns = Segment(A, B)\nk = Circle(A, B)\n\
             f = 2\nm = Dilate(l, f)\nn = Dilate(s, f)\no = Dilate(k, f)\n",
        )
        .unwrap();
        let f = c.id("f").unwrap();
        c.set_number(f, 0.0).unwrap();
        assert_eq!(value(&c, "m"), Value::Undefined);
        assert_eq!(value(&c, "o"), Value::Undefined);
        assert_eq!(
            value(&c, "n"),
            Value::Segment {
                x1: 0.0,
                y1: 0.0,
                x2: 0.0,
                y2: 0.0
            }
        );
        c.set_number(f, -2.0).unwrap();
        assert_eq!(
            value(&c, "o"),
            Value::Circle {
                cx: -0.0,
                cy: -0.0,
                r: 2.0 * 17f64.sqrt()
            }
        );
    }

    #[test]
    fn undefined_parents_give_undefined_images() {
        let mut c =
            load("A = (0, 0)\nB = (4, 1)\nP = (2, 2)\nl = Line(A, B)\nm = Mirror(P, l)\n").unwrap();
        let b = c.id("B").unwrap();
        c.move_point(b, 0.0, 0.0).unwrap();
        assert_eq!(value(&c, "m"), Value::Undefined);
    }

    #[test]
    fn the_image_of_an_image_of_a_ray_is_a_ray() {
        // a ray built from a point and a vector (not from two points) is
        // rebuilt from the images of both, however deep the chain goes
        let c = load(
            "A = (1, 2)\nu = (2, 1)\nC = (-2, 4)\nD = (3, -3)\nn = Line(C, D)\nw = 0.9\n\
             g = Ray(A, u)\nm = Mirror(g, n)\nr = Rotate(m, w)\nt = Translate(r, u)\n",
        )
        .unwrap();
        assert_eq!(c.kind(c.id("r").unwrap()), Kind::Ray);
        for label in ["m", "r", "t"] {
            assert!(
                matches!(value(&c, label), Value::Ray { .. }),
                "{label} is not a ray"
            );
        }
    }
}
