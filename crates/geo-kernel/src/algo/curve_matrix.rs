// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Derivative.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The coordinate expressions `GeoCurveCartesian.matrixTransform` builds for
//! the image of a curve, and the expressions their derivatives are made of.
//!
//! `ExpressionNode.multiply` and `plus` simplify as they build. An entry of 0
//! (either sign) takes the place of the product as a leaf constant, an entry
//! of 1 leaves the coordinate as it is, and so does any other entry in front
//! of a coordinate that is itself a leaf constant of zero. A zero addend is
//! left out, and a lone zero constant gives way to the addend. `divide` never
//! simplifies. The evaluation of the built tree therefore differs from plain
//! arithmetic for NaN, infinities and the sign of a zero.
//!
//! A plan keeps the terms of these trees in fixed arrays, so a sample
//! evaluates without allocation. An image reads the curve below it once per
//! sample, and its derivative plan is built once, so nesting images costs
//! linearly and no tree grows.

use super::Cartesian;
use crate::algo::vector::matrix::Matrix;
use crate::expr::math;
use std::cell::Cell;

/// One term of a coordinate expression. In a derivative expression a
/// coordinate term is the derivative tree of that coordinate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Term {
    /// A leaf `MyDouble`: an entry of 0, a constant addend, or the leaf 0
    /// that a constant differentiates to.
    Const(f64),
    /// The coordinate's own expression: `multiply` returns it for an entry
    /// of 1, and for any entry in front of a leaf constant of zero.
    Coordinate(usize),
    /// `entry * coordinate`.
    Product { factor: f64, coordinate: usize },
}

impl Term {
    /// Whether the term is a leaf constant of zero. `zero` tells for each
    /// coordinate whether its own tree (or its derivative tree) is one.
    fn is_leaf_zero(self, zero: [Option<f64>; 2]) -> bool {
        match self {
            Self::Const(v) => v == 0.0,
            Self::Coordinate(c) => zero[c].is_some(),
            Self::Product { .. } => false,
        }
    }

    /// The signed zero of a leaf constant of zero.
    fn zero(self, zero: [Option<f64>; 2]) -> f64 {
        match self {
            Self::Const(v) => v,
            Self::Coordinate(c) => zero[c].unwrap_or(0.0),
            Self::Product { .. } => 0.0,
        }
    }
}

/// The terms of one expression in the order `plus` added them. An addend
/// that was left out is absent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Expression {
    terms: [Option<Term>; 3],
}

impl Expression {
    pub(crate) fn single(term: Term) -> Self {
        Self {
            terms: [Some(term), None, None],
        }
    }

    /// The terms that remain, in order.
    pub(crate) fn terms(&self) -> impl Iterator<Item = Term> {
        self.terms.into_iter().flatten()
    }

    /// `plus`: a zero addend is left out, and a lone zero constant gives
    /// way to the addend.
    fn add(&mut self, term: Term, zero: [Option<f64>; 2]) {
        if term.is_leaf_zero(zero) {
            return;
        }
        match self.terms {
            [Some(first), None, None] if first.is_leaf_zero(zero) => {
                self.terms = [Some(term), None, None];
            }
            [_, None, None] => self.terms[1] = Some(term),
            [_, _, None] => self.terms[2] = Some(term),
            _ => debug_assert!(false, "matrixTransform adds at most three terms"),
        }
    }

    /// Evaluates the tree like GeoGebra: the remaining terms from the left,
    /// with plain addition.
    fn fold(&self, zero: [Option<f64>; 2], value: impl Fn(Term) -> f64) -> f64 {
        let mut terms = self.terms();
        let first = terms.next().expect("an expression has a term");
        let mut sum = value(first);
        let mut leaf = first.is_leaf_zero(zero);
        for term in terms {
            if term.is_leaf_zero(zero) {
                continue;
            }
            let v = value(term);
            sum = if leaf { v } else { sum + v };
            leaf = false;
        }
        sum
    }

