use crate::kernel::{Construction, Def, Kind, Value};
use crate::script::{exec, load};

pub(super) fn num(c: &Construction, label: &str) -> f64 {
    match c.value(c.id(label).unwrap()) {
        Value::Number(v) => v,
        other => panic!("`{label}` is {other:?}"),
    }
}

#[test]
fn a_saved_function_binds_operands_and_preserves_command_arguments() {
    for (body, expected) in [
        ("g + (g)", "g(x) + (g(x))"),
        ("g + Derivative((g))", "g(x) + Derivative((g))"),
        ("g + Element({g, h}, 1)", "g(x) + Element({g, h}, 1)"),
        ("sin(g) + g", "sin(g(x)) + g(x)"),
    ] {
        let c = load(&format!("g(x) = x^3\nh(x) = x^4\nf(x) = {body}")).unwrap();
        let id = c.id("f").unwrap();
        let line = super::saved_function_expression(&c, id, "f(x)", body);
        assert_eq!(line, Some(format!("f(x) = {expected}")));
    }
}

fn check_full_call(def: &str, before: f64, after: f64) {
    let mut c = load(&format!(
        "n = 2\nF(a,b,c) = a + b + c\nD(a,b,c) = a + 10 b + 100 c\n{def}\nu = h(3)"
    ))
    .unwrap();
    assert_eq!(num(&c, "u"), before, "n = 2: {def}");
    c.set_number(c.id("n").unwrap(), 4.).unwrap();
    assert_eq!(num(&c, "u"), after, "n = 4: {def}");
}

#[test]
fn full_calls_follow_variable_and_parameter() {
    check_full_call("h(x) = F(x, 1, 2)", 6.0, 6.0);
    check_full_call("h(t) = F(1, 2, t)", 6.0, 6.0);
    check_full_call("h(x) = F(x, n, 2)", 7.0, 9.0);
    check_full_call("h(t) = F(1, n, t)", 6.0, 8.0);
}

#[test]
fn nested_full_calls_keep_argument_order() {
    check_full_call("h(t) = D(1, 2, t)", 321.0, 321.0);
    check_full_call("h(x) = F(F(x, 1, 2), n, F(1, 2, x))", 14.0, 16.0);
    check_full_call("h(t) = D(D(t, 1, 2), n, t)", 533.0, 553.0);
}

#[test]
fn a_new_body_sets_the_extra_argument_once_before_expansion() {
    let mut c = load("n = 2\nF(a,b,c) = a + b + c\nw = F(0,0,9)\nh(x) = F(x,1,n)").unwrap();
    let f = c.id("F").unwrap();
    let h = c.id("h").unwrap();
    assert_eq!(c.function_slice_value_xy(f, 0., 0.), Some(2.));
    c.set_number(c.id("n").unwrap(), 4.).unwrap();
    assert_eq!(c.function_value(h, 3.), Some(8.));
    assert_eq!(c.function_slice_value_xy(f, 0., 0.), Some(2.));
    assert!(c.function_calls_out_of_order());
    assert!(c.reset_command_variables().unwrap());
    assert_eq!(c.function_slice_value_xy(f, 0., 0.), Some(9.));
    assert!(!c.function_calls_out_of_order());
}

#[test]
fn applying_a_body_does_not_set_the_extra_argument() {
    let mut c =
        load("n = 2\nF(a,b,c) = a + b + c\nw = F(0,0,9)\nh(x) = F(x,1,n)\nu = h(3)").unwrap();
    let f = c.id("F").unwrap();
    c.set_number(c.id("n").unwrap(), 4.).unwrap();
    assert_eq!(num(&c, "u"), 8.);
    assert_eq!(c.function_slice_value_xy(f, 0., 0.), Some(2.));
    assert!(c.reset_command_variables().unwrap());
    assert_eq!(c.function_slice_value_xy(f, 0., 0.), Some(9.));
}

#[test]
fn the_numeric_reader_keeps_the_direct_call_even_when_the_body_runs_last() {
    for (line, number) in [
        ("F(1,2,7) + h(3)", 16.),
        ("h(3) + F(1,2,7)", 16.),
        ("h(F(1,2,7))", 13.),
    ] {
        let c = load(&format!(
            "F(a,b,c) = a + b + c\nh(x) = F(1,2,x)\nu = {line}"
        ))
        .unwrap();
        assert_eq!(num(&c, "u"), number, "{line}");
        assert_eq!(
            c.function_slice_value_xy(c.id("F").unwrap(), 0., 0.),
            Some(7.),
            "{line}"
        );
    }
}

#[test]
fn full_arguments_and_two_coordinate_calls_use_different_slices() {
    let mut c = load("n = 2\nF(a,b,c) = a + 2 b + 3 c\np = F(0,1,n)\nq = F(2,3,7)").unwrap();
    let f = c.id("F").unwrap();
    assert_eq!(num(&c, "p"), 8.0);
    assert_eq!(num(&c, "q"), 29.0);
    assert_eq!(c.function_value_xy(f, 3., 5.), Some(13.));
    assert_eq!(c.function_slice_value_xy(f, 3., 5.), Some(34.));
    assert!(exec(&mut c, "r = F(1,2)").is_err());
    assert!(exec(&mut c, "r = F(1,2,3,4)").is_err());
    assert_eq!(c.function_slice_value_xy(f, 3., 5.), Some(34.));
    c.set_number(c.id("n").unwrap(), 4.).unwrap();
    assert_eq!(num(&c, "p"), 14.0);
    assert_eq!(c.function_value_xy(f, 3., 5.), Some(13.));
    assert_eq!(c.function_slice_value_xy(f, 3., 5.), Some(25.));
    assert!(c.function_calls_out_of_order());
    assert!(c.reset_command_variables().unwrap());
    assert_eq!(c.function_slice_value_xy(f, 3., 5.), Some(34.));
    assert!(!c.function_calls_out_of_order());
    assert!(!c.reset_command_variables().unwrap());
    c.set_number(c.id("n").unwrap(), 3.).unwrap();
    assert_eq!(c.function_slice_value_xy(f, 3., 5.), Some(22.));
}

#[test]
fn the_unselected_if_argument_still_keeps_its_last_call() {
    let mut c = load("n = 3\nF(a,b,c) = a + 2 b + 3 c\np = If(n > 2, F(0,1,4), 0)").unwrap();
    let f = c.id("F").unwrap();
    assert_eq!(c.function_slice_value_xy(f, 3., 5.), Some(25.));
    c.set_number(c.id("n").unwrap(), 1.).unwrap();
    assert_eq!(num(&c, "p"), 0.0);
    assert_eq!(c.function_slice_value_xy(f, 3., 5.), Some(25.));
}

#[test]
fn independent_functions_do_not_need_replay() {
    let mut c =
        load("n = 2\nF(a,b,c) = a + b + c\nG(a,b,c) = a + b + c\np = F(0,0,n)\nq = G(0,0,7)")
            .unwrap();
    c.set_number(c.id("n").unwrap(), 4.).unwrap();
    assert!(!c.function_calls_out_of_order());
    assert!(!c.reset_command_variables().unwrap());
}

#[test]
fn an_expanded_function_does_not_replace_the_direct_call() {
    let c = load("G(a,b,c) = a + b + c\nF(a,b,c) = G(a,b,c)\np = G(0,0,6) + F(1,2,3)").unwrap();
    assert_eq!(num(&c, "p"), 12.0);
    assert_eq!(
        c.function_slice_value_xy(c.id("G").unwrap(), 3., 5.),
        Some(14.)
    );
}

#[test]
fn precedence_follows_the_grammar() {
    let c = load(
        "a = 3\n\
         c = -2^2\n\
         d = 2^-1\n\
         f = 2^3^2\n\
         g = -a^2\n\
         h = 2^-a^2\n\
         k = a/2a\n\
         m = a/2 a\n\
         n = 1/2/2\n\
         p = 3!^2\n\
         q = -3!\n\
         r = 2^3!\n\
         s = 2a!\n\
         t = a 3^2\n\
         u = 2(a + 1)\n\
         v = (a + 1)(a - 1)\n\
         w = 2^2\u{b2}\n",
    )
    .unwrap();
    for (label, want) in [
        ("c", -4.0),
        ("d", 0.5),
        ("f", 512.0),
        ("g", -9.0),
        ("h", 512.0),
        ("k", 4.5),
        ("m", 4.5),
        ("n", 0.25),
        ("p", 36.0),
        ("q", -6.0),
        ("r", 64.0),
        ("s", 12.0),
        ("t", 27.0),
        ("u", 8.0),
        ("v", 8.0),
        ("w", 16.0),
    ] {
        assert_eq!(num(&c, label), want, "{label}");
    }
}

#[test]
fn functions_constants_and_bars() {
    let c = load(
        "a = 2\n\
         b = 3\n\
         c = sin a\n\
         d = a sin b\n\
         f = |a - 5|\n\
         g = log(2, 8)\n\
         h = log(100)\n\
         k = ld(8)\n\
         m = atan2(1, 1)\n\
         n = round(2.675, 2)\n\
         p = e^0\n\
         q = 2pi\n",
    )
    .unwrap();
    assert_eq!(num(&c, "c"), 2f64.sin());
    assert_eq!(num(&c, "d"), 2.0 * 3f64.sin());
    assert_eq!(num(&c, "f"), 3.0);
    assert!((num(&c, "g") - 3.0).abs() < 1e-15);
    assert!((num(&c, "h") - 2.0).abs() < 1e-15);
    assert_eq!(num(&c, "k"), 3.0);
    assert_eq!(num(&c, "m"), std::f64::consts::FRAC_PI_4);
    assert_eq!(num(&c, "n"), 2.68);
    assert_eq!(num(&c, "p"), 1.0);
    assert_eq!(num(&c, "q"), std::f64::consts::TAU);
}

#[test]
fn degrees_make_floor_work_in_whole_degrees() {
    let c = load("a = 30.7\nf = a°\ng = floor(f)\nh = floor(2 f)\nk = floor(a)\n").unwrap();
    let deg = std::f64::consts::PI / 180.0;
    assert!((num(&c, "g") - 30.0 * deg).abs() < 1e-15);
    assert!((num(&c, "h") - 61.0 * deg).abs() < 1e-15);
    assert_eq!(num(&c, "k"), 30.0);
}

#[test]
fn an_infinite_number_is_a_defined_value() {
    // `GeoNumeric.isDefined` only refuses NaN (golden group `infinity`)
    let mut c = load("a = 2\nc = 1/a\nd = 1/c\nf = atan(c)\ng = c - c\n").unwrap();
    let a = c.id("a").unwrap();
    c.set_number(a, 0.0).unwrap();
    assert_eq!(num(&c, "c"), f64::INFINITY);
    assert_eq!(c.infinite_number(c.id("c").unwrap()), Some(f64::INFINITY));
    assert_eq!(c.value(c.id("g").unwrap()), Value::Undefined);
    assert_eq!(num(&c, "d"), 0.0);
    assert_eq!(num(&c, "f"), std::f64::consts::FRAC_PI_2);
    c.set_number(a, -0.0).unwrap();
    assert_eq!(num(&c, "c"), f64::NEG_INFINITY);
    assert_eq!(num(&c, "f"), -std::f64::consts::FRAC_PI_2);
    assert!(num(&c, "d").is_sign_negative());
    // the same through a point that moves from 0 to -0
    let mut c = load("P = (0, 0)\nc = 1/x(P)\nf = atan(c)\n").unwrap();
    let p = c.id("P").unwrap();
    c.move_point(p, -0.0, 0.0).unwrap();
    assert_eq!(num(&c, "f"), -std::f64::consts::FRAC_PI_2);
}

#[test]
fn a_negative_base_with_a_fraction_has_a_real_root() {
    let c =
        load("a = -8\nc = a^(1/3)\nd = a^(2/3)\nf = a^(-1/3)\ng = a^-(1/3)\nh = a^0.5\n").unwrap();
    assert_eq!(num(&c, "c"), -2.0);
    assert!((num(&c, "d") - 4.0).abs() < 1e-15);
    assert_eq!(num(&c, "f"), -0.5);
    assert_eq!(num(&c, "g"), -0.5);
    assert_eq!(c.value(c.id("h").unwrap()), Value::Undefined);
}

#[test]
fn constant_expressions_are_free() {
    let mut c = load("c = 2 + 3\nf = c + 1\nP = (1, 2) * 2\nu = (1; 0)\n").unwrap();
    let id = c.id("c").unwrap();
    assert_eq!(c.def(id), Def::Number(5.0));
    c.set_number(id, 7.0).unwrap();
    assert_eq!(num(&c, "f"), 8.0);
    assert_eq!(c.def(c.id("P").unwrap()), Def::FreePoint { x: 2.0, y: 4.0 });
    assert_eq!(c.kind(c.id("u").unwrap()), Kind::Vector);
}

#[test]
fn points_and_vectors_follow_the_label() {
    let mut c = load(
        "A = (1, 2)\nB = (4, 6)\nu = (1, 2)\nv = (3, -1)\n\
         M = (A + B)/2\nm = (A + B)/2\ns = u v\nl = abs(v)\nS = A + 1\n\
         k = x(A) + y(B)\nd = Distance(A, B) / 2\nN = (Midpoint(A, B) + u) / 2\n",
    )
    .unwrap();
    let v = |c: &Construction, l: &str| c.value(c.id(l).unwrap());
    assert_eq!(v(&c, "M"), Value::Point { x: 2.5, y: 4.0 });
    assert_eq!(v(&c, "m"), Value::Vector { x: 2.5, y: 4.0 });
    assert_eq!(num(&c, "s"), 1.0);
    assert_eq!(num(&c, "l"), 10f64.sqrt());
    assert_eq!(v(&c, "S"), Value::Point { x: 2.0, y: 3.0 });
    assert_eq!(num(&c, "k"), 7.0);
    assert_eq!(num(&c, "d"), 2.5);
    assert_eq!(v(&c, "N"), Value::Point { x: 1.75, y: 3.0 });
    // no helper object for the commands
    assert_eq!(c.len(), 12);
    let a = c.id("A").unwrap();
    c.move_point(a, 0.0, 0.0).unwrap();
    assert_eq!(num(&c, "k"), 6.0);
    assert!((num(&c, "d") - 52f64.sqrt() / 2.0).abs() < 1e-15);
    assert_eq!(v(&c, "N"), Value::Point { x: 1.5, y: 2.5 });
}

#[test]
fn errors_leave_the_construction_unchanged() {
    let mut c = load("a = 1\nA = (0, 0)\n").unwrap();
    for bad in [
        "b = a +",
        "b = Z + 1",
        "b = (a, A)",
        "b = sgn(A)",
        "b = ((((1",
        "b = 1 / Line(A, A)",
        "b = Distance(A, x(A))",
        "b = sin",
        "a = a + 2",
    ] {
        let before = (c.len(), c.exprs.len());
        assert!(exec(&mut c, bad).is_err(), "{bad}");
        assert_eq!((c.len(), c.exprs.len()), before, "{bad}");
    }
    let before = (c.len(), c.exprs.len());
    let deep = format!("b = {}1{}", "(".repeat(10_000), ")".repeat(10_000));
    assert!(exec(&mut c, &deep).is_err());
    let long = format!("b = 1{}", " + 1".repeat(100_000));
    assert!(exec(&mut c, &long).is_err());
    assert_eq!((c.len(), c.exprs.len()), before);
}

pub(super) fn sample(c: &Construction, label: &str, x: f64) -> Option<f64> {
    c.function_value(c.id(label).unwrap(), x)
}

#[test]
fn inverse_chains_are_bounded_at_creation_update_and_sampling() {
    let mut c = load("n = 2\ng0(x) = x + n\ng1 = Invert(g0)\ng2 = Invert(g1)").unwrap();
    let before = super::work_done();
    exec(&mut c, "g3 = Invert(g2)").unwrap();
    assert!(super::work_done() > before, "inversion was not metered");

    let mut last = 3;
    for index in 4..=50 {
        let before = super::work_done();
        let len = c.len();
        match exec(&mut c, &format!("g{index} = Invert(g{last})")) {
            Ok(_) => last = index,
            Err(error) => {
                assert!(error.contains("the expression is too large to evaluate"));
                assert_eq!(c.len(), len);
            }
        }
        assert!(super::work_done() - before <= super::MAX_EVALUATION_WORK + super::MAX_OVERRUN);
    }
    assert!(last < 50, "the static cost did not stop the chain");
    // A chain of invertible expressions is undone symbolically, bounded by
    // the inversion depth and its work budget.
    let before = super::work_done();
    let inline = format!("g = {}x{}", "Invert(".repeat(50), ")".repeat(50));
    exec(&mut c, &inline).unwrap();
    assert_eq!(sample(&c, "g", 7.0), Some(7.0));
    assert!(super::work_done() - before <= super::MAX_EVALUATION_WORK + super::MAX_OVERRUN);
    // An expression that cannot be undone still builds a chain of numerical
    // inverses, which the static cost stops.
    let inline = format!("h = {}sin(x) + x{}", "Invert(".repeat(50), ")".repeat(50));
    assert!(exec(&mut c, &inline)
        .unwrap_err()
        .contains("the expression is too large to evaluate"));

    let last_label = format!("g{last}");
    let n = c.id("n").unwrap();
    let before = super::work_done();
    super::eval::with_work_limit(10, || c.set_number(n, 4.0)).unwrap();
    assert!(!c.value(c.id(&last_label).unwrap()).is_defined());
    assert!(super::work_done() > before);

    c.set_number(n, 5.0).unwrap();
    assert_eq!(sample(&c, "g2", 7.0), Some(12.0));
    assert_eq!(sample(&c, "g3", 7.0), Some(2.0));
    let before = super::work_done();
    assert!(sample(&c, &last_label, 7.0).is_some_and(f64::is_finite));
    assert!((1..=super::MAX_EVALUATION_WORK + super::MAX_OVERRUN)
        .contains(&(super::work_done() - before)));
    assert!(
        super::eval::with_work_limit(10, || sample(&c, &last_label, 7.0)).is_some_and(f64::is_nan)
    );
}

#[test]
fn functions_are_sampled_expanded_and_applied() {
    let mut c = load(
        "a = 2\n\
         f(x) = x^2 - 2*x + a\n\
         g(x) = f(x) + sin(x)\n\
         h(x) = f(f(x))\n\
         v = f(2)\n\
         w = h(a)\n\
         p = f(a) + g(1)\n\
         k(x) = 3\n",
    )
    .unwrap();
    assert_eq!(c.kind(c.id("f").unwrap()), Kind::Function);
    assert_eq!(c.value(c.id("k").unwrap()), Value::Function);
    assert_eq!(sample(&c, "f", -8.0), Some(82.0));
    assert_eq!(sample(&c, "g", 0.5), Some(1.729425538604203));
    assert_eq!(sample(&c, "h", -0.5), Some(6.0625));
    assert_eq!(sample(&c, "k", 1.0), Some(3.0));
    assert_eq!(sample(&c, "v", 1.0), None);
    assert_eq!(num(&c, "v"), 2.0);
    assert_eq!(num(&c, "w"), 2.0);
    assert_eq!(num(&c, "p"), 3.8414709848078967);
    c.set_number(c.id("a").unwrap(), -3.0).unwrap();
    assert_eq!(sample(&c, "h", 0.5), Some(18.5625));
    assert_eq!(num(&c, "w"), 117.0);
}

