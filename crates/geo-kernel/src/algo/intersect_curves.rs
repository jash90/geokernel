// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectCoordSysCurve.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectLineCurve.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectCurveCurve.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectPathPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/IntersectLineSpline.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::boundary::{BoundaryDef, Carrier};
use super::function_roots::fixed_steps_roots;
use crate::algo::curve::Cartesian;
use crate::algo::plane_polynomial::{self, MAX_PLANE_DEGREE};
use crate::algo::{Group, Parents, CARRIERS, POINT};
use crate::expr::{IntersectionWork, Raw};
use crate::tol::{MIN_PRECISION, STANDARD_PRECISION};
use crate::{Construction, Def, Error, Id, Kind, Value};

type Point = (f64, f64);
pub(super) type CurveRoots = Vec<Option<Point>>;
const CURVE: &[Kind] = &[Kind::Curve];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CurveIntersection {
    curve: Id,
    other: Id,
    method: Method,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Line(usize),
    Pair(usize),
    Seeds([u32; 2]),
    Point,
}

impl CurveIntersection {
    // A polynomial has degree at most 300. For splines the cubic solve
    // budget admits fewer than 432 coefficients across all pieces.
    pub(crate) const MAX_SAVED_SLOTS: usize = 512;

    pub(crate) fn unseeded_pair(c: &Construction, name: &str, args: &[&str]) -> Option<Self> {
        let ("Intersect", [first, second]) = (name, args) else {
            return None;
        };
        let (first, second) = (c.id(first)?, c.id(second)?);
        let (curve, other, method) = match (c.kind(first), c.kind(second)) {
            // `AlgoIntersectCurveCurve` asks the CAS's Solve: without a CAS
            // the reference refuses the command
            (Kind::Curve, Kind::Curve) if !crate::expr::has_cas() => return None,
            (Kind::Curve, Kind::Curve) => (first, second, Method::Pair(0)),
            (Kind::Curve, kind) if CARRIERS.contains(&kind) => (first, second, Method::Line(0)),
            (kind, Kind::Curve) if CARRIERS.contains(&kind) => (second, first, Method::Line(0)),
            _ => return None,
        };
        Some(Self {
            curve,
            other,
            method,
        })
    }

    pub(super) fn multi(c: &Construction, name: &str, args: &[&str]) -> Option<Vec<BoundaryDef>> {
        let first = Self::unseeded_pair(c, name, args)?;
        Some(first.slots(first.root_count(c).max(1)).collect())
    }

    /// Slots in a saved construction survive an edit that removed crossings.
    pub(crate) fn saved_slots(self, count: usize) -> Vec<Def> {
        self.slots(count).map(Def::IntersectBoundary).collect()
    }

    fn slots(self, count: usize) -> impl Iterator<Item = BoundaryDef> {
        (0..count).map(move |slot| BoundaryDef::cartesian(self.with_slot(slot)))
    }

    fn with_slot(self, slot: usize) -> Self {
        Self {
            method: if matches!(self.method, Method::Pair(_)) {
                Method::Pair(slot)
            } else {
                Method::Line(slot)
            },
            ..self
        }
    }

    pub(super) fn can_grow(self) -> bool {
        matches!(self.method, Method::Line(0) | Method::Pair(0))
    }

    pub(super) fn grown_slot(self, slot: usize) -> Option<Self> {
        self.can_grow().then(|| self.with_slot(slot))
    }

    pub(super) fn root_count(self, c: &Construction) -> usize {
        self.with_roots(c, <[Option<Point>]>::len)
    }

    pub(super) fn labels_indexed(self) -> bool {
        self.method != Method::Point
    }

    pub(super) fn keeps_all_slots(self) -> bool {
        matches!(self.method, Method::Line(_) | Method::Pair(_))
    }

    pub(super) fn line_slot(self) -> Option<([Id; 2], usize)> {
        let Method::Line(slot) = self.method else {
            return None;
        };
        Some(([self.other, self.curve], slot))
    }

    pub(crate) fn seed_pair(c: &Construction, args: &[&str]) -> Option<[Id; 2]> {
        let [first, second, _, _] = args else {
            return None;
        };
        let ids = [c.id(first)?, c.id(second)?];
        ids.iter()
            .all(|&id| c.kind(id) == Kind::Curve)
            .then_some(ids)
    }

