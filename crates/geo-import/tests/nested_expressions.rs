use geo_kernel::{script, Construction, Kind, Value};

fn load(xml: &str) -> Construction {
    let file = format!("<geogebra><construction>{xml}</construction></geogebra>");
    let imported = geo_import::import(file.as_bytes()).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    script::load(&imported.script.join("\n")).unwrap()
}

#[test]
fn coordinate_inequalities_without_signatures_keep_their_arity() {
    let c = load(
        r#"
        <expression label="above" exp="y &gt; 3"/>
        <element type="function" label="above"/>
        <expression label="between" exp="x &gt; 0 ∧ y &lt; x"/>
        <element type="functionNVar" label="between"/>
    "#,
    );
    let above = c.id("above").unwrap();
    let between = c.id("between").unwrap();
    assert_eq!(c.function_variable(above), Some("y"));
    assert_eq!(c.function_value(above, 4.0), Some(1.0));
    assert_eq!(c.function_value_xy(between, 2.0, 1.0), Some(1.0));
    assert_eq!(c.function_value_xy(between, 1.0, 2.0), Some(0.0));
}

#[test]
fn saved_matrix_products_and_powers_follow_their_inputs() {
    let mut c = load(
        r#"
        <element type="numeric" label="n"><value val="2"/></element>
        <expression label="m" exp="{{1, 2}, {0, 1}}"/>
        <element type="list" label="m"/>
        <expression label="result" exp="{{3, 5}} * m^n"/>
        <element type="list" label="result"/>
        <expression label="cell" exp="Element(Element(result, 1), 2)"/>
        <element type="numeric" label="cell"/>
    "#,
    );
    let cell = c.id("cell").unwrap();
    assert_eq!(c.value(cell), Value::Number(17.0));
    c.set_number(c.id("n").unwrap(), 3.0).unwrap();
    assert_eq!(c.value(cell), Value::Number(23.0));
}

#[test]
fn nested_integrals_bind_the_integration_variable_and_the_sequence_variable() {
    let c = load(
        r#"
        <expression label="f" exp="f(x) = x"/>
        <element type="function" label="f"/>
        <expression label="area" exp="2 * Integral[f, 0, 3]"/>
        <element type="numeric" label="area"/>
        <command name="Sequence"><input a0="2 * Integral[j * x, 0, 3]" a1="j" a2="1" a3="2"/>
            <output a0="areas"/></command>
        <element type="list" label="areas"/>
        <expression label="lastArea" exp="Element(areas, 2)"/>
        <element type="numeric" label="lastArea"/>
    "#,
    );
    assert_eq!(c.value(c.id("area").unwrap()), Value::Number(9.0));
    assert_eq!(c.value(c.id("lastArea").unwrap()), Value::Number(18.0));
}

#[test]
fn a_saved_list_can_hold_equations_and_legacy_function_intervals() {
    let c = load(
        r#"
        <expression label="lines" exp="{x = 2, y = 4}"/>
        <element type="list" label="lines"/>
        <expression label="functions" exp="{Function[x^2, 0, 2], Function[x + 1, 1, 3]}"/>
        <element type="list" label="functions"/>
    "#,
    );
    let lines = c.elements(c.id("lines").unwrap()).unwrap();
    assert!(matches!(
        lines.get(0),
        Some(geo_kernel::expr::Element::Value(Kind::Line, _))
    ));
    let functions = c.elements(c.id("functions").unwrap()).unwrap();
    assert_eq!(functions.function_sample_at(&c, 0, -3.0), Some(9.0));
    assert_eq!(functions.function_sample_at(&c, 1, -3.0), Some(-2.0));
}

#[test]
fn a_conditional_conic_and_a_constant_graph_intersection_load() {
    let c = load(
        r#"
        <command name="If"><input a0="true" a1="x^2 + y^2 = 9" a2="x^2 + y^2 = 16"/>
            <output a0="chosen"/></command>
        <element type="conic" label="chosen"/>
        <expression label="graph" exp="graph(x) = x - 2"/>
        <element type="function" label="graph"/>
        <command name="Intersect"><input a0="graph" a1="1"/><output a0="P"/></command>
        <element type="point" label="P"/>
    "#,
    );
    let matrix = c.conic(c.id("chosen").unwrap()).unwrap().matrix;
    assert_eq!(matrix[2] / matrix[0], -9.0);
    assert_eq!(c.value(c.id("P").unwrap()), Value::Point { x: 3.0, y: 1.0 });
}
