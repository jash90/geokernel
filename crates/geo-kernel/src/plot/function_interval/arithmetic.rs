// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/interval/IntervalSet.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/interval/operators/IntervalDivide.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use crate::expr::{Bin, Un};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) type Range = [f64; 2];
const NEG: f64 = f64::NEG_INFINITY;
const POS: f64 = f64::INFINITY;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Set {
    #[default]
    Empty,
    Connected(Range),
    Inverted(Range),
    Whole,
    Overflow,
}

impl Set {
    pub(super) fn connected(lo: f64, hi: f64) -> Self {
        match (lo, hi) {
            (NEG, POS) => Self::Whole,
            _ if lo <= hi => Self::Connected([lo, hi]),
            _ => Self::Empty,
        }
    }

    fn inverted(lo: f64, hi: f64) -> Self {
        if lo >= hi {
            Self::Whole
        } else {
            Self::Inverted([lo, hi])
        }
    }

    fn image(self, f: impl Fn(Range) -> Self) -> Self {
        match self {
            Self::Connected(a) => f(a),
            Self::Whole => f([NEG, POS]),
            Self::Inverted([lo, hi]) => f([NEG, lo]).union(f([hi, POS])),
            other => other,
        }
    }

    fn union(self, rhs: Self) -> Self {
        use Set::*;
        match (self, rhs) {
            (Empty, v) | (v, Empty) => v,
            (Overflow, _) | (_, Overflow) => Overflow,
            (Whole, _) | (_, Whole) => Whole,
            (Connected(a), Connected(b)) => {
                let (a, b) = if a[0] <= b[0] { (a, b) } else { (b, a) };
                if a[1] >= b[0] {
                    Self::connected(a[0], a[1].max(b[1]))
                } else if a[0] == NEG && b[1] == POS {
                    Self::inverted(a[1], b[0])
                } else {
                    Overflow
                }
            }
            (Inverted([lo, hi]), Connected([a, b])) | (Connected([a, b]), Inverted([lo, hi])) => {
                if a <= lo {
                    Self::inverted(lo.max(b), hi)
                } else if b >= hi {
                    Self::inverted(lo, hi.min(a))
                } else {
                    Overflow
                }
            }
            (Inverted([a, b]), Inverted([c, d])) => Self::inverted(a.max(c), b.min(d)),
        }
    }

    fn combine(self, rhs: Self, f: impl Fn(Range, Range) -> Self) -> Self {
        self.image(|a| rhs.image(|b| f(a, b)))
    }

    pub(super) fn unary(self, op: Un) -> Self {
        use Un::*;
        match op {
            Sec => one().binary(Bin::Div, self.unary(Cos)),
            Csc => one().binary(Bin::Div, self.unary(Sin)),
            Cot => self.unary(Cos).binary(Bin::Div, self.unary(Sin)),
            Tan => self.unary(Sin).binary(Bin::Div, self.unary(Cos)),
            _ => self.image(|[a, b]| match op {
                Abs => positive_minimum(a, b, f64::abs),
                Cosh => positive_minimum(a, b, f64::cosh),
                Sqrt => monotone([a, b], [0.0, POS], f64::sqrt),
                Cbrt => Self::connected(a.cbrt(), b.cbrt()),
                Exp => Self::connected(a.exp(), b.exp()),
                Ln => monotone([a, b], [0.0, POS], f64::ln),
                Log10 => monotone([a, b], [0.0, POS], f64::log10),
                Log2 => monotone([a, b], [0.0, POS], f64::log2),
                Asin => monotone([a, b], [-1.0, 1.0], f64::asin),
                Acos => monotone([a, b], [-1.0, 1.0], f64::acos),
                Atan => Self::connected(a.atan(), b.atan()),
                Sinh => Self::connected(a.sinh(), b.sinh()),
                Tanh => Self::connected(a.tanh(), b.tanh()),
                Sin => periodic(a, b, FRAC_PI_2, f64::sin),
                Cos => periodic(a, b, 0.0, f64::cos),
                _ => unreachable!("unsupported interval operator"),
            }),
        }
    }

