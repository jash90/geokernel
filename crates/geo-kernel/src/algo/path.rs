// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/PathParameter.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/PathNormalizer.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/PathMover.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoPointOnPath.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDispatcher.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoClosestPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDistancePointObject.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoPathParameter.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoJoinPoints.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLinePointLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoOrthoLinePointLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLinePointVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoOrthoLinePointVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLineBisector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLineBisectorSegment.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoAngularBisectorPoints.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoAngularBisectorLines.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTangentPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTangentLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoAxes.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoSegment.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoRay.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPolygon.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPolyLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec3D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicPartParameters.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Points on paths: `Point(path)`, `Point(path, t)` and `PathParameter(P)`.
//!
//! A point on a path keeps state between updates, as GeoGebra's `GeoPoint`
//! does: its coordinates, its path parameter and the copy of the parameter
//! that `GeoPoint.setCoords` keeps for the case that the point becomes
//! undefined. That state is a [`PathState`], kept by the construction in a
//! side table (see [`Construction::path_state`]); the definition stays a
//! small handle. Moving a point made by `Point(path)` is `setCoords` on the
//! path: the point is projected onto the path and its parameter is stored
//! (`Path.pointChanged`). When the path changes, the point follows its
//! stored parameter (`Path.pathChanged`, called by `AlgoPointOnPath`).

use super::arc::ArcData;
use super::conic_nd::{my_length, ConicData, ConicType};
use super::polygon::Count;
use super::{join, Group, Parents, NUMBER_OR_ANGLE, POINT};
use crate::expr::{carrier_deadline, charge_carrier, with_work_deadline, Element, List};
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use crate::script::object;
use crate::tol::STANDARD_PRECISION;

pub(crate) mod list_order;
pub(crate) use list_order::ListPaths;

/// `PathMover.OPEN_BORDER_OFFSET`.
const OPEN_BORDER_OFFSET: f64 = 1e-5;

