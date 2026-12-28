// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdClosestPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoClosestPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/geogebra3D/kernel3D/algos/AlgoClosestPointToRegion3D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/PathParameter.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoPointVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoPointsFromList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoVertexSegment.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/barycentric/AlgoBarycenter.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/barycentric/AlgoKimberling.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoClosestPointLines.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectLines.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/barycentric/CmdTrilinear.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/barycentric/AlgoTrilinear.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoSegment.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoRay.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/matrix/Coords.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Closest points on paths, trilinear coordinates and triangle centers.
//!
//! `ClosestPoint` calls the `pointChanged` code of the path on a copy of the
//! point, as `AlgoClosestPoint` does.

use super::conic_nd::{ConicData, ConicType};
use super::polygon::{count_arg, Count};
use super::{Group, Parents, CARRIERS, NUMBER_OR_ANGLE, POINT};
use crate::expr::{Element, List};
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use crate::script::object;
use crate::tol::STANDARD_PRECISION;

/// The paths `ClosestPoint` accepts.
pub(crate) const CLOSEST_PATH: &[Kind] = &[
    Kind::Line,
    Kind::Segment,
    Kind::Ray,
    Kind::Circle,
    Kind::Conic,
    Kind::Arc,
    Kind::Sector,
    Kind::Polygon,
    Kind::PolyLine,
    Kind::Function,
    Kind::List,
    Kind::Curve,
    Kind::Vector,
    Kind::Locus,
    Kind::ImplicitCurve,
];

/// Points computed from other objects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointDef {
    /// `RandomPointIn` (see `algo::random_objects`).
    Random(super::random_objects::RandomPoint),
    /// `Point(P, v)`: move the point by the vector's components.
    Offset {
        point: Id,
        vector: Id,
    },
    /// One output of `Point(list)`, from a flat coordinate list or a row.
    Coordinates {
        list: Id,
        slot: u32,
    },
    /// `Barycenter(points, weights)`.
    Barycenter {
        points: Id,
        weights: Id,
    },
    /// `Vertex(segment, n)`.
    SegmentVertex {
        segment: Id,
        index: Count,
    },
    /// `Vertex(n)` or `Vertex(view, n)` in the kernel's graphics view.
    ViewCorner {
        view: Option<Count>,
        index: Count,
    },
    /// World coordinates of a raster image's corner.
    ImageVertex {
        image: Id,
        index: Count,
    },
    /// A corner whose position requires bounds supplied by a drawable.
    DrawableCorner {
        source: Id,
        index: Count,
    },
    InequalityVertex {
        source: Id,
        owner: Id,
        slot: u16,
    },
    /// A segment whose endpoint objects are available even when it is undefined.
    SegmentEndpoint {
        segment: Id,
        // Pack the endpoint ids to keep `Def` at 48 bytes.
        endpoints: [u32; 2],
        index: Count,
    },
    /// `ClosestPoint(path, point)` in either order of the arguments.
    Closest {
        path: Id,
        point: Id,
    },
    /// Projects a point into a region using the same placement as `PointIn`.
    ClosestInRegion {
        region: Id,
        point: Id,
    },
    /// `ClosestPoint(g, h)` of two lines: `AlgoClosestPointLines`, which is
    /// `AlgoIntersectLines`.
    LineIntersection {
        first: Id,
        second: Id,
    },
    /// `Trilinear(A, B, C, a, b, c)`: the three points, then the three
    /// numbers. The handles are stored as `u32` to keep [`crate::Def`] small.
    Trilinear {
        ids: [u32; 6],
    },
    /// `TriangleCenter(A, B, C, n)`.
    TriangleCenter {
        a: Id,
        b: Id,
        c: Id,
        index: Count,
    },
    /// `ToComplex(g)`, `ToPolar(g)` and `ToPoint(g)`: a copy of the value
    /// of a point, number, vector or list (of its first two elements) that
    /// only shows in another coordinate style (`AlgoToComplexPolar`).
    Convert {
        source: Id,
        mode: CoordMode,
    },
    /// `DynamicCoordinates(P, x, y)`: the point `(x, y)`, recomputed when
    /// the movable point `P` moves (`AlgoDynamicCoordinates`).
    Dynamic {
        point: Id,
        x: Id,
        y: Id,
    },
}

/// The coordinate style a point or vector prints in (`Kernel.COORD_*`);
/// `ToComplex`, `ToPolar` and `ToPoint` only change it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoordMode {
    Cartesian,
    Complex,
    Polar,
}

