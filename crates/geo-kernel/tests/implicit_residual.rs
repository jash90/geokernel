// Licensed under the EUPL 1.2.

use geo_kernel::{kernel::text::ValueTemplate, script, Kind, Value};

const VIEW: [f64; 6] = [-4., 4., -3., 3., 50., 50.];

#[test]
fn a_trigonometric_curve_keeps_its_function_when_hidden_by_set_undefined() {
    let mut c = script::load("f:y^2=sin(x)").unwrap();
    let f = c.id("f").unwrap();
    assert_eq!(c.kind(f), Kind::ImplicitCurve);
    assert_eq!(c.value(f), Value::ImplicitCurve);
    assert!(c.is_expression_implicit(f));
    assert!(c.implicit_coefficients(f).is_none());
    assert_eq!(
        c.template_value_string(f, ValueTemplate::Xml).as_deref(),
        Some("y^(2) = sin(x)")
    );
    let sample = c.implicit_value(f, 2., 1.).unwrap();
    assert!((sample - 0.09070257317431829).abs() < 1e-9);
    assert!((c.implicit_value(f, 3., -2.).unwrap() - 3.8588799919401326).abs() < 1e-9);
    assert!((c.implicit_value(f, -2., 1.).unwrap() - 1.9092974268256817).abs() < 1e-9);
    assert_eq!(c.implicit_value(f, 0., 0.), Some(0.));
    let path = c.implicit_locus(f, VIEW).unwrap();
    assert!(!path.is_empty());
    assert!(std::sync::Arc::ptr_eq(
        &path,
        &c.implicit_locus(f, VIEW).unwrap()
    ));
    c.set_undefined_until_computed(f).unwrap();
    assert_eq!(c.value(f), Value::Undefined);
    assert_eq!(
        c.template_value_string(f, ValueTemplate::Xml).as_deref(),
        Some("?")
    );
    assert_eq!(c.implicit_value(f, 2., 1.), Some(sample));
    assert!(c.implicit_locus(f, VIEW).is_none());
}

#[test]
fn an_implicit_quotient_retains_its_pole_and_refreshes_after_a_parameter_edit() {
    let mut c = script::load("a=2\nc:y^2=(x^2-a^2)/x^2\nc1:y^2=(x^2-2^2)/x^2").unwrap();
    let live = c.id("c").unwrap();
    let fixed = c.id("c1").unwrap();
    for id in [live, fixed] {
        assert_eq!(c.value(id), Value::ImplicitCurve);
        assert!(c.implicit_coefficients(id).is_none());
        assert_eq!(
            c.template_value_string(id, ValueTemplate::Xml).as_deref(),
            Some("y^(2) = (x^(2) - 2^(2)) / x^(2)")
        );
        assert_eq!(c.implicit_value(id, 0., 0.), Some(f64::INFINITY));
        assert_eq!(c.implicit_value(id, 2., 1.), Some(1.));
        assert_eq!(c.implicit_value(id, -2., 1.), Some(1.));
        assert!((c.implicit_value(id, 3., -2.).unwrap() - 3.4444444444444446).abs() < 1e-9);
    }
    let old = c.implicit_revision(live).unwrap();
    let path = c.implicit_locus(live, VIEW).unwrap();
    assert!(!path.is_empty());
    c.set_number(c.id("a").unwrap(), 3.).unwrap();
    assert_ne!(c.implicit_revision(live).unwrap(), old);
    assert!(!std::sync::Arc::ptr_eq(
        &path,
        &c.implicit_locus(live, VIEW).unwrap()
    ));
    assert_eq!(c.implicit_value(live, 2., 1.), Some(2.25));
    assert_eq!(c.implicit_value(fixed, 2., 1.), Some(1.));
    assert_eq!(
        c.template_value_string(live, ValueTemplate::Xml).as_deref(),
        Some("y^(2) = (x^(2) - 3^(2)) / x^(2)")
    );
}

#[test]
fn a_fractional_power_expands_the_two_variable_function_in_value_form() {
    let c = script::load("s(x,y)=x+y\neq1:s^3.2+3=0").unwrap();
    let id = c.id("eq1").unwrap();
    assert_eq!(c.value(id), Value::ImplicitCurve);
    assert_eq!(
        c.template_value_string(id, ValueTemplate::Xml).as_deref(),
        Some("(x + y)^(3.2) + 3 = 0")
    );
    assert!((c.implicit_value(id, 2., 1.).unwrap() - 36.63473536961897).abs() < 1e-9);
    assert_eq!(c.implicit_value(id, 3., -2.), Some(4.));
    assert!(c.implicit_value(id, -2., 1.).unwrap().is_nan());
    assert_eq!(c.implicit_value(id, 0., 0.), Some(3.));
}

#[test]
fn same_label_reconstruction_does_not_reuse_the_previous_implicit_path() {
    let revision = |src: &str| {
        let c = script::load(src).unwrap();
        let id = c.id("g").unwrap();
        let rev = c.implicit_revision(id).unwrap();
        assert_eq!(c.implicit_revision(id), Some(rev));
        rev
    };
    let first = revision("g:y^2=sin(x)");
    let second = revision("g:y^2=cos(x)");
    assert_ne!(first, second);
    let polynomial = revision("g:x^3+y^3=1");
    assert_ne!(first, polynomial);
    assert_ne!(second, polynomial);
    assert_eq!(polynomial, revision("g:x^3+y^3=1"));
}

#[test]
fn an_unlabelled_range_equation_retains_both_member_types() {
    let c = geo_kernel::script::load("1..2={sin(x),x}").unwrap();
    let list = c.elements(c.id("eq1").unwrap()).unwrap();
    assert_eq!(list.len(), 2);
    let curve = list.object_at(0).unwrap();
    assert!(c.is_expression_implicit(curve));
    assert_eq!(c.implicit_value(curve, 0., 0.), Some(1.));
    assert_eq!(c.kind(list.object_at(1).unwrap()), geo_kernel::Kind::Line);
}
