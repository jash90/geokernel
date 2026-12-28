//! The length of an arc of an ellipse, as GeoGebra measures it.
//!
//! GeoGebra feeds its arc length through `EllipticArcLength` into the
//! adaptive Gauss-Legendre quadrature that backs every numeric integral: a
//! 3-point and a 5-point rule, each run until two successive interval
//! refinements agree, and an adaptive bisection whenever the two rules
//! disagree beyond `1e-8` absolute. The scheme is deliberately kept (down to
//! the iteration and evaluation budgets that leave it no choice but to
//! bisect) because GeoGebra is the specification and the golden data
//! records its numbers: on eccentric ellipses its result is a few units in
//! `1e-8` away from the true length, so a more accurate rule disagrees with
//! it beyond the golden tolerance. This module is written from scratch from
//! the standard published Gauss-Legendre nodes and weights; no GeoGebra or
//! commons-math code is used.

// The ellipse circumference series follows EllipticArcLength.java at
// GeoGebra commit 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

mod fresnel;

use super::conic_nd::ConicData;
pub(crate) use fresnel::quadratic_area;
use std::f64::consts::PI;

/// `Kernel.PI_2`.
const PI_2: f64 = 2.0 * PI;

/// `Kernel.STANDARD_PRECISION`: when the two rules agree this closely, the
/// result is accepted.
const STANDARD_PRECISION: f64 = 1e-8;

/// `MAX_GAUSS_QUAD_CALLS`: the bisection gives up after this many subranges.
const MAX_GAUSS_QUAD_CALLS: usize = 500;

/// The relative accuracy each single rule converges to (and the absolute
/// one it falls back to), and the bounds on its refinement passes.
const RELATIVE_ACCURACY: f64 = 1e-6;
const ABSOLUTE_ACCURACY: f64 = 1e-15;
const MINIMAL_ITERATIONS: usize = 1;
const MAXIMAL_ITERATIONS: usize = 5;

/// The most objective evaluations one `integrate` call may spend.
const MAX_EVALUATIONS: usize = 500;

/// Nodes and weights of the 3-point Gauss-Legendre rule on `[-1, 1]`.
const ABSCISSAS_3: [f64; 3] = [-0.774_596_669_241_483_4, 0.0, 0.774_596_669_241_483_4];
const WEIGHTS_3: [f64; 3] = [
    0.555_555_555_555_555_6,
    0.888_888_888_888_888_8,
    0.555_555_555_555_555_6,
];

/// Nodes and weights of the 5-point Gauss-Legendre rule on `[-1, 1]`, from
/// `-sqrt((35 + 2 sqrt(70)) / 63)` and `(322 -/+ 13 sqrt(70)) / 900`.
const ABSCISSAS_5: [f64; 5] = [
    -0.906_179_845_938_664_1,
    -0.538_469_310_105_683_1,
    0.0,
    0.538_469_310_105_683_1,
    0.906_179_845_938_664_1,
];
const WEIGHTS_5: [f64; 5] = [
    0.236_926_885_056_189_08,
    0.478_628_670_499_366_47,
    0.568_888_888_888_888_9,
    0.478_628_670_499_366_47,
    0.236_926_885_056_189_08,
];

/// The arc length of the ellipse `d` from the parameter `start` to `end`
/// (each already normalised to `[0, 2 pi)`, the arc running counter-clockwise,
/// through 0 when `end < start`): the integral of
/// `sqrt(a^2 sin^2 t + b^2 cos^2 t)` computed the way GeoGebra computes it.
pub(crate) fn arc_length(d: &ConicData, start: f64, end: f64) -> f64 {
    let [a, b] = d.half_axes;
    if !(start.is_finite() && end.is_finite() && a.is_finite() && b.is_finite()) {
        return f64::NAN;
    }
    let f = |t: f64| {
        // f(t) = sqrt((a sin t)^2 + (b cos t)^2)
        let p = a * t.sin();
        let q = b * t.cos();
        (p * p + q * q).sqrt()
    };
    // EllipticArcLength.compute: an arc that wraps around 0 is the whole
    // ellipse minus the complementary arc
    if start <= end {
        numeric_integration(&f, start, end)
    } else {
        numeric_integration(&f, 0.0, PI_2) - numeric_integration(&f, end, start)
    }
}

