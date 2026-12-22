// Translated from Apache Commons Math 3.6 (Apache License 2.0) as GeoGebra
// links it: the `org.apache:math-cross-platform:3.6.3` build pinned by
// gradle/libs.versions.toml at GeoGebra commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74. The classes are
// `special.Gamma`, `special.Beta`, `special.Erf`, `util.ContinuedFraction`,
// `distribution.GammaDistribution`, `distribution.TDistribution`,
// `distribution.AbstractRealDistribution`, `analysis.solvers.BrentSolver`
// and `util.FastMath` (inverse hyperbolic functions).
// That build calls `java.lang.Math`, not `FastMath`.

//! Special functions and continuous distributions of GeoGebra's math
//! library. `None` stands for an exception the library throws, which the
//! reference turns into an undefined result. `MyMath2` and `MyDouble` of
//! GeoGebra (EUPL 1.2) call these routines for `erf`, `psi`, `polygamma`,
//! `beta`, `gamma(a, x)` and `gammaRegularized`.

use std::f64::consts::{E, PI};

use super::{carrier_deadline, charge_carrier_units, math};

/// `Gamma.LANCZOS_G`.
const LANCZOS_G: f64 = 607.0 / 128.0;
/// `Gamma.LANCZOS`.
const LANCZOS: [f64; 15] = [
    0.999_999_999_999_997_1,
    57.156_235_665_862_92,
    -59.597_960_355_475_49,
    14.136_097_974_741_746,
    -0.491_913_816_097_620_2,
    3.399_464_998_481_189e-5,
    4.652_362_892_704_858e-5,
    -9.837_447_530_487_956e-5,
    1.580_887_032_249_125e-4,
    -2.102_644_417_241_048_8e-4,
    2.174_396_181_152_126_5e-4,
    -1.643_181_065_367_639e-4,
    8.441_822_398_385_275e-5,
    -2.619_083_840_158_140_8e-5,
    3.689_918_265_953_162_5e-6,
];
/// The default accuracy of `Gamma.regularizedGammaP` and `Q`.
const EPSILON: f64 = 1e-14;
/// The library iterates up to `Integer.MAX_VALUE` times and so can run for
/// hours; the kernel gives up after this many series or continued-fraction
/// terms, or solver evaluations, and leaves the result undefined.
const MAX_ITERATIONS: u32 = 100_000;
/// The evaluation work (see `eval::work_done`) of a series term, of a
/// continued-fraction term and of the rest of a solver evaluation.
const SERIES_STEP: u64 = 1;
const FRACTION_STEP: u64 = 3;
const SOLVER_STEP: u64 = 16;

/// `FastMath.acosh` uses the square directly, including its overflow.
pub(super) fn acosh(x: f64) -> f64 {
    libm::log(x + (x * x - 1.0).sqrt())
}

/// `FastMath.asinh` switches between a logarithm and a short series for
/// small arguments. Preserve the order of the series operations.
pub(super) fn asinh(x: f64) -> f64 {
    let a = x.abs();
    let result = if a > 0.167 {
        libm::log((a * a + 1.0).sqrt() + a)
    } else {
        let terms = if a > 0.097 {
            8
        } else if a > 0.036 {
            6
        } else if a > 0.0036 {
            4
        } else {
            2
        };
        let squared = a * a;
        let mut series = 1.0 / f64::from(2 * terms + 1);
        for n in (1..=terms).rev() {
            let even = f64::from(2 * n);
            series = 1.0 / (even - 1.0) - squared * series * ((even - 1.0) / even);
        }
        a * series
    };
    result.copysign(x)
}

/// `FastMath.atanh` uses the odd Taylor terms for small arguments.
pub(super) fn atanh(x: f64) -> f64 {
    let a = x.abs();
    if a > 0.15 {
        // A negative logarithm argument is outside the domain.
        return (0.5 * libm::log((1.0 + a) / (1.0 - a))).copysign(x);
    }
    let terms = if a > 0.087 {
        8
    } else if a > 0.031 {
        6
    } else if a > 0.003 {
        4
    } else {
        2
    };
    let squared = a * a;
    let mut series = 1.0 / f64::from(2 * terms + 1);
    for n in (0..terms).rev() {
        series = 1.0 / f64::from(2 * n + 1) + squared * series;
    }
    (a * series).copysign(x)
}

/// `Gamma.lanczos`.
pub(crate) fn lanczos(x: f64) -> f64 {
    let mut sum = 0.0;
    for i in (1..LANCZOS.len()).rev() {
        sum += LANCZOS[i] / (x + i as f64);
    }
    sum + LANCZOS[0]
}

