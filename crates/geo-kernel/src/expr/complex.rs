// Translated from Apache Commons Math 3.6 (Apache License 2.0) as GeoGebra
// links it: the `org.apache:math-cross-platform:3.6.3` build pinned by
// gradle/libs.versions.toml at GeoGebra commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74. The class is
// `complex.Complex`; it calls `java.lang.Math`, not `FastMath`.

//! A complex number, as the complex arithmetic of GeoGebra's expressions
//! computes it (`GeoVec2D.complexMultiply` and the other `complex*`
//! methods hand their coordinates to this class).
//!
//! The class keeps two flags, both derived from the parts: a value with a
//! `NaN` part is *undefined*, a finite-part value with an infinite part is
//! *infinite*. Every operation answers the undefined value when either
//! operand is undefined, and the infinite value `(∞, ∞)` when a factor is
//! infinite; the other cases are noted where they differ.

/// A complex number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Complex {
    pub(super) re: f64,
    pub(super) im: f64,
}

impl Complex {
    /// `Complex.I`.
    pub(super) const I: Complex = Complex { re: 0.0, im: 1.0 };
    /// `Complex.ONE`.
    pub(super) const ONE: Complex = Complex { re: 1.0, im: 0.0 };
    /// `Complex.ZERO`.
    pub(super) const ZERO: Complex = Complex { re: 0.0, im: 0.0 };
    /// `Complex.NaN`.
    pub(super) const NAN: Complex = Complex {
        re: f64::NAN,
        im: f64::NAN,
    };
    /// `Complex.INF`.
    pub(super) const INF: Complex = Complex {
        re: f64::INFINITY,
        im: f64::INFINITY,
    };

    #[inline]
    pub(super) const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// `isNaN()`.
    #[inline]
    pub(super) fn is_nan(self) -> bool {
        self.re.is_nan() || self.im.is_nan()
    }

    /// `isInfinite()`: false for an undefined value.
    #[inline]
    pub(super) fn is_infinite(self) -> bool {
        !self.is_nan() && (self.re.is_infinite() || self.im.is_infinite())
    }

    /// `abs()`: undefined for an undefined value, infinite for an infinite
    /// one; otherwise `hypot` without overflow.
    pub(super) fn abs(self) -> f64 {
        if self.is_nan() {
            return f64::NAN;
        }
        if self.is_infinite() {
            return f64::INFINITY;
        }
        let (re, im) = (self.re.abs(), self.im.abs());
        if re < im {
            if im == 0.0 {
                re
            } else {
                im * (1.0 + (re / im) * (re / im)).sqrt()
            }
        } else if re == 0.0 {
            im
        } else {
            re * (1.0 + (im / re) * (im / re)).sqrt()
        }
    }

    /// `add(Complex)`.
    pub(super) fn add(self, rhs: Complex) -> Self {
        if self.is_nan() || rhs.is_nan() {
            return Self::NAN;
        }
        self.create(self.re + rhs.re, self.im + rhs.im)
    }

    /// `add(double)`: the complex arithmetic of the expressions has no
    /// operation that adds a number (`GeoVec2D.add` moves the real part).
    #[cfg(test)]
    pub(super) fn add_real(self, rhs: f64) -> Self {
        if self.is_nan() || rhs.is_nan() {
            return Self::NAN;
        }
        self.create(self.re + rhs, self.im)
    }

    /// `subtract(Complex)`.
    pub(super) fn subtract(self, rhs: Complex) -> Self {
        if self.is_nan() || rhs.is_nan() {
            return Self::NAN;
        }
        self.create(self.re - rhs.re, self.im - rhs.im)
    }

    /// `subtract(double)`: not used by the expressions (`GeoVec2D.sub`
    /// moves the real part); kept for the test against the reference.
    #[cfg(test)]
    pub(super) fn subtract_real(self, rhs: f64) -> Self {
        if self.is_nan() || rhs.is_nan() {
            return Self::NAN;
        }
        self.create(self.re - rhs, self.im)
    }

    /// `divide(double)`; as `subtract(double)`, for the test only.
    #[cfg(test)]
    pub(super) fn divide_real(self, rhs: f64) -> Self {
        if self.is_nan() || rhs.is_nan() {
            return Self::NAN;
        }
        if rhs == 0.0 {
            return Self::NAN;
        }
        if rhs.is_infinite() {
            return if self.is_infinite() {
                Self::NAN
            } else {
                Self::ZERO
            };
        }
        self.create(self.re / rhs, self.im / rhs)
    }

    /// `negate()`.
    pub(super) fn negate(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.create(-self.re, -self.im)
    }

    /// `conjugate()`.
    pub(super) fn conjugate(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.create(self.re, -self.im)
    }