impl CoordMode {
    /// The name of the style in a construction file (`<coordStyle>`).
    pub fn xml_name(self) -> &'static str {
        match self {
            Self::Cartesian => "cartesian",
            Self::Complex => "complex",
            Self::Polar => "polar",
        }
    }

    /// The style of that name, when it is one a point of the plane can
    /// have (`ConsElementXMLHandler.handleCoordStyle`).
    pub fn from_xml_name(name: &str) -> Option<Self> {
        match name {
            "cartesian" => Some(Self::Cartesian),
            "complex" => Some(Self::Complex),
            "polar" => Some(Self::Polar),
            _ => None,
        }
    }
}

pub(crate) fn parse_view_corner(
    c: &Construction,
    args: &[&str],
) -> Option<Result<PointDef, String>> {
    let number = |arg| super::polygon::count_arg(c, arg);
    Some(Ok(match *args {
        [index] => PointDef::ViewCorner {
            view: None,
            index: number(index).ok()?,
        },
        [view, index] => PointDef::ViewCorner {
            view: Some(number(view).ok()?),
            index: number(index).ok()?,
        },
        _ => return None,
    }))
}

fn view_corner(c: &Construction, view: Option<Count>, index: Count) -> Option<Value> {
    // Every other number means the second view (`AlgoDrawingPadCorner`).
    let [xmin, xmax, ymin, ymax, xs, ys] = if view.is_some_and(|v| v.value(c) != 1.0) {
        c.second_view()?
    } else {
        c.view()
    };
    let (left, right, bottom, top) = (
        xmin - 1.0 / xs,
        xmax + 1.0 / xs,
        ymin - 1.0 / ys,
        ymax + 1.0 / ys,
    );
    let (x, y) = match index.value(c) as i32 {
        1 => (left, bottom),
        2 => (right, bottom),
        3 => (right, top),
        4 => (left, top),
        5 => (((xmax - xmin) * xs).round(), ((ymax - ymin) * ys).round()),
        6 => {
            let [width, height] = c.window_size();
            (f64::from(width), f64::from(height))
        }
        _ => return None,
    };
    Some(Value::Point { x, y })
}

/// `GeoButton.calculateFromBounds` for a boolean: the corner of the
/// checkbox drawable's `labelRectangle`, in world coordinates. The kernel
/// never shows a boolean in the graphics view, and `DrawBoolean.update`
/// returns before `updateLabel` for a hidden one, so the rectangle stays
/// the empty one at the pixel origin that `Drawable` starts with. Every
/// corner is then `(toRealWorldCoordX(0), toRealWorldCoordY(0))`, which is
/// `(xmin, ymax)` of the view. Text uses its headless drawable bounds.
fn drawable_corner(c: &Construction, source: Id, index: Count) -> Option<Value> {
    // Only a labeled object gets a drawable (`EuclidianView.drawableNeeded`).
    if c.label(source).starts_with('\0') {
        return None;
    }
    // `AlgoTextCorner.compute` casts the index with `(int)`.
    let index = index.value(c) as i32;
    if !(1..=4).contains(&index) {
        return None;
    }
    if c.kind(source) == Kind::Text {
        let (x, y) = c.text_corner(source, index)?;
        return Some(Value::Point { x, y });
    }
    let [xmin, _, _, ymax, _, _] = c.view();
    Some(Value::Point { x: xmin, y: ymax })
}

fn id_of(raw: u32) -> Id {
    Id(raw as usize)
}

pub(crate) fn list_point(row: List<'_>) -> Option<Value> {
    if row.len() > 2 {
        return None;
    }
    let coordinate = |k| match row.get(k) {
        Some(Element::Value(Kind::Number | Kind::Angle, Value::Number(v))) => Some(v),
        None => Some(0.0),
        _ => None,
    };
    Some(Value::Point {
        x: coordinate(0)?,
        y: coordinate(1)?,
    })
}

fn weighted_point(points: List<'_>, weights: List<'_>) -> Option<Value> {
    if points.is_empty() || points.len() != weights.len() {
        return None;
    }
    let mut sum = 0.0;
    let mut sx = 0.0;
    let mut sy = 0.0;
    for (point, weight) in points.iter().zip(weights.iter()) {
        let Element::Value(Kind::Point, Value::Point { x, y }) = point else {
            return None;
        };
        let Element::Value(Kind::Number | Kind::Angle, Value::Number(w)) = weight else {
            return None;
        };
        sum += w;
        sx += w * x;
        sy += w * y;
    }
    (sum.is_finite() && sum != 0.0).then_some(Value::Point {
        x: sx / sum,
        y: sy / sum,
    })
}