/// `Gamma.logGamma`.
pub(crate) fn log_gamma(x: f64) -> f64 {
    if x.is_nan() || x <= 0.0 {
        f64::NAN
    } else if x < 0.5 {
        log_gamma_1p(x) - libm::log(x)
    } else if x <= 2.5 {
        log_gamma_1p((x - 0.5) - 0.5)
    } else if x <= 8.0 {
        let n = libm::floor(x - 1.5) as i32;
        let mut product = 1.0;
        for i in 1..=n {
            product *= x - f64::from(i);
        }
        log_gamma_1p(x - f64::from(n + 1)) + libm::log(product)
    } else {
        let sum = lanczos(x);
        let tmp = x + LANCZOS_G + 0.5;
        let half_log_2pi = 0.5 * libm::log(2.0 * PI);
        ((x + 0.5) * libm::log(tmp)) - tmp + half_log_2pi + libm::log(sum / x)
    }
}

/// `Gamma.logGamma1p` for `-0.5 <= x <= 1.5`, the range its callers keep to.
fn log_gamma_1p(x: f64) -> f64 {
    -libm::log1p(inv_gamma_1p_m1(x))
}

/// `Gamma.invGamma1pm1`: `1 / Γ(1 + x) - 1` for `-0.5 <= x <= 1.5`.
fn inv_gamma_1p_m1(x: f64) -> f64 {
    const A0: f64 = 6.116_095_104_481_416e-9;
    const A1: f64 = 6.247_308_301_164_655e-9;
    const B: [f64; 8] = [
        0.203_610_414_066_807,
        0.026_620_534_842_894_922,
        4.939_449_793_824_468e-4,
        -8.514_194_324_403_149e-6,
        -6.430_454_817_793_530_5e-6,
        9.926_418_406_727_737e-7,
        -6.077_618_957_228_252e-8,
        1.957_558_366_146_397_4e-10,
    ];
    const P: [f64; 7] = [
        6.116_095_104_481_416e-9,
        6.871_674_113_067_198_6e-9,
        6.820_161_668_496_171e-10,
        4.686_843_322_948_848e-11,
        1.572_833_027_710_446_3e-12,
        -1.249_441_572_276_366_3e-13,
        4.343_529_937_408_594e-15,
    ];
    const Q: [f64; 4] = [
        0.305_696_107_836_522_1,
        0.054_642_130_860_422_966,
        0.004_956_830_093_825_887,
        2.692_369_466_186_361_3e-4,
    ];
    const C: f64 = -0.422_784_335_098_467_13;
    const C0: f64 = std::f64::consts::EULER_GAMMA;
    // C1 to C13.
    const CS: [f64; 13] = [
        -0.655_878_071_520_253_9,
        -0.042_002_635_034_095_24,
        0.166_538_611_382_291_48,
        -0.042_197_734_555_544_33,
        -0.009_621_971_527_876_973,
        0.007_218_943_246_663_1,
        -0.001_165_167_591_859_065_2,
        -2.152_416_741_149_509_8e-4,
        1.280_502_823_881_162e-4,
        -2.013_485_478_078_824e-5,
        -1.250_493_482_142_670_6e-6,
        1.133_027_231_981_696e-6,
        -2.056_338_416_977_607e-7,
    ];
    let t = if x <= 0.5 { x } else { (x - 0.5) - 0.5 };
    // C12 down to C1 after C13.
    let fold = |c13: f64| CS[..12].iter().rev().fold(c13, |c, &k| k + t * c);
    if t < 0.0 {
        let a = A0 + t * A1;
        let b = 1.0 + t * B.iter().rev().skip(1).fold(B[7], |b, &k| k + t * b);
        let c = C + t * fold(CS[12] + t * (a / b));
        if x > 0.5 {
            t * c / x
        } else {
            x * ((c + 0.5) + 0.5)
        }
    } else {
        let p = P.iter().rev().skip(1).fold(P[6], |p, &k| k + t * p);
        let q = 1.0 + t * Q.iter().rev().skip(1).fold(Q[3], |q, &k| k + t * q);
        let c = C0 + t * fold(CS[12] + (p / q) * t);
        if x > 0.5 {
            (t / x) * ((c - 0.5) - 0.5)
        } else {
            x * c
        }
    }
}

/// `MyMath2.gamma` over the library's `logGamma`: undefined at the
/// non-positive integers, by reflection below zero.
pub(crate) fn gamma(x: f64) -> f64 {
    if x <= 0.0 && math::is_equal(x, math::java_round(x) as f64) {
        return f64::NAN;
    }
    if x >= 0.0 {
        return libm::exp(log_gamma(x));
    }
    -PI / (x * libm::exp(log_gamma(-x)) * libm::sin(PI * x))
}

/// `Gamma.SQRT_TWO_PI`.
const SQRT_TWO_PI: f64 = 2.506_628_274_631_000_7;

