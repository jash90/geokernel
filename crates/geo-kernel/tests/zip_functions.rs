//! `Zip` of a list of functions: its variable is a function, and `f(a)`
//! applies it (`CommandsTest.zipReloadTest`).

use geo_kernel::expr::Element;
use geo_kernel::{script, Construction, Kind, Value};

/// The list `label` as its elements' kinds and values.
fn elements(c: &Construction, label: &str) -> Vec<(Kind, Value)> {
    let list = c.elements(c.id(label).unwrap()).unwrap();
    (0..list.len())
        .map(|k| match list.get(k).unwrap() {
            Element::Value(kind, value) => (kind, value),
            _ => panic!("a nested element"),
        })
        .collect()
}

/// The elements of the number list `label`.
fn numbers(c: &Construction, label: &str) -> Vec<f64> {
    elements(c, label)
        .into_iter()
        .map(|(kind, value)| match (kind, value) {
            (Kind::Number, Value::Number(v)) => v,
            other => panic!("not a number: {other:?}"),
        })
        .collect()
}

#[test]
fn a_zip_variable_applies_the_function_of_its_list() {
    let c = script::load("list1 = Zip[f(1), f, {x, x+1}]").unwrap();
    assert_eq!(numbers(&c, "list1"), [1.0, 2.0]);
}

#[test]
fn the_argument_of_an_applied_function_is_read() {
    let c = script::load(
        "a = Zip[f(2), f, {x, x+1}]\n\
         b = Zip[f(-1), f, {x^2, x^3}]\n\
         d = Zip[f((3, 4)), f, {x, x+1}]",
    )
    .unwrap();
    assert_eq!(numbers(&c, "a"), [2.0, 3.0]);
    assert_eq!(numbers(&c, "b"), [1.0, -1.0]);
    // a point argument gives its first coordinate
    assert_eq!(numbers(&c, "d"), [3.0, 4.0]);
}

#[test]
fn a_function_of_one_variable_takes_the_first_argument() {
    let c = script::load("l = Zip[f(1, 2), f, {x, x+1}]").unwrap();
    assert_eq!(numbers(&c, "l"), [1.0, 2.0]);
}

#[test]
fn a_function_of_two_variables_reads_both_arguments() {
    let c = script::load("l = Zip[f(1, 2), f, {x+y, y+x+1}]").unwrap();
    assert_eq!(numbers(&c, "l"), [3.0, 4.0]);
}

#[test]
fn a_function_of_two_variables_needs_both_arguments() {
    let c = script::load("l = Zip[f(1), f, {x+y, x-y}]").unwrap();
    assert_eq!(
        elements(&c, "l"),
        [
            (Kind::Number, Value::Undefined),
            (Kind::Number, Value::Undefined)
        ]
    );
}

#[test]
fn a_named_list_of_functions_is_applied() {
    let mut c = script::load("n = 1\nl = {x, x + n}\nresult = Zip[f(1), f, l]").unwrap();
    assert_eq!(numbers(&c, "result"), [1.0, 2.0]);
    c.set_number(c.id("n").unwrap(), 4.0).unwrap();
    assert_eq!(numbers(&c, "result"), [1.0, 5.0]);
}

#[test]
fn a_live_change_updates_the_applied_functions() {
    let mut c = script::load("n = 2\nresult = Zip[f(1), f, {x, x + n}]").unwrap();
    assert_eq!(numbers(&c, "result"), [1.0, 3.0]);
    c.set_number(c.id("n").unwrap(), 5.0).unwrap();
    assert_eq!(numbers(&c, "result"), [1.0, 6.0]);
}

#[test]
fn a_numeric_zip_variable_still_multiplies() {
    let c = script::load("l = Zip[k(2), k, {3, 4}]").unwrap();
    assert_eq!(numbers(&c, "l"), [6.0, 8.0]);
}

#[test]
fn other_zip_lists_keep_their_behavior() {
    let c = script::load(
        "a = Zip[k^2, k, {1, 2, 3}]\n\
         b = Zip[u + w, u, {1, 2, 3}, w, {4, 5}]",
    )
    .unwrap();
    assert_eq!(numbers(&c, "a"), [1.0, 4.0, 9.0]);
    assert_eq!(numbers(&c, "b"), [5.0, 7.0]);
}

#[test]
fn applying_functions_is_charged_to_the_evaluation() {
    let before = geo_kernel::expr::work_done();
    let c = script::load("result = Zip(f(1), f, {Sum(k*x^k, k, 1, 300), Sum(k*x^k, k, 1, 300)})")
        .unwrap();
    let used = geo_kernel::expr::work_done() - before;
    // the two samples of a 300-term sum cannot have run for free
    assert!(used >= 600, "work {used}");
    assert!(
        used <= 2 * geo_kernel::expr::MAX_EVALUATION_WORK,
        "work {used}"
    );
    assert_eq!(numbers(&c, "result"), [45150.0, 45150.0]);
}

#[test]
fn a_zip_variable_samples_the_curve_of_its_list_as_a_point() {
    // CommandsTest.zipReloadTest, line 434.
    let c = script::load("list3=Zip[f(1),f,{Curve(p,p+1,p,0,2)}]").unwrap();
    assert_eq!(
        elements(&c, "list3"),
        [(Kind::Point, Value::Point { x: 1.0, y: 2.0 })]
    );
    let source = c.construction_source(c.id("list3").unwrap()).unwrap();
    assert!(source.contains("Curve(") && !source.contains('\0'));
}

#[test]
fn zipped_curves_keep_their_own_parameters_and_live_inputs() {
    let mut c = script::load(
        "n = 2\np = 17\ng = Curve(t, n*t, t, 0, 4)\nL = {g}\n\
         a = Zip(h(3), h, L)\n\
         b = Zip(h(k), h, {g, CurveCartesian(p^2,p+n,p,0,4)}, k, {3,2})",
    )
    .unwrap();
    for n in [2.0, 5.0] {
        if n == 5.0 {
            c.set_number(c.id("n").unwrap(), n).unwrap();
        }
        let first = (Kind::Point, Value::Point { x: 3.0, y: 3.0 * n });
        assert_eq!(elements(&c, "a"), [first]);
        assert_eq!(
            elements(&c, "b"),
            [first, (Kind::Point, Value::Point { x: 4.0, y: 2.0 + n })]
        );
    }
}

#[test]
fn invalid_zip_curve_arguments_leave_no_helpers() {
    let mut c = script::load("A = (1, 2)").unwrap();
    let before = c.len();
    for line in [
        "a = Zip(f(1,2), f, {Curve(t,t,t,0,2)})",
        "b = Zip(f(1), f, {Curve(t,t,t,0,2),Curve(t,t,t,0,A)})",
    ] {
        assert!(script::exec(&mut c, line).is_err());
        assert_eq!(c.len(), before);
    }
}