    pub(crate) fn selected(c: &mut Construction, args: &[&str]) -> Option<Result<Def, String>> {
        let [curve, other] = Self::seed_pair(c, args)?;
        Some((|| {
            let mut seeds = [0; 2];
            for (arg, seed) in args[2..].iter().zip(&mut seeds) {
                let (id, kind) = c.store_intersection_argument(arg)?;
                if !kind.is_number() {
                    return Err(format!("intersection parameter `{arg}` is not a number"));
                }
                *seed = id;
            }
            Ok(Def::IntersectBoundary(BoundaryDef::cartesian(Self {
                curve,
                other,
                method: Method::Seeds(seeds),
            })))
        })())
    }

    pub(super) fn hidden_parents(self, c: &Construction) -> Vec<Id> {
        let Method::Seeds(seeds) = self.method else {
            return Vec::new();
        };
        seeds
            .into_iter()
            .filter_map(|seed| c.intersection_argument_parents(seed))
            .flatten()
            .copied()
            .collect()
    }

    fn with_roots<T>(self, c: &Construction, read: impl FnOnce(&[Option<Point>]) -> T) -> T {
        c.function_roots.cartesian(
            [self.curve, self.other],
            || match self.method {
                Method::Pair(_) => pair_roots(c, self.curve, self.other).unwrap_or_default(),
                _ => line_roots(c, self.curve, self.other),
            },
            read,
        )
    }
}

impl Group for CurveIntersection {
    fn kind(&self) -> Kind {
        Kind::Point
    }

    fn parents(&self) -> Parents {
        Parents::of(&[self.curve, self.other])
    }

    fn check(&self, c: &Construction) -> Result<(), Error> {
        c.expect(self.curve, CURVE)?;
        c.expect(
            self.other,
            match self.method {
                Method::Line(_) => CARRIERS,
                Method::Pair(_) | Method::Seeds(_) => CURVE,
                Method::Point => POINT,
            },
        )
    }

    fn compute(&self, c: &Construction) -> Option<Value> {
        let (x, y) = match self.method {
            Method::Line(slot) | Method::Pair(slot) => {
                self.with_roots(c, |roots| roots.get(slot).copied().flatten())?
            }
            Method::Seeds(seeds) => seeded(c, self.curve, self.other, seeds)?,
            Method::Point => {
                let p = c.point(self.other)?;
                let Value::Point { x, y } = crate::algo::path::project(c, self.curve, p)? else {
                    return None;
                };
                if (x - p.0).abs() > STANDARD_PRECISION || (y - p.1).abs() > STANDARD_PRECISION {
                    return None;
                }
                (x, y)
            }
        };
        Some(Value::Point { x, y })
    }

    fn parse(c: &Construction, name: &str, args: &[&str]) -> Option<Result<Self, String>> {
        let ("Intersect", [first, second]) = (name, args) else {
            return None;
        };
        let (first, second) = (c.id(first)?, c.id(second)?);
        let (curve, other) = match (c.kind(first), c.kind(second)) {
            (Kind::Curve, Kind::Point) => (first, second),
            (Kind::Point, Kind::Curve) => (second, first),
            _ => return None,
        };
        Some(Ok(Self {
            curve,
            other,
            method: Method::Point,
        }))
    }
}

fn retained_spline(c: &Construction, curve: Id) -> Option<Cartesian<'_>> {
    use crate::algo::analysis::AnalysisDef;
    let Def::Analysis(AnalysisDef::Spline(input)) = c.def(curve) else {
        return None;
    };
    // AlgoSpline leaves its functions in place when the input list becomes
    // undefined or coincident points make the solve fail.
    let Some(points) = c.elements(input.points) else {
        return Cartesian::retained_spline(c, curve, input);
    };
    let work = IntersectionWork::new();
    let mut previous = None;
    for i in 0..points.len() {
        if !work.charge(1) {
            break;
        }
        let current = points.raw_point(i).map(Value::cartesian);
        if matches!(current, Some(Value::Point { .. })) && current == previous {
            return Cartesian::retained_spline(c, curve, input);
        }
        previous = current;
    }
    None
}

