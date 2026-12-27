// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyDouble.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNodeEvaluator.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath2.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoNpR.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The numeric functions of the expression language, with GeoGebra's
//! special cases (`MyDouble`, `MyMath`, `MyMath2`, `DoubleUtil`).
//!
//! Java's `Math` and Rust's `f64` agree on the IEEE operations; where they
//! differ (`Math.pow`, `Math.round`) the Java behaviour is written out here.

use super::special::log_gamma as ln_gamma;
use crate::tol::{MIN_PRECISION, STANDARD_PRECISION};
use std::f64::consts::{E, EULER_GAMMA, FRAC_PI_2, PI};
use std::fmt::Write;

/// `Kernel.PI_180`: one degree in radians.
pub(crate) const PI_180: f64 = PI / 180.0;
/// `Kernel.CONST_180_PI`: one radian in degrees.
const CONST_180_PI: f64 = 180.0 / PI;
/// `Kernel.MAX_DOUBLE_PRECISION`.
const MAX_DOUBLE_PRECISION: f64 = 1e-15;
/// `MyMath.ONE_THIRD`.
const ONE_THIRD: f64 = 1.0 / 3.0;

/// `DoubleUtil.isZero`.
pub(crate) fn is_zero(v: f64) -> bool {
    -STANDARD_PRECISION < v && v < STANDARD_PRECISION
}

/// `DoubleUtil.isEqual(a, b)`.
pub(crate) fn is_equal(a: f64, b: f64) -> bool {
    a == b || ((a - STANDARD_PRECISION) <= b && b <= (a + STANDARD_PRECISION))
}

/// `DoubleUtil.isGreater`.
pub(crate) fn is_greater(a: f64, b: f64) -> bool {
    a > b + STANDARD_PRECISION
}

/// `DoubleUtil.isGreaterEqual`.
pub(crate) fn is_greater_equal(a: f64, b: f64) -> bool {
    a + STANDARD_PRECISION > b
}

/// `DoubleUtil.isEqual(x, y, eps)`.
pub(crate) fn is_equal_eps(x: f64, y: f64, eps: f64) -> bool {
    x == y || ((x - eps) < y && y < (x + eps))
}

/// Java's `Math.round`: `floor(x + 1/2)` computed exactly, saturating to a
/// `long`; `NaN` gives 0.
pub(crate) fn java_round(x: f64) -> i64 {
    let f = x.floor();
    let r = if x - f >= 0.5 { f + 1.0 } else { f };
    r as i64
}

/// `AlgoListElement` narrows the rounded index to a Java `int` first.
pub(super) fn element_index(x: f64) -> i64 {
    i64::from((java_round(x) as i32).wrapping_sub(1))
}

/// `DoubleUtil.isInteger`.
pub(crate) fn is_integer(x: f64) -> bool {
    if !x.is_finite() {
        return false;
    }
    if !(-1e17..=1e17).contains(&x) {
        return true;
    }
    is_equal(x, java_round(x) as f64)
}

/// `DoubleUtil.checkInteger`: snaps to the nearest integer within the
/// standard precision.
pub(crate) fn check_integer(x: f64) -> f64 {
    let r = java_round(x) as f64;
    if (x - r).abs() < STANDARD_PRECISION {
        r
    } else {
        x
    }
}

/// Java's `Math.pow`: unlike `powf`, a `NaN` exponent always gives `NaN`,
/// and so does `(±1)^(±∞)`.
pub(crate) fn java_pow(a: f64, b: f64) -> f64 {
    if b.is_nan() || (a.abs() == 1.0 && b.is_infinite()) {
        return f64::NAN;
    }
    // Use the portable fdlibm algorithm behind Java's StrictMath.pow.
    // Native pow can differ by one ulp, which changes rounded divisor sums.
    libm::pow(a, b)
}

/// `MyDouble.pow(double, double)`: `∞^0` and `1^∞` are undefined.
pub(crate) fn my_pow(a: f64, b: f64) -> f64 {
    if is_zero(b) && (a.is_infinite() || a.is_nan()) {
        return f64::NAN;
    }
    if a == 1.0 && b.is_infinite() {
        return f64::NAN;
    }
    java_pow(a, b)
}

/// `Operation.NROOT` and `MyDouble.powDoubleSgnChange`.
pub(crate) fn nth_root(base: f64, degree: f64) -> f64 {
    let exponent = 1.0 / degree;
    if base < 0.0 && is_integer(degree) && java_round(degree) % 2 == 1 {
        -my_pow(-base, exponent)
    } else {
        my_pow(base, exponent)
    }
}

/// `MyDouble.handlePower` for a number base `Math.E`: `exp` instead of `pow`.
pub(crate) fn is_euler(base: f64) -> bool {
    base == E
}

/// `Kernel.gcd(long, long)` with Java's wrapping arithmetic.
fn gcd(m: i64, n: i64) -> i64 {
    if m == 0 || n == 0 {
        return m.wrapping_abs().max(n.wrapping_abs());
    }
    let (mut p, mut q) = (m, n);
    while p.wrapping_rem(q) != 0 {
        let r = p.wrapping_rem(q);
        p = q;
        q = r;
    }
    q
}