/// The kinds of objects a point can be put on. A conic is a path in
/// GeoGebra whatever its type (`GeoConicND` implements `Path`; the behaviour
/// per type is [`super::conic_path`]).
pub(crate) const PATH: &[Kind] = &[
    Kind::Line,
    Kind::Segment,
    Kind::Vector,
    Kind::Ray,
    Kind::Circle,
    Kind::Conic,
    Kind::Polygon,
    Kind::PolyLine,
    Kind::Arc,
    Kind::Sector,
    Kind::Curve,
    Kind::Locus,
    Kind::List,
    Kind::ImplicitCurve,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathDef {
    /// `PointIn(region)`, with parameters for the interior or boundary.
    InRegion { region: Id },
    /// The second endpoint of `Segment(A, length)` on its internal circle.
    FixedEndpoint { start: Id, length: Count },
    /// A rigid polygon's movable second point on a fixed-radius circle.
    RigidEndpoint {
        anchor: Id,
        radius: f64,
        bearing: f64,
    },
    /// The second vertex of a rigid copy of `poly`: on the circle about
    /// `anchor` with the length of the source's first side, moved to turn
    /// the copy (`PolygonFactory.rigidPolygon`).
    RigidCopyEndpoint { poly: Id, anchor: Id, bearing: f64 },
    /// `Point(path)`: a point on `path` that the user can move along it.
    On { path: Id },
    /// `Point(path, t)`: the point at the parameter `t` from 0 to 1 along
    /// `path` (`AlgoPointOnPath` with a parameter); it cannot be moved.
    OnParam { path: Id, param: Id },
    /// `PathParameter(P)`: the parameter of a point on a path, from 0 to 1.
    Parameter { point: Id },
}

/// What a point on a path remembers between updates: GeoGebra's
/// homogeneous coordinates of the point, its `PathParameter` (the value `t`
/// and the type of path it was computed for, -1 for none) and the second
/// `PathParameter` that `GeoPoint.setCoords` keeps to restore the first
/// when the point becomes undefined.
///
/// Read it with [`Construction::path_state`] and give it back with
/// [`Construction::restore_path_state`] to rebuild a construction whose
/// points on paths were moved. Two states are equal when they are the same
/// bit for bit (NaN included).
#[derive(Clone, Copy, Debug)]
pub struct PathState {
    x: f64,
    y: f64,
    z: f64,
    t: f64,
    ty: i32,
    temp_t: f64,
    temp_ty: i32,
    region: RegionState,
    function_bounds: Option<[f64; 2]>,
    /// The parameter right after the last `pointChanged` of a `setCoords`:
    /// where GeoGebra's `GeoPoint.animationValue` starts from. Derived
    /// state, not part of [`Self::same`].
    placed_t: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum RegionState {
    Boundary,
    PartEdge,
    Conic(f64, f64),
    /// The region parameters of a point in a Boolean function
    /// (`RegionParameters.t1`, `t2`).
    Plane(f64, f64),
    Polygon {
        second: usize,
        third: usize,
        u: f64,
        v: f64,
    },
}

impl RegionState {
    fn same(self, other: Self) -> bool {
        let same = |a: f64, b: f64| a.to_bits() == b.to_bits();
        match (self, other) {
            (Self::Boundary, Self::Boundary) | (Self::PartEdge, Self::PartEdge) => true,
            (Self::Conic(u, v), Self::Conic(x, y)) | (Self::Plane(u, v), Self::Plane(x, y)) => {
                same(u, x) && same(v, y)
            }
            (
                Self::Polygon {
                    second,
                    third,
                    u,
                    v,
                },
                Self::Polygon {
                    second: s,
                    third: t,
                    u: x,
                    v: y,
                },
            ) => second == s && third == t && same(u, x) && same(v, y),
            _ => false,
        }
    }
}

impl PathState {
    /// A new point on a path before it is placed: `new GeoPoint` with a
    /// path parameter of 0 (`GeoPoint.getPathParameter`) and the copy not
    /// yet set (`new PathParameter()`, NaN).
    fn new() -> Self {
        PathState {
            x: 0.0,
            y: 0.0,
            z: 1.0,
            t: 0.0,
            ty: -1,
            temp_t: f64::NAN,
            temp_ty: -1,
            region: RegionState::Boundary,
            function_bounds: None,
            placed_t: f64::NAN,
        }
    }

    /// Restore the coordinates before any dependent is constructed.
    pub(crate) fn saved(
        c: &Construction,
        path: Id,
        x: f64,
        y: f64,
        bounds: Option<[f64; 2]>,
    ) -> Self {
        let mut state = Self::new();
        state.function_bounds = bounds;
        let path = geom(c, path);
        state.set_coords(&path, x, y);
        // `AlgoPointOnPath.compute` after the saved coordinates: a list
        // rounds the parameter of its point to the element's index
        if matches!(path, Geom::List { .. }) {
            path.path_changed(&mut state);
        }
        state
    }

    /// The unprojected saved position of a point with undefined ordinate.
    pub(crate) fn undefined_graph(x: f64, bounds: Option<[f64; 2]>) -> Self {
        let mut state = Self::new();
        state.function_bounds = bounds;
        state.set_coords_2d(x, f64::NAN, 1.);
        state
    }

    /// Restore a region point from the coordinates stored in its element.
    pub(crate) fn saved_region(c: &Construction, region: Id, x: f64, y: f64) -> Self {
        let mut state = Self::new();
        state.place_in_region(c, region, (x, y));
        state
    }

    /// The vertex indices and interior weights of a point on a polygon region.
    pub fn polygon_region_parameters(self) -> Option<(usize, usize, f64, f64)> {
        match self.region {
            RegionState::Polygon {
                second,
                third,
                u,
                v,
            } => Some((second, third, u, v)),
            _ => None,
        }
    }

    pub(crate) fn saved_polygon_region(
        c: &Construction,
        region: Id,
        (second, third, u, v): (usize, usize, f64, f64),
    ) -> Option<Self> {
        if c.kind(region) != Kind::Polygon
            || second == 0
            || second >= third
            || third >= REGION_VERTEX_WORK
            || !u.is_finite()
            || !v.is_finite()
        {
            return None;
        }
        let mut state = Self {
            region: RegionState::Polygon {
                second,
                third,
                u,
                v,
            },
            ..Self::new()
        };
        state.follow_region(c, region);
        Some(state)
    }

    /// Restore a curve point from its saved parameter, which identifies its
    /// branch even when multiple parameters share the same coordinates.
    pub(crate) fn saved_curve(c: &Construction, curve: Id, t: f64) -> Self {
        let mut state = Self::new();
        state.t = t;
        state.temp_t = t;
        geom(c, curve).path_changed(&mut state);
        state
    }

    /// The raw path parameter, in the range of the path (not normalised).
    pub fn parameter(&self) -> f64 {
        self.t
    }

    /// Whether the path parameter and the type of path it was computed for
    /// are the same as in `o`, bit for bit.
    pub fn same_parameter(&self, o: &PathState) -> bool {
        self.t.to_bits() == o.t.to_bits() && self.ty == o.ty
    }

    /// Bit equality, so that a change from `0` to `-0` or between two NaNs
    /// with other payloads still counts as a change.
    pub(crate) fn same(&self, o: &PathState) -> bool {
        let b = |a: f64, b: f64| a.to_bits() == b.to_bits();
        b(self.x, o.x)
            && b(self.y, o.y)
            && b(self.z, o.z)
            && b(self.t, o.t)
            && self.ty == o.ty
            && b(self.temp_t, o.temp_t)
            && self.temp_ty == o.temp_ty
            && self.region.same(o.region)
            && self.function_bounds == o.function_bounds
    }

    /// Whether every field is a number or NaN that the state can hold:
    /// what [`Construction::restore_path_state`] accepts.
    pub(crate) fn is_valid(&self) -> bool {
        // any bit pattern is a state GeoGebra could hold, but the type is one
        // of the conic types or -1
        [self.ty, self.temp_ty]
            .iter()
            .all(|&t| t == -1 || (1..=9).contains(&t) || t == 32)
    }

    /// `GeoPoint.isDefined` after `updateCoords`: no coordinate is NaN (a
    /// point at infinity is defined).
    pub(crate) fn is_defined(&self) -> bool {
        let infinite = !self.z.is_nan() && is_epsilon(self.z, self.x, self.y);
        if infinite {
            !(self.x.is_nan() || self.y.is_nan())
        } else {
            !(self.x.is_nan() || self.y.is_nan() || self.z.is_nan())
        }
    }

    /// `GeoPoint.updateCoords`: a finite point gets a positive `z`.
    pub(crate) fn update_coords(&mut self) {
        let infinite = !self.z.is_nan() && is_epsilon(self.z, self.x, self.y);
        if !infinite && self.is_defined() && self.z < 0.0 {
            self.x = -self.x;
            self.y = -self.y;
            self.z = -self.z;
        }
    }

    /// The value of the point, including its projective coordinates at
    /// infinity. A finite weight can also have an infinite Cartesian
    /// coordinate, as at a function pole or on a horizontal or vertical line.
    pub(crate) fn value(&self) -> Option<Value> {
        let (x, y, z) = (self.x, self.y, self.z);
        if !self.is_defined() {
            return None;
        }
        if is_epsilon(z, x, y) {
            return Some(Value::homogeneous_point(x, y, z));
        }
        let (x, y) = if z == 1.0 { (x, y) } else { (x / z, y / z) };
        (!x.is_nan() && !y.is_nan()).then_some(Value::Point { x, y })
    }

    /// The homogeneous coordinates.
    pub fn coords(&self) -> (f64, f64, f64) {
        (self.x, self.y, self.z)
    }

    /// The type of path the parameter was computed for (`getPathType`).
    pub(crate) fn path_type(&self) -> i32 {
        self.ty
    }

    pub(crate) fn set_type(&mut self, ty: i32) {
        self.ty = ty;
    }

    pub(crate) fn set_coords_2d(&mut self, x: f64, y: f64, z: f64) {
        self.x = x;
        self.y = y;
        self.z = z;
    }

    /// `PathParameter.setT`: NaN is ignored.
    pub(crate) fn set_t(&mut self, t: f64) {
        if !t.is_nan() {
            self.t = t;
        }
    }

    /// A direct write `pp.t = t`, which keeps NaN (unlike [`Self::set_t`]).
    pub(crate) fn put_t(&mut self, t: f64) {
        self.t = t;
    }

    /// `P.setX(x)` alone, as `GeoConicPart.pathChanged` does for an
    /// undefined part.
    pub(crate) fn put_x(&mut self, x: f64) {
        self.x = x;
    }

    /// `GeoPoint.setCoords(x, y, 1)` for a point on a path.
    fn set_coords(&mut self, path: &Geom<'_>, x: f64, y: f64) {
        self.set_coords_hom(path, x, y, 1.0);
    }

    /// `GeoPoint.setCoords(x, y, z)` for a point on a path.
    pub(crate) fn set_coords_hom(&mut self, path: &Geom<'_>, x: f64, y: f64, z: f64) {
        self.set_coords_2d(x, y, z);
        // remember the path parameter for the undefined case
        self.temp_t = self.t;
        self.temp_ty = self.ty;
        path.point_changed(self);
        self.placed_t = self.t;
        self.finish_projection();
    }

    /// The parameter the last `setCoords` projected the point to, before
    /// an undefined projection gave the previous one back.
    pub(crate) fn animation_parameter(&self) -> f64 {
        self.placed_t
    }

    fn finish_projection(&mut self) {
        self.update_coords();
        if self.is_defined() {
            self.temp_t = self.t;
            self.temp_ty = self.ty;
        } else {
            self.t = self.temp_t;
            self.ty = self.temp_ty;
        }
    }

    /// `GeoPoint.setUndefined`: NaN coordinates, and the path parameter of
    /// the last `setCoords`.
    pub(crate) fn set_undefined(&mut self) {
        self.set_coords_2d(f64::NAN, f64::NAN, f64::NAN);
        self.t = self.temp_t;
        self.ty = self.temp_ty;
    }
}

impl PartialEq for PathState {
    fn eq(&self, other: &PathState) -> bool {
        self.same(other)
    }
}

/// `DoubleUtil.isEpsilon(z, x, y)`.
fn is_epsilon(e: f64, x: f64, y: f64) -> bool {
    let ea = e.abs();
    !(ea > STANDARD_PRECISION
        || ea > x.abs() * STANDARD_PRECISION
        || ea > y.abs() * STANDARD_PRECISION)
}

fn is_zero(v: f64) -> bool {
    -STANDARD_PRECISION < v && v < STANDARD_PRECISION
}

/// The parameter that the full conic `d` gives a temporary point at
/// `(x, y)`: `pointChanged` (`pointChangedUnlimited` for a full conic) on a
/// new point. With `on_path` the point lies on `d` first, as a point whose
/// path is `d` does when `setCoords` projects it (`AlgoConicPartConicPoints`
/// calls `setCoords` and then `pointChangedUnlimited`).
pub(crate) fn conic_parameter(d: &ConicData, point: (f64, f64), on_path: bool) -> f64 {
    conic_parameter_from(d, point, on_path, 0.0)
}

/// The same projection with the saved parameter of a reused temporary point.
pub(super) fn conic_parameter_from(
    d: &ConicData,
    (x, y): (f64, f64),
    on_path: bool,
    parameter: f64,
) -> f64 {
    let mut st = PathState::new();
    st.set_t(parameter);
    if on_path {
        st.set_coords(&Geom::Conic(*d), x, y);
    } else {
        st.set_coords_2d(x, y, 1.0);
    }
    super::conic_path::point_changed(d, &mut st);
    st.t
}

/// `PathNormalizer.infFunction`.
pub(crate) fn inf_function(t: f64) -> f64 {
    t / (1.0 - t.abs())
}

/// `PathNormalizer.inverseInfFunction`.
pub(crate) fn inverse_inf_function(z: f64) -> f64 {
    if z == f64::NEG_INFINITY {
        return -1.0 + OPEN_BORDER_OFFSET;
    }
    if z >= 0.0 {
        return z / (1.0 + z);
    }
    z / (1.0 - z)
}

/// `PathNormalizer.toParentPathParameter`.
pub(crate) fn to_parent(parameter: f64, min: f64, max: f64) -> f64 {
    let mut tn = parameter;
    // for points as paths (min = max = 0)
    if min == max {
        return min;
    }
    // NaN stays NaN, as in the upstream if-chain
    tn = tn.clamp(0.0, 1.0);
    if min == f64::NEG_INFINITY {
        if max == f64::INFINITY {
            return inf_function(2.0 * tn - 1.0);
        }
        return max + inf_function(tn - 1.0);
    }
    if max == f64::INFINITY {
        return min + inf_function(tn);
    }
    (1.0 - tn) * min + tn * max
}

/// `PathNormalizer.toNormalizedPathParameter`.
pub(crate) fn to_normalized(p: f64, min: f64, max: f64) -> f64 {
    let mut t = p;
    if min == max {
        return 0.0;
    }
    if t < min {
        t = min;
    } else if t > max {
        t = max;
    }
    if min == f64::NEG_INFINITY {
        if max == f64::INFINITY {
            if t == f64::NEG_INFINITY {
                return 0.0;
            } else if t == f64::INFINITY {
                return 1.0;
            }
            return 0.5 + 0.5 * inverse_inf_function(t);
        }
        if t == f64::NEG_INFINITY {
            return 0.0;
        }
        return 1.0 + inverse_inf_function(t - max);
    }
    if max == f64::INFINITY {
        return inverse_inf_function(t - min);
    }
    (t - min) / (max - min)
}

/// A path as the path code reads it, taken from the construction for one
/// update.
// a conic is read for one update on the stack; boxing it would allocate on
// every recomputation of a point on a path
#[allow(clippy::large_enum_variant)]
pub(crate) enum Geom<'a> {
    /// The path is undefined (`input[0].isDefined()` is false).
    Undefined,
    /// A `GeoLine` with its raw coefficients and its start point, in
    /// homogeneous coordinates, if the algorithm that made it sets one.
    Line {
        g: (f64, f64, f64),
        start: Option<(f64, f64, f64)>,
    },
    Ray {
        g: (f64, f64, f64),
        start: (f64, f64),
    },
    Segment(Seg),
    Conic(ConicData),
    /// A polygon with `n` defined vertices, read from the construction.
    Polygon {
        vertices: super::polygon::Vertices<'a>,
    },
    PolyLine {
        vertices: super::polygon::Vertices<'a>,
    },
    /// An arc or sector (`GeoConicPart`) with its record.
    Arc(ArcData),
    Function {
        c: &'a Construction,
        id: Id,
    },
    /// Graph and curve expressions in a saved start point are local
    /// to one evaluation. Only the path parameter survives an edit.
    Interval {
        c: &'a Construction,
        function: &'a crate::expr::Entry,
        start: f64,
        end: f64,
    },
    Parametric {
        c: &'a Construction,
        coordinates: &'a [crate::expr::Entry; 2],
        start: f64,
        end: f64,
    },
    ListFunction {
        c: &'a Construction,
        list: List<'a>,
        index: usize,
    },
    Curve {
        c: &'a Construction,
        id: Id,
        start: f64,
        end: f64,
    },
    ListCurve {
        c: &'a Construction,
        list: List<'a>,
        index: usize,
        range: (f64, f64),
    },
    /// A locus (`GeoLocus`) with its points; `slider` for a locus of a
    /// slider (`AlgoLocusSliderInterface`).
    Locus {
        points: &'a [crate::kernel::locus::LocusPoint],
        slider: bool,
    },
    /// A compound path. The depth also bounds chains of lists built by edits
    /// or by separate commands, which can exceed the parser's depth limit.
    List {
        c: &'a Construction,
        list: List<'a>,
        depth: u32,
        order: Option<&'a list_order::Order>,
    },
    /// An implicit curve (`GeoImplicitCurve`): its traced locus, on which a
    /// point is placed and then polished onto the curve.
    Implicit {
        c: &'a Construction,
        id: Id,
        points: std::sync::Arc<[crate::kernel::locus::LocusPoint]>,
        window: super::implicit::quadtree::Window,
    },
}

/// A `GeoSegment`: its line through the start and end point
/// (`GeoVec3D.lineThroughPoints`) and whether its length is zero
/// (`GeoSegment.calcLength`).
#[derive(Clone, Copy)]
pub(crate) struct Seg {
    g: (f64, f64, f64),
    start: (f64, f64),
    end: (f64, f64),
    zero_length: bool,
}

impl Seg {
    fn new(start: (f64, f64), end: (f64, f64)) -> Self {
        let length = my_length(end.0 - start.0, end.1 - start.1);
        Seg {
            g: join(start, end),
            start,
            end,
            zero_length: length == 0.0 || is_zero(length),
        }
    }

    /// `GeoSegment.pointChanged`.
    fn point_changed(&self, p: &mut PathState) {
        // special case: segment of length 0
        if self.zero_length {
            p.set_coords_2d(self.start.0, self.start.1, 1.0);
            if !(p.t >= 0.0 && p.t <= 1.0) {
                p.t = 0.0;
            }
            return;
        }
        line_point_changed(self.g, Some((self.start.0, self.start.1, 1.0)), p);
        // keep the point on the segment: 0 <= t <= 1
        if p.t < 0.0 {
            p.set_coords_2d(self.start.0, self.start.1, 1.0);
            p.t = 0.0;
        } else if p.t > 1.0 {
            p.set_coords_2d(self.end.0, self.end.1, 1.0);
            p.t = 1.0;
        }
    }

    /// `GeoSegment.pathChanged`.
    fn path_changed(&self, p: &mut PathState) {
        if self.zero_length {
            p.set_coords_2d(self.start.0, self.start.1, 1.0);
            if !(p.t >= 0.0 && p.t <= 1.0) {
                p.t = 0.0;
            }
            return;
        }
        p.t = p.t.clamp(0.0, 1.0);
        let (x, y) = self.point_at(p.t);
        p.set_coords_2d(x, y, 1.0);
    }

    /// `GeoSegment.getPointX` and `getPointY`.
    fn point_at(&self, t: f64) -> (f64, f64) {
        (self.start.0 + t * self.g.1, self.start.1 - t * self.g.0)
    }
}

/// `GeoLine.doPointChanged` (`projectCoordsAndComputePathParam`): projects
/// the point onto the line and sets its parameter from the start point, or
/// from the foot of the perpendicular from the origin when there is none.
pub(crate) fn line_point_changed(
    (x, y, z): (f64, f64, f64),
    start: Option<(f64, f64, f64)>,
    p: &mut PathState,
) {
    let mut px = p.x / p.z;
    let mut py = p.y / p.z;
    // parameter of the projection on the perpendicular line
    let t = -(z + x * px + y * py) / (x * x + y * y);
    if x == 0.0 && px.is_infinite() && py.is_finite() {
        py = -z / y;
    } else if y == 0.0 && py.is_infinite() && px.is_finite() {
        px = -z / x;
    } else {
        px += t * x;
        py += t * y;
    }
    p.set_coords_2d(px, py, 1.0);
    let (spx, spy, spz) = match start {
        Some(s) => s,
        None => {
            let (mut spx, mut spy) = (0.0, 0.0);
            if x != 0.0 && y != 0.0 {
                spx = -z * x / (x * x + y * y);
                spy = -z * y / (x * x + y * y);
            } else if x != 0.0 {
                spx = -z / x;
            } else if y != 0.0 {
                spy = -z / y;
            }
            (spx, spy, 1.0)
        }
    };
    p.t = if x.abs() <= y.abs() {
        (spz * px - spx) / (y * spz)
    } else {
        (spy - spz * py) / (x * spz)
    };
}

/// Project a finite point onto the carrier and read the limited path's parameter.
pub(super) fn line_parameter_at(g: (f64, f64, f64), start: (f64, f64), point: (f64, f64)) -> f64 {
    let mut state = PathState::new();
    state.set_coords_2d(point.0, point.1, 1.0);
    line_point_changed(g, Some((start.0, start.1, 1.0)), &mut state);
    state.parameter()
}

/// `GeoLine.pathChanged(Coords, PathParameter)`.
pub(crate) fn line_path_changed(
    (x, y, z): (f64, f64, f64),
    start: Option<(f64, f64, f64)>,
    p: &mut PathState,
) {
    // if t is infinite and x or y is 0, avoid 0 * inf
    let dx = if y == 0.0 { 0.0 } else { p.t * y };
    let dy = if x == 0.0 { 0.0 } else { -p.t * x };
    if dx.is_infinite() && dy.is_infinite() {
        let sgn = if p.t > 0.0 { 1.0 } else { -1.0 };
        p.set_coords_2d(sgn * y, -sgn * x, 0.0);
    } else if let Some((sx, sy, sz)) = start {
        // `GeoPoint.inhomX`
        let (ix, iy) = if sz == 1.0 {
            (sx, sy)
        } else {
            (sx / sz, sy / sz)
        };
        p.set_coords_2d(ix + dx, iy + dy, 1.0);
    } else {
        let (mut ix, mut iy) = (0.0, 0.0);
        if x != 0.0 && y != 0.0 {
            ix = -z * x / (x * x + y * y);
            iy = -z * y / (x * x + y * y);
        } else if x != 0.0 {
            ix = -z / x;
        } else if y != 0.0 {
            iy = -z / y;
        }
        p.set_coords_2d(ix + dx, iy + dy, 1.0);
    }
}

impl Geom<'_> {
    /// `isDefined` of the path. An arc whose value is not finite (two rays,
    /// a sector of a degenerate conic) is defined, as `GeoConicPart.isDefined`
    /// says.
    pub(crate) fn is_defined(&self) -> bool {
        match self {
            Geom::Undefined => false,
            Geom::Arc(a) => a.defined,
            Geom::Parametric { start, end, .. } => start <= end,
            // a conic that is undefined still carries its record, which a
            // move of a point on it projects onto (`Geom::Conic` below)
            Geom::Conic(d) => d.defined,
            _ => true,
        }
    }

    /// `Path.getMinParameter` and `Path.getMaxParameter`.
    pub(crate) fn range(&self) -> (f64, f64) {
        match self {
            Geom::Undefined => (0.0, 0.0),
            Geom::Line { .. } => (f64::NEG_INFINITY, f64::INFINITY),
            Geom::Ray { .. } => (0.0, f64::INFINITY),
            Geom::Segment(_) => (0.0, 1.0),
            Geom::Conic(d) => super::conic_path::range(d),
            Geom::Polygon { vertices } => (0.0, vertices.len() as f64),
            Geom::PolyLine { vertices } => (0.0, vertices.len() as f64 - 1.0),
            Geom::Arc(a) => a.range(),
            // Function parameters are normalised within the current
            // graphics view. A Cartesian curve uses its entire interval.
            Geom::Interval { c, start, end, .. } => {
                let [min, max, ..] = c
                    .locus_view()
                    .unwrap_or(crate::kernel::locus::HEADLESS_VIEW);
                (start.max(min), end.min(max))
            }
            Geom::Parametric { start, end, .. } | Geom::Curve { start, end, .. } => (*start, *end),
            Geom::ListCurve { range, .. } => *range,
            Geom::Locus { points, .. } => (0.0, points.len() as f64 - 1.0),
            Geom::Implicit { points, .. } => (0.0, points.len() as f64 - 1.0),
            Geom::List { list, .. } => (0.0, list.len() as f64),
            Geom::ListFunction { c, .. } => {
                let [min, max, ..] = c
                    .locus_view()
                    .unwrap_or(crate::kernel::locus::HEADLESS_VIEW);
                (min, max)
            }
            Geom::Function { c, id } => {
                let [min, max, ..] = c
                    .locus_view()
                    .unwrap_or(crate::kernel::locus::HEADLESS_VIEW);
                c.chart(*id)
                    .and_then(|d| d.function_domain())
                    .map_or((min, max), |(a, b)| (a.max(min), b.min(max)))
            }
        }
    }

    /// `Path.pointChanged`: projects the point onto the path and sets its
    /// parameter.
    fn point_changed(&self, p: &mut PathState) {
        match self {
            // an undefined path gives NaN, and `setCoords` keeps the
            // parameter of before
            Geom::Undefined => p.set_coords_2d(f64::NAN, f64::NAN, f64::NAN),
            Geom::Line { g, start } => line_point_changed(*g, *start, p),
            Geom::Ray { g, start } => {
                line_point_changed(*g, Some((start.0, start.1, 1.0)), p);
                // keep the point on the ray: 0 <= t
                if p.t < 0.0 {
                    p.set_coords_2d(start.0, start.1, 1.0);
                    p.t = 0.0;
                }
            }
            Geom::Segment(s) => s.point_changed(p),
            Geom::Conic(d) => super::conic_path::point_changed(d, p),
            Geom::Polygon { vertices } => polygonal_point_changed(
                (0..vertices.len()).map(|i| vertex_or_nan(vertices.at(i))),
                true,
                p,
            ),
            Geom::PolyLine { vertices } => polygonal_point_changed(
                (0..vertices.len()).map(|i| vertex_or_nan(vertices.at(i))),
                false,
                p,
            ),
            Geom::Arc(a) => a.point_changed(p),
            Geom::Parametric {
                c,
                coordinates,
                start,
                end,
            } => {
                let (x, y) = (p.x / p.z, p.y / p.z);
                let sample = |t| {
                    (
                        crate::expr::sample_tree(c, &coordinates[0], t),
                        crate::expr::sample_tree(c, &coordinates[1], t),
                    )
                };
                let (px, py) = sample(p.t);
                let distance = (px - x).hypot(py - y);
                if !distance.is_finite() || distance >= crate::tol::MIN_PRECISION {
                    p.t = super::curve::closest_parameter(*start, *end, p.t, |t| {
                        let (px, py) = sample(t);
                        let (dx, dy) = (px - x, py - y);
                        dx * dx + dy * dy
                    });
                }
                self.path_changed(p);
            }
            Geom::Interval { c, function, .. } => {
                let (x, y) = (p.x / p.z, p.y / p.z);
                let work = crate::expr::IntersectionWork::new();
                p.t = work
                    .fraction_of(c, function)
                    .and_then(|fraction| closest_polynomial_x(&work, fraction, x, y))
                    .unwrap_or(x);
                self.path_changed(p);
            }
            Geom::Curve { c, id, .. } => {
                if let Some(curve) = super::curve::Cartesian::new(c, *id) {
                    curve_point_parameter(&curve, p);
                }
                self.path_changed(p);
            }
            &Geom::ListCurve {
                c,
                list,
                index,
                range,
            } => {
                if let Some(curve) = super::curve::Cartesian::list_image(c, list, index, range) {
                    curve_point_parameter(&curve, p);
                }
                self.path_changed(p);
            }
            Geom::Locus { points, .. } => locus_point_changed(points, p),
            Geom::Implicit { .. } => self.implicit_changed(p, true),
            &Geom::List {
                c,
                list,
                depth,
                order,
            } => {
                let deadline = carrier_deadline();
                with_work_deadline(deadline, || {
                    list_point_changed(c, list, p, depth, deadline, order)
                });
            }
            Geom::ListFunction { c, list, index } => {
                let (x, y) = (p.x / p.z, p.y / p.z);
                let work = crate::expr::IntersectionWork::new();
                p.t = list
                    .function_tree_at(*index)
                    .and_then(|entry| work.fraction_of(c, entry))
                    .and_then(|fraction| closest_polynomial_x(&work, fraction, x, y))
                    .unwrap_or(x);
                self.path_changed(p);
            }
            Geom::Function { c, id } => {
                let (x, y) = (p.x / p.z, p.y / p.z);
                if let Some(of_y) = crate::expr::inequality::line_inequality(c, *id) {
                    boolean_point_changed(c, *id, of_y, x, y, p);
                    return;
                }
                if let Some((a, b)) = c.chart(*id).and_then(|d| d.function_domain()) {
                    p.t = x.clamp(a, b);
                    self.path_changed(p);
                    return;
                }
                let at_x = c.function_value(*id, x).unwrap_or(f64::NAN);
                // A saved point is already on the graph up to rounding.
                // A drag off a polynomial graph uses the nearest point.
                p.t = if (at_x - y).abs() <= 4.0 * f64::EPSILON * at_x.abs().max(1.0) {
                    x
                } else {
                    closest_function_x(c, *id, x, y).unwrap_or(x)
                };
                self.path_changed(p);
            }
        }
    }

    /// `Path.pathChanged`: puts the point at its parameter.
    pub(crate) fn path_changed(&self, p: &mut PathState) {
        match self {
            &Geom::List {
                c,
                list,
                depth,
                order,
            } => {
                let deadline = carrier_deadline();
                with_work_deadline(deadline, || {
                    list_path_changed(c, list, p, depth, deadline, order)
                });
            }
            Geom::Implicit { .. } => self.implicit_changed(p, false),
            &Geom::Locus { points, slider } => {
                if slider {
                    locus_point_changed(points, p);
                } else {
                    locus_path_changed(points, p);
                }
            }
            Geom::Parametric {
                c,
                coordinates,
                start,
                end,
            } => {
                // GeoCurveCartesian checks the bounds in this order even
                // for an initially reversed interval. The parameter survives
                // until a later edit makes the curve defined.
                if p.t < *start {
                    p.t = *start;
                } else if p.t > *end {
                    p.t = *end;
                }
                let x = crate::expr::sample_tree(c, &coordinates[0], p.t);
                let y = crate::expr::sample_tree(c, &coordinates[1], p.t);
                p.set_coords_2d(x, y, 1.0);
            }
            Geom::Interval {
                c,
                function,
                start,
                end,
            } => {
                p.t = p.t.clamp(*start, *end);
                p.set_coords_2d(p.t, crate::expr::sample_tree(c, function, p.t), 1.0);
            }
            Geom::Curve { c, id, start, end } => {
                p.t = p.t.clamp(*start, *end);
                let (x, y) = c.curve_point(*id, p.t).unwrap_or((f64::NAN, f64::NAN));
                p.set_coords_2d(x, y, 1.0);
            }
            Geom::ListCurve {
                c,
                list,
                index,
                range: (start, end),
            } => {
                p.t = p.t.clamp(*start, *end);
                let (x, y) = list
                    .curve_sample_at(c, *index, p.t)
                    .unwrap_or((f64::NAN, f64::NAN));
                p.set_coords_2d(x, y, 1.0);
            }
            Geom::Function { c, id } => {
                if let Some(of_y) = crate::expr::inequality::line_inequality(c, *id) {
                    // `GeoFunction.pathChanged`: x from the parameter, the
                    // rest as `pointChanged`
                    boolean_point_changed(c, *id, of_y, p.t, p.y / p.z, p);
                    return;
                }
                if let Some((a, b)) = c.chart(*id).and_then(|d| d.function_domain()) {
                    p.t = p.t.clamp(a, b);
                } else {
                    p.t = crate::expr::graph_coordinate(c, *id, p.t);
                }
                p.set_coords_2d(p.t, c.function_value(*id, p.t).unwrap_or(f64::NAN), 1.0);
            }
            Geom::ListFunction { c, list, index } => {
                let y = list.function_sample_at(c, *index, p.t).unwrap_or(f64::NAN);
                p.set_coords_2d(p.t, y, 1.0);
            }
            Geom::Undefined => p.set_coords_2d(f64::NAN, f64::NAN, f64::NAN),
            Geom::Line { g, start } => line_path_changed(*g, *start, p),
            Geom::Ray { g, start } => {
                if p.t < 0.0 {
                    p.t = 0.0;
                }
                p.set_coords_2d(start.0 + p.t * g.1, start.1 - p.t * g.0, 1.0);
            }
            Geom::Segment(s) => s.path_changed(p),
            Geom::Conic(d) => super::conic_path::path_changed(d, p),
            Geom::Polygon { vertices } => {
                // `GeoPolygon.pathChanged`: the parameter runs from 0 to the
                // number of sides; its whole part is the side
                let n = vertices.len();
                let length = n as f64;
                p.t %= length;
                if p.t < 0.0 {
                    p.t += length;
                }
                let index = p.t.floor() as usize;
                let seg = Seg::new(
                    vertex_or_nan(vertices.at(index)),
                    vertex_or_nan(vertices.at((index + 1) % n)),
                );
                let (x, y) = seg.point_at(p.t - index as f64);
                p.set_coords_2d(x, y, 1.0);
            }
            Geom::PolyLine { vertices } => {
                // `GeoPolyLine.pathChanged`
                let n = vertices.len();
                if n == 1 {
                    let (x, y) = vertex_or_nan(vertices.at(0));
                    p.set_coords_2d(x, y, 1.0);
                    return;
                }
                let last = (n - 1) as f64;
                let index = if p.t == last {
                    n - 2
                } else {
                    p.t %= last;
                    if p.t < 0.0 {
                        p.t += last;
                    }
                    (p.t.floor() as usize).min(n - 2)
                };
                let seg = Seg::new(
                    vertex_or_nan(vertices.at(index)),
                    vertex_or_nan(vertices.at(index + 1)),
                );
                let (x, y) = seg.point_at(p.t - index as f64);
                p.set_coords_2d(x, y, 1.0);
            }
            Geom::Arc(a) => a.path_changed(p),
        }
    }
}

