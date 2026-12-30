// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRootInterval.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoExtremumMulti.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRootsPolynomial.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoComplexRootsPolynomial.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{Point, RootInput};
use crate::algo::intersect::{
    bracketed_root, complex_roots,
    function_roots::{defined_interval, interval_roots, newton, root_near},
    graph_roots, polynomial_analysis_roots,
};
use crate::algo::optimize::local_min;
use crate::expr::IntersectionWork;
use crate::kernel::locus::HEADLESS_VIEW;
use crate::tol::{MIN_PRECISION, STANDARD_PRECISION};
use crate::{Construction, Id};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Mode<N = u32> {
    Polynomial,
    Roots(Option<(N, N)>),
    Seed(N),
    SingleInterval(N, N),
    Extremum(Option<(N, N)>),
    TurningPoint,
    Complex,
    Discontinuity,
}

impl<N> Mode<N> {
    /// Construction commands store IDs, while start points resolve their
    /// anonymous arguments without adding objects to the document.
    pub(crate) fn parse(
        command: &str,
        rest: &[&str],
        mut number: impl FnMut(&str) -> Result<N, String>,
    ) -> Result<Self, String> {
        Ok(match (command, rest) {
            ("Root", []) => Mode::Polynomial,
            ("Root", [seed]) => Mode::Seed(number(seed)?),
            ("Root", [a, b]) => Mode::SingleInterval(number(a)?, number(b)?),
            ("Roots", []) => Mode::Roots(None),
            ("Roots", [a, b]) => Mode::Roots(Some((number(a)?, number(b)?))),
            ("Extremum", []) => Mode::Extremum(None),
            ("Extremum", [a, b]) => Mode::Extremum(Some((number(a)?, number(b)?))),
            // `InflectionPoint` is another name of the command
            // (`Commands.englishToInternal`)
            ("TurningPoint" | "InflectionPoint", []) => Mode::TurningPoint,
            ("ComplexRoot", []) => Mode::Complex,
            ("RemovableDiscontinuity", []) => Mode::Discontinuity,
            _ => return Err(format!("unsupported {command} arguments")),
        })
    }
}

impl Mode<f64> {
    pub(crate) fn anchor(self, c: &Construction, function: Id) -> crate::Value {
        match solve_with(c, function, self, |n| n, Some, true)
            .first()
            .copied()
        {
            // The start point retains a pole in XML. Its vector is
            // hidden and a drop-down still uses the Java pixel cast.
            Some((x, y)) if !x.is_nan() && !y.is_nan() => crate::Value::Point { x, y },
            _ => crate::Value::Undefined,
        }
    }
}

pub(super) fn solve(c: &Construction, input: RootInput) -> Vec<Point> {
    let RootInput { function, mode, .. } = input;
    // The Roots tool uses the polynomial of a line, even for a segment
    // or ray. Intersect clips the result to the path.
    if mode == Mode::Polynomial && c.kind(function) != crate::Kind::Function {
        let Some((a, _, constant)) = c.raw_carrier(function) else {
            return Vec::new();
        };
        let x = -constant / a;
        return if x.is_finite() {
            vec![(x, 0.0)]
        } else {
            Vec::new()
        };
    }
    solve_with(
        c,
        function,
        mode,
        |id| number(c, id),
        |id| c.number(Id(id as usize)),
        false,
    )
}