/// `ExpressionNodeEvaluator.negPower` once the numerator `a` and the
/// denominator `b` of the exponent are known to be integers:
/// `x^(a/b) = (x^a)^(1/b)`, a real root for odd `b`.
pub(crate) fn neg_power_integers(base0: f64, a: f64, b: f64) -> Option<f64> {
    let al = java_round(a);
    if !is_equal(a, al as f64) {
        return None;
    }
    let bl = java_round(b);
    if b == 0.0 {
        return Some(f64::NAN);
    }
    if !is_equal(b, bl as f64) {
        return None;
    }
    let g = gcd(al, bl);
    if g == 0 {
        return Some(f64::NAN);
    }
    let al = al.wrapping_div(g);
    let bl = bl.wrapping_div(g);
    let mut base = base0;
    if al != 1 {
        base = java_pow(base, al as f64);
    }
    if base > 0.0 {
        return Some(java_pow(base, 1.0 / bl as f64));
    }
    if bl.wrapping_abs().wrapping_rem(2) == 1 {
        return Some(-java_pow(-base, 1.0 / bl as f64));
    }
    Some(f64::NAN)
}

/// Preserve the low part of the argument and polynomial while reducing
/// to the nearest quadrant. On a level curve a one-bit change in squared
/// distance can alter the branch selected by the Desktop minimum finder
/// (Math.sin and Math.cos on the reference JVM).
pub(super) fn trig(v: f64, cosine: bool) -> f64 {
    use std::f64::consts::FRAC_2_PI;
    if v.abs() > 524_288.0 || !v.is_finite() {
        return if cosine { libm::cos(v) } else { libm::sin(v) };
    }
    // Below 2^-27 both functions round to their leading term.
    if v.abs() < 7.450580596923828e-9 {
        return if cosine { 1.0 } else { v };
    }
    // Successive f64 parts of π/2. When v is the nearest double to
    // n * π/2, even the rounding error of HALF_PI_LOW can exceed many
    // ulps of the residual used by the unsnapped evaluator.
    const HALF_PI_LOW: f64 = 6.123233995736766e-17;
    const HALF_PI_TAIL: f64 = -1.4973849048591698e-33;
    let n = (v * FRAC_2_PI).round();
    let z = (-n).mul_add(FRAC_PI_2, v);
    let r = (-n).mul_add(HALF_PI_LOW, z);
    // If the remainder is tiny, z - r can itself discard its low
    // bits. Carry that subtraction error into the compensated term.
    let delta = z - r;
    let lost = (z - delta) - r;
    let dr = (-n).mul_add(HALF_PI_TAIL, (-n).mul_add(HALF_PI_LOW, delta) + lost);
    let q = ((n as i32) + i32::from(cosine)).rem_euclid(4);
    let sq = r * r;
    let tail = r.mul_add(r, -sq) + 2.0 * r * dr;

    // On [-π/4,π/4], terms from degree eight up contribute less
    // than 4e-6. Use ordinary Horner steps there, keeping the residuals
    // of the four leading coefficients and their products below.
    const fn reciprocal_factorial(mut n: u32) -> f64 {
        let mut d = 1.0;
        while n > 1 {
            d *= n as f64;
            n -= 1;
        }
        1.0 / d
    }
    const SIN_HIGH: [f64; 6] = [
        -reciprocal_factorial(19),
        reciprocal_factorial(17),
        -reciprocal_factorial(15),
        reciprocal_factorial(13),
        -reciprocal_factorial(11),
        reciprocal_factorial(9),
    ];
    const COS_HIGH: [f64; 6] = [
        -reciprocal_factorial(18),
        reciprocal_factorial(16),
        -reciprocal_factorial(14),
        reciprocal_factorial(12),
        -reciprocal_factorial(10),
        reciprocal_factorial(8),
    ];
    // Each low part is the exact signed reciprocal factorial minus
    // its nearest f64, rounded once more to f64.
    const SIN_LOW: [(f64, f64); 4] = [
        (-1.0 / 5040.0, -1.7209558293420705e-22),
        (1.0 / 120.0, 1.1564823173178714e-19),
        (-1.0 / 6.0, -9.25185853854297e-18),
        (1.0, 0.0),
    ];
    const COS_LOW: [(f64, f64); 4] = [
        (-1.0 / 720.0, 5.300543954373577e-20),
        (1.0 / 24.0, 2.3129646346357427e-18),
        (-0.5, 0.0),
        (1.0, 0.0),
    ];
    let (higher, lower) = if q % 2 == 0 {
        (&SIN_HIGH, &SIN_LOW)
    } else {
        (&COS_HIGH, &COS_LOW)
    };
    let mut value = higher[0];
    for &coefficient in &higher[1..] {
        value = value.mul_add(sq, coefficient);
    }
    let mut error = 0.0;
    for &(high, low) in lower {
        let product = value * sq;
        let sum = product + high;
        error = (high - sum + product)
            + (value.mul_add(sq, -product) + value * tail + sq * error + low);
        value = sum;
    }
    let magnitude = if q % 2 == 0 {
        let high = value * r;
        high + ((value.mul_add(r, -high) + error * r) + value * dr)
    } else {
        value + error
    };
    if q < 2 {
        magnitude
    } else {
        -magnitude
    }
}