/// The circumference of an ellipse using `EllipticArcLength.getEllipseCircumference`.
pub(crate) fn circumference([major, minor]: [f64; 2]) -> f64 {
    let k = minor / major;
    if k < 0.392 {
        // Cayley's series in the squared ratio of the axes.
        let mut q = (4.0 / k).ln() - 0.5;
        let k2 = k * k;
        let mut term = 0.5 * k2;
        let mut sum = 1.0 + term * q;
        let mut r = 0.5;
        let mut s = 0.5;
        for n in (3..=41).step_by(2).map(f64::from) {
            term *= r;
            r = n / (n + 1.0);
            term = term * k2 * r;
            q -= s;
            s = 1.0 / (n * n + n);
            q -= s;
            let next = sum + term * q;
            if next == sum {
                break;
            }
            sum = next;
        }
        4.0 * major * sum
    } else {
        // Gauss–Kummer series. The coefficient of h^(2n) is
        // the square of the generalized binomial coefficient (1/2 choose n).
        let h = (major - minor) / (major + minor);
        let h2 = h * h;
        let mut hn = h2;
        let mut coefficient = 1.0;
        let mut sum = 1.0;
        for n in (1..17).map(f64::from) {
            let ratio = (n - 1.5) / n;
            coefficient *= ratio * ratio;
            let next = sum + coefficient * hn;
            if next == sum {
                break;
            }
            sum = next;
            hn *= h2;
        }
        sum * ((major + minor) * PI)
    }
}

/// `AlgoIntegralDefinite.numericIntegration`: the empty interval integrates
/// to zero, a reversed one changes the sign.
pub(crate) fn numeric_integration(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    try_numeric_integration(&|x| Some(f(x)), a, b)
}

enum Stop {
    Subdivide,
    Exhausted,
}

/// A failed work reservation is final for the enclosing evaluation.
/// An undefined sample is still a value: the reference quadrature may
/// refine that interval and avoid a singularity at its midpoint.
pub(super) fn try_numeric_integration(f: &impl Fn(f64) -> Option<f64>, a: f64, b: f64) -> f64 {
    // GGB-2318: f(x) = If(x < 0, 0, x <= 2, x)
    if a == b {
        return 0.0;
    }
    let mut calls = 0;
    if a > b {
        -do_adaptive_gauss_quad(f, b, a, &mut calls)
    } else {
        do_adaptive_gauss_quad(f, a, b, &mut calls)
    }
}

/// `AlgoIntegralDefinite.doAdaptiveGaussQuad`: try both rules, bisect while
/// they disagree. A rule that runs out of budget throws in GeoGebra, which
/// falls through to the bisection too; after `MAX_GAUSS_QUAD_CALLS` subranges
/// the integral is NaN (and the part undefined).
fn do_adaptive_gauss_quad(
    f: &impl Fn(f64) -> Option<f64>,
    a: f64,
    b: f64,
    calls: &mut usize,
) -> f64 {
    *calls += 1;
    if *calls > MAX_GAUSS_QUAD_CALLS || a >= b {
        return f64::NAN;
    }
    let first = match integrate(f, a, b, &ABSCISSAS_3, &WEIGHTS_3) {
        Ok(value) if value.is_nan() => return f64::NAN,
        Ok(value) => value,
        Err(Stop::Subdivide) => return bisect(f, a, b, calls),
        Err(Stop::Exhausted) => return f64::NAN,
    };
    let second = match integrate(f, a, b, &ABSCISSAS_5, &WEIGHTS_5) {
        Ok(value) if value.is_nan() => return f64::NAN,
        Ok(value) => value,
        Err(Stop::Subdivide) => return bisect(f, a, b, calls),
        Err(Stop::Exhausted) => return f64::NAN,
    };
    if is_equal(first, second, STANDARD_PRECISION) {
        second
    } else {
        bisect(f, a, b, calls)
    }
}

fn bisect(f: &impl Fn(f64) -> Option<f64>, a: f64, b: f64, calls: &mut usize) -> f64 {
    let mid = (a + b) / 2.0;
    let left = do_adaptive_gauss_quad(f, a, mid, calls);
    if left.is_nan() {
        return f64::NAN;
    }
    left + do_adaptive_gauss_quad(f, mid, b, calls)
}

