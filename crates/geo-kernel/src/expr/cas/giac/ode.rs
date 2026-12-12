// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/cas/AlgoSolveODECas.java
//   source/shared/common/src/main/java/org/geogebra/common/cas/giac/SolveODEGiac.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ArbitraryConstantRegistry.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `SolveODE(f)` and `SolveODE(f, P)` with the Giac backend
//! (`AlgoSolveODECas`): the slope printed into the `SolveODE.1` or
//! `SolveODEPoint.2` template, and the answer read back as a function.

use super::*;
use crate::algo::calculus::OdeConstant;
use crate::expr::parse::Parsed;
use crate::expr::IfMode;
use crate::kernel::Id;

/// `SolveODE.1` of `SolveODEGiac`, as `GiacMacro.last` joins it.
const SOLVE_ODE_1: &str = "[[solveodeans:=?],[solveodeans:=when((%0)[0]==equal,when(size(lname(%0) intersect [x])==0&&size(lname(quote(%0)) intersect [y])>0&&size(lname(quote(%0)) minus [y])>0,normal(map(desolve(%0,x,y),x->y=x)),normal(map(desolve(%0),x->y=x))),normal(map(desolve(y'=%0),x->y=x)))],,when(length(solveodeans)==1,solveodeans[0],solveodeans)][-1]";
/// `SolveODEPoint.2`, the form `AlgoSolveODECas` uses with a point.
const SOLVE_ODE_POINT_2: &str = "regroup(check_derivative(desolve(y'=%0,x,y,%1),%1))";

/// The solution of `y' = slope` through `point`, `None` when Giac gives
/// none the algebra input reads as a function. `of_two` marks a slope of
/// `x` and `y` stored with local variables. Without a point, the first
/// arbitrary constant of the answer reads the free number `constant`.
pub(crate) fn solve(
    c: &Construction,
    slope: &Entry,
    of_two: bool,
    point: Option<(f64, f64)>,
    constant: Option<OdeConstant>,
) -> Option<Parsed> {
    let raw = answer(c, slope, of_two, point)?;
    read(c, &raw, point.is_none(), constant)
}

/// The start value of the arbitrary constant of `SolveODE(slope)`, `None`
/// when the answer has none: 1 for a factor of a product, else 0
/// (`ArbconstReplacer` with `nextConst(index, 1)` and `nextConst(index)`).
pub(crate) fn constant_start(c: &Construction, slope: &Entry, of_two: bool) -> Option<f64> {
    let raw = answer(c, slope, of_two, None)?;
    let e = solution(&raw)?;
    let mut start = None;
    first_constant(&e, &mut start, 0);
    start
}

/// Giac's answer to the `SolveODE` template. The last input and answer are
/// kept, so that a new value of the constant does not ask Giac again
/// (`oldCASstring`).
fn answer(
    c: &Construction,
    slope: &Entry,
    of_two: bool,
    point: Option<(f64, f64)>,
) -> Option<String> {
    if !crate::expr::has_cas() || geo_giac::backend() != geo_giac::Backend::Giac {
        return None;
    }
    let mut printer = Printer::new(c, vec!["x".into(), "y".into(), "z".into()], false);
    if of_two {
        printer.parameter = Some("x");
    }
    let mut function = String::new();
    printer.expr(slope, slope.root, &mut function)?;
    let input = match point {
        Some((x, y)) => {
            let mut at = String::from("point(");
            printer.number(x, &mut at);
            at.push(',');
            printer.number(y, &mut at);
            at.push(')');
            row_fill(SOLVE_ODE_POINT_2, &[&function, &at])?
        }
        None => row_fill(SOLVE_ODE_1, &[&function])?,
    };
    thread_local! {
        static LAST: std::cell::RefCell<Option<(String, Option<String>)>> =
            const { std::cell::RefCell::new(None) };
    }
    if let Some(raw) = LAST.with(|last| {
        last.borrow()
            .as_ref()
            .filter(|(text, _)| *text == input)
            .map(|(_, raw)| raw.clone())
    }) {
        return raw;
    }
    let raw = evaluate_raw(&input);
    LAST.with(|last| *last.borrow_mut() = Some((input, raw.clone())));
    raw
}

/// `AlgoSolveODECas.updateG`: the first element of a list, the right side
/// of `y = ...`.
fn solution(text: &str) -> Option<Expr> {
    // a failed evaluation (`post_process`)
    if text == "?" {
        return None;
    }
    let mut e = parse(text).or_else(|| syntax::parse(text, true))?;
    if let Expr::List(items) = e {
        e = items.into_iter().next()?;
    }
    if let Expr::Eq(left, right) = e {
        if !matches!(*left, Expr::Name(ref n) if n == "y") {
            return None;
        }
        e = *right;
    }
    Some(e)
}