#[test]
fn folds_in_the_variable_of_a_function_are_sampled() {
    let mut c = load(
        "g(x) = Sum(x^k, k, 1, 3)\n\
         h(x) = Product(x + k, k, 1, 2)\n\
         a = g(2)\n\
         n = 3\n\
         p(x) = Sum(k x, k, 1, n)\n",
    )
    .unwrap();
    assert_eq!(sample(&c, "g", 2.0), Some(14.0));
    assert_eq!(sample(&c, "h", 1.0), Some(6.0));
    assert_eq!(num(&c, "a"), 14.0);
    assert_eq!(sample(&c, "p", 1.0), Some(6.0));
    c.set_number(c.id("n").unwrap(), 1.0).unwrap();
    assert_eq!(sample(&c, "p", 1.0), Some(1.0));
    // the bare form is a function too
    let c = load("g = Sum(x^k, k, 1, 3)\nh = Product(x + k, k, 1, 2)").unwrap();
    assert_eq!(c.kind(c.id("g").unwrap()), Kind::Function);
    assert_eq!(sample(&c, "g", 2.0), Some(14.0));
    assert_eq!(sample(&c, "h", 2.0), Some(12.0));
    // a sample does a bounded share of the work of an evaluation
    let c = load("g(x) = Sum(x^k, k, 1, 1E12)").unwrap();
    let before = crate::expr::work_done();
    assert!(sample(&c, "g", 2.0).is_some_and(f64::is_nan));
    assert!(crate::expr::work_done() - before <= 2 * crate::expr::SAMPLE_CALL_WORK);
}

#[test]
fn a_fold_of_a_list_expression_is_element_wise() {
    let c = load(
        "p = Product({k, 2k}, k, 1, 3)\n\
         s = Sum({k, 2k}, k, 1, 3)\n\
         q = Product({k, k + 1}, k, 1, 2)\n\
         u = Sum({(1, 2), (3, 4)}, k, 1, 2)\n\
         w = Product({(1, 2), (3, 4)}, k, 1, 2)\n\
         m = Product({(1, 2), 2}, k, 1, 2)",
    )
    .unwrap();
    let elements = |label: &str| -> Vec<crate::expr::Element<'_>> {
        c.elements(c.id(label).unwrap()).unwrap().iter().collect()
    };
    let values = |label: &str| -> Vec<f64> {
        elements(label)
            .into_iter()
            .map(|e| match e {
                crate::expr::Element::Value(_, Value::Number(v)) => v,
                other => panic!("`{label}` element {other:?}"),
            })
            .collect()
    };
    let points = |label: &str| -> Vec<(f64, f64)> {
        elements(label)
            .into_iter()
            .map(|e| match e {
                crate::expr::Element::Value(_, Value::Point { x, y }) => (x, y),
                other => panic!("`{label}` element {other:?}"),
            })
            .collect()
    };
    assert_eq!(values("p"), vec![6.0, 48.0]);
    assert_eq!(values("s"), vec![6.0, 12.0]);
    assert_eq!(values("q"), vec![2.0, 6.0]);
    assert_eq!(points("u"), vec![(2.0, 4.0), (6.0, 8.0)]);
    // a product of points is their inner product
    assert_eq!(values("w"), vec![5.0, 25.0]);
    assert_eq!(values("m"), vec![5.0, 4.0]);
}

#[test]
fn a_function_is_undefined_when_an_input_is() {
    let mut c = load(
        "a = 1\nc = a/a\nd = 1/a\nf(x) = x + c\ng(x) = f(x) + 1\nh(x) = x + d\n\
         k(x) = atan(d) + x\nv = f(2)\n",
    )
    .unwrap();
    let a = c.id("a").unwrap();
    c.set_number(a, 0.0).unwrap();
    for label in ["f", "g", "v"] {
        assert_eq!(c.value(c.id(label).unwrap()), Value::Undefined, "{label}");
    }
    // an infinite number is a defined input
    assert!(sample(&c, "h", 1.0).is_some_and(f64::is_infinite));
    assert_eq!(sample(&c, "k", 0.0), Some(std::f64::consts::FRAC_PI_2));
    c.set_number(a, 1.0).unwrap();
    assert_eq!(sample(&c, "g", 1.0), Some(3.0));
    assert_eq!(num(&c, "v"), 3.0);
}

#[test]
fn a_label_that_names_a_function_stays_and_hides_it() {
    // `Construction.isFreeLabel` allows such a label while a file loads, and
    // `FunctionParser.makeFunctionNode` looks for an object first
    let load_file = |text: &str| {
        let mut c = Construction::new();
        c.set_file_labels(true);
        for line in text.lines() {
            exec(&mut c, line).unwrap();
        }
        c
    };
    for label in ["beta", "psi", "erf", "nroot", "NRoot", "Dirac", "asind"] {
        let c = load_file(&format!(
            "{label} = 2\nb = {label} + 1\nd = {label}(3)\ng(x) = {label} x\ne = g(5)\n"
        ));
        assert_eq!(num(&c, "b"), 3.0, "{label}");
        assert_eq!(num(&c, "d"), 6.0, "{label}");
        assert_eq!(num(&c, "e"), 10.0, "{label}");
        let c = load_file(&format!("{label}(x) = x + 1\nb = {label}(3)\n"));
        assert_eq!(num(&c, "b"), 4.0, "{label}");
    }
    // a typed name is renamed to its next index, except a command name and
    // the constants of `e` and `i` (`golden/ggb/saved/saved-labels-*`)
    for (label, named) in [
        ("sin", "sin_{1}"),
        ("gamma", "gamma_{1}"),
        ("nCr", "nCr_{1}"),
        ("nPr", "nPr_{1}"),
        ("arctan", "arctan_{1}"),
        ("beta", "beta_{1}"),
        ("max", "max"),
        ("Mod", "Mod"),
        ("e", "e"),
        ("i", "i"),
    ] {
        let c = load(&format!("{label} = 2\n")).unwrap();
        assert!(c.id(named).is_some(), "{label} as {named}");
    }
}

#[test]
fn digamma_stops_where_the_reference_runs_out_of_stack() {
    let c = load(
        "a = psi(-5000.5)\nb = polygamma(1, -5000.5)\nd = psi(-20000.5)\n\
         e = polygamma(1, -900000.5)\n",
    )
    .unwrap();
    assert!((num(&c, "a") - 8.5173931703094).abs() < 1e-9);
    assert!((num(&c, "b") - 9.869404441082027).abs() < 1e-9);
    for label in ["d", "e"] {
        let value = c.number(c.id(label).unwrap());
        assert!(value.is_none_or(f64::is_nan), "{label}: {value:?}");
    }
}

#[test]
fn a_user_function_takes_its_first_argument() {
    // `FunctionParser.makeFunctionNode` reads `f(3, 4)` as `f(3)`; the
    // reference records `f(3, 4)` and `f((3, 4))` as 9 for `f(x) = x²`
    let c = load("a = 1\nf(x) = x + a\nb = f(1, 2)\nd = f(2, a, 3)\n").unwrap();
    assert_eq!(num(&c, "b"), 2.0);
    assert_eq!(num(&c, "d"), 3.0);
    let mut c = load("a = 1\nf(x) = x + a\n").unwrap();
    let before = c.len();
    assert!(exec(&mut c, "b = f()").is_err());
    assert_eq!(c.len(), before);
}

#[test]
fn bad_function_lines_are_rejected() {
    let mut c = load("a = 1\nf(x) = x + a\n").unwrap();
    for bad in [
        "b = f()",
        "g(x) = (x, 1)",
        "g(x) = Line(A, B)",
        "1(x) = x",
        "f(x) = f(x)",
        "g(x) = Mod(x, 3)",
        "b = Max(a, f)",
        "b = GCD((1, 2), a)",
    ] {
        let before = c.len();
        assert!(exec(&mut c, bad).is_err(), "{bad}");
        assert_eq!(c.len(), before, "{bad}");
    }
    // each level reads `x` twice: the expansion doubles until it is too large
    exec(&mut c, "q(x) = x + x").unwrap();
    let mut prev = "q".to_string();
    let mut failure = None;
    for level in 0..40 {
        let name = format!("q{level}");
        let before = (c.len(), c.exprs.len());
        match exec(&mut c, &format!("{name}(x) = {prev}({prev}(x))")) {
            Ok(_) => prev = name,
            Err(e) => {
                assert_eq!((c.len(), c.exprs.len()), before);
                failure = Some((level, e));
                break;
            }
        }
    }
    // The cost guard stops it, not the name or the depth: `x` is read
    // 2^(2^(level + 1)) times, past MAX_COST at level 4.
    let (level, e) = failure.expect("the cost guard never fired");
    assert_eq!(
        (level, e.as_str()),
        (4, "the expression is too large to evaluate")
    );
}

#[test]
fn input_bar_spellings_are_accepted() {
    let c = load(
        "a = 2\n\
         b = 2**3 \u{22c5} a \u{f7} a \u{2212} 1\n\
         c = 7 % 3\n\
         d = 2\u{207b}\u{b9}\u{b2}\n\
         f(x) = sin^2 x\n\
         g(x) = sin\u{b2}(x)\n\
         h = sin^-1(0.5)\n\
         k = floor(h)\n\
         m = cot^-1(1)\n\
         n = a(3)/a\n\
         p = 1E3 + .5 + 5.\n\
         q = x + a\n",
    )
    .unwrap();
    assert_eq!(num(&c, "b"), 7.0);
    assert!((num(&c, "c") - 0.21).abs() < 1e-15);
    assert_eq!(num(&c, "d"), 2f64.powi(-12));
    assert_eq!(sample(&c, "f", 1.0), sample(&c, "g", 1.0));
    // `sin^-1` is an angle: `floor` works in whole degrees
    assert!((num(&c, "k") - 30f64.to_radians()).abs() < 1e-12);
    assert!((num(&c, "m") - std::f64::consts::FRAC_PI_4).abs() < 1e-15);
    assert_eq!(num(&c, "n"), 3.0);
    assert_eq!(num(&c, "p"), 1005.5);
    // `x` outside `f(x) = ...` makes a function
    assert_eq!(c.kind(c.id("q").unwrap()), Kind::Function);
    assert_eq!(sample(&c, "q", 1.0), Some(3.0));
}

#[test]
fn a_logarithm_without_brackets_takes_powers_and_divisors() {
    let c = load("b = 3\nn = log_{2} 2b^2\nm = log_{2} b^2/9\nk = log_{2}(b)^2").unwrap();
    assert!((num(&c, "n") - 9.0).abs() < 1e-12);
    assert!(num(&c, "m").abs() < 1e-12);
    assert!((num(&c, "k") - 3f64.log2().powi(2)).abs() < 1e-12);
}

#[test]
fn literals_names_and_commands_follow_the_input_bar() {
    let mut c = load("a = 1\n").unwrap();
    // `1e3` is `1·e·3` (`spreadsheet-splitnames`); `1.2.3` is no number
    exec(&mut c, "b = 1e3").unwrap();
    assert_eq!(num(&c, "b"), 3.0 * std::f64::consts::E);
    for bad in ["b = 1.2.3", "b = 1..", "x = 5", "y = a", "pi = 3"] {
        assert!(exec(&mut c, bad).is_err(), "{bad}");
    }
    assert!(exec(&mut c, "sin(x) = x").is_err());
    // `Construction.isFreeLabel`: a function name is renamed outside file
    // loading, and a command name stays a label.
    for (line, label, value) in [("sin = 3", "sin_{1}", 3.0), ("beta = 2", "beta_{1}", 2.0)] {
        exec(&mut c, line).unwrap();
        assert_eq!(num(&c, label), value, "{line}");
    }
    exec(&mut c, "max = 4").unwrap();
    assert_eq!(num(&c, "max"), 4.0);
    exec(&mut c, "r_{range} = 1..2").unwrap();
    assert_eq!(c.value(c.id("r_{range}").unwrap()), Value::List { len: 2 });
    // the old forms keep working, and `+5` and `inf` go through expressions
    for (line, label, def) in [
        ("r = 3", "r", Some(Def::Number(3.0))),
        ("s = -2.5", "s", Some(Def::Number(-2.5))),
        ("t = +5", "t", Some(Def::Number(5.0))),
        ("u = inf", "u", None),
    ] {
        exec(&mut c, line).unwrap();
        if let Some(def) = def {
            assert_eq!(c.def(c.id(label).unwrap()), def, "{line}");
        }
    }
    assert_eq!(c.value(c.id("u").unwrap()), Value::Number(f64::INFINITY));
    // `e` and `Mod` are labels; `e` then wins over Euler's number
    exec(&mut c, "e = 5").unwrap();
    exec(&mut c, "b = 2e").unwrap();
    assert_eq!(num(&c, "b"), 10.0);
    // a command makes a constant expression dependent: it cannot be set
    exec(&mut c, "m = Mod(7, 3)").unwrap();
    exec(&mut c, "n = 2 + 3").unwrap();
    assert!(c.set_number(c.id("m").unwrap(), 2.0).is_err());
    assert!(c.set_number(c.id("n").unwrap(), 2.0).is_ok());
    // digits that evaluate to `NaN` round to an integer, unless an object
    exec(&mut c, "o = 0").unwrap();
    exec(&mut c, "g = round(2.567, o/o)").unwrap();
    exec(&mut c, "h = round(2.567, ∞)").unwrap();
    assert_eq!(num(&c, "g"), 3.0);
    assert_eq!(c.value(c.id("h").unwrap()), Value::Undefined);
}

#[test]
fn lines_the_input_bar_rejects_are_rejected() {
    // GeoGebra's parser gives "Please check your input" for each of these
    // (checked with the harness).
    for line in ["c = a % b", "c = a%", "c = |a| |b|", "c = 2|a|", "c = a|b|"] {
        let mut c = load("a = 3\nb = 2").unwrap();
        assert!(exec(&mut c, line).is_err(), "`{line}` was accepted");
        assert_eq!(c.len(), 2, "`{line}` left an object behind");
    }
}

#[test]
fn an_expression_is_rebuilt_from_its_tree_and_never_from_its_handle() {
    let src = "a = 2\nA = (1, 2)\nB = (4, 6)\nc = a + Distance(A, B) / 2\n\
               f(x) = x^2 + c\nv = f(a)\nM = (A + B) / 2\nu = (a; 30\u{b0})\nh = Mod(7, 3)";
    let orig = load(src).unwrap();
    let mut fresh = Construction::new();
    for i in 0..orig.len() {
        let id = crate::kernel::Id(i);
        let added = match orig.expression(id) {
            Some(e) => {
                assert_eq!(e.kind(), orig.kind(id));
                fresh.add_expression(orig.label(id), &e)
            }
            None => fresh.add(orig.label(id), orig.def(id)),
        };
        assert_eq!(added, Ok(id));
        assert_eq!(fresh.value(id), orig.value(id), "`{}`", orig.label(id));
    }
    assert_eq!(fresh.set_number(fresh.id("a").unwrap(), 3.0), Ok(4));
    assert!((num(&fresh, "v") - 14.5).abs() < 1e-12);

    // the handle itself names a tree of `orig`: in another construction, and
    // a second time in its own, it is an error and changes nothing
    let c = orig.id("c").unwrap();
    let mut other = load("a = 2\nb = 5").unwrap();
    assert_eq!(
        other.add("w", orig.def(c)),
        Err(crate::Error::UnknownObject)
    );
    assert_eq!(other.len(), 2);
    let mut same = load(src).unwrap();
    let n = same.len();
    let handle = same.def(same.id("c").unwrap());
    assert_eq!(same.add("w", handle), Err(crate::Error::UnknownObject));
    assert_eq!(same.len(), n);

    // a tree is checked against the construction it is added to
    let e = orig.expression(c).unwrap();
    assert_eq!(
        other.add_expression("w", &e),
        Err(crate::Error::UnknownObject)
    );
    let f = orig.expression(orig.id("f").unwrap()).unwrap();
    let mut numbers = load("a = 2\nb = 3\nC = (1, 1)\nD = (2, 2)\nk = 1").unwrap();
    // `c` (id 3) is a point there, and object 4 is not a function
    assert_eq!(
        numbers.add_expression("w", &f),
        Err(crate::Error::UnknownObject)
    );
    assert_eq!(numbers.len(), 5);
    // a free number keeps the decimal of its literal until it is changed
    let a = orig.id("a").unwrap();
    assert_eq!(orig.expression(a).map(|e| e.kind()), Some(Kind::Number));
    assert_eq!(
        fresh.expression(fresh.id("a").unwrap()).map(|e| e.kind()),
        None
    );
    let added = Construction::new().add_expression("q", &orig.expression(a).unwrap());
    assert_eq!(added, Ok(crate::kernel::Id(0)));
    assert_eq!(
        orig.expression(orig.id("A").unwrap()).map(|e| e.kind()),
        None
    );
}

#[test]
fn decimal_literals_are_exact_until_changed() {
    let mut c = load(
        "a = 0.1
b = a + 0.2 - 0.3
d = 0.1 + 0.2 - 0.3
r = (0.1 + 0.2) 1E20",
    )
    .unwrap();
    assert_eq!(num(&c, "b"), 0.0);
    assert_eq!(num(&c, "d"), 0.0);
    assert_eq!(num(&c, "r"), 3e19);
    // `setValue` drops the decimal even when the value stays: `b` changes
    let a = c.id("a").unwrap();
    assert_eq!(c.set_number(a, 0.1), Ok(1));
    assert_eq!(num(&c, "b"), 0.1 + 0.2 - 0.3);
    assert_eq!(c.set_number(a, 0.1), Ok(0));
    // a literal made through the API has no decimal
    let mut api = Construction::new();
    let x = api.add("a", Def::Number(0.1)).unwrap();
    assert!(api.expression(x).is_none());
    // a hostile exponent falls back to doubles instead of growing
    let h = load(
        "t = 1E-999999999 + 1\nu = 0.999^999999 + 0.5\np = (1E-999999999)^3 + 1\n\
         q = 1E-3000000000 + 1\nr = 1E-999999999 1E-999999999 + 1",
    )
    .unwrap();
    assert_eq!(num(&h, "t"), 1.0);
    // GeoGebra rejects these three lines (exponent outside its `int` scale,
    // out of memory); the kernel computes them with doubles
    for name in ["p", "q", "r"] {
        assert_eq!(num(&h, name), 1.0, "`{name}`");
    }
    assert_eq!(num(&h, "u"), 0.5);
}