fn vertex_index(index: f64) -> Option<usize> {
    match crate::expr::math::java_round(index) as i32 {
        1 => Some(0),
        2 => Some(1),
        _ => None,
    }
}

impl PointDef {
    pub(crate) fn inequality_source(c: &Construction, func: &str, args: &[&str]) -> Option<Id> {
        let ("Vertex" | "Corner", [source]) = (func, args) else {
            return None;
        };
        c.id(source)
            .filter(|&id| crate::expr::inequality::is_inequality(c, id))
    }

    pub(crate) fn inline_inequality_source(
        c: &mut Construction,
        func: &str,
        args: &[&str],
    ) -> Option<Id> {
        let ("Vertex" | "Corner", [source]) = (func, args) else {
            return None;
        };
        let label = format!("\0arg{}", c.len());
        let id = crate::expr::define_plane_inequality(c, &label, source)?.ok()?;
        c.remember_construction_source(id, source);
        Some(id)
    }

    pub(crate) fn inequality_slots(c: &Construction, source: Id, count: usize) -> Vec<Def> {
        (0..count)
            .map(|slot| {
                Def::Point(Self::InequalityVertex {
                    source,
                    owner: Id(c.len()),
                    slot: slot as u16,
                })
            })
            .collect()
    }

    pub(crate) fn parse_image_vertex(
        c: &Construction,
        args: &[&str],
    ) -> Option<Result<Self, String>> {
        let [image, index] = *args else {
            return None;
        };
        let image = c.id(image).filter(|&id| c.kind(id) == Kind::Image)?;
        Some(count_arg(c, index).map(|index| Self::ImageVertex { image, index }))
    }

    pub(crate) fn reads_view(self) -> bool {
        matches!(
            self,
            Self::ViewCorner { .. } | Self::ImageVertex { .. } | Self::DrawableCorner { .. }
        )
    }

    pub(crate) fn parse_drawable_corner(
        c: &Construction,
        args: &[&str],
    ) -> Option<Result<Self, String>> {
        let [source, index] = *args else {
            return None;
        };
        let source = c
            .id(source)
            .filter(|&id| matches!(c.kind(id), Kind::Text | Kind::Boolean))?;
        Some(count_arg(c, index).map(|index| Self::DrawableCorner { source, index }))
    }

    pub(crate) fn hidden_parents(self, c: &Construction) -> &[Id] {
        if let Self::ImageVertex { image, .. } = self {
            if let Def::Image(list) = c.def(image) {
                return c.list(list);
            }
        }
        &[]
    }

    pub(crate) fn parse_segment_vertex(
        c: &Construction,
        func: &str,
        args: &[&str],
    ) -> Option<Result<Self, String>> {
        let ("Vertex" | "Corner", [segment, index]) = (func, args) else {
            return None;
        };
        let segment = c.id(segment).filter(|&s| c.kind(s) == Kind::Segment)?;
        Some((|| {
            let index = count_arg(c, index)?;
            Ok(match c.def(segment) {
                Def::Segment(start, end) => {
                    let pack = |id: Id| {
                        u32::try_from(id.0).map_err(|_| "segment endpoint id is out of range")
                    };
                    Self::SegmentEndpoint {
                        segment,
                        endpoints: [pack(start)?, pack(end)?],
                        index,
                    }
                }
                _ => Self::SegmentVertex { segment, index },
            })
        })())
    }
}

/// `DoubleUtil.isZero`.
fn is_zero(v: f64) -> bool {
    -STANDARD_PRECISION < v && v < STANDARD_PRECISION
}

/// `DoubleUtil.isEpsilon(e, x, y)`.
fn is_epsilon(e: f64, x: f64, y: f64) -> bool {
    let ea = e.abs();
    !(ea > STANDARD_PRECISION
        || ea > x.abs() * STANDARD_PRECISION
        || ea > y.abs() * STANDARD_PRECISION)
}