/// `MyDouble.sin`: zero is snapped for arguments away from zero.
pub(crate) fn sin(v: f64) -> f64 {
    let r = trig(v, false);
    if v.abs() > 0.1 && is_zero(r) {
        0.0
    } else {
        r
    }
}

/// `MyDouble.cos`.
pub(crate) fn cos(v: f64) -> f64 {
    let r = trig(v, true);
    if is_zero(r) {
        0.0
    } else {
        r
    }
}

/// `MyDouble.tan`: undefined at odd multiples of `π/2`.
pub(crate) fn tan(v: f64) -> f64 {
    if is_equal(v.abs() % PI, PI / 2.0) {
        return f64::NAN;
    }
    let r = v.tan();
    if v.abs() > 0.1 && is_zero(r) {
        0.0
    } else {
        r
    }
}

/// `MyMath.csc`.
pub(crate) fn csc(a: f64) -> f64 {
    let s = a.sin();
    if is_zero(s) {
        f64::NAN
    } else {
        1.0 / s
    }
}

/// `MyMath.sec`.
pub(crate) fn sec(a: f64) -> f64 {
    let c = a.cos();
    if is_zero(c) {
        f64::NAN
    } else {
        1.0 / c
    }
}

/// `MyMath.cot`.
pub(crate) fn cot(a: f64) -> f64 {
    let s = a.sin();
    if is_zero(s) {
        f64::NAN
    } else {
        a.cos() / s
    }
}

/// `MyMath.csch`.
pub(crate) fn csch(a: f64) -> f64 {
    if a == 0.0 {
        f64::NAN
    } else {
        1.0 / a.sinh()
    }
}

/// `MyMath.asin`: arguments just outside `[-1, 1]` are clamped.
pub(crate) fn asin(a: f64) -> f64 {
    if a > 1.0 && is_equal_eps(a, 1.0, MAX_DOUBLE_PRECISION) {
        return 1f64.asin();
    }
    if a < -1.0 && is_equal_eps(a, -1.0, MAX_DOUBLE_PRECISION) {
        return (-1f64).asin();
    }
    a.asin()
}

/// `MyMath.acos`.
pub(crate) fn acos(a: f64) -> f64 {
    if a > 1.0 && is_equal_eps(a, 1.0, MAX_DOUBLE_PRECISION) {
        return 1f64.acos();
    }
    if a < -1.0 && is_equal_eps(a, -1.0, MAX_DOUBLE_PRECISION) {
        return (-1f64).acos();
    }
    a.acos()
}

/// `MyMath.cbrt`: `cbrt(0)` is `-0`.
pub(crate) fn cbrt(a: f64) -> f64 {
    if a > 0.0 {
        java_pow(a, ONE_THIRD)
    } else {
        -java_pow(-a, ONE_THIRD)
    }
}

/// `MyMath.sgn`: zero within the standard precision.
pub(crate) fn sgn(a: f64) -> f64 {
    if a.is_nan() {
        f64::NAN
    } else if is_zero(a) {
        0.0
    } else if a > 0.0 {
        1.0
    } else {
        -1.0
    }
}

/// `MyDouble.log10`: `ln(x) / ln(10)`.
pub(crate) fn log10(a: f64) -> f64 {
    a.ln() / 10f64.ln()
}

/// `MyDouble.log2`: `ln(x) / ln(2)`.
pub(crate) fn log2(a: f64) -> f64 {
    a.ln() / 2f64.ln()
}

/// `MyDouble.floor`; `deg` for an angle, rounded in whole degrees.
pub(crate) fn floor(v: f64, deg: bool) -> f64 {
    if deg {
        PI_180 * check_integer(v * CONST_180_PI).floor()
    } else {
        check_integer(v).floor()
    }
}

/// `MyDouble.ceil`.
pub(crate) fn ceil(v: f64, deg: bool) -> f64 {
    if deg {
        PI_180 * check_integer(v * CONST_180_PI).ceil()
    } else {
        check_integer(v).ceil()
    }
}

/// `MyDouble.round(digits)`: `NaN` unless `digits` is an integer.
pub(crate) fn round(v: f64, digits: f64, deg: bool) -> f64 {
    let v = if is_integer(digits) { v } else { f64::NAN };
    // Java's `(int)` cast saturates and maps NaN to 0, as `as` does.
    let digits = digits as i32;
    if deg {
        PI_180 * round_decimal(v * CONST_180_PI, digits)
    } else {
        round_decimal(v, digits)
    }
}

