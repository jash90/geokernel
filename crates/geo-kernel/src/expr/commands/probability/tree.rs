// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoNormalDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoExponentialDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoCauchyDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoLogisticDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoLogNormalDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoWeibullDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoGammaDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoChiSquaredDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoErlangDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoTDistributionDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoFDistributionDF.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/DistributionFunctionFactory.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The expression trees of the distribution functions of `x`
//! (`AlgoNormalDF.compute` and the other `Algo*DF` classes). The kernel
//! evaluates a distribution function as one node; the no-CAS derivative
//! rules (`Function.getDerivativeNoCAS`) walk the tree GeoGebra builds, so
//! the derivative and the slope of a tangent differentiate this tree.

use super::Probability;
use crate::expr::equation::Builder;
use crate::expr::{Bin, IfMode, Node, Un, NONE};
use std::f64::consts::PI;

/// Pushes the tree of the distribution function `op` into `b` and returns
/// its root. The parameter slots are nodes of `b`; `cumulative` is the
/// current value of the flag (`true` when it is absent). `None` for a
/// command that is no function of `x`.
pub(crate) fn function_tree(
    b: &mut Builder,
    op: Probability,
    [first, second, _, _]: [u32; 4],
    cumulative: bool,
) -> Option<u32> {
    if !op.is_function() || second == NONE {
        return None;
    }
    let mut t = Tree { b };
    let x = t.push(Node::Var);
    let root = match op {
        Probability::Normal { .. } => {
            let (mean, sd) = (first, second);
            let shifted = t.bin(Bin::Sub, x, mean);
            if cumulative {
                let two = t.num(2.0);
                let sqrt2 = t.un(Un::Sqrt, two);
                let abs = t.un(Un::Abs, sd);
                let div = t.bin(Bin::Mul, sqrt2, abs);
                let ratio = t.bin(Bin::Div, shifted, div);
                let erf = t.un(Un::Erf, ratio);
                let one = t.num(1.0);
                let sum = t.bin(Bin::Add, erf, one);
                let two = t.num(2.0);
                t.bin(Bin::Div, sum, two)
            } else {
                let square = t.square(sd);
                let two = t.num(2.0);
                let div2 = t.bin(Bin::Mul, square, two);
                let pi = t.num(PI);
                let two = t.num(2.0);
                let two_pi = t.bin(Bin::Mul, two, pi);
                let sqrt2pi = t.un(Un::Sqrt, two_pi);
                let abs = t.un(Un::Abs, sd);
                let div = t.bin(Bin::Mul, sqrt2pi, abs);
                let square = t.square(shifted);
                let negated = t.negate(square);
                let ratio = t.bin(Bin::Div, negated, div2);
                let exp = t.un(Un::Exp, ratio);
                t.bin(Bin::Div, exp, div)
            }
        }
        Probability::Exponential { .. } => {
            let rate = second;
            let product = t.bin(Bin::Mul, x, rate);
            let negated = t.negate(product);
            let exp = t.un(Un::Exp, negated);
            let en = if cumulative {
                let one = t.num(1.0);
                t.bin(Bin::Sub, one, exp)
            } else {
                t.bin(Bin::Mul, exp, rate)
            };
            t.zero_below(x, Bin::Less, en)
        }
        Probability::Cauchy { .. } => {
            let (x0, g) = (first, second);
            let shifted = t.bin(Bin::Sub, x, x0);
            if cumulative {
                let abs = t.un(Un::Abs, g);
                let ratio = t.bin(Bin::Div, shifted, abs);
                let atan = t.un(Un::Atan, ratio);
                let pi = t.num(PI);
                let quotient = t.bin(Bin::Div, atan, pi);
                let half = t.num(0.5);
                t.bin(Bin::Add, quotient, half)
            } else {
                let abs = t.un(Un::Abs, g);
                let g2 = t.square(g);
                let s2 = t.square(shifted);
                let sum = t.bin(Bin::Add, g2, s2);
                let pi = t.num(PI);
                let div = t.bin(Bin::Mul, sum, pi);
                t.bin(Bin::Div, abs, div)
            }
        }
        Probability::Logistic { .. } => {
            let (mean, scale) = (first, second);
            let abs = t.un(Un::Abs, scale);
            let shifted = t.bin(Bin::Sub, x, mean);
            let ratio = t.bin(Bin::Div, shifted, abs);
            let negated = t.negate(ratio);
            let exp = t.un(Un::Exp, negated);
            let one = t.num(1.0);
            let sum = t.bin(Bin::Add, exp, one);
            if cumulative {
                let minus_one = t.num(-1.0);
                t.bin(Bin::Pow, sum, minus_one)
            } else {
                let square = t.square(sum);
                let div = t.bin(Bin::Mul, abs, square);
                t.bin(Bin::Div, exp, div)
            }
        }
        Probability::LogNormal { .. } => {
            let (mean, sd) = (first, second);
            let ln = t.un(Un::Ln, x);
            let en = t.bin(Bin::Sub, ln, mean);
            let en = if cumulative {
                let two = t.num(2.0);
                let sqrt2 = t.un(Un::Sqrt, two);
                let abs = t.un(Un::Abs, sd);
                let div = t.bin(Bin::Mul, abs, sqrt2);
                let ratio = t.bin(Bin::Div, en, div);
                let erf = t.un(Un::Erf, ratio);
                let half = t.num(0.5);
                let product = t.bin(Bin::Mul, erf, half);
                let half = t.num(0.5);
                t.bin(Bin::Add, product, half)
            } else {
                let two = t.num(2.0);
                let pi = t.num(PI);
                let two_pi = t.bin(Bin::Mul, two, pi);
                let sqrt2pi = t.un(Un::Sqrt, two_pi);
                let product = t.bin(Bin::Mul, x, sqrt2pi);
                let abs = t.un(Un::Abs, sd);
                let prod = t.bin(Bin::Mul, product, abs);
                let square = t.square(en);
                let sd2 = t.square(sd);
                let two = t.num(2.0);
                let div = t.bin(Bin::Mul, sd2, two);
                let ratio = t.bin(Bin::Div, square, div);
                let negated = t.negate(ratio);
                let exp = t.un(Un::Exp, negated);
                t.bin(Bin::Div, exp, prod)
            };
            t.zero_below(x, Bin::LessEqual, en)
        }
        Probability::Weibull { .. } => {
            let (k, l) = (first, second);
            let ratio = t.bin(Bin::Div, x, l);
            let power = t.bin(Bin::Pow, ratio, k);
            let negated = t.negate(power);
            let exp = t.un(Un::Exp, negated);
            let en = if cumulative {
                let one = t.num(1.0);
                t.bin(Bin::Sub, one, exp)
            } else {
                let prod1 = t.bin(Bin::Div, k, l);
                let ratio = t.bin(Bin::Div, x, l);
                let one = t.num(1.0);
                let exponent = t.bin(Bin::Sub, k, one);
                let prod2 = t.bin(Bin::Pow, ratio, exponent);
                let product = t.bin(Bin::Mul, exp, prod2);
                t.bin(Bin::Mul, product, prod1)
            };
            t.zero_below(x, Bin::Less, en)
        }
        Probability::Gamma { .. } => {
            let (k, theta) = (first, second);
            let ratio = t.bin(Bin::Div, x, theta);
            let gamma = t.un(Un::Gamma, k);
            let en = if cumulative {
                let incomplete = t.bin(Bin::GammaIncomplete, k, ratio);
                t.bin(Bin::Div, incomplete, gamma)
            } else {
                let power = t.bin(Bin::Pow, theta, k);
                let div = t.bin(Bin::Mul, gamma, power);
                let negated = t.negate(ratio);
                let exp = t.un(Un::Exp, negated);
                let one = t.num(1.0);
                let exponent = t.bin(Bin::Sub, k, one);
                let power = t.bin(Bin::Pow, x, exponent);
                let product = t.bin(Bin::Mul, exp, power);
                t.bin(Bin::Div, product, div)
            };
            t.zero_below(x, Bin::Less, en)
        }
        Probability::ChiSquared { .. } => {
            let k = second;
            let two = t.num(2.0);
            let half_k = t.bin(Bin::Div, k, two);
            let gamma = t.un(Un::Gamma, half_k);
            let en = if cumulative {
                let two = t.num(2.0);
                let half_x = t.bin(Bin::Div, x, two);
                let incomplete = t.bin(Bin::GammaIncomplete, half_k, half_x);
                t.bin(Bin::Div, incomplete, gamma)
            } else {
                let one = t.num(1.0);
                let exponent = t.bin(Bin::Sub, half_k, one);
                let power = t.bin(Bin::Pow, x, exponent);
                let negated = t.negate(x);
                let two = t.num(2.0);
                let half = t.bin(Bin::Div, negated, two);
                let exp = t.un(Un::Exp, half);
                let en = t.bin(Bin::Mul, power, exp);
                let two = t.num(2.0);
                let power = t.bin(Bin::Pow, two, half_k);
                let div = t.bin(Bin::Mul, gamma, power);
                t.bin(Bin::Div, en, div)
            };
            t.zero_below(x, Bin::Less, en)
        }
        Probability::Erlang { .. } => {
            let (k, l) = (first, second);
            let one = t.num(1.0);
            let k1 = t.bin(Bin::Sub, k, one);
            let factorial = t.un(Un::Factorial, k1);
            let en = if cumulative {
                let product = t.bin(Bin::Mul, x, l);
                let incomplete = t.bin(Bin::GammaIncomplete, k, product);
                t.bin(Bin::Div, incomplete, factorial)
            } else {
                let lk = t.bin(Bin::Pow, l, k);
                let one = t.num(1.0);
                let exponent = t.bin(Bin::Sub, k, one);
                let power = t.bin(Bin::Pow, x, exponent);
                let product = t.bin(Bin::Mul, lk, power);
                let lx = t.bin(Bin::Mul, x, l);
                let negated = t.negate(lx);
                let exp = t.un(Un::Exp, negated);
                let product = t.bin(Bin::Mul, product, exp);
                t.bin(Bin::Div, product, factorial)
            };
            t.zero_below(x, Bin::Less, en)
        }
        Probability::TDistribution { .. } => {
            let v = second;
            if cumulative {
                let half = t.num(0.5);
                let two = t.num(2.0);
                let half_v = t.bin(Bin::Div, v, two);
                let one = t.num(1.0);
                let beta1 = t.push(Node::BetaIncomplete {
                    regularized: true,
                    a: half_v,
                    b: half,
                    x: one,
                });
                let x2 = t.square(x);
                let sum = t.bin(Bin::Add, v, x2);
                let ratio = t.bin(Bin::Div, v, sum);
                let beta2 = t.push(Node::BetaIncomplete {
                    regularized: true,
                    a: half_v,
                    b: half,
                    x: ratio,
                });
                let sgn = t.un(Un::Sgn, x);
                let two = t.num(2.0);
                let half_sgn = t.bin(Bin::Div, sgn, two);
                let difference = t.bin(Bin::Sub, beta1, beta2);
                let product = t.bin(Bin::Mul, half_sgn, difference);
                let half = t.num(0.5);
                t.bin(Bin::Add, half, product)
            } else {
                let x2 = t.square(x);
                let ratio = t.bin(Bin::Div, x2, v);
                let one = t.num(1.0);
                let base = t.bin(Bin::Add, ratio, one);
                let one = t.num(1.0);
                let v1 = t.bin(Bin::Add, v, one);
                let two = t.num(2.0);
                let half = t.bin(Bin::Div, v1, two);
                let exponent = t.negate(half);
                let mult = t.bin(Bin::Pow, base, exponent);
                let two = t.num(2.0);
                let half_v = t.bin(Bin::Div, v, two);
                let gamma_v = t.un(Un::Gamma, half_v);
                let pi = t.num(PI);
                let pi_v = t.bin(Bin::Mul, pi, v);
                let sqrt = t.un(Un::Sqrt, pi_v);
                let div = t.bin(Bin::Mul, gamma_v, sqrt);
                let one = t.num(1.0);
                let v1 = t.bin(Bin::Add, v, one);
                let two = t.num(2.0);
                let half = t.bin(Bin::Div, v1, two);
                let gamma = t.un(Un::Gamma, half);
                let product = t.bin(Bin::Mul, gamma, mult);
                t.bin(Bin::Div, product, div)
            }
        }
        Probability::FDistribution { .. } => {
            let (d1, d2) = (first, second);
            let two = t.num(2.0);
            let half_d1 = t.bin(Bin::Div, d1, two);
            let two = t.num(2.0);
            let half_d2 = t.bin(Bin::Div, d2, two);
            let xd1 = t.bin(Bin::Mul, x, d1);
            let en = if cumulative {
                let sum = t.bin(Bin::Add, xd1, d2);
                let ratio = t.bin(Bin::Div, xd1, sum);
                t.push(Node::BetaIncomplete {
                    regularized: true,
                    a: half_d1,
                    b: half_d2,
                    x: ratio,
                })
            } else {
                let beta = t.bin(Bin::Beta, half_d1, half_d2);
                let mult = t.bin(Bin::Pow, d2, half_d2);
                let power = t.bin(Bin::Pow, xd1, half_d1);
                let mult = t.bin(Bin::Mul, power, mult);
                let sum = t.bin(Bin::Add, xd1, d2);
                let exponent = t.bin(Bin::Add, half_d1, half_d2);
                let power = t.bin(Bin::Pow, sum, exponent);
                let product = t.bin(Bin::Mul, power, x);
                let div = t.bin(Bin::Mul, product, beta);
                t.bin(Bin::Div, mult, div)
            };
            t.zero_below(x, Bin::Less, en)
        }
        _ => return None,
    };
    Some(root)
}