fn solve_with<N: Copy>(
    c: &Construction,
    function: Id,
    mode: Mode<N>,
    value: impl Fn(N) -> f64,
    seed_value: impl Fn(N) -> Option<f64>,
    file_loading: bool,
) -> Vec<Point> {
    let work = IntersectionWork::new();
    let samples = if file_loading && matches!(mode, Mode::Extremum(_)) {
        work.elementary(c, function)
    } else {
        None
    };
    let f = |x| match &samples {
        Some(samples) => samples.sample::<false>(&work, x).0,
        None => work.sample(c, function, x),
    };
    let derivative = |x| work.derivative(c, function, x).unwrap_or(f64::NAN);
    let view = c.locus_view().unwrap_or(HEADLESS_VIEW);
    // AlgoGeoPointsFunction counts pixels in graphics view 1, including
    // for an interval whose endpoints were supplied explicitly.
    let scale = c.view()[4];
    let bounds =
        |pair: Option<(N, N)>| pair.map_or((view[0], view[1]), |(a, b)| (value(a), value(b)));
    let real_points = |roots: Vec<f64>| roots.into_iter().map(|x| (x, 0.0)).collect();
    let scan_roots = |(a, b)| interval_roots(&f, a, b, scale, || work.exhausted());
    let points = match mode {
        Mode::Seed(seed) => real_points(
            seed_value(seed)
                .and_then(|seed| root_near(&f, derivative, seed, || work.inverse(c, function, 0.0)))
                .into_iter()
                .collect(),
        ),
        Mode::SingleInterval(a, b) => real_points(
            single_root(&f, derivative, value(a), value(b))
                .into_iter()
                .collect(),
        ),
        Mode::Roots(pair) => real_points(scan_roots(bounds(pair))),
        Mode::Extremum(Some(pair)) => {
            let (a, b) = bounds(Some(pair));
            extrema(&f, a, b, scale, &work)
        }
        Mode::Discontinuity => discontinuities(c, function, &work),
        Mode::Complex => {
            let mut roots: Vec<Point> = Vec::new();
            for polynomial in work
                .analysis_polynomials(c, function, 0)
                .into_iter()
                .flatten()
            {
                for root in complex_roots(&polynomial, &|n| work.charge(n)) {
                    if !work.charge(roots.len() as u64 + 1) {
                        return Vec::new();
                    }
                    if !roots.iter().any(|prior| {
                        (prior.0 - root.0).abs() < STANDARD_PRECISION
                            && (prior.1 - root.1).abs() < STANDARD_PRECISION
                    }) {
                        roots.push(root);
                    }
                }
            }
            roots
        }
        Mode::Polynomial | Mode::Extremum(None) | Mode::TurningPoint => {
            let order = match mode {
                Mode::Extremum(_) => 1,
                Mode::TurningPoint => 2,
                _ => 0,
            };
            if let Some(polynomials) = work.analysis_polynomials(c, function, order) {
                let mut roots: Vec<_> = polynomials
                    .iter()
                    .flat_map(|poly| polynomial_analysis_roots(poly, &|n| work.charge(n)))
                    .collect();
                roots.sort_by(f64::total_cmp);
                // `Solution.sortAndMakeUnique`
                roots.dedup_by(|a, b| *a - *b <= MIN_PRECISION);
                // The factors leave out the multiplicity of a base, so the
                // first derivative is that of the function where it has one.
                let analyzed = |x: f64| {
                    if !work.charge(polynomials.iter().map(|p| p.len() as u64).sum()) {
                        return f64::NAN;
                    }
                    (order == 1)
                        .then(|| work.derivative(c, function, x))
                        .flatten()
                        .unwrap_or_else(|| {
                            polynomials.iter().map(|p| polynomial_value(p, x)).product()
                        })
                };
                roots
                    .into_iter()
                    .filter(|&x| order == 0 || changes_sign(&analyzed, x))
                    .map(|x| {
                        let y = f(x);
                        (x, if order == 0 && y.is_finite() { 0.0 } else { y })
                    })
                    .collect()
            } else if work.analysis_is_restricted(c, function) {
                Vec::new()
            } else {
                let (a, b) = bounds(None);
                match mode {
                    Mode::Extremum(_) => extrema(&f, a, b, scale, &work),
                    Mode::TurningPoint => Vec::new(),
                    // CmdRoot only substitutes a numerical Roots search
                    // at input. An inline Root read from an XML startPoint
                    // stays a polynomial algorithm even on sin(x).
                    Mode::Polynomial if file_loading => Vec::new(),
                    _ => real_points(scan_roots((a, b))),
                }
            }
        }
    };
    if work.exhausted() {
        Vec::new()
    } else {
        points
    }
}

fn number(c: &Construction, index: u32) -> f64 {
    match c.value(Id(index as usize)) {
        crate::Value::Number(n) => n,
        _ => f64::NAN,
    }
}

fn single_root(
    f: &impl Fn(f64) -> f64,
    derivative: impl Fn(f64) -> f64,
    a: f64,
    b: f64,
) -> Option<f64> {
    let solve = |l, r| bracketed_root(f, l, r, l + (r - l) * 0.5, 1e-6);
    let root = solve(a, b).or_else(|| {
        let (l, r) = defined_interval(f, a, b)?;
        solve(l, r)
    })?;
    let refined = newton(f, derivative, root)
        .filter(|&x| f(x).abs() < f(root).abs())
        .unwrap_or(root);
    (f(refined).abs() < MIN_PRECISION).then_some(refined)
}

fn polynomial_value(poly: &[f64], x: f64) -> f64 {
    poly.iter().rev().fold(0.0, |v, a| v * x + a)
}

/// `Solution.ensureSignChanged`: whether the derivative `f` has different
/// signs at the nearest places on both sides of its root `x` where it is
/// no longer small.
fn changes_sign(f: &impl Fn(f64) -> f64, x: f64) -> bool {
    /// `AlgoRootsPolynomial.DELTA`
    const DELTA: f64 = MIN_PRECISION * 10.0;
    let beside = |step: f64| {
        let mut place = x + step;
        let mut value = f(place);
        for _ in 0..100 {
            if value.abs() >= DELTA || value.is_nan() {
                break;
            }
            place += step;
            value = f(place);
        }
        value
    };
    let product = beside(-DELTA) * beside(DELTA);
    product <= 0.0 || product.is_nan()
}