    pub(super) fn binary(self, op: Bin, rhs: Self) -> Self {
        match op {
            Bin::Add => self.combine(rhs, |[a, b], [c, d]| Self::connected(a + c, b + d)),
            Bin::Sub => self.combine(rhs, |[a, b], [c, d]| Self::connected(a - d, b - c)),
            Bin::Mul => self.combine(rhs, multiply),
            Bin::Div if self == Self::Whole && rhs != Self::Empty => Self::Whole,
            Bin::Div => self.combine(rhs, |a, b| {
                if a[0] <= 0.0 && a[1] >= 0.0 && b[0] <= 0.0 && b[1] >= 0.0 {
                    Self::Whole
                } else {
                    reciprocal(b).image(|b| multiply(a, b))
                }
            }),
            Bin::LogB => rhs.unary(Un::Ln).binary(Bin::Div, self.unary(Un::Ln)),
            _ => unreachable!("unsupported interval operator"),
        }
    }

    pub(super) fn power(self, exponent: f64, signed_root: bool) -> Self {
        if exponent == 0.0 {
            return one();
        }
        let n = exponent.abs();
        let image = self.image(|[a, b]| {
            if n % 2.0 == 0.0 {
                positive_minimum(a, b, |x| x.powf(n))
            } else if n.fract() == 0.0 || signed_root {
                let signed = |x: f64| x.abs().powf(n).copysign(x);
                Self::connected(signed(a), signed(b))
            } else {
                monotone([a, b], [0.0, POS], |x| x.powf(n))
            }
        });
        if exponent < 0.0 {
            image.image(reciprocal)
        } else {
            image
        }
    }

    pub(super) fn fractional_power(self, numerator: i64, denominator: u64, exponent: f64) -> Self {
        self.image(|[lo, hi]| {
            let base = Self::connected(lo, hi);
            if lo >= 0.0 {
                return base.power(exponent, false);
            }
            // IntervalNodePowerEvaluator raises the base to the reduced
            // numerator before taking the root, preserving even powers.
            let positive = base
                .power(numerator.unsigned_abs() as f64, false)
                .power(1.0 / denominator as f64, !denominator.is_multiple_of(2));
            if numerator < 0 {
                positive.image(reciprocal)
            } else {
                positive
            }
        })
    }
}

fn one() -> Set {
    Set::Connected([1.0, 1.0])
}

fn ordered(a: f64, b: f64) -> Set {
    if a.is_nan() || b.is_nan() {
        Set::Empty
    } else {
        Set::connected(a.min(b), a.max(b))
    }
}

fn monotone([a, b]: Range, [lo, hi]: Range, f: impl Fn(f64) -> f64) -> Set {
    if b < lo || a > hi {
        Set::Empty
    } else {
        ordered(f(a.max(lo)), f(b.min(hi)))
    }
}

fn positive_minimum(a: f64, b: f64, f: impl Fn(f64) -> f64) -> Set {
    if a <= 0.0 && b >= 0.0 {
        Set::connected(f(0.0), f(a).max(f(b)))
    } else {
        ordered(f(a), f(b))
    }
}

fn reciprocal([a, b]: Range) -> Set {
    match (a == 0.0, b == 0.0) {
        (true, true) => Set::Overflow,
        (true, false) => Set::connected(1.0 / b, POS),
        (false, true) => Set::connected(NEG, 1.0 / a),
        (false, false) if a < 0.0 && b > 0.0 => Set::inverted(1.0 / a, 1.0 / b),
        _ => Set::connected(1.0 / b, 1.0 / a),
    }
}

fn multiply([a, b]: Range, [c, d]: Range) -> Set {
    let product = |a: f64, b: f64| if a == 0.0 || b == 0.0 { 0.0 } else { a * b };
    let ends = [product(a, c), product(a, d), product(b, c), product(b, d)];
    Set::connected(
        ends.into_iter().fold(POS, f64::min),
        ends.into_iter().fold(NEG, f64::max),
    )
}

fn periodic(a: f64, b: f64, peak: f64, f: impl Fn(f64) -> f64) -> Set {
    if b - a >= TAU || !a.is_finite() || !b.is_finite() {
        return Set::connected(-1.0, 1.0);
    }
    let contains = |phase: f64| {
        (a - phase).rem_euclid(TAU) + (b - a) >= TAU || (a - phase).rem_euclid(TAU) == 0.0
    };
    let (a, b) = (f(a), f(b));
    Set::connected(
        if contains(peak + PI) { -1.0 } else { a.min(b) },
        if contains(peak) { 1.0 } else { a.max(b) },
    )
}