#[test]
fn unsupported_syntax_is_an_error_and_leaves_nothing_behind() {
    let base = "a = 2\nA = (1, 2)";
    for line in [
        "b = 30°′",
        "b = xcoord(A, 3)",
        "B = (1 | 2 | 3)",
        "b = A < 3",
        "b = \u{ac}a",
        "b = a && true",
        "b = 2 ** ..",
        "b = \u{663}",
        "b = 2\u{966}",
    ] {
        let mut c = load(base).unwrap();
        assert!(exec(&mut c, line).is_err(), "`{line}` was accepted");
        assert_eq!(c.len(), 2, "`{line}` left an object behind");
    }
    // the constants' names are no labels: `Parser.jj` reads such a line as
    // an equation without variables, an undefined line `eq1`
    let mut c = load("a = 2").unwrap();
    for (line, label) in [
        ("inf = 3", "eq1"),
        ("NaN = 4", "eq2"),
        ("Undefined = 1", "eq3"),
    ] {
        exec(&mut c, line).unwrap();
        let id = c.id(label).unwrap();
        assert_eq!(c.kind(id), Kind::Line, "{line}");
        assert!(!c.value(id).is_defined(), "{line}");
    }
    assert!(c.id("inf").is_none() && c.id("NaN").is_none());
    exec(&mut c, "b = inf + 1").unwrap();
    assert_eq!(num(&c, "b"), f64::INFINITY);
}

#[test]
fn two_lists_make_the_cross_product_of_their_triples() {
    // `MyList.vectorProduct`
    let c = load(
        "a = {1, 2, 3} ⊗ {4, 5, 6}\nb = {1, 2} ⊗ {3, 4}\nd = {(1, 2), (3, 4)} ⊗ {(5, 6)}\n\
         c = {(1, 2), (3, 4)} ⊗ {(5, 6), (7, 8)}\ne = {1, 2, 3, 4} ⊗ {1, 2, 3, 4}",
    )
    .unwrap();
    assert_eq!(elems(&c, "a"), "{-3, 6, -3}");
    assert_eq!(elems(&c, "b"), "{0, 0, -2}");
    assert_eq!(elems(&c, "c"), "{0, 0, -16}");
    assert_eq!(elems(&c, "d"), "{}");
    assert!(!c.value(c.id("e").unwrap()).is_defined());
}

#[test]
fn inverse_or_power_follows_the_brackets_and_constant_exponents() {
    // values from GeoGebra: `(sin²(a))³` and `sin⁻¹(a)` in both cases
    let c = load("a = 0.5\nb = sin^2(a)^3\nd = sin^(1-2)(a)\nk = sin^2((a)^3)").unwrap();
    assert!((num(&c, "b") - 0.01214302779048423).abs() < 1e-15);
    assert!((num(&c, "d") - std::f64::consts::FRAC_PI_6).abs() < 1e-15);
    assert!((num(&c, "k") - 0.125f64.sin().powi(2)).abs() < 1e-15);
}

#[test]
fn an_intersection_hint_is_decided_again_where_the_tree_is_added() {
    // GeoGebra accepts `Intersect(k, k, 1)` inside an expression; it is the
    // point on `k` by construction, here `S`
    let src = "O = (0, 0)\nr = 1\nk = Circle(O, r)\nQ = (1, 1)\nl = Line(O, Q)\n\
               S = Intersect(l, k, 1)\nM = Intersect(k, k, 1) * 1\nm = x(Intersect(k, k, 1))";
    let orig = load(src).unwrap();
    let s = orig.value(orig.id("S").unwrap());
    assert_eq!(orig.value(orig.id("M").unwrap()), s);
    let e = orig.expression(orig.id("M").unwrap()).unwrap();
    // only `O, r, k`: the hint names `S`, which is not there
    let mut small = load("O = (0, 0)\nr = 1\nk = Circle(O, r)").unwrap();
    let m = small.add_expression("M", &e).unwrap();
    exec(&mut small, "N = Intersect(k, k, 1)").unwrap();
    assert_eq!(small.value(m), small.value(small.id("N").unwrap()));
}

#[test]
fn an_applied_function_keeps_the_decimals_of_its_argument() {
    // values from GeoGebra: inside a function `f(1.005)` is `round(1.005 * 100)`
    // on the decimal, elsewhere `f` is sampled at the double 1.005
    let c = load(
        "f(x) = round(x 100)\ng(x) = f(1.005) + x\nv = f(1.005)\nb = 1.005\n\
         k(x) = f(b) + x\nw = f(b)\nq(x) = f(1.005 + 0) + x\nm(x) = x + f(1.005)",
    )
    .unwrap();
    for (name, at0) in [("g", 101.0), ("k", 101.0), ("q", 101.0), ("m", 101.0)] {
        let id = c.id(name).unwrap();
        assert_eq!(c.function_value(id, 0.0), Some(at0), "`{name}`");
        assert_eq!(c.function_value(id, 2.0), Some(at0 + 2.0), "`{name}`");
    }
    assert_eq!(num(&c, "v"), 100.0);
    assert_eq!(num(&c, "w"), 100.0);
}

/// Decimal operations done on this thread while `f` runs.
pub(super) fn decimal_ops(f: impl FnOnce()) -> u64 {
    let before = super::decimal::OPS.with(std::cell::Cell::get);
    f();
    super::decimal::OPS.with(std::cell::Cell::get) - before
}

#[test]
fn inputs_without_decimals_cost_no_decimal_arithmetic() {
    let mut c = load(
        "A = (1, 2)\nB = (3, 4)\nM = (A + B) / 2\na = 0.3\nc = 0.5 a + x(A)\n\
         f(x) = x^2 + a\nv = f(x(A))\nd = round(x(A) 0.1, 2) + floor(y(A))",
    )
    .unwrap();
    let (a, p) = (c.id("a").unwrap(), c.id("A").unwrap());
    // setting `a` drops its decimal
    c.set_number(a, 0.7).unwrap();
    let f = c.id("f").unwrap();
    let ops = decimal_ops(|| {
        for i in 1..=100 {
            let x = f64::from(i) * 0.01;
            assert!(c.move_point(p, 1.0 + x, 2.0 - x).unwrap() > 0);
            assert!(c.function_value(f, x).is_some());
        }
    });
    assert_eq!(ops, 0);
    // the counter is live: a literal times a literal number is exact
    let mut exact = load("a = 0.1\nA = (1, 2)\nc = 0.5 a + x(A)").unwrap();
    let p = exact.id("A").unwrap();
    assert!(decimal_ops(|| assert!(exact.move_point(p, 3.0, 4.0).unwrap() > 0)) > 0);
}

#[test]
fn an_exponent_with_a_unicode_minus_is_an_error_in_every_line() {
    // GeoGebra's `StringUtil.parseDouble` stops at the dash: "Not a digit"
    let mut c = load("a = 1").unwrap();
    for line in [
        "b = 1.5E\u{2212}3",
        "b = 1E\u{2013}3",
        "P = (1E\u{2212}3, 1)",
        "c = 1.5E\u{2212}3 + 0",
    ] {
        assert!(exec(&mut c, line).is_err(), "`{line}`");
    }
    assert_eq!(c.len(), 1);
}

#[test]
fn setting_a_decimal_number_without_dependents_recomputes_nothing() {
    // The count alone cannot tell that the decimal was dropped: an app that
    // logs sets must also log a set of a number that still had a decimal.
    let mut c = load("a = 0.1").unwrap();
    let a = c.id("a").unwrap();
    assert!(c.expression(a).is_some());
    assert_eq!(c.set_number(a, 0.1), Ok(0));
    assert!(c.expression(a).is_none());
}

pub(super) fn truth(c: &Construction, label: &str) -> bool {
    match c.value(c.id(label).unwrap()) {
        Value::Bool(b) => b,
        other => panic!("`{label}` is {other:?}"),
    }
}

/// Rebuilds every object of `orig` from its tree or definition and checks
/// that the values agree.
pub(super) fn rebuilt(orig: &Construction) -> Construction {
    let mut fresh = Construction::new();
    for i in 0..orig.len() {
        let id = crate::kernel::Id(i);
        let added = match orig.expression(id) {
            Some(e) => fresh.add_expression(orig.label(id), &e),
            None => fresh.add(orig.label(id), orig.def(id)),
        };
        assert_eq!(added, Ok(id), "`{}`", orig.label(id));
        assert_eq!(fresh.value(id), orig.value(id), "`{}`", orig.label(id));
        assert_eq!(flat(&fresh, id), flat(orig, id), "`{}`", orig.label(id));
    }
    fresh
}

/// The elements of list `id` written out, nested lists in braces; `None`
/// when `id` is not a defined list.
pub(super) fn flat(c: &Construction, id: crate::kernel::Id) -> Option<String> {
    fn write(list: super::List<'_>, out: &mut String) {
        out.push('{');
        for (k, e) in list.iter().enumerate() {
            if k > 0 {
                out.push_str(", ");
            }
            match e {
                super::Element::List(inner) => write(inner, out),
                super::Element::Value(_, Value::Number(v)) => out.push_str(&format!("{v}")),
                super::Element::Value(_, Value::Point { x, y }) => {
                    out.push_str(&format!("({x}, {y})"));
                }
                super::Element::Value(_, Value::Vector { x, y }) => {
                    out.push_str(&format!("v({x}, {y})"));
                }
                super::Element::Value(_, Value::Bool(b)) => out.push_str(&format!("{b}")),
                super::Element::Text(s) => out.push_str(s),
                super::Element::Value(kind, _) => out.push_str(&format!("?{kind}")),
            }
        }
        out.push('}');
    }
    let list = c.elements(id)?;
    let mut out = String::new();
    write(list, &mut out);
    Some(out)
}

pub(super) fn elems(c: &Construction, label: &str) -> String {
    flat(c, c.id(label).unwrap()).unwrap_or_else(|| "undefined".into())
}

#[test]
fn histogram_respects_the_work_allowance_for_named_lists() {
    let mut c =
        crate::script::load("borders = Sequence(0, 100)\ndata = Sequence(1, 100)\ndensity = true")
            .unwrap();
    let before = super::work_done();
    let id = super::eval::with_work_limit(600, || {
        crate::script::exec(&mut c, "h = Histogram(borders, data, density)")
            .unwrap()
            .unwrap()
    });
    assert_eq!(c.value(id), crate::Value::Undefined);
    assert!(super::work_done() - before <= 600);
}

#[test]
fn dilate_bounds_the_search_for_the_first_leaf() {
    let mut c = load("A = (1, 2)\nl = {Sequence({}, i, 1, 200), {1, A}}").unwrap();
    let before = super::work_done();
    let id = super::eval::with_work_limit(20, || {
        crate::script::exec(&mut c, "p = Dilate(l, 2)")
            .unwrap()
            .unwrap()
    });
    assert_eq!(c.value(id), Value::Undefined);
    assert!(super::work_done() - before <= 40);
    assert!(crate::script::exec(&mut c, "q = Dilate(l, 2)").is_err());
    assert!(c.id("q").is_none());
}

#[test]
fn the_undefined_constant_alone_is_an_undefined_function() {
    // golden topic `tpairfixes-fnundef`
    let c = load(
        "f(x) = ?\ng(x) = f(x) + 1\nh(x) = 0 / 0\nk(x) = ? + x\nm(x) = (?)\nr = f(1)\n\
         b = IsDefined(f)\nd = IsDefined(h)\n",
    )
    .unwrap();
    let value = |label: &str| c.value(c.id(label).unwrap());
    assert_eq!(value("f"), Value::Undefined);
    assert_eq!(value("g"), Value::Undefined);
    assert_eq!(value("m"), Value::Undefined);
    // every other function without a value is defined
    assert_eq!(value("h"), Value::Function);
    assert_eq!(value("k"), Value::Function);
    assert_eq!(value("r"), Value::Undefined);
    assert_eq!(value("b"), Value::Bool(false));
    assert_eq!(value("d"), Value::Bool(true));
}

#[test]
fn arithmetic_is_told_from_trees_the_evaluation_does_not_run() {
    let c = load("a = -1\nA = (2, 3)\nQ = (sqrt(a), 0)\nl = {1, 2}").unwrap();
    // Arithmetic over the construction, with or without a value right now.
    assert_eq!(c.arithmetic_value("x(A) / 2 + 1"), Some(2.0));
    assert!(c.arithmetic_value("sqrt(a)").unwrap().is_nan());
    assert!(c.arithmetic_value("x(Q) / 10").unwrap().is_nan());
    assert!(c.arithmetic_value("If(a > 0, 1, ?)").unwrap().is_nan());
    // Trees the evaluation of a single number leaves undefined whatever the
    // inputs, and what does not parse as a number at all.
    for source in [
        "Sum(Sequence(k, k, 1, 10))",
        "Length(l)",
        "Sum(l)",
        "x",
        "A",
        "SetValue(a, 3)",
        "a := 3",
        "missing + 1",
    ] {
        assert_eq!(c.arithmetic_value(source), None, "{source}");
    }
    // The value is the one `numeric_value` gives.
    assert_eq!(c.numeric_value("x(A) / 2 + 1"), Some(2.0));
}

#[test]
fn shared_deadline_counts_plain_scalar_expression_visits() {
    let c = crate::script::load("a = 2").unwrap();
    let before = super::work_done();
    super::with_work_deadline(before, || {
        assert!(c.arithmetic_value("sqrt(a) + sqrt(a)").unwrap().is_nan());
    });
    assert!(super::work_done() > before);
    assert_eq!(
        c.arithmetic_value("sqrt(a) + sqrt(a)"),
        Some(2.0_f64.sqrt() * 2.0)
    );
}

#[test]
fn defined_function_with_small_work_limit() {
    let mut c = crate::script::load("f(x) = x + x").unwrap();
    let result = super::eval::with_work_limit(1, || crate::script::exec(&mut c, "b = Defined(f)"))
        .unwrap()
        .unwrap();
    assert_eq!(c.value(result), crate::Value::Bool(true));
}

#[test]
fn a_zero_degree_term_keeps_a_function_defined() {
    // GeoGebra prints `? + 0°` for this function, which is not `?`.
    let mut c = crate::script::load("f(x) = ? + 0° + 0x").unwrap();
    let result = crate::script::exec(&mut c, "b = Defined(f)")
        .unwrap()
        .unwrap();
    assert_eq!(c.value(result), crate::Value::Bool(true));
}

#[test]
fn conditional_arc_carrier_respects_the_work_limit() {
    let mut c =
        crate::script::load("O = (1, 2)\nA = (2, 2)\nB = (1, 3)\nr0 = CircleArc(O, A, B)").unwrap();
    for i in 1..=64 {
        let previous = i - 1;
        crate::script::exec(
            &mut c,
            &format!("r{i} = If(true, r{previous}, r{previous})"),
        )
        .unwrap();
    }
    let before = super::work_done();
    let r = c.id("r64").unwrap();
    assert!(super::eval::with_work_limit(4, || c.arc(r)).is_none());
    assert!(super::work_done() - before <= 4);
    assert!(c.arc(r).is_some());
}

#[test]
fn defined_function_reuses_the_callers_work_budget() {
    let source = format!("f(x) = x{}", " + x".repeat(24));
    let c = crate::script::load(&source).unwrap();
    let id = c.id("f").unwrap();
    let crate::Def::Expr(def) = c.def(id) else {
        panic!("expected a function expression");
    };
    let entry = super::entry(&c, def);
    super::eval::with_work_limit(16, || {
        let meter = super::eval::Lists::new(Vec::new());
        assert!(meter.charge(14));
        let ctx = super::eval::Ctx::<true> {
            meter: Some(&meter),
            ..super::eval::Ctx::new(&c, entry, &super::eval::Env::None)
        };
        let before = super::work_done();
        assert_eq!(super::commands::defined_object(&ctx, id), None);
        assert!(super::work_done() - before <= 3);
    });
}

#[test]
fn exhausted_dilation_validation_refuses_the_command() {
    let mut c = load("A = (1, 1)").unwrap();
    let zeros = vec!["0"; 64].join(", ");
    let source = format!("q = If(false, Length({{{zeros}}}) + Length(Dilate({{1, A}}, 2)), 7)");
    let before = super::work_done();
    let result = super::eval::with_work_limit(32, || crate::script::exec(&mut c, &source));
    assert!(result.is_err());
    assert!(c.id("q").is_none());
    assert!(super::work_done() - before <= 32);
}

#[test]
fn list_dilation_respects_the_remaining_carrier_budget() {
    let mut c = load("r0 = Circle((1, 2), 2)").unwrap();
    for i in 1..=64 {
        let previous = i - 1;
        crate::script::exec(
            &mut c,
            &format!("r{i} = If(true, r{previous}, r{previous})"),
        )
        .unwrap();
    }
    let source = "n = Length(Dilate({r64}, 2))";
    let before = super::work_done();
    let n = super::eval::with_work_limit(32, || crate::script::exec(&mut c, source))
        .unwrap()
        .unwrap();
    assert_eq!(c.value(n), Value::Undefined);
    assert!(super::work_done() - before <= 33);
}

#[test]
fn a_scalar_replacing_a_nested_list_leaves_its_points_at_the_previous_scale() {
    use super::Element;

    for command in ["Dilate(L, 2)", "ApplyMatrix({{2, 0}, {0, 2}}, L)"] {
        let mut c = crate::script::load(&format!(
            "t = 1\nA = (1, 2)\nB = (3, 5)\nL = If(t > 0, {{{{A}}, B}}, {{3, B}})\nM = {command}"
        ))
        .unwrap();
        c.set_number(c.id("t").unwrap(), 0.0).unwrap();
        let result = c.elements(c.id("M").unwrap()).unwrap();
        let Some(Element::List(nested)) = result.get(0) else {
            panic!("expected a retained nested list");
        };
        assert!(matches!(
            nested.get(0),
            Some(Element::Value(Kind::Point, Value::Point { x: 2.0, y: 4.0 }))
        ));
        assert!(matches!(
            result.get(1),
            Some(Element::Value(
                Kind::Point,
                Value::Point { x: 6.0, y: 10.0 }
            ))
        ));
    }
}

#[test]
fn followup_nested_transform_keeps_the_active_point_across_two_scalar_replacements() {
    use super::Element;

    for command in ["Dilate(L, 2)", "ApplyMatrix({{2, 0}, {0, 2}}, L)"] {
        let mut c = load(&format!(
            "t = 2\nA = (1, 2)\nB = (3, 5)\n\
             L = If(t > 1, {{{{A}}, {{B}}}}, If(t > 0, {{{{A}}, 4}}, {{3, 4}}))\nM = {command}"
        ))
        .unwrap();
        let t = c.id("t").unwrap();
        c.set_number(t, 1.0).unwrap();
        c.set_number(t, 0.0).unwrap();
        let result = c.elements(c.id("M").unwrap()).unwrap();
        for (index, expected) in [
            (0, Value::Point { x: 16.0, y: 32.0 }),
            (1, Value::Point { x: 6.0, y: 10.0 }),
        ] {
            let Some(Element::List(nested)) = result.get(index) else {
                panic!("expected a retained nested list at {index}");
            };
            assert!(
                matches!(
                    nested.get(0),
                    Some(Element::Value(Kind::Point, point)) if point == expected
                ),
                "{command}, output {index}: {:?}",
                nested.get(0)
            );
        }
    }
}

