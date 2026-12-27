// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/cas/AlgoSolveODECas.java
//   source/shared/common/src/main/java/org/geogebra/common/cas/giac/SolveODEGiac.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ArbitraryConstantRegistry.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Read a Giac result as a univariate function. Each command resolves
//! its own symbols, such as a slider or an arbitrary constant.

use super::*;
use crate::algo::calculus::OdeConstant;
use crate::expr::{parse::Parsed, IfMode};
use crate::kernel::Id;

pub(super) fn constant_start(e: &Expr) -> Option<f64> {
    let mut first = None;
    first_constant(e, &mut first, 0);
    first
}

fn is_constant(e: &Expr) -> bool {
    matches!(e, Expr::Name(n) if n.strip_prefix("c_").is_some_and(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())))
}

/// The name that stands for the constant's number in the read answer.
const CONSTANT_OBJECT: &str = "\0constant";

/// The start value of the first constant `replace_constants` meets.
fn first_constant(e: &Expr, start: &mut Option<f64>, depth: usize) {
    if depth > 256 || start.is_some() {
        return;
    }
    match e {
        Expr::Bin(b'*', a, b) => {
            for side in [a, b] {
                if start.is_none() && is_constant(side) {
                    *start = Some(1.0);
                }
            }
            for side in [a, b] {
                if !is_constant(side) {
                    first_constant(side, start, depth + 1);
                }
            }
        }
        _ if is_constant(e) => *start = Some(0.0),
        Expr::Neg(a) => first_constant(a, start, depth + 1),
        Expr::Bin(_, a, b) | Expr::Eq(a, b) => {
            first_constant(a, start, depth + 1);
            first_constant(b, start, depth + 1);
        }
        Expr::Call(_, args) | Expr::List(args) | Expr::Tuple(args) => {
            for a in args {
                first_constant(a, start, depth + 1);
            }
        }
        _ => {}
    }
}

/// `ArbconstReplacer`: a constant that is a factor of a product starts at 1,
/// any other at 0; the first one reads the number `object` when there is
/// one. With a point the constants are silent numbers of value 0
/// (`getSilentArbConst`).
fn replace_constants(e: &mut Expr, labelled: bool, object: &mut Option<OdeConstant>, depth: usize) {
    if depth > 256 {
        return;
    }
    fn take(object: &mut Option<OdeConstant>, start: f64) -> Expr {
        match object.take() {
            Some(_) => Expr::Name(CONSTANT_OBJECT.into()),
            None => Expr::Num(start, None),
        }
    }
    match e {
        Expr::Bin(b'*', a, b) => {
            for side in [a, b] {
                if is_constant(side) {
                    **side = take(object, if labelled { 1.0 } else { 0.0 });
                } else {
                    replace_constants(side, labelled, object, depth + 1);
                }
            }
        }
        _ if is_constant(e) => *e = take(object, 0.0),
        Expr::Neg(a) => replace_constants(a, labelled, object, depth + 1),
        Expr::Bin(_, a, b) | Expr::Eq(a, b) => {
            replace_constants(a, labelled, object, depth + 1);
            replace_constants(b, labelled, object, depth + 1);
        }
        Expr::Call(_, args) | Expr::List(args) | Expr::Tuple(args) => {
            for a in args {
                replace_constants(a, labelled, object, depth + 1);
            }
        }
        _ => {}
    }
}

pub(super) fn read(
    c: &Construction,
    mut e: Expr,
    labelled: bool,
    constant: Option<OdeConstant>,
    symbol: impl Fn(&str) -> Option<Node>,
) -> Option<Parsed> {
    let mut b = crate::expr::equation::Builder::empty();
    let mut object = constant.filter(|_| labelled);
    replace_constants(&mut e, labelled, &mut object, 0);
    let resolve = |name: &str| {
        if name != CONSTANT_OBJECT {
            return symbol(name);
        }
        Some(match constant? {
            OdeConstant::Object(id) => Node::Obj(Id(id as usize)),
            OdeConstant::Value(v) => Node::Num(v),
        })
    };
    let root = build(&mut b, &e, &resolve, 0)?;
    b.finish(c, root).ok()
}

/// The tree of the read expression in `x`: what `GeoFunction.set` keeps of
/// the algebra input's function. `piecewise` is the CAS parser's `If`.
fn build(
    b: &mut crate::expr::equation::Builder,
    e: &Expr,
    symbol: &impl Fn(&str) -> Option<Node>,
    depth: usize,
) -> Option<u32> {
    if depth > 256 {
        return None;
    }
    let next = depth + 1;
    let node = match e {
        Expr::Num(n, _) => Node::Num(*n),
        Expr::Name(name) => match name.as_str() {
            "x" => Node::Var,
            "pi" | "π" => Node::Num(std::f64::consts::PI),
            "e" | "ℯ" => Node::Num(std::f64::consts::E),
            "undef" => Node::Num(f64::NAN),
            _ => symbol(name)?,
        },
        Expr::Neg(a) => {
            let minus = b.push(Node::MinusOne);
            Node::Bin(Bin::Mul, minus, build(b, a, symbol, next)?)
        }
        Expr::Bin(op, l, r) => {
            let op = match op {
                b'+' => Bin::Add,
                b'-' => Bin::Sub,
                b'*' => Bin::Mul,
                b'/' => Bin::Div,
                b'^' => Bin::Pow,
                b'<' => Bin::Less,
                b'>' => Bin::Greater,
                b'L' => Bin::LessEqual,
                b'G' => Bin::GreaterEqual,
                b'&' => Bin::And,
                _ => return None,
            };
            Node::Bin(op, build(b, l, symbol, next)?, build(b, r, symbol, next)?)
        }
        Expr::Call(name, args) if name == "piecewise" && args.len() >= 2 => {
            // conditions and values in pairs, an odd last one the else value
            let pairs = args.len() / 2;
            let mut rest = if args.len() % 2 == 1 {
                build(b, &args[args.len() - 1], symbol, next)?
            } else {
                crate::expr::NONE
            };
            let mode = if args.len() == 3 {
                IfMode::Else
            } else {
                IfMode::List
            };
            for k in (0..pairs).rev() {
                let condition = build(b, &args[2 * k], symbol, next)?;
                let value = build(b, &args[2 * k + 1], symbol, next)?;
                rest = b.push(Node::If(mode, condition, value, rest));
            }
            return Some(rest);
        }
        Expr::Call(name, args) if args.len() == 1 => Node::Un(
            match name.as_str() {
                "sqrt" => Un::Sqrt,
                "sin" => Un::Sin,
                "cos" => Un::Cos,
                "tan" => Un::Tan,
                "exp" => Un::Exp,
                "ln" | "log" => Un::Ln,
                "abs" => Un::Abs,
                "sign" | "sgn" => Un::Sgn,
                "floor" => Un::Floor,
                "ceil" => Un::Ceil,
                "fPart" => Un::FractionalPart,
                _ => return None,
            },
            build(b, &args[0], symbol, next)?,
        ),
        _ => return None,
    };
    Some(b.push(node))
}