/// Paired Gauss samples of a pure sine or cosine. At a given subdivision
/// depth, all intervals have the same width. For each rule the factor
/// multiplying the midpoint value is independent of the midpoint:
/// f(m-d) + f(m+d) = 2 f(m) cos(k d). Keep the original area scale
/// for the absolute error comparison between the two rules.
pub(crate) fn harmonic_area(
    a: f64,
    b: f64,
    k: f64,
    cosine: bool,
    sample: impl Fn(f64, bool) -> Option<f64>,
) -> Option<f64> {
    let (a, b, sign) = if a <= b { (a, b, 1.) } else { (b, a, -1.) };
    // The rule refinement is relative until it reaches the
    // absolute floor. Work with unit amplitude for the shared
    // refinement and apply the midpoint value for the outer test.
    let mut factors = Vec::new();
    let mut pending = vec![(a, b, 0usize)];
    let mut sums: Vec<(usize, f64)> = vec![];
    let mut calls = 0;
    while let Some((lo, hi, depth)) = pending.pop() {
        calls += 1;
        if calls > MAX_GAUSS_QUAD_CALLS || lo >= hi {
            return Some(f64::NAN);
        }
        let mid = (lo + hi) * 0.5;
        let center = sample(k * mid, cosine)?;
        if depth == factors.len() {
            let rule = |nodes: &[f64], weights: &[f64]| {
                let half = (hi - lo) * 0.5;
                let mut evals = 0;
                let mut residual = 0.;
                let value = refine(nodes.len(), |n| {
                    evals += n * nodes.len();
                    if evals > MAX_EVALUATIONS {
                        return Err(Stop::Subdivide);
                    }
                    let angle = half * k / n as f64;
                    let j = nodes.len() / 2;
                    let mut wing = 0.;
                    for i in 0..j {
                        wing +=
                            weights[i] * sample(nodes[i] * angle, true).ok_or(Stop::Exhausted)?;
                    }
                    let weight = weights[j] + 2. * wing;
                    // Sum the n equally spaced midpoint factors. At a
                    // multiple of pi the quotient is taken by continuity.
                    let mean = match n {
                        1 => 1.,
                        2 => sample(angle, true).ok_or(Stop::Exhausted)?,
                        _ => {
                            let sin = sample(angle, false).ok_or(Stop::Exhausted)?;
                            if sin.abs() < 1e-8 {
                                let mut sum = 0.;
                                for j in 0..n {
                                    let offset = (2 * j + 1) as f64 - n as f64;
                                    sum += sample(offset * angle, true).ok_or(Stop::Exhausted)?;
                                }
                                sum / n as f64
                            } else {
                                sample(half * k, false).ok_or(Stop::Exhausted)? / (n as f64 * sin)
                            }
                        }
                    };
                    // Preserve the low part of the shared product.
                    // Over very wide intervals a single rounded bit
                    // in the amplitude can be larger than 1e-9.
                    let scale = half * weight;
                    let amplitude = scale * mean;
                    residual = scale.mul_add(mean, -amplitude);
                    Ok(amplitude)
                })?;
                Ok((value, residual))
            };
            let pair = match rule(&ABSCISSAS_3, &WEIGHTS_3)
                .and_then(|(x, _)| rule(&ABSCISSAS_5, &WEIGHTS_5).map(|(y, r)| (x, y, r)))
            {
                Ok(pair) => Some(pair),
                Err(Stop::Exhausted) => return None,
                Err(Stop::Subdivide) => None,
            };
            factors.push(pair);
        }
        if let Some((_, second, residual)) =
            factors[depth].filter(|(x, y, _)| is_equal(x * center, y * center, STANDARD_PRECISION))
        {
            // Restore the addition order of recursive bisection.
            let mut value = second.mul_add(center, residual * center);
            let mut level = depth;
            while sums.last().is_some_and(|&(d, _)| d == level) {
                let (_, left) = sums.pop()?;
                value += left;
                level -= 1;
            }
            sums.push((level, value));
        } else {
            pending.push((mid, hi, depth + 1));
            pending.push((lo, mid, depth + 1));
        }
    }
    Some(sign * sums.pop()?.1)
}