/// Rounds half up to `scale` decimal places, working on the shortest decimal
/// form of `x` (what `Double.toString` prints), so that `2.675` rounds to
/// `2.68`. A negative number rounded to zero gives `-0`. This is the
/// behaviour `MyDouble.doRound` gets from its rounding helper.
pub(crate) fn round_decimal(x: f64, scale: i32) -> f64 {
    if !x.is_finite() {
        return if x.is_infinite() { x } else { f64::NAN };
    }
    // the shortest form, on the stack: at most 17 digits and a short exponent
    let mut text = Stack::default();
    if write!(text, "{:e}", x.abs()).is_err() {
        return x;
    }
    let Some((mantissa, exp)) = text.as_str().split_once('e') else {
        return x;
    };
    let Ok(exp) = exp.parse::<i64>() else {
        return x;
    };
    let mut digits = [0u8; 24];
    let mut len = 0;
    for b in mantissa.bytes().filter(u8::is_ascii_digit) {
        if len == digits.len() {
            return x;
        }
        digits[len] = b - b'0';
        len += 1;
    }
    // x = 0.d1 d2 d3 ... * 10^point
    let point = exp + 1;
    let keep = point + i64::from(scale);
    if keep >= len as i64 {
        return x;
    }
    let magnitude = if keep < 0 {
        0.0
    } else {
        let keep = keep as usize;
        let mut n: u64 = digits[..keep].iter().fold(0, |n, &d| n * 10 + u64::from(d));
        if digits[keep] >= 5 {
            n += 1;
        }
        super::decimal::to_f64_parts(u128::from(n), point - keep as i64)
    };
    let rounded = if x < 0.0 { -magnitude } else { magnitude };
    if rounded == 0.0 {
        0.0 * x
    } else {
        rounded
    }
}

/// A short text written on the stack.
#[derive(Default)]
struct Stack {
    buf: [u8; 32],
    len: usize,
}