#[test]
fn followup_a_redefined_direct_endpoint_notifies_before_the_other_bound_updates() {
    let mut c = load("u = -4\nhi = u + 3\na = Slider(u, hi)").unwrap();
    crate::script::exec(&mut c, "u = -0.5").unwrap();
    assert_eq!(c.value(c.id("a").unwrap()), Value::Number(1.0));
}

#[test]
fn followup_an_omitted_infinite_step_stays_frozen_after_widening() {
    let mut c = load("h = 0.2\na = Slider(0, 6, h, 2)").unwrap();
    let a = c.id("a").unwrap();
    c.set_number(a, 5.0).unwrap();
    crate::script::exec(&mut c, "h = 1/(a - 2)").unwrap();
    crate::script::exec(&mut c, "a = Slider(0, 2)").unwrap();
    crate::script::exec(&mut c, "a = Slider(0, 6)").unwrap();
    c.set_number(a, 5.0).unwrap();
    let step = c.slider_animation_options(a)[0].unwrap();
    assert_eq!(c.numeric_value(step), Some(f64::INFINITY));
}

const ROUND2_TRANSFORMS: [&str; 2] = ["Dilate(L, 2)", "ApplyMatrix({{2, 0}, {0, 2}}, L)"];
const ROUND2_NESTED: &str =
    "t = 2\nA = (1, 2)\nB = (3, 5)\nL = If(t > 1, {{A}, {B}}, If(t > 0, {{A}, 4}, {3, 4}))";

fn first_nested_x(c: &Construction) -> f64 {
    let result = c.elements(c.id("M").unwrap()).unwrap();
    let Some(super::Element::List(nested)) = result.get(0) else {
        panic!("expected nested list");
    };
    let Some(super::Element::Value(Kind::Point, Value::Point { x, .. })) = nested.get(0) else {
        panic!("expected point");
    };
    x
}

#[test]
fn round2_value_stable_selector_updates_the_active_transform() {
    for command in ROUND2_TRANSFORMS {
        for source in [
            ROUND2_NESTED.to_owned(),
            ROUND2_NESTED.replace("{3, 4}))", "If(t == 0, {3, 4}, {5, 6})))"),
        ] {
            let mut c = load(&format!("{source}\nM = {command}")).unwrap();
            let t = c.id("t").unwrap();
            c.set_number(t, 1.0).unwrap();
            assert_eq!(first_nested_x(&c), 4.0);
            c.set_number(t, 0.0).unwrap();
            assert_eq!(first_nested_x(&c), 16.0);
            c.set_number(t, -1.0).unwrap();
            assert_eq!(first_nested_x(&c), 64.0);
        }
    }
}

#[test]
fn round2_structural_rebuild_restarts_nested_transform_slots() {
    for command in ROUND2_TRANSFORMS {
        let mut c = load(&format!(
            "{ROUND2_NESTED}\nM = {command}\nq = 10\nw = q + 1"
        ))
        .unwrap();
        c.set_number(c.id("t").unwrap(), 1.0).unwrap();
        crate::script::exec(&mut c, "q = x(A)").unwrap();
        assert_eq!(first_nested_x(&c), 4.0);
        assert!(matches!(
            c.elements(c.id("M").unwrap()).unwrap().get(1),
            Some(super::Element::Value(Kind::Number, Value::Number(4.0)))
        ));
    }
}

#[test]
fn round2_empty_list_keeps_the_active_transform() {
    for command in ROUND2_TRANSFORMS {
        let mut c = load(&format!(
            "t = 2\nA = (1, 2)\nL = If(t > 1, {{{{A}}}}, If(t > 0, {{}}, {{3}}))\nM = {command}"
        ))
        .unwrap();
        let (t, m) = (c.id("t").unwrap(), c.id("M").unwrap());
        c.set_number(t, 1.0).unwrap();
        assert_eq!(c.elements(m).unwrap().len(), 0);
        c.set_number(t, 0.0).unwrap();
        let list = c.elements(m).unwrap();
        assert_eq!(list.len(), 1);
        assert!(matches!(
            list.get(0),
            Some(super::Element::Value(Kind::Number, Value::Number(3.0)))
        ));
    }
}

#[test]
fn round2_slider_dependents_observe_transient_undefined() {
    let mut c = load(
        "u = -4\nhi = u + 3\na = Slider(u, hi)\nb = IsDefined(a)\nP = (1, 2)\nQ = (3, 5)\n\
         L = If(b, If(a < 0, {{P}, {Q}}, {3, 4}), {{P}, 4})\nM = Dilate(L, 2)",
    )
    .unwrap();
    crate::script::exec(&mut c, "u = -0.5").unwrap();
    assert_eq!(first_nested_x(&c), 16.0);
}

#[test]
fn round2_omitted_nan_step_stays_frozen() {
    let mut c = load("h = 0.2\na = Slider(0, 6, h, 2)").unwrap();
    let a = c.id("a").unwrap();
    c.set_number(a, 5.0).unwrap();
    crate::script::exec(&mut c, "h = sqrt(a - 3)").unwrap();
    crate::script::exec(&mut c, "a = Slider(0, 2)").unwrap();
    crate::script::exec(&mut c, "a = Slider(0, 6)").unwrap();
    c.set_number(a, 5.0).unwrap();
    assert_eq!(c.slider_animation_options(a)[0], Some("NaN"));
}

#[test]
fn list_alias_forwards_a_value_stable_selector_update() {
    let mut c = load(&format!("{ROUND2_NESTED}\nJ = L\nM = Dilate(J, 2)")).unwrap();
    let t = c.id("t").unwrap();
    for (value, x) in [(1.0, 4.0), (0.0, 16.0), (-1.0, 64.0)] {
        c.set_number(t, value).unwrap();
        assert_eq!(first_nested_x(&c), x);
    }
}

#[test]
fn regrown_number_slot_stays_numeric_when_replaced_by_a_point() {
    for command in ROUND2_TRANSFORMS {
        let mut c = load(&format!(
            "t = 2\nA = (1, 2)\nC = (7, 11)\n\
             L = If(t > 1, {{A}}, If(t > 0, {{}}, If(t == 0, {{3}}, {{C}})))\nM = {command}"
        ))
        .unwrap();
        let (t, m) = (c.id("t").unwrap(), c.id("M").unwrap());
        c.set_number(t, 1.0).unwrap();
        assert_eq!(c.elements(m).unwrap().len(), 0);
        c.set_number(t, 0.0).unwrap();
        assert!(matches!(
            c.elements(m).unwrap().get(0),
            Some(super::Element::Value(Kind::Number, Value::Number(3.0)))
        ));
        c.set_number(t, -1.0).unwrap();
        let list = c.elements(m).unwrap();
        assert_eq!(list.len(), 1);
        assert!(matches!(
            list.get(0),
            Some(super::Element::Value(Kind::Number, Value::Undefined))
        ));
    }
}

#[test]
fn retyping_a_list_transform_reuses_its_output_slots() {
    let mut c = load(&format!("{ROUND2_NESTED}\nM = Dilate(L, 2)")).unwrap();
    c.set_number(c.id("t").unwrap(), 1.0).unwrap();
    let m = c.id("M").unwrap();
    assert_eq!(
        crate::script::exec(&mut c, "M = Dilate(L, 2)").unwrap(),
        Some(m)
    );
    assert_eq!(first_nested_x(&c), 4.0);
    let Some(super::Element::List(second)) = c.elements(m).unwrap().get(1) else {
        panic!("expected a retained nested list");
    };
    assert!(matches!(
        second.get(0),
        Some(super::Element::Value(
            Kind::Point,
            Value::Point { x: 6.0, y: 10.0 }
        ))
    ));
}

#[test]
fn changing_a_bound_value_notifies_readers_before_the_other_bound_updates() {
    let mut c = load(
        "u = -4\nhi = u + 3\na = Slider(u, hi)\nb = IsDefined(a)\nP = (1, 2)\nQ = (3, 5)\n\
         L = If(b, If(a < 0, {{P}, {Q}}, {3, 4}), {{P}, 4})\nM = Dilate(L, 2)",
    )
    .unwrap();
    c.set_number(c.id("u").unwrap(), -0.5).unwrap();
    assert_eq!(first_nested_x(&c), 16.0);
}

#[test]
fn redefining_a_source_of_two_bounds_notifies_readers_between_bound_updates() {
    let mut c = load(
        "u = -4\nlo = u + 0\nhi = u + 3\na = Slider(lo, hi)\nb = IsDefined(a)\nP = (1, 2)\nQ = (3, 5)\n\
         L = If(b, If(a < 0, {{P}, {Q}}, {3, 4}), {{P}, 4})\nM = Dilate(L, 2)",
    )
    .unwrap();
    crate::script::exec(&mut c, "u = -0.5").unwrap();
    assert_eq!(first_nested_x(&c), 16.0);
}

fn homogeneous_case_value(c: &Construction, label: &str) -> Value {
    c.value(c.id(label).unwrap())
}

fn assert_homogeneous_pair(actual: Value, expected: (f64, f64)) {
    let (x, y) = match actual {
        Value::Point { x, y } | Value::Vector { x, y } => (x, y),
        other => panic!("expected a point or vector, got {other:?}"),
    };
    assert!(
        (x - expected.0).abs() < 1e-9 && (y - expected.1).abs() < 1e-9,
        "expected {expected:?}, got ({x}, {y})"
    );
}

#[test]
fn homogeneous_vector_ray_008() {
    let mut c = load(
        r#"A = (0, 0)
B = (4, 1)
C = (1, 3)
D = (2, -2)
l = Line(A, B)
m = Line(C, D)
S = Intersect(l, m)
g = Ray(S, C)
h = Ray(C, S)
"#,
    )
    .unwrap();
    c.move_point(c.id("D").unwrap(), 5.0, 4.0).unwrap();
    assert_eq!(homogeneous_case_value(&c, "g"), Value::Undefined);
    assert_eq!(
        homogeneous_case_value(&c, "h"),
        Value::Ray {
            x: 1.0,
            y: 3.0,
            a: 11.0,
            b: -44.0,
            c: 121.0
        }
    );
    c.move_point(c.id("D").unwrap(), 3.0, -1.0).unwrap();
    assert!(homogeneous_case_value(&c, "g").is_defined());
    assert!(matches!(homogeneous_case_value(&c, "h"), Value::Ray { b, .. } if b > 0.0));
}

#[test]
fn homogeneous_vector_rawscale_008() {
    let mut c = load(
        r#"A = (0, 0)
B = (2, 0)
C = (1, -1)
D = (1, 3)
l = Line(A, B)
m = Line(C, D)
S = Intersect(l, m)
E = (0, 2)
F = (3, 3)
g = Line(E, F)
p = Line(S, l)
d = Direction(p)
q = Line(S, g)
e = Direction(q)
k = Distance(q, g)
w = Slope(q)
"#,
    )
    .unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (16.0, -0.0));
    assert_homogeneous_pair(homogeneous_case_value(&c, "e"), (24.0, 8.0));
    c.move_point(c.id("D").unwrap(), 2.0, 3.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (16.0, -0.0));
    assert_homogeneous_pair(homogeneous_case_value(&c, "e"), (24.0, 8.0));
    c.move_point(c.id("B").unwrap(), 4.0, 1.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (60.0, 15.0));
    assert_homogeneous_pair(homogeneous_case_value(&c, "e"), (45.0, 15.0));
    c.move_point(c.id("E").unwrap(), -1.0, 1.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (60.0, 15.0));
    assert_homogeneous_pair(homogeneous_case_value(&c, "e"), (60.0, 30.0));
    c.move_point(c.id("D").unwrap(), 1.0, 3.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (64.0, 16.0));
    assert_homogeneous_pair(homogeneous_case_value(&c, "e"), (64.0, 32.0));
}

#[test]
fn homogeneous_vector_rawscale_009() {
    let mut c = load(
        r#"A = (0, 0)
B = (2, 0)
C = (1, -1)
D = (1, 3)
l = Line(A, B)
m = Line(C, D)
S = Intersect(l, m)
E = (0, 2)
F = (3, 3)
g = Line(E, F)
n = PerpendicularLine(S, g)
o = OrthogonalVector(n)
u = UnitVector(n)
h = PerpendicularLine(E, g)
k = Distance(n, h)
w = Slope(n)
"#,
    )
    .unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "o"), (-24.0, -8.0));
    c.move_point(c.id("D").unwrap(), 2.0, 3.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "o"), (-24.0, -8.0));
    c.move_point(c.id("B").unwrap(), 4.0, 1.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "o"), (-45.0, -15.0));
    c.move_point(c.id("E").unwrap(), -1.0, 1.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "o"), (-60.0, -30.0));
    c.move_point(c.id("D").unwrap(), 1.0, 3.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "o"), (-64.0, -32.0));
}

#[test]
fn homogeneous_predicates_infinity_001() {
    let mut c = load(
        r#"A = (0, 0)
B = (2, 1)
C = (0, 3)
D = (2, 4)
F = (5, 5)
l = Line(A, B)
m = Line(C, D)
S = Intersect(l, m)
t = AreCollinear(A, B, S)
n = AreCollinear(S, S, F)
o = AreEqual(S, S)
p = AreConcyclic(A, B, C, S)
q = AreEqual(S, F)
w = AreCongruent(S, F)
"#,
    )
    .unwrap();
    assert_eq!(homogeneous_case_value(&c, "o"), Value::Bool(true));
    c.move_point(c.id("D").unwrap(), 2.0, 5.0).unwrap();
    assert_eq!(homogeneous_case_value(&c, "o"), Value::Bool(true));
    c.move_point(c.id("D").unwrap(), 2.0, 4.0).unwrap();
    assert_eq!(homogeneous_case_value(&c, "o"), Value::Bool(true));
    c.move_point(c.id("F").unwrap(), 0.0, 6.0).unwrap();
    assert_eq!(homogeneous_case_value(&c, "o"), Value::Bool(true));
}

#[test]
fn homogeneous_predicates_homogeneous_001() {
    let c = load(
        r#"A = (0, 0)
B = (4, 0)
C = (4, 4)
D = (0, 4)
E = (2, 6)
F = (6, 2)
l = Line(A, C)
m = Line(B, D)
n = Line(E, F)
g = Line(A, B)
S = Intersect(l, m)
T = Intersect(m, n)
U = Intersect(l, n)
t = AreConcyclic(S, T, U, A)
o = AreConcyclic(S, A, B, C)
p = AreCollinear(S, T, U)
q = AreCollinear(S, A, C)
"#,
    )
    .unwrap();
    assert_eq!(homogeneous_case_value(&c, "t"), Value::Bool(true));
}

#[test]
fn homogeneous_points_infinity_001() {
    let mut c = load(
        r#"A = (0, 0)
B = (2, 1)
C = (0, 3)
D = (2, 4)
F = (5, 5)
l = Line(A, B)
m = Line(C, D)
S = Intersect(l, m)
P = ClosestPoint(l, S)
Q = ClosestPoint(S, l)
k = Circle(A, B)
R = ClosestPoint(k, S)
"#,
    )
    .unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (2.23606797749979, 0.0));
    c.move_point(c.id("D").unwrap(), 2.0, 5.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (-2.0, -1.0000000000000004));
    c.move_point(c.id("D").unwrap(), 2.0, 4.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (-2.0, -1.0000000000000004));
    c.move_point(c.id("F").unwrap(), 0.0, 6.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (-2.0, -1.0000000000000004));
}

const PROJECTIVE_LINES: &str = "A = (0, 0)\nB = (2, 1)\nC = (0, 3)\n\
    l = Line(A, B)\nm = Line(C, D)\nS = Intersect(l, m)\n";

#[test]
fn closest_circle_redefinition_replaces_angle() {
    let mut c = load(&format!(
        "D = (2, 5)\n{PROJECTIVE_LINES}F = (5, 5)\nP = ClosestPoint(l, S)\n\
         Q = ClosestPoint(S, l)\nk = Circle(A, B)\nR = ClosestPoint(k, B)"
    ))
    .unwrap();
    exec(&mut c, "R = ClosestPoint(k, S)").unwrap();
    c.move_point(c.id("D").unwrap(), 2.0, 4.0).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (-2.0, -1.0));
}

#[test]
fn perpendicular_through_intersection_uses_weight() {
    let c = load(
        "A = (0, 1)\nB = (2, 1)\nl = Line(A, B)\nS = Intersect(l, yAxis)\n\
                  v = (1, 0)\ng = OrthogonalLine(S, v)\nd = Direction(g)",
    )
    .unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (0.0, 2.0));
}

#[test]
fn near_parallel_intersection_classifies_before_rescaling() {
    let c = load(
        "A = (0, 0)\nB = (1, 1)\nC = (0, 1)\nD = (1, 2.000000000000057)\n\
                  l = Line(A, B)\nm = Line(C, D)\nS = Intersect(l, m)",
    )
    .unwrap();
    assert_eq!(c.stored_value(c.id("S").unwrap()), Value::Undefined);

    let c = load(
        "A = (0, 0)\nB = (1, 1)\nC = (0, 0.00001)\nD = (1, 1.000010000000057)\n\
                  l = Line(A, B)\nm = Line(C, D)\nS = Intersect(l, m)\n\
                  g = Line(S, l)\nd = Direction(g)",
    )
    .unwrap();
    let s = c.id("S").unwrap();
    assert_eq!(c.value(s), Value::Undefined);
    assert_eq!(c.stored_value(s).point_coords().unwrap().2, 1.0);
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (1.0, 1.0));
}

#[test]
fn parallel_through_closest_lines_uses_weight() {
    let c = load(
        "A = (0, 1)\nB = (2, 1)\nl = Line(A, B)\nS = ClosestPoint(l, yAxis)\n\
                  g = Line(S, l)\nd = Direction(g)",
    )
    .unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (4.0, 0.0));
}

#[test]
fn direction_of_line_and_ray_through_infinity() {
    let c = load(&format!(
        "D = (2, 4)\n{PROJECTIVE_LINES}g = Line(A, S)\nh = Ray(S, C)\nd = Direction(g)\ne = Direction(h)"
    ))
    .unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "d"), (-12.0, -6.0));
    assert_homogeneous_pair(homogeneous_case_value(&c, "e"), (12.0, 6.0));
}

#[test]
fn matrix_circle_projects_a_point_at_infinity() {
    let mut c = load(&format!(
        "D = (2, 4)\n{PROJECTIVE_LINES}c = Conic({{{{1,0,0}},{{0,1,0}},{{0,0,-4}}}})\nP = ClosestPoint(c, S)"
    ))
    .unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "P"), (2.0, 0.0));
    for y in [5.0, 4.0] {
        c.move_point(c.id("D").unwrap(), 2.0, y).unwrap();
        assert_homogeneous_pair(
            homogeneous_case_value(&c, "P"),
            (-4.0 / 5.0_f64.sqrt(), -2.0 / 5.0_f64.sqrt()),
        );
    }
}