/// Locate a single jump as seen by the adaptive rule. For branches
/// which are affine, the first two stages are exact on each side.
/// Subdivide only the interval whose samples still straddle the jump.
/// In particular a jump within the unsampled end of an interval does
/// not move its estimated area. None means the work allowance ran out.
pub(super) fn sampled_cut(
    mut low: f64,
    mut high: f64,
    left: impl Fn(f64) -> Option<bool>,
) -> Option<f64> {
    // The outermost five-point abscissa in a half-interval.
    let margin = (1. + ABSCISSAS_5[0]) * 0.25;
    for _ in 0..MAX_GAUSS_QUAD_CALLS {
        let inset = (high - low) * margin;
        if !left(low + inset)? {
            return Some(low);
        }
        if left(high - inset)? {
            return Some(high);
        }
        let mid = (low + high) * 0.5;
        if mid == low || mid == high {
            return Some(mid);
        }
        if left(mid)? {
            low = mid;
        } else {
            high = mid;
        }
    }
    None
}

/// Single interval of a sampled antiderivative (AlgoIntegralDefinite.doGaussQuadSimple).
pub(super) fn simple_gauss(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    try_simple_gauss(&|x| Some(f(x)), a, b).unwrap_or(f64::NAN)
}

pub(super) fn try_simple_gauss(f: &impl Fn(f64) -> Option<f64>, a: f64, b: f64) -> Option<f64> {
    let run = |nodes: &[f64], weights: &[f64]| match integrate(f, a, b, nodes, weights) {
        Ok(v) => Some(v),
        Err(Stop::Subdivide) => Some(f64::NAN),
        Err(Stop::Exhausted) => None,
    };
    let first = run(&ABSCISSAS_3, &WEIGHTS_3)?;
    if first.is_nan() {
        return Some(f64::NAN);
    }
    let second = run(&ABSCISSAS_5, &WEIGHTS_5)?;
    Some(if is_equal(first, second, 1e-5) {
        second
    } else {
        f64::NAN
    })
}

/// One integrator run over `[min, max]`. `Err` stands for the exceptions
/// GeoGebra swallows (the evaluation or iteration budget spent), which send
/// the caller into the bisection.
fn integrate(
    f: &impl Fn(f64) -> Option<f64>,
    min: f64,
    max: f64,
    abscissas: &[f64],
    weights: &[f64],
) -> Result<f64, Stop> {
    let mut evals = 0;
    refine(abscissas.len(), |n| {
        stage(f, min, max, n, abscissas, weights, &mut evals)
    })
}

fn refine(order: usize, mut estimate: impl FnMut(usize) -> Result<f64, Stop>) -> Result<f64, Stop> {
    let mut iterations = 0;
    let mut oldt = estimate(1)?;
    let mut n = 2;
    loop {
        let t = estimate(n)?;
        let delta = (t - oldt).abs();
        let relative = RELATIVE_ACCURACY * (oldt.abs() + t.abs()) * 0.5;
        let convergence = if relative.is_nan() {
            relative
        } else {
            ABSOLUTE_ACCURACY.max(relative)
        };
        if iterations + 1 >= MINIMAL_ITERATIONS && delta <= convergence {
            return Ok(t);
        }
        // grow the interval count, at most fourfold but always a little
        let ratio = (delta / convergence).powf(0.5 / order as f64);
        let ratio = if ratio.is_nan() {
            ratio
        } else {
            ratio.min(4.0)
        };
        n = (((ratio * n as f64) as i32).max(n as i32 + 1)) as usize;
        oldt = t;
        if iterations >= MAXIMAL_ITERATIONS {
            return Err(Stop::Subdivide);
        }
        iterations += 1;
    }
}

/// One `stage`: the rule applied to `n` equal subintervals of `[min, max]`.
/// Counts evaluations and gives up when the budget is spent.
fn stage(
    f: &impl Fn(f64) -> Option<f64>,
    min: f64,
    max: f64,
    n: usize,
    abscissas: &[f64],
    weights: &[f64],
    evals: &mut usize,
) -> Result<f64, Stop> {
    let step = (max - min) / n as f64;
    let half_step = step / 2.0;
    let mut mid = min + half_step;
    let mut sum = 0.0;
    for _ in 0..n {
        for j in 0..abscissas.len() {
            if *evals >= MAX_EVALUATIONS {
                return Err(Stop::Subdivide);
            }
            *evals += 1;
            sum += weights[j] * f(mid + half_step * abscissas[j]).ok_or(Stop::Exhausted)?;
        }
        mid += step;
    }
    Ok(half_step * sum)
}

