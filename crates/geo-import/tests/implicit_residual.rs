//! Archive replay of implicit equations without a coefficient matrix.

use geo_import::export::{ggb, Definition, Presentation};
use geo_import::{archive::extract_xml, import_for_replay};
use geo_kernel::{script, Kind, Value};

const LINES: [&str; 7] = [
    "a = 2",
    "f: y^2 = sin(x)",
    "c: y^2 = (x^2-a^2)/x^2",
    "c1: y^2 = (x^2-2^2)/x^2",
    "s(x, y) = x + y",
    "h: s^3.2 + 3 = 0",
    "ok = Defined(f)",
];

fn archive(source: &str, style: &Presentation<'_>) -> Vec<u8> {
    let c = script::load(source).unwrap();
    let entries = source
        .lines()
        .filter_map(|line| {
            let label = script::assignment_label(line)?;
            Some((line, [label.to_owned()]))
        })
        .collect::<Vec<_>>();
    let definitions = entries
        .iter()
        .map(|(line, outputs)| Definition { line, outputs });
    ggb(&c, definitions, style).unwrap()
}

#[test]
fn implicit_expressions_reopen_with_their_parameters_and_fixed_defaults() {
    let bytes = archive(&LINES.join("\n"), &Presentation::default());
    let xml = extract_xml(&bytes).unwrap();
    assert!(!xml.contains("<coefficients"));
    let loaded = import_for_replay(&bytes).unwrap();
    assert!(loaded.skipped.is_empty(), "{:?}", loaded.skipped);
    assert!(loaded.mismatched.is_empty(), "{:?}", loaded.mismatched);
    let mut c = script::load(&loaded.script.join("\n")).unwrap();
    for (name, expected) in [
        ("f", 0.09070257317431829),
        ("c", 1.0),
        ("c1", 1.0),
        ("h", 36.63473536961897),
    ] {
        let id = c.id(name).unwrap();
        assert_eq!(loaded.object_styles[name].fixed, Some(true), "{name}");
        assert_eq!(c.kind(id), Kind::ImplicitCurve);
        assert!(c.is_expression_implicit(id));
        assert!(c.implicit_coefficients(id).is_none());
        assert!((c.implicit_value(id, 2.0, 1.0).unwrap() - expected).abs() < 1e-9);
    }
    assert_eq!(c.value(c.id("ok").unwrap()), Value::Bool(true));
    c.set_number(c.id("a").unwrap(), 3.0).unwrap();
    assert_eq!(c.implicit_value(c.id("c").unwrap(), 2.0, 1.0), Some(2.25));
    assert_eq!(c.implicit_value(c.id("c1").unwrap(), 2.0, 1.0), Some(1.0));
    assert_eq!(
        c.implicit_value(c.id("c").unwrap(), 0.0, 0.0),
        Some(f64::INFINITY)
    );
}

#[test]
fn an_explicitly_unfixed_implicit_curve_and_a_dependent_value_survive_replay() {
    // The reference prefixes the equation of a dependent curve with its label.
    let xml = br#"<geogebra format="5.0"><construction>
<expression label="a" exp="2"/><element type="numeric" label="a"><value val="2"/></element>
<expression label="f" exp="y^(2) = sin(x)" type="implicitpoly"/>
<element type="implicitpoly" label="f"><fixed val="false"/><userinput show="true"/></element>
<expression label="c" exp="c:=y^(2) = (x^(2) - a^(2)) / x^(2)" type="implicitpoly"/>
<element type="implicitpoly" label="c"><userinput show="true"/></element>
<command name="Defined"><input a0="f"/><output a0="ok"/></command>
<element type="boolean" label="ok"><value val="true"/></element>
</construction></geogebra>"#;
    let loaded = import_for_replay(xml).unwrap();
    assert!(loaded.skipped.is_empty(), "{:?}", loaded.skipped);
    assert!(loaded.mismatched.is_empty(), "{:?}", loaded.mismatched);
    let c = script::load(&loaded.script.join("\n")).unwrap();
    assert_eq!(c.reads(c.id("c").unwrap()), [c.id("a").unwrap()]);
    let mut style = Presentation::default();
    style.object_styles.insert("f", &loaded.object_styles["f"]);
    let reopened = import_for_replay(&archive(&loaded.script.join("\n"), &style)).unwrap();
    assert!(reopened.skipped.is_empty(), "{:?}", reopened.skipped);
    assert!(reopened.mismatched.is_empty(), "{:?}", reopened.mismatched);
    assert_eq!(reopened.object_styles["f"].fixed, Some(false));

    // The file stores no samples of a residual, but it does save the
    // dependent Boolean. A stale value must still fail strict replay.
    let stale = std::str::from_utf8(xml)
        .unwrap()
        .replace(r#"<value val="true"/>"#, r#"<value val="false"/>"#);
    let report = import_for_replay(stale.as_bytes()).unwrap();
    assert_eq!(report.mismatched.len(), 1);
    assert_eq!(report.mismatched[0].label, "ok");
}