fn line_roots(c: &Construction, curve: Id, line: Id) -> CurveRoots {
    on_line(c, curve, c, line)
}

pub(crate) fn anchor(c: &Construction, curve: Id, local: &Construction, line: Id) -> Value {
    on_line(c, curve, local, line)
        .first()
        .copied()
        .flatten()
        .map_or(Value::Undefined, |(x, y)| Value::Point { x, y })
}

fn on_line(c: &Construction, curve: Id, local: &Construction, line: Id) -> CurveRoots {
    let cartesian = Cartesian::new(c, curve).or_else(|| retained_spline(c, curve));
    let Some((cartesian, carrier)) = cartesian.zip(Carrier::intersection_carrier(local, line))
    else {
        return Vec::new();
    };
    let (start, end) = cartesian.parameter_bounds();
    let (mut a, mut b, mut constant) = carrier.line;
    if constant.abs() < STANDARD_PRECISION {
        constant = 0.0;
    } else {
        a /= constant;
        b /= constant;
        constant = 1.0;
    }
    let work = IntersectionWork::new();
    let residual = |t| {
        let (x, y) = cartesian.value(t);
        if work.charge(1) {
            a * x + b * y + constant
        } else {
            f64::NAN
        }
    };
    let mut parameters = cartesian
        .polynomial_line_roots(c, &work, (a, b, constant))
        .unwrap_or_else(|| {
            fixed_steps_roots(&residual, start, end, 100, || {
                work.exhausted() || !cartesian.has_budget()
            })
        });
    parameters.sort_by(f64::total_cmp);
    parameters.dedup_by(|a, b| (*a - *b).abs() < STANDARD_PRECISION);
    let points = parameters
        .into_iter()
        .map(|t| {
            if !(start..=end).contains(&t) {
                return None;
            }
            let p = cartesian.value(t);
            carrier.incident(p, MIN_PRECISION).then_some(p)
        })
        .collect();
    if work.exhausted() || !cartesian.has_budget() {
        Vec::new()
    } else {
        points
    }
}

fn pair_roots(c: &Construction, first: Id, second: Id) -> Option<CurveRoots> {
    #[cfg(feature = "giac")]
    if let Some(roots) = giac_pair_roots(c, first, second) {
        return roots;
    }
    polynomial_pair_roots(c, first, second)
}

/// Anonymous points may not populate the ordinary intersection cache or
/// start a symbolic solve on each redraw. Use the bounded polynomial solver
/// when this edition supports the unseeded command.
pub(crate) fn pair_anchor(c: &Construction, a: Id, b: Id, seeds: Option<[f64; 2]>) -> Value {
    let point = match seeds {
        Some([u, v]) => from_seeds(c, a, b, u, v),
        None if crate::expr::has_cas() => {
            polynomial_pair_roots(c, a, b).and_then(|points| points.first().copied().flatten())
        }
        None => None,
    };
    point.map_or(Value::Undefined, |(x, y)| Value::Point { x, y })
}

fn polynomial_pair_roots(c: &Construction, first: Id, second: Id) -> Option<CurveRoots> {
    let left = Cartesian::new(c, first)?;
    let right = Cartesian::new(c, second)?;
    let work = IntersectionWork::new();
    let [x, y] = left.polynomial_coordinates(c, &work)?;
    let [u, v] = right.polynomial_coordinates(c, &work)?;
    if [&x, &y, &u, &v].iter().any(|coefficients| {
        coefficients.len() > MAX_PLANE_DEGREE + 1
            || coefficients.iter().any(|value| !value.is_finite())
    }) {
        return None;
    }
    let difference = |lhs: &[f64], rhs: &[f64]| {
        plane_polynomial::from_terms(
            lhs.iter()
                .enumerate()
                .map(|(i, &value)| (i, 0, value))
                .chain(rhs.iter().enumerate().map(|(i, &value)| (0, i, -value))),
        )
    };
    let parameters =
        plane_polynomial::intersections(&difference(&x, &u), &difference(&y, &v), &work)?;
    let in_domain = |curve: &Cartesian<'_>, t| {
        let (start, end) = curve.parameter_bounds();
        (start - STANDARD_PRECISION..=end + STANDARD_PRECISION).contains(&t)
    };
    let points = parameters
        .into_iter()
        .map(|(t, s)| {
            if !work.charge(1) || !in_domain(&left, t) || !in_domain(&right, s) {
                return None;
            }
            let (x, y) = left.value(t);
            let (u, v) = right.value(s);
            ((x - u).abs() < STANDARD_PRECISION && (y - v).abs() < STANDARD_PRECISION)
                .then_some((x, y))
        })
        .collect();
    (!work.exhausted() && left.has_budget() && right.has_budget()).then_some(points)
}