    /// The value of the expression at the coordinates.
    pub(crate) fn value(&self, (x, y): (f64, f64), zero: [Option<f64>; 2]) -> f64 {
        self.fold(zero, |term| match term {
            Term::Const(v) => v,
            Term::Coordinate(c) => [x, y][c],
            Term::Product { factor, coordinate } => factor * [x, y][coordinate],
        })
    }

    /// The value of the derivative expression at the coordinate derivatives.
    fn derivative(&self, (dx, dy): (f64, f64), first_zero: [Option<f64>; 2]) -> f64 {
        self.fold(first_zero, |term| match term {
            Term::Const(v) => v,
            Term::Coordinate(c) => [dx, dy][c],
            Term::Product { factor, coordinate } => factor * [dx, dy][coordinate],
        })
    }

    /// Whether the whole expression is a leaf constant of zero, with its sign.
    pub(crate) fn leaf_zero(&self, zero: [Option<f64>; 2]) -> Option<f64> {
        match self.terms {
            [Some(term), None, None] if term.is_leaf_zero(zero) => Some(term.zero(zero)),
            _ => None,
        }
    }

    /// Whether the expression is the leaf constant 1 (`divideSimplify`).
    fn is_unit(&self) -> bool {
        *self == Self::single(Term::Const(1.0))
    }

    /// Whether the expression reads the parameter (`containsDeep`).
    pub(crate) fn reads(&self, reads: [bool; 2]) -> bool {
        self.terms().any(|term| match term {
            Term::Const(_) => false,
            Term::Coordinate(c) | Term::Product { coordinate: c, .. } => reads[c],
        })
    }

    /// `Derivative.get` of the expression's `PLUS` nodes: each term's
    /// derivative tree, combined with `plus`.
    fn derivative_expression(&self, reads: [bool; 2], first_zero: [Option<f64>; 2]) -> Self {
        let differentiate = |term| match term {
            // a leaf constant differentiates to the leaf 0
            Term::Const(_) => Term::Const(0.0),
            // the coordinate's own tree: its derivative tree stands in
            Term::Coordinate(c) => Term::Coordinate(c),
            // `entry' * coordinate` is the leaf 0 when the coordinate
            // does not read the parameter; otherwise `coordinate' * entry`
            // keeps a zero leaf and stays a product otherwise
            Term::Product { factor, coordinate } => {
                if !reads[coordinate] {
                    Term::Const(0.0)
                } else if let Some(zero) = first_zero[coordinate] {
                    Term::Const(zero)
                } else {
                    Term::Product { factor, coordinate }
                }
            }
        };
        let mut terms = self.terms();
        // the first term's derivative tree is the start of every sum
        let first = terms.next().expect("an expression has a term");
        let mut out = Self::single(differentiate(first));
        for term in terms {
            out.add(differentiate(term), first_zero);
        }
        out
    }
}

/// `multiply`: the entry in front of a coordinate.
fn multiply(zero: [Option<f64>; 2], coordinate: usize, entry: f64) -> Term {
    // `isConstantDouble(v2, 0)`: the entry becomes a leaf, its sign kept
    if entry == 0.0 {
        return Term::Const(entry);
    }
    // `isConstantDouble(this, 1)` gives the entry as a leaf, which has the
    // value of the product below.
    // `isConstantDouble(v2, 1) || isConstantDouble(this, 0)`: the coordinate
    // stays as it is.
    if entry == 1.0 || zero[coordinate].is_some() {
        return Term::Coordinate(coordinate);
    }
    Term::Product {
        factor: entry,
        coordinate,
    }
}

/// A side of the quotient rule, read when it is evaluated.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Numerator,
    Divisor,
    NumeratorDerivative,
    DivisorDerivative,
}

/// A product of the quotient rule: a leaf constant, or two sides.
#[derive(Clone, Copy, Debug)]
enum Product {
    Const(f64),
    Product(Side, Side),
}

