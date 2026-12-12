// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomPolynomial.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/CmdRandomPolynomial.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdRandomPointIn.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRandomPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRandomPointInConic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRandomPointInPolygon.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRandomPointInPoints.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `RandomPolynomial(degree, min, max)`: a polynomial whose coefficients are
//! drawn at every update, also by `UpdateConstruction` (`AlgoRandomPolynomial`
//! is no `SetRandomValue`, so even a file that opens draws them again), and
//! `RandomPointIn`: a point drawn in a region at every update.

use super::conic_nd::ConicType;
use crate::expr::equation::Builder;
use crate::expr::integer_between;
use crate::expr::{Element, Parsed};
use crate::kernel::{Construction, Id, Kind, Value};

/// The highest degree drawn for: past it the polynomial is undefined, as
/// its tree could not be kept (`calculus::MAX_RECORD_NODES`, the Bounds
/// rule). The reference allocates the array of any degree.
pub(crate) const MAX_RANDOM_DEGREE: f64 = 100_000.0;

/// The number of the object `id`, `NaN` when it is undefined.
fn number(c: &Construction, id: Id) -> f64 {
    c.number(id).unwrap_or(f64::NAN)
}

/// `AlgoRandomPolynomial.compute`: draws the coefficients from the constant
/// up and builds the expanded polynomial; `None` when it is undefined.
pub(crate) fn polynomial(c: &Construction, [degree, min, max]: [Id; 3]) -> Option<Parsed> {
    let coefficients = coefficients(c, number(c, degree), number(c, min), number(c, max))?;
    let mut b = Builder::empty();
    super::calculus::poly_from_coefficients(c, &mut b, &coefficients)
}

/// The coefficients `AlgoRandomPolynomial.compute` draws, the constant
/// first.
fn coefficients(c: &Construction, degree: f64, min: f64, max: f64) -> Option<Vec<f64>> {
    // `isDefined`: a number that is NaN; infinities pass, as in the reference
    if degree.is_nan() || min.is_nan() || max.is_nan() || degree < 0.0 {
        return None;
    }
    let lower = min.ceil() as i32;
    let upper = max.floor() as i32;
    if lower > upper || lower == 0 && upper == 0 || degree > MAX_RANDOM_DEGREE {
        return None;
    }
    let degree = degree.floor() as usize;
    let random = c.random_generator();
    let mut coefficients = Vec::with_capacity(degree + 1);
    for i in 0..=degree {
        // `randomCoef`: the leading coefficient is no zero when the bounds
        // have different signs
        let accept_zero = i != degree;
        let v = if accept_zero || java_signum(max) == java_signum(min) {
            integer_between(random, min, max)
        } else {
            let rnd = integer_between(random, min, max - 1.0);
            if rnd >= 0 {
                rnd + 1
            } else {
                rnd
            }
        };
        coefficients.push(f64::from(v));
    }
    Some(coefficients)
}

/// `Math.signum`: -1, 0 or 1, with the sign of a zero.
fn java_signum(v: f64) -> f64 {
    if v == 0.0 {
        v
    } else {
        v.signum()
    }
}

/// Where `RandomPointIn` draws its point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RandomPoint {
    /// `RandomPointIn(conic)` (`AlgoRandomPointInConic`): a circle or an
    /// ellipse, also the conic of an arc or a sector.
    Conic(Id),
    /// `RandomPointIn(polygon)` (`AlgoRandomPointInPolygon`).
    Polygon(Id),
    /// `RandomPointIn(list)` (`AlgoRandomPointInPoints`): the polygon of
    /// a list of points.
    Points(Id),
    /// `RandomPointIn(xmin, xmax, ymin, ymax)` (`AlgoRandomPoint`); the
    /// four indices are kept as `u32` so that a definition stays compact.
    Box([u32; 4]),
}

/// The four bounds of a box form.
fn bounds(raw: [u32; 4]) -> [Id; 4] {
    raw.map(|index| Id(index as usize))
}

/// The draws of points a rejection search makes at most: past them the
/// point is undefined (the Bounds rule). The reference searches without
/// end for a polygon of no area.
pub(crate) const MAX_REJECTIONS: u32 = 1 << 20;