/// `Gamma.gamma`, which `Beta.logBeta` calls; unlike `MyMath2.gamma` it
/// tests for the non-positive integers exactly.
fn library_gamma(x: f64) -> f64 {
    if x == libm::rint(x) && x <= 0.0 {
        return f64::NAN;
    }
    let abs = x.abs();
    if abs <= 20.0 {
        if x >= 1.0 {
            // Gamma(x) = (x - 1) ... (x - n) Gamma(x - n).
            let mut product = 1.0;
            let mut t = x;
            while t > 2.5 {
                t -= 1.0;
                product *= t;
            }
            product / (1.0 + inv_gamma_1p_m1(t - 1.0))
        } else {
            // Gamma(x) = Gamma(x + n + 1) / (x (x + 1) ... (x + n)).
            let mut product = x;
            let mut t = x;
            while t < -0.5 {
                t += 1.0;
                product *= t;
            }
            1.0 / (product * (1.0 + inv_gamma_1p_m1(t)))
        }
    } else {
        let y = abs + LANCZOS_G + 0.5;
        let gamma_abs =
            SQRT_TWO_PI / abs * math::java_pow(y, abs + 0.5) * libm::exp(-y) * lanczos(abs);
        if x > 0.0 {
            gamma_abs
        } else {
            -PI / (x * libm::sin(PI * x) * gamma_abs)
        }
    }
}

/// `MyMath2.gammaIncomplete`: the lower incomplete gamma function, `NaN`
/// where the library throws.
pub(crate) fn gamma_incomplete(a: f64, x: f64) -> f64 {
    regularized_gamma_p(a, x).map_or(f64::NAN, |p| p * gamma(a))
}

/// `Gamma.regularizedGammaP(a, x)`, with the default accuracy and
/// iteration bound.
pub(crate) fn regularized_gamma_p(a: f64, x: f64) -> Option<f64> {
    regularized_gamma_p_with(a, x, EPSILON, MAX_ITERATIONS)
}

/// `Gamma.regularizedGammaP(a, x, epsilon, maxIterations)`.
fn regularized_gamma_p_with(a: f64, x: f64, epsilon: f64, max: u32) -> Option<f64> {
    if a.is_nan() || x.is_nan() || a <= 0.0 || x < 0.0 {
        return Some(f64::NAN);
    }
    if x == 0.0 {
        return Some(0.0);
    }
    if x >= a + 1.0 {
        return Some(1.0 - regularized_gamma_q_with(a, x, epsilon, max)?);
    }
    // The series.
    let mut n = 0.0;
    let mut an = 1.0 / a;
    let mut sum = an;
    let end = carrier_deadline();
    while (an / sum).abs() > epsilon && n < f64::from(max) && sum < f64::INFINITY {
        if !charge_carrier_units(end, SERIES_STEP) {
            return None;
        }
        n += 1.0;
        an *= x / (a + n);
        sum += an;
    }
    if n >= f64::from(max) {
        None
    } else if sum.is_infinite() {
        Some(1.0)
    } else {
        Some(libm::exp(-x + (a * libm::log(x)) - log_gamma(a)) * sum)
    }
}

/// `Gamma.regularizedGammaQ(a, x)`.
fn regularized_gamma_q_with(a: f64, x: f64, epsilon: f64, max: u32) -> Option<f64> {
    if a.is_nan() || x.is_nan() || a <= 0.0 || x < 0.0 {
        return Some(f64::NAN);
    }
    if x == 0.0 {
        return Some(1.0);
    }
    if x < a + 1.0 {
        return Some(1.0 - regularized_gamma_p_with(a, x, epsilon, max)?);
    }
    let fraction = continued_fraction(
        |n, x| ((2.0 * n) + 1.0) - a + x,
        |n, _| n * (a - n),
        x,
        epsilon,
        max,
    )?;
    Some(libm::exp(-x + (a * libm::log(x)) - log_gamma(a)) * (1.0 / fraction))
}

/// `ContinuedFraction.evaluate` by the modified Lentz algorithm, with the
/// terms `a(n, x)` and `b(n, x)`.
fn continued_fraction(
    a: impl Fn(f64, f64) -> f64,
    b: impl Fn(f64, f64) -> f64,
    x: f64,
    epsilon: f64,
    max: u32,
) -> Option<f64> {
    const SMALL: f64 = 1e-50;
    // `Precision.equals(v, 0, SMALL)`.
    let tiny = |v: f64| if v.abs() <= SMALL { SMALL } else { v };
    let mut h_prev = tiny(a(0.0, x));
    let mut d_prev = 0.0;
    let mut c_prev = h_prev;
    let mut h = h_prev;
    let mut n = 1;
    let end = carrier_deadline();
    while n < max {
        if !charge_carrier_units(end, FRACTION_STEP) {
            return None;
        }
        let (an, bn) = (a(f64::from(n), x), b(f64::from(n), x));
        let d = 1.0 / tiny(an + bn * d_prev);
        let c = tiny(an + bn / c_prev);
        let delta = c * d;
        h = h_prev * delta;
        if !h.is_finite() {
            return None;
        }
        if (delta - 1.0).abs() < epsilon {
            break;
        }
        d_prev = d;
        c_prev = c;
        h_prev = h;
        n += 1;
    }
    (n < max).then_some(h)
}

