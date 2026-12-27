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
use crate::expr::{parse::Parsed, IfMode};

pub(super) fn read(
    c: &Construction,
    e: &Expr,
    symbol: impl Fn(&str) -> Option<Node>,
) -> Option<Parsed> {
    let mut b = crate::expr::equation::Builder::empty();
    let root = build(&mut b, e, &symbol, 0)?;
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