/// The derivative of `N / Z` for a divisor that reads the parameter:
/// `(N' Z - Z' N) / Z²`, with the products and the difference simplified
/// as `multiply` and `subtract` build them.
#[derive(Clone, Copy, Debug)]
struct Quotient {
    first: Product,
    /// `Z' N`: absent when it is a leaf constant of zero.
    second: Option<Product>,
    /// `-1 * second` where a zero `first` gives way to it (`reverseSign`).
    negated: bool,
}

impl Quotient {
    /// `N' Z` (`derivative` in front of `other`), or `Z' N`.
    fn product(
        derivative: Option<f64>,
        other_zero: Option<f64>,
        derivative_side: Side,
        other_side: Side,
    ) -> Product {
        // `isConstantDouble(v2, 0)`: the other side is a leaf constant of zero
        // `isConstantDouble(this, 0)`: the derivative side is one
        if let Some(zero) = other_zero.or(derivative) {
            return Product::Const(zero);
        }
        Product::Product(derivative_side, other_side)
    }

    fn value(self, sides: [f64; 4], divisor: f64) -> f64 {
        let product = |p: Product| match p {
            Product::Const(v) => v,
            Product::Product(a, b) => sides[a as usize] * sides[b as usize],
        };
        let numerator = match (self.second, self.negated) {
            (None, _) => product(self.first),
            (Some(second), true) => -product(second),
            (Some(second), false) => product(self.first) - product(second),
        };
        numerator / math::java_pow(divisor, 2.0)
    }
}

/// The derivative expressions of a plan, built when a derivative is first
/// read.
#[derive(Clone, Copy, Debug)]
struct Derivatives {
    numerators: [Expression; 2],
    divisor: Option<Expression>,
    /// Whether the derivative tree of each source coordinate is a leaf
    /// constant of zero.
    first_zero: [Option<f64>; 2],
    /// The quotient rule for each coordinate, for a divisor that reads the
    /// parameter.
    quotients: Option<[Quotient; 2]>,
}

/// The expressions `matrixTransform` builds for a 2 by 2 or a 3 by 3 matrix.
#[derive(Debug)]
pub(crate) struct Plan {
    /// The numerators of a 3 by 3 matrix, which are the coordinates of a
    /// 2 by 2 one.
    numerators: [Expression; 2],
    /// The divisor of a 3 by 3 matrix.
    divisor: Option<Expression>,
    derivatives: Cell<Option<Derivatives>>,
}

impl Plan {
    /// The plan for `matrix` in front of a curve whose coordinates are leaf
    /// constants of zero where `zero` says so.
    pub(crate) fn new(matrix: Matrix, zero: [Option<f64>; 2]) -> Self {
        let [a, b, c, d, e, f, g, h, i] = matrix.data();
        // exprX.multiply(m00).plus(exprY.multiply(m01)).plus(m02); a 2 by 2
        // matrix has no constant, which is a left-out zero addend, and its
        // rows are two entries wide.
        let linear = |[p, q, r]: [f64; 3]| {
            let mut sum = Expression::single(multiply(zero, 0, p));
            sum.add(multiply(zero, 1, q), zero);
            sum.add(Term::Const(r), zero);
            sum
        };
        let (rows, divisor) = match matrix.size() {
            2 => ([[a, b, 0.0], [c, d, 0.0]], None),
            _ => ([[a, b, c], [d, e, f]], Some(linear([g, h, i]))),
        };
        Self {
            numerators: rows.map(linear),
            divisor,
            derivatives: Cell::new(None),
        }
    }

    /// The coordinate expressions: the two numerators, then the divisor of
    /// a 3 by 3 matrix.
    pub(crate) fn expressions(&self) -> impl Iterator<Item = &Expression> {
        self.numerators.iter().chain(self.divisor.as_ref())
    }

