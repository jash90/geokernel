//! The rules of `Derivative` against a difference quotient: the tree that
//! `NDerivative` builds and the slope that tangents and distances read.

use super::FunctionDerivative;
use crate::kernel::text::ValueTemplate;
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

#[test]
fn sums_and_products_derive_term_by_term() {
    for (body, x, expected) in [
        ("Sum(x^k, k, 0, 3)", 2.0, 17.0),
        ("Sum(x^k, k, 0, 3)", 0.0, 1.0),
        ("Product(x - k, k, 1, 3)", 0.5, 5.75),
        // the variable of the inner sum bounds nothing outside of it
        ("Sum(Sum(x^(k j), k, 1, j), j, 1, 2)", 2.0, 1.0 + 4.0 + 32.0),
        ("x Sum(x^k, k, 0, 1) + Sum(k, k, 1, 3) x", 2.0, 11.0),
        // more terms than one chain holds
        ("Sum(x^k, k, 0, 200)", 0.5, 4.0),
    ] {
        let (_, tree, slope) = both(body, x);
        assert!((tree - expected).abs() < 1e-9, "{body}: {tree}");
        assert!((slope - expected).abs() < 1e-9, "{body}: {slope}");
    }
}

#[test]
fn a_node_without_a_rule_has_no_derivative() {
    // the incomplete beta function and `zeta` have no rule in `Derivative`
    for body in ["beta(2, 3, x)", "x + zeta(x)"] {
        let (_, tree, slope) = both(body, 0.5);
        assert!(tree.is_nan(), "{body}: {tree}");
        assert!(slope.is_nan(), "{body}: {slope}");
    }
    // a command that does not read the variable is a constant
    let (_, tree, slope) = both("x + Sum(k, k, 1, 3)", 0.5);
    assert_eq!((tree, slope), (1.0, 1.0));
}

#[test]
fn a_fold_of_too_many_terms_stops() {
    for body in [
        "Sum(x^k, k, 0, 1000000000)",
        "Sum(Sum(x^(k j), k, 1, 9999), j, 1, 9999)",
    ] {
        let (c, tree, slope) = both(body, 0.5);
        assert!(tree.is_nan() && slope.is_nan(), "{body}: {tree} {slope}");
        drop(c);
    }
}

/// A derivative with a part of its terms would be a large tree without a
/// value that every view samples.
#[test]
fn a_derivative_of_too_many_terms_keeps_no_tree() {
    let c = crate::script::load(
        "a = 1\nf(x) = Sum(Sum(a x^k, k, 0, j), j, 0, 220)\ng = NDerivative(f)\nh(x) = f'(x)",
    )
    .unwrap();
    for name in ["g", "h"] {
        assert_eq!(
            c.value(c.id(name).unwrap()),
            crate::Value::Undefined,
            "{name}"
        );
    }
}

#[test]
fn the_integral_of_a_sum_draws_its_random_numbers() {
    let mut c = Construction::new();
    c.set_random_seed(1);
    for line in [
        "f(x) = Sum(1 + random() x, k, 1, 3)",
        "i = Integral(f, 0, 1)",
    ] {
        crate::script::exec(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    let crate::Value::Number(area) = c.value(c.id("i").unwrap()) else {
        panic!("no number")
    };
    assert!(area > 3.0 && area < 4.5, "{area}");
}

/// Writing a random number as a fraction must not draw it again: the draws
/// of the whole construction come from one generator.
#[test]
fn a_fraction_leaves_the_random_numbers_alone() {
    let next = |written: bool| {
        let mut c = Construction::new();
        c.set_random_seed(1);
        let mut run = |line: &str| {
            crate::script::exec(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        };
        run("L = Sequence(10 i, i, 3, 90)");
        run("b = RandomElement(L)");
        run("$symbolic(b, true)");
        if written {
            let b = c.id("b").unwrap();
            c.symbolic_value_string(b, ValueTemplate::Algebra);
        }
        crate::script::exec(&mut c, "r = RandomBetween(1, 1000000)").unwrap();
        c.value(c.id("r").unwrap())
    };
    assert_eq!(next(true), next(false));
}
