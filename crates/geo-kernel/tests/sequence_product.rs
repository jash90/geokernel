use geo_kernel::{kernel::text::ValueTemplate, script, Value};

#[test]
fn a_descending_sequence_product_keeps_its_factors_and_cancels_the_cubic() {
    let c = script::load("f(x)=x^3-Product(Sequence(x+k,k,1,-1,-1))\na=Degree(f)").unwrap();
    let f = c.id("f").unwrap();
    assert_eq!(
        c.template_value_string(f, ValueTemplate::Xml).as_deref(),
        Some("x^(3) - (((x + 1) * (x)) * (x - 1))")
    );
    for x in [-8.0, -4.0, -2.0, -1.0, -0.5, 0.0, 0.5, 1.0, 2.0, 4.0, 8.0] {
        assert_eq!(c.function_value(f, x), Some(x));
    }
    assert_eq!(c.value(c.id("a").unwrap()), Value::Number(1.0));
}

#[test]
fn a_sequence_product_binds_the_index_but_keeps_live_coefficients() {
    let mut c = script::load("n=2\nf(x)=Product(Sequence(x+n*j,j,1,3))").unwrap();
    let f = c.id("f").unwrap();
    assert_eq!(c.function_value(f, 1.0), Some(105.0));
    c.set_number(c.id("n").unwrap(), 1.0).unwrap();
    assert_eq!(c.function_value(f, 1.0), Some(24.0));
}

#[test]
fn a_fractional_step_includes_the_last_factor() {
    let c = script::load("f(x)=Product(Sequence(x-j,j,0,1,0.5))").unwrap();
    let f = c.id("f").unwrap();
    assert_eq!(c.function_value(f, 2.0), Some(3.0));
    assert_eq!(c.function_value(f, 1.0), Some(0.0));
}

#[test]
fn sequence_product_expansion_refuses_unbounded_or_invalid_ranges() {
    for bounds in [
        "0,1000000000",
        "0,1,0",
        "1,3,0.00000000000000000001",
        "0,0,0",
    ] {
        assert!(
            script::load(&format!("n=2\nf(x)=Product(Sequence(x+j,j,{bounds}))")).is_err(),
            "{bounds}"
        );
    }
}

#[test]
fn a_live_sequence_rebuilds_the_product_when_the_range_changes() {
    // foldvariables-inlinelists-004 uses this form. A changing upper
    // bound now has a list object with its own evaluation budget.
    let mut c = script::load("n=2\nf(x)=Product(Sequence(x+j,j,1,n))\na=f(1)").unwrap();
    let (n, f, a) = (c.id("n").unwrap(), c.id("f").unwrap(), c.id("a").unwrap());
    for (bound, value) in [
        (2., Some(6.)),
        (4., Some(120.)),
        (0., None),
        (1e9, None),
        (3., Some(24.)),
    ] {
        c.set_number(n, bound).unwrap();
        assert_eq!(c.function_value(f, 1.), value);
        assert_eq!(c.value(a), value.map_or(Value::Undefined, Value::Number));
    }
}