    /// Whether each coordinate of the image is a leaf constant of zero: a
    /// divisor makes the coordinate a division, which never is a leaf.
    pub(crate) fn leaf_zero(&self, zero: [Option<f64>; 2]) -> [Option<f64>; 2] {
        if self.divisor.is_some() {
            return [None, None];
        }
        self.numerators.each_ref().map(|n| n.leaf_zero(zero))
    }

    /// Whether each coordinate of the image reads the parameter.
    pub(crate) fn reads(&self, reads: [bool; 2]) -> [bool; 2] {
        let divisor = self.divisor.as_ref().is_some_and(|d| d.reads(reads));
        self.numerators
            .each_ref()
            .map(|numerator| numerator.reads(reads) || divisor)
    }

    /// The image of a point of the source curve.
    pub(crate) fn value(&self, point: (f64, f64), zero: [Option<f64>; 2]) -> (f64, f64) {
        let (x, y) = (
            self.numerators[0].value(point, zero),
            self.numerators[1].value(point, zero),
        );
        match self.divisor {
            None => (x, y),
            Some(divisor) => {
                let w = divisor.value(point, zero);
                (x / w, y / w)
            }
        }
    }

    /// Whether the derivative tree of each coordinate is a leaf constant of
    /// zero. A quotient is a division, which never is a leaf; a constant
    /// divisor is divided out with `divideSimplify`, which keeps a zero leaf.
    pub(super) fn first_zero(&self, source: &Cartesian<'_>) -> [Option<f64>; 2] {
        let derivatives = self.derivatives(source);
        if derivatives.quotients.is_some() {
            return [None, None];
        }
        derivatives
            .numerators
            .each_ref()
            .map(|n| n.leaf_zero(derivatives.first_zero))
    }

    /// The derivative of the image at `t`: the value of the tree
    /// `Derivative.get` builds for each coordinate.
    pub(super) fn first(&self, source: &Cartesian<'_>, t: f64) -> (f64, f64) {
        let derivatives = self.derivatives(source);
        let first = source.first(t);
        let first_zero = derivatives.first_zero;
        let numerators = derivatives
            .numerators
            .each_ref()
            .map(|n| n.derivative(first, first_zero));
        let Some(divisor) = self.divisor.as_ref() else {
            let [x, y] = numerators;
            return (x, y);
        };
        let point = source.value(t);
        let zero = source.zero();
        let w = divisor.value(point, zero);
        let Some(quotients) = derivatives.quotients else {
            // `divideSimplify` by a constant divisor: a zero leaf stays and
            // a divisor of 1 is left out
            let divided = |k: usize| {
                derivatives.numerators[k].leaf_zero(first_zero).is_none() && !divisor.is_unit()
            };
            let [x, y] = std::array::from_fn(|k| {
                if divided(k) {
                    numerators[k] / w
                } else {
                    numerators[k]
                }
            });
            return (x, y);
        };
        // the quotient rule of a divisor that reads the parameter
        let divisor_derivative = derivatives
            .divisor
            .expect("a 3 by 3 matrix has a divisor")
            .derivative(first, first_zero);
        let [x, y] = std::array::from_fn(|k| {
            quotients[k].value(
                [
                    self.numerators[k].value(point, zero),
                    w,
                    numerators[k],
                    divisor_derivative,
                ],
                w,
            )
        });
        (x, y)
    }