struct Tree<'a> {
    b: &'a mut Builder,
}

impl Tree<'_> {
    fn push(&mut self, node: Node) -> u32 {
        crate::expr::charge(1);
        self.b.push(node)
    }

    fn num(&mut self, v: f64) -> u32 {
        self.push(Node::Num(v))
    }

    fn un(&mut self, op: Un, a: u32) -> u32 {
        self.push(Node::Un(op, a))
    }

    fn bin(&mut self, op: Bin, a: u32, b: u32) -> u32 {
        self.push(Node::Bin(op, a, b))
    }

    /// `ExpressionNode.square`.
    fn square(&mut self, a: u32) -> u32 {
        let two = self.num(2.0);
        self.bin(Bin::Pow, a, two)
    }

    /// `ExpressionNode.reverseSign`: `MinusOne` times the term.
    fn negate(&mut self, a: u32) -> u32 {
        let minus_one = self.push(Node::MinusOne);
        self.bin(Bin::Mul, minus_one, a)
    }

    /// `DistributionFunctionFactory.zeroWhenLessThan(0)`: `If(x < 0, 0, en)`.
    fn zero_below(&mut self, x: u32, op: Bin, en: u32) -> u32 {
        let zero = self.num(0.0);
        let condition = self.bin(op, x, zero);
        let then = self.num(0.0);
        self.push(Node::If(IfMode::Else, condition, then, en))
    }
}
