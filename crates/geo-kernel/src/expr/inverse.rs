// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoFunctionInvert.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::eval::{function_entry, scalar, Ctx, Env, Val};
use super::parse::{Parser, MAX_DEPTH};
use super::{children, function_metrics, math, Bin, Node, Un, NONE};
use crate::algo::transform::zero_dilation;

/// Invert keeps the computed expression visible. NInvert continues to
/// evaluate through the hidden numerical operation.
pub(super) fn symbolic(p: &mut Parser<'_>, source: u32) -> Option<Node> {
    let checkpoint = p.saved();
    let variable = p.push_var();
    let mut work = p.nodes.len();
    let result = invert(p, source, variable, MAX_DEPTH, &mut work).map(|id| p.node(id));
    if result.is_none() {
        p.reset(checkpoint);
    }
    result
}

fn invert(
    p: &mut Parser<'_>,
    source: u32,
    result: u32,
    depth: u32,
    work: &mut usize,
) -> Option<u32> {
    let depth = depth.checked_sub(1)?;
    *work = work.checked_sub(1)?;
    let node = p.node(source);
    let (inner, inverse) = match node {
        Node::Var => return Some(result),
        Node::Un(op, inner) => {
            let inverse = match op {
                Un::Sqrt | Un::Cbrt => {
                    let exponent = p.push(Node::Num(if op == Un::Sqrt { 2.0 } else { 3.0 }));
                    Node::Bin(Bin::Pow, result, exponent)
                }
                Un::Log2 | Un::Log10 => {
                    let base = p.push(Node::Num(if op == Un::Log2 { 2.0 } else { 10.0 }));
                    Node::Bin(Bin::Pow, base, result)
                }
                _ => Node::Un(inverse_unary(op)?, result),
            };
            (inner, inverse)
        }
        Node::Bin(op, a, b) => match (p.uses_function_variable(a), p.uses_function_variable(b)) {
            (true, false) => (
                a,
                match op {
                    Bin::Add => Node::Bin(Bin::Sub, result, b),
                    Bin::Sub => Node::Bin(Bin::Add, result, b),
                    Bin::Mul => Node::Bin(Bin::Div, result, b),
                    Bin::Div if !matches!(p.node(b), Node::Num(0.0)) => {
                        Node::Bin(Bin::Mul, b, result)
                    }
                    Bin::Pow | Bin::RootPow => match p.node(b) {
                        Node::Num(2.0) => Node::Un(Un::Sqrt, result),
                        Node::Num(3.0) => Node::Un(Un::Cbrt, result),
                        _ => return None,
                    },
                    _ => return None,
                },
            ),
            (false, true) => (
                b,
                match op {
                    Bin::Add => Node::Bin(Bin::Sub, result, a),
                    Bin::Sub => Node::Bin(Bin::Sub, a, result),
                    Bin::Mul => Node::Bin(Bin::Div, result, a),
                    Bin::Div if !matches!(p.node(a), Node::Num(0.0)) => {
                        Node::Bin(Bin::Div, a, result)
                    }
                    Bin::Pow | Bin::RootPow => Node::Bin(Bin::LogB, a, result),
                    Bin::LogB => Node::Bin(Bin::Pow, a, result),
                    _ => return None,
                },
            ),
            _ => return None,
        },
        Node::If(mode, condition, branch, NONE) => {
            let output = invert(p, branch, result, depth, work)?;
            let condition = substitute(p, condition, output, depth, work)?;
            return Some(p.push(Node::If(mode, condition, output, NONE)));
        }
        _ => return None,
    };
    let result = p.push(inverse);
    invert(p, inner, result, depth, work)
}

fn substitute(
    p: &mut Parser<'_>,
    root: u32,
    variable: u32,
    depth: u32,
    work: &mut usize,
) -> Option<u32> {
    let depth = depth.checked_sub(1)?;
    *work = work.checked_sub(1)?;
    let node = match p.node(root) {
        Node::Var => return Some(variable),
        Node::Un(op, a) => Node::Un(op, substitute(p, a, variable, depth, work)?),
        Node::Bin(op, a, b) => Node::Bin(
            op,
            substitute(p, a, variable, depth, work)?,
            substitute(p, b, variable, depth, work)?,
        ),
        _ if !p.uses_function_variable(root) => return Some(root),
        _ => return None,
    };
    Some(p.push(node))
}