    fn derivatives(&self, source: &Cartesian<'_>) -> Derivatives {
        if let Some(derivatives) = self.derivatives.get() {
            return derivatives;
        }
        let reads = source.reads();
        let first_zero = source.first_zero();
        let differentiate =
            |expression: &Expression| expression.derivative_expression(reads, first_zero);
        let numerators = self.numerators.each_ref().map(differentiate);
        let divisor = self.divisor.as_ref().map(differentiate);
        // `Derivative.get` of DIVIDE: a divisor that does not read the
        // parameter divides the numerator's derivative (`divideSimplify`);
        // otherwise the quotient rule.
        let quotients = match (self.divisor.as_ref(), divisor.as_ref()) {
            (Some(divisor), Some(divisor_derivative)) => divisor.reads(reads).then(|| {
                let zero = source.zero();
                let divisor_zero = divisor.leaf_zero(zero);
                std::array::from_fn(|k| {
                    let numerator_zero = self.numerators[k].leaf_zero(zero);
                    let first = Quotient::product(
                        numerators[k].leaf_zero(first_zero),
                        divisor_zero,
                        Side::NumeratorDerivative,
                        Side::Divisor,
                    );
                    let second = Quotient::product(
                        divisor_derivative.leaf_zero(first_zero),
                        numerator_zero,
                        Side::DivisorDerivative,
                        Side::Numerator,
                    );
                    // `first.subtract(second)`: a zero subtrahend is left out,
                    // and a zero minuend gives way to its negation.
                    let (second, negated) = match (first, second) {
                        (_, Product::Const(0.0)) => (None, false),
                        (Product::Const(_), second) => (Some(second), true),
                        (_, second) => (Some(second), false),
                    };
                    Quotient {
                        first,
                        second,
                        negated,
                    }
                })
            }),
            _ => None,
        };
        let derivatives = Derivatives {
            numerators,
            divisor,
            first_zero,
            quotients,
        };
        self.derivatives.set(Some(derivatives));
        derivatives
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::load;

    fn m2([[a, b], [c, d]]: [[f64; 2]; 2]) -> Matrix {
        Matrix::from_data([a, b, c, d, 0.0, 0.0, 0.0, 0.0, 0.0], 2)
    }

    fn m3(rows: [[f64; 3]; 3]) -> Matrix {
        let mut data = [0.0; 9];
        for (i, values) in rows.iter().enumerate() {
            data[3 * i..3 * i + 3].copy_from_slice(values);
        }
        Matrix::from_data(data, 3)
    }

    fn same(got: (f64, f64), want: (f64, f64)) -> bool {
        let close = |a: f64, b: f64| a == b || a.is_nan() && b.is_nan();
        close(got.0, want.0) && close(got.1, want.1)
    }

    #[test]
    fn a_zero_entry_leaves_its_signed_constant_and_a_zero_addend_is_left_out() {
        // ApplyMatrix({{-0, -0}, {0, 1}}, Curve(t, sqrt(t), t, -1, 1))
        let plan = Plan::new(m2([[-0.0, -0.0], [0.0, 1.0]]), [None; 2]);
        // x is the entry -0 alone; y is sqrt(t), NaN for t < 0, since the
        // zero entry leaves no product
        assert!(same(
            plan.value((-1.0, f64::NAN), [None; 2]),
            (-0.0, f64::NAN)
        ));
        assert_eq!(plan.value((0.5, 0.25), [None; 2]), (-0.0, 0.25));
        // ApplyMatrix({{-0, 1}, {1, -1}}, ...): x = sqrt(t), y = t - sqrt(t)
        let plan = Plan::new(m2([[-0.0, 1.0], [1.0, -1.0]]), [None; 2]);
        let half_root = std::f64::consts::FRAC_1_SQRT_2;
        assert!(same(
            plan.value((-1.0, f64::NAN), [None; 2]),
            (f64::NAN, f64::NAN)
        ));
        assert_eq!(
            plan.value((0.5, half_root), [None; 2]),
            (half_root, 0.5 - half_root)
        );
    }

    #[test]
    fn a_leaf_zero_coordinate_stays_through_later_products() {
        // the chain of georestsmall-matrixcurve-014: d = {{0, 0}, {0, 1}},
        // e = {{-1, 0}, {1, 1}}, f = {{0, 1}, {1, 0}} applied to Curve(t, sqrt(t))
        let d = Plan::new(m2([[0.0, 0.0], [0.0, 1.0]]), [None; 2]);
        let nan = f64::NAN;
        assert!(same(d.value((-0.75, nan), [None; 2]), (0.0, nan)));
        let zero = d.leaf_zero([None; 2]);
        assert_eq!(zero, [Some(0.0), None]);
        // -1 in front of the leaf zero of x returns that zero, not -0;
        // y = x_d + t is t where x_d gives way
        let e = Plan::new(m2([[-1.0, 0.0], [1.0, 1.0]]), zero);
        assert!(same(e.value((0.0, nan), zero), (0.0, nan)));
        assert_eq!(e.value((0.0, 0.5), zero), (0.0, 0.5));
        let zero = e.leaf_zero(zero);
        assert_eq!(zero, [Some(0.0), None]);
        let f = Plan::new(m2([[0.0, 1.0], [1.0, 0.0]]), zero);
        assert_eq!(f.leaf_zero(zero), [None, Some(0.0)]);
        // x = y_e = t; y is the leaf zero of x_e
        assert_eq!(f.value((0.0, -0.75), zero), (-0.75, 0.0));
        // an undefined entry in front of the leaf zero leaves the zero
        let k = Plan::new(m2([[1.0, f64::NAN], [0.0, 1.0]]), [None, Some(0.0)]);
        assert_eq!(k.value((-0.75, 0.0), [None, Some(0.0)]), (-0.75, 0.0));
    }

    #[test]
    fn a_divisor_of_a_leaf_zero_keeps_its_sign() {
        // ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {-0, 0, 0}}, Curve(t, t, t))
        let plan = Plan::new(
            m3([[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [-0.0, 0.0, 0.0]]),
            [None; 2],
        );
        let neg = f64::NEG_INFINITY;
        assert_eq!(plan.value((-1.0, -1.0), [None; 2]), (neg, neg));
        assert_eq!(plan.leaf_zero([None; 2]), [None, None]);
        // a literal -0 in the divisor row under a curve whose x is a number
        // object: Curve(0, t, ...) gives -1 * 0, not the leaf zero
        let plan = Plan::new(
            m3([[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]]),
            [None; 2],
        );
        assert_eq!(plan.value((0.0, -1.0), [None; 2]), (neg, neg));
        // the constant zero of an image under a later divisor is +0
        let d = Plan::new(m2([[0.0, 0.0], [0.0, 1.0]]), [None; 2]);
        let zero = d.leaf_zero([None; 2]);
        let e = Plan::new(
            m3([[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]]),
            zero,
        );
        let inf = f64::INFINITY;
        assert_eq!(e.value((0.0, nan()), zero), (inf, inf));
        assert_eq!(e.leaf_zero(zero), [None, None]);
    }

    fn nan() -> f64 {
        f64::NAN
    }

    #[test]
    fn a_chain_of_images_reads_each_level_once_per_sample() {
        // the first coordinate charges work at each of its 80 function
        // applications, so every read of the base curve counts
        let mut script = String::from(
            "f(x) = sin(x)\ng(x) = f(f(f(f(f(f(f(f(f(f(x))))))))))\n\
             h(x) = g(g(g(g(g(g(g(g(x))))))))\nc = Curve(h(t), t, t, -1, 1)\n\
             d0 = ApplyMatrix({{1, 1}, {0, 1}}, c)\n",
        );
        for k in 1..9 {
            script.push_str(&format!(
                "d{k} = ApplyMatrix({{{{1, 1}}, {{0, 1}}}}, d{})\n",
                k - 1
            ));
        }
        let c = load(&script).unwrap();
        let work = |label: &str| {
            let id = c.id(label).unwrap();
            let before = crate::expr::work_done();
            for i in 0..100 {
                let t = i as f64 / 100.0;
                c.curve_sample(id, t).unwrap();
            }
            crate::expr::work_done() - before
        };
        let one = work("d0");
        let eight = work("d8");
        // the tree of a nested image holds every coordinate twice per level,
        // 256 reads of the base at eight levels; the plan reads the image
        // below once, so the work does not grow with the depth
        assert!(
            one > 0 && eight <= 2 * one,
            "one level {one}, eight levels {eight}"
        );
    }

    #[test]
    fn derivatives_follow_the_recorded_lengths() {
        // georestsmall-matrixcurve-011: the length of an image with a zero
        // entry is 1, and a zero third row divides by +0, which is no length
        let mut c = load(
            "n = 2\nc = Curve(t, t^2, t, 0, 1)\nd = ApplyMatrix({{1, 0}, {0, n}}, c)\n\
             l = Length(d, 0, 1)\ne = ApplyMatrix({{1, 0, 0}, {0, 1, 0}, {0, 0, 0}}, c)\n\
             m = Length(e, 0, 1)",
        )
        .unwrap();
        assert_eq!(c.number(c.id("l").unwrap()), Some(2.3233918718074937));
        assert!(c.number(c.id("m").unwrap()).is_none_or(f64::is_nan));
        c.set_number(c.id("n").unwrap(), 0.0).unwrap();
        assert_eq!(c.number(c.id("l").unwrap()), Some(1.0));
        c.set_number(c.id("n").unwrap(), -1.0).unwrap();
        assert_eq!(c.number(c.id("l").unwrap()), Some(1.4789428607313935));
    }

    #[test]
    fn a_constant_numerator_keeps_the_second_product_of_the_quotient_rule() {
        // georestsmall-matrixcurve-016
        let c = load(
            "c = Curve(t, t^2, t, 1, 2)\n\
             d = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {1, 0, 0}}, c)\na = Length(d, 1, 2)\n\
             e = ApplyMatrix({{0, 0, 2}, {0, 0, 2}, {1, 0, 1}}, c)\nb = Length(e, 1, 2)\n\
             f = ApplyMatrix({{1, 0, 0}, {0, 0, 2}, {0, 1, 1}}, c)\ng = Length(f, 1, 2)",
        )
        .unwrap();
        for (label, want) in [
            ("a", 0.7071067803206699),
            ("b", 0.4714045207895676),
            ("g", 0.6114268455851073),
        ] {
            let got = c.number(c.id(label).unwrap()).unwrap();
            assert!((got - want).abs() < 1e-9, "{label}: {got}, want {want}");
        }
    }

    #[test]
    fn images_agree_with_the_recorded_curves() {
        let mut c = load(
            "c = Curve(t, sqrt(t), t, -1, 1)\n\
             d = ApplyMatrix({{0, 0}, {0, 1}}, c)\n\
             e = ApplyMatrix({{-1, 0}, {1, 1}}, d)\n\
             f = ApplyMatrix({{0, 1}, {1, 0}}, e)\n\
             n = 1\n\
             u = 0 / n\n\
             k = ApplyMatrix({{1, u}, {0, 1}}, f)\n\
             g = ApplyMatrix({{1, 1}, {0, 1}}, f)\n\
             p = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {-1, 0, 0}}, g)",
        )
        .unwrap();
        let nan = f64::NAN;
        // 1 / sqrt(0.5) as GeoGebra divides it, one unit below SQRT_2
        let root = 1.0 / std::f64::consts::FRAC_1_SQRT_2;
        for (label, t, want) in [
            ("d", -0.75, (0.0, nan)),
            ("e", -0.75, (0.0, nan)),
            ("f", -0.75, (nan, 0.0)),
            ("g", -0.75, (nan, 0.0)),
            ("k", -0.75, (nan, 0.0)),
            ("p", 0.0, (f64::NEG_INFINITY, f64::NEG_INFINITY)),
            ("p", 0.5, (-root, -root)),
        ] {
            let id = c.id(label).unwrap();
            let got = c.curve_sample(id, t).unwrap();
            assert!(
                same(got, want),
                "{label} at {t}: got {got:?}, want {want:?}"
            );
        }
        c.set_number(c.id("n").unwrap(), 0.0).unwrap();
        // an undefined entry in front of a leaf zero leaves the zero
        assert!(same(
            c.curve_sample(c.id("k").unwrap(), -0.75).unwrap(),
            (nan, 0.0)
        ));
    }
}
