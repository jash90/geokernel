use geo_kernel::{
    kernel::{text::ValueTemplate, EquationForm},
    script, Kind, Value,
};

#[test]
fn an_equation_expands_both_adjacent_function_factors() {
    let mut c = script::load("f(x,y)=2x+0y\ng(x,y)=0x+3y\ncombined:2f+3g=36").unwrap();
    let line = c.id("combined").unwrap();
    assert_eq!(c.kind(line), Kind::Line);
    assert_eq!(
        c.value(line),
        Value::Line {
            a: 4.,
            b: 9.,
            c: -36.
        }
    );
    assert_eq!(
        c.template_value_string(line, ValueTemplate::Xml).as_deref(),
        Some("(2 * ((2 * x) + (0 * y))) + (3 * ((0 * x) + (3 * y))) = 36")
    );
    c.set_equation_form(line, EquationForm::Implicit).unwrap();
    assert_eq!(
        c.template_value_string(line, ValueTemplate::Xml).as_deref(),
        Some("4x + 9y = 36")
    );
}

#[test]
fn juxtaposed_functions_follow_the_same_live_parameters_as_explicit_products() {
    let mut c =
        script::load("n=3\nf(x,y)=x+n*y\na: 2f=6\nb: 2*f=6\nh(x)=x+n\nu=2h\nv=2*h\nL={h,f}")
            .unwrap();
    let list = c.elements(c.id("L").unwrap()).unwrap();
    assert_eq!(list.function_at(0), c.id("h"));
    assert_eq!(list.object_at(1), c.id("f"));
    for n in [3., -4.] {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), c.value(c.id("b").unwrap()));
        assert_eq!(
            c.value(c.id("a").unwrap()),
            Value::Line {
                a: 2.,
                b: 2. * n,
                c: -6.
            }
        );
        for name in ["u", "v"] {
            assert_eq!(
                c.function_value(c.id(name).unwrap(), 5.),
                Some(2. * (5. + n))
            );
        }
    }
}
