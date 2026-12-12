use geo_kernel::{kernel::text::ValueTemplate, script, Value};

#[test]
fn the_partial_integral_keeps_its_ordered_parameters_and_original_command() {
    let c = script::load("F(t,x)=NIntegral(sin(x)+sin(t-x), x)").unwrap();
    let f = c.id("F").unwrap();
    assert_eq!(c.function_variable(f), Some("t, x"));
    assert_eq!(
        c.template_value_string(f, ValueTemplate::Xml).as_deref(),
        Some("NIntegral[sin(x) + sin(t - x), x]")
    );
    for t in [-8.0, -4.0, -2.0, -1.0, -0.5, 0.0, 0.5, 1.0, 2.0, 4.0, 8.0] {
        let x = 1.0 - 2.0 * t;
        let actual = c.function_value_xy(f, t, x).unwrap();
        assert!((actual - ((t - x).cos() - x.cos())).abs() < 1e-9);
    }
}

#[test]
fn the_first_parameter_can_be_integrated_with_live_coefficients() {
    let mut c = script::load("a=2\nG(u,v)=NIntegral(a*u+v, u)\np=G(3,4)").unwrap();
    let p = c.id("p").unwrap();
    assert_eq!(c.value(p), Value::Number(21.0));
    c.set_number(c.id("a").unwrap(), 4.0).unwrap();
    assert_eq!(c.value(p), Value::Number(30.0));
}

#[test]
fn another_parameter_is_a_constant_factor() {
    let c = script::load("H(x,y)=NIntegral(x*y, y)").unwrap();
    assert_eq!(
        c.function_value_xy(c.id("H").unwrap(), 3.0, 4.0),
        Some(24.0)
    );
}