fn curve_point_parameter(curve: &super::curve::Cartesian<'_>, p: &mut PathState) {
    // Keep the current branch when its parameter already fits the point.
    let (x, y) = (p.x / p.z, p.y / p.z);
    let (px, py) = curve.value(p.t);
    let distance = (px - x).hypot(py - y);
    if !distance.is_finite() || distance >= crate::tol::MIN_PRECISION {
        p.t = curve.closest_from((x, y), p.t);
    }
}

impl Geom<'_> {
    /// `GeoImplicitCurve.locusPointChanged` and `locusPathChanged`: the point
    /// is put on the traced locus, then polished onto the curve; an empty
    /// locus leaves it as it is.
    fn implicit_changed(&self, p: &mut PathState, point: bool) {
        let Geom::Implicit {
            c,
            id,
            points,
            window,
        } = self
        else {
            return;
        };
        if points.is_empty() {
            return;
        }
        if point {
            locus_point_changed(points, p);
        } else {
            locus_path_changed(points, p);
        }
        if let Some(surface) = c.implicit_surface(*id) {
            let (x, y) =
                super::implicit::quadtree::polish(&surface, *window, (p.x / p.z, p.y / p.z));
            p.set_coords_2d(x, y, 1.0);
        }
    }
}

/// The point of a list element that is a path (`PathOrPoint`): `None` for
/// the elements that are not, `Some` (possibly undefined) for points.
fn list_point(e: crate::expr::Element<'_>) -> Option<(f64, f64)> {
    match e {
        crate::expr::Element::Value(Kind::Point, Value::Point { x, y }) => Some((x, y)),
        crate::expr::Element::Value(Kind::Point, _) => Some((f64::NAN, f64::NAN)),
        _ => None,
    }
}