impl RandomPoint {
    /// `CmdRandomPointIn` with one or four arguments; `None` when the
    /// arguments are no such form.
    pub(crate) fn parse(c: &Construction, args: &[&str]) -> Option<Result<Self, String>> {
        let id = |arg: &str| c.id(arg);
        match *args {
            [arg] => {
                let region = id(arg)?;
                Some(match c.kind(region) {
                    Kind::Polygon => Ok(Self::Polygon(region)),
                    Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector => {
                        Ok(Self::Conic(region))
                    }
                    Kind::List => Ok(Self::Points(region)),
                    _ => Err("`RandomPointIn` takes a polygon, a conic or a list".into()),
                })
            }
            [a, b, d, e] => {
                let ids = [id(a)?, id(b)?, id(d)?, id(e)?];
                let raw = ids.map(|i| u32::try_from(i.0));
                if raw.iter().any(Result::is_err) {
                    return Some(Err("`RandomPointIn` has too many objects before it".into()));
                }
                ids.iter()
                    .all(|&i| matches!(c.kind(i), Kind::Number | Kind::Angle))
                    .then_some(Ok(Self::Box(raw.map(|r| r.unwrap_or_default()))))
            }
            _ => None,
        }
    }

    pub(crate) fn parents(&self) -> Vec<Id> {
        match *self {
            Self::Conic(id) | Self::Polygon(id) | Self::Points(id) => vec![id],
            Self::Box(raw) => bounds(raw).to_vec(),
        }
    }

    pub(crate) fn check(&self, c: &Construction) -> Result<(), crate::kernel::Error> {
        match *self {
            Self::Conic(id) => c.expect(id, &[Kind::Circle, Kind::Conic, Kind::Arc, Kind::Sector]),
            Self::Polygon(id) => c.expect(id, &[Kind::Polygon]),
            Self::Points(id) => c.expect(id, &[Kind::List]),
            Self::Box(raw) => bounds(raw)
                .iter()
                .try_for_each(|&id| c.expect(id, &[Kind::Number, Kind::Angle])),
        }
    }

    /// `setRandomValue`: whether the point `p` is one the command keeps,
    /// inside its region (strictly inside the box).
    pub(crate) fn takes(&self, c: &Construction, (x, y): (f64, f64)) -> bool {
        match *self {
            Self::Box(raw) => {
                let [a, b, d, e] = bounds(raw).map(|id| number(c, id));
                x < b && x > a && y < e && y > d
            }
            Self::Conic(id) => super::conic_object(c, id).is_some_and(|d| {
                super::path::conic_contains(&d, (x, y))
                    && c.arc(id)
                        .is_none_or(|arc| arc.defined && super::path::part_contains(&arc, (x, y)))
            }),
            Self::Polygon(id) => c
                .vertices(id)
                .collect::<Option<Vec<_>>>()
                .is_some_and(|v| super::path::polygon_contains(&v, (x, y))),
            Self::Points(id) => c.elements(id).is_some_and(|list| {
                let vertices: Option<Vec<_>> = list
                    .iter()
                    .map(|item| match item {
                        Element::Value(Kind::Point, v) => match v.cartesian() {
                            Value::Point { x, y } => Some((x, y)),
                            _ => None,
                        },
                        _ => None,
                    })
                    .collect();
                vertices.is_some_and(|v| super::path::polygon_contains(&v, (x, y)))
            }),
        }
    }