impl Stack {
    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl std::fmt::Write for Stack {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.len + s.len();
        if end > self.buf.len() {
            return Err(std::fmt::Error);
        }
        self.buf[self.len..end].copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

/// `MyMath.binomial(n, k)`: the binomial coefficient, through the
/// log-gamma path for small `n` and through the exact `BigInteger`
/// product of `binomBig` for the larger ones, `0` wherever the arguments
/// do not make a count.
pub(crate) fn binomial(n0: f64, k: f64) -> f64 {
    if n0 == 0.0 && k == 0.0 {
        return 1.0;
    }
    let r = if k > n0 / 2.0 { n0 - k } else { k };
    if n0 < 1.0 || r < 0.0 || n0 < r {
        return 0.0;
    }
    if !is_equal(java_round(n0) as f64, n0) || !is_equal(java_round(r) as f64, r) {
        return 0.0;
    }
    let (n, r) = (java_round(n0), java_round(r));
    // `binomLog`: exact for n <= 37.
    let ncr = (0.5
        + (ln_gamma(n as f64 + 1.0) - ln_gamma(r as f64 + 1.0) - ln_gamma((n - r) as f64 + 1.0))
            .exp())
    .floor();
    if ncr == f64::INFINITY {
        return f64::INFINITY;
    }
    if n <= 37 {
        return ncr;
    }
    super::exact_count::binom_big(n as f64, r as f64).unwrap_or(ncr)
}

/// `AlgoNpR.nPr(n, r)`: the number of `r`-element permutations, exact
/// through the log-gamma path for small `n` and through an exact wide
/// product for the larger ones, `0` wherever the arguments do not make a
/// count.
pub(crate) fn n_pr(n: f64, r: f64) -> f64 {
    if n == 0.0 && r == 0.0 {
        return 1.0;
    }
    if n < 1.0 || r < 0.0 || n < r {
        return 0.0;
    }
    // An exact integer test, as `AlgoNpR` writes it (`Math.floor(n) != n`).
    if n.floor() != n || r.floor() != r {
        return 0.0;
    }
    if n.is_infinite() {
        return f64::INFINITY;
    }
    let npr = (0.5 + (ln_gamma(n + 1.0) - ln_gamma(n - r + 1.0)).exp()).floor();
    if npr == f64::INFINITY {
        return f64::INFINITY;
    }
    if n <= 16.0 {
        return npr;
    }
    // `nPrBig` walks the integers after the decimal of `n - r` up to the
    // decimal of `n`; once `r` is below the spacing of `n` the two are the
    // same double and the product is empty (`nPr(1e40, 2)` is 1).
    super::exact_count::n_pr_big(n, r).unwrap_or(npr)
}

/// The number of terms in `AlgoFoldExpression`. The first term is always
/// included. The remaining indices start after the truncated lower bound.
pub(crate) fn fold_count(from: f64, to: f64) -> f64 {
    // An upper endpoint at least as large as i32::MAX would wrap the
    // reference's loop counter forever.
    if !from.is_finite() || !to.is_finite() || to >= f64::from(i32::MAX) {
        return f64::NAN;
    }
    let start = f64::from((from as i32).wrapping_add(1));
    1.0 + (to.floor() - start + 1.0).max(0.0)
}

/// `MyMath2.factorial`: a table product for small integers, `Γ(x + 1)`
/// otherwise, undefined below 0 and above 170.624.
pub(crate) fn factorial(x: f64) -> f64 {
    if !(0.0..=170.624).contains(&x) {
        return f64::NAN;
    }
    if x > 32.0 || x - x.floor() > 1e-10 {
        return ln_gamma(x + 1.0).exp();
    }
    let n = x as u32;
    (1..=n).fold(1.0, |p, k| p * f64::from(k))
}

/// How far below zero `digamma` and `trigamma` recurse. The reference
/// recurses once per step: it gives a value at -5000.5 and overflows the
/// stack at -9000.5.
const MAX_RECURSION: f64 = 1e4;

/// The recursion steps of `digamma` and `trigamma` at `x`.
pub(crate) fn recursion_steps(x: f64) -> u64 {
    if (-MAX_RECURSION..49.0).contains(&x) {
        (49.0 - x).ceil() as u64
    } else {
        0
    }
}

/// `MyMath2.psi` (`Gamma.digamma` of GeoGebra's commons-math build): the
/// digamma function, by recursion up to 49 and an asymptotic series past
/// it. The recursion folds from 49 downwards, as evaluating the recursive
/// formula does; far below zero, where GeoGebra runs out of stack, the result
/// is `NaN`.
pub(crate) fn digamma(x: f64) -> f64 {
    if x.is_nan() || x.is_infinite() {
        return x;
    }
    if x > 0.0 && x <= 1e-5 {
        return -EULER_GAMMA - 1.0 / x;
    }
    if x >= 49.0 {
        let inv = 1.0 / (x * x);
        return x.ln()
            - 0.5 / x
            - inv * (0.083_333_333_333_333_33 + inv * (0.008_333_333_333_333_333 - inv / 252.0));
    }
    if x < -MAX_RECURSION {
        return f64::NAN;
    }
    let steps = (49.0 - x).ceil() as u32;
    let mut value = digamma((x + f64::from(steps)).max(49.0));
    for step in (0..steps).rev() {
        value -= 1.0 / (x + f64::from(step));
    }
    value
}

/// `Gamma.trigamma` of GeoGebra's commons-math build, which
/// `MyMath2.polyGamma` calls for the order 1: by recursion up to 49 and an
/// asymptotic series past it, folded as `digamma` folds; `NaN` far below
/// zero, where GeoGebra runs out of stack.
pub(crate) fn trigamma(x: f64) -> f64 {
    if x.is_nan() || x.is_infinite() {
        return x;
    }
    if x > 0.0 && x <= 1e-5 {
        return 1.0 / (x * x);
    }
    if x >= 49.0 {
        let inv = 1.0 / (x * x);
        return 1.0 / x + inv / 2.0 + inv / x * (1.0 / 6.0 - inv * (1.0 / 30.0 + inv / 42.0));
    }
    if x < -MAX_RECURSION {
        return f64::NAN;
    }
    let steps = (49.0 - x).ceil() as u32;
    let mut value = trigamma((x + f64::from(steps)).max(49.0));
    for step in (0..steps).rev() {
        let term = x + f64::from(step);
        value += 1.0 / (term * term);
    }
    value
}

/// `MyMath2.polyGamma`: the order is cut to an `int` (`NaN` to 0), which
/// selects `digamma` for 0 and `trigamma` for 1; any other order is `NaN`.
pub(crate) fn polygamma(order: f64, x: f64) -> f64 {
    let order = if order.is_nan() { 0 } else { order as i32 };
    match order {
        0 => digamma(x),
        1 => trigamma(x),
        _ => f64::NAN,
    }
}

/// `MyMath2.MAXIT`.
const MAXIT: u32 = 100;

/// `MyMath2.cisi`: the cosine integral (the real part) and the sine
/// integral (the imaginary part) of `a`. Above 2 a continued fraction of
/// `MAXIT` steps, as the reference evaluates it through a complex number
/// of commons-math (`Complex`: `NaN` when a part is `NaN`, when a
/// denominator is zero, or when a factor is infinite), otherwise a series
/// of at most `MAXIT` terms. `None` where the series does not converge.
fn cisi(a: f64) -> Option<(f64, f64)> {
    let t = a.abs();
    if t == 0.0 {
        return Some((f64::NEG_INFINITY, 0.0));
    }
    let signum = if a.is_nan() {
        f64::NAN
    } else if a > 0.0 {
        1.0
    } else {
        -1.0
    };
    if t > 2.0 {
        // the complex arithmetic of commons-math for finite values
        let nan = |r: f64, i: f64| (r.is_nan() || i.is_nan()).then_some(f64::NAN);
        let mul = |(r, i): (f64, f64), (s, j): (f64, f64)| {
            if let Some(n) = nan(r, i).or(nan(s, j)) {
                return (n, n);
            }
            if r.is_infinite() || i.is_infinite() || s.is_infinite() || j.is_infinite() {
                return (f64::INFINITY, f64::INFINITY);
            }
            (r * s - i * j, r * j + i * s)
        };
        let div = |(r, i): (f64, f64), (c, d): (f64, f64)| {
            if let Some(n) = nan(r, i).or(nan(c, d)) {
                return (n, n);
            }
            if c == 0.0 && d == 0.0 {
                return (f64::NAN, f64::NAN);
            }
            if (c.is_infinite() || d.is_infinite()) && r.is_finite() && i.is_finite() {
                return (0.0, 0.0);
            }
            if c.abs() < d.abs() {
                let q = c / d;
                let denominator = c * q + d;
                ((r * q + i) / denominator, (i * q - r) / denominator)
            } else {
                let q = d / c;
                let denominator = d * q + c;
                ((i * q + r) / denominator, (i - r * q) / denominator)
            }
        };
        let add = |(r, i): (f64, f64), (s, j): (f64, f64)| {
            if let Some(n) = nan(r, i).or(nan(s, j)) {
                return (n, n);
            }
            (r + s, i + j)
        };
        let one = (1.0, 0.0);
        let two = (2.0, 0.0);
        let mut b = (1.0, t);
        let mut c = (1000.0, 0.0);
        let mut d = div(one, b);
        let mut h = div(one, b);
        for i in 2..=MAXIT {
            let factor = -f64::from((i - 1) * (i - 1));
            b = add(b, two);
            d = div(one, add(b, mul(d, (factor, 0.0))));
            c = add(b, mul(div(one, c), (factor, 0.0)));
            let del = mul(c, d);
            h = mul(h, del);
            if (del.0 - 1.0).abs() + del.1.abs() < MIN_PRECISION {
                break;
            }
        }
        let h = mul(h, (libm::cos(t), -libm::sin(t)));
        return Some((-h.0, signum * (FRAC_PI_2 + h.1)));
    }
    let (mut sum, mut sums, mut sumc) = (0.0, 0.0, 0.0);
    if t < STANDARD_PRECISION.sqrt() {
        sumc = 0.0;
        sums = t;
    } else {
        let (mut sign, mut fact) = (1.0, 1.0);
        let mut odd = true;
        let mut converged = false;
        for k in 1..=MAXIT {
            fact *= t / f64::from(k);
            let term = fact / f64::from(k);
            sum += sign * term;
            let err = term / sum.abs();
            if odd {
                sign = -sign;
                sums = sum;
                sum = sumc;
            } else {
                sumc = sum;
                sum = sums;
            }
            if err < STANDARD_PRECISION {
                converged = true;
                break;
            }
            odd = !odd;
        }
        if !converged {
            return None;
        }
    }
    Some((sumc + t.ln() + EULER_GAMMA, signum * sums))
}

/// `MyMath2.ci`: the cosine integral, `NaN` below zero (where `cisi` has
/// the wrong branch).
pub(crate) fn ci(a: f64) -> f64 {
    if a < 0.0 {
        return f64::NAN;
    }
    cisi(a).map_or(f64::NAN, |(real, _)| real)
}

/// `MyMath2.si`: the sine integral.
pub(crate) fn si(a: f64) -> f64 {
    cisi(a).map_or(f64::NAN, |(_, imaginary)| imaginary)
}

/// `MyMath2.ei`: the exponential integral by a series of `MAXIT - 1`
/// terms, as the reference computes it.
pub(crate) fn ei(a: f64) -> f64 {
    let mut ret = EULER_GAMMA + a.abs().ln() + a;
    let mut add = a;
    for i in 2..MAXIT {
        add = add * a * f64::from(i - 1) / f64::from(i) / f64::from(i);
        ret += add;
    }
    ret
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::special::{erf, gamma, gamma_incomplete};

    #[test]
    fn trig_matches_desktop_probes() {
        for (t, c, s, squared) in [
            (
                1.3069631097630552,
                0.2607830366329706,
                0.9653974351553285,
                1.0,
            ),
            (
                1.3059413860769629,
                0.26176926976913706,
                0.9651304830977688,
                0.9999999999999999,
            ),
        ] {
            assert_eq!(cos(t).to_bits(), f64::to_bits(c));
            assert_eq!(sin(t).to_bits(), f64::to_bits(s));
            let (x, y) = (trig(t, true), trig(t, false));
            assert_eq!(x * x + y * y, squared);
        }
    }

    #[test]
    fn unsnapped_values_near_quadrant_boundaries_match_desktop() {
        // Math.sin and Math.cos on the reference JVM, at the double
        // nearest to a multiple of pi/2. Test the raw coordinate bits.
        for (x, cosine, expected) in [
            (29.845130209103036, true, 6.12942380210265e-16_f64),
            (45.553093477052, true, -6.189806365883577e-19),
            (1570.7963267948967, false, 6.666535247945037e-14),
            (49780.10639245707, true, 1.127254176055294e-12),
            (321307.9594422229, true, -4.429600834596129e-17),
            (524286.26079065946, true, 2.446694520328837e-11),
        ] {
            assert_eq!(trig(x, cosine).to_bits(), expected.to_bits());
            let reflected = if cosine { expected } else { -expected };
            assert_eq!(trig(-x, cosine).to_bits(), reflected.to_bits());
        }
    }

    #[test]
    fn trig_boundaries() {
        use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
        assert_eq!(trig(-0.0, false).to_bits(), (-0.0f64).to_bits());
        assert_eq!(trig(FRAC_PI_2, true), 6.123233995736766e-17);
        assert_eq!(sin(PI), 0.0);
        assert_eq!(cos(FRAC_PI_2), 0.0);
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(sin(v).is_nan() && cos(v).is_nan());
        }
        let tiny = 7.450580596923828e-9;
        for b in [tiny, FRAC_PI_4, 3.0 * FRAC_PI_4, 524_288.0] {
            for bits in [b.to_bits() - 1, b.to_bits(), b.to_bits() + 1] {
                let v = f64::from_bits(bits);
                assert!((trig(v, false) - libm::sin(v)).abs() < 2.3e-16);
                assert!((trig(v, true) - libm::cos(v)).abs() < 2.3e-16);
                assert_eq!(trig(-v, false), -trig(v, false));
                assert_eq!(trig(-v, true), trig(v, true));
            }
        }
    }

    #[test]
    fn special_functions_agree_with_the_reference() {
        // The values GeoGebra recorded for the functexts cases (within
        // 1e-12 relative, well inside the golden tolerance).
        let close = |actual: f64, expected: f64| {
            assert!(
                (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0),
                "{actual} vs {expected}"
            );
        };
        close(erf(0.5), 0.520_499_877_813_046_6);
        close(erf(5.0), 0.999_999_999_998_462_6);
        close(erf(-1.0), -0.842_700_792_949_715_1);
        close(erf(2.0), 0.995_322_265_018_952_7);
        assert_eq!(erf(0.0), 0.0);
        assert_eq!(erf(45.0), 1.0);
        assert_eq!(erf(-45.0), -1.0);
        assert_eq!(erf(f64::INFINITY), 1.0);
        assert!(erf(f64::NAN).is_nan());

        close(digamma(0.5), -1.963_510_028_796_937);
        close(digamma(1.0), -0.577_215_667_792_067_9);
        close(digamma(-2.5), 1.103_156_637_869_729_7);
        close(digamma(-0.5), 0.036_489_971_203_063_076);
        close(digamma(49.0), 3.881_581_507_272_050_8);
        close(digamma(48.5), 3.871_219_091_249_826_3);
        assert_eq!(digamma(0.0), f64::NEG_INFINITY);
        assert_eq!(digamma(-1.0), f64::NEG_INFINITY);

        close(trigamma(2.0), 0.644_934_066_848_156_2);
        close(trigamma(48.5), 0.020_832_579_927_248_247);
        close(trigamma(-0.5), 8.934_802_200_544_613);
        // the library's series, not the exact π² / 6
        close(trigamma(1.0), 1.644_934_066_848_156_2);

        // `MyMath2.polyGamma`: the order is cut to an int
        close(polygamma(0.0, 2.0), 0.422_784_332_207_932_1);
        close(polygamma(1.5, 2.0), 0.644_934_066_848_156_2);
        close(polygamma(f64::NAN, 2.0), 0.422_784_332_207_932_1);
        assert!(polygamma(-1.0, 2.0).is_nan());
        assert!(polygamma(3.0, 2.0).is_nan());
        assert!(polygamma(f64::INFINITY, 2.0).is_nan());
        assert_eq!(polygamma(1.0, f64::INFINITY), f64::INFINITY);

        close(si(0.5), 0.493_107_418_044_177_3);
        assert_eq!(si(0.0), 0.0);
        close(si(-1.0), -0.946_083_070_354_880_7);
        close(si(5.0), 1.549_960_630_962_347);
        close(si(2.0), 1.605_412_976_781_242_8);
        close(ci(0.5), -0.177_784_078_779_743_9);
        assert_eq!(ci(0.0), f64::NEG_INFINITY);
        assert!(ci(-1.0).is_nan());
        close(ci(5.0), -0.190_018_907_724_495_84);
        close(ci(2.0), 0.422_980_828_581_350_8);
        close(ei(0.5), 0.454_219_904_863_173_6);
        assert_eq!(ei(0.0), f64::NEG_INFINITY);
        close(ei(-1.0), -0.219_383_934_395_520_29);
        close(ei(-5.0), -0.001_148_295_591_275_419_8);
        close(ei(5.0), 40.185_275_355_803_164);
        close(ei(50.0), 1.058_563_689_548_782_5e20);
    }

    #[test]
    fn incomplete_functions_agree_with_the_reference() {
        use crate::expr::special::{beta, beta_incomplete, regularized_gamma_p};
        let close = |actual: f64, expected: f64| {
            assert!(
                (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0),
                "{actual} vs {expected}"
            );
        };
        close(beta(2.0, 3.0), 0.083_333_333_333_333_33);
        close(beta(-1.1, -3.1), -88.365_313_467_085_31);
        assert!(beta(-2.0, 3.0).is_nan());
        close(
            beta_incomplete(false, 2.0, 3.0, 0.5),
            0.057_291_666_666_666_664,
        );
        close(beta_incomplete(true, 2.0, 3.0, 0.5), 0.687_5);
        assert!(beta_incomplete(false, 2.0, 3.0, 2.0).is_nan());
        close(gamma_incomplete(2.0, 3.0), 0.800_851_726_528_544_2);
        assert_eq!(gamma_incomplete(2.0, 0.0), 0.0);
        close(
            regularized_gamma_p(0.5, 1.0).unwrap(),
            0.842_700_792_949_715,
        );
        assert!(regularized_gamma_p(-1.0, 1.0).unwrap().is_nan());
        // the Lanczos approximation, not the exact 24
        close(gamma(5.0), 24.0);
        close(erf(1.0), 0.842_700_792_949_715);
    }

    #[test]
    fn binomial_counts_subsets() {
        // Pascal's recurrence counts subsets independently of the
        // implementation's factorial ratios.
        let choose = |n: usize, k: usize| {
            let mut row = vec![0.0; k + 1];
            row[0] = 1.0;
            for i in 1..=n {
                for j in (1..=i.min(k)).rev() {
                    row[j] += row[j - 1];
                }
            }
            row[k]
        };
        assert_eq!(binomial(5.0, -1.0), 0.0);
        assert_eq!(binomial(5.0, 1.0), 5.0);
        assert_eq!(binomial(5.0, 0.0), 1.0);
        assert_eq!(binomial(0.0, 0.0), 1.0);
        assert_eq!(binomial(10.0, 3.0), choose(10, 3));
        // `r` folds to the smaller side.
        assert_eq!(binomial(10.0, 7.0), choose(10, 3));
        // a non-integer count is 0, a near-integer one is not.
        assert_eq!(binomial(5.5, 2.0), 0.0);
        assert_eq!(binomial(5.000000001, 2.0), choose(5, 2));
        assert_eq!(binomial(-3.0, 2.0), 0.0);
        // past the log-gamma path the exact product runs.
        assert_eq!(binomial(38.0, 19.0), choose(38, 19));
        assert_eq!(binomial(52.0, 5.0), choose(52, 5));
        // huge values overflow the exact product but stay within the
        // comparison tolerance as a plain product.
        assert!((binomial(200.0, 100.0) / choose(200, 100) - 1.0).abs() < 1e-9);
        let n = 10_000_000_u64;
        assert_eq!(binomial(n as f64, 2.0), (n * (n - 1) / 2) as f64);
        let n = 1_000_000_u64;
        assert_eq!(binomial(n as f64, 3.0), (n * (n - 1) * (n - 2) / 6) as f64);
    }

    #[test]
    fn n_pr_counts_ordered_selections() {
        assert_eq!(n_pr(8.0, 7.0), (2..=8).product::<u64>() as f64);
        assert_eq!(n_pr(0.0, 0.0), 1.0);
        assert_eq!(n_pr(5.0, 0.0), 1.0);
        assert_eq!(n_pr(5.0, -1.0), 0.0);
        assert_eq!(n_pr(4.0, 5.0), 0.0);
        assert_eq!(n_pr(-3.0, 2.0), 0.0);
        assert_eq!(n_pr(5.000000001, 2.0), 0.0);
        assert_eq!(n_pr(5.5, 2.0), 0.0);
        assert_eq!(n_pr(17.0, 16.0), (2..=17).product::<u64>() as f64);
        assert_eq!(n_pr(20.0, 3.0), 20.0 * 19.0 * 18.0);
        // 1000P999 is 1000! , far beyond the double range: the log-gamma
        // path overflows first.
        assert_eq!(n_pr(1000.0, 999.0), f64::INFINITY);
        let n = 1_000_000_u64;
        assert_eq!(n_pr(n as f64, 3.0), (n * (n - 1) * (n - 2)) as f64);
    }

    #[test]
    fn java_round_is_floor_of_x_plus_half() {
        assert_eq!(java_round(-2.5), -2);
        assert_eq!(java_round(2.5), 3);
        assert_eq!(java_round(0.499_999_999_999_999_94), 0);
        assert_eq!(java_round(f64::NAN), 0);
        assert_eq!(java_round(1e300), i64::MAX);
    }

    #[test]
    fn decimal_rounding_works_on_the_printed_digits() {
        assert_eq!(round_decimal(2.675, 2), 2.68);
        assert_eq!(round_decimal(1.005, 2), 1.01);
        assert_eq!(round_decimal(-2.5, 0), -3.0);
        assert_eq!(round_decimal(-0.5, 0), -1.0);
        assert_eq!(round_decimal(2.675, -1), 0.0);
        assert!(round_decimal(-2.675, -1).is_sign_negative());
        assert_eq!(round_decimal(9.99, 1), 10.0);
        assert_eq!(round_decimal(123.0, -2), 100.0);
        assert_eq!(round_decimal(1e-5, 3), 0.0);
        assert_eq!(round_decimal(0.1, 400), 0.1);
    }

    #[test]
    fn factorial_and_gamma() {
        assert_eq!(factorial(5.0), 120.0);
        assert_eq!(factorial(3.000_000_000_01), 6.0);
        assert!((factorial(3.5) - 11.631_728_396_567_446).abs() < 1e-12);
        assert!((factorial(40.0) / 8.159_152_832_479_056e47 - 1.0).abs() < 1e-12);
        assert!(factorial(-1.0).is_nan());
        assert!(factorial(171.0).is_nan());
        assert!((gamma(0.5) - PI.sqrt()).abs() < 1e-14);
        assert!((gamma(-0.5) + 2.0 * PI.sqrt()).abs() < 1e-13);
        assert!(gamma(-2.0).is_nan());
    }

    #[test]
    fn powers_follow_java() {
        assert!(java_pow(1.0, f64::NAN).is_nan());
        assert!(java_pow(-1.0, f64::INFINITY).is_nan());
        assert_eq!(java_pow(f64::NAN, 0.0), 1.0);
        assert!(my_pow(f64::INFINITY, 0.0).is_nan());
        assert_eq!(neg_power_integers(-8.0, 1.0, 3.0), Some(-2.0));
        assert_eq!(neg_power_integers(-8.0, -1.0, 3.0), Some(-0.5));
        assert!(neg_power_integers(-8.0, 1.0, 2.0).unwrap().is_nan());
        assert_eq!(neg_power_integers(-8.0, 0.5, 3.0), None);
        assert_eq!(gcd(i64::MIN, -1), -1);
    }
}