/// The geometry an element contributes to a compound path.
pub(crate) fn list_element_path<'a>(
    c: &'a Construction,
    list: List<'a>,
    k: usize,
    element: Element<'a>,
    depth: u32,
    deadline: u64,
) -> Option<Geom<'a>> {
    match element {
        Element::List(nested) => Some(Geom::List {
            c,
            list: nested,
            depth: depth.checked_sub(1)?,
            order: list
                .object(k)
                .and_then(|id| c.list_paths.order(id, nested.len())),
        }),
        Element::Value(kind, value) if PATH.contains(&kind) || kind == Kind::Function => {
            if let Some(id) = list.object(k) {
                return Some(geom(c, id));
            }
            if let Some(arc) = list.part_at(c, k) {
                return Some(Geom::Arc(arc));
            }
            if let Some(conic) = list.conic_at(c, k) {
                return Some(Geom::Conic(conic));
            }
            match value {
                Value::Line { a, b, c } => Some(Geom::Line {
                    g: (a, b, c),
                    start: None,
                }),
                Value::Ray { x, y, a, b, c } => Some(Geom::Ray {
                    g: (a, b, c),
                    start: (x, y),
                }),
                Value::Segment { x1, y1, x2, y2 } => {
                    Some(Geom::Segment(Seg::new((x1, y1), (x2, y2))))
                }
                Value::Polygon { .. } | Value::PolyLine { .. } => {
                    let vertices = list.shape_vertices_at(c, k)?;
                    if !crate::expr::charge_carrier_units(deadline, vertices.len() as u64) {
                        return Some(Geom::Undefined);
                    }
                    Some(polygonal_geom(kind, vertices))
                }
                Value::Function => Some(Geom::ListFunction { c, list, index: k }),
                Value::Curve { start, end } if list.curve_image_at(k).is_some() => {
                    Some(Geom::ListCurve {
                        c,
                        list,
                        index: k,
                        range: (start, end),
                    })
                }
                Value::Undefined => Some(Geom::Undefined),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `GeoElement.distance(GeoPoint)`, used by `GeoList.getNearestPoint`.
fn element_distance(
    c: &Construction,
    list: List<'_>,
    k: usize,
    element: Element<'_>,
    p: (f64, f64),
    depth: u32,
    deadline: u64,
) -> f64 {
    match element {
        Element::Value(Kind::Point, Value::Point { x, y }) => my_length(x - p.0, y - p.1),
        Element::Value(Kind::Point, _) => f64::NAN,
        Element::List(nested) if depth > 0 => list_distance(c, nested, p, depth - 1, deadline),
        Element::Value(kind, value) => match list.object(k) {
            Some(id) => object_distance(c, id, kind, p, deadline),
            None if kind == Kind::Polygon => list
                .shape_vertices_at(c, k)
                .map_or(f64::INFINITY, |vertices| {
                    polygon_distance(vertices, p, deadline)
                }),
            None => match list_element_path(c, list, k, element, depth, deadline) {
                Some(g @ (Geom::Arc(_) | Geom::Conic(_))) => projection_distance(&g, p),
                Some(Geom::ListFunction { .. }) => {
                    (list.function_sample_at(c, k, p.0).unwrap_or(f64::NAN) - p.1).abs()
                }
                Some(Geom::ListCurve { range, .. }) => {
                    curve_distance(super::curve::Cartesian::list_image(c, list, k, range), p)
                }
                _ => value_distance(value, p),
            },
        },
        _ => f64::INFINITY,
    }
}

/// `GeoList.distance`: the least distance of its elements.
fn list_distance(
    c: &Construction,
    list: List<'_>,
    p: (f64, f64),
    depth: u32,
    deadline: u64,
) -> f64 {
    let mut best = f64::INFINITY;
    for (k, element) in list.iter().enumerate() {
        if !charge_carrier(deadline) {
            return f64::NAN;
        }
        let d = element_distance(c, list, k, element, p, depth, deadline);
        if d < best {
            best = d;
        }
    }
    best
}

fn projection_distance(path: &Geom<'_>, (x, y): (f64, f64)) -> f64 {
    if !path.is_defined() {
        return f64::NAN;
    }
    let mut st = PathState::new();
    st.set_coords_2d(x, y, 1.0);
    path.point_changed(&mut st);
    st.update_coords();
    let (qx, qy, qz) = st.coords();
    my_length(qx / qz - x, qy / qz - y)
}

fn line_distance((a, b, z): (f64, f64, f64), (x, y): (f64, f64)) -> f64 {
    ((a * x + b * y + z) / super::measure::my_length(a, b)).abs()
}

fn object_distance(c: &Construction, id: Id, kind: Kind, p: (f64, f64), deadline: u64) -> f64 {
    let (x, y) = p;
    match (kind, c.value(id)) {
        // `GeoRay` keeps `GeoLine.distance`: the distance to its whole line
        (Kind::Line, Value::Line { a, b, c: z }) | (Kind::Ray, Value::Ray { a, b, c: z, .. }) => {
            line_distance((a, b, z), p)
        }
        (Kind::Segment, Value::Segment { x1, y1, x2, y2 }) => {
            super::measure::point_segment_distance(p, x1, y1, x2, y2)
        }
        // `GeoPolygon.distance`: the nearest side
        (Kind::Polygon, Value::Polygon { .. }) => polygon_distance(c.vertices(id), p, deadline),
        // `GeoFunction.distance`: the vertical distance to the graph
        (Kind::Function, Value::Function) => {
            (c.function_value(id, x).unwrap_or(f64::NAN) - y).abs()
        }
        // `GeoCurveCartesian.distance`: from the closest parameter
        (Kind::Curve, Value::Curve { .. }) => {
            curve_distance(super::curve::Cartesian::new(c, id), p)
        }
        // `GeoConicND.distance`: to the point `pointChanged` puts it at
        (Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector, value) if value.is_defined() => {
            projection_distance(&geom(c, id), p)
        }
        (_, value) if !value.is_defined() => f64::NAN,
        _ => f64::INFINITY,
    }
}

fn curve_distance(curve: Option<super::curve::Cartesian<'_>>, (x, y): (f64, f64)) -> f64 {
    let Some(curve) = curve else { return f64::NAN };
    let t = curve.closest_from((x, y), 0.0);
    let (qx, qy) = curve.value(t);
    super::measure::my_length(qx - x, qy - y)
}

fn polygon_distance(vertices: super::polygon::Vertices<'_>, p: (f64, f64), deadline: u64) -> f64 {
    let mut vertices = vertices.map(vertex_or_nan);
    let Some(first) = vertices.next() else {
        return f64::INFINITY;
    };
    let mut a = first;
    let mut best = f64::INFINITY;
    for b in vertices.chain(std::iter::once(first)) {
        if !charge_carrier(deadline) {
            return f64::NAN;
        }
        best = best.min(super::measure::point_segment_distance(
            p, a.0, a.1, b.0, b.1,
        ));
        a = b;
    }
    best
}

fn value_distance(value: Value, p: (f64, f64)) -> f64 {
    match value {
        Value::Line { a, b, c } | Value::Ray { a, b, c, .. } => line_distance((a, b, c), p),
        Value::Segment { x1, y1, x2, y2 } => {
            super::measure::point_segment_distance(p, x1, y1, x2, y2)
        }
        Value::Undefined => f64::NAN,
        _ => f64::INFINITY,
    }
}

/// `GeoList.pointChanged`: the nearest element that is a path or a point
/// (`getNearestPoint`, the first of equal distances) places the point; the
/// parameter is its index plus the normalized parameter on it
/// (`STANDARD_PRECISION` on a point).
fn list_point_changed(
    c: &Construction,
    list: List<'_>,
    p: &mut PathState,
    depth: u32,
    deadline: u64,
    order: Option<&list_order::Order>,
) {
    p.update_coords();
    let (x, y) = (p.x / p.z, p.y / p.z);
    let mut best = None;
    let mut distance = f64::INFINITY;
    for (k, e) in list.iter().enumerate() {
        if !charge_carrier(deadline) {
            p.set_undefined();
            return;
        }
        let d = element_distance(c, list, k, e, (x, y), depth, deadline);
        if d < distance {
            distance = d;
            best = Some((k, e));
        }
    }
    if crate::expr::work_done() >= deadline {
        p.set_undefined();
        return;
    }
    let Some((k, e)) = best else {
        if p.is_defined() {
            p.set_undefined();
        }
        return;
    };
    if let Some(q) = list_point(e) {
        // `GeoPoint.pointChanged`
        p.set_coords_2d(q.0, q.1, 1.0);
        p.t = k as f64 + crate::tol::STANDARD_PRECISION;
        return;
    }
    let Some(path) = list_element_path(c, list, k, e, depth, deadline) else {
        return;
    };
    let ty = p.ty;
    path.point_changed(p);
    p.ty = ty;
    let (min, max) = path.range();
    let (index, forward) = order.map_or((k, true), |order| order.position(k));
    let t = to_normalized(p.t, min, max);
    p.t = if forward {
        index as f64 + t
    } else {
        index as f64 + 1.0 - t
    };
}

/// `GeoList.pathChanged`: the element at the parameter's index (rounded
/// for a list of points only, else its whole part) places the point at the
/// rest of the parameter.
fn list_path_changed(
    c: &Construction,
    list: List<'_>,
    p: &mut PathState,
    depth: u32,
    deadline: u64,
    order: Option<&list_order::Order>,
) {
    let size = list.len();
    if size == 0 {
        p.set_undefined();
        return;
    }
    let mut points_only = true;
    for element in list.iter() {
        if !charge_carrier(deadline) {
            p.set_undefined();
            return;
        }
        if !matches!(element, Element::Value(Kind::Point, _)) {
            points_only = false;
            break;
        }
    }
    let t = p.t;
    let rounded = if points_only { t.round() } else { t.floor() };
    // `(int)` of the rounded parameter, then `Math.min(.., size - 1)`
    let n = if t < 0.0 {
        0
    } else {
        (rounded as i32).clamp(0, size as i32 - 1) as usize
    };
    let (index, forward) = order.map_or((n, true), |order| order.member(n));
    let Some(e) = list.get(index) else {
        return;
    };
    if let Some(q) = list_point(e) {
        p.set_coords_2d(q.0, q.1, 1.0);
        p.t = n as f64;
        return;
    }
    // an element that is no path leaves the point as it is
    let Some(path) = list_element_path(c, list, index, e, depth, deadline) else {
        return;
    };
    let ty = p.ty;
    // a conic or a part of one is given its own type (`GeoQuadricND`)
    match &path {
        Geom::Conic(d) => p.set_type(super::conic_path::type_number(d.ty)),
        Geom::Arc(a) => p.set_type(super::conic_path::type_number(a.conic.ty)),
        _ => {}
    }
    let (min, max) = path.range();
    let fraction = if forward {
        t - n as f64
    } else {
        n as f64 - t + 1.0
    };
    p.t = to_parent(fraction, min, max);
    path.path_changed(p);
    let fraction = to_normalized(p.t, min, max);
    p.t = n as f64 + if forward { fraction } else { 1.0 - fraction };
    p.ty = ty;
}

/// `AlgoDistancePointObject.closestValPoly`: minimize the squared distance
/// by solving `(t - x) + (f(t) - y) f'(t) = 0`.
fn closest_function_x(c: &Construction, id: Id, x: f64, y: f64) -> Option<f64> {
    let work = crate::expr::IntersectionWork::new();
    closest_polynomial_x(&work, work.fraction(c, id)?, x, y)
}

pub(super) fn closest_polynomial_x(
    work: &crate::expr::IntersectionWork,
    (mut coefficients, denominator): (Vec<f64>, Vec<f64>),
    x: f64,
    y: f64,
) -> Option<f64> {
    let &[scale] = denominator.as_slice() else {
        return None;
    };
    if scale == 0.0 || !work.charge((coefficients.len() * coefficients.len()) as u64) {
        return None;
    }
    for coefficient in &mut coefficients {
        *coefficient /= scale;
    }
    // Build the polynomial in the same order as closestValPoly. In
    // particular, avoid cancelling the linear term in a different order.
    let mut stationary = vec![0.0; 2 * coefficients.len().saturating_sub(1).max(1)];
    for (i, &v) in coefficients.iter().enumerate() {
        for (degree, &coefficient) in coefficients.iter().enumerate().skip(1) {
            stationary[i + degree - 1] += 2. * v * (degree as f64 * coefficient);
        }
    }
    for (degree, &coefficient) in coefficients.iter().enumerate().skip(1) {
        stationary[degree - 1] -= 2. * y * (degree as f64 * coefficient);
    }
    stationary[1] += 2.;
    stationary[0] -= 2. * x;
    // EquationSolver returns its quadratic and cubic roots in solver
    // order. Equal distances keep the first one, e.g. the positive
    // solution for x² seen from a point on the vertical axis.
    let roots = if stationary.len() <= 4 {
        if !work.charge(2 * stationary.len() as u64) || stationary.iter().any(|a| !a.is_finite()) {
            return None;
        }
        let mut input = [0.; 5];
        input[..stationary.len()].copy_from_slice(&stationary);
        let (values, n) = super::intersect::polynomial_roots(input);
        values[..n].to_vec()
    } else {
        super::intersect::conics::graph_roots(&stationary, &|units| work.charge(units))
    };
    let mut closest = None;
    let mut best = f64::INFINITY;
    for t in roots {
        let value = coefficients.iter().rev().fold(0.0, |v, &a| v * t + a);
        let distance = (x - t).powi(2) + (y - value).powi(2);
        if distance + STANDARD_PRECISION < best {
            best = distance;
            closest = Some(t);
        }
    }
    closest
}

/// `GeoLocus.pointChanged`: the closest point of the closest drawn piece
/// (`getClosestLine`, `getClosestPoint`), with the index of its first point
/// plus the parameter on it as the path parameter.
fn locus_point_changed(points: &[crate::kernel::locus::LocusPoint], p: &mut PathState) {
    let (px, py) = (p.x / p.z, p.y / p.z);
    // `GeoSegment.setCoords(MyPoint, MyPoint)` and `getParameter`
    let parameter = |a: &crate::kernel::locus::LocusPoint, b: &crate::kernel::locus::LocusPoint| {
        let (x, y, z) = (a.y - b.y, b.x - a.x, a.x * b.y - a.y * b.x);
        let t = -(z + x * px + y * py) / (x * x + y * y);
        let (fx, fy) = (px + t * x, py + t * y);
        let param = if x.abs() <= y.abs() {
            (fx - a.x) / y
        } else {
            (a.y - fy) / x
        };
        (param, (x, y, z))
    };
    let mut best = None;
    let mut best_distance = f64::MAX;
    for (i, pair) in points.windows(2).enumerate() {
        let (a, b) = (&pair[0], &pair[1]);
        if !b.line_to {
            continue;
        }
        // `GeoSegment.distance(x, y)`
        let (t, (x, y, z)) = parameter(a, b);
        let distance = if t < 0.0 {
            super::conic_nd::my_length(px - a.x, py - a.y)
        } else if t > 1.0 {
            super::conic_nd::my_length(px - b.x, py - b.y)
        } else {
            ((x * px + y * py + z) / super::conic_nd::my_length(x, y)).abs()
        };
        if distance < best_distance {
            best_distance = distance;
            best = Some(i);
        }
    }
    let Some(i) = best else {
        return;
    };
    let (a, b) = (&points[i], &points[i + 1]);
    let t = parameter(a, b).0.clamp(0.0, 1.0);
    p.set_coords_2d((1.0 - t) * a.x + t * b.x, (1.0 - t) * a.y + t * b.y, 1.0);
    p.t = i as f64 + t;
}

/// `GeoLocusND.pathChanged`: the same piece and the same proportion along
/// it.
fn locus_path_changed(points: &[crate::kernel::locus::LocusPoint], p: &mut PathState) {
    let len = points.len();
    if len == 0 {
        p.set_coords_2d(f64::NAN, f64::NAN, f64::NAN);
        return;
    }
    if len == 1 {
        p.set_coords_2d(points[0].x, points[0].y, 1.0);
        return;
    }
    let floor = p.t.floor();
    let t = p.t - floor;
    // `(int) Math.floor(pp.t)`: `as` saturates and maps NaN to 0, as Java
    let mut n = i64::from(floor as i32);
    if n >= len as i64 || n < 0 {
        n = if n < 0 { 0 } else { len as i64 - 1 };
    }
    let n = n as usize;
    let (a, b) = (&points[n], &points[(n + 1) % len]);
    p.set_coords_2d((1.0 - t) * a.x + t * b.x, (1.0 - t) * a.y + t * b.y, 1.0);
}

fn polygonal_geom(kind: Kind, vertices: super::polygon::Vertices<'_>) -> Geom<'_> {
    let count = vertices.len();
    if count == 0 || !(0..count).all(|i| vertices.at(i).is_some()) {
        Geom::Undefined
    } else if kind == Kind::Polygon {
        Geom::Polygon { vertices }
    } else {
        Geom::PolyLine { vertices }
    }
}

/// `GeoPoint.pointChanged(GeoPolygon)` and `GeoPolyLine.pointChanged`: the
/// closest point on any side, where side `i` runs from vertex `i` to vertex
/// `i + 1` (and the last side of a polygon back to vertex 0). One path
/// parameter is threaded through the sides, as there: a side of length 0
/// keeps the parameter the previous side left when it lies in `[0, 1]`.
fn vertex_or_nan(vertex: Option<(f64, f64)>) -> (f64, f64) {
    vertex.unwrap_or((f64::NAN, f64::NAN))
}

fn polygonal_point_changed(
    vertices: impl Iterator<Item = (f64, f64)>,
    closed: bool,
    p: &mut PathState,
) {
    let qx = p.x / p.z;
    let qy = p.y / p.z;
    let mut best = Best {
        min_dist: f64::INFINITY,
        res: (0.0, 0.0, 0.0, 0.0),
    };
    let mut first = (f64::NAN, f64::NAN);
    let mut prev = (f64::NAN, f64::NAN);
    let mut n = 0;
    for (k, v) in vertices.enumerate() {
        n = k + 1;
        if k == 0 {
            first = v;
        } else {
            best.side(k - 1, prev, v, (qx, qy), p);
        }
        prev = v;
    }
    if closed && n > 0 {
        best.side(n - 1, prev, first, (qx, qy), p);
    }
    let (x, y, z, t) = best.res;
    p.set_coords_2d(x, y, z);
    p.t = t;
}

/// The closest point found so far by [`polygonal_point_changed`].
struct Best {
    min_dist: f64,
    res: (f64, f64, f64, f64),
}

impl Best {
    fn side(&mut self, i: usize, a: (f64, f64), b: (f64, f64), q: (f64, f64), p: &mut PathState) {
        p.set_coords_2d(q.0, q.1, 1.0);
        Seg::new(a, b).point_changed(p);
        let x1 = p.x / p.z - q.0;
        let y1 = p.y / p.z - q.1;
        let dist = x1 * x1 + y1 * y1;
        if dist < self.min_dist {
            self.min_dist = dist;
            self.res = (p.x, p.y, p.z, i as f64 + p.t);
        }
    }
}

/// The start point of a line, in homogeneous coordinates, as the algorithm
/// that made it sets it with `GeoLine.setStartPoint`; `None` for a line
/// without one. A start point that is undefined now has NaN coordinates.
fn defined_line_start(c: &Construction, line: Id) -> Option<(f64, f64, f64)> {
    use super::conic_parts::ConicPartDef;
    use super::lines::LineDef;
    use super::vector::VectorDef;
    const NAN: (f64, f64, f64) = (f64::NAN, f64::NAN, f64::NAN);
    let hom = |p: Option<(f64, f64)>| p.map_or(NAN, |(x, y)| (x, y, 1.0));
    // `AlgoLineBisector` and `AlgoLineBisectorSegment`: the midpoint
    // `(A + B, 2)`
    let mid = |a: Option<(f64, f64)>, b: Option<(f64, f64)>| match (a, b) {
        (Some(a), Some(b)) => (a.0 + b.0, a.1 + b.1, 2.0),
        _ => NAN,
    };
    Some(match c.def(line) {
        Def::Line(p, _)
        | Def::Perpendicular { through: p, .. }
        | Def::Parallel { through: p, .. }
        | Def::Vector(VectorDef::LineVector(p, _) | VectorDef::OrthoLineVector(p, _))
        | Def::Lines(
            LineDef::AngleBisectorPoints { vertex: p, .. }
            | LineDef::TangentPoint { point: p, .. }
            | LineDef::ThroughRay { point: p, .. }
            | LineDef::NormalToConic { point: p, .. },
        )
        | Def::ConicPart(ConicPartDef::TangentPoint { point: p, .. }) => hom(c.point(p)),
        Def::Lines(LineDef::BisectorPoints(a, b)) => mid(c.point(a), c.point(b)),
        Def::Lines(LineDef::BisectorSegment(s)) => match c.value(s) {
            Value::Segment { x1, y1, x2, y2 } => mid(Some((x1, y1)), Some((x2, y2))),
            _ => NAN,
        },
        // `AlgoAngularBisectorLines`: the intersection `g x h`
        Def::Lines(LineDef::AngleBisectorLines { g, h, .. }) => {
            match (c.raw_carrier(g), c.raw_carrier(h)) {
                (Some(g), Some(h)) => (
                    g.1 * h.2 - g.2 * h.1,
                    g.2 * h.0 - g.0 * h.2,
                    g.0 * h.1 - g.1 * h.0,
                ),
                _ => NAN,
            }
        }
        // `AlgoTangentLine`: the point where the tangent touches
        Def::Lines(d @ LineDef::TangentLine { circle, .. }) => {
            hom(super::lines::tangent_point_on(c, d, circle).flatten())
        }
        Def::Lines(LineDef::TangentCurvePoint { point, curve }) => {
            hom(super::lines::curve_tangent_contact(c, point, curve))
        }
        Def::ConicPart(d @ ConicPartDef::TangentLine { conic, .. }) => {
            hom(super::conic_parts::tangent_point_on(c, d, conic).flatten())
        }
        // AlgoAxes.java and AlgoAxis.java set the start from the kept midpoint.
        Def::ConicPart(ConicPartDef::Axis { conic, .. }) => {
            hom(super::conic_parts::conic_reader_fields(c, conic)
                .map(|d| (d.midpoint[0], d.midpoint[1])))
        }
        Def::ConicPart(ConicPartDef::Asymptote { conic, .. }) => {
            hom(super::conic_object(c, conic).map(|d| (d.midpoint[0], d.midpoint[1])))
        }
        _ => return None,
    })
}

fn line_start(c: &Construction, line: Id) -> Option<(f64, f64, f64)> {
    defined_line_start(c, line).or_else(|| {
        let &(x, y, _, _) = c.frozen_line_starts.get(&line)?;
        Some((x, y, 1.0))
    })
}

/// `GeoLine.PathMoverLine.init` installs the foot from the origin once,
/// on the actual line. Later moves of the line leave this point in place.
/// `owner` is the locus whose computation installed it.
pub(crate) fn freeze_line_start(c: &mut Construction, path: Id, owner: Id) {
    if let Geom::Line {
        g: (a, b, z),
        start: None,
    } = geom(c, path)
    {
        let norm = a * a + b * b;
        let order = c.frozen_line_starts.len();
        c.frozen_line_starts
            .insert(path, (-z * a / norm, -z * b / norm, order, Some(owner)));
    }
}

impl Construction {
    /// The start point of the line `line` (`GeoLine.getStartPoint`), the
    /// one an algorithm gave it or a locus froze on it.
    pub fn line_start_point(&self, line: Id) -> Option<(f64, f64)> {
        let (x, y, z) = line_start(self, line)?;
        Some((x / z, y / z))
    }

    /// The start points a locus froze on lines without one, as
    /// `(label, x, y, owner)` in the order they were frozen: the state of the
    /// lines that a rebuild can carry over (GeoGebra keeps the installed
    /// start when the locus is deleted). `owner` is the label of the locus
    /// that installed it, so a rebuild that drops that locus entry knows
    /// which starts it has to place itself.
    pub fn frozen_line_starts(&self) -> Vec<(String, f64, f64, String)> {
        let mut starts: Vec<(usize, String, f64, f64, String)> = self
            .frozen_line_starts
            .iter()
            .map(|(&id, &(x, y, order, owner))| {
                let owner = owner
                    .filter(|&o| o.index() < self.len())
                    .map(|o| self.label(o).to_owned())
                    .unwrap_or_default();
                (order, self.label(id).to_owned(), x, y, owner)
            })
            .collect();
        starts.sort_by_key(|&(order, ..)| order);
        starts
            .into_iter()
            .map(|(_, label, x, y, owner)| (label, x, y, owner))
            .collect()
    }

    /// Freezes `(x, y)` as the start point of the line `label`, when it is a
    /// line that no algorithm gave a start point: [`Self::frozen_line_starts`]
    /// read it back bit for bit (without an owner: the entry that froze it
    /// is gone when a rebuild installs one). Returns whether it was
    /// installed.
    pub fn set_frozen_line_start(&mut self, label: &str, x: f64, y: f64) -> bool {
        let Some(id) = self.id(label) else {
            return false;
        };
        if self.kind(id) != Kind::Line || defined_line_start(self, id).is_some() {
            return false;
        }
        let order = self.frozen_line_starts.len();
        self.frozen_line_starts.insert(id, (x, y, order, None));
        true
    }
}

/// A one-variable GeoFunction is a path, including a Boolean inequality.
pub fn function_is_path(c: &Construction, id: Id) -> bool {
    crate::expr::function_signature(c, id).is_some()
}

/// Whether `Point(id)` of the list `id` is a point on it (`GeoList` as a
/// path) rather than the point of a coordinate list (`AlgoPointsFromList`).
pub fn list_is_path(c: &Construction, id: Id) -> bool {
    c.kind(id) == Kind::List && crate::expr::coordinate_rows(c, id).is_none()
}

/// The path `path` as the path code reads it now.
pub(crate) fn geom(c: &Construction, path: Id) -> Geom<'_> {
    // an arc is read as it is even when undefined: `setCoords` still asks
    // it to place the point (see `Geom::is_defined`)
    if let Some(a) = c.arc(path) {
        return Geom::Arc(a);
    }
    // a general conic keeps the parts of its last defined state when its
    // classification fails (`classifyConic` returns before it rewrites
    // them), so a point moved on an undefined one is still projected onto
    // that record (`GeoPoint.setCoords` asks `pointChanged` whatever the
    // path's state); only the update of a point on it sees it undefined
    // (`AlgoPointOnPath` checks `isDefined`, [`Geom::is_defined`])
    if c.kind(path) == Kind::Conic {
        if let Some(d) = c.conic(path) {
            return Geom::Conic(d);
        }
        return Geom::Undefined;
    }
    let value = c.value(path);
    if !value.is_defined() {
        return Geom::Undefined;
    }
    match (c.kind(path), value) {
        (_, Value::Line { a, b, c: z }) => Geom::Line {
            g: (a, b, z),
            start: line_start(c, path),
        },
        (_, Value::Ray { x, y, a, b, c: z }) => Geom::Ray {
            g: (a, b, z),
            start: (x, y),
        },
        (_, Value::Segment { x1, y1, x2, y2 }) => Geom::Segment(Seg::new((x1, y1), (x2, y2))),
        (_, Value::Vector { x, y }) => {
            let mut work = super::vector::START_WORK;
            match super::vector::start_with_work(c, path, &mut work) {
                Some((sx, sy)) => Geom::Segment(Seg::new((sx, sy), (sx + x, sy + y))),
                None => Geom::Undefined,
            }
        }
        (Kind::Circle, _) => match c.conic(path) {
            Some(d) if d.defined => Geom::Conic(d),
            _ => Geom::Undefined,
        },
        (kind @ (Kind::Polygon | Kind::PolyLine), _) => polygonal_geom(kind, c.vertices(path)),
        (Kind::Function, Value::Function) if function_is_path(c, path) => {
            Geom::Function { c, id: path }
        }
        (Kind::Curve, Value::Curve { start, end }) => Geom::Curve {
            c,
            id: path,
            start,
            end,
        },
        (Kind::List, _) => match c.elements(path) {
            Some(list) => Geom::List {
                c,
                list,
                depth: crate::expr::MAX_DEPTH,
                order: c.list_paths.order(path, list.len()),
            },
            None => Geom::Undefined,
        },
        (Kind::ImplicitCurve, _) => match c.implicit_path(path) {
            Some((points, window)) => Geom::Implicit {
                c,
                id: path,
                points,
                window,
            },
            None => Geom::Undefined,
        },
        (Kind::Locus, _) => match c.locus(path) {
            Some(d) if d.defined => Geom::Locus {
                points: &d.points,
                slider: matches!(
                    c.def(path),
                    Def::Locus(crate::kernel::locus::LocusDef::Slider { .. })
                ),
            },
            _ => Geom::Undefined,
        },
        _ => Geom::Undefined,
    }
}

/// Projection used when a command copies a point onto a path.
pub(crate) fn project(c: &Construction, id: Id, (x, y): (f64, f64)) -> Option<Value> {
    let path = geom(c, id);
    if !path.is_defined() {
        return None;
    }
    project_on(&path, (x, y), 0.0).value()
}

/// AlgoClosestPoint copies the input to an existing point on the path.
/// A parametric curve tries the previous parameter as an extra seed.
pub(crate) fn project_on(path: &Geom<'_>, (x, y): (f64, f64), seed: f64) -> PathState {
    let mut state = PathState::new();
    state.t = seed;
    state.set_coords(path, x, y);
    path.point_changed(&mut state);
    state.update_coords();
    state
}

/// Projects the copied coordinates, including division by a projective weight.
pub(crate) fn project_conic(conic: ConicData, (x, y): (f64, f64)) -> Option<Value> {
    let mut state = PathState::new();
    state.set_coords_2d(x, y, 1.0);
    super::conic_path::point_changed(&conic, &mut state);
    state.update_coords();
    state.value()
}

/// `AlgoPointOnPath.compute`: a parameter given as a number is put on the
/// path first; then the point follows the path, or becomes undefined with
/// it.
fn follow(c: &Construction, path: &Geom<'_>, param: Option<Id>, st: &mut PathState) {
    follow_value(
        c,
        path,
        param.map(|id| c.number(id).unwrap_or(f64::NAN)),
        st,
    )
}

fn follow_value(c: &Construction, path: &Geom<'_>, param: Option<f64>, st: &mut PathState) {
    if let Some(value) = param {
        let (min, max) = path.range();
        st.set_t(to_parent(value, min, max));
    }
    if !path.is_defined() {
        st.set_undefined();
    } else if c.project_constrained_points() && st.is_defined() {
        // `Kernel.usePathAndRegionParameters`: only a defined point has
        // coordinates that can be projected onto the changed path.
        path.point_changed(st);
        st.update_coords();
    } else {
        if matches!(path, Geom::Function { .. } | Geom::Interval { .. }) {
            // `GeoFunction.pathChanged` puts the parameter in as the point's
            // x and reads the point back over its own coordinates: when they
            // are undefined (the last update gave no y), a point that can
            // move comes back at x = 0 (TRAC-3494).
            let (x, y) = (st.t / st.z, st.y / st.z);
            if x.is_nan() || y.is_nan() {
                st.put_t(if param.is_none() { 0.0 } else { x });
            } else {
                st.put_t(x);
            }
        }
        path.path_changed(st);
        st.update_coords();
    }
}

impl PathDef {
    /// The path and the parameter object of a point on a path.
    fn path_and_param(self) -> Option<(Id, Option<Id>)> {
        match self {
            PathDef::On { path } => Some((path, None)),
            PathDef::OnParam { path, param } => Some((path, Some(param))),
            PathDef::Parameter { .. }
            | PathDef::InRegion { .. }
            | PathDef::FixedEndpoint { .. }
            | PathDef::RigidEndpoint { .. }
            | PathDef::RigidCopyEndpoint { .. } => None,
        }
    }

    /// Whether this defines a point on a path, which has a [`PathState`].
    pub(crate) fn has_state(self) -> bool {
        !matches!(self, PathDef::Parameter { .. })
    }

    /// The state of a new point (`AlgoDispatcher.point` with a path): placed
    /// at `(0, 0)`, then `(1, 0)` if that is undefined. GeoGebra then tries
    /// a random point; this kernel does not (see `DIFFERENCES.md`).
    pub(crate) fn create(self, c: &Construction) -> PathState {
        let mut st = PathState::new();
        match self {
            PathDef::InRegion { region } => {
                st.place_in_region(c, region, (0.0, 0.0));
                if st.region == RegionState::PartEdge {
                    let p = (st.x, st.y);
                    st.place_in_region(c, region, p);
                }
                return st;
            }
            PathDef::RigidEndpoint {
                anchor,
                radius,
                bearing,
            } => {
                st.set_t(bearing);
                follow(
                    c,
                    &fixed_circle(c, anchor, Count::Literal(radius)),
                    None,
                    &mut st,
                );
                st.temp_t = st.t;
                st.temp_ty = st.ty;
                return st;
            }
            PathDef::RigidCopyEndpoint {
                poly,
                anchor,
                bearing,
            } => {
                // placed at the bearing of the source's first side
                let circle = copy_circle(c, poly, anchor);
                let r = super::polygon::first_side(c, poly)
                    .map_or(f64::NAN, |(p, q)| (q.0 - p.0).hypot(q.1 - p.1));
                let (x, y) = c.point(anchor).unwrap_or((f64::NAN, f64::NAN));
                let (sin, cos) = bearing.sin_cos();
                st.set_coords(&circle, x + r * cos, y + r * sin);
                return st;
            }
            PathDef::FixedEndpoint { start, length } => {
                let (x, y) = c.point(start).unwrap_or((f64::NAN, f64::NAN));
                st.set_coords(&fixed_circle(c, start, length), x + length.value(c), y);
                return st;
            }
            _ => {}
        }
        let Some((path, param)) = self.path_and_param() else {
            return st;
        };
        Self::place(c, path, param.map(|id| c.number(id).unwrap_or(f64::NAN)))
    }

    /// The initial state when the parameter is an anonymous number in
    /// a start-point expression or a named number in the construction.
    pub(crate) fn place(c: &Construction, path: Id, param: Option<f64>) -> PathState {
        Self::place_on(c, geom(c, path), param, None)
    }

    /// A temporary path can refer to list elements in an evaluation arena.
    /// Only the placement, never a borrowed element, outlives that arena.
    pub(crate) fn place_on(
        c: &Construction,
        path: Geom<'_>,
        param: Option<f64>,
        saved: Option<&PathState>,
    ) -> PathState {
        if let Some(previous) = saved {
            let mut st = *previous;
            follow_value(c, &path, param, &mut st);
            return st;
        }
        let mut st = PathState::new();
        // An explicit parameter on a regular inline curve replaces the
        // origin projection. Its coordinates can be evaluated directly
        // without spending the presentation budget on a discarded search.
        if matches!(path, Geom::Parametric{start,end,..} if start<=end)
            && param.is_some_and(f64::is_finite)
            && !c.project_constrained_points()
        {
            st.set_coords_2d(0., 0., 1.);
            follow_value(c, &path, param, &mut st);
            if st.is_defined() {
                return st;
            }
        }
        st.set_coords(&path, 0.0, 0.0);
        if matches!(path, Geom::Parametric { start, end, .. } if start > end) {
            st.set_undefined();
            return st;
        }
        // `AlgoPointOnPath` with a parameter computes once when created
        if param.is_some() {
            follow_value(c, &path, param, &mut st);
        }
        if !st.is_defined() {
            st.set_coords(&path, 1.0, 0.0);
        }
        st
    }

    /// The state after the path or the parameter changed.
    pub(crate) fn update(self, c: &Construction, old: &PathState) -> PathState {
        let mut st = *old;
        match self {
            PathDef::InRegion { region } => st.follow_region(c, region),
            PathDef::RigidEndpoint { anchor, radius, .. } => {
                follow(
                    c,
                    &fixed_circle(c, anchor, Count::Literal(radius)),
                    None,
                    &mut st,
                );
            }
            PathDef::RigidCopyEndpoint { poly, anchor, .. } => {
                follow(c, &copy_circle(c, poly, anchor), None, &mut st);
            }
            PathDef::FixedEndpoint { start, length } => {
                follow(c, &fixed_circle(c, start, length), None, &mut st);
            }
            _ => {
                if let Some((path, param)) = self.path_and_param() {
                    follow(c, &geom(c, path), param, &mut st);
                }
            }
        }
        st
    }

    /// The state after the user moved a point made by `Point(path)` to
    /// `(x, y)`; `None` for any other definition.
    pub(crate) fn moved(
        self,
        c: &Construction,
        old: &PathState,
        x: f64,
        y: f64,
    ) -> Option<PathState> {
        let mut st = *old;
        match self {
            PathDef::On { path } => {
                // A direct coordinate edit calls pointChanged even if the
                // circle is undefined. Construction updates still use geom.
                let geometry = if c.kind(path) == Kind::Circle && !c.value(path).is_defined() {
                    c.conic_fields(path).map_or(Geom::Undefined, Geom::Conic)
                } else {
                    geom(c, path)
                };
                st.set_coords(&geometry, x, y);
            }
            PathDef::InRegion { region } => st.place_in_region(c, region, (x, y)),
            PathDef::RigidEndpoint { anchor, radius, .. } => {
                st.set_coords(&fixed_circle(c, anchor, Count::Literal(radius)), x, y)
            }
            PathDef::RigidCopyEndpoint { poly, anchor, .. } => {
                st.set_coords(&copy_circle(c, poly, anchor), x, y)
            }
            PathDef::FixedEndpoint { start, length } => {
                st.set_coords(&fixed_circle(c, start, length), x, y)
            }
            _ => return None,
        }
        Some(st)
    }

    /// The value of a point with state `st`.
    pub(crate) fn value(st: &PathState) -> Value {
        st.value().unwrap_or(Value::Undefined)
    }
}

/// `AlgoPathParameter.compute`: the parameter of a point on a path,
/// normalised to `[0, 1]`. A point of `ClosestPoint` lies on its path too:
/// its parameter is that of `AlgoClosestPoint.compute`, `setCoords` with the
/// point followed by `pointChanged`.
fn path_parameter(c: &Construction, point: Id) -> Option<Value> {
    use super::point::PointDef;
    let (st, path) = match c.def(point) {
        Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) => {
            (c.path_state(point)?, path)
        }
        Def::Point(PointDef::Closest { path, point: q }) => {
            if let Some(circle) = super::point::circle_geometry(c, path) {
                if !c.stored_value(point).is_defined() {
                    return None;
                }
                let (min, max) = super::conic_path::range(&circle);
                let t = c.closest_path_parameter(point);
                return Some(Value::Number(to_normalized(t, min, max)));
            }
            if c.kind(path) == Kind::Curve {
                if !c.stored_value(point).is_defined() {
                    return None;
                }
                let (min, max) = geom(c, path).range();
                return Some(Value::Number(to_normalized(
                    c.closest_path_parameter(point),
                    min,
                    max,
                )));
            }
            let (qx, qy) = c.point(q)?;
            let g = geom(c, path);
            if !g.is_defined() {
                return None;
            }
            let mut st = PathState::new();
            st.set_coords(&g, qx, qy);
            g.point_changed(&mut st);
            st.update_coords();
            (st, path)
        }
        _ => return None,
    };
    // At the two-ray degeneration GeoGebra retains the path state but
    // reports no PathParameter for the resulting point at infinity.
    if !st.is_defined()
        || c.arc(path)
            .is_some_and(|part| part.conic.ty == ConicType::ParallelLines && !part.positive)
    {
        return None;
    }
    let (min, max) = st
        .function_bounds
        .map_or_else(|| geom(c, path).range(), |[a, b]| (a, b));
    Some(Value::Number(to_normalized(st.t, min, max)))
}

/// The objects a definition of this module reads besides its parents: for
/// a point on a line with a start point, or on a polygon or polyline, the
/// inputs of the path (a start point or a vertex can move while the line
/// or the polygon's value stays the same); for `PathParameter`, also the
/// path of the point, and the point a `ClosestPoint` is closest to.
pub(crate) fn hidden_parents(c: &Construction, def: &Def) -> Vec<Id> {
    use super::point::PointDef;
    let inputs = |path: Id| match c.kind(path) {
        Kind::Line if defined_line_start(c, path).is_some() => c.read_ids(&c.def(path)),
        Kind::Polygon | Kind::PolyLine => c.read_ids(&c.def(path)),
        Kind::Vector => super::vector::path_start_parent(c, path)
            .into_iter()
            .collect(),
        _ => Vec::new(),
    };
    match *def {
        Def::Path(
            PathDef::On { path }
            | PathDef::OnParam { path, .. }
            | PathDef::InRegion { region: path },
        )
        | Def::Point(PointDef::Closest { path, .. })
        | Def::Measure(super::measure::MeasureDef::DistancePointPath { path, .. }) => inputs(path),
        Def::Path(PathDef::Parameter { point }) => match c.def(point) {
            Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) => {
                let mut ids = inputs(path);
                ids.push(path);
                ids
            }
            // the parameter is computed from the point `q` itself, which can
            // move while the closest point stays the same to the last bit
            Def::Point(PointDef::Closest { path, point: q }) => {
                let mut ids = inputs(path);
                ids.extend([path, q]);
                ids
            }
            _ => Vec::new(),
        },
        // `curve(t)` gives the tangent its parameter, which can move while
        // the point stays where it was (a curve crossing itself)
        Def::Lines(super::lines::LineDef::TangentCurvePoint { point, curve })
            if crate::expr::curve_call_argument(c, point, curve).is_some() =>
        {
            c.read_ids(&c.def(point))
        }
        _ => Vec::new(),
    }
}

impl Group for PathDef {
    fn kind(&self) -> Kind {
        match self {
            PathDef::On { .. }
            | PathDef::OnParam { .. }
            | PathDef::InRegion { .. }
            | PathDef::FixedEndpoint { .. }
            | PathDef::RigidEndpoint { .. }
            | PathDef::RigidCopyEndpoint { .. } => Kind::Point,
            PathDef::Parameter { .. } => Kind::Number,
        }
    }

    fn parents(&self) -> Parents {
        match *self {
            PathDef::On { path }
            | PathDef::InRegion { region: path }
            | PathDef::RigidEndpoint { anchor: path, .. } => Parents::of(&[path]),
            PathDef::RigidCopyEndpoint { poly, anchor, .. } => Parents::of(&[poly, anchor]),
            PathDef::FixedEndpoint { start, length } => {
                if let Some(length) = length.id() {
                    Parents::of(&[start, length])
                } else {
                    Parents::of(&[start])
                }
            }
            PathDef::OnParam { path, param } => Parents::of(&[path, param]),
            PathDef::Parameter { point } => Parents::of(&[point]),
        }
    }

    fn check(&self, c: &Construction) -> Result<(), Error> {
        match *self {
            PathDef::InRegion { region } => check_region(c, region),
            PathDef::RigidEndpoint {
                anchor,
                radius,
                bearing,
            } => {
                c.expect(anchor, POINT)?;
                if radius.is_finite() && radius >= 0.0 && bearing.is_finite() {
                    Ok(())
                } else {
                    Err(Error::NotFinite)
                }
            }
            PathDef::RigidCopyEndpoint {
                poly,
                anchor,
                bearing,
            } => {
                c.expect(poly, &[Kind::Polygon])?;
                c.expect(anchor, POINT)?;
                if bearing.is_finite() {
                    Ok(())
                } else {
                    Err(Error::NotFinite)
                }
            }
            PathDef::FixedEndpoint { start, length } => {
                c.expect(start, POINT)?;
                length.check(c)
            }
            PathDef::On { path } => c
                .expect(path, &[Kind::Function])
                .or_else(|_| c.expect(path, PATH)),
            PathDef::OnParam { path, param } => {
                c.expect(path, &[Kind::Function])
                    .or_else(|_| c.expect(path, PATH))?;
                c.expect(param, NUMBER_OR_ANGLE)
            }
            PathDef::Parameter { point } => c.expect(point, POINT),
        }
    }

    fn compute(&self, c: &Construction) -> Option<Value> {
        match *self {
            PathDef::Parameter { point } => path_parameter(c, point),
            d => d.create(c).value(),
        }
    }

    fn parse(c: &Construction, func: &str, args: &[&str]) -> Option<Result<Self, String>> {
        let path = |label: &str| -> Result<Id, String> {
            let id = object(c, label)?;
            if PATH.contains(&c.kind(id))
                || (c.kind(id) == Kind::Function
                    && (matches!(c.def(id), Def::Chart(_)) || function_is_path(c, id)))
            {
                Ok(id)
            } else {
                Err(format!(
                    "`Point` needs a line, segment, vector, ray, circle, conic, polygon, polyline, arc, \
                     sector or curve, and `{label}` is a {}",
                    c.kind(id)
                ))
            }
        };
        Some(match (func, args) {
            ("PointIn", [region]) => object(c, region).map(|region| PathDef::InRegion { region }),
            ("PointIn", _) => Err("`PointIn` takes one region".into()),
            ("Point", [p]) => path(p).map(|path| PathDef::On { path }),
            ("Point", [p, t]) => (|| {
                let path = path(p)?;
                let param = object(c, t)?;
                if !c.kind(param).is_number() {
                    return Err(format!("`Point({p}, {t})` needs a number as the parameter"));
                }
                Ok(PathDef::OnParam { path, param })
            })(),
            ("Point", _) => Err("`Point` takes a path, or a path and a number".into()),
            ("PathParameter", [p]) => (|| {
                let point = object(c, p)?;
                if c.kind(point) != Kind::Point {
                    return Err(format!(
                        "`PathParameter` needs a point, and `{p}` is a {}",
                        c.kind(point)
                    ));
                }
                Ok(PathDef::Parameter { point })
            })(),
            ("PathParameter", _) => Err("`PathParameter` takes one point".into()),
            _ => return None,
        })
    }
}

pub(super) const REGIONS: &[Kind] = &[
    Kind::Polygon,
    Kind::Circle,
    Kind::Conic,
    Kind::Arc,
    Kind::Sector,
];

pub(super) fn check_region(c: &Construction, region: Id) -> Result<(), Error> {
    if boolean_region(c, region).is_some() {
        Ok(())
    } else {
        c.expect(region, REGIONS)
    }
}

/// The circle of a rigid copy's second vertex: about `anchor`, with the
/// length of the first side of `poly` (`Circle(p0, Segment(A, B))`).
fn copy_circle(c: &Construction, poly: Id, anchor: Id) -> Geom<'_> {
    let r =
        super::polygon::first_side(c, poly).map_or(f64::NAN, |(p, q)| (q.0 - p.0).hypot(q.1 - p.1));
    match c.point(anchor) {
        Some((x, y)) if r.is_finite() => Geom::Conic(ConicData::circle(x, y, r)),
        _ => Geom::Undefined,
    }
}