/// Peel off operations along the path to x. An unsupported operation gives
/// no inverse, while a sample outside the inverse's domain gives NaN.
pub(super) fn sample<const M: bool>(ctx: &Ctx<'_, M>, node: u32, y: f64) -> Option<f64> {
    if ctx.stop(1) {
        return None;
    }
    match ctx.node(node) {
        Node::Var => Some(y),
        Node::Un(op, a) => sample(ctx, a, undo_unary(op, y)?),
        Node::Bin(op, l, r) => match (uses_x(ctx, l), uses_x(ctx, r)) {
            (true, false) => sample(ctx, l, undo_right(ctx, op, r, y)?),
            (false, true) => sample(ctx, r, undo_left(op, ctx.full_number(l), y)?),
            _ => None,
        },
        Node::If(_, condition, branch, NONE) => {
            let x = sample(ctx, branch, y)?;
            let at_x = Ctx {
                env: &Env::Value(x),
                ..*ctx
            };
            Some(if matches!(at_x.full(condition).val, Val::B(true, _)) {
                x
            } else {
                f64::NAN
            })
        }
        Node::Apply(f, a) => {
            let e = function_entry(ctx.c, f)?;
            let inner = Ctx {
                e,
                env: &Env::None,
                ..*ctx
            };
            sample(ctx, a, sample(&inner, e.root, y)?)
        }
        Node::Dilate(src, factor, center) => {
            let (r, sx, sy) = ctx.dilation(factor, center);
            if zero_dilation(r) {
                return None;
            }
            let x = sample(ctx, src, (y - (-sy * r + sy)) / r)?;
            Some(x * r - (sx * r - sx))
        }
        Node::Inverse(a) => {
            sample(ctx, a, y)?;
            Some(
                Ctx {
                    env: &Env::Value(y),
                    ..*ctx
                }
                .full_number(a),
            )
        }
        // The reference uses its CAS when these rules do not give an inverse.
        _ => None,
    }
}

fn uses_x<const M: bool>(ctx: &Ctx<'_, M>, i: u32) -> bool {
    if ctx.stop(1) {
        return false;
    }
    match ctx.node(i) {
        Node::Var | Node::Inverse(_) => true,
        // The expanded function may discard its argument altogether.
        Node::Apply(f, a) => function_metrics(ctx.c, f).2 != 0 && uses_x(ctx, a),
        node => children(&node).any(|child| uses_x(ctx, child)),
    }
}

fn undo_unary(op: Un, y: f64) -> Option<f64> {
    let (inverse, arg) = match op {
        Un::Csc => (Un::Asin, 1.0 / y),
        Un::Sec => (Un::Acos, 1.0 / y),
        Un::Cot => (Un::Atan, 1.0 / y),
        Un::Csch => (Un::Asinh, 1.0 / y),
        Un::Sech => (Un::Acosh, 1.0 / y),
        Un::Coth => (Un::Atanh, 1.0 / y),
        Un::Sqrt => return Some(y * y),
        Un::Cbrt => return Some(y * y * y),
        Un::Log2 => return Some(math::my_pow(2.0, y)),
        Un::Log10 => return Some(math::my_pow(10.0, y)),
        _ => (inverse_unary(op)?, y),
    };
    Some(scalar(inverse, arg, false))
}

fn inverse_unary(op: Un) -> Option<Un> {
    Some(match op {
        Un::Sin => Un::Asin,
        Un::Cos => Un::Acos,
        Un::Tan => Un::Atan,
        Un::Asin | Un::AsinD => Un::Sin,
        Un::Acos => Un::Cos,
        Un::Atan => Un::Tan,
        Un::Sinh => Un::Asinh,
        Un::Cosh => Un::Acosh,
        Un::Tanh => Un::Atanh,
        Un::Asinh => Un::Sinh,
        Un::Acosh => Un::Cosh,
        Un::Atanh => Un::Tanh,
        Un::Exp => Un::Ln,
        Un::Ln => Un::Exp,
        _ => return None,
    })
}

fn undo_left(op: Bin, a: f64, y: f64) -> Option<f64> {
    Some(match op {
        Bin::Add => y - a,
        Bin::Sub => a - y,
        Bin::Mul => y / a,
        Bin::Div if a != 0.0 => a / y,
        Bin::Pow | Bin::RootPow => y.ln() / a.ln(),
        Bin::LogB => math::my_pow(a, y),
        _ => return None,
    })
}

fn undo_right<const M: bool>(ctx: &Ctx<'_, M>, op: Bin, r: u32, y: f64) -> Option<f64> {
    let b = ctx.full_number(r);
    Some(match op {
        Bin::Add => y - b,
        Bin::Sub => y + b,
        Bin::Mul => y / b,
        Bin::Div if b != 0.0 => b * y,
        Bin::Pow | Bin::RootPow if b != 0.0 && b.is_finite() => inverse_power(ctx, r, b, y),
        Bin::LogB => math::my_pow(b, 1.0 / y),
        _ => return None,
    })
}

fn inverse_power<const M: bool>(ctx: &Ctx<'_, M>, exponent: u32, b: f64, y: f64) -> f64 {
    if math::is_equal(b, 3.0) {
        return math::cbrt(y);
    }
    if math::is_equal(b, 2.0) {
        return y.sqrt();
    }
    if math::is_equal(b, -1.0) {
        return y.recip();
    }
    let fraction = match ctx.node(exponent) {
        Node::Bin(Bin::Div, n, d) => Some((ctx.full_number(d), ctx.full_number(n))),
        _ => {
            let (n, d) = super::derivative::decimal_to_fraction(b, crate::tol::STANDARD_PRECISION);
            let (n, d) = if n < 0.0 { (-n, -d) } else { (n, d) };
            if n == 0.0 || d == 0.0 {
                return f64::NAN;
            }
            (n < 100.0 && d < 100.0).then_some((d, n))
        }
    };
    if let Some((n, d)) = fraction {
        if y < 0.0 {
            return math::neg_power_integers(y, n, d).unwrap_or_else(|| math::my_pow(y, n / d));
        }
        return math::my_pow(y, n / d);
    }
    math::my_pow(y, 1.0 / b)
}