/// `DoubleUtil.isEqual(x, y, eps)`.
fn is_equal(x: f64, y: f64, eps: f64) -> bool {
    x == y || (x - eps) < y && y < (x + eps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_denied_sample_ends_the_rule_and_all_pending_subdivisions() {
        for limit in 0..20 {
            let calls = std::cell::Cell::new(0);
            let area = try_numeric_integration(
                &|x| {
                    let n = calls.get();
                    calls.set(n + 1);
                    (n < limit).then(|| (17. * x).sin())
                },
                0.,
                2.,
            );
            assert!(area.is_nan());
            assert_eq!(calls.get(), limit + 1);
        }
    }

    fn ellipse(a: f64, b: f64) -> ConicData {
        let mut d = ConicData::new();
        d.half_axes = [a, b];
        d
    }

    /// The published values the constants above carry.
    #[test]
    fn the_rules_are_the_standard_gauss_legendre_values() {
        let sqrt70 = 70.0_f64.sqrt();
        assert_eq!(ABSCISSAS_3[0], -(0.6_f64).sqrt());
        assert_eq!(ABSCISSAS_3[2], (0.6_f64).sqrt());
        assert_eq!(WEIGHTS_3[0], 5.0 / 9.0);
        assert_eq!(WEIGHTS_3[1], 8.0 / 9.0);
        assert_eq!(ABSCISSAS_5[0], -((35.0 + 2.0 * sqrt70) / 63.0).sqrt());
        assert_eq!(ABSCISSAS_5[1], -((35.0 - 2.0 * sqrt70) / 63.0).sqrt());
        assert_eq!(WEIGHTS_5[0], (322.0 - 13.0 * sqrt70) / 900.0);
        assert_eq!(WEIGHTS_5[1], (322.0 + 13.0 * sqrt70) / 900.0);
        assert_eq!(WEIGHTS_5[2], 0.5688888888888889);
    }

    #[test]
    fn a_circle_gives_radius_times_angle() {
        let d = ellipse(2.0, 2.0);
        let l = arc_length(&d, 0.5, 2.0);
        assert!((l - 3.0).abs() < 1e-14, "{l}");
        // through 0
        let l = arc_length(&d, 6.0, 0.5);
        assert!((l - 2.0 * (0.5 + 2.0 * PI - 6.0)).abs() < 1e-13, "{l}");
    }

    /// A whole ellipse: the quadrature leaves this about `1.2e-8` away from
    /// the true circumference `4 a E(e^2 = 3/4) = 9.688448220547675`, just
    /// like GeoGebra (see the module docs).
    #[test]
    fn the_whole_ellipse_matches_geogebra() {
        let d = ellipse(2.0, 1.0);
        let l = arc_length(&d, 0.0, 2.0 * PI);
        assert_eq!(l, 9.688_448_232_270_204, "{l}");
        assert!((l - 9.688_448_220_547_675).abs() < 1e-7, "{l}");
    }

    /// The arc golden case `transform-shear-043`: a sector sheared off a
    /// circle of radius `|AB| = 1.4867750334196497` by the factor `1.7`,
    /// which GeoGebra measures as `9.632979685471179`.
    #[test]
    fn a_sheared_sector_matches_the_golden_length() {
        let r = 1.486_775_033_419_649_7_f64;
        let k = 1.7_f64;
        let root = k * (k * k + 4.0).sqrt();
        let ha = r * ((2.0 + k * k + root) / 2.0).sqrt();
        let hb = r * ((2.0 + k * k - root) / 2.0).sqrt();
        let d = ellipse(ha, hb);
        let l = arc_length(&d, 2.255_451_314_067_568, 0.937_359_868_014_256_4);
        assert!((l - 9.632_979_685_471_179).abs() < 1e-12, "{l}");
    }

    /// The budgets keep even an extreme ellipse finite and quick.
    #[test]
    fn an_extreme_ellipse_stays_within_the_budgets() {
        let d = ellipse(1e6, 1e-6);
        let l = arc_length(&d, 0.0, PI_2);
        assert!(l.is_finite() || l.is_nan(), "{l}");
    }
}