fn fixed_circle(c: &Construction, start: Id, length: Count) -> Geom<'_> {
    let r = length.value(c);
    match c.point(start) {
        Some((x, y)) if r.is_finite() && r >= 0.0 => Geom::Conic(ConicData::circle(x, y, r)),
        _ => Geom::Undefined,
    }
}

impl PathState {
    fn place_in_region(&mut self, c: &Construction, region: Id, p: (f64, f64)) {
        self.set_coords_2d(p.0, p.1, 1.0);
        if let Some(of_xy) = boolean_region(c, region) {
            self.boolean_region_changed(c, region, of_xy);
            return;
        }
        if c.kind(region) == Kind::Polygon {
            if let Some(vertices) = region_polygon(c, region) {
                self.place_in_polygon(&vertices, p);
            } else {
                self.set_undefined();
            }
            return;
        }
        if let Some(d) = super::conic_object(c, region) {
            if conic_contains(&d, p) && c.arc(region).is_none_or(|a| part_contains(&a, p)) {
                super::conic_path::rw_to_ev(&d, self);
                let (x, y, _) = self.coords();
                let [a, b] = conic_region_axes(&d);
                if a != 0.0 && b != 0.0 {
                    self.region = RegionState::Conic(x / a, y / b);
                    self.set_coords_2d(p.0, p.1, 1.0);
                    return;
                }
            } else if let Some(arc) = c.arc(region) {
                self.region = if conic_contains(&d, p) {
                    RegionState::PartEdge
                } else {
                    RegionState::Boundary
                };
                project_part(&arc, self, p);
                return;
            }
        }
        self.region = RegionState::Boundary;
        self.set_coords(&geom(c, region), p.0, p.1);
    }