    /// `multiply(Complex)`.
    pub(super) fn multiply(self, rhs: Complex) -> Self {
        if self.is_nan() || rhs.is_nan() {
            return Self::NAN;
        }
        if self.re.is_infinite()
            || self.im.is_infinite()
            || rhs.re.is_infinite()
            || rhs.im.is_infinite()
        {
            return Self::INF;
        }
        self.create(
            self.re * rhs.re - self.im * rhs.im,
            self.re * rhs.im + self.im * rhs.re,
        )
    }

    /// `multiply(double)`.
    pub(super) fn multiply_real(self, rhs: f64) -> Self {
        if self.is_nan() || rhs.is_nan() {
            return Self::NAN;
        }
        if self.re.is_infinite() || self.im.is_infinite() || rhs.is_infinite() {
            return Self::INF;
        }
        self.create(self.re * rhs, self.im * rhs)
    }

    /// `divide(Complex)`: undefined when the divisor is zero and the
    /// dividend is not infinite; zero when the divisor is infinite and the
    /// dividend is not.
    pub(super) fn divide(self, rhs: Complex) -> Self {
        if self.is_nan() || rhs.is_nan() {
            return Self::NAN;
        }
        let (c, d) = (rhs.re, rhs.im);
        if c == 0.0 && d == 0.0 {
            return Self::NAN;
        }
        if rhs.is_infinite() && !self.is_infinite() {
            return Self::ZERO;
        }
        if c.abs() < d.abs() {
            let q = c / d;
            let denominator = c * q + d;
            self.create(
                (self.re * q + self.im) / denominator,
                (self.im * q - self.re) / denominator,
            )
        } else {
            let q = d / c;
            let denominator = d * q + c;
            self.create(
                (self.im * q + self.re) / denominator,
                (self.im - self.re * q) / denominator,
            )
        }
    }

    /// `reciprocal()`: infinite at zero, zero when infinite.
    #[cfg(test)]
    pub(super) fn reciprocal(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        if self.re == 0.0 && self.im == 0.0 {
            return Self::INF;
        }
        if self.is_infinite() {
            return Self::ZERO;
        }
        if self.re.abs() < self.im.abs() {
            let q = self.re / self.im;
            let scale = 1.0 / (self.re * q + self.im);
            self.create(q * scale, -scale)
        } else {
            let q = self.im / self.re;
            let scale = 1.0 / (self.im * q + self.re);
            self.create(scale, -scale * q)
        }
    }

    /// `exp()`.
    pub(super) fn exp(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        let exp_re = self.re.exp();
        self.create(exp_re * libm::cos(self.im), exp_re * libm::sin(self.im))
    }

    /// `log()`.
    pub(super) fn log(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.create(self.abs().ln(), self.im.atan2(self.re))
    }

    /// `pow(Complex)`.
    pub(super) fn pow(self, rhs: Complex) -> Self {
        self.log().multiply(rhs).exp()
    }

    /// `pow(double)`.
    pub(super) fn pow_real(self, rhs: f64) -> Self {
        self.log().multiply_real(rhs).exp()
    }

    /// `sqrt()`.
    pub(super) fn sqrt(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        if self.re == 0.0 && self.im == 0.0 {
            return Self::ZERO;
        }
        let t = ((self.re.abs() + self.abs()) / 2.0).sqrt();
        if self.re >= 0.0 {
            self.create(t, self.im / (2.0 * t))
        } else {
            self.create(self.im.abs() / (2.0 * t), 1.0f64.copysign(self.im) * t)
        }
    }

    /// `sin()`.
    pub(super) fn sin(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.create(
            libm::sin(self.re) * self.im.cosh(),
            libm::cos(self.re) * self.im.sinh(),
        )
    }

    /// `cos()`.
    pub(super) fn cos(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.create(
            libm::cos(self.re) * self.im.cosh(),
            -libm::sin(self.re) * self.im.sinh(),
        )
    }

    /// `tan()`.
    pub(super) fn tan(self) -> Self {
        if self.is_nan() || self.re.is_infinite() {
            return Self::NAN;
        }
        if self.im > 20.0 {
            return Self::I;
        }
        if self.im < -20.0 {
            return Self::new(0.0, -1.0);
        }
        let denominator = libm::cos(2.0 * self.re) + (2.0 * self.im).cosh();
        self.create(
            libm::sin(2.0 * self.re) / denominator,
            (2.0 * self.im).sinh() / denominator,
        )
    }

    /// `atan()`: `log((z + i) / (i - z)) * (i / 2)`.
    pub(super) fn atan(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.add(Self::I)
            .divide(Self::I.subtract(self))
            .log()
            .multiply(Self::I.divide(Self::new(2.0, 0.0)))
    }

    /// `asin()`.
    pub(super) fn asin(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.sqrt1z()
            .add(self.multiply(Self::I))
            .log()
            .multiply(Self::I.negate())
    }

