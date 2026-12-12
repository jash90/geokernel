// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVec3D.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The rules that compute one object from others, one module per group.
//!
//! The first definitions of the kernel are plain variants of [`Def`] and
//! their rules are free functions in [`basic`], [`circle`] and
//! [`intersect`]. Every later group has its own enum that implements
//! [`Group`] and is wrapped by one variant of [`Def`], so a new command is
//! added by editing the file of its group only.
//!
//! [`Def`]: crate::kernel::Def

pub(crate) mod analysis;

pub mod arc;
pub mod attach;
pub mod basic;
pub mod calculus;
pub mod charts;
pub mod circle;
mod clipper;
pub mod conic;
pub mod conic_nd;
pub mod conic_parts;
pub(crate) mod conic_path;
pub(crate) mod curve;
pub mod discrete;
pub(crate) mod elliptic;
pub mod general_conic;
pub(crate) mod implicit;
pub mod intersect;
mod kimberling;
pub mod lines;
pub mod measure;
pub mod optimize;
pub(crate) mod parse_function;
pub mod path;
pub(crate) mod plane_polynomial;
pub mod point;
pub mod polygon;
pub mod polygon_clip;
pub mod predicate;
pub mod prover;
pub(crate) mod random_objects;
pub mod stroke;
pub mod transform;
pub mod vector;
pub mod walk;

use crate::kernel::{Construction, Error, Id, IdList, Kind, Value};
use crate::tol::{EPS, STANDARD_PRECISION};

pub(crate) const POINT: &[Kind] = &[Kind::Point];
pub(crate) const LINE: &[Kind] = &[Kind::Line];
pub(crate) const LINE_LIKE: &[Kind] = &[Kind::Line, Kind::Segment];
pub(crate) const CARRIERS: &[Kind] = &[Kind::Line, Kind::Segment, Kind::Ray];
pub(crate) const CONIC_OBJECTS: &[Kind] = &[Kind::Circle, Kind::Conic, Kind::Arc, Kind::Sector];
pub(crate) const CIRCLE: &[Kind] = &[Kind::Circle];
pub(crate) const NUMBER: &[Kind] = &[Kind::Number];
/// What a transformation reads as a number: `Rotate`, `Dilate`, `Shear` and
/// `Stretch` take a `GeoNumberValue`, which an angle is too.
pub(crate) const NUMBER_OR_ANGLE: &[Kind] = &[Kind::Number, Kind::Angle];

/// The most objects one definition can read.
pub(crate) const MAX_PARENTS: usize = 6;

/// The objects a definition reads, without allocating.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Parents {
    ids: [Id; MAX_PARENTS],
    len: usize,
}

impl Parents {
    pub(crate) fn none() -> Self {
        Parents {
            ids: [Id(0); MAX_PARENTS],
            len: 0,
        }
    }

    /// Panics when `ids` is longer than [`MAX_PARENTS`].
    pub(crate) fn of(ids: &[Id]) -> Self {
        let mut p = Parents::none();
        p.ids[..ids.len()].copy_from_slice(ids);
        p.len = ids.len();
        p
    }

    pub(crate) fn as_slice(&self) -> &[Id] {
        &self.ids[..self.len]
    }
}

/// A group of definitions with its own enum.
pub(crate) trait Group: Copy {
    /// The kind of object this definition creates.
    fn kind(&self) -> Kind;

    /// The objects this definition reads.
    fn parents(&self) -> Parents;

    /// The stored list of further objects this definition reads, if any
    /// (see [`Construction::add_with_list`]).
    fn list(&self) -> Option<IdList> {
        None
    }

    /// The same definition reading `list` instead of its own list.
    fn with_list(self, _list: IdList) -> Self {
        self
    }

    /// Checks that the parents exist and have the right kinds.
    fn check(&self, c: &Construction) -> Result<(), Error>;

    /// The current value; `None` means undefined for the current inputs.
    /// Must not allocate: it runs on every drag.
    fn compute(&self, c: &Construction) -> Option<Value>;

    /// Parses `func(args...)` from a script line.
    ///
    /// Returns `None` when this group does not handle the command with
    /// these arguments, so that another group or the built-in commands can
    /// try. Groups are asked before the built-in commands.
    fn parse(c: &Construction, func: &str, args: &[&str]) -> Option<Result<Self, String>>;

    /// Parses a command that creates several objects, such as the two
    /// tangents of `Tangent(P, c)`, into one definition per output in
    /// GeoGebra's output order. The script layer gives them their labels.
    ///
    /// Returns `None` like [`Group::parse`]; it is asked before `parse`.
    fn parse_multi(
        _c: &Construction,
        _func: &str,
        _args: &[&str],
    ) -> Option<Result<Vec<Self>, String>> {
        None
    }
}