#[test]
fn sampling_recomputes_projective_coordinates() {
    let mut c = load("a = Slider(0, 1, 0.01)").unwrap();
    let slider = c.id("a").unwrap();
    c.set_number(slider, 0.0).unwrap();
    for line in [
        "C = (0, 1)",
        "D = (1, 1+a)",
        "m = Line(C, D)",
        "S = Intersect(xAxis, m)",
        "G = (0, 2)",
        "h = Ray(G, S)",
        "F = (1, 1)",
        "g = Line(C, F)",
        "Q = Intersect(h, g)",
        "L = Locus(Q, a)",
        "f = (x(Q)+1)^2",
        "M = Minimize(f, a)",
    ] {
        exec(&mut c, line).unwrap();
    }
    let locus = c.locus(c.id("L").unwrap()).unwrap();
    assert_eq!(locus.points.len(), 300);
    assert!(locus.points.iter().all(|p| (p.y - 1.0).abs() < 1e-9));
    assert!((c.number(c.id("M").unwrap()).unwrap() - 0.50000000118757).abs() < 1e-9);
    assert_eq!(c.number(slider), Some(0.0));
    assert!(c.point_at_infinity(c.id("S").unwrap()).is_some());
    assert_eq!(homogeneous_case_value(&c, "Q"), Value::Undefined);
}

#[test]
fn sampling_projects_onto_a_circle_from_infinity() {
    let c = load(&format!(
        "D = (2, 4)\n{PROJECTIVE_LINES}r = Slider(1, 3, 0.1)\nk = Circle(A, r)\nR = ClosestPoint(k, S)\nQ = (x(R), y(R))\nL = Locus(Q, r)"
    )).unwrap();
    let locus = c.locus(c.id("L").unwrap()).unwrap();
    assert_eq!(locus.points.len(), 150);
    assert!(locus
        .points
        .iter()
        .all(|p| p.y == 0.0 && (1.0..=3.0).contains(&p.x)));
    assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (1.0, 0.0));
}

#[test]
fn rotation_uses_the_normalized_projective_triple() {
    let c = load(
        "A = (0, 0)\nB = (1, 1)\nC = (0, 0.00001)\nD = (1, 1.000010000000057)\n\
         l = Line(A, B)\nm = Line(C, D)\nS = Intersect(l, m)\ng = Line(S, l)\n\
         d = Direction(g)\nP = Rotate(S, pi/2, A)",
    )
    .unwrap();
    let (x, y) = c.point(c.id("P").unwrap()).unwrap();
    assert!((x - 175921860.44416).abs() < 1e-6 && (y + 175921860.44416).abs() < 1e-6);
}

#[test]
fn infinite_start_ray_keeps_its_carrier() {
    let c = load(&format!(
        "D = (2, 4)\n{PROJECTIVE_LINES}g = Line(A, S)\nh = Ray(S, C)\nd = Direction(g)\ne = Direction(h)\nb = IsDefined(h)\nj = Line(A, h)"
    )).unwrap();
    assert_eq!(homogeneous_case_value(&c, "b"), Value::Bool(true));
    assert_eq!(
        homogeneous_case_value(&c, "j"),
        Value::Line {
            a: -6.0,
            b: 12.0,
            c: 0.0
        }
    );
    assert_eq!(homogeneous_case_value(&c, "h"), Value::Undefined);
}

#[test]
fn projective_circle_projection_uses_rotated_axes() {
    let c = load(&format!(
        "D = (2, 4)\n{PROJECTIVE_LINES}c = Conic({{{{1,0,0}},{{0,1,0}},{{0,0,-4}}}})\nc2 = Rotate(c, pi/2, A)\nR = ClosestPoint(c2, S)"
    )).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (0.0, 2.0));
}

#[test]
fn projective_projection_follows_conic_type_changes() {
    let mut c = load(&format!(
        "D = (2, 4)\n{PROJECTIVE_LINES}n = 1\nc = Conic({{{{1,0,0}},{{0,n,0}},{{0,0,-4}}}})\nR = ClosestPoint(c, S)"
    )).unwrap();
    let (d, n) = (c.id("D").unwrap(), c.id("n").unwrap());
    c.move_point(d, 2.0, 5.0).unwrap();
    c.move_point(d, 2.0, 4.0).unwrap();
    assert_homogeneous_pair(
        homogeneous_case_value(&c, "R"),
        (-4.0 / 5.0_f64.sqrt(), -2.0 / 5.0_f64.sqrt()),
    );
    for value in [2.0, 1.0] {
        c.set_number(n, value).unwrap();
        assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (2.0, 0.0));
    }

    let c = load(&format!(
        "D = (2, 4)\n{PROJECTIVE_LINES}c = Conic({{{{1,0,0}},{{0,1,0}},{{0,0,0}}}})\nR = ClosestPoint(c, S)"
    )).unwrap();
    assert_homogeneous_pair(homogeneous_case_value(&c, "R"), (0.0, 0.0));
}

/// The tree of the expression object `label`, with every operator.
fn tree(c: &Construction, label: &str) -> String {
    let Def::Expr(d) = c.def(c.id(label).unwrap()) else {
        panic!("`{label}` is no expression")
    };
    let e = super::entry(c, d);
    fn write(c: &Construction, e: &super::Entry, i: u32) -> String {
        use super::{Node, NONE};
        match e.nodes[i as usize] {
            Node::Obj(id) => c.label(id).to_owned(),
            Node::Num(v) if v == f64::INFINITY => "inf".into(),
            Node::Num(v) if v.is_nan() => "?".into(),
            Node::Num(v) => format!("{v}"),
            Node::MinusOne => "-1".into(),
            Node::Bool(b) => format!("{b}"),
            Node::Bin(op, a, b) => format!("({op:?} {} {})", write(c, e, a), write(c, e, b)),
            Node::Un(op, a) => format!("({op:?} {})", write(c, e, a)),
            Node::If(_, cond, then, rest) => format!(
                "(If {} {} {})",
                write(c, e, cond),
                write(c, e, then),
                if rest == NONE {
                    NONE.to_string()
                } else {
                    write(c, e, rest)
                }
            ),
            Node::Cmd(def, _) => format!("(Cmd {def:?})"),
            Node::List(first, len) => {
                let items: Vec<String> = (first..first + len)
                    .map(|k| match e.nodes[k as usize] {
                        Node::Item(a) => write(c, e, a),
                        _ => unreachable!("a list item"),
                    })
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            _ if i != NONE => panic!("unexpected node {:?}", e.nodes[i as usize]),
            _ => NONE.to_string(),
        }
    }
    write(c, e, e.root)
}

#[test]
fn set_operators_follow_the_grammar() {
    let c = load(
        "a = 2\n\
         l = {1, 2, 3}\n\
         m = {2}\n\
         p = a + 1 ∈ l \\ m\n\
         q = a ∈ l \\ m + 1\n\
         r = a ∈ l == true\n\
         s = true == a ∈ l\n\
         t = a ∈ l && a < 3\n\
         u = a < 3 ∈ l\n\
         w = {1} ⊆ l ⊂ m\n\
         ya = 1 < a ∈ l\n\
         za = -2 ∈ {-2}\n\
         zb = -a ∈ {-2}\n\
         aa = 2^2 ∈ {4}\n\
         ab = {1, 2} \\ {2} \\ {1}\n\
         ac = {1, 2, 3} \\ ({2} \\ {3})\n\
         ae = 1 ∈ {1, 2} \\ {1}",
    )
    .unwrap();
    for (label, want) in [
        ("p", "(Element (Add a 1) (SetDifference l m))"),
        ("q", "(Element a (SetDifference l (Add m 1)))"),
        ("r", "(Equal (Element a l) true)"),
        ("s", "(Equal true (Element a l))"),
        ("t", "(And (Element a l) (Less a 3))"),
        ("u", "(Less a (Element 3 l))"),
        ("w", "(And (Subset {1} l) (SubsetStrict l m))"),
        ("ya", "(Less 1 (Element a l))"),
        // a literal is negated in place, a name is multiplied by -1
        ("za", "(Element -2 {-2})"),
        ("aa", "(Element (Pow 2 2) {4})"),
        ("zb", "(Element (Mul -1 a) {-2})"),
        ("ab", "(SetDifference (SetDifference {1, 2} {2}) {1})"),
        ("ac", "(SetDifference {1, 2, 3} (SetDifference {2} {3}))"),
        ("ae", "(Element 1 (SetDifference {1, 2} {1}))"),
    ] {
        assert_eq!(tree(&c, label), want, "{label}");
    }
}

#[test]
fn a_subset_of_a_boolean_is_refused() {
    // `a ∈ l ⊆ m` is `(a ∈ l) ⊆ m`: `⊆` is a comparison and `∈` binds
    // tighter
    let mut c = load("l = {1, 2}\nm = {2}\na = 1\n").unwrap();
    let len = c.len();
    assert_eq!(
        exec(&mut c, "w = a ∈ l ⊆ m").unwrap_err(),
        "`⊆` needs two lists"
    );
    // `{1} ⊆ l ⊂ m ∈ {{true}}` chains `l ⊂ (m ∈ {{true}})`
    assert_eq!(
        exec(&mut c, "w = {1} ⊆ l ⊂ m ∈ {{true}}").unwrap_err(),
        "`⊂` needs two lists"
    );
    assert_eq!(c.len(), len);
    exec(&mut c, "v = {1} ⊆ l ⊂ m ⊆ l").unwrap().unwrap();
    assert_eq!(
        tree(&c, "v"),
        "(And (And (Subset {1} l) (SubsetStrict l m)) (Subset m l))"
    );
}

#[test]
fn set_operators_evaluate_as_the_reference_does() {
    let c = load(
        "l = {1, 2, 3}\n\
         m = {1, 2, 2}\n\
         ba = 2 ∈ l\n\
         bb = 4 ∈ l\n\
         bc = m ⊆ {1, 2}\n\
         bd = m ⊂ {1, 2}\n\
         be = {} ⊂ {}\n\
         bf = {} ⊂ l\n\
         bg = {} ⊆ {}\n\
         bh = 1.00000001 ∈ {1}\n\
         bi = 1 ∈ {1.00000001}\n\
         bj = {1.00000001} ⊆ {1}\n\
         bk = 1.00000001 ∈ l \\ {1}\n\
         A = (1, 2)\n\
         B = (3, 4)\n\
         bl = A ∈ {B, (1, 2.00000001)}\n\
         bm = \"ab\" ∈ {\"a\" + \"b\"}\n\
         bn = true ∈ {1}\n\
         bo = ? ∈ {?}\n\
         bp = {1} ∈ {{1}}\n\
         bq = 1 ∈ {{1}}\n\
         br = {{1}, ?} ⊂ {{1}}\n\
         s = Segment(A, B)\n\
         k = Circle(A, B)\n\
         bs = s ∈ {s, sqrt(8)}\n\
         bt = {s, k} \\ {k}\n\
         bu = {s, k} \\ {2}\n",
    )
    .unwrap();
    let value = |label: &str| c.value(c.id(label).unwrap());
    for label in ["ba", "bh", "bl", "bm", "bn", "bp", "bs"] {
        assert_eq!(value(label), Value::Bool(true), "{label}");
    }
    for label in ["bb", "bd", "be", "bi", "bj", "bk", "bo", "bq", "br"] {
        assert_eq!(value(label), Value::Bool(false), "{label}");
    }
    for label in ["bg", "bf"] {
        assert_eq!(value(label), Value::Bool(true), "{label}");
    }
    // a segment in a dependent list expression is its length; a circle stays
    assert_eq!(elems(&c, "bt"), "{2.8284271247461903}");
    assert_eq!(elems(&c, "bu"), "{2.8284271247461903, ?circle}");
    // polygons and arcs are number values too
    let c = load(
        "A = (0, 0)\n\
         B = (1, 0)\n\
         C = (0, 1)\n\
         p = Polygon(A, B, C)\n\
         q = Polygon(A, B, (0, 2))\n\
         ba = p ∈ {q}\n\
         bb = p ∈ {0.5}\n\
         bc = 1 ∈ {q}\n\
         bd = {p} ⊆ {q}\n\
         be = {p, q} \\ {q}",
    )
    .unwrap();
    assert_eq!(c.value(c.id("ba").unwrap()), Value::Bool(false));
    assert_eq!(c.value(c.id("bb").unwrap()), Value::Bool(true));
    assert_eq!(c.value(c.id("bc").unwrap()), Value::Bool(true));
    assert_eq!(c.value(c.id("bd").unwrap()), Value::Bool(false));
    assert_eq!(elems(&c, "be"), "{0.5}");
}

#[test]
fn set_operators_are_bounded() {
    let mut c = load(
        "l = Sequence(k, k, 1, 20000)\nm = Sequence(k, k, 1, 2000)\nq = Sequence(k, k, 1, 2500)\n",
    )
    .unwrap();
    let id = |c: &Construction, label: &str| c.id(label).unwrap();
    // 20000² comparisons are past the work bound, 2000² are not
    let before = super::work_done();
    let d = exec(&mut c, "d = l \\ l").unwrap().unwrap();
    assert_eq!(c.value(d), Value::Undefined);
    assert!(super::work_done() - before <= super::MAX_EVALUATION_WORK + super::MAX_OVERRUN);
    let before = super::work_done();
    exec(&mut c, "b = l ⊆ l").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "b")), Value::Undefined);
    exec(&mut c, "c = l ⊂ l").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "c")), Value::Undefined);
    assert!(super::work_done() - before <= 2 * (super::MAX_EVALUATION_WORK + super::MAX_OVERRUN));
    exec(&mut c, "e = m \\ m").unwrap().unwrap();
    assert_eq!(elems(&c, "e"), "{}");
    exec(&mut c, "f = m ⊂ q").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "f")), Value::Bool(true));
    exec(&mut c, "g = l ⊂ l").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "g")), Value::Undefined);
    // an empty side needs no comparisons
    exec(&mut c, "h = {} ⊆ l").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "h")), Value::Bool(true));
    exec(&mut c, "i = l ⊆ {}").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "i")), Value::Bool(false));
    exec(&mut c, "j = l \\ {}").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "j")), c.value(id(&c, "l")));
    exec(&mut c, "k = {} \\ l").unwrap().unwrap();
    assert_eq!(elems(&c, "k"), "{}");
    exec(&mut c, "n = 20000 ∈ l").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "n")), Value::Bool(true));
    exec(&mut c, "o = 1 ∈ Sequence(k, k, 1, 1E20)")
        .unwrap()
        .unwrap();
    // a refused range inline makes the whole evaluation undefined, as for
    // `Length`; an undefined list object reads as empty (golden setops-steps-003)
    assert_eq!(c.value(id(&c, "o")), Value::Undefined);
    exec(&mut c, "r = Sequence(k, k, 1, 1E20)")
        .unwrap()
        .unwrap();
    exec(&mut c, "s = 1 ∈ r").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "s")), Value::Bool(false));
    exec(&mut c, "t = {} ⊂ r").unwrap().unwrap();
    assert_eq!(c.value(id(&c, "t")), Value::Bool(false));
    // nested comparisons are charged too
    exec(
        &mut c,
        "p = {Sequence(k, k, 1, 2000), 1} ∈ {Sequence(k, k, 1, 2000)}",
    )
    .unwrap()
    .unwrap();
    assert_eq!(c.value(id(&c, "p")), Value::Bool(false));
}

#[test]
fn set_operators_refuse_what_the_reference_refuses() {
    let mut c = load("l = {1, 2}\nA = (1, 2)\nt = \"a\"\n").unwrap();
    for (line, error) in [
        ("w = 1 ∈ 2", "`∈` needs a list on its right"),
        ("w = A ∈ A", "`∈` needs a list on its right"),
        ("w = 1 ⊆ l", "`⊆` needs two lists"),
        ("w = l ⊂ A", "`⊂` needs two lists"),
        ("w = 1 \\ l", "`\\` needs two lists"),
        ("w = l \\ t", "`\\` needs two lists"),
        ("w = l \\ {1", "expected `}`"),
        ("w = l ∖ l", "unexpected `∖`"),
        ("w = l ⊆", "unexpected end of the expression"),
        ("w = ∈ l", "unexpected `∈`"),
        ("w = 1 ∈ l ∈ 2", "`∈` needs a list on its right"),
    ] {
        let len = c.len();
        assert_eq!(exec(&mut c, line).unwrap_err(), error, "{line}");
        assert_eq!(c.len(), len, "{line}");
        assert!(c.id("w").is_none(), "{line}");
    }
    // hostile nesting is refused, not overflowed
    let deep = format!(
        "w = 1 ∈ {{{}}}1{{{}}}",
        "{1 ∈ ".repeat(100),
        "}".repeat(100)
    );
    assert!(exec(&mut c, &deep).is_err());
    assert!(c.id("w").is_none());
    let chain = format!("w = l {} {}", "\\ l".repeat(100000), "");
    assert!(exec(&mut c, &chain).is_err());
    assert!(c.id("w").is_none());
}

#[test]
fn set_operators_print_as_the_reference_does() {
    let c = load(
        "a = 2\n\
         l = {1, 2, 3}\n\
         q = a < 3\n\
         ta = Text(1 ∈ {1} ∧ {1} ⊆ {1}, false)\n\
         tb = Text(1 < a ∈ l, false)\n\
         tc = Text(a ∈ l < 3, false)\n\
         td = Text({1} ⊆ l ⊆ l ⊂ {1, 2, 3}, false)\n\
         te = Text(¬(1 ∈ {1}), false)\n\
         tf = Text(¬q, false)\n\
         tg = Text((¬q) ∧ (a > 1), false)\n\
         th = Text(q -> a > 1 -> a < 1, false)\n\
         ti = Text(q -> (a > 1 -> a < 1), false)\n\
         tj = Text({1, 2} \\ ({2} \\ {1}) \\ l, false)\n\
         tl = Text(q ⊕ a > 1 ∨ a < 1, false)\n\
         ua = FormulaText(1 ∈ {1} ∧ {1} ⊆ {1}, false)\n\
         ub = FormulaText(a ≤ 3, false)\n\
         uc = FormulaText(a == 3, false)\n\
         ud = FormulaText(a != 3, false)\n\
         ue = FormulaText(a ≥ 3, false)\n\
         uf = FormulaText(¬(1 ∈ {1}), false)\n\
         ug = FormulaText(q -> a > 1, false)\n\
         uh = FormulaText(q ⊕ a > 1, false)\n\
         ui = FormulaText(q ∨ a > 0, false)\n\
         uj = FormulaText({1, 2} \\ ({2} \\ {1}), false)\n\
         uk = FormulaText({{1}, {2}} ⊆ {{1}, {2}, {3}}, false)\n\
         ul = Text({{1}, {2}} \\ {{1}}, false)\n\
         um = LaTeX({{1, 2}, {3, 4}} \\ {{3, 4}})\n\
         un = LaTeX({{}})\n\
         uo = FormulaText({{}})\n",
    )
    .unwrap();
    let text = |label: &str| c.text(c.id(label).unwrap()).unwrap().to_owned();
    for (label, want) in [
        ("ta", "1 ∈ {1} ∧ {1} ⊆ {1}"),
        ("tb", "1 < a ∈ l"),
        ("tc", "a ∈ l < 3"),
        ("td", "{1} ⊆ l ⊆ l ⊂ {1, 2, 3}"),
        ("te", "¬(1 ∈ {1})"),
        ("tf", "¬q"),
        ("tg", "(¬q) ∧ a > 1"),
        ("th", "q → a > 1 → a < 1"),
        ("ti", "q → (a > 1 → a < 1)"),
        ("tj", "{1, 2} \\ ({2} \\ {1}) \\ l"),
        ("tl", "q ⊕ a > 1 ∨ a < 1"),
        (
            "ua",
            r"1 \in \left\{1\right\} \wedge \left\{1\right\} \subseteq \left\{1\right\}",
        ),
        ("ub", r"a \leq 3"),
        ("uc", r"a \questeq  3"),
        ("ud", r"a \neq 3"),
        ("ue", r"a \geq 3"),
        ("uf", r"\neg \left(1 \in \left\{1\right\} \right)"),
        ("ug", r"q \to a > 1"),
        ("uh", r"q \oplus a > 1"),
        ("ui", r"q \vee a > 0"),
        (
            "uj",
            r"\left\{1,\;2\right\} \setminus \left(\left\{2\right\} \setminus \left\{1\right\} \right)",
        ),
        ("ul", "{{1}, {2}} \\ {{1}}"),
        ("um", r"\left(\begin{array}{rr}1&2\\ \end{array}\right)"),
        ("un", r"\left\{\left\{\right\}\right\}"),
        ("uo", r"\left\{\left\{\right\}\right\}"),
    ] {
        assert_eq!(text(label), want, "{label}");
    }
    assert_eq!(
        text("uk"),
        r"\left(\begin{array}{r}1\\2\\ \end{array}\right) \subseteq \left(\begin{array}{r}1\\2\\3\\ \end{array}\right)"
    );
}