    pub(crate) fn compute(&self, c: &Construction) -> Option<Value> {
        let random = c.random_generator();
        let (x, y) = match *self {
            Self::Box(raw) => {
                let [a, b, d, e] = bounds(raw).map(|id| number(c, id));
                if [a, b, d, e].iter().any(|v| !v.is_finite()) {
                    return None;
                }
                let p = a + (b - a) * random.next_double();
                let q = d + (e - d) * random.next_double();
                (p, q)
            }
            Self::Conic(id) => {
                let d = super::conic_object(c, id).filter(|d| d.defined)?;
                let [cx, cy] = d.midpoint;
                match d.ty {
                    ConicType::Circle => {
                        let r = d.half_axes[0] * random.next_double().sqrt();
                        let radians = 2.0 * std::f64::consts::PI * random.next_double();
                        (r * radians.cos() + cx, r * radians.sin() + cy)
                    }
                    ConicType::Ellipse => {
                        let [a, b] = d.half_axes;
                        let angle = d.eigenvec[0][1].atan2(d.eigenvec[0][0]);
                        let r = random.next_double().sqrt();
                        let radians = 2.0 * std::f64::consts::PI * random.next_double();
                        let (xr, yr) = (a * r * radians.cos(), b * r * radians.sin());
                        let (sin, cos) = angle.sin_cos();
                        (xr * cos - yr * sin + cx, xr * sin + yr * cos + cy)
                    }
                    _ => return None,
                }
            }
            Self::Polygon(id) => {
                let vertices = c.vertices(id).collect::<Option<Vec<_>>>()?;
                return inside(c, &vertices);
            }
            Self::Points(id) => {
                let list = c.elements(id)?;
                let vertices = list
                    .iter()
                    .map(|item| match item {
                        Element::Value(Kind::Point, v) => match v.cartesian() {
                            Value::Point { x, y } => Some((x, y)),
                            _ => Some((f64::NAN, f64::NAN)),
                        },
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()?;
                return inside(c, &vertices);
            }
        };
        Some(Value::Point { x, y })
    }
}

/// The rejection search of `AlgoRandomPointInPolygon` and
/// `AlgoRandomPointInPoints`: points of the bounding box until one lies in
/// the polygon.
fn inside(c: &Construction, vertices: &[(f64, f64)]) -> Option<Value> {
    let (&(x0, y0), rest) = vertices.split_first()?;
    let (mut x_min, mut x_max, mut y_min, mut y_max) = (x0, x0, y0, y0);
    if !x0.is_finite() || !y0.is_finite() {
        return None;
    }
    for &(x, y) in rest {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        x_max = x_max.max(x);
        x_min = x_min.min(x);
        y_max = y_max.max(y);
        y_min = y_min.min(y);
    }
    let random = c.random_generator();
    for _ in 0..MAX_REJECTIONS {
        let x = x_min + (x_max - x_min) * random.next_double();
        let y = y_min + (y_max - y_min) * random.next_double();
        if super::path::polygon_contains(vertices, (x, y)) {
            return Some(Value::Point { x, y });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(c: &Construction, degree: f64, min: f64, max: f64) -> Vec<f64> {
        let mut v = coefficients(c, degree, min, max).unwrap();
        v.reverse();
        v
    }

    #[test]
    fn coefficients_follow_the_reference_draws() {
        // `CommandsTest.cmdRandomPolynomial`, seed 42, leading coefficient first
        let mut c = Construction::new();
        c.set_random_seed(42);
        let unit: [[f64; 6]; 7] = [
            [1., -1., 1., -1., -1., 1.],
            [-1., 1., 1., 0., 1., 1.],
            [1., -1., 1., 1., -1., -1.],
            [-1., 1., 0., 1., 1., 0.],
            [-1., 0., 0., 0., -1., 1.],
            [-1., 1., 1., 1., -1., 0.],
            [1., 1., -1., 0., 0., -1.],
        ];
        for expected in unit {
            assert_eq!(draw(&c, 5.0, -1.0, 1.0), expected);
        }
        assert_eq!(draw(&c, 5.0, -2.0, 2.0), [2., 0., 2., -2., 0., 1.]);
        assert_eq!(draw(&c, 5.0, -3.0, 3.0), [2., -1., -3., 2., 0., 3.]);
        assert_eq!(draw(&c, 5.0, -5.0, 4.0), [-5., -4., 4., -2., -5., -5.]);
        assert_eq!(draw(&c, 5.0, -2.0, 5.0), [1., 5., -1., 0., 4., 1.]);
    }

    #[test]
    fn undefined_inputs_draw_nothing() {
        let c = Construction::new();
        assert!(coefficients(&c, f64::NAN, 0.0, 1.0).is_none());
        assert!(coefficients(&c, -1.0, 0.0, 1.0).is_none());
        assert!(coefficients(&c, 3.0, 0.0, 0.0).is_none());
        assert!(coefficients(&c, 3.0, 2.5, 2.7).is_none());
        assert!(coefficients(&c, 1e12, 0.0, 1.0).is_none());
        // the same sign: zero is never excluded
        assert!(coefficients(&c, 2.0, 1.0, 3.0)
            .unwrap()
            .iter()
            .all(|v| (1.0..=3.0).contains(v)));
    }
}