/// Checks an intersection index: 0 is the first point, 1 the second.
pub(crate) fn check_index(which: u8) -> Result<(), Error> {
    if which < 2 {
        Ok(())
    } else {
        Err(Error::BadIndex(which))
    }
}

/// Euclidean length. Plain `sqrt` is several times faster than `hypot`,
/// and coordinates here are nowhere near the range where it would overflow.
#[inline]
pub(crate) fn length(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

/// GeoLine is undefined if a coefficient is NaN or both normal components
/// are within the standard zero tolerance.
pub fn line_is_defined([x, y, z]: [f64; 3]) -> bool {
    let zero = |v: f64| -STANDARD_PRECISION < v && v < STANDARD_PRECISION;
    !(x.is_nan() || y.is_nan() || z.is_nan() || (zero(x) && zero(y)))
}

/// A defined line keeps its raw coefficients.
pub(crate) fn line_value(a: f64, b: f64, c: f64) -> Option<Value> {
    line_is_defined([a, b, c]).then_some(Value::Line { a, b, c })
}

/// `GeoVec3D.lineThroughPoints(P, Q, g)` for two finite points: the raw
/// coefficients of the line from `p` to `q`, all zero when they coincide.
#[inline]
pub(crate) fn join(p: (f64, f64), q: (f64, f64)) -> (f64, f64, f64) {
    (p.1 - q.1, q.0 - p.0, p.0 * q.1 - p.1 * q.0)
}

/// Scales a finite, nonzero normal to unit length. A nonfinite offset remains
/// observable to archive readers. Drawing requires a finite offset as well.
pub fn unit_normal_coefficients([a, b, c]: [f64; 3]) -> Option<[f64; 3]> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let largest = a.abs().max(b.abs());
    if largest == 0.0 {
        return None;
    }
    if (f64::MIN_POSITIVE..=f64::MAX / 2.0).contains(&largest) {
        let length = a.hypot(b);
        return Some([a / length, b / length, c / length]);
    }
    // At either end of the exponent range the length itself can overflow
    // or lose precision. The scaled normal has length between 1 and sqrt(2).
    let (x, y) = (a / largest, b / largest);
    let length = x.hypot(y);
    let offset = c / largest;
    let offset = if offset.is_infinite() && c.is_finite() {
        (c / length) / largest
    } else {
        offset / length
    };
    Some([x / length, y / length, offset])
}

/// `GeoLine.getNormalizedCoefficients(ret, max, min)`: scales the raw
/// coefficients by powers of two until one of them lies in `[min, max]`.
/// Coefficients that are all zero or not all finite are returned as they are.
pub(crate) fn normalized_coefficients(g: (f64, f64, f64), max: f64, min: f64) -> (f64, f64, f64) {
    let zero = |v: f64| -STANDARD_PRECISION < v && v < STANDARD_PRECISION;
    let (x, y, z) = g;
    if (zero(x) && zero(y) && zero(z)) || !(x.is_finite() && y.is_finite() && z.is_finite()) {
        return g;
    }
    scale_coefficients(g, max, min)
}

// The callers handle all-zero and all-infinite triples. A NaN stops both loops.
fn scale_coefficients(
    (mut x, mut y, mut z): (f64, f64, f64),
    max: f64,
    min: f64,
) -> (f64, f64, f64) {
    while x.abs() < min && y.abs() < min && z.abs() < min {
        x *= 2.0;
        y *= 2.0;
        z *= 2.0;
    }
    while x.abs() > max && y.abs() > max && z.abs() > max {
        x /= 2.0;
        y /= 2.0;
        z /= 2.0;
    }
    (x, y, z)
}

/// Normalised line through two points, directed from `p` to `q`.
#[allow(dead_code)] // used by `Construction::carrier`
pub(crate) fn line_through(p: (f64, f64), q: (f64, f64)) -> Option<(f64, f64, f64)> {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let len = length(dx, dy);
    if len < EPS {
        return None;
    }
    let (a, b) = (-dy / len, dx / len);
    Some((a, b, -(a * p.0 + b * p.1)))
}

/// The full conic behind a conic object, including the carrier of a conic part.
pub(crate) fn conic_object(c: &crate::Construction, id: Id) -> Option<conic_nd::ConicData> {
    if matches!(c.kind(id), crate::Kind::Arc | crate::Kind::Sector) {
        c.arc(id).map(|arc| arc.conic)
    } else {
        c.conic(id)
    }
}