fn extrema(
    f: &impl Fn(f64) -> f64,
    a: f64,
    b: f64,
    scale: f64,
    work: &IntersectionWork,
) -> Vec<Point> {
    if !a.is_finite() || !b.is_finite() || a == b {
        return Vec::new();
    }
    let (a, b) = (a.min(b), a.max(b));
    let mut samples = ((b - a) * scale / 5.0).round().clamp(50.0, 400.0) as usize;
    loop {
        let step = (b - a) / samples as f64;
        let mut found = Vec::new();
        let mut y = f(a);
        let mut increasing = false;
        for i in 1..=samples {
            if !work.charge(1) {
                return Vec::new();
            }
            let current = f(a + i as f64 * step);
            let next = current >= y;
            if i > 1 && increasing != next {
                let lo = a + (i - 2) as f64 * step;
                let hi = lo + 2.0 * step;
                let signed = |x| if increasing { -f(x) } else { f(x) };
                let charged = |x| if work.charge(1) { signed(x) } else { f64::NAN };
                if let Some(x) = local_min(lo, hi, 3e-8, charged) {
                    if gradient_changes_sign(f, x, lo, hi) {
                        // `DoubleUtil.checkMax`/`checkMin` through `checkDecimalFraction`.
                        let decimals = x * 1e5;
                        let nearest = (decimals + 0.5).floor();
                        let rounded = nearest / 1e5;
                        let close = decimals == nearest
                            || (decimals - 0.1 < nearest && nearest < decimals + 0.1);
                        let x = if close && signed(rounded) <= signed(x) {
                            rounded
                        } else {
                            x
                        };
                        found.push((x, f(x)));
                    }
                }
            }
            (y, increasing) = (current, next);
        }
        if found.len() < samples / 2 || samples * 2 >= 400 {
            return found;
        }
        samples *= 2;
    }
}

fn gradient_changes_sign(f: &impl Fn(f64) -> f64, x: f64, l: f64, r: f64) -> bool {
    let dx = (r - l) / 1e8;
    let (v, right, left) = (f(x), f(x + dx), f(x - dx));
    if right == v && left == v && f(x + 1e6 * dx) == v && f(x - 1e6 * dx) == v {
        return false;
    }
    (right >= v && left >= v) || (right <= v && left <= v) || ((right - v) / dx).abs() < 1e-4
}

fn discontinuities(c: &Construction, function: Id, work: &IntersectionWork) -> Vec<Point> {
    if let Some((numerator, denominator)) = work.fraction(c, function) {
        return graph_roots(&denominator, &|n| work.charge(n))
            .into_iter()
            .filter_map(|x| rational_limit(&numerator, &denominator, x, work).map(|y| (x, y)))
            .collect();
    }
    let polynomials = work.analysis_denominators(c, function);
    let mut holes: Vec<_> = polynomials
        .iter()
        .flat_map(|poly| graph_roots(poly, &|n| work.charge(n)))
        .filter_map(|x| numerical_limit(c, function, x, work).map(|y| (x, y)))
        .collect();
    holes.sort_by(|a, b| a.0.total_cmp(&b.0));
    holes.dedup_by(|a, b| (a.0 - b.0).abs() < STANDARD_PRECISION);
    holes
}

pub(super) fn multiplicity(poly: &[f64], x: f64, work: &IntersectionWork) -> Option<(usize, f64)> {
    let mut poly = poly.to_vec();
    let mut order = 0;
    while !poly.is_empty() && work.charge(poly.len() as u64) {
        let (v, scale) = poly.iter().rev().fold((0.0, 0.0), |(v, scale), &a| {
            (v * x + a, scale * x.abs() + a.abs())
        });
        if v.abs() > 1e-10 * scale {
            return Some((order, v));
        }
        order += 1;
        poly = poly
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, a)| i as f64 * a)
            .collect();
    }
    None
}

fn rational_limit(
    numerator: &[f64],
    denominator: &[f64],
    x: f64,
    work: &IntersectionWork,
) -> Option<f64> {
    let (p_order, p) = multiplicity(numerator, x, work).unwrap_or((usize::MAX, 0.0));
    let (q_order, q) = multiplicity(denominator, x, work)?;
    match p_order.cmp(&q_order) {
        std::cmp::Ordering::Less => None,
        std::cmp::Ordering::Equal => Some(p / q).filter(|v| v.is_finite()),
        std::cmp::Ordering::Greater => Some(0.0),
    }
}

fn numerical_limit(c: &Construction, function: Id, x: f64, work: &IntersectionWork) -> Option<f64> {
    let sample = |h: f64| work.sample(c, function, x + h);
    let h = 0.01 * x.abs().max(1.0);
    let symmetric = |d| (sample(d) + sample(-d)) * 0.5;
    let a = symmetric(h);
    let b = symmetric(h / 2.0);
    let d = symmetric(h / 4.0);
    let coarse = (4.0 * b - a) / 3.0;
    let fine = (4.0 * d - b) / 3.0;
    let value = (16.0 * fine - coarse) / 15.0;
    let scale = value.abs().max(1.0);
    let even_convergence = (value - fine).abs() <= 1e-8 * scale;
    let odd_convergence = (sample(h / 4.0) - sample(-h / 4.0)).abs() <= 1e-3 * scale;
    (value.is_finite() && even_convergence && odd_convergence).then_some(value)
}