#[test]
fn line_operators_follow_the_grammar() {
    let c = load(
        "A = (0, 0)\n\
         B = (2, 0)\n\
         C = (0, 3)\n\
         g = Line(A, B)\n\
         h = Line(A, C)\n\
         k = Line(B, C)\n\
         u = Vector((1, 2))\n\
         v = Vector((1, 0))\n\
         w = Vector((0, 1))\n\
         a = 3\n\
         ba = g ∥ h ⟂ k\n\
         bb = g ∥ h == true\n\
         bc = (g ∥ h) ∈ {true}\n\
         bd = g ‖ h\n\
         be = g ⊥ h\n\
         bf = ¬(g ∥ h)\n\
         bg = g ∥ h && h ⟂ k\n\
         ca = u ⊗ v + 1\n\
         cb = 1 + u ⊗ v\n\
         cc = u ⊗ v * a\n\
         cd = u ⊗ v w\n\
         ce = u ⊗ v / 2\n\
         cf = 2 u ⊗ v\n\
         cg = -u ⊗ v\n\
         ch = (u ⊗ v)^2\n\
         ci = u ⊗ v == -2\n\
         cj = u ⊗ v < -1\n\
         ck = u ⊗ v ∈ {-2}\n\
         cl = Line(A, B) ⟂ h\n\
         cm = If(a > 0, g, h) ∥ g",
    )
    .unwrap();
    for (label, want) in [
        ("ba", "(And (Parallel g h) (Perpendicular h k))"),
        // the comparisons chain: the middle line is compared again
        ("bb", "(And (Parallel g h) (Equal h true))"),
        ("bc", "(Element (Parallel g h) {true})"),
        ("bd", "(Parallel g h)"),
        ("be", "(Perpendicular g h)"),
        ("bf", "(Not (Parallel g h))"),
        ("bg", "(And (Parallel g h) (Perpendicular h k))"),
        // `⊗` binds like a product: its operand is a quotient
        ("ca", "(Add (VectorProduct u v) 1)"),
        ("cb", "(Add 1 (VectorProduct u v))"),
        ("cc", "(Mul (VectorProduct u v) a)"),
        ("cd", "(Mul (VectorProduct u v) w)"),
        ("ce", "(VectorProduct u (Div v 2))"),
        ("cf", "(VectorProduct (Mul 2 u) v)"),
        ("cg", "(VectorProduct (Mul -1 u) v)"),
        ("ch", "(Pow (VectorProduct u v) 2)"),
        ("ci", "(Equal (VectorProduct u v) -2)"),
        ("cj", "(Less (VectorProduct u v) -1)"),
        ("ck", "(Element (VectorProduct u v) {-2})"),
    ] {
        assert_eq!(tree(&c, label), want, "{label}");
    }
    // an inline line and an `If` of lines are line operands
    for label in ["cl", "cm"] {
        let Def::Expr(d) = c.def(c.id(label).unwrap()) else {
            panic!("`{label}` is no expression")
        };
        assert_eq!(super::entry(&c, d).root_ty(), super::Ty::Bool, "{label}");
    }
    // `∈` binds tighter than `∥`: `g ∥ h ∈ {true}` compares `g` with the
    // boolean `h ∈ {true}`
    let mut c = load("A = (0, 0)\nB = (2, 0)\ng = Line(A, B)\nh = Line(A, B)\n").unwrap();
    let len = c.len();
    assert_eq!(
        exec(&mut c, "w = g ∥ h ∈ {true}").unwrap_err(),
        "`∥` needs two lines"
    );
    assert_eq!(c.len(), len);
}

#[test]
fn line_operators_evaluate_as_the_reference_does() {
    let mut c = load(
        "A = (0, 0)\n\
         B = (2, 0)\n\
         C = (0, 3)\n\
         E = (2, 5)\n\
         g = Line(A, B)\n\
         h = Line(A, C)\n\
         k = Line(B, C)\n\
         s = Segment(A, B)\n\
         r = Ray(A, B)\n\
         q = Ray(C, A)\n\
         m: x + 2y = 2\n\
         u = Vector((1, 2))\n\
         v = Vector(A, B)\n\
         w = (0, 1)\n\
         a = 3\n\
         ba = g ∥ g\n\
         bb = g ⟂ h\n\
         bc = h ⟂ g\n\
         bd = g ∥ k\n\
         be = s ∥ g\n\
         bf = r ⟂ h\n\
         bg = q ∥ g\n\
         bh = xAxis ⟂ yAxis\n\
         bi = xAxis ∥ g\n\
         bj = m ∥ g\n\
         bk = g ∥ Line(A, B)\n\
         bl = g ⟂ Line(B, E)\n\
         bm = Line(A, B) ⟂ h\n\
         bn = g ∥ (Line(A, B))\n\
         bo = If(a > 0, g, h) ∥ g\n\
         bp = g ⟂ If(a > 0, g, h)\n\
         wa = u ⊗ v\n\
         wb = u ⊗ u\n\
         wc = A ⊗ B\n\
         wd = u ⊗ w\n\
         we = w ⊗ u\n\
         wf = B ⊗ C\n\
         wg = u ⊗ v * a\n\
         wh = -u ⊗ v\n\
         wi = u ⊗ -v\n\
         wj = (u ⊗ v)^2\n\
         wk = u ⊗ v / 2\n\
         wl = (u + v) ⊗ v\n\
         wm = u ⊗ (v + w)\n\
         l = {g, h, s}\n\
         la = {g, h} ∥ g\n\
         lb = g ∥ {g, h}\n\
         lc = {g, h} ∥ {h, g}\n\
         aa = l ⟂ l\n\
         le = h ⟂ l\n\
         lf = {g} ∥ {g, h}\n\
         ag = {} ∥ g\n\
         ah = g ⟂ {}\n\
         n = {Vector((1, 0)), (0, 1)}\n\
         na = u ⊗ n\n\
         nb = Sequence(k u ⊗ v, k, 1, 3)\n\
         nc = {u ⊗ v, 2}",
    )
    .unwrap();
    let value = |c: &Construction, label: &str| c.value(c.id(label).unwrap());
    for label in [
        "ba", "bb", "bc", "be", "bf", "bh", "bi", "bk", "bl", "bm", "bn", "bo",
    ] {
        assert_eq!(value(&c, label), Value::Bool(true), "{label}");
    }
    for label in ["bd", "bg", "bj"] {
        assert_eq!(value(&c, label), Value::Bool(false), "{label}");
    }
    for (label, want) in [
        ("wa", -4.0),
        ("wb", 0.0),
        ("wc", 0.0),
        ("wd", 1.0),
        ("we", -1.0),
        ("wf", 6.0),
        ("wg", -12.0),
        ("wh", 4.0),
        ("wi", 4.0),
        ("wj", 16.0),
        ("wk", -2.0),
        ("wl", -4.0),
        ("wm", -3.0),
    ] {
        assert_eq!(num(&c, label), want, "{label}");
    }
    for (label, want) in [
        ("la", "{1, 0}"),
        ("lb", "{1, 0}"),
        ("lc", "{0, 0}"),
        ("aa", "{0, 0, 0}"),
        ("le", "{1, 0, 1}"),
        ("lf", "{}"),
        ("ag", "{}"),
        ("ah", "{}"),
        ("na", "{-2, 1}"),
        ("nb", "{-4, -8, -12}"),
        ("nc", "{-4, 2}"),
    ] {
        assert_eq!(elems(&c, label), want, "{label}");
    }
    // the booleans follow the lines
    c.set_number(c.id("a").unwrap(), -1.0).unwrap();
    assert_eq!(value(&c, "bo"), Value::Bool(false));
    assert_eq!(value(&c, "bp"), Value::Bool(true));
    c.move_point(c.id("B").unwrap(), 2.0, 3.0).unwrap();
    assert_eq!(value(&c, "be"), Value::Bool(true));
    assert_eq!(value(&c, "bf"), Value::Bool(false));
    assert_eq!(elems(&c, "la"), "{1, 0}");
    assert_eq!(elems(&c, "le"), "{0, 0, 0}");
    // `g` and `s` degenerate (zero direction): parallel and perpendicular
    // to everything, themselves included; `u ⊗ v` is then 0
    c.move_point(c.id("B").unwrap(), 0.0, 0.0).unwrap();
    assert_eq!(value(&c, "g"), Value::Undefined);
    for label in ["ba", "bb", "be", "bf", "bo"] {
        assert_eq!(value(&c, label), Value::Bool(true), "{label}");
    }
    assert_eq!(elems(&c, "la"), "{1, 1}");
    assert_eq!(elems(&c, "le"), "{1, 0, 1}");
    assert_eq!(num(&c, "wa"), 0.0);
    c.move_point(c.id("B").unwrap(), 2.0, 0.0).unwrap();
    c.set_number(c.id("a").unwrap(), 3.0).unwrap();
    assert_eq!(num(&c, "wa"), -4.0);
    // a line through an undefined point (NaN coefficients) is parallel and
    // perpendicular to nothing, itself included; the numbers of a product
    // are NaN, and the sign of a zero is kept
    let mut c = load(
        "A = (0, 0)\n\
         B = (2, 0)\n\
         a = 1\n\
         g = Line(A, B)\n\
         U = (a, sqrt(a))\n\
         p = Line(U, (3, 1))\n\
         u = Vector((1, 2))\n\
         v = Vector(U, A)\n\
         pa = p ∥ g\n\
         pb = p ⟂ g\n\
         pc = p ∥ p\n\
         zz = Vector((1, 0))\n\
         qa = u ⊗ v\n\
         qb = u ⊗ (0/0, 1)\n\
         qc = u ⊗ (0, 0)\n\
         qd = u ⊗ zz * a",
    )
    .unwrap();
    assert_eq!(value(&c, "pa"), Value::Bool(true));
    assert_eq!(value(&c, "pb"), Value::Bool(false));
    assert_eq!(value(&c, "pc"), Value::Bool(true));
    assert_eq!(num(&c, "qa"), 1.0);
    assert!(matches!(value(&c, "qb"), Value::Undefined));
    assert_eq!(num(&c, "qc"), 0.0);
    c.set_number(c.id("a").unwrap(), -1.0).unwrap();
    for label in ["pa", "pb", "pc"] {
        assert_eq!(value(&c, label), Value::Bool(false), "{label}");
    }
    assert!(matches!(value(&c, "qa"), Value::Undefined));
    c.set_number(c.id("a").unwrap(), 0.0).unwrap();
    // -2 * 0 keeps its sign, as the reference's double does
    assert!(num(&c, "qd").is_sign_negative() && num(&c, "qd") == 0.0);
}

#[test]
fn line_operators_refuse_what_the_reference_refuses() {
    let mut c = load(
        "A = (0, 0)\n\
         B = (2, 0)\n\
         C = (0, 3)\n\
         g = Line(A, B)\n\
         h = Line(A, C)\n\
         u = Vector((1, 2))\n\
         v = Vector((1, 0))\n\
         a = 3\n\
         f(x) = x\n\
         k = Circle(A, B)\n\
         t = \"a\"\n\
         n = {(1, 0), (0, 1)}\n\
         b = g ∥ h\n",
    )
    .unwrap();
    let lines = "`∥` needs two lines";
    let perp = "`⟂` needs two lines";
    let cross = "`⊗` needs two vectors";
    let objects = "geometric objects cannot be used as arithmetic operands";
    for (line, error) in [
        ("w = 1 ∥ 2", lines),
        ("w = 1 ‖ 2", lines),
        ("w = A ∥ B", lines),
        ("w = u ∥ u", lines),
        ("w = f ∥ g", lines),
        ("w = k ∥ g", lines),
        ("w = t ∥ t", lines),
        ("w = g ∥", "unexpected end of the expression"),
        ("w = ∥ g", "unexpected `∥`"),
        ("w = 1 ⟂ 2", perp),
        ("w = 1 ⊥ 2", perp),
        ("w = A ⟂ g", perp),
        ("w = u ⟂ u", perp),
        ("w = g ⟂", "unexpected end of the expression"),
        ("w = ⟂ g", "unexpected `⟂`"),
        ("w = 1 ⊗ 2", cross),
        ("w = u ⊗ 1", cross),
        ("w = 1 ⊗ u", cross),
        ("w = g ⊗ h", cross),
        ("w = u ⊗ g", cross),
        ("w = true ⊗ u", cross),
        ("w = \"a\" ⊗ u", cross),
        ("w = u ⊗", "unexpected end of the expression"),
        ("w = ⊗ u", "unexpected `⊗`"),
        // left associative: the product of the first two is a number
        ("w = u ⊗ v ⊗ u", cross),
        ("w = u ⊗ a v", cross),
        ("w = {1, 2} ⊗ v", cross),
        ("w = n ⊗ u", cross),
        ("w = (g ∥ h) ⊗ u", cross),
        // 3D operands are refused as all 3D input is
        ("w = (1, 2, 0) ⊗ (1, 0, 0)", "expected `)`"),
        ("w = u ⊗ (1, 2, 0)", "expected `)`"),
        ("w = g ∥ h < 1", objects),
        ("w = g ∥ h + 1", objects),
        ("w = -g ∥ h", objects),
        ("w = g ∥ h * 2", objects),
        // `∈` binds tighter: `g ∥ (h ∈ {true})`
        ("w = g ∥ h ∈ {true}", lines),
        // a list whose elements are not all lines
        ("w = {g, 1} ∥ g", lines),
        ("w = {1, 2} ⟂ g", perp),
        ("w = Reverse({g, h}) ∥ g", lines),
        // a line made by a command is an operand of `∥` and `⟂` only
        (
            "w = 1 + Line(A, B)",
            "`Line(A, B)` is a line, not a number, a point, a boolean or a segment",
        ),
        (
            "w = g ∥ (Line(A, B) + 1)",
            "a line made by a command is only an operand of `∥` and `⟂`",
        ),
        (
            "w = g ∥ Max(Line(A, B), 1)",
            "a line made by a command is only an operand of `∥` and `⟂`",
        ),
    ] {
        let len = c.len();
        assert_eq!(exec(&mut c, line).unwrap_err(), error, "{line}");
        assert_eq!(c.len(), len, "{line}");
        assert!(c.id("w").is_none(), "{line}");
    }
    // a line made by a command in a list literal is a hidden object: the
    // list holds lines, as a list of named lines does
    exec(&mut c, "q = g ∥ {Line(A, B), h}").unwrap();
    assert_eq!(elems(&c, "q"), "{1, 0}");
    // hostile input is refused, not overflowed
    let deep = format!("w = g {}{}h", "∥ (".repeat(100), "");
    assert!(exec(&mut c, &deep).is_err());
    let chain = format!("w = g {}h{}", "∥ g ".repeat(100000), "");
    assert!(exec(&mut c, &chain).is_err());
    let chain = format!("w = u {}v{}", "⊗ v ".repeat(100000), "");
    assert!(exec(&mut c, &chain).is_err());
    assert!(c.id("w").is_none());
}