    fn place_in_polygon(&mut self, vertices: &[(f64, f64)], p: (f64, f64)) {
        self.set_coords_2d(p.0, p.1, 1.0);
        if polygon_contains(vertices, p) {
            if let Some((second, third)) = polygon_basis(vertices) {
                let a = vertices[0];
                let (u, v) = (sub(vertices[second], a), sub(vertices[third], a));
                let q = sub(p, a);
                let determinant = cross(u, v);
                self.region = RegionState::Polygon {
                    second,
                    third,
                    u: cross(q, v) / determinant,
                    v: cross(u, q) / determinant,
                };
                return;
            }
        }
        self.region = RegionState::Boundary;
        // Match set_coords: keep the last valid parameter when a projection fails.
        self.temp_t = self.t;
        self.temp_ty = self.ty;
        polygonal_point_changed(vertices.iter().copied(), true, self);
        self.finish_projection();
    }

    fn follow_polygon_region(&mut self, vertices: &[(f64, f64)]) {
        if let RegionState::Polygon {
            second,
            third,
            u,
            v,
        } = self.region
        {
            let p = (self.x, self.y);
            if let Some((&b, &d)) = vertices.get(second).zip(vertices.get(third)) {
                let a = vertices[0];
                let (ab, ad) = (sub(b, a), sub(d, a));
                let p = (a.0 + u * ab.0 + v * ad.0, a.1 + u * ab.1 + v * ad.1);
                if polygon_contains(vertices, p) {
                    self.set_coords_2d(p.0, p.1, 1.0);
                    return;
                }
                self.place_in_polygon(vertices, p);
            } else {
                self.place_in_polygon(vertices, p);
            }
        } else {
            let n = vertices.len();
            self.t %= n as f64;
            if self.t < 0.0 {
                self.t += n as f64;
            }
            let index = self.t.floor() as usize;
            let seg = Seg::new(vertices[index], vertices[(index + 1) % n]);
            let (x, y) = seg.point_at(self.t - index as f64);
            self.set_coords_2d(x, y, 1.0);
        }
    }