/// A point with homogeneous coordinates as `GeoPoint.updateCoords` makes it
/// finite: a point at infinity or with a NaN coordinate has no value here.
fn hom_point(x: f64, y: f64, z: f64) -> Option<Value> {
    if x.is_nan() || y.is_nan() || z.is_nan() || is_epsilon(z, x, y) {
        return None;
    }
    let (x, y, z) = if z < 0.0 { (-x, -y, -z) } else { (x, y, z) };
    Some(if z == 1.0 {
        Value::Point { x, y }
    } else {
        Value::Point { x: x / z, y: y / z }
    })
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

/// `GeoLine.projectCoordsAndComputePathParam` for a finite point: the foot of
/// the perpendicular and the path parameter, counted from `start`.
fn project(line: (f64, f64, f64), start: (f64, f64), p: (f64, f64)) -> ((f64, f64), f64) {
    let (x, y, z) = line;
    let t = -(z + x * p.0 + y * p.1) / (x * x + y * y);
    let px = p.0 + t * x;
    let py = p.1 + t * y;
    let param = if x.abs() <= y.abs() {
        (px - start.0) / y
    } else {
        (start.1 - py) / x
    };
    ((px, py), param)
}

/// `GeoConicND.pointChangedUnlimited` in the circle's eigenvector coordinates.
fn circle_parameter(circle: ConicData, p: (f64, f64)) -> f64 {
    let [cx, cy] = circle.midpoint;
    let [[ux, uy], [vx, vy]] = circle.eigenvec;
    let [a, b] = circle.half_axes;
    let px = p.0 - cx;
    let py = p.1 - cy;
    let ex = px * ux + py * uy;
    let ey = px * vx + py * vy;
    (a * ey).atan2(b * ex)
}

fn circle_point(circle: ConicData, t: f64) -> Value {
    let [cx, cy] = circle.midpoint;
    let [[ux, uy], [vx, vy]] = circle.eigenvec;
    let [a, b] = circle.half_axes;
    let qx = a * t.cos();
    let qy = b * t.sin();
    Value::Point {
        x: qx * ux + qy * vx + cx,
        y: qx * uy + qy * vy + cy,
    }
}

fn closest_on_circle(cx: f64, cy: f64, r: f64, p: (f64, f64)) -> Value {
    if r < STANDARD_PRECISION {
        return Value::Point { x: cx, y: cy };
    }
    let circle = ConicData::circle(cx, cy, r);
    circle_point(circle, circle_parameter(circle, p))
}

/// A transformed circle can have a rotated eigenvector frame even though its
/// equation is unchanged.
pub(crate) fn circle_geometry(c: &Construction, path: Id) -> Option<ConicData> {
    match c.value(path) {
        Value::Circle { .. }
        | Value::Conic {
            ty: ConicType::Circle,
        } => c.conic(path),
        _ => None,
    }
}

pub(crate) fn circle_angle_from_position(
    c: &Construction,
    path: Id,
    point: (f64, f64),
) -> Option<f64> {
    let circle = circle_geometry(c, path)?;
    if circle.half_axes[0] < STANDARD_PRECISION {
        return None;
    }
    let t = circle_parameter(circle, point);
    t.is_finite().then_some(t)
}

pub(crate) fn closest_circle(
    c: &Construction,
    path: Id,
    point: Id,
    previous: f64,
) -> Option<(Value, Option<f64>)> {
    closest_circle_with_geometry(c, circle_geometry(c, path)?, point, previous)
}

/// `GeoPoint.getCoordsInD2` divides by the weight before projection.
/// If the resulting angle is NaN, `PathParameter.setT` keeps its old value.
pub(crate) fn closest_circle_with_geometry(
    c: &Construction,
    circle: ConicData,
    point: Id,
    previous: f64,
) -> Option<(Value, Option<f64>)> {
    let p = conic_projection_input(c, point)?;
    if circle.half_axes[0] < STANDARD_PRECISION {
        let [x, y] = circle.midpoint;
        return Some((Value::Point { x, y }, None));
    }
    let t = circle_parameter(circle, p);
    let parameter = (!t.is_nan()).then_some(t);
    Some((
        circle_point(circle, parameter.unwrap_or(previous)),
        parameter,
    ))
}

fn conic_projection_input(c: &Construction, point: Id) -> Option<(f64, f64)> {
    let (x, y, z) = c.stored_value(point).point_coords()?;
    Some((x / z, y / z))
}

pub(crate) fn closest_coords(c: &Construction, path: Id, p: (f64, f64)) -> Option<(f64, f64)> {
    if c.kind(path) == Kind::Function {
        if let Some(of_y) = crate::expr::inequality::line_inequality(c, path) {
            let (x, y) = super::path::boolean_closest(c, path, of_y, p.0, p.1);
            return (!x.is_nan()).then_some((x, y));
        }
        return super::curve::closest(c, path, p);
    }
    let Value::Point { x, y } = closest_point_value(c, path, p)? else {
        return None;
    };
    Some((x, y))
}

fn closest_point_value(c: &Construction, path: Id, p: (f64, f64)) -> Option<Value> {
    closest_on_value(c.stored_value(path), p).or_else(|| super::path::project(c, path, p))
}

/// The closest point of a line, segment, ray or circle given by its value.
fn closest_on_value(value: Value, p: (f64, f64)) -> Option<Value> {
    match value {
        Value::Line { a, b, c: z } => {
            let (foot, _) = project((a, b, z), (0.0, 0.0), p);
            Some(Value::Point {
                x: foot.0,
                y: foot.1,
            })
        }
        Value::Segment { x1, y1, x2, y2 } => {
            // A segment of length 0 is its start point.
            let (dx, dy) = (x2 - x1, y2 - y1);
            let length = my_length(dx, dy);
            if length == 0.0 || is_zero(length) {
                return Some(Value::Point { x: x1, y: y1 });
            }
            let line = super::join((x1, y1), (x2, y2));
            let (foot, t) = project(line, (x1, y1), p);
            Some(if t < 0.0 {
                Value::Point { x: x1, y: y1 }
            } else if t > 1.0 {
                Value::Point { x: x2, y: y2 }
            } else {
                Value::Point {
                    x: foot.0,
                    y: foot.1,
                }
            })
        }
        Value::Ray { x, y, a, b, c: z } => {
            let (foot, t) = project((a, b, z), (x, y), p);
            // With a projective start at infinity the finite carrier is
            // available without clamping to a Cartesian endpoint.
            Some(if x.is_finite() && y.is_finite() && t < 0.0 {
                Value::Point { x, y }
            } else {
                Value::Point {
                    x: foot.0,
                    y: foot.1,
                }
            })
        }
        Value::Circle { cx, cy, r } => Some(closest_on_circle(cx, cy, r, p)),
        _ => None,
    }
}

/// `AlgoTrilinear.compute` with `GeoPoint.setBarycentric`.
fn trilinear(c: &Construction, ids: [u32; 6]) -> Option<Value> {
    let pa = c.point(id_of(ids[0]))?;
    let pb = c.point(id_of(ids[1]))?;
    let pc = c.point(id_of(ids[2]))?;
    let dist = |p: (f64, f64), q: (f64, f64)| {
        let (dx, dy) = (p.0 - q.0, p.1 - q.1);
        (dx * dx + dy * dy).sqrt()
    };
    let side_a = dist(pb, pc);
    let side_b = dist(pa, pc);
    let side_c = dist(pa, pb);
    let wa = c.number(id_of(ids[3]))? * side_a;
    let wb = c.number(id_of(ids[4]))? * side_b;
    let wc = c.number(id_of(ids[5]))? * side_c;
    barycentric(pa, pb, pc, [wa, wb, wc])
}

fn triangle_center(c: &Construction, a: Id, b: Id, d: Id, index: Count) -> Option<Value> {
    let (pa, pb, pc) = (c.point(a)?, c.point(b)?, c.point(d)?);
    let dist = |a: (f64, f64), b: (f64, f64)| super::length(a.0 - b.0, a.1 - b.1);
    let (a, b, d) = (dist(pb, pc), dist(pc, pa), dist(pa, pb));
    let min = a.min(b).min(d);
    let (a, b, d) = (a / min, b / min, d / min);
    let k = index.value(c) as i32;
    let weights = [
        super::kimberling::weight(k, a, b, d),
        super::kimberling::weight(k, b, d, a),
        super::kimberling::weight(k, d, a, b),
    ];
    let sum = weights[0] + weights[1] + weights[2];
    if sum.is_nan() || is_zero(sum) {
        None
    } else {
        barycentric(pa, pb, pc, weights)
    }
}

fn barycentric(
    pa: (f64, f64),
    pb: (f64, f64),
    pc: (f64, f64),
    [wa, wb, wc]: [f64; 3],
) -> Option<Value> {
    let w = wa + wb + wc;
    // The barycentric combination of the homogeneous vectors (x, y, 0, 1).
    let (ka, kb, kc) = (wa / w, wb / w, wc / w);
    let mut x = pa.0 * ka;
    let mut y = pa.1 * ka;
    let mut z = ka;
    x += kb * pb.0;
    y += kb * pb.1;
    z += kb;
    x += kc * pc.0;
    y += kc * pc.1;
    z += kc;
    hom_point(x, y, z)
}

impl Group for PointDef {
    fn kind(&self) -> Kind {
        Kind::Point
    }

    fn parents(&self) -> Parents {
        match *self {
            PointDef::Random(r) => Parents::of(&r.parents()),
            PointDef::ViewCorner { view, index } => match (view.and_then(Count::id), index.id()) {
                (Some(view), Some(index)) => Parents::of(&[view, index]),
                (Some(id), None) | (None, Some(id)) => Parents::of(&[id]),
                (None, None) => Parents::none(),
            },
            PointDef::ImageVertex { image, index } => match index.id() {
                Some(index) => Parents::of(&[image, index]),
                None => Parents::of(&[image]),
            },
            PointDef::DrawableCorner { source, index } => match index.id() {
                Some(index) => Parents::of(&[source, index]),
                None => Parents::of(&[source]),
            },
            PointDef::InequalityVertex { source, .. } => Parents::of(&[source]),
            PointDef::Offset { point, vector } => Parents::of(&[point, vector]),
            PointDef::Coordinates { list, .. } => Parents::of(&[list]),
            PointDef::Barycenter { points, weights } => Parents::of(&[points, weights]),
            PointDef::SegmentVertex { segment, index } => match index.id() {
                Some(index) => Parents::of(&[segment, index]),
                None => Parents::of(&[segment]),
            },
            PointDef::SegmentEndpoint {
                segment,
                endpoints,
                index,
            } => {
                let [start, end] = endpoints.map(id_of);
                match index.id() {
                    Some(index) => Parents::of(&[segment, start, end, index]),
                    None => Parents::of(&[segment, start, end]),
                }
            }
            PointDef::Closest { path, point } => Parents::of(&[path, point]),
            PointDef::ClosestInRegion { region, point } => Parents::of(&[region, point]),
            PointDef::Convert { source, .. } => Parents::of(&[source]),
            PointDef::Dynamic { point, x, y } => Parents::of(&[point, x, y]),
            PointDef::LineIntersection { first, second } => Parents::of(&[first, second]),
            PointDef::Trilinear { ids } => Parents::of(&ids.map(id_of)),
            PointDef::TriangleCenter { a, b, c, index } => {
                if let Some(id) = index.id() {
                    Parents::of(&[a, b, c, id])
                } else {
                    Parents::of(&[a, b, c])
                }
            }
        }
    }

    fn check(&self, c: &Construction) -> Result<(), Error> {
        match *self {
            PointDef::Random(r) => r.check(c),
            PointDef::ViewCorner { view, index } => {
                if let Some(view) = view {
                    view.check(c)?;
                }
                index.check(c)
            }
            PointDef::ImageVertex { image, index } => {
                c.expect(image, &[Kind::Image])?;
                index.check(c)
            }
            PointDef::DrawableCorner { source, index } => {
                c.expect(source, &[Kind::Text, Kind::Boolean])?;
                index.check(c)
            }
            PointDef::InequalityVertex { source, .. } => c.expect(source, &[Kind::FunctionNVar]),
            PointDef::Offset { point, vector } => {
                c.expect(point, POINT)?;
                c.expect(vector, &[Kind::Vector])
            }
            PointDef::Coordinates { list, .. } => c.expect(list, &[Kind::List]),
            PointDef::Barycenter { points, weights } => {
                c.expect(points, &[Kind::List])?;
                c.expect(weights, &[Kind::List])
            }
            PointDef::SegmentVertex { segment, index } => {
                c.expect(segment, &[Kind::Segment])?;
                index.check(c)
            }
            PointDef::SegmentEndpoint {
                segment,
                endpoints,
                index,
            } => {
                let [start, end] = endpoints.map(id_of);
                c.expect(segment, &[Kind::Segment])?;
                c.expect(start, POINT)?;
                c.expect(end, POINT)?;
                index.check(c)
            }
            PointDef::Closest { path, point } => {
                c.expect(path, CLOSEST_PATH)?;
                c.expect(point, POINT)
            }
            PointDef::ClosestInRegion { region, point } => {
                c.expect(point, POINT)?;
                super::path::check_region(c, region)
            }
            PointDef::Convert { source, .. } => c.expect(
                source,
                &[Kind::Point, Kind::Number, Kind::Vector, Kind::List],
            ),
            PointDef::Dynamic { point, x, y } => {
                c.expect(point, POINT)?;
                // `CmdDynamicCoordinates` needs a point the user can move
                if !c.is_movable(point) {
                    return Err(Error::WrongKind {
                        label: c.label(point).to_owned(),
                        expected: POINT,
                        found: c.kind(point),
                    });
                }
                c.expect(x, NUMBER_OR_ANGLE)?;
                c.expect(y, NUMBER_OR_ANGLE)
            }
            PointDef::LineIntersection { first, second } => {
                c.expect(first, CARRIERS)?;
                c.expect(second, CARRIERS)
            }
            PointDef::TriangleCenter { a, b, c: d, index } => {
                c.expect(a, POINT)?;
                c.expect(b, POINT)?;
                c.expect(d, POINT)?;
                index.check(c)
            }
            PointDef::Trilinear { ids } => {
                for &raw in &ids[..3] {
                    c.expect(id_of(raw), POINT)?;
                }
                for &raw in &ids[3..] {
                    c.expect(id_of(raw), NUMBER_OR_ANGLE)?;
                }
                Ok(())
            }
        }
    }

    fn compute(&self, c: &Construction) -> Option<Value> {
        match *self {
            PointDef::Random(r) => r.compute(c),
            PointDef::ViewCorner { view, index } => view_corner(c, view, index),
            PointDef::ImageVertex { image, index } => c.image_vertex(image, index.value(c) as i32),
            PointDef::DrawableCorner { source, index } => drawable_corner(c, source, index),
            PointDef::InequalityVertex {
                source,
                owner,
                slot,
            } => {
                let points = crate::expr::inequality::vertices(c, source, owner);
                let (x, y) = *points.get(usize::from(slot))?;
                Some(Value::Point { x, y })
            }
            PointDef::Offset { point, vector } => {
                let (px, py) = c.point(point)?;
                let Value::Vector { x, y } = c.value(vector) else {
                    return None;
                };
                Some(Value::Point {
                    x: px + x,
                    y: py + y,
                })
            }
            PointDef::Coordinates { list, slot } => {
                list_point(crate::expr::coordinate_rows(c, list)?.row(slot as usize)?)
            }
            PointDef::Barycenter { points, weights } => {
                weighted_point(c.elements(points)?, c.elements(weights)?)
            }
            PointDef::SegmentVertex { segment, index } => {
                let Value::Segment { x1, y1, x2, y2 } = c.value(segment) else {
                    return None;
                };
                let (x, y) = [(x1, y1), (x2, y2)][vertex_index(index.value(c))?];
                Some(Value::Point { x, y })
            }
            PointDef::SegmentEndpoint {
                endpoints, index, ..
            } => {
                let (x, y) = c.point(id_of(endpoints[vertex_index(index.value(c))?]))?;
                Some(Value::Point { x, y })
            }
            PointDef::Closest { path, point } => {
                if matches!(
                    c.value(path),
                    Value::Conic {
                        ty: ConicType::Ellipse | ConicType::SinglePoint | ConicType::Hyperbola,
                    }
                ) && c.point(point).is_none()
                {
                    return super::path::project_conic(
                        c.conic(path)?,
                        conic_projection_input(c, point)?,
                    );
                }
                let (x, y) = closest_coords(c, path, c.point(point)?)?;
                Some(Value::Point { x, y })
            }
            PointDef::ClosestInRegion { region, point } => {
                if !c.value(region).is_defined() {
                    return None;
                }
                let (x, y) = c.point(point)?;
                super::path::PathState::saved_region(c, region, x, y).value()
            }
            PointDef::Convert { source, .. } => match c.value(source) {
                Value::Point { x, y } => Some(Value::Point { x, y }),
                Value::Vector { x, y } => Some(Value::Point { x, y }),
                Value::Number(x) => Some(Value::Point { x, y: 0.0 }),
                Value::List { .. } => {
                    // the first two elements, as doubles
                    let elements = c.elements(source)?;
                    let element = |k: usize| {
                        elements.get(k).and_then(|e| match e {
                            Element::Value(_, Value::Number(v)) => Some(v),
                            _ => None,
                        })
                    };
                    Some(Value::Point {
                        x: element(0)?,
                        y: element(1)?,
                    })
                }
                _ => None,
            },
            PointDef::Dynamic { x, y, .. } => {
                let (Value::Number(x), Value::Number(y)) = (c.value(x), c.value(y)) else {
                    return None;
                };
                if x.is_nan() || x.is_infinite() || y.is_nan() || y.is_infinite() {
                    return None;
                }
                Some(Value::Point { x, y })
            }
            PointDef::LineIntersection { first, second } => {
                super::intersect::closest_lines(c, first, second)
            }
            PointDef::Trilinear { ids } => trilinear(c, ids),
            PointDef::TriangleCenter { a, b, c: d, index } => triangle_center(c, a, b, d, index),
        }
    }

    fn parse(c: &Construction, func: &str, args: &[&str]) -> Option<Result<Self, String>> {
        if let Some(vertex) = Self::parse_segment_vertex(c, func, args) {
            return Some(vertex);
        }
        let n = args.len();
        match func {
            "RandomPointIn" => {
                super::random_objects::RandomPoint::parse(c, args).map(|r| r.map(Self::Random))
            }
            "Point" if let [p, v] = args => {
                let (point, vector) = (c.id(p)?, c.id(v)?);
                (c.kind(point) == Kind::Point && c.kind(vector) == Kind::Vector)
                    .then_some(Ok(Self::Offset { point, vector }))
            }
            "Barycenter" => Some((|| {
                let [points, weights] = args else {
                    return Err(format!("`{func}` does not take {n} argument(s)"));
                };
                Ok(Self::Barycenter {
                    points: object(c, points)?,
                    weights: object(c, weights)?,
                })
            })()),
            "ClosestPoint" => {
                if n != 2 {
                    return Some(Err(format!("`{func}` does not take {n} argument(s)")));
                }
                let (first, second) = match (object(c, args[0]), object(c, args[1])) {
                    (Ok(a), Ok(b)) => (a, b),
                    (Err(e), _) | (_, Err(e)) => return Some(Err(e)),
                };
                let is_path = |id: Id| CLOSEST_PATH.contains(&c.kind(id));
                let is_line = |id: Id| CARRIERS.contains(&c.kind(id));
                Some(match (c.kind(first), c.kind(second)) {
                    (_, Kind::Point) if is_path(first) => Ok(PointDef::Closest {
                        path: first,
                        point: second,
                    }),
                    (Kind::Point, _) if is_path(second) => Ok(PointDef::Closest {
                        path: second,
                        point: first,
                    }),
                    // `AlgoClosestPointLines(g, h)` is made with the arguments swapped.
                    _ if is_line(first) && is_line(second) => Ok(PointDef::LineIntersection {
                        first: second,
                        second: first,
                    }),
                    (_, _) if is_path(first) && is_path(second) => Err(format!(
                        "`{func}` of two paths is only supported for two lines, give a path and a point"
                    )),
                    (_, Kind::Point) => Err(format!(
                        "`{}` is a {}, expected a path",
                        c.label(first),
                        c.kind(first)
                    )),
                    _ => Err(format!(
                        "`{func}` needs a path and a point"
                    )),
                })
            }
            "TriangleCenter" => Some((|| {
                let &[a, b, d, index] = args else {
                    return Err(format!("`{func}` does not take {n} argument(s)"));
                };
                Ok(PointDef::TriangleCenter {
                    a: object(c, a)?,
                    b: object(c, b)?,
                    c: object(c, d)?,
                    index: super::polygon::count_arg(c, index)?,
                })
            })()),
            "Trilinear" => Some((|| {
                if n != 6 {
                    return Err(format!("`{func}` does not take {n} argument(s)"));
                }
                let mut ids = [0u32; 6];
                for (i, (slot, arg)) in ids.iter_mut().zip(args).enumerate() {
                    let id = object(c, arg)?;
                    let expected = if i < 3 { POINT } else { NUMBER_OR_ANGLE };
                    c.expect(id, expected).map_err(|e| e.to_string())?;
                    *slot =
                        u32::try_from(id.index()).map_err(|_| Error::UnknownObject.to_string())?;
                }
                Ok(PointDef::Trilinear { ids })
            })()),
            _ => None,
        }
    }

    fn parse_multi(
        c: &Construction,
        func: &str,
        args: &[&str],
    ) -> Option<Result<Vec<Self>, String>> {
        let ("Point", [arg]) = (func, args) else {
            return None;
        };
        let list = c.id(arg).filter(|&id| c.kind(id) == Kind::List)?;
        // `CmdPoint`: a list that is no coordinate list is a path
        // (`GeoList.isPath`), for `PathDef`
        let rows = crate::expr::coordinate_rows(c, list)?;
        // A row of more than two numbers is a 3D point: this 2D kernel's
        // output for it is undefined, as GeoGebra's 2D one is.
        Some(Ok((0..rows.len() as u32)
            .map(|slot| Self::Coordinates { list, slot })
            .collect()))
    }
}