#[test]
fn line_operators_print_as_the_reference_does() {
    let mut c = load(
        "A = (0, 0)\n\
         B = (2, 0)\n\
         C = (0, 3)\n\
         E = (5, 3)\n\
         g = Line(A, B)\n\
         h = Line(A, C)\n\
         k = Line(C, (2, 3))\n\
         s = Segment(A, B)\n\
         u = Vector((1, 2))\n\
         v = Vector((1, 0))\n\
         w = Vector((0, 1))\n\
         a = 3\n\
         b = 2\n\
         c = 4\n\
         t01 = Text(g ⟂ h ⟂ k, false)\n\
         t02 = Text(g ∥ k ⟂ h, false)\n\
         t03 = Text(g ⟂ h ≠ k ⟂ h, false)\n\
         t04 = Text(¬(g ⟂ h) && g ∥ k, false)\n\
         t05 = Text(1 - (g ⟂ h), false)\n\
         t06 = Text((g ⟂ h)^2, false)\n\
         t07 = Text(g ∥ k ≟ true, false)\n\
         t08 = Text(true ≟ g ∥ k, false)\n\
         t09 = Text((g ∥ k) + 1, false)\n\
         t10 = Text(2 (g ∥ h), false)\n\
         t11 = Text((g ∥ k) (h ⟂ g), false)\n\
         t12 = Text(-(g ∥ k), false)\n\
         t13 = Text((g ∥ h) - 1, false)\n\
         t14 = Text((g ∥ k) ∈ {true}, false)\n\
         t15 = Text({g ∥ k} ∈ {{true}}, false)\n\
         t16 = Text({g ∥ k} ⊆ {true}, false)\n\
         t17 = Text((g ∥ h) -> (k ⟂ g), false)\n\
         t18 = Text((g ∥ k) ⊕ (h ⟂ g), false)\n\
         t19 = Text(g ∥ k && h ⟂ g, false)\n\
         t20 = Text(g ∥ h || h ⟂ g, false)\n\
         t21 = Text(¬(g ∥ h), false)\n\
         t22 = Text(!(g ∥ k), false)\n\
         t23 = Text(g ‖ h, false)\n\
         t24 = Text(g ⊥ h, false)\n\
         t25 = Text(Ray(A, B) ∥ s, false)\n\
         t26 = Text(g ∥ Line(A, E), false)\n\
         t27 = Text(If(a > 0, g, h) ∥ g, false)\n\
         t28 = Text(xAxis ⟂ yAxis, false)\n\
         t29 = Text({g, h} ∥ g, false)\n\
         t30 = Text(u ⊗ v + 1, false)\n\
         t31 = Text(1 + u ⊗ v, false)\n\
         t32 = Text(u ⊗ v * a, false)\n\
         t33 = Text(u ⊗ (a v), false)\n\
         t34 = Text(u ⊗ (v + (0, 1)), false)\n\
         t35 = Text((u + v) ⊗ v, false)\n\
         t36 = Text(2 u ⊗ v, false)\n\
         t37 = Text(-u ⊗ v, false)\n\
         t38 = Text(u ⊗ -v, false)\n\
         t39 = Text((u ⊗ v)^2, false)\n\
         t40 = Text(u ⊗ v (0, 1), false)\n\
         t41 = Text(u ⊗ v == -2, false)\n\
         t42 = Text(u ⊗ v < -1, false)\n\
         t43 = Text(¬(u ⊗ v < -1), false)\n\
         t44 = Text(u ⊗ v ∈ {-2}, false)\n\
         t45 = Text(u ⊗ v / 2, false)\n\
         t46 = Text(u ⊗ (v / 2), false)\n\
         t47 = Text((u ⊗ v) (v ⊗ u), false)\n\
         t48 = Text(u ⊗ v - 1, false)\n\
         t49 = Text(If(a > 1, u, v) ⊗ v, false)\n\
         t50 = Text(u ⊗ If(a > 1, u, v), false)\n\
         t51 = Text({u ⊗ v, 2}, false)\n\
         t52 = Text((u ⊗ v) (v ⊗ u) + 1, false)\n\
         u01 = FormulaText(g ⟂ h ⟂ k, false, true)\n\
         u02 = FormulaText(g ∥ k ⟂ h, false, true)\n\
         u03 = FormulaText((g ⟂ h) ≠ (g ∥ h), false, true)\n\
         u04 = FormulaText(g ∥ k ≟ true, false, true)\n\
         u05 = FormulaText(u ⊗ v + 1, false)\n\
         u06 = FormulaText(u ⊗ (a v), false, true)\n\
         cb = (1, 2) ⊗ (3, 4)\n\
         u07 = FormulaText(cb, false)\n\
         u08 = LaTeX({g, h} ⟂ {h, g})\n\
         u09 = FormulaText(2 (g ⟂ h), false, true)\n\
         u10 = FormulaText(2 a, false, true)\n\
         u11 = Text(2 a, false)\n\
         u12 = Text(a b, false)\n\
         u13 = Text(a * 2, false)\n\
         u14 = Text(2π, false)\n\
         u15 = Text(π a, false)\n\
         u17 = Text(-a (b + c), false)\n\
         u18 = Text(2 sqrt(a), false)\n\
         u19 = Text(a abs(a), false)\n\
         u20 = FormulaText(a 2, false, true)\n\
",
    )
    .unwrap();
    let text = |c: &Construction, label: &str| {
        let id = c
            .id(label)
            .unwrap_or_else(|| panic!("{label} does not exist"));
        c.text(id)
            .unwrap_or_else(|| panic!("{label} has no text"))
            .to_owned()
    };
    for (label, want) in [
        ("t01", "g ⟂ h ⟂ k"),
        ("t02", "g ∥ k ⟂ h"),
        ("t03", "g ⟂ h ≠ k ⟂ h"),
        ("t04", "(¬(g ⟂ h)) ∧ g ∥ k"),
        ("t05", "1 - (g ⟂ h)"),
        ("t06", "(g ⟂ h)²"),
        ("t07", "g ∥ k ≟ true"),
        ("t08", "true ≟ g ∥ k"),
        ("t09", "(g ∥ k) + 1"),
        ("t10", "2 (g ∥ h)"),
        ("t11", "(g ∥ k) (h ⟂ g)"),
        ("t12", "-(g ∥ k)"),
        ("t13", "(g ∥ h) - 1"),
        ("t14", "(g ∥ k) ∈ {true}"),
        ("t15", "{g ∥ k} ∈ {{true}}"),
        ("t16", "{g ∥ k} ⊆ {true}"),
        ("t17", "g ∥ h → k ⟂ g"),
        ("t18", "g ∥ k ⊕ h ⟂ g"),
        ("t19", "g ∥ k ∧ h ⟂ g"),
        ("t20", "g ∥ h ∨ h ⟂ g"),
        ("t21", "¬(g ∥ h)"),
        ("t22", "¬(g ∥ k)"),
        ("t23", "g ∥ h"),
        ("t24", "g ⟂ h"),
        ("t25", "Ray(A, B) ∥ s"),
        ("t26", "g ∥ Line(A, E)"),
        ("t27", "If(a > 0, g, h) ∥ g"),
        ("t28", "xAxis ⟂ yAxis"),
        ("t29", "{g, h} ∥ g"),
        ("t30", "u ⊗ v + 1"),
        ("t31", "1 + u ⊗ v"),
        ("t32", "(u ⊗ v) a"),
        ("t33", "u ⊗ a v"),
        ("t34", "u ⊗ (v + (0, 1))"),
        ("t35", "(u + v) ⊗ v"),
        ("t36", "2u ⊗ v"),
        ("t37", "-u ⊗ v"),
        ("t38", "u ⊗ -v"),
        ("t39", "(u ⊗ v)²"),
        ("t40", "(u ⊗ v) (0, 1)"),
        ("t41", "u ⊗ v ≟ -2"),
        ("t42", "u ⊗ v < -1"),
        ("t43", "¬(u ⊗ v < -1)"),
        ("t44", "u ⊗ v ∈ {-2}"),
        ("t45", "u ⊗ v / 2"),
        ("t46", "u ⊗ v / 2"),
        ("t47", "(u ⊗ v) (v ⊗ u)"),
        ("t48", "u ⊗ v - 1"),
        ("t49", "If(a > 1, u, v) ⊗ v"),
        ("t50", "u ⊗ If(a > 1, u, v)"),
        ("t51", "{u ⊗ v, 2}"),
        ("t52", "(u ⊗ v) (v ⊗ u) + 1"),
        ("u01", r"g \perp h \perp k"),
        ("u02", r"g \parallel k \perp h"),
        (
            "u03",
            r"\left(g \perp h \right) \neq \left(g \parallel h \right)",
        ),
        ("u04", r"g \parallel k \questeq  true"),
        ("u05", r"u \otimes v + 1"),
        ("u06", r"u \otimes a \; v"),
        ("u07", r"\left(1,\;2 \right) \otimes \left(3,\;4 \right)"),
        ("u08", r"\left\{1,\;1\right\}"),
        ("u09", r"2 \; \left(g \perp h \right)"),
        // products as `multiplyString` prints them
        ("u10", r"2 \; a"),
        ("u11", "2a"),
        ("u12", "a b"),
        ("u13", "a * 2"),
        ("u14", "2π"),
        ("u15", "π a"),
        ("u17", "-a (b + c)"),
        ("u18", "2sqrt(a)"),
        ("u19", "a abs(a)"),
        ("u20", r"a \cdot 2"),
    ] {
        assert_eq!(text(&c, label), want, "{label}");
    }
    // the text of a chain or of `⊗` as an operand of what binds looser
    // keeps its brackets, and reads back as the same expression
    for source in [
        "g ∥ h ⟂ k",
        "(g ∥ h ⟂ k) ∈ {true}",
        "¬(g ∥ h ⟂ k)",
        "(g ∥ h ⟂ k) + 1",
        "-(g ∥ h ⟂ k)",
        "(g ∥ h ⟂ k) (h ⟂ g)",
        "true == g ∥ k",
        "g ∥ k == true",
        "{g ∥ k} ⊆ {true}",
        "(g ∥ k) (h ⟂ g)",
        "2 (g ∥ h)",
        "g ⟂ h ∥ k",
        "u ⊗ v + 1",
        "1 + u ⊗ v",
        "(u ⊗ v) a",
        "u ⊗ v / 2",
        "(u ⊗ v) w",
        "2 u ⊗ v",
        "-u ⊗ v",
        "u ⊗ -v",
        "(u ⊗ v)^2",
        "u ⊗ v == -2",
        "¬(u ⊗ v < -1)",
        "u ⊗ v ∈ {-2}",
        "(u + v) ⊗ v",
        "u ⊗ (v + w)",
        "(u ⊗ v) (v ⊗ u)",
        "(u ⊗ v) (v ⊗ u) + 1",
        "If(a > 1, u, v) ⊗ v",
        "u ⊗ If(a > 1, u, v)",
        "{u ⊗ v, 2}",
        "a b + c",
        "a (b + c)",
        "(a + b) (c + a)",
        "2 a (b + c)",
        "a² (b + c)",
        "2 (u ⊗ v)",
    ] {
        let text = {
            exec(&mut c, &format!("tq = Text({source}, false)"))
                .unwrap_or_else(|e| panic!("{source} as text is refused: {e}"));
            c.text(c.id("tq").unwrap())
                .unwrap_or_else(|| panic!("{source} has no text"))
                .to_owned()
        };
        assert_ne!(text, "?", "{source}");
        exec(&mut c, &format!("q = {source}"))
            .unwrap_or_else(|e| panic!("{source} is refused: {e}"))
            .unwrap();
        exec(&mut c, &format!("r = {text}"))
            .unwrap_or_else(|e| panic!("{source} prints {text:?}, which does not read back: {e}"))
            .unwrap();
        assert_eq!(tree(&c, "q"), tree(&c, "r"), "{source} prints {text:?}");
        // the LaTeX form of the same expression, read back as well (a
        // fraction is LaTeX only)
        let latex = {
            exec(&mut c, &format!("tl = FormulaText({source}, false, true)"))
                .unwrap_or_else(|e| panic!("{source} as LaTeX is refused: {e}"));
            c.text(c.id("tl").unwrap())
                .unwrap_or_else(|| panic!("{source} has no LaTeX text"))
                .to_owned()
        };
        if latex.contains(r"\frac") {
            continue;
        }
        let plain = latex
            .replace(r"\left(", "(")
            .replace(" \\right)", ")")
            .replace(r"\left\{", "{")
            .replace(r"\right\}", "}")
            .replace(",\\;", ", ")
            .replace(" \\; ", " ")
            .replace(r"\otimes", "⊗")
            .replace(r"\parallel", "∥")
            .replace(r"\perp", "⟂")
            .replace(" \\in ", " ∈ ")
            .replace(" \\subseteq ", " ⊆ ")
            .replace("\\questeq ", "≟ ")
            .replace(" \\neq ", " ≠ ")
            .replace("\\neg ", "¬")
            .replace("\\cdot ", " * ")
            .replace("\\pi ", "π")
            .replace("^{2}", "²");
        exec(&mut c, &format!("rl = {plain}"))
            .unwrap_or_else(|e| panic!("{source} prints {latex:?}, read as {plain:?}: {e}"))
            .unwrap();
        assert_eq!(tree(&c, "q"), tree(&c, "rl"), "{source} prints {latex:?}");
    }
    // as in GeoGebra, `u ⊗ (a v)` prints `u ⊗ a v`, which reads as
    // `(u ⊗ a) v` and is refused
    exec(&mut c, "tq = Text(u ⊗ (a v), false)").unwrap();
    assert_eq!(c.text(c.id("tq").unwrap()), Some("u ⊗ a v"));
    assert!(exec(&mut c, "r = u ⊗ a v").is_err());
}

// The plain text of a function call reads back to an expression of the
// same value that prints the same text: `ℯ^(a + b)`, `sin²(a)`,
// `nroot(a,b)`, `(a!)!`, `b^Mod(a, b)`. `atan(a)` prints `tan⁻¹(a)`, as in
// GeoGebra, which reads as the inverse in degrees.
#[test]
fn function_texts_read_back() {
    let mut c = load("a = 3\nb = 5\nA = (3, 4)\n").unwrap();
    for source in [
        "sin(a)",
        "sin(a)^2",
        "sin(a)^(-1)",
        "sin(sin(a))",
        "exp(a)",
        "exp(a + b)",
        "exp(a^b)",
        "exp(exp(a))",
        "2 exp(a)",
        "cosh(a)^2",
        "nroot(a, b)",
        "nroot(a, b)^2",
        "log(b, a)",
        "round(a, 2)",
        "atan2(a, b)",
        "nCr(b, a)",
        "(a + b)!",
        "(a!)!",
        "sin(a)!",
        "cbrt(a)^2",
        "b^sin(a)",
        "2 sin(a)",
        "sin(a) b",
        "x(A)",
        "x(A)^2",
        "lg(a)",
        "ld(a)",
        "ln(a)",
        "Mod(a, b)",
        "abs(a)",
        "abs(a)^2",
        "sgn(a)",
        "floor(a)",
        "ceil(a)",
        "gamma(a)",
        "a + sin(a)",
        "sin(a) / b",
        "b^Mod(a, b)",
    ] {
        exec(&mut c, &format!("tq = Text({source}, false)"))
            .unwrap_or_else(|e| panic!("{source} as text is refused: {e}"))
            .unwrap();
        let text = c
            .text(c.id("tq").unwrap())
            .unwrap_or_else(|| panic!("{source} has no text"))
            .to_owned();
        exec(&mut c, &format!("q = {source}")).unwrap().unwrap();
        exec(&mut c, &format!("r = {text}"))
            .unwrap_or_else(|e| panic!("{source} prints {text:?}, which does not read back: {e}"))
            .unwrap();
        exec(&mut c, "tr = Text(r, false)").unwrap().unwrap();
        assert_eq!(
            c.text(c.id("tr").unwrap()),
            Some(text.as_str()),
            "{source} prints {text:?}"
        );
        assert_eq!(
            c.value(c.id("q").unwrap()),
            c.value(c.id("r").unwrap()),
            "{source} prints {text:?}"
        );
    }
    // `atan(a)` prints `tan⁻¹(a)`, which reads as the inverse in degrees:
    // an angle of the same value, as in GeoGebra
    let (q, s) = (
        exec(&mut c, "q = atan(a)").unwrap().unwrap(),
        exec(&mut c, "s = tan⁻¹(a)").unwrap().unwrap(),
    );
    assert_eq!(c.kind(q), crate::Kind::Number);
    assert_eq!(c.kind(s), crate::Kind::Angle);
    assert_eq!(c.value(q), c.value(s));
    exec(&mut c, "tr = Text(s, false)").unwrap();
    assert_eq!(c.text(c.id("tr").unwrap()), Some("tan⁻¹(a)"));
}

#[test]
fn a_text_to_a_number_repeats_the_text() {
    let mut c = load(
        "n = 3\n\
         ta = \"ab\"^n\n\
         tb = \"ab\"^0\n\
         tc = \"ab\"^(-1)\n\
         td = \"ab\"^2.7\n\
         te = \"ab\"^(1/0)\n",
    )
    .unwrap();
    let text = |c: &Construction, label: &str| c.text(c.id(label).unwrap()).map(str::to_owned);
    assert_eq!(text(&c, "ta").as_deref(), Some("ababab"));
    assert_eq!(text(&c, "tb").as_deref(), Some(""));
    assert_eq!(text(&c, "tc").as_deref(), Some(""));
    assert_eq!(text(&c, "td").as_deref(), Some("abab"));
    // more than a text may hold is undefined
    assert_eq!(text(&c, "te"), None);
    exec(&mut c, "n = 1").unwrap();
    assert_eq!(text(&c, "ta").as_deref(), Some("ab"));
    // a number to a text is no power
    assert!(exec(&mut c, "tf = 2^\"ab\"").is_err());
}