    /// `acos()`.
    pub(super) fn acos(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.add(self.sqrt1z().multiply(Self::I))
            .log()
            .multiply(Self::I.negate())
    }

    /// `sinh()`.
    pub(super) fn sinh(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.create(
            self.re.sinh() * libm::cos(self.im),
            self.re.cosh() * libm::sin(self.im),
        )
    }

    /// `cosh()`.
    pub(super) fn cosh(self) -> Self {
        if self.is_nan() {
            return Self::NAN;
        }
        self.create(
            self.re.cosh() * libm::cos(self.im),
            self.re.sinh() * libm::sin(self.im),
        )
    }

    /// `tanh()`.
    pub(super) fn tanh(self) -> Self {
        if self.is_nan() || self.im.is_infinite() {
            return Self::NAN;
        }
        if self.re > 20.0 {
            return Self::ONE;
        }
        if self.re < -20.0 {
            return Self::new(-1.0, 0.0);
        }
        let denominator = (2.0 * self.re).cosh() + libm::cos(2.0 * self.im);
        self.create(
            (2.0 * self.re).sinh() / denominator,
            libm::sin(2.0 * self.im) / denominator,
        )
    }

    /// `sqrt1z()`: the square root of `1 - z²`.
    pub(super) fn sqrt1z(self) -> Self {
        Self::ONE.subtract(self.multiply(self)).sqrt()
    }

    /// `csc()`: `1 / sin(z)` (`GeoVec2D.complexCsc`).
    pub(super) fn csc(self) -> Self {
        Self::ONE.divide(self.sin())
    }

    /// `sec()`: `1 / cos(z)` (`GeoVec2D.complexSec`).
    pub(super) fn sec(self) -> Self {
        Self::ONE.divide(self.cos())
    }

    /// `cot()`: `1 / tan(z)` (`GeoVec2D.complexCot`).
    pub(super) fn cot(self) -> Self {
        Self::ONE.divide(self.tan())
    }

    /// `csch()`: `1 / sinh(z)` (`GeoVec2D.complexCsch`).
    pub(super) fn csch(self) -> Self {
        Self::ONE.divide(self.sinh())
    }

    /// `sech()`: `1 / cosh(z)` (`GeoVec2D.complexSech`).
    pub(super) fn sech(self) -> Self {
        Self::ONE.divide(self.cosh())
    }

    /// `coth()`: `1 / tanh(z)` (`GeoVec2D.complexCoth`).
    pub(super) fn coth(self) -> Self {
        Self::ONE.divide(self.tanh())
    }

    /// `createComplex`: the constructor, which derives the flags again.
    #[inline]
    fn create(self, re: f64, im: f64) -> Self {
        Self::new(re, im)
    }
}

#[cfg(test)]
mod tests {
    use super::Complex;

    fn close(a: Complex, b: Complex) -> bool {
        (a.re - b.re).abs() < 1e-12 && (a.im - b.im).abs() < 1e-12
    }

