//! Functions of one variable that is not `x`. The recordings of the group
//! `functionvariable` hold the reference's side.

use geo_kernel::{script, Construction, Id, Kind, Value};

fn construction(lines: &[&str]) -> Construction {
    let mut c = Construction::new();
    for line in lines {
        exec(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    c
}

fn exec(c: &mut Construction, line: &str) -> Result<(), String> {
    script::exec(c, line).map(|_| ())
}

fn id(c: &Construction, label: &str) -> Id {
    c.id(label).unwrap_or_else(|| panic!("no `{label}`"))
}

fn number(c: &Construction, label: &str) -> f64 {
    match c.value(id(c, label)) {
        Value::Number(value) => value,
        other => panic!("{label}: {other:?}"),
    }
}

fn text(c: &Construction, label: &str) -> String {
    c.text(id(c, label)).expect("a text").to_string()
}

#[test]
fn the_variable_is_kept_by_the_texts_and_the_formula() {
    let mut c = construction(&[
        "f(t) = t^2 - 2t",
        "v = Text(f)",
        "d = Text(f, false)",
        "a = f(3)",
    ]);
    assert_eq!(number(&c, "a"), 3.0);
    assert_eq!(text(&c, "v"), "t² - 2t");
    assert_eq!(text(&c, "d"), "t² - 2t");
    let f = id(&c, "f");
    assert_eq!(c.function_variable(f), Some("t"));
    assert_eq!(
        c.algebra_formula(f).as_deref(),
        Some("f\\left(t\\right) = t^{2} - 2 \\; t")
    );
    exec(&mut c, "f(u) = u + 1").unwrap();
    assert_eq!(c.function_variable(id(&c, "f")), Some("u"));
    assert_eq!(text(&c, "v"), "u + 1");
    assert_eq!(number(&c, "a"), 4.0);
}

#[test]
fn copies_and_derivatives_follow_the_variable_of_their_source() {
    let mut c = construction(&[
        "f(t) = t^3",
        "d = Derivative(f)",
        "l = If(true, f, f)",
        "g(x) = x",
    ]);
    for (label, variable) in [("d", "t"), ("l", "t"), ("g", "x")] {
        assert_eq!(c.function_variable(id(&c, label)), Some(variable));
    }
    exec(&mut c, "f(u) = u^2").unwrap();
    for (label, variable) in [("d", "u"), ("l", "u"), ("g", "x")] {
        assert_eq!(c.function_variable(id(&c, label)), Some(variable));
    }
}

#[test]
fn a_command_takes_only_the_variable_of_its_function() {
    let mut c = construction(&["f(t) = t^2", "g(x) = x^2"]);
    exec(&mut c, "a = Derivative(f, t)").unwrap();
    exec(&mut c, "b = Derivative(g, x)").unwrap();
    assert!(exec(&mut c, "d = Derivative(f, u)").is_err());
    assert!(exec(&mut c, "d = Derivative(f, x)").is_err());
    assert!(exec(&mut c, "d = Derivative(g, t)").is_err());
    assert!(c.id("d").is_none());
}

#[test]
fn the_variable_hides_objects_and_constants() {
    let mut c = construction(&[
        "t = 5",
        "f(t) = t + 1",
        "a = f(t)",
        "g(e) = e^2",
        "h(i) = 2i",
        "k(x) = f(x) + t",
        "b = g(3)",
        "d = h(4)",
        "j = k(1)",
    ]);
    let values = |c: &Construction| ["a", "b", "d", "j"].map(|label| number(c, label));
    assert_eq!(values(&c), [6.0, 9.0, 8.0, 7.0]);
    exec(&mut c, "t = 1").unwrap();
    assert_eq!(values(&c), [2.0, 9.0, 8.0, 3.0]);
}

#[test]
fn letters_next_to_the_variable_are_factors() {
    let c = construction(&[
        "a = 3",
        "f(t) = at + a",
        "g(t) = tt",
        "h(t) = t2",
        "k(t) = t(t + 1)",
        "b = f(2)",
        "d = g(3)",
        "j = h(4)",
        "l = k(2)",
    ]);
    assert_eq!(
        ["b", "d", "j", "l"].map(|label| number(&c, label)),
        [9.0, 9.0, 8.0, 6.0]
    );
}

#[test]
fn a_function_of_another_variable_does_not_read_x() {
    let mut c = construction(&["f(x) = x"]);
    for line in [
        "g(t) = x + t",
        "g(t) = f(x)",
        "g(t) = u + t",
        "g(pi) = pi",
        "g(π) = π",
        "g(true) = 1",
        "g(t): t^2",
    ] {
        assert!(exec(&mut c, line).is_err(), "{line}");
        assert!(c.id("g").is_none(), "{line}");
    }
    exec(&mut c, "g(t) := f(t) + 1").unwrap();
    assert_eq!(c.kind(id(&c, "g")), Kind::Function);
}

#[test]
fn functions_of_several_variables_keep_their_names() {
    let c = construction(&["f(u, v) = u^2 v", "g(x, y) = x y", "a = f(2, 3)"]);
    assert_eq!(number(&c, "a"), 12.0);
    assert_eq!(c.function_variable(id(&c, "f")), Some("u, v"));
    assert_eq!(c.function_variable(id(&c, "g")), Some("x, y"));
}

#[test]
fn conditions_read_the_variable() {
    let c = construction(&[
        "f(t) = If(t > 2, t, 1)",
        "k(t) = t > 2",
        "m(t) = t ∈ {1, 2}",
        "a = f(5)",
        "b = f(0)",
        "d = Text(k)",
        "g = k(3)",
        "h = m(3)",
    ]);
    assert_eq!([number(&c, "a"), number(&c, "b")], [5.0, 1.0]);
    assert_eq!(text(&c, "d"), "t > 2");
    assert!(matches!(c.value(id(&c, "g")), Value::Bool(true)));
    assert!(matches!(c.value(id(&c, "h")), Value::Bool(false)));
}