#[test]
fn closest_point_in_region_projects_and_follows_its_inputs() {
    let mut c = load(
        "A = (0, 0)\nr = 2\nc = Circle(A, r)\nP = (1, 0)\n\
         Q = ClosestPointRegion(c, P)\nS = ClosestPointRegion(P, c)\n\
         T = ClosestPointRegion(x^2+y^2=1, (1, 1))",
    )
    .unwrap();
    let [p, q, s, t] = ["P", "Q", "S", "T"].map(|name| c.id(name).unwrap());
    assert_eq!(c.point(q), Some((1.0, 0.0)));
    assert_eq!(c.point(s), c.point(q));
    let (x, y) = c.point(t).unwrap();
    assert!((x - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
    assert!((y - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
    assert!(!c.is_movable(q));
    c.move_point(p, 4.0, 0.0).unwrap();
    assert_eq!(c.point(q), Some((2.0, 0.0)));
    assert_eq!(c.point(s), c.point(q));
    c.set_number(c.id("r").unwrap(), -1.0).unwrap();
    assert_eq!(c.point(q), None);
    assert_eq!(c.point(s), None);
}

#[test]
fn parse_to_number_of_a_text_follows_the_text() {
    let mut c = load(
        "a = 5\n\
         txt = \"6\"\n\
         n = ParseToNumber(txt)\n\
         m = ParseToNumber(\"/\")\n\
         k = ParseToNumber(\"a + 1\")\n\
         g = ParseToNumber(\"GeoGebra\")\n",
    )
    .unwrap();
    let undefined = |c: &Construction, label: &str| {
        matches!(c.value(c.id(label).unwrap()), Value::Undefined)
            || matches!(c.value(c.id(label).unwrap()), Value::Number(v) if v.is_nan())
    };
    assert_eq!(num(&c, "n"), 6.0);
    assert!(undefined(&c, "m"));
    assert_eq!(num(&c, "k"), 6.0);
    assert!(undefined(&c, "g"));
    exec(&mut c, "txt = \"2 * 7\"").unwrap();
    assert_eq!(num(&c, "n"), 14.0);
    // the second argument of the script command is no number
    assert!(exec(&mut c, "p = ParseToNumber(a, txt)").is_err());
    // a text that parses itself is parsed only so deep, and is undefined
    exec(&mut c, "self = \"ParseToNumber(self)\"").unwrap();
    exec(&mut c, "q = ParseToNumber(self)").unwrap();
    exec(&mut c, "u = \"ParseToNumber(v)\"").unwrap();
    exec(&mut c, "v = \"ParseToNumber(u)\"").unwrap();
    exec(&mut c, "r = ParseToNumber(u)").unwrap();
    exec(&mut c, "q2 = ParseToNumber(\"ParseToNumber(\\\"1\\\")\")").unwrap();
    assert!(undefined(&c, "q"));
    assert!(undefined(&c, "r"));
    assert_eq!(num(&c, "q2"), 1.0);
}

#[test]
fn parse_to_number_charges_the_evaluations_of_a_text_with_many_branches() {
    // Four calls per level and eight levels of nesting: 65536 parses, each
    // of which used to start an evaluation that charged nothing.
    let calls = "ParseToNumber(u)+".repeat(3) + "ParseToNumber(u)";
    let mut c = Construction::new();
    exec(&mut c, &format!("u = \"{calls}\"")).unwrap();
    let before = super::work_done();
    exec(&mut c, "r = ParseToNumber(u)").unwrap();
    let work = super::work_done() - before;
    // Each of the 65536 nested parses charges its evaluation; before they
    // shared the allowance the whole cascade charged 71 units.
    assert!(work > 10_000, "the nested parses charged only {work}");
    assert!(
        work <= super::MAX_EVALUATION_WORK + super::MAX_OVERRUN,
        "{work}"
    );
}

#[test]
fn a_saved_point_on_a_list_takes_the_index_of_its_element() {
    // `AlgoPointOnPath.compute` after the saved coordinates rounds the
    // parameter that `GeoList.pointChanged` gave (index + 1e-8)
    let c = load(
        "A = (1, 2)\nB = (4, -1)\nC = (-3, 4)\nL = {A, B, C}\n\
         P = $pointOnPath(L, -3, 4)\np = PathParameter(P)\n\
         Q = Point(L)\nq = PathParameter(Q)\n",
    )
    .unwrap();
    assert_eq!(c.point(c.id("P").unwrap()), Some((-3.0, 4.0)));
    assert_eq!(num(&c, "p"), 2.0 / 3.0);
    // a new point keeps the parameter of its placement at (0, 0)
    assert_eq!(c.point(c.id("Q").unwrap()), Some((1.0, 2.0)));
    assert_eq!(num(&c, "q"), crate::tol::STANDARD_PRECISION / 3.0);
}

#[test]
fn function_operands_are_read_at_the_variables() {
    let mut c = load("a = 1\nf(x) = x + a\ng(x, y) = x y\n").unwrap();
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    // `f + 1` and `f + x` inline the body (`FunctionExpander`)
    exec(&mut c, "b = f + 1").unwrap();
    assert_eq!(c.kind(id(&c, "b")), Kind::Function);
    assert_eq!(c.function_value(id(&c, "b"), 2.0), Some(4.0));
    exec(&mut c, "h = f + x").unwrap();
    assert_eq!(c.function_value(id(&c, "h"), 2.0), Some(5.0));
    // `x + y` and `g + y` are functions of two variables
    exec(&mut c, "p = x + y").unwrap();
    assert_eq!(c.kind(id(&c, "p")), Kind::FunctionNVar);
    assert_eq!(c.function_value_xy(id(&c, "p"), 2.0, 3.0), Some(5.0));
    exec(&mut c, "q = g + y").unwrap();
    assert_eq!(c.kind(id(&c, "q")), Kind::FunctionNVar);
    assert_eq!(c.function_value_xy(id(&c, "q"), 2.0, 3.0), Some(9.0));
    // a function of `x` alone does not take `y`
    let before = c.len();
    assert!(exec(&mut c, "r = f + y").is_err());
    assert!(exec(&mut c, "r = y + f").is_err());
    assert_eq!(c.len(), before);
    // a text joined with a function shows its definition
    exec(&mut c, "s = \"\" + f").unwrap();
    assert_eq!(c.text(id(&c, "s")), Some("x + 1"));
    // `x y` written as the argument of a command stays a number expression
    exec(&mut c, "n = Iteration(x y, x, {2}, 1)").ok();
    if let Some(n) = c.id("n") {
        assert_ne!(c.kind(n), Kind::FunctionNVar);
    }
}

#[test]
fn a_two_variable_function_with_a_list_is_refused() {
    let mut c = load("").unwrap();
    let before = c.len();
    assert!(exec(&mut c, "s = {x, y}").is_err());
    assert_eq!(c.len(), before);
    // Sum and Product fold a list of expressions (`CmdSum`)
    exec(&mut c, "s = Sum({x, y})").unwrap();
    assert_eq!(c.kind(c.id("s").unwrap()), Kind::FunctionNVar);
}

#[test]
fn functions_compare_by_their_values() {
    let c = load(
        "f(x) = x^3\ng(x) = -x^3\na = f == g\nb = f != g\nc = f == -g\nd = f != -g\n\
         p(x) = 3x + 2\nq(x) = 1\nl: y = 3x + 2\nm: y = 1\n\
         e = l == p\nh = m == q\ni = l == q\nj = p == l",
    )
    .unwrap();
    for (label, expected) in [
        ("a", false),
        ("b", true),
        ("c", true),
        ("d", false),
        ("e", true),
        ("h", true),
        ("i", false),
        ("j", true),
    ] {
        assert_eq!(
            c.value(c.id(label).unwrap()),
            Value::Bool(expected),
            "{label}"
        );
    }
}

#[test]
fn mixed_numbers_and_recurring_decimals_are_literals() {
    let c = load(
        "a = 2 \u{2064}3 / 4 * 3\nb = 2 * 2\u{2064}3 / 4\nd = 2.5 / 2\u{2064}1 / 2\n\
         e = 1.23\u{305}4\u{305}\nf = 1.3\u{305} / 0.5\ng = 1.0\u{305}",
    )
    .unwrap();
    assert_eq!(num(&c, "a"), 8.25);
    assert_eq!(num(&c, "b"), 5.5);
    assert_eq!(num(&c, "d"), 1.0);
    assert_eq!(num(&c, "e"), 1222.0 / 990.0);
    assert_eq!(num(&c, "f"), 12.0 / 9.0 / 0.5);
    assert_eq!(num(&c, "g"), 1.0);
    let mut c = load("").unwrap();
    // an improper or negative fraction, or a whole number missing
    for bad in [
        "h = 2\u{2064}5/4",
        "h = 2\u{2064}3",
        "h = 2.5\u{2064}1/2",
        "h = 1\u{305}",
    ] {
        assert!(exec(&mut c, bad).is_err(), "{bad}");
    }
}

#[test]
fn primes_name_derivatives() {
    let mut c = load("f(x) = x^2\ng = f\nh = f'(3)\nk = f''(3)\n").unwrap();
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    assert_eq!(c.kind(id(&c, "g")), Kind::Function);
    assert_eq!(c.function_value(id(&c, "g"), 3.0), Some(9.0));
    assert_eq!(num(&c, "h"), 6.0);
    assert_eq!(num(&c, "k"), 2.0);
    // `f'` names the derivative until an object takes the name
    exec(&mut c, "f'(x) = f'").unwrap();
    assert_eq!(c.function_value(id(&c, "f'"), 2.0), Some(4.0));
    exec(&mut c, "m = f'(5)").unwrap();
    assert_eq!(num(&c, "m"), 10.0);
    // a conic `y = f(x)` differentiates its right side
    let mut c = load("p: y = x^2").unwrap();
    exec(&mut c, "q = p'(2)").unwrap();
    assert_eq!(num(&c, "q"), 4.0);
    // no helper stays behind a line that fails
    let before = c.len();
    assert!(exec(&mut c, "r = p''(2) + (1, 2, 3)").is_err());
    assert_eq!(c.len(), before);
    // a prime after a name that is no function stays unknown
    assert!(exec(&mut c, "s = A'").is_err());
}

#[test]
fn x_of_an_expression_in_x_is_a_product() {
    let c = load("a = x(x + 1)\nb = x(x + 1)^2\nA = (3, 4)\nd = x(A)").unwrap();
    let id = |l: &str| c.id(l).unwrap();
    assert_eq!(c.function_value(id("a"), 2.0), Some(6.0));
    assert_eq!(c.function_value(id("b"), 2.0), Some(18.0));
    assert_eq!(num(&c, "d"), 3.0);
    let mut c = load("").unwrap();
    assert!(exec(&mut c, "e = x(3)").is_err());
}

#[test]
fn random_draws_once_from_the_seeded_generator() {
    let mut c = load("").unwrap();
    c.set_random_seed(42);
    exec(&mut c, "a = random()").unwrap();
    // `new Random(42).nextDouble()`
    assert_eq!(num(&c, "a"), 0.7275636800328681);
    exec(&mut c, "b = a + 1").unwrap();
    assert_eq!(num(&c, "a"), 0.7275636800328681);
    exec(&mut c, "d = 2 random() + random()").unwrap();
    assert!((0.0..3.0).contains(&num(&c, "d")));
}

#[test]
fn random_in_a_sequence_draws_for_each_element() {
    let mut c = load("").unwrap();
    c.set_random_seed(42);
    // `random()` is a hidden random number of the sequence's expression,
    // drawn again for each element (`AlgoElement.updateUnlabeledRandomGeos`)
    exec(&mut c, "n = Length(Unique(Sequence(random(), t, 1, 10)))").unwrap();
    assert_eq!(num(&c, "n"), 10.0);
    exec(&mut c, "a = random()").unwrap();
    let before = num(&c, "a");
    // `UpdateConstruction` draws it again (`updateConstruction(true)`)
    assert!(c.redraw_random_numbers());
    assert_ne!(num(&c, "a"), before);
}

#[test]
fn an_element_of_a_list_of_functions_takes_the_next_indexes_as_arguments() {
    let mut c = load("l = {x, 2 * x}\nm = {x + y, x * y}\n").unwrap();
    // `handleElementOf`: the function the first index picks, at the others
    exec(&mut c, "a = l(2, 7)").unwrap();
    assert_eq!(num(&c, "a"), 14.0);
    exec(&mut c, "b = l(3, 7)").unwrap();
    assert_eq!(c.value(c.id("b").unwrap()), Value::Undefined);
    exec(&mut c, "d = m(2, 3, 4)").unwrap();
    assert_eq!(num(&c, "d"), 12.0);
    let list = c.elements(c.id("m").unwrap()).unwrap();
    let element = list.object_at(0).unwrap();
    assert_eq!(c.kind(element), Kind::FunctionNVar);
    assert_eq!(c.function_value_xy(element, 1.0, 2.0), Some(3.0));
}

#[test]
fn a_condition_after_a_comma_is_a_short_if() {
    let mut c = load("f = 3, 5 > x\ng(x) = x^2, x > 0, x < 4\na = 2\n").unwrap();
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    assert_eq!(c.function_value(id(&c, "f"), 2.0), Some(3.0));
    assert!(c.function_value(id(&c, "f"), 8.0).is_none_or(f64::is_nan));
    assert_eq!(c.function_value(id(&c, "g"), 3.0), Some(9.0));
    assert!(c.function_value(id(&c, "g"), -1.0).is_none_or(f64::is_nan));
    assert!(c.function_value(id(&c, "g"), 5.0).is_none_or(f64::is_nan));
    exec(&mut c, "b = 7, a > 1").unwrap();
    assert_eq!(num(&c, "b"), 7.0);
    exec(&mut c, "d = 7, a < 1").unwrap();
    assert_eq!(c.value(id(&c, "d")), Value::Undefined);
    // a condition must be a boolean
    assert!(exec(&mut c, "e = 7, 2").is_err());
}

#[test]
fn a_list_of_expressions_in_x_is_a_list_of_functions() {
    let mut c = load("f(x) = x^2\nl = {x, 2 * x, 3 * x + 1}\nm = {f, sin(x)}\n").unwrap();
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    assert_eq!(c.kind(id(&c, "l")), Kind::List);
    assert_eq!(c.kind(id(&c, "m")), Kind::List);
    exec(&mut c, "g = l(2)").unwrap();
    assert_eq!(c.kind(id(&c, "g")), Kind::Function);
    assert_eq!(c.function_value(id(&c, "g"), 7.0), Some(14.0));
    exec(&mut c, "h = Element(m, 1)").unwrap();
    assert_eq!(c.function_value(id(&c, "h"), 3.0), Some(9.0));
    // a list that is not all functions keeps its own rules
    let before = c.len();
    assert!(exec(&mut c, "k = {(1, 2), x}").is_err());
    assert_eq!(c.len(), before);
}

#[test]
fn the_polynomial_of_a_function_of_two_variables_orders_its_terms() {
    use crate::kernel::text::ValueTemplate;
    let mut c = load("").unwrap();
    let text = |c: &Construction, label: &str| {
        c.template_value_string(c.id(label).unwrap(), ValueTemplate::Xml)
            .unwrap_or_default()
    };
    // AlgoPolynomialFromFunctionNVar: by total degree, then by the power of x
    for (input, expected) in [
        (
            "a = Polynomial(y^2 + (x + y)^2)",
            "x^(2) + (2 * (x * y)) + (2 * y^(2))",
        ),
        ("b = Polynomial(-y + 1 + x)", "x - y + 1"),
        ("d = Polynomial(-x + y - 1)", "(-x) + y - 1"),
        ("e = Polynomial(x + 1 - x y)", "((-x) * y) + x + 1"),
        ("g = Polynomial(0x + 0y - 1)", "-1"),
        (
            "h = Polynomial(x^2 y^2 + x^3 + x^2 y + y^3 + x*y + 1)",
            "(x^(2) * y^(2)) + x^(3) + (x^(2) * y) + y^(3) + (x * y) + 1",
        ),
    ] {
        exec(&mut c, input).unwrap();
        assert_eq!(text(&c, &input[..1]), expected, "{input}");
    }
    assert_eq!(
        c.function_value_xy(c.id("a").unwrap(), 1.0, 2.0),
        Some(13.0)
    );
    // a function that is no polynomial leaves the result undefined
    exec(&mut c, "k = Polynomial(sin(x) + y)").unwrap();
    assert!(!c.value(c.id("k").unwrap()).is_defined());
    assert_eq!(text(&c, "k"), "?");
    // the one-variable tree prints the same way
    exec(&mut c, "p = Polynomial((x + 1)^2)").unwrap();
    assert_eq!(text(&c, "p"), "x^(2) + (2 * x) + 1");
}

#[test]
fn a_copy_of_a_function_of_two_variables_follows_its_list() {
    let mut c = load("m = {x y, x + y}\nf = Element(m, 1)\nq(x, y) = x - y\n").unwrap();
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    assert_eq!(c.kind(id(&c, "f")), Kind::FunctionNVar);
    assert_eq!(c.function_value_xy(id(&c, "f"), 2.0, 3.0), Some(6.0));
    // `f(A)`: the function at the coordinates of the point
    exec(&mut c, "a = q((5, 1))").unwrap();
    assert_eq!(num(&c, "a"), 4.0);
    exec(&mut c, "b = f((2, 4))").unwrap();
    assert_eq!(num(&c, "b"), 8.0);
    exec(&mut c, "m = {x - y}").unwrap();
    assert_eq!(c.function_value_xy(id(&c, "f"), 5.0, 1.0), Some(4.0));
    assert_eq!(num(&c, "b"), -2.0);
    exec(&mut c, "m = {}\n").unwrap();
    assert!(!c.value(id(&c, "f")).is_defined());
    assert!(!c.value(id(&c, "b")).is_defined());
    exec(&mut c, "m = {x - y}").unwrap();
    assert_eq!(num(&c, "b"), -2.0);
    // past the end of the list the copy is undefined, and so its values
    exec(&mut c, "g = Element(m, 2)").unwrap();
    assert!(!c.value(id(&c, "g")).is_defined());
    exec(&mut c, "d = g(1, 1)").unwrap();
    assert!(!c.value(id(&c, "d")).is_defined());
}

#[test]
fn a_symbolic_predicate_reads_a_function_copied_from_a_literal_list() {
    let mut c = load("a = IsFactored(Element({x^3 - 3x}, 2))\n").unwrap();
    assert_eq!(c.value(c.id("a").unwrap()), Value::Undefined);
    exec(&mut c, "b = IsFactored(Element({x^3 - 3x}, 1))").unwrap();
    assert_eq!(c.value(c.id("b").unwrap()), Value::Bool(false));
}

#[test]
fn a_point_on_a_function_keeps_an_infinite_value() {
    // `GeoFunction.pathChanged` puts the infinite value in as y and
    // `GeoPoint.setCoords` keeps the point defined
    let mut c = load("v = 2\nf(x) = 3 + x - (x + 1)^2 / v\nA = Point(f)").unwrap();
    let a = c.id("A").unwrap();
    let Value::Point { x, .. } = c.value(a) else {
        panic!("A is undefined")
    };
    exec(&mut c, "v = 0").unwrap();
    assert_eq!(
        c.value(a),
        Value::Point {
            x,
            y: f64::NEG_INFINITY
        }
    );
    exec(&mut c, "v = 1").unwrap();
    assert_eq!(
        c.value(a),
        Value::Point {
            x,
            y: 3.0 + x - (x + 1.0).powi(2)
        }
    );
}

#[test]
fn list_paths_project_onto_copied_polygons_and_graphs() {
    let mut c = load(
        "A = (0, 0)\np = Polygon(A, (4, 0), (0, 4))\n\
         polygons = Sequence(p, j, 1, 1)\n\
         P = Point(polygons, 0.125)\n\
         Q = ClosestPoint(polygons, (2, -1))\n\
         d = Distance((2, -1), polygons)\n\
         graph(x) = x\n\
         graphs = Sequence(graph, j, 1, 1)\n\
         R = Point(graphs, 0.5)\n\
         S = ClosestPoint(graphs, (2, 0))",
    )
    .unwrap();
    for (name, x, y) in [
        ("P", 1.5, 0.0),
        ("Q", 2.0, 0.0),
        ("R", 3.7, 3.7),
        ("S", 1.0, 1.0),
    ] {
        let actual = c.point(c.id(name).unwrap()).unwrap();
        assert!(
            (actual.0 - x).abs() < 1e-12 && (actual.1 - y).abs() < 1e-12,
            "{name}: {actual:?}"
        );
    }
    assert_eq!(c.value(c.id("d").unwrap()), Value::Number(1.0));

    let polygon = c.id("p").unwrap();
    let area = c.value(polygon);
    c.move_point(c.id("A").unwrap(), -1.0, 1.0).unwrap();
    assert_eq!(c.value(polygon), area);
    assert_eq!(c.point(c.id("P").unwrap()), Some((0.875, 0.625)));
}

#[test]
fn points_at_path_ends_keep_their_coordinates_and_parameter() {
    let c = load("g: y = x\nP = Point(g, 1)\nu = PathParameter(P)\nh = Line(P, (2, 0))").unwrap();
    assert!(matches!(
        c.stored_value(c.id("P").unwrap()),
        Value::HomogeneousPoint { z: 0.0, .. }
    ));
    assert_eq!(c.number(c.id("u").unwrap()), Some(1.0));
    let (_, b, z) = c.raw_carrier(c.id("h").unwrap()).unwrap();
    assert_eq!(z / b, 2.0);
}

#[test]
fn presentation_expressions_keep_numeric_list_aggregates() {
    let c = load("l = {1, 2, 3, 4}").unwrap();
    let read =
        |source| crate::expr::numeric_style_value(&c, source, crate::expr::MAX_PRESENTATION_WORK);
    for (source, want) in [
        ("Sum(l)", 10.0),
        ("Length(l)", 4.0),
        ("Mean(l)", 2.5),
        ("Product(l)", 24.0),
        ("Min(l)", 1.0),
        ("Max(l)", 4.0),
        ("Median(l)", 2.5),
        // arithmetic over an aggregate
        ("Max(l) - Min(l)", 3.0),
    ] {
        assert_eq!(read(source), Some(want), "{source}");
    }
    // A numeric member is also a valid channel. A list is not.
    assert_eq!(read("Element(l, 1)"), Some(1.0));
    assert_eq!(read("Reverse(l)"), None);
}
