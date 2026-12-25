//! The rules of `Derivative` against a difference quotient: the tree that
//! `NDerivative` builds and the slope that tangents and distances read.

use super::FunctionDerivative;
use crate::kernel::Construction;

/// The value of the derivative tree and the slope of `f(x) = body` at `x`.
fn both(body: &str, x: f64) -> (Construction, f64, f64) {
    let script = format!("f(x) = {body}\ng = NDerivative(f)");
    let c = crate::script::load(&script).unwrap_or_else(|e| panic!("{body}: {e:?}"));
    let (f, g) = (c.id("f").unwrap(), c.id("g").unwrap());
    let tree = c.function_value(g, x).unwrap_or(f64::NAN);
    let slope = FunctionDerivative::new(&c, f).unwrap().slope(x);
    (c, tree, slope)
}

#[test]
fn every_function_rule_agrees_with_a_difference_quotient() {
    let near_zero = [0.35, 0.6];
    let past_one = [1.3, 2.6];
    let mut table: Vec<(&str, [f64; 2])> = Vec::new();
    for name in [
        "sin",
        "cos",
        "tan",
        "csc",
        "sec",
        "cot",
        "sinh",
        "cosh",
        "tanh",
        "csch",
        "sech",
        "coth",
        "asin",
        "asind",
        "acos",
        "acosd",
        "atan",
        "atand",
        "asinh",
        "atanh",
        "sqrt",
        "cbrt",
        "abs",
        "sgn",
        "floor",
        "ceil",
        "round",
        "exp",
        "ln",
        "log",
        "ld",
        "gamma",
        "erf",
        "psi",
        "LambertW",
        "cosIntegral",
        "sinIntegral",
        "expIntegral",
    ] {
        table.push((name, near_zero));
    }
    for name in ["acosh", "cosh", "sec", "atan", "LambertW", "ln", "gamma"] {
        table.push((name, past_one));
    }
    for (name, points) in table {
        for x in points {
            let (c, tree, slope) = both(&format!("{name}(x)"), x);
            let f = c.id("f").unwrap();
            let h = 1e-5;
            let at = |x: f64| c.function_value(f, x).unwrap();
            let quotient = (at(x + h) - at(x - h)) / (2.0 * h);
            let near = |v: f64| (v - quotient).abs() < 1e-7 * quotient.abs().max(1.0);
            assert!(near(tree), "{name}'({x}) = {tree}, not {quotient}");
            assert!(
                near(slope),
                "slope of {name} at {x} is {slope}, not {quotient}"
            );
        }
    }
}

#[test]
fn a_branch_of_lambert_w_has_a_rule() {
    for (body, x, expected) in [
        ("LambertW(x, -1)", -0.25, -7.468331296102528),
        ("LambertW(x, 0)", 0.5, 0.5204186421068739),
    ] {
        let (_, tree, slope) = both(body, x);
        assert!((tree - expected).abs() < 1e-12, "{body}: {tree}");
        assert!((slope - expected).abs() < 1e-12, "{body}: {slope}");
    }
}