/// `Erf.erf(x)` of commons-math, as `MyDouble.erf` calls it through
/// `MyMath2.erf(0, 1, x)`: the regularized gamma function of `x²` to the
/// accuracy 1e-15 in at most 10000 steps, `NaN` where the library would
/// not converge and `-1`, `1` or `NaN` by the catch of `MyMath2.erf`.
pub(crate) fn erf(x: f64) -> f64 {
    if x.abs() > 40.0 {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    let ret = regularized_gamma_p_with(0.5, x * x, 1.0e-15, 10_000);
    match ret {
        Some(ret) if x < 0.0 => -ret,
        Some(ret) => ret,
        None if x < -20.0 => -1.0,
        None if x > 20.0 => 1.0,
        None => f64::NAN,
    }
}

/// `GammaDistribution(shape, scale)`.
pub(crate) struct GammaDistribution {
    shape: f64,
    scale: f64,
    shifted_shape: f64,
    density_prefactor1: f64,
    density_prefactor2: f64,
    min_y: f64,
    max_log_y: f64,
}

impl GammaDistribution {
    /// `None` for a non-positive shape or scale; `NaN` passes the check.
    pub(crate) fn new(shape: f64, scale: f64) -> Option<Self> {
        if shape <= 0.0 || scale <= 0.0 {
            return None;
        }
        let shifted_shape = shape + LANCZOS_G + 0.5;
        let aux = E / (2.0 * PI * shifted_shape);
        let density_prefactor2 = shape * aux.sqrt() / lanczos(shape);
        let density_prefactor1 = density_prefactor2 / scale
            * math::java_pow(shifted_shape, -shape)
            * libm::exp(shape + LANCZOS_G);
        let log_max = libm::log(f64::MAX);
        Some(Self {
            shape,
            scale,
            shifted_shape,
            density_prefactor1,
            density_prefactor2,
            min_y: shape + LANCZOS_G - log_max,
            max_log_y: log_max / (shape - 1.0),
        })
    }

    pub(crate) fn density(&self, x: f64) -> f64 {
        if x < 0.0 {
            return 0.0;
        }
        let y = x / self.scale;
        if y <= self.min_y || libm::log(y) >= self.max_log_y {
            // The direct formula would overflow; use logarithms.
            let aux1 = (y - self.shifted_shape) / self.shifted_shape;
            let aux2 = self.shape * (libm::log1p(aux1) - aux1);
            let aux3 = -y * (LANCZOS_G + 0.5) / self.shifted_shape + LANCZOS_G + aux2;
            return self.density_prefactor2 / x * libm::exp(aux3);
        }
        self.density_prefactor1 * libm::exp(-y) * math::java_pow(y, self.shape - 1.0)
    }

    pub(crate) fn cumulative_probability(&self, x: f64) -> Option<f64> {
        if x <= 0.0 {
            Some(0.0)
        } else {
            regularized_gamma_p(self.shape, x / self.scale)
        }
    }

    /// `AbstractRealDistribution.inverseCumulativeProbability` with the
    /// support `[0, ∞)`, the mean `shape * scale` and the variance
    /// `shape * scale²`.
    pub(crate) fn inverse_cumulative_probability(&self, p: f64) -> Option<f64> {
        let mean = self.shape * self.scale;
        let variance = self.shape * self.scale * self.scale;
        inverse_cumulative_probability(
            |x| self.cumulative_probability(x),
            p,
            0.0,
            mean,
            variance.sqrt(),
        )
    }
}

/// `Beta.HALF_LOG_TWO_PI`.
const HALF_LOG_TWO_PI: f64 = 0.918_938_533_204_672_7;
/// `Beta.DELTA`: the coefficients of the series of `Δ`, the error of
/// Stirling's approximation of the log-gamma function.
const DELTA: [f64; 15] = [
    0.083_333_333_333_333_33,
    -2.777_777_777_777_778e-5,
    7.936_507_936_507_937e-8,
    -5.952_380_952_380_953e-10,
    8.417_508_417_508_329e-12,
    -1.917_526_917_518_546e-13,
    6.410_256_405_103_255e-15,
    -2.955_065_141_253_382e-16,
    1.796_437_163_594_022_5e-17,
    -1.392_289_646_616_277_9e-18,
    1.338_028_550_140_209e-19,
    -1.542_460_098_679_661e-20,
    1.977_019_929_809_574_3e-21,
    -2.340_656_647_939_970_4e-22,
    1.713_480_149_663_986e-23,
];

/// `Beta.regularizedBeta(x, a, b)` with the default accuracy; the
/// continued fraction gives up after the kernel's step limit.
pub(crate) fn regularized_beta(x: f64, a: f64, b: f64) -> Option<f64> {
    if x.is_nan() || a.is_nan() || b.is_nan() || !(0.0..=1.0).contains(&x) || a <= 0.0 || b <= 0.0 {
        return Some(f64::NAN);
    }
    if x > (a + 1.0) / (2.0 + b + a) && 1.0 - x <= (b + 1.0) / (2.0 + b + a) {
        return Some(1.0 - regularized_beta(1.0 - x, b, a)?);
    }
    let fraction = continued_fraction(
        |_, _| 1.0,
        |n, x| {
            if n % 2.0 == 0.0 {
                let m = n / 2.0;
                (m * (b - m) * x) / ((a + (2.0 * m) - 1.0) * (a + (2.0 * m)))
            } else {
                let m = (n - 1.0) / 2.0;
                -((a + m) * (a + b + m) * x) / ((a + (2.0 * m)) * (a + (2.0 * m) + 1.0))
            }
        },
        x,
        EPSILON,
        MAX_ITERATIONS,
    )?;
    Some(
        libm::exp((a * libm::log(x)) + (b * libm::log1p(-x)) - libm::log(a) - log_beta(a, b))
            / fraction,
    )
}

/// `MyMath2.betaIncompleteRegularized(a, b, x)`: `NaN` where the library
/// throws.
pub(crate) fn beta_incomplete_regularized(a: f64, b: f64, x: f64) -> f64 {
    regularized_beta(x, a, b).unwrap_or(f64::NAN)
}

/// `Beta.logGammaSum`: `log Γ(a + b)` for `1 <= a, b <= 2`.
fn log_gamma_sum(a: f64, b: f64) -> f64 {
    let x = (a - 1.0) + (b - 1.0);
    if x <= 0.5 {
        log_gamma_1p(1.0 + x)
    } else if x <= 1.5 {
        log_gamma_1p(x) + libm::log1p(x)
    } else {
        log_gamma_1p(x - 1.0) + libm::log(x * (1.0 + x))
    }
}

/// `Beta.logGammaMinusLogGammaSum`: `log Γ(b) - log Γ(a + b)` for
/// `a >= 0` and `b >= 10`.
fn log_gamma_minus_log_gamma_sum(a: f64, b: f64) -> f64 {
    // d = a + b - 0.5
    let (d, w) = if a <= b {
        (b + (a - 0.5), delta_minus_delta_sum(a, b))
    } else {
        (a + (b - 0.5), delta_minus_delta_sum(b, a))
    };
    let u = d * libm::log1p(a / b);
    let v = a * (libm::log(b) - 1.0);
    if u <= v {
        (w - u) - v
    } else {
        (w - v) - u
    }
}

/// `Beta.deltaMinusDeltaSum`: `Δ(b) - Δ(a + b)` for `0 <= a <= b` and
/// `b >= 10`.
fn delta_minus_delta_sum(a: f64, b: f64) -> f64 {
    let h = a / b;
    let p = h / (1.0 + h);
    let q = 1.0 / (1.0 + h);
    let q2 = q * q;
    // s[i] = 1 + q + ... - q^(2i)
    let mut s = [0.0; DELTA.len()];
    s[0] = 1.0;
    for i in 1..s.len() {
        s[i] = 1.0 + (q + q2 * s[i - 1]);
    }
    let sqrt_t = 10.0 / b;
    let t = sqrt_t * sqrt_t;
    let mut w = DELTA[DELTA.len() - 1] * s[s.len() - 1];
    for i in (0..DELTA.len() - 1).rev() {
        w = t * w + DELTA[i] * s[i];
    }
    w * p / b
}

/// `Beta.sumDeltaMinusDeltaSum`: `Δ(p) + Δ(q) - Δ(p + q)` for
/// `p, q >= 10`.
fn sum_delta_minus_delta_sum(p: f64, q: f64) -> f64 {
    let a = p.min(q);
    let b = p.max(q);
    let sqrt_t = 10.0 / a;
    let t = sqrt_t * sqrt_t;
    let mut z = DELTA[DELTA.len() - 1];
    for i in (0..DELTA.len() - 1).rev() {
        z = t * z + DELTA[i];
    }
    z / a + delta_minus_delta_sum(a, b)
}

/// `Beta.logBeta`.
pub(crate) fn log_beta(p: f64, q: f64) -> f64 {
    if p.is_nan() || q.is_nan() || p <= 0.0 || q <= 0.0 {
        return f64::NAN;
    }
    let a = p.min(q);
    let b = p.max(q);
    if a >= 10.0 {
        let w = sum_delta_minus_delta_sum(a, b);
        let h = a / b;
        let c = h / (1.0 + h);
        let u = -(a - 0.5) * libm::log(c);
        let v = b * libm::log1p(h);
        let start = (-0.5 * libm::log(b) + HALF_LOG_TWO_PI) + w;
        if u <= v {
            (start - u) - v
        } else {
            (start - v) - u
        }
    } else if a > 2.0 {
        if b > 1000.0 {
            let n = libm::floor(a - 1.0) as i32;
            let mut product = 1.0;
            let mut reduced = a;
            for _ in 0..n {
                reduced -= 1.0;
                product *= reduced / (1.0 + reduced / b);
            }
            (libm::log(product) - f64::from(n) * libm::log(b))
                + (log_gamma(reduced) + log_gamma_minus_log_gamma_sum(reduced, b))
        } else {
            let mut product1 = 1.0;
            let mut reduced_a = a;
            while reduced_a > 2.0 {
                reduced_a -= 1.0;
                let h = reduced_a / b;
                product1 *= h / (1.0 + h);
            }
            if b < 10.0 {
                let mut product2 = 1.0;
                let mut reduced_b = b;
                while reduced_b > 2.0 {
                    reduced_b -= 1.0;
                    product2 *= reduced_b / (reduced_a + reduced_b);
                }
                libm::log(product1)
                    + libm::log(product2)
                    + (log_gamma(reduced_a)
                        + (log_gamma(reduced_b) - log_gamma_sum(reduced_a, reduced_b)))
            } else {
                libm::log(product1)
                    + log_gamma(reduced_a)
                    + log_gamma_minus_log_gamma_sum(reduced_a, b)
            }
        }
    } else if a >= 1.0 {
        if b > 2.0 {
            if b < 10.0 {
                let mut product = 1.0;
                let mut reduced = b;
                while reduced > 2.0 {
                    reduced -= 1.0;
                    product *= reduced / (a + reduced);
                }
                libm::log(product)
                    + (log_gamma(a) + (log_gamma(reduced) - log_gamma_sum(a, reduced)))
            } else {
                log_gamma(a) + log_gamma_minus_log_gamma_sum(a, b)
            }
        } else {
            log_gamma(a) + log_gamma(b) - log_gamma_sum(a, b)
        }
    } else if b >= 10.0 {
        log_gamma(a) + log_gamma_minus_log_gamma_sum(a, b)
    } else {
        libm::log(library_gamma(a) * library_gamma(b) / library_gamma(a + b))
    }
}

/// `TDistribution(degreesOfFreedom)`.
pub(crate) struct TDistribution {
    freedom: f64,
    factor: f64,
}

impl TDistribution {
    /// `None` for non-positive degrees of freedom; `NaN` passes the check.
    pub(crate) fn new(freedom: f64) -> Option<Self> {
        if freedom <= 0.0 {
            return None;
        }
        let factor = log_gamma((freedom + 1.0) / 2.0)
            - 0.5 * (libm::log(PI) + libm::log(freedom))
            - log_gamma(freedom / 2.0);
        Some(Self { freedom, factor })
    }

    pub(crate) fn density(&self, x: f64) -> f64 {
        let n = self.freedom;
        libm::exp(self.factor - (n + 1.0) / 2.0 * libm::log(1.0 + x * x / n))
    }

    pub(crate) fn cumulative_probability(&self, x: f64) -> Option<f64> {
        if x == 0.0 {
            return Some(0.5);
        }
        let n = self.freedom;
        let t = regularized_beta(n / (n + (x * x)), 0.5 * n, 0.5)?;
        Some(if x < 0.0 { 0.5 * t } else { 1.0 - 0.5 * t })
    }

    /// `AbstractRealDistribution.inverseCumulativeProbability` over the
    /// whole line, with the mean 0 above one degree of freedom and the
    /// variance `n / (n - 2)` above two (infinite between one and two).
    pub(crate) fn inverse_cumulative_probability(&self, p: f64) -> Option<f64> {
        let n = self.freedom;
        let mean = if n > 1.0 { 0.0 } else { f64::NAN };
        let variance = if n > 2.0 {
            n / (n - 2.0)
        } else if n > 1.0 && n <= 2.0 {
            f64::INFINITY
        } else {
            f64::NAN
        };
        inverse_cumulative_probability(
            |x| self.cumulative_probability(x),
            p,
            f64::NEG_INFINITY,
            mean,
            variance.sqrt(),
        )
    }
}

/// `MyMath2.betaIncomplete` (`regularized` false) and
/// `betaIncompleteRegularized`: the regularized incomplete beta function,
/// times `beta(a, b)` for the incomplete one; `NaN` where the library
/// throws.
pub(crate) fn beta_incomplete(regularized: bool, a: f64, b: f64, x: f64) -> f64 {
    let value = beta_incomplete_regularized(a, b, x);
    if regularized {
        value
    } else {
        value * beta(a, b)
    }
}

/// `MyMath2.beta(a, b)`: `exp(Beta.logBeta(a, b))`, or the quotient of
/// library gamma functions where that is not finite.
pub(crate) fn beta(a: f64, b: f64) -> f64 {
    let value = libm::exp(log_beta(a, b));
    if value.is_finite() {
        value
    } else {
        library_gamma(a) * library_gamma(b) / library_gamma(a + b)
    }
}

/// `FDistribution(numeratorDegreesOfFreedom, denominatorDegreesOfFreedom)`.
pub(crate) struct FDistribution {
    numerator: f64,
    denominator: f64,
}

impl FDistribution {
    /// `None` for non-positive degrees of freedom; `NaN` passes the check.
    pub(crate) fn new(numerator: f64, denominator: f64) -> Option<Self> {
        if numerator <= 0.0 || denominator <= 0.0 {
            return None;
        }
        Some(Self {
            numerator,
            denominator,
        })
    }

    /// `exp(logDensity(x))`; at x = 0 the logarithms cancel to `NaN`.
    pub(crate) fn density(&self, x: f64) -> f64 {
        let (n, m) = (self.numerator, self.denominator);
        let nhalf = n / 2.0;
        let mhalf = m / 2.0;
        let logx = libm::log(x);
        let logn = libm::log(n);
        let logm = libm::log(m);
        let lognxm = libm::log(n * x + m);
        libm::exp(
            nhalf * logn + nhalf * logx - logx + mhalf * logm
                - nhalf * lognxm
                - mhalf * lognxm
                - log_beta(nhalf, mhalf),
        )
    }

    pub(crate) fn cumulative_probability(&self, x: f64) -> Option<f64> {
        if x <= 0.0 {
            return Some(0.0);
        }
        let (n, m) = (self.numerator, self.denominator);
        regularized_beta((n * x) / (m + n * x), 0.5 * n, 0.5 * m)
    }

    /// `AbstractRealDistribution.inverseCumulativeProbability` with the
    /// support `[0, ∞)`, the mean `m / (m - 2)` above two denominator
    /// degrees of freedom and the variance
    /// `2 m² (n + m - 2) / (n (m - 2)² (m - 4))` above four.
    pub(crate) fn inverse_cumulative_probability(&self, p: f64) -> Option<f64> {
        let (n, m) = (self.numerator, self.denominator);
        let mean = if m > 2.0 { m / (m - 2.0) } else { f64::NAN };
        let variance = if m > 4.0 {
            let lowered = m - 2.0;
            (2.0 * (m * m) * (n + m - 2.0)) / (n * (lowered * lowered) * (m - 4.0))
        } else {
            f64::NAN
        };
        inverse_cumulative_probability(
            |x| self.cumulative_probability(x),
            p,
            0.0,
            mean,
            variance.sqrt(),
        )
    }
}

/// `AbstractRealDistribution.inverseCumulativeProbability` for a connected
/// support with no upper bound; `lower` is finite or minus infinity.
fn inverse_cumulative_probability(
    cumulative: impl Fn(f64) -> Option<f64>,
    p: f64,
    lower: f64,
    mean: f64,
    deviation: f64,
) -> Option<f64> {
    // A NaN passes the library's check but finds no bracket later.
    if !(0.0..=1.0).contains(&p) {
        return None;
    }
    if p == 0.0 {
        return Some(lower);
    }
    if p == 1.0 {
        return Some(f64::INFINITY);
    }
    let chebyshev = mean.is_finite() && deviation.is_finite();
    // The library doubles the bounds without limit; the kernel gives up.
    let widen = |mut bound: f64, outside: &dyn Fn(f64) -> Option<bool>| {
        let mut steps = 0;
        while outside(bound)? {
            bound *= 2.0;
            steps += 1;
            if steps > MAX_ITERATIONS {
                return None;
            }
        }
        Some(bound)
    };
    let lower = if lower == f64::NEG_INFINITY {
        if chebyshev {
            mean - deviation * ((1.0 - p) / p).sqrt()
        } else {
            widen(-1.0, &|x| Some(cumulative(x)? >= p))?
        }
    } else {
        lower
    };
    let upper = if chebyshev {
        mean + deviation * (p / (1.0 - p)).sqrt()
    } else {
        widen(1.0, &|x| Some(cumulative(x)? < p))?
    };
    brent_solve(|x| Some(cumulative(x)? - p), lower, upper, 1e-9)
}

/// `UnivariateSolverUtils.solve`: a `BrentSolver` with the absolute
/// accuracy `absolute`, the default relative accuracy 1e-14 and function
/// value accuracy 1e-15, started at the middle of `[min, max]`.
fn brent_solve(f: impl Fn(f64) -> Option<f64>, min: f64, max: f64, absolute: f64) -> Option<f64> {
    const FUNCTION_ACCURACY: f64 = 1e-15;
    let evaluations = std::cell::Cell::new(0);
    let end = carrier_deadline();
    let f = |x: f64| {
        evaluations.set(evaluations.get() + 1);
        if evaluations.get() > MAX_ITERATIONS || !charge_carrier_units(end, SOLVER_STEP) {
            return None;
        }
        f(x)
    };
    let initial = min + 0.5 * (max - min);
    // `verifySequence`.
    if min >= initial || initial >= max {
        return None;
    }
    let y_initial = f(initial)?;
    if y_initial.abs() <= FUNCTION_ACCURACY {
        return Some(initial);
    }
    let y_min = f(min)?;
    if y_min.abs() <= FUNCTION_ACCURACY {
        return Some(min);
    }
    if y_initial * y_min < 0.0 {
        return brent(&f, min, initial, y_min, y_initial, absolute);
    }
    let y_max = f(max)?;
    if y_max.abs() <= FUNCTION_ACCURACY {
        return Some(max);
    }
    if y_initial * y_max < 0.0 {
        return brent(&f, initial, max, y_initial, y_max, absolute);
    }
    None
}

/// `BrentSolver.brent`.
pub(crate) fn brent(
    f: &impl Fn(f64) -> Option<f64>,
    lo: f64,
    hi: f64,
    f_lo: f64,
    f_hi: f64,
    t: f64,
) -> Option<f64> {
    const RELATIVE: f64 = 1e-14;
    let (mut a, mut fa, mut b, mut fb) = (lo, f_lo, hi, f_hi);
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    loop {
        if fc.abs() < fb.abs() {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol = 2.0 * RELATIVE * b.abs() + t;
        let m = 0.5 * (c - b);
        // `Precision.equals(fb, 0)` allows one unit in the last place.
        if m.abs() <= tol || fb.abs() <= f64::from_bits(1) {
            return Some(b);
        }
        if e.abs() < tol || fa.abs() <= fb.abs() {
            // Force bisection.
            d = m;
            e = d;
        } else {
            let mut s = fb / fa;
            let mut p;
            let mut q;
            if a == c {
                // Linear interpolation.
                p = 2.0 * m * s;
                q = 1.0 - s;
            } else {
                // Inverse quadratic interpolation.
                q = fa / fc;
                let r = fb / fc;
                p = s * (2.0 * m * q * (q - r) - (b - a) * (r - 1.0));
                q = (q - 1.0) * (r - 1.0) * (s - 1.0);
            }
            if p > 0.0 {
                q = -q;
            } else {
                p = -p;
            }
            s = e;
            e = d;
            if p >= 1.5 * m * q - (tol * q).abs() || p >= (0.5 * s * q).abs() {
                d = m;
                e = d;
            } else {
                d = p / q;
            }
        }
        a = b;
        fa = fb;
        if d.abs() > tol {
            b += d;
        } else if m > 0.0 {
            b += tol;
        } else {
            b -= tol;
        }
        fb = f(b)?;
        if (fb > 0.0 && fc > 0.0) || (fb <= 0.0 && fc <= 0.0) {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_gamma_matches_the_library() {
        // Values of commons-math 3.6 `Gamma.logGamma`.
        assert_eq!(log_gamma(1.0), 0.0);
        assert!((log_gamma(0.5) - 0.572_364_942_924_700_1).abs() < 1e-15);
        assert!((log_gamma(5.0) - 24f64.ln()).abs() < 1e-14);
        assert!((log_gamma(20.0) - 39.339_884_187_199_495).abs() < 1e-13);
        assert!(log_gamma(0.0).is_nan());
    }

    #[test]
    fn regularized_gamma_takes_both_branches() {
        let p = regularized_gamma_p(2.0, 1.0 / 3.0).unwrap();
        assert!((p - 0.044_624_919_234_947_65).abs() < 1e-15);
        let p = regularized_gamma_p(2.0, 10.0).unwrap();
        assert!((p - 0.999_500_600_772_612_7).abs() < 1e-15);
        assert!(regularized_gamma_p(2.0, f64::INFINITY).is_none());
        assert!(regularized_gamma_p(-1.0, 1.0).unwrap().is_nan());
    }

    #[test]
    fn t_distribution_matches_closed_forms() {
        // One degree of freedom is the Cauchy distribution, two have
        // F(x) = 1/2 + x / (2 sqrt(2 + x²)).
        let cauchy = TDistribution::new(1.0).unwrap();
        assert!((cauchy.cumulative_probability(1.0).unwrap() - 0.75).abs() < 1e-15);
        assert!((cauchy.density(0.0) - 1.0 / PI).abs() < 1e-15);
        let two = TDistribution::new(2.0).unwrap();
        let x: f64 = 1.5;
        let closed = 0.5 + x / (2.0 * (2.0 + x * x).sqrt());
        assert!((two.cumulative_probability(x).unwrap() - closed).abs() < 1e-15);
        assert!((two.inverse_cumulative_probability(closed).unwrap() - x).abs() < 1e-8);
        assert_eq!(
            two.inverse_cumulative_probability(0.0),
            Some(f64::NEG_INFINITY)
        );
        assert!(TDistribution::new(0.0).is_none());
        // Large degrees of freedom take the series branches of `logBeta`.
        // Values recorded from GeoGebra (`probability-tdistribution-001`).
        let many = TDistribution::new(25.0).unwrap();
        let p = many.cumulative_probability(-3.0).unwrap();
        assert!((p - 0.003_019_089_782_571_740_5).abs() < 1e-17);
        let d = many.density(-3.0);
        assert!((d - 0.007_253_748_071_247_079).abs() < 1e-17);
        assert!((log_beta(0.5, 0.5) - PI.ln()).abs() < 1e-15);
    }

    #[test]
    fn gamma_quantile_inverts_the_distribution() {
        let d = GammaDistribution::new(2.0, 3.0).unwrap();
        let q = d.inverse_cumulative_probability(0.5).unwrap();
        assert!((q - 5.035_040_970_049_985).abs() < 1e-9);
        assert_eq!(d.inverse_cumulative_probability(0.0), Some(0.0));
        assert_eq!(d.inverse_cumulative_probability(1.0), Some(f64::INFINITY));
        assert!(d.inverse_cumulative_probability(1.5).is_none());
        assert!(GammaDistribution::new(0.0, 1.0).is_none());
    }
}
