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