    fn follow_region(&mut self, c: &Construction, region: Id) {
        if let Some(of_xy) = boolean_region(c, region) {
            self.boolean_region_changed(c, region, of_xy);
            self.update_coords();
            return;
        }
        if c.kind(region) == Kind::Polygon {
            if let Some(vertices) = region_polygon(c, region) {
                if let Some(Value::Point { x, y }) =
                    self.value().filter(|_| c.project_constrained_points())
                {
                    self.place_in_polygon(&vertices, (x, y));
                } else {
                    self.follow_polygon_region(&vertices);
                }
                self.update_coords();
            } else {
                self.set_undefined();
            }
            return;
        }
        let path = geom(c, region);
        if !path.is_defined() {
            self.set_undefined();
            return;
        }
        if let Some(Value::Point { x, y }) = self.value().filter(|_| c.project_constrained_points())
        {
            self.place_in_region(c, region, (x, y));
            self.update_coords();
            return;
        }
        match self.region {
            RegionState::Boundary => {
                path.path_changed(self);
            }
            RegionState::PartEdge => self.place_in_region(c, region, (self.x, self.y)),
            RegionState::Conic(u, v) => {
                let Some(d) = super::conic_object(c, region) else {
                    self.set_undefined();
                    return;
                };
                let [a, b] = conic_region_axes(&d);
                self.set_coords_2d(u * a, v * b, 1.0);
                super::conic_path::ev_to_rw(&d, self);
                let q = (self.x, self.y);
                if !conic_contains(&d, q) || c.arc(region).is_some_and(|a| !part_contains(&a, q)) {
                    self.place_in_region(c, region, q);
                    if self.region == RegionState::PartEdge {
                        self.region = RegionState::Conic(u, v);
                        if let Some(arc) = c.arc(region) {
                            if !part_contains(&arc, (self.x, self.y)) {
                                arc.point_changed(self);
                            }
                        }
                    }
                }
            }
            RegionState::Polygon { .. } | RegionState::Plane(..) => {
                unreachable!("polygon and function regions were handled above")
            }
        }
        self.update_coords();
    }
}

