//! `zeta(x)` (`Operation.ZETA`) and `LambertW(x[, branch])`
//! (`Operation.LAMBERTW`) of a real number.
//!
//! The reference computes them with vendored GPL code (`mathIT.Riemann`, a
//! port of GSL's `lambert.c`). These are independent implementations of the
//! same functions from the published mathematics: Borwein's alternating
//! series for zeta ("An efficient algorithm for the Riemann zeta function",
//! 1991, algorithm 2) with the reflection formula, and Halley's iteration
//! for the Lambert W function. Both agree with the reference far within the
//! golden tolerance. The cases the reference treats apart are kept: the pole
//! and zero within `1e-6` (`Riemann.EPSILON`), the zeros at negative even
//! numbers (`MyMath2.zeta`), 1 above 56, and the branch choice of
//! `MyDouble.lambertW`.

use super::math;

/// Terms of Borwein's series: its error is below `3 / (3 + √8)^N`.
const BORWEIN_TERMS: usize = 48;

/// `MyMath2.zeta`: the Riemann zeta function of a real number.
pub(crate) fn zeta(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 && math::is_integer(x / 2.0) {
        return 0.0;
    }
    zeta_real(x, 0)
}

fn zeta_real(x: f64, depth: u8) -> f64 {
    const EPSILON: f64 = 1e-6;
    if (x - 1.0).abs() < EPSILON {
        return f64::INFINITY;
    }
    if x.abs() < EPSILON {
        return -0.5;
    }
    if x < 0.0 && (x % 2.0).abs() < EPSILON {
        return 0.0;
    }
    if x < 0.0 {
        if depth > 0 {
            return f64::NAN;
        }
        // zeta(x) = 2^x π^(x - 1) sin(π x / 2) Γ(1 - x) zeta(1 - x)
        let pi = std::f64::consts::PI;
        let chi = 2f64.powf(x)
            * pi.powf(x - 1.0)
            * libm::sin(pi * x / 2.0)
            * super::special::gamma(1.0 - x);
        return chi * zeta_real(1.0 - x, depth + 1);
    }
    if x > 56.0 {
        return 1.0;
    }
    borwein(x)
}

/// zeta(x) = -1 / (d_n (1 - 2^(1 - x))) Σ_{k<n} (-1)^k (d_k - d_n) / (k + 1)^x
/// with d_k = n Σ_{i≤k} (n + i - 1)! 4^i / ((n - i)! (2i)!).
fn borwein(x: f64) -> f64 {
    let n = BORWEIN_TERMS;
    let mut d = [0.0f64; BORWEIN_TERMS + 1];
    let mut term = 1.0 / n as f64;
    let mut sum = term;
    d[0] = n as f64 * sum;
    for (i, slot) in d.iter_mut().enumerate().skip(1) {
        let i_f = i as f64;
        let n_f = n as f64;
        term *= 4.0 * (n_f + i_f - 1.0) * (n_f - i_f + 1.0) / ((2.0 * i_f) * (2.0 * i_f - 1.0));
        sum += term;
        *slot = n_f * sum;
    }
    let dn = d[n];
    let mut series = 0.0;
    for (k, &dk) in d.iter().enumerate().take(n) {
        let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
        series += sign * (dk - dn) / ((k + 1) as f64).powf(x);
    }
    -series / (dn * (1.0 - 2f64.powf(1.0 - x)))
}

/// `MyDouble.lambertW`: the principal branch for a branch within the
/// standard precision of 0, the lower one for -1, undefined for any other.
/// An undefined branch is 0 (`Operation.LAMBERTW`).
pub(crate) fn lambert_w(x: f64, branch: f64) -> f64 {
    let branch = if branch.is_nan() { 0.0 } else { branch };
    if math::is_equal(branch, 0.0) {
        lambert_w0(x)
    } else if math::is_equal(branch, -1.0) {
        lambert_wm1(x)
    } else {
        f64::NAN
    }
}

const MINUS_INVERSE_E: f64 = -0.367_879_441_171_442_33;

fn lambert_w0(x: f64) -> f64 {
    if x.is_nan() || x < MINUS_INVERSE_E {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x == MINUS_INVERSE_E {
        return -1.0;
    }
    let start = if x < 0.0 {
        // the series at the branch point -1/e
        let p = (2.0 * (std::f64::consts::E * x + 1.0)).sqrt();
        -1.0 + p - p * p / 3.0 + 11.0 / 72.0 * p * p * p
    } else {
        // Winitzki's approximation
        let l = x.ln_1p();
        l * (1.0 - l.ln_1p() / (2.0 + l))
    };
    halley(x, start)
}

fn lambert_wm1(x: f64) -> f64 {
    if x.is_nan() || !(MINUS_INVERSE_E..0.0).contains(&x) {
        return f64::NAN;
    }
    if x == MINUS_INVERSE_E {
        return -1.0;
    }
    let start = if x < -0.25 {
        let p = -(2.0 * (std::f64::consts::E * x + 1.0)).sqrt();
        -1.0 + p - p * p / 3.0 + 11.0 / 72.0 * p * p * p
    } else {
        let l1 = (-x).ln();
        let l2 = (-l1).ln();
        l1 - l2 + l2 / l1
    };
    halley(x, start)
}

/// Halley's iteration for w e^w = x.
fn halley(x: f64, mut w: f64) -> f64 {
    for _ in 0..64 {
        let e = w.exp();
        let f = w * e - x;
        let wp1 = w + 1.0;
        if wp1 == 0.0 {
            break;
        }
        let step = f / (e * wp1 - (w + 2.0) * f / (2.0 * wp1));
        if !step.is_finite() {
            break;
        }
        w -= step;
        if step.abs() <= 4.0 * f64::EPSILON * w.abs().max(1.0) {
            break;
        }
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * b.abs().max(1.0)
    }

    #[test]
    fn zeta_takes_the_values_of_the_reference() {
        assert!(close(zeta(2.0), std::f64::consts::PI.powi(2) / 6.0));
        assert!(close(zeta(-1.0), -1.0 / 12.0));
        assert_eq!(zeta(0.0), -0.5);
        assert_eq!(zeta(1.0), f64::INFINITY);
        assert_eq!(zeta(-2.0), 0.0);
        assert!(close(zeta(0.5), -1.460_354_508_809_586_8));
        assert!(close(zeta(1.5), 2.612_375_348_685_488));
        assert!(close(zeta(20.0), 1.000_000_953_962_033_9));
        assert_eq!(zeta(60.0), 1.0);
        assert!(close(zeta(-0.5), -0.207_886_224_977_354_57));
    }

    #[test]
    fn lambert_w_takes_the_values_of_the_reference() {
        assert!(close(lambert_w(1.0, 0.0), 0.567_143_290_409_783_8));
        assert!(close(lambert_w(10.0, 0.0), 1.745_528_002_740_699_4));
        assert!(close(lambert_w(0.5, 0.0), 0.351_733_711_249_195_84));
        assert_eq!(lambert_w(0.0, 0.0), 0.0);
        assert!(lambert_w(-1.0, 0.0).is_nan());
        assert!(lambert_w(-1.0, -1.0).is_nan());
        assert!(lambert_w(1.0, 1.0).is_nan());
        assert!(close(lambert_w(1.0, f64::NAN), 0.567_143_290_409_783_8));
        assert!(close(lambert_w(-0.2, -1.0), -2.542_641_357_773_526_5));
        assert!(close(lambert_w(-0.3, 0.0), -0.489_402_227_180_214_3));
        assert_eq!(lambert_w(MINUS_INVERSE_E, -1.0), -1.0);
    }
}