/// The answer with every arbitrary constant replaced: the first by the
/// number `constant` when there is one.
fn read(
    c: &Construction,
    text: &str,
    labelled: bool,
    constant: Option<OdeConstant>,
) -> Option<Parsed> {
    let mut e = solution(text)?;
    let mut object = constant.filter(|_| labelled);
    replace_constants(&mut e, labelled, &mut object, 0);
    let mut b = crate::expr::equation::Builder::empty();
    let root = build(&mut b, &e, constant, 0)?;
    b.finish(c, root).ok()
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

/// The tree of the read expression in `x`: what `GeoFunction.set` keeps of
/// the algebra input's function. `piecewise` is the CAS parser's `If`.
fn build(
    b: &mut crate::expr::equation::Builder,
    e: &Expr,
    constant: Option<OdeConstant>,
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
            CONSTANT_OBJECT => match constant? {
                OdeConstant::Object(id) => Node::Obj(Id(id as usize)),
                OdeConstant::Value(v) => Node::Num(v),
            },
            _ => return None,
        },
        Expr::Neg(a) => {
            let minus = b.push(Node::MinusOne);
            Node::Bin(Bin::Mul, minus, build(b, a, constant, next)?)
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
            Node::Bin(
                op,
                build(b, l, constant, next)?,
                build(b, r, constant, next)?,
            )
        }
        Expr::Call(name, args) if name == "piecewise" && args.len() >= 2 => {
            // conditions and values in pairs, an odd last one the else value
            let pairs = args.len() / 2;
            let mut rest = if args.len() % 2 == 1 {
                build(b, &args[args.len() - 1], constant, next)?
            } else {
                crate::expr::NONE
            };
            let mode = if args.len() == 3 {
                IfMode::Else
            } else {
                IfMode::List
            };
            for k in (0..pairs).rev() {
                let condition = build(b, &args[2 * k], constant, next)?;
                let value = build(b, &args[2 * k + 1], constant, next)?;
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
                _ => return None,
            },
            build(b, &args[0], constant, next)?,
        ),
        _ => return None,
    };
    Some(b.push(node))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str, labelled: bool, x: f64) -> Option<f64> {
        let c = Construction::new();
        let parsed = read(&c, text, labelled, None)?;
        Some(crate::expr::sample_parsed(&c, &parsed, x))
    }

    fn start(text: &str) -> Option<f64> {
        let mut first = None;
        first_constant(&solution(text)?, &mut first, 0);
        first
    }

    #[test]
    fn the_first_constant_reads_its_number() {
        let mut c = Construction::new();
        let k = c.add("c_1", crate::kernel::Def::Number(2.0)).unwrap();
        let k = Some(OdeConstant::Object(k.0 as u32));
        let parsed = read(&c, "y=(c_0+1/2*x^2)", true, k).unwrap();
        assert_eq!(crate::expr::sample_parsed(&c, &parsed, 2.0), 4.0);
        c.set_number(c.id("c_1").unwrap(), -1.0).unwrap();
        assert_eq!(crate::expr::sample_parsed(&c, &parsed, 2.0), 1.0);
        // a product reads it as a factor
        let parsed = read(&c, "y=(c_0*ℯ^x)", true, k).unwrap();
        assert_eq!(crate::expr::sample_parsed(&c, &parsed, 0.0), -1.0);
        // with a point the constant stays a silent zero
        let parsed = read(&c, "c_0*x+1", false, k).unwrap();
        assert_eq!(crate::expr::sample_parsed(&c, &parsed, 3.0), 1.0);
        // the value a deleted constant had
        let kept = Some(OdeConstant::Value(3.0));
        let parsed = read(&c, "y=(c_0+1/2*x^2)", true, kept).unwrap();
        assert_eq!(crate::expr::sample_parsed(&c, &parsed, 2.0), 5.0);
    }

    #[test]
    fn the_start_value_follows_the_place_of_the_constant() {
        assert_eq!(start("y=(c_0+1/2*x^2)"), Some(0.0));
        assert_eq!(start("y=(c_0*ℯ^(x^2/2))"), Some(1.0));
        assert_eq!(start("y=(ℯ^x*c_0)"), Some(1.0));
        assert_eq!(start("y=(1/2*x^2)"), None);
        assert_eq!(start("?"), None);
    }

    #[test]
    fn constants_take_the_registry_values() {
        // a term of a sum is 0, a factor of a product 1 (ArbconstReplacer)
        assert_eq!(value("y=(c_0-cos(x))", true, 0.0), Some(-1.0));
        let e = std::f64::consts::E;
        assert!((value("y=(c_0*ℯ^(x^2/2))", true, 2.0).unwrap() - e * e).abs() < 1e-12);
        // with a point every constant is a silent zero
        assert_eq!(value("c_0*x+1", false, 3.0), Some(1.0));
    }

    #[test]
    fn piecewise_answers_read_as_conditions() {
        let text = "y=(c_0+piecewise(0>x,1/2*x^2,x^2))";
        assert_eq!(value(text, true, -2.0), Some(2.0));
        assert_eq!(value(text, true, 3.0), Some(9.0));
    }

    #[test]
    fn other_answers_are_no_function() {
        assert_eq!(value("y^2=x+c_0", true, 1.0), None);
        assert_eq!(value("?", false, 1.0), None);
    }
}