impl PathState {
    /// `pointChangedForRegion` of a Boolean function of x and y
    /// (`GeoFunctionNVar`) or of one variable (`GeoFunction`).
    fn boolean_region_changed(&mut self, c: &Construction, region: Id, of_xy: bool) {
        if of_xy {
            self.plane_region_changed(c, region);
        } else {
            self.line_region_changed(c, region);
        }
    }

    /// `GeoFunctionNVar.pointChangedForRegion` of a Boolean function: a
    /// point outside goes to the closest candidate of its borders that is
    /// inside, else to the first point inside found on the diagonal of the
    /// view (`tryLocateInEV`).
    fn plane_region_changed(&mut self, c: &Construction, region: Id) {
        if !self.is_defined() {
            return;
        }
        let inside = |x: f64, y: f64| c.function_value_xy(region, x, y) == Some(1.0);
        let (x, y) = (self.x / self.z, self.y / self.z);
        if inside(x, y) {
            self.region = RegionState::Plane(x, y);
            return;
        }
        let (mut best_x, mut best_y) = match self.region {
            RegionState::Plane(t1, t2) => (t1, t2),
            _ => (f64::NAN, f64::NAN),
        };
        let mut best = (best_y - y) * (best_y - y) + (best_x - x) * (best_x - x);
        if is_zero(best) {
            best = f64::INFINITY;
        }
        let candidates =
            crate::expr::inequality::region_candidates(c, region, (x, y)).unwrap_or_default();
        for (px, py) in candidates {
            let distance = (py - y) * (py - y) + (px - x) * (px - x);
            if best_x.is_nan() || best_y.is_nan() || distance < best && inside(px, py) {
                best = distance;
                best_x = px;
                best_y = py;
            }
        }
        if inside(best_x, best_y) {
            self.region = RegionState::Plane(best_x, best_y);
            self.set_coords_2d(best_x, best_y, 1.0);
            return;
        }
        // `tryLocateInEV`, which reads the same sample index for both
        // coordinates
        const SEARCH_SAMPLES: u32 = 70;
        let [xmin, xmax, ymin, ymax, ..] = c
            .locus_view()
            .unwrap_or(crate::kernel::locus::HEADLESS_VIEW);
        for i in 0..SEARCH_SAMPLES {
            let p = f64::from(i) / f64::from(SEARCH_SAMPLES);
            let (rx, ry) = (p * xmin + (1.0 - p) * xmax, p * ymin + (1.0 - p) * ymax);
            if inside(rx, ry) {
                self.set_coords_2d(rx, ry, 1.0);
                return;
            }
        }
        self.set_coords_2d(f64::NAN, f64::NAN, f64::NAN);
    }

    /// `GeoFunction.pointChangedForRegion` of a Boolean function of one
    /// variable: a point outside moves along that coordinate to the
    /// closest zero of a border.
    fn line_region_changed(&mut self, c: &Construction, region: Id) {
        let of_y = crate::expr::function_signature(c, region).is_some_and(|s| s.of_y);
        let (mut x, mut y) = (self.x, self.y);
        // only x is divided (`pointChangedForRegion`)
        if self.z != 1.0 {
            x /= self.z;
        }
        let at = if of_y { y } else { x };
        if c.function_value(region, at) != Some(1.0) {
            let mut best = f64::MAX;
            for zero in c.inequality_borders(region).unwrap_or_default() {
                if (zero - at).abs() < best {
                    best = (zero - at).abs();
                    if of_y {
                        y = zero;
                    } else {
                        x = zero;
                    }
                }
            }
            if best == f64::MAX {
                (x, y) = (f64::NAN, f64::NAN);
            }
        }
        self.set_coords_2d(x, y, 1.0);
        self.region = RegionState::Plane(x, y);
    }
}

/// `Some(true)` for a Boolean function of x and y, `Some(false)` for one of
/// one variable: the regions that are functions.
pub(super) fn boolean_region(c: &Construction, region: Id) -> Option<bool> {
    if c.kind(region) == Kind::FunctionNVar {
        return crate::expr::inequality::is_inequality(c, region).then_some(true);
    }
    crate::expr::function_signature(c, region)
        .is_some_and(|s| s.boolean)
        .then_some(false)
}

const REGION_VERTEX_WORK: usize = 4096;

/// Charge shape preparation and vertex reads before projecting a region point.
fn region_polygon(c: &Construction, region: Id) -> Option<Vec<(f64, f64)>> {
    if !c.value(region).is_defined() {
        return None;
    }
    let mut work = REGION_VERTEX_WORK;
    let vertices = c.vertices_with_work(region, &mut work)?;
    (vertices.size_hint().0 > 0).then_some(())?;
    vertices.collect()
}

fn conic_region_axes(d: &ConicData) -> [f64; 2] {
    if d.ty == ConicType::Parabola {
        [1.0, d.p.sqrt()]
    } else {
        d.half_axes
    }
}

pub(crate) fn conic_contains(d: &ConicData, (x, y): (f64, f64)) -> bool {
    let [a, b, z, h, g, f] = d.matrix;
    let evaluate =
        |x: f64, y: f64| x * (a * x + h * y + 2.0 * g) + y * (h * x + b * y + 2.0 * f) + z;
    let [mx, my] = d.midpoint;
    let sign = match d.ty {
        ConicType::IntersectingLines => evaluate(
            mx + d.lines[0][0] + d.lines[1][0],
            my + d.lines[0][1] + d.lines[1][1],
        ),
        ConicType::Hyperbola => -evaluate(mx, my),
        ConicType::Parabola => evaluate(mx + d.p * d.eigenvec[0][0], my + d.p * d.eigenvec[0][1]),
        ConicType::SinglePoint => evaluate(mx + 1.0, my),
        _ => evaluate(mx, my),
    };
    evaluate(x, y) / sign >= -STANDARD_PRECISION
}

pub(crate) fn part_end(a: &ArcData, t: f64) -> (f64, f64) {
    let mut p = PathState::new();
    let [x, y] = a.conic.half_axes;
    p.set_coords_2d(x * t.cos(), y * t.sin(), 1.0);
    super::conic_path::ev_to_rw(&a.conic, &mut p);
    (p.x, p.y)
}

pub(crate) fn part_contains(a: &ArcData, p: (f64, f64)) -> bool {
    if a.sector {
        let mut state = PathState::new();
        state.set_coords_2d(p.0, p.1, 1.0);
        super::conic_path::rw_to_ev(&a.conic, &mut state);
        let [ha, hb] = a.conic.half_axes;
        let positive = |t: f64| {
            if t < 0.0 {
                t + std::f64::consts::TAU
            } else {
                t
            }
        };
        let t = positive(libm::atan2(ha * state.y, hb * state.x));
        positive(t - a.start) <= a.extent + STANDARD_PRECISION
    } else {
        let [u, v] = a.conic.eigenvec;
        let unit = |t: f64| {
            let (s, c) = t.sin_cos();
            (u[0] * c + v[0] * s, u[1] * c + v[1] * s)
        };
        let start = unit(a.start);
        let end = unit(a.end);
        let [mx, my] = a.conic.midpoint;
        let r = a.conic.half_axes[1];
        let p = ((p.0 - mx) / r, (p.1 - my) / r);
        cross(sub(end, start), sub(p, start)) <= STANDARD_PRECISION
    }
}

fn project_part(a: &ArcData, state: &mut PathState, p: (f64, f64)) {
    let start = part_end(a, a.start);
    let end = part_end(a, a.end);
    let [x, y] = a.conic.midpoint;
    let center = (x, y);
    let mut boundary = *state;
    a.point_changed(&mut boundary);
    let mut best = if a.sector { center } else { start };
    let mut distance = my_length(best.0 - p.0, best.1 - p.1);
    for q in [start, end] {
        let d = my_length(q.0 - p.0, q.1 - p.1);
        if d < distance {
            best = q;
            distance = d;
        }
    }
    let segments = if a.sector {
        [(center, start), (center, end)]
    } else {
        [(start, end), (end, end)]
    };
    for (start, end) in segments {
        let mut foot = *state;
        Seg::new(start, end).point_changed(&mut foot);
        let d = my_length(foot.x - p.0, foot.y - p.1);
        if d < distance {
            best = (foot.x, foot.y);
            distance = d;
        }
    }
    if !conic_contains(&a.conic, p) {
        let d = my_length(boundary.x - p.0, boundary.y - p.1);
        if d < distance {
            best = (boundary.x, boundary.y);
        }
    }
    state.set_coords_2d(best.0, best.1, 1.0);
    let mut parameter = *state;
    a.point_changed(&mut parameter);
    state.t = parameter.t;
    state.ty = parameter.ty;
    state.temp_t = state.t;
    state.temp_ty = state.ty;
}

fn sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}

fn cross(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn polygon_basis(vertices: &[(f64, f64)]) -> Option<(usize, usize)> {
    let &origin = vertices.first()?;
    let second = vertices.iter().position(|&p| {
        let (x, y) = sub(p, origin);
        x.abs() >= STANDARD_PRECISION || y.abs() >= STANDARD_PRECISION
    })?;
    let u = sub(vertices[second], origin);
    let third = (second + 1..vertices.len())
        .rev()
        .find(|&i| cross(u, sub(vertices[i], origin)).abs() >= STANDARD_PRECISION)?;
    Some((second, third))
}

pub(crate) fn polygon_contains(vertices: &[(f64, f64)], p: (f64, f64)) -> bool {
    let Some(&last) = vertices.last() else {
        return false;
    };
    let mut prev = sub(last, p);
    let mut inside = false;
    for &vertex in vertices {
        let next = sub(vertex, p);
        let det = cross(prev, next);
        if det.abs() < STANDARD_PRECISION && prev.0 * next.0 + prev.1 * next.1 <= STANDARD_PRECISION
        {
            return true;
        }
        if (prev.1 > 0.0) != (next.1 > 0.0) && det / (next.1 - prev.1) > 0.0 {
            inside = !inside;
        }
        prev = next;
    }
    inside
}

/// `GeoFunction.pointChangedBoolean` with its projection: a point on a
/// Boolean function of one variable lies on the axis of the other variable,
/// and where the function is false it goes to the nearest zero of a border
/// (undefined without one).
pub(crate) fn boolean_closest(c: &Construction, id: Id, of_y: bool, x: f64, y: f64) -> (f64, f64) {
    let (mut x, mut y) = if of_y { (0.0, y) } else { (x, 0.0) };
    let px = if of_y { y } else { x };
    if c.function_value(id, px) != Some(1.0) {
        let mut best = f64::MAX;
        for zero in c.inequality_borders(id).unwrap_or_default() {
            if (zero - px).abs() < best {
                best = (zero - px).abs();
                if of_y {
                    y = zero;
                } else {
                    x = zero;
                }
            }
        }
        if best == f64::MAX {
            (x, y) = (f64::NAN, f64::NAN);
        }
    }
    (x, y)
}

/// [`boolean_closest`] for a point on the path; the path parameter is the
/// x coordinate, as `GeoFunction.pointChanged` sets it.
fn boolean_point_changed(c: &Construction, id: Id, of_y: bool, x: f64, y: f64, p: &mut PathState) {
    let (x, y) = boolean_closest(c, id, of_y, x, y);
    p.set_coords_2d(x, y, 1.0);
    p.t = x;
}

#[cfg(test)]
#[test]
fn a_boolean_function_is_a_point_path() {
    let c = crate::script::load(
        "A = Point(0x < 1)\nB = Point(0x > 1)\nf(x) = x > 2\nP = Point(f)\nQ = Point(f, 0.25)",
    )
    .unwrap();
    let point = |label| c.point(c.id(label).unwrap());
    assert_eq!(point("A"), Some((0.0, 0.0)));
    assert_eq!(point("B"), None);
    assert_eq!(point("P"), Some((2.0, 0.0)));
    assert_eq!(point("Q"), Some((2.0, 0.0)));
}

#[cfg(test)]
mod axis_tests {
    use super::*;

    #[test]
    fn an_arc_axis_has_a_defined_start_point() {
        let c = crate::script::load(
            "O = (1, 2)\nA = (2, 2)\nB = (1, 3)\nr = CircleArc(O, A, B)\ng = FirstAxis(r)",
        )
        .unwrap();
        let g = c.id("g").unwrap();
        assert_eq!(defined_line_start(&c, g), Some((1.0, 2.0, 1.0)));
    }
}

#[cfg(test)]
#[test]
fn a_point_on_a_vector_follows_its_translated_start() {
    let mut c =
        crate::script::load("A = (0, 0)\nB = (4, 2)\nu = Vector(A, B)\nP = Point(u)").unwrap();
    let (a, b, p) = (c.id("A").unwrap(), c.id("B").unwrap(), c.id("P").unwrap());
    c.move_point(p, 2.0, 1.0).unwrap();
    c.move_points(&[(a, 1.0, 3.0), (b, 5.0, 5.0)]).unwrap();
    assert_eq!(c.point(p), Some((3.0, 4.0)));
}