    /// The values the reference's own `Complex` class gave, recorded by
    /// running it on Linux x86_64: one line per operation, the operands
    /// and the result as the bit patterns of the parts. The arithmetic
    /// (`add` to `powd`) must agree bit for bit; the transcendental
    /// functions may differ in the last bits, as the JVM's `Math` does
    /// from the C library the kernel uses. `GEOKERNEL_COMPLEX_REFERENCE`
    /// names a full recording to check instead of the committed sample.
    #[test]
    fn agrees_with_the_reference_class() {
        let parse = |s: &str| f64::from_bits(u64::from_str_radix(s, 16).unwrap());
        let lines = include_str!("../../tests/fixtures/complex-reference.txt");
        let full = std::env::var("GEOKERNEL_COMPLEX_REFERENCE").ok();
        let owned = full
            .as_ref()
            .map(|path| std::fs::read_to_string(path).unwrap());
        let text: &str = owned.as_deref().unwrap_or(lines);
        let mut checked = 0usize;
        let mut mismatches = Vec::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let op = parts[0];
            let v: Vec<f64> = parts[1..].iter().map(|&s| parse(s)).collect();
            let z = Complex::new(v[0], v[1]);
            // A power with an exponent of 1e300 amplifies the last bit of
            // the argument into a different turn of the circle: no
            // implementation can agree with another there.
            if matches!(op, "pow" | "powd") && v.iter().any(|t| t.abs() > 1e100) {
                continue;
            }
            let (result, expected): (Complex, Complex) = match op {
                "add" | "sub" | "mul" | "div" | "pow" => {
                    let w = Complex::new(v[2], v[3]);
                    let r = match op {
                        "add" => z.add(w),
                        "sub" => z.subtract(w),
                        "mul" => z.multiply(w),
                        "div" => z.divide(w),
                        _ => z.pow(w),
                    };
                    (r, Complex::new(v[4], v[5]))
                }
                "addr" | "subr" | "mulr" | "divr" | "powd" => {
                    let c = v[2];
                    let r = match op {
                        "addr" => z.add_real(c),
                        "subr" => z.subtract_real(c),
                        "mulr" => z.multiply_real(c),
                        "divr" => z.divide_real(c),
                        _ => z.pow_real(c),
                    };
                    (r, Complex::new(v[3], v[4]))
                }
                "abs" => (Complex::new(z.abs(), 0.0), Complex::new(v[2], 0.0)),
                _ => {
                    let r = match op {
                        "exp" => z.exp(),
                        "log" => z.log(),
                        "sqrt" => z.sqrt(),
                        "sin" => z.sin(),
                        "cos" => z.cos(),
                        "tan" => z.tan(),
                        "asin" => z.asin(),
                        "acos" => z.acos(),
                        "atan" => z.atan(),
                        "sinh" => z.sinh(),
                        "cosh" => z.cosh(),
                        "tanh" => z.tanh(),
                        "reciprocal" => z.reciprocal(),
                        _ => panic!("unknown operation {op}"),
                    };
                    (r, Complex::new(v[2], v[3]))
                }
            };
            checked += 1;
            let exact = matches!(
                op,
                "add"
                    | "sub"
                    | "mul"
                    | "div"
                    | "addr"
                    | "subr"
                    | "mulr"
                    | "divr"
                    | "abs"
                    | "reciprocal"
            );
            // a `NaN` part is one whatever its payload (the JVM canonicalizes it)
            let same = |a: f64, b: f64| a == b || a.is_nan() && b.is_nan();
            let agrees = if exact {
                same(result.re, expected.re) && same(result.im, expected.im)
            } else {
                // The transcendental functions: the same class of value,
                // and equal to a few units in the last place. A power is
                // a logarithm and an exponential, and a large exponent
                // amplifies the last bit of the argument.
                let near = |a: f64, b: f64, units: f64| {
                    a == b
                        || (a.is_nan() && b.is_nan())
                        || (a - b).abs() <= units * f64::EPSILON * a.abs().max(b.abs())
                };
                let units = if matches!(op, "pow" | "powd") {
                    1e6
                } else {
                    16.0
                };
                near(result.re, expected.re, units) && near(result.im, expected.im, units)
            };
            if !agrees {
                mismatches.push(format!("{op}: {line}: got {:?} {:?}", result.re, result.im));
            }
        }
        assert!(checked > 5000, "only {checked} reference lines");
        if !mismatches.is_empty() {
            let mut by_op: std::collections::BTreeMap<&str, usize> = Default::default();
            for m in &mismatches {
                *by_op.entry(m.split(':').next().unwrap()).or_default() += 1;
            }
            eprintln!("{by_op:?}");
        }
        assert!(
            mismatches.is_empty(),
            "{} mismatches of {checked}:\n{}",
            mismatches.len(),
            mismatches
                .iter()
                .take(40)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    #[test]
    fn arithmetic_follows_the_flags() {
        let z = Complex::new(2.0, 3.0);
        assert_eq!(z.multiply(Complex::I), Complex::new(-3.0, 2.0));
        assert!(close(z.divide(z), Complex::ONE));
        assert!(Complex::ONE.divide(Complex::ZERO).is_nan());
        // a finite number over an infinite one is zero; the infinite
        // number over a finite one is the plain formula
        assert_eq!(Complex::ONE.divide(Complex::INF), Complex::ZERO);
        let quotient = Complex::new(f64::INFINITY, 0.0).divide(Complex::ONE);
        assert!(quotient.re.is_infinite() && quotient.im.is_nan());
        assert_eq!(Complex::ZERO.reciprocal(), Complex::INF);
        assert_eq!(Complex::INF.reciprocal(), Complex::ZERO);
        assert_eq!(Complex::INF.multiply(Complex::I), Complex::INF);
        assert!((Complex::I.pow(Complex::I).re - 0.207_879_576_350_761_93).abs() < 1e-15);
        assert!(Complex::I.pow(Complex::I).im.abs() < 1e-15);
        assert!(Complex::ZERO.pow(Complex::I).is_nan());
        assert_eq!(Complex::I.pow_real(0.0), Complex::ONE);
        assert_eq!(Complex::new(-1.0, 0.0).sqrt(), Complex::I);
        assert_eq!(Complex::new(-1.0, -0.0).sqrt(), Complex::I.negate());
        assert_eq!(Complex::new(3.0, 4.0).abs(), 5.0);
        assert!(Complex::NAN.abs().is_nan());
        assert_eq!(Complex::INF.abs(), f64::INFINITY);
        // `log` of an infinite number keeps its argument
        assert_eq!(
            Complex::new(f64::INFINITY, 0.0).log(),
            Complex::new(f64::INFINITY, 0.0)
        );
    }
}