/// `AlgoIntersectCurveCurve.compute` with the CAS: `CmdIntersect` passes
/// the second argument as the algorithm's first curve. Each pair Giac
/// answers is a slot, in its order; a pair outside either interval is
/// undefined (`checkPointInRange`), and the point is the first curve's at
/// its parameter. `None` when a curve has no translation.
#[cfg(feature = "giac")]
fn giac_pair_roots(c: &Construction, first: Id, second: Id) -> Option<Option<CurveRoots>> {
    use crate::algo::measure::MeasureDef;
    let coordinates = |id: Id| {
        let Def::Measure(MeasureDef::CartesianCurve {
            coordinates: [x, y],
            ..
        }) = c.def(id)
        else {
            return None;
        };
        let entry = |k: u32| crate::expr::function_object_entry(c, Id(k as usize));
        let (x, y) = (entry(x)?, entry(y)?);
        Some(crate::expr::CurveCoordinates {
            x,
            y,
            parameter: crate::expr::curve_parameter(x)?,
        })
    };
    let (curve, curve2) = (second, first);
    let pairs = match crate::expr::solve_curve_pair(c, &coordinates(curve)?, &coordinates(curve2)?)?
    {
        Some(pairs) => pairs,
        None => return Some(Some(Vec::new())),
    };
    let (Some(left), Some(right)) = (Cartesian::new(c, curve), Cartesian::new(c, curve2)) else {
        return Some(Some(vec![None; pairs.len()]));
    };
    // `DoubleUtil.isGreaterEqual` of the parameter and the interval ends
    let within = |cartesian: &Cartesian<'_>, t: f64| {
        let (start, end) = cartesian.parameter_bounds();
        t >= start - STANDARD_PRECISION && end >= t - STANDARD_PRECISION
    };
    let roots = pairs
        .into_iter()
        .map(|(p1, p2)| (within(&left, p1) && within(&right, p2)).then(|| left.value(p1)))
        .collect();
    Some(Some(roots))
}

fn seeded(c: &Construction, first: Id, second: Id, seeds: [u32; 2]) -> Option<Point> {
    let [Raw::Num(u), Raw::Num(v)] = [
        c.intersection_argument_value(seeds[0])?,
        c.intersection_argument_value(seeds[1])?,
    ] else {
        return None;
    };
    from_seeds(c, first, second, u, v)
}

fn from_seeds(c: &Construction, first: Id, second: Id, mut u: f64, mut v: f64) -> Option<Point> {
    let left = Cartesian::new(c, first)?;
    let right = Cartesian::new(c, second)?;
    let mut previous = (u + 1.0, v + 1.0);
    for _ in 0..100 {
        if !(u.is_finite() && v.is_finite()) {
            return None;
        }
        if (u - previous.0).abs() <= 1e-15 && (v - previous.1).abs() <= 1e-15 {
            let (start_u, end_u) = left.parameter_bounds();
            let (start_v, end_v) = right.parameter_bounds();
            if !(start_u - STANDARD_PRECISION..=end_u + STANDARD_PRECISION).contains(&u)
                || !(start_v - STANDARD_PRECISION..=end_v + STANDARD_PRECISION).contains(&v)
            {
                return None;
            }
            // The reference's onCurve2 compares the z coordinates, both zero in 2D.
            return Some(left.value(u));
        }
        previous = (u, v);
        let (ax, ay) = left.first(u);
        let (bx, by) = right.first(v);
        let (x, y) = left.value(u);
        let (q, r) = right.value(v);
        let (dx, dy) = (x - q, y - r);
        let determinant = ax * -by - ay * -bx;
        u -= (-by * dx + bx * dy) / determinant;
        v -= (ax * dy - ay * dx) / determinant;
    }
    None
}
