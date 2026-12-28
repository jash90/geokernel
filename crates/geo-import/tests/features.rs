//! Behaviour added in the second round: unindexed `Intersect`, the cross-check
//! with the saved values, constant expressions, several construction sections,
//! the notes for ignored properties, and detection of a file by its content.

use geo_import::convert::is_constant_expression;
use geo_import::{import, looks_like_construction, Imported};

fn file(body: &str) -> String {
    format!("<geogebra><construction>{body}</construction></geogebra>")
}

fn free(label: &str, x: &str, y: &str) -> String {
    format!(
        "<element type=\"point\" label=\"{label}\"><coords x=\"{x}\" y=\"{y}\" z=\"1\"/></element>"
    )
}

fn ok(body: &str) -> Imported {
    import(file(body).as_bytes()).unwrap()
}

#[test]
fn a_typed_decimal_wins_over_a_stale_cache_but_reports_the_mismatch() {
    // Desktop 112919f. Replace just the value tag on a saved literal.
    let imported = ok(r#"<expression label="a" exp="0.20" type="numeric"/>
        <element type="numeric" label="a"><value val="0.3"/></element>"#);
    assert!(imported.skipped.is_empty());
    assert_eq!(imported.mismatched.len(), 1);
    assert_eq!(imported.mismatched[0].label, "a");
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    assert_eq!(c.numeric_value("a"), Some(0.2));
    assert!(imported.script.iter().any(|line| line == "a = 0.20"));
}

#[test]
fn legacy_function_formula_retains_zero_terms_through_save() {
    let imported = ok(
        r#"<element type="numeric" label="a"><value val="0"/></element>
        <expression label="g" exp="g(x) = (x - a) * (2 + x)" type="function"/>
        <element type="function" label="g"/>
        <command name="LaTeX"><input a0="g"/><output a0="formula"/></command>
        <element type="text" label="formula"/>"#,
    );
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    let expected = r"\left(x - 0 \right) \; \left(2 + x \right)";
    assert_eq!(c.text(c.id("formula").unwrap()), Some(expected));

    let definitions = [
        ("a", "a = 0"),
        ("g", "g(x) = (x - a) * (2 + x)"),
        ("formula", "formula = FormulaText(g)"),
    ]
    .map(|(label, line)| ([label.to_owned()], line));
    let exported = geo_import::export::ggb(
        &c,
        definitions
            .iter()
            .map(|(outputs, line)| geo_import::export::Definition { line, outputs }),
        &Default::default(),
    )
    .unwrap();
    let reopened = import(&exported).unwrap();
    let c = geo_kernel::script::load(&reopened.script.join("\n")).unwrap();
    assert_eq!(c.text(c.id("formula").unwrap()), Some(expected));
}

/// A line y = 0 and the unit circle around (2, 0); GeoGebra saves the
/// intersection without an index and lists both points.
fn line_circle(outputs: &str, saved: &str) -> String {
    free("A", "0", "0")
        + &free("B", "4", "0")
        + &free("C", "2", "0")
        + "<element type=\"numeric\" label=\"r\"><value val=\"1\"/></element>"
        + "<command name=\"Line\"><input a0=\"A\" a1=\"B\"/><output a0=\"f\"/></command>"
        + "<command name=\"Circle\"><input a0=\"C\" a1=\"r\"/><output a0=\"k\"/></command>"
        + "<command name=\"Intersect\"><input a0=\"f\" a1=\"k\"/>"
        + outputs
        + "</command>"
        + saved
}

#[test]
fn unindexed_intersect_maps_each_output_to_its_index() {
    // Every output labelled: one group, as the shared algorithm of the file.
    let r = ok(&line_circle("<output a0=\"P\" a1=\"Q\"/>", ""));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(r.script[6], "{P, Q} = Intersect(f, k)");
    assert_eq!(r.script.len(), 7);
    // An empty slot creates nothing; the other keeps its own index.
    let r = ok(&line_circle("<output a0=\"\" a1=\"Q\"/>", ""));
    assert_eq!(r.script[6], "Q = Intersect(f, k, 2)");
    assert_eq!(r.script.len(), 7);
    // A single output is the plain form.
    let r = ok(
        &(free("A", "0", "0")
            + &free("B", "4", "0")
            + &free("C", "0", "1")
            + &free("D", "4", "1")
            + "<command name=\"Line\"><input a0=\"A\" a1=\"D\"/><output a0=\"f\"/></command>\
               <command name=\"Line\"><input a0=\"B\" a1=\"C\"/><output a0=\"g\"/></command>\
               <command name=\"Intersect\"><input a0=\"f\" a1=\"g\"/><output a0=\"P\"/></command>"),
    );
    assert_eq!(r.script.last().unwrap(), "P = Intersect(f, g)");
}

#[test]
fn a_labelled_second_intersection_survives_a_tangency_and_resaving() {
    use geo_kernel::{script, Value};

    let r = ok(&line_circle("<output a0=\"P\" a1=\"Q\"/>", ""));
    let mut c = script::load(&r.script.join("\n")).unwrap();
    let id = |c: &geo_kernel::Construction, label| c.id(label).unwrap();
    let (a, b) = (id(&c, "A"), id(&c, "B"));
    c.move_point(a, 0.0, 1.0).unwrap();
    c.move_point(b, 4.0, 1.0).unwrap();
    // `avoidDoubleTangentPoint` keeps the labelled second point.
    let Value::Point { x, y } = c.value(id(&c, "P")) else {
        panic!("P is undefined at the tangency");
    };
    assert!((x - 2.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9);
    assert_eq!(c.value(id(&c, "Q")), c.value(id(&c, "P")));
    c.move_point(a, 0.0, 0.0).unwrap();
    c.move_point(b, 4.0, 0.0).unwrap();
    assert_ne!(c.value(id(&c, "Q")), c.value(id(&c, "P")));

    // Saving writes the one unindexed command back.
    let outputs: Vec<Vec<String>> = r
        .script
        .iter()
        .map(|line| {
            let lhs = line.split(" = ").next().unwrap();
            lhs.trim_matches(|ch| ch == '{' || ch == '}')
                .split(", ")
                .map(str::to_owned)
                .collect()
        })
        .collect();
    let definitions = r
        .script
        .iter()
        .zip(&outputs)
        .map(|(line, outputs)| geo_import::export::Definition { line, outputs });
    let bytes = geo_import::export::ggb(&c, definitions, &Default::default()).unwrap();
    let again = geo_import::import(&bytes).unwrap();
    assert!(again.skipped.is_empty(), "{:?}", again.skipped);
    assert!(again.script.iter().any(|l| l == "{P, Q} = Intersect(f, k)"));
}

fn save(c: &geo_kernel::Construction, script: &[String]) -> Vec<u8> {
    let definitions: Vec<(&String, Vec<String>)> = script
        .iter()
        .filter(|line| !line.starts_with('$'))
        .map(|line| {
            let lhs = line.split(" = ").next().unwrap();
            let outputs = lhs
                .trim_matches(|ch| ch == '{' || ch == '}')
                .split(", ")
                .map(str::to_owned)
                .collect();
            (line, outputs)
        })
        .collect();
    geo_import::export::ggb(
        c,
        definitions
            .iter()
            .map(|(line, outputs)| geo_import::export::Definition { line, outputs }),
        &Default::default(),
    )
    .unwrap()
}

#[test]
fn both_tangent_labels_load_when_the_point_is_on_the_circle() {
    use geo_kernel::{script, Value};

    // P was moved onto k after both tangents were labelled; the reader then
    // keeps the second one undefined (`AlgoTangentPointND.equalLines`). The
    // saved values are those GeoGebra writes: the polar (2, 0, -4) and NaN.
    let r = ok(&(free("C", "0", "0")
        + &free("P", "2", "0")
        + "<element type=\"numeric\" label=\"r\"><value val=\"2\"/></element>"
        + "<command name=\"Circle\"><input a0=\"C\" a1=\"r\"/><output a0=\"k\"/></command>"
        + "<command name=\"Tangent\"><input a0=\"P\" a1=\"k\"/>\
           <output a0=\"f\" a1=\"g\"/></command>"
        + "<element type=\"line\" label=\"f\"><coords x=\"2\" y=\"0\" z=\"-4\"/></element>"
        + "<element type=\"line\" label=\"g\"><coords x=\"NaN\" y=\"NaN\" z=\"NaN\"/></element>"));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert!(r.mismatched.is_empty(), "{:?}", r.mismatched);
    assert!(r.script.iter().any(|l| l == "{f, g} = Tangent(P, k)"));
    let c = script::load(&r.script.join("\n")).unwrap();
    let id = |c: &geo_kernel::Construction, label| c.id(label).unwrap();
    assert!(matches!(c.value(id(&c, "f")), Value::Line { .. }));
    assert_eq!(c.value(id(&c, "g")), Value::Undefined);

    // Saved while g is undefined, the file opens again with both labels.
    let again = geo_import::import(&save(&c, &r.script)).unwrap();
    assert!(again.skipped.is_empty(), "{:?}", again.skipped);
    assert!(again.mismatched.is_empty(), "{:?}", again.mismatched);
    assert!(again.script.iter().any(|l| l == "{f, g} = Tangent(P, k)"));
    let mut c = script::load(&again.script.join("\n")).unwrap();
    assert_eq!(c.value(id(&c, "g")), Value::Undefined);
    // Once P leaves the circle the second tangent is defined.
    c.move_point(id(&c, "P"), 5.0, 0.0).unwrap();
    assert!(matches!(c.value(id(&c, "g")), Value::Line { .. }));
}

/// ConsElementXMLHandler reads a complete track with its initial
/// four-unit stroke before the first drawing. A bare interval below
/// still suffices as a live input to Maximize.
#[test]
fn the_numeric_track_without_a_line_style_reads_the_initial_stroke() {
    let report = ok(r#"<element type="numeric" label="a"><value val="0"/>
        <slider min="0" max="6" width="100" fixed="true" horizontal="true" showAlgebra="true"/>
        </element>"#);
    assert!(report.skipped.is_empty());
    let c = geo_kernel::script::load(&report.script.join("\n")).unwrap();
    let a = c.id("a").unwrap();
    assert_eq!(c.slider_interval(a), Some((0., 6.)));
    assert_eq!(c.drawing_style(a).line_thickness, 4);
    let line = report.object_styles["a"].line.unwrap();
    assert_eq!((line.thickness, line.opacity), (Some(4), Some(100)));
}

#[test]
fn an_unlabelled_optimizer_input_is_live_after_import() {
    use geo_kernel::{script, Construction, Value};

    let imported = ok(
        r#"<element type="numeric" label="a"><value val="0"/><slider min="0" max="6"/></element>
           <element type="point" label="P"><coords x="3" y="0" z="1"/></element>
           <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
           <expression label="f" exp="If(x(P) &gt; 0, a * (2 * x(P) - a))"/>
           <element type="numeric" label="f"><value val="0"/></element>
           <command name="Circle"><input a0="A" a1="Maximize(f, a)"/><output a0="c"/></command>"#,
    );
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert_eq!(
        imported.script.last().unwrap(),
        "c = Circle(A, $arg(Maximize(f, a)))"
    );

    let mut c = script::load(&imported.script.join("\n")).unwrap();
    let point = c.id("P").unwrap();
    let objective = c.id("f").unwrap();
    let circle = c.id("c").unwrap();
    let assert_radius = |c: &Construction, expected: f64| {
        let Value::Circle { r, .. } = c.value(circle) else {
            panic!("the imported circle is undefined");
        };
        assert!(
            (r - expected).abs() < 1e-9,
            "radius {r}, expected {expected}"
        );
    };
    assert_radius(&c, 3.0);
    c.move_point(point, 2.0, 0.0).unwrap();
    assert_eq!(c.value(objective), Value::Number(0.0));
    assert_radius(&c, 2.0);
    c.move_point(point, 0.0, 0.0).unwrap();
    assert_eq!(c.value(circle), Value::Undefined);
    c.move_point(point, 4.0, 0.0).unwrap();
    assert_radius(&c, 4.0);
}

#[test]
fn the_saved_value_is_checked_against_the_computed_one() {
    let first = "<element type=\"point\" label=\"P\"><coords x=\"1\" y=\"0\" z=\"1\"/></element>";
    let second = "<element type=\"point\" label=\"Q\"><coords x=\"3\" y=\"0\" z=\"1\"/></element>";
    let r = ok(&line_circle(
        "<output a0=\"P\" a1=\"Q\"/>",
        &(first.to_string() + second),
    ));
    let swapped = ok(&line_circle(
        "<output a0=\"P\" a1=\"Q\"/>",
        &(second.replace('Q', "P") + &first.replace('P', "Q")),
    ));
    assert!(r.mismatched.is_empty());
    assert!(swapped.mismatched.is_empty());
    let wrong = ok(&line_circle(
        "<output a0=\"P\" a1=\"Q\"/>",
        &(first.replace("y=\"0\"", "y=\"9\"") + &second.replace("y=\"0\"", "y=\"9\"")),
    ));
    assert_eq!(wrong.mismatched.len(), 2);
    assert!(wrong.script.iter().any(|l| l == "{P, Q} = Intersect(f, k)"));
    assert_eq!(wrong.mismatched[0].label, "P");
    assert!(wrong.mismatched[0].saved.contains("coords"));
}

#[test]
fn a_saved_swapped_unindexed_intersection_keeps_both_labels_at_tangency() {
    let imported = ok(&line_circle(
        r#"<output a0="P" a1="Q"/>"#,
        &(free("P", "3", "0") + &free("Q", "1", "0")),
    ));
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    for script in [
        imported.script.clone(),
        geo_import::import(&save(
            &geo_kernel::script::load(&imported.script.join("\n")).unwrap(),
            &imported.script,
        ))
        .unwrap()
        .script,
    ] {
        let mut c = geo_kernel::script::load(&script.join("\n")).unwrap();
        let (a, b, p, q) = (
            c.id("A").unwrap(),
            c.id("B").unwrap(),
            c.id("P").unwrap(),
            c.id("Q").unwrap(),
        );
        assert_eq!(c.point(p), Some((3.0, 0.0)));
        assert_eq!(c.point(q), Some((1.0, 0.0)));
        c.move_point(a, 0.0, 1.0).unwrap();
        c.move_point(b, 4.0, 1.0).unwrap();
        assert_eq!(c.point(p), Some((2.0, 1.0)));
        assert_eq!(c.point(q), Some((2.0, 1.0)));
    }
}

#[test]
fn values_within_tolerance_and_scaled_lines_agree() {
    let body = free("A", "0", "0")
        + &free("B", "4", "2")
        // homogeneous point (2, 1, 0.5) x 2 = (4, 2, 1)
        + "<command name=\"Midpoint\"><input a0=\"A\" a1=\"B\"/><output a0=\"M\"/></command>\
           <element type=\"point\" label=\"M\"><coords x=\"4.000000000001\" y=\"2\" z=\"2\"/></element>\
           <command name=\"Line\"><input a0=\"A\" a1=\"B\"/><output a0=\"f\"/></command>\
           <element type=\"line\" label=\"f\"><coords x=\"-20\" y=\"40\" z=\"0\"/></element>\
           <command name=\"Segment\"><input a0=\"A\" a1=\"B\"/><output a0=\"s\"/></command>\
           <element type=\"segment\" label=\"s\"><coords x=\"-2\" y=\"4\" z=\"0\"/></element>";
    let r = ok(&body);
    assert!(r.mismatched.is_empty(), "{:?}", r.mismatched);
    // a different value is reported, and the object stays
    let r = ok(&body.replace("x=\"4.000000000001\"", "x=\"4.01\""));
    assert_eq!(r.mismatched.len(), 1);
    assert_eq!(r.mismatched[0].label, "M");
    assert!(r.script.contains(&"M = Midpoint(A, B)".to_string()));
}

#[test]
fn constant_expressions_are_free_objects_with_the_saved_value() {
    for yes in [
        "(1/2, 3)",
        "2^10",
        "1.5E-3",
        "(1, 2) ",
        "-(3 + 4) * 2",
        "1e5",
    ] {
        assert!(is_constant_expression(yes), "{yes}");
    }
    for no in [
        "a + 1",
        "pi",
        "sqrt(2)",
        "e",
        "E5",
        "(A, 1)",
        "",
        "()",
        "x(A)",
        "1 + t_{1}",
    ] {
        assert!(!is_constant_expression(no), "{no}");
    }
    let r = ok("<expression label=\"A\" exp=\"(1/2, 3)\" type=\"point\"/>\
                <element type=\"point\" label=\"A\"><coords x=\"0.5\" y=\"3\" z=\"1\"/></element>\
                <expression label=\"n\" exp=\"2^10\" type=\"numeric\"/>\
                <element type=\"numeric\" label=\"n\"><value val=\"1024\"/></element>\
                <expression label=\"m\" exp=\"n + 1\" type=\"numeric\"/>\
                <element type=\"numeric\" label=\"m\"><value val=\"1025\"/></element>");
    assert_eq!(
        r.script,
        [
            "A = $saved($point(0.5, 3), (1/2, 3))",
            "n = $saved(1024, 2^10)",
            "m = n + 1"
        ]
    );
    assert!(r.skipped.is_empty());
}

#[test]
fn older_expression_spellings_and_invalid_expressions() {
    let r = ok(
        "<element type=\"numeric\" label=\"n\"><value val=\"2\"/></element>\
                <expression label=\"f\" exp=\"f(x) = If[x ≥ 0, n · x² + π]\"/>\
                <element type=\"function\" label=\"f\"><simplifyCoefficients val=\"true\"/></element>\
                <expression label=\"bad\" exp=\"If[n ≥ 0, n)\"/>\
                <element type=\"numeric\" label=\"bad\"/>\
                <expression label=\"g\" exp=\"g(x) = If[x ≠ 0, n, bad]\"/>\
                <element type=\"function\" label=\"g\"/>\
                <expression label=\"text\" exp=\"&quot;[text]&quot;\"/>\
                <element type=\"text\" label=\"text\"/>\
                <expression label=\"injection\" exp=\"n + 1 # comment&#10; extra = 2\"/>\
                <element type=\"numeric\" label=\"injection\"/>\
                <expression label=\"after\" exp=\"f(n)\"/>\
                <element type=\"numeric\" label=\"after\"/>",
    );
    assert_eq!(
        r.script,
        [
            "n = $double(2)",
            "f(x) = If(x ≥ 0, n * x² + π)",
            "text = \"[text]\"",
            "after = f(n)"
        ]
    );
    let skips: Vec<_> = r
        .skipped
        .iter()
        .map(|s| (s.label.as_str(), s.reason.as_str()))
        .collect();
    assert_eq!(skips.len(), 3);
    assert_eq!(skips[0].0, "bad");
    assert!(skips[0].1.contains("square bracket"));
    assert_eq!(skips[1], ("g", "depends on the skipped object `bad`"));
    assert_eq!(skips[2].0, "injection");
    assert!(skips[2].1.contains("comment marker"));
}

#[test]
fn expressions_keep_saved_point_and_vector_types_after_renaming() {
    let r = ok(
        "<element type=\"point\" label=\"A\"><coords x=\"1\" y=\"2\" z=\"1\"/></element>\
                <expression label=\"p\" exp=\"(x(A), y(A) + 1)\" type=\"point\"/>\
                <element type=\"point\" label=\"p\"/>\
                <expression label=\"V\" exp=\"(y(p), x(p))\" type=\"vector\"/>\
                <element type=\"vector\" label=\"V\"/>",
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let mut c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    c.move_point(c.id("A").unwrap(), 3.0, 5.0).unwrap();
    assert_eq!(c.kind(c.id("p").unwrap()), geo_kernel::Kind::Point);
    assert_eq!(c.kind(c.id("V").unwrap()), geo_kernel::Kind::Vector);
    assert_eq!(
        c.value(c.id("V").unwrap()),
        geo_kernel::Value::Vector { x: 6.0, y: 3.0 }
    );
}

#[test]
fn rejecting_a_multi_output_expression_releases_its_labels() {
    let r = ok(
        "<element type=\"point\" label=\"A\"><coords x=\"0\" y=\"0\" z=\"1\"/></element>\
                <element type=\"point\" label=\"B\"><coords x=\"1\" y=\"0\" z=\"1\"/></element>\
                <element type=\"point\" label=\"C\"><coords x=\"0\" y=\"1\" z=\"1\"/></element>\
                <expression label=\"bad\" exp=\"Polygon[A, B, C]\"/>\
                <element type=\"numeric\" label=\"bad\"/>\
                <command name=\"Polygon\"><input a0=\"A\" a1=\"B\" a2=\"C\"/>\
                <output a0=\"p\" a1=\"a\" a2=\"b\" a3=\"c\"/></command>",
    );
    assert_eq!(r.skipped.len(), 1, "{:?}", r.skipped);
    assert_eq!(r.skipped[0].label, "bad");
    assert!(r.skipped[0].reason.contains("exactly one object"));
    // Points without a `<show>` tag stay hidden, as in the reference.
    assert_eq!(r.hidden, ["A", "B", "C"]);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    assert!(c.id("bad").is_none());
    for label in ["p", "a", "b", "c"] {
        assert!(c.id(label).is_some(), "{label}");
    }
}

#[test]
fn a_second_construction_section_is_appended() {
    let xml = "<geogebra><construction>\
               <element type=\"point\" label=\"A\"><coords x=\"1\" y=\"2\" z=\"1\"/></element>\
               </construction><construction>\
               <element type=\"point\" label=\"B\"><coords x=\"3\" y=\"4\" z=\"1\"/></element>\
               <command name=\"Midpoint\"><input a0=\"A\" a1=\"B\"/><output a0=\"M\"/></command>\
               </construction></geogebra>";
    let r = import(xml.as_bytes()).unwrap();
    assert_eq!(r.script, ["A = (1, 2)", "B = (3, 4)", "M = Midpoint(A, B)"]);
    assert!(r
        .notes
        .iter()
        .any(|n| n.contains("2 construction sections")));
}

#[test]
fn saved_properties_are_listed_in_the_notes() {
    let r = ok("<element type=\"point\" label=\"A\"><coords x=\"1\" y=\"2\" z=\"1\"/>\
                <fixed val=\"true\"/><auxiliary val=\"true\"/><condition showObject=\"A\"/></element>\
                <element type=\"vector\" label=\"v\"><coords x=\"1\" y=\"2\" z=\"0\"/>\
                <startPoint x=\"0\" y=\"0\" z=\"1\"/></element>\
                <element type=\"point\" label=\"B\"><coords x=\"1\" y=\"2\" z=\"1\"/>\
                <fixed val=\"false\"/></element>");
    let notes = r.notes.join("\n");
    assert!(notes.contains("1 fixed"), "{notes}");
    assert!(notes.contains("1 auxiliary"), "{notes}");
    assert!(
        notes.contains("visibility condition for `A`: `A` is not a boolean"),
        "{notes}"
    );
    assert!(
        r.notes
            .iter()
            .any(|note| note == "the file has 1 objects with a start point"),
        "{notes}"
    );
    let vector = &r.object_styles["v"];
    for (axis, value) in [("x", "0"), ("y", "0"), ("z", "1")] {
        assert_eq!(
            vector.preserved_attribute("vector", "startPoint", axis),
            Some(value)
        );
    }
    assert_eq!(r.script.len(), 3);
}

#[test]
fn indexed_labels_with_letters_inside_the_braces() {
    let r = ok(&(free("v_{max}", "1", "2") + &free("P_{a'}", "3", "4")));
    assert_eq!(r.script, ["v_{max} = $point(1, 2)", "P_{a'} = (3, 4)"]);
    assert!(r.skipped.is_empty());
}

#[test]
fn the_angle_unit_does_not_change_what_is_computed() {
    // An angle command takes objects, not numbers, so the unit of the file
    // (`degree`, `radiant`) only affects how GeoGebra prints; the import and
    // the cross-check against the saved radians are the same for both.
    let body = |unit: &str| {
        format!(
            "<geogebra><kernel><angleUnit val=\"{unit}\"/></kernel><construction>{}\
             <command name=\"Angle\"><input a0=\"B\" a1=\"A\" a2=\"C\"/><output a0=\"a\"/></command>\
             <element type=\"angle\" label=\"a\"><value val=\"1.5707963267948966\"/></element>\
             </construction></geogebra>",
            free("A", "0", "0") + &free("B", "1", "0") + &free("C", "0", "1")
        )
    };
    let degree = import(body("degree").as_bytes()).unwrap();
    let radiant = import(body("radiant").as_bytes()).unwrap();
    assert_eq!(degree.script, radiant.script);
    assert!(degree.mismatched.is_empty(), "{:?}", degree.mismatched);
    assert!(radiant.mismatched.is_empty(), "{:?}", radiant.mismatched);
}

#[test]
fn files_are_told_from_scripts_by_content() {
    assert!(looks_like_construction(b"PK\x03\x04rest"));
    assert!(looks_like_construction(
        b"<geogebra><construction/></geogebra>"
    ));
    assert!(looks_like_construction(
        b"\xEF\xBB\xBF<?xml version=\"1.0\"?>\n<!-- c -->\n  <geogebra format=\"5\">"
    ));
    assert!(looks_like_construction(b"<geogebra>"));
    assert!(!looks_like_construction(b"A = (0, 0)\nB = (1, 1)\n"));
    assert!(!looks_like_construction(b"# <geogebra>\nA = (0, 0)\n"));
    assert!(!looks_like_construction(b"<geogebrafoo/>"));
    assert!(!looks_like_construction(b"<html><geogebra/></html>"));
    assert!(!looks_like_construction(b""));
    assert!(!looks_like_construction(b"<?xml"));
}

#[test]
fn polygon_outputs_are_labelled_by_the_kernel() {
    let points = free("A", "0", "0") + &free("B", "4", "0") + &free("C", "0", "3");
    let polygon = |outputs: &str| {
        ok(&(points.clone()
            + "<command name=\"Polygon\"><input a0=\"A\" a1=\"B\" a2=\"C\"/>"
            + outputs
            + "</command>\
               <command name=\"Area\"><input a0=\"p\"/><output a0=\"ar\"/></command>"))
    };
    // the labels GeoGebra gives to the sides of a triangle
    let r = polygon("<output a0=\"p\" a1=\"c\" a2=\"a\" a3=\"b\"/>");
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(r.script[3], "p = Polygon(A, B, C)");
    assert_eq!(r.script[4], "ar = Area(p)");
    // a side the user renamed keeps its label: the line states it
    let r = polygon("<output a0=\"p\" a1=\"mine\" a2=\"a\" a3=\"b\"/>");
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(r.script[3], "{p, mine, a, b} = Polygon(A, B, C)");
    // Swapping two existing names still assigns them to the new slots.
    let r = polygon("<output a0=\"p\" a1=\"a\" a2=\"c\" a3=\"b\"/>");
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    assert!(matches!(
        c.value(c.id("a").unwrap()),
        geo_kernel::Value::Segment {
            x1: 0.0,
            x2: 4.0,
            ..
        }
    ));
    assert!(matches!(
        c.value(c.id("c").unwrap()),
        geo_kernel::Value::Segment {
            x1: 4.0,
            x2: 0.0,
            ..
        }
    ));
    let r = polygon("<output a0=\"p\" a1=\"mine\" a2=\"\" a3=\"kept\"/>");
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    for (side, ends) in [
        ("mine", ["A", "B"]),
        ("f", ["B", "C"]),
        ("kept", ["C", "A"]),
    ] {
        let [a, b] = ends.map(|label| c.id(label).unwrap());
        assert_eq!(c.segment_endpoints(c.id(side).unwrap()), Some((a, b)));
    }
    // without all the labels there is no telling which side is which
    let r = polygon("<output a0=\"p\" a1=\"mine\" a2=\"a\"/>");
    assert_eq!(r.skipped.len(), 1);
    assert_eq!(r.skipped[0].label, "mine");
    assert!(r.skipped[0].reason.contains("does not make"));
    assert_eq!(r.script[3], "p = Polygon(A, B, C)");
    assert_eq!(r.script[4], "ar = Area(p)");
}

#[test]
fn regular_polygon_output_keeps_empty_side_and_vertex_slots() {
    let r = ok(&(free("A", "0", "0")
        + &free("B", "4", "0")
        + r#"<command name="Polygon"><input a0="A" a1="B" a2="4"/>
            <output a0="p" a1="mine" a2="" a3="kept" a4="tail" a5="" a6="V"/>
        </command><element type="point" label="V"/>"#));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    for (point, expected) in [("C", (4.0, 4.0)), ("V", (0.0, 4.0))] {
        let (x, y) = c.point(c.id(point).unwrap()).unwrap();
        assert!((x - expected.0).abs() < 1e-12 && (y - expected.1).abs() < 1e-12);
    }
    for (side, ends) in [
        ("mine", ["A", "B"]),
        ("f", ["B", "C"]),
        ("kept", ["C", "V"]),
        ("tail", ["V", "A"]),
    ] {
        let [a, b] = ends.map(|label| c.id(label).unwrap());
        assert_eq!(c.side_endpoints(c.id(side).unwrap()), Some((a, b)));
    }
}

#[test]
fn polygon_with_an_empty_first_output_gets_its_default_label() {
    let r = ok(&(free("A", "0", "0")
        + &free("B", "4", "0")
        + &free("C", "1", "3")
        + &free("t1", "3", "3")
        + r#"<command name="Polygon"><input a0="A" a1="B" a2="C"/>
            <output a0="" a1="base" a2="" a3="edge"/>
        </command>"#));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let polygon = c.id("t2").unwrap();
    assert_eq!(c.kind(polygon), geo_kernel::Kind::Polygon);
    for (side, ends) in [
        ("base", ["A", "B"]),
        ("f", ["B", "C"]),
        ("edge", ["C", "A"]),
    ] {
        let [a, b] = ends.map(|label| c.id(label).unwrap());
        assert_eq!(c.side_endpoints(c.id(side).unwrap()), Some((a, b)));
    }
}

/// The rectangle `p`, the square `q` with the corners (`q[0]`, `q[1]`) and
/// (`q[2]`, `q[3]`), and the command that unites them. `outputs` are its
/// slots with the kinds of their elements (an empty label is an output
/// without a label), `sizes` the content of its `<outputSizes>`, which the
/// reference writes before the outputs.
fn union_file(q: [&str; 4], outputs: &[(&str, &str)], sizes: &str) -> String {
    let points = free("A", "0", "0")
        + &free("B", "6", "0")
        + &free("C", "6", "5")
        + &free("D", "0", "5")
        + &free("E", q[0], q[1])
        + &free("F", q[2], q[1])
        + &free("G", q[2], q[3])
        + &free("H", q[0], q[3]);
    let polygon = |outputs: &str| format!("<command name=\"Polygon\">{outputs}</command>");
    let slots: String = outputs
        .iter()
        .enumerate()
        .map(|(n, (label, _))| format!("a{n}=\"{label}\" "))
        .collect();
    let elements: String = outputs
        .iter()
        .filter(|(label, _)| !label.is_empty())
        .map(|(label, kind)| {
            // The reference saves the flag of every segment; without the tag
            // its reader takes an old file's default, which allows them.
            let flag = (*kind == "segment").then_some("<outlyingIntersections val=\"false\"/>");
            format!(
                "<element type=\"{kind}\" label=\"{label}\">{}</element>",
                flag.unwrap_or_default()
            )
        })
        .collect();
    points
        + &polygon("<input a0=\"A\" a1=\"B\" a2=\"C\" a3=\"D\"/><output a0=\"p\" a1=\"a\" a2=\"b\" a3=\"c\" a4=\"d\"/>")
        + &polygon("<input a0=\"E\" a1=\"F\" a2=\"G\" a3=\"H\"/><output a0=\"q\" a1=\"e\" a2=\"f\" a3=\"g\" a4=\"h\"/>")
        + "<command name=\"Union\"><input a0=\"p\" a1=\"q\"/>"
        + sizes
        + "<output "
        + &slots
        + "/></command>"
        + &elements
}

/// The outputs of `u = Union(p, q)` for two overlapping squares, as
/// `geomclip-union-001` records them.
const UNION_OUTPUTS: &[(&str, &str)] = &[
    ("u_{1}", "polygon"),
    ("I", "point"),
    ("J", "point"),
    ("K", "point"),
    ("L", "point"),
    ("M", "point"),
    ("N", "point"),
    ("O", "point"),
    ("P", "point"),
    ("i", "segment"),
    ("j", "segment"),
    ("k", "segment"),
    ("l", "segment"),
    ("m", "segment"),
    ("n", "segment"),
    ("r", "segment"),
    ("s", "segment"),
];
const UNION_SLOTS: &str = "{u_{1}, I, J, K, L, M, N, O, P, i, j, k, l, m, n, r, s}";

#[test]
fn a_union_command_names_its_outputs() {
    use geo_kernel::{script, Kind, Value};

    // the union gives as many outputs as the file names
    let r = ok(&union_file(
        ["3", "2", "8", "7"],
        UNION_OUTPUTS,
        "<outputSizes val=\"1,8,8\"/>",
    ));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(
        r.script.last().unwrap(),
        &format!("{UNION_SLOTS} = Union(p, q)")
    );
    let c = script::load(&r.script.join("\n")).unwrap();
    let area = |c: &geo_kernel::Construction| match c.value(c.id("u_{1}").unwrap()) {
        Value::Polygon { area } => area,
        other => panic!("{other:?}"),
    };
    assert_eq!(area(&c), 46.0);
    let m = c.id("M").unwrap();
    assert_eq!(c.value(m), Value::Point { x: 3.0, y: 5.0 });

    // the file was saved while the square was inside the rectangle: the
    // outputs that are undefined now keep their labels
    let r = ok(&union_file(
        ["1", "1", "5", "4"],
        UNION_OUTPUTS,
        "<outputSizes val=\"1,8,8\"/>",
    ));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(
        r.script.last().unwrap(),
        &format!("{UNION_SLOTS} = $clip(Union(p, q), 1, 8, 8)")
    );
    let mut c = script::load(&r.script.join("\n")).unwrap();
    assert_eq!(area(&c), 30.0);
    assert_eq!(c.kind(m), Kind::Point);
    assert_eq!(c.value(m), Value::Undefined);
    assert_eq!(c.value(c.id("r").unwrap()), Value::Undefined);
    // the square moves out: the slots fill, up to the seven vertices of
    // the union now
    c.move_point(c.id("F").unwrap(), 8.0, 1.0).unwrap();
    assert_eq!(area(&c), 32.0);
    assert_eq!(c.value(m), Value::Point { x: 0.0, y: 5.0 });
    assert_eq!(c.value(c.id("O").unwrap()), Value::Point { x: 6.0, y: 0.0 });
    assert_eq!(c.value(c.id("P").unwrap()), Value::Undefined);
    assert_eq!(
        c.value(c.id("r").unwrap()),
        Value::Segment {
            x1: 6.0,
            y1: 0.0,
            x2: 6.0,
            y2: 1.0
        }
    );
    assert_eq!(c.value(c.id("s").unwrap()), Value::Undefined);

    // an empty clip: the edge that is never labelled is an empty slot
    let r = ok(&union_file(
        ["20", "20", "24", "24"],
        &[("r_{1}", "polygon"), ("I", "point"), ("", "")],
        "<outputSizes val=\"1,1,1\"/>",
    )
    .replacen("Union", "IntersectPath", 1));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(r.script.last().unwrap(), "{r_{1}, I} = IntersectPath(p, q)");
    let c = script::load(&r.script.join("\n")).unwrap();
    assert_eq!(c.value(c.id("r_{1}").unwrap()), Value::Undefined);

    // a file that names fewer outputs than the union has vertices gives
    // the named ones their slots; the rest of the union stays unlabelled
    let r = ok(&union_file(["3", "2", "8", "7"], &UNION_OUTPUTS[..5], ""));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(
        r.script.last().unwrap(),
        "{u_{1}, I, J, K, L} = $clip(Union(p, q), 1, 4, 0)"
    );
    let c = script::load(&r.script.join("\n")).unwrap();
    assert_eq!(
        c.value(c.id("u_{1}").unwrap()),
        Value::Polygon { area: 46.0 }
    );
    assert!(c.id("M").is_none());
}

fn circle_file(cx: &str, r: &str, matrix: &str) -> String {
    free("A", cx, "0")
        + &format!("<element type=\"numeric\" label=\"r\"><value val=\"{r}\"/></element>")
        + "<command name=\"Circle\"><input a0=\"A\" a1=\"r\"/><output a0=\"k\"/></command>"
        + &format!("<element type=\"conic\" label=\"k\"><matrix {matrix}/></element>")
}

#[test]
fn a_circle_far_from_the_origin_is_compared_with_the_precision_of_its_matrix() {
    // centre (2000, 0): A2 = 2000^2 - r^2
    let m = |r2: f64| {
        format!(
            "A0=\"1\" A1=\"1\" A2=\"{}\" A3=\"0\" A4=\"-2000\" A5=\"0\"",
            4_000_000.0 - r2
        )
    };
    let same = ok(&circle_file("2000", "1", &m(1.0)));
    assert!(same.mismatched.is_empty(), "{:?}", same.mismatched);
    // r = 1.001 saved, r = 1 computed: reported, although the squared radius
    // differs by 0.002 only, far below 1e-9 of the 4e6 in the matrix
    let other = ok(&circle_file("2000", "1", &m(1.001 * 1.001)));
    assert_eq!(other.mismatched.len(), 1);
    assert_eq!(other.mismatched[0].label, "k");
    // a wrong centre is reported
    let moved = ok(&circle_file(
        "2000",
        "1",
        "A0=\"1\" A1=\"1\" A2=\"3996001\" A3=\"0\" A4=\"-1999.999\" A5=\"0\"",
    ));
    assert_eq!(moved.mismatched.len(), 1);
}

#[test]
fn a_tiny_saved_radius_stands_for_a_single_point_only_in_a_transform_image() {
    // A circle of radius 4e-5 around (1, 1): the matrix classifies afresh as
    // a single point (beta = -1.6e-9 is below the zero threshold).
    let tiny = "A0=\"1\" A1=\"1\" A2=\"1.9999999984\" A3=\"0\" A4=\"-1\" A5=\"-1\"";
    // A constructor circle computed with radius 0 against that saved matrix
    // is a mismatch: only a transformed matrix is classified again.
    let made = ok(&(free("A", "1", "1")
        + "<element type=\"numeric\" label=\"r\"><value val=\"0\"/></element>"
        + "<command name=\"Circle\"><input a0=\"A\" a1=\"r\"/><output a0=\"k\"/></command>"
        + &format!("<element type=\"conic\" label=\"k\"><matrix {tiny}/></element>")));
    assert_eq!(made.mismatched.len(), 1, "{:?}", made.mismatched);
    assert_eq!(made.mismatched[0].label, "k");
    // The image of that circle under a dilation by 2 is a single point of
    // radius 0 for GeoGebra and the kernel, while its saved matrix keeps the
    // radius 8e-5: it agrees.
    let image = ok(&(free("A", "1", "1")
        + "<element type=\"numeric\" label=\"r\"><value val=\"0.00004\"/></element>"
        + "<command name=\"Circle\"><input a0=\"A\" a1=\"r\"/><output a0=\"k\"/></command>"
        + &format!("<element type=\"conic\" label=\"k\"><matrix {tiny}/></element>")
        + "<element type=\"numeric\" label=\"f\"><value val=\"2\"/></element>"
        + "<command name=\"Dilate\"><input a0=\"k\" a1=\"f\"/><output a0=\"m\"/></command>"
        + "<element type=\"conic\" label=\"m\"><matrix A0=\"1\" A1=\"1\" \
           A2=\"7.9999999936\" A3=\"0\" A4=\"-2\" A5=\"-2\"/></element>"));
    assert!(image.mismatched.is_empty(), "{:?}", image.mismatched);
}

#[test]
fn defined_against_undefined_is_a_mismatch_both_ways() {
    // the kernel gives an undefined circle for a negative radius; the file
    // saved a defined one
    let r = ok(&circle_file(
        "0",
        "-1",
        "A0=\"1\" A1=\"1\" A2=\"-1\" A3=\"0\" A4=\"0\" A5=\"0\"",
    ));
    assert_eq!(r.mismatched.len(), 1, "{:?}", r.mismatched);
    // the kernel gives a defined circle; the file saved an undefined one
    let r = ok(&circle_file(
        "0",
        "1",
        "A0=\"NaN\" A1=\"NaN\" A2=\"NaN\" A3=\"0\" A4=\"0\" A5=\"0\"",
    ));
    assert_eq!(r.mismatched.len(), 1, "{:?}", r.mismatched);
    // a point at infinity saved, a finite midpoint computed
    let r = ok(&(free("A", "0", "0")
        + &free("B", "4", "2")
        + "<command name=\"Midpoint\"><input a0=\"A\" a1=\"B\"/><output a0=\"M\"/></command>\
           <element type=\"point\" label=\"M\"><coords x=\"1\" y=\"1\" z=\"0\"/></element>"));
    assert_eq!(r.mismatched.len(), 1);
    // nothing saved to judge by: no mismatch
    let r = ok(&(free("A", "0", "0")
        + &free("B", "4", "2")
        + "<command name=\"Midpoint\"><input a0=\"A\" a1=\"B\"/><output a0=\"M\"/></command>\
           <element type=\"point\" label=\"M\"/>"));
    assert!(r.mismatched.is_empty());
}

#[test]
fn a_saved_infinite_number_is_a_value_to_compare() {
    // GeoGebra keeps `1 / a` with `a = 0` defined and saves it as `Infinity`
    let saved = |value: &str| {
        ok(&format!(
            "<element type=\"numeric\" label=\"a\"><value val=\"0\"/></element>\
             <expression label=\"c\" exp=\"1 / a\" type=\"numeric\"/>\
             <element type=\"numeric\" label=\"c\"><value val=\"{value}\"/></element>"
        ))
    };
    let agreeing = saved("Infinity");
    assert_eq!(agreeing.script, ["a = $double(0)", "c = 1 / a"]);
    assert!(agreeing.skipped.is_empty());
    assert!(agreeing.mismatched.is_empty(), "{:?}", agreeing.mismatched);
    // the other infinity, a finite value and an undefined one all differ
    for value in ["-Infinity", "1", "NaN"] {
        let other = saved(value);
        assert_eq!(other.mismatched.len(), 1, "{value}");
        assert_eq!(other.mismatched[0].label, "c", "{value}");
    }
}

#[test]
fn outlying_intersections_are_read_where_the_reference_reads_them() {
    use geo_kernel::script::saved::Property;
    use geo_kernel::{script, Value};
    let segment = |label: &str, tag: &str| {
        format!(
            "<command name=\"Segment\"><input a0=\"A\" a1=\"B\"/><output a0=\"{label}\"/></command>\
             <element type=\"segment\" label=\"{label}\"><coords x=\"0\" y=\"4\" z=\"0\"/>{tag}</element>"
        )
    };
    let crossing = |point: &str, path: &str, saved: &str| {
        format!(
            "<command name=\"Intersect\"><input a0=\"{path}\" a1=\"g\"/><output a0=\"{point}\"/></command>\
             <element type=\"point\" label=\"{point}\"><coords x=\"{saved}\" y=\"0\" z=\"1\"/></element>"
        )
    };
    let tag = "<outlyingIntersections val=\"true\"/>";
    let body = free("A", "0", "0")
        + &free("B", "4", "0")
        + &free("C", "6", "-3")
        + &free("D", "6", "3")
        // The tag on another kind is ignored, as the reference reader does.
        + "<command name=\"Line\"><input a0=\"C\" a1=\"D\"/><output a0=\"g\"/></command>\
           <element type=\"line\" label=\"g\"><coords x=\"-6\" y=\"0\" z=\"36\"/>\
           <outlyingIntersections val=\"true\"/></element>"
        + &segment("p", tag)
        + &segment("q", "<outlyingIntersections val=\"false\"/>")
        + &segment("r", "")
        + &segment("v", "<outlyingIntersections val=\"yes\"/>")
        + &crossing("P", "p", "6")
        + &crossing("Q", "q", "NaN")
        + &crossing("R", "r", "6")
        + &crossing("V", "v", "NaN");
    let imported = ok(&body);
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    assert!(imported.notes.is_empty(), "{:?}", imported.notes);
    let line = |label: &str| {
        Property::OutlyingIntersections {
            label: label.into(),
            allowed: true,
        }
        .to_string()
    };
    let position = |text: &str| imported.script.iter().position(|l| l == text);
    // A saved `true` is restored, and a file without the tag is an old one,
    // which the reference reads as allowing them. Any other value is `false`.
    assert_eq!(position(&line("q")), None);
    assert_eq!(position(&line("v")), None);
    assert_eq!(position(&line("g")), None);
    for (label, point) in [("p", "P"), ("r", "R")] {
        let at = position(&line(label)).unwrap_or_else(|| panic!("no flag for `{label}`"));
        let made = imported
            .script
            .iter()
            .position(|l| l.starts_with(&format!("{label} = ")))
            .unwrap();
        let read = imported
            .script
            .iter()
            .position(|l| l.starts_with(&format!("{point} = ")))
            .unwrap();
        // The reference sets the flag while it reads the element, so an
        // intersection the file makes later already sees it.
        assert!(made < at && at < read, "{:?}", imported.script);
    }
    let c = script::load(&imported.script.join("\n")).unwrap();
    let value = |label: &str| c.value(c.id(label).unwrap());
    assert_eq!(value("P"), Value::Point { x: 6.0, y: 0.0 });
    assert_eq!(value("Q"), Value::Undefined);
    assert_eq!(value("R"), Value::Point { x: 6.0, y: 0.0 });
    assert_eq!(value("V"), Value::Undefined);
}

/// `restore_outlying_early`: the image of a segment takes the flag of its
/// original when it is made, and its element then sets the saved value.
#[test]
fn a_saved_outlying_flag_of_an_image_replaces_the_inherited_one() {
    use geo_kernel::script;
    let image = |label: &str, tag: &str| {
        format!(
            "<command name=\"Reflect\"><input a0=\"s\" a1=\"C\"/><output a0=\"{label}\"/></command>\
             <element type=\"segment\" label=\"{label}\"><coords x=\"0\" y=\"-4\" z=\"0\"/>{tag}</element>"
        )
    };
    let flag = |value: &str| format!("<outlyingIntersections val=\"{value}\"/>");
    for source in ["true", "false"] {
        let body = free("A", "0", "0")
            + &free("B", "4", "0")
            + &free("C", "0", "0")
            + &format!(
                "<command name=\"Segment\"><input a0=\"A\" a1=\"B\"/><output a0=\"s\"/></command>\
                 <element type=\"segment\" label=\"s\"><coords x=\"0\" y=\"4\" z=\"0\"/>{}</element>",
                flag(source)
            )
            + &image("t", &flag("false"))
            + &image("u", &flag("true"))
            + &image("w", "");
        let imported = ok(&body);
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        // the script that the import writes has the saved values
        let c = script::load(&imported.script.join("\n")).unwrap();
        let allowed = |label: &str| c.allow_outlying_intersections(c.id(label).unwrap());
        assert_eq!(
            [allowed("s"), allowed("t"), allowed("u"), allowed("w")],
            [source == "true", false, true, true]
        );
    }
}

#[test]
fn presentation_tags_are_kept_as_the_saved_style() {
    use geo_import::export::{
        DynamicColor, Fill, LineStyle, ObjectStyle, Rounding, SliderAnimation, SliderFlags,
        SliderLayout,
    };
    let r = ok(
        "<element type=\"numeric\" label=\"r\"><value val=\"0.5\"/></element>\
         <element type=\"point\" label=\"A\"><coords x=\"1\" y=\"2\" z=\"1\"/>\
         <show object=\"true\" label=\"false\" ev=\"3\"/>\
         <objColor r=\"10\" g=\"20\" b=\"30\" alpha=\"0.25\" dynamicr=\"r\" dynamicg=\"\" \
         dynamicb=\"1 - r\" dynamica=\"r\" colorSpace=\"2\" fillType=\"8\" hatchAngle=\"60\" \
         hatchDistance=\"12\" fillSymbol=\"*\" inverseFill=\"true\"/>\
         <bgColor r=\"1\" g=\"2\" b=\"3\" alpha=\"128\"/>\
         <layer val=\"4\"/><labelMode val=\"3\"/><tooltipMode val=\"2\"/>\
         <trace val=\"true\"/><decoration type=\"2\"/><ordering val=\"2.5\"/>\
         <lineStyle thickness=\"7\" type=\"15\" typeHidden=\"2\" opacity=\"99\"/>\
         <fixed val=\"true\"/><selectionAllowed val=\"false\"/><auxiliary val=\"true\"/>\
         <caption val=\"Start\"/><pointSize val=\"7\"/><pointStyle val=\"3\"/>\
         <animation step=\"r\" speed=\"2\" type=\"3\" playing=\"false\"/></element>\
         <element type=\"numeric\" label=\"a\"><value val=\"1\"/>\
         <slider min=\"0\" max=\"5\" width=\"150\" x=\"20\" y=\"40\" fixed=\"true\" \
         horizontal=\"false\" showAlgebra=\"true\" absoluteScreenLocation=\"true\"/></element>\
         <expression label=\"t\" exp=\"&quot;note&quot;\"/>\
         <element type=\"text\" label=\"t\"><decimals val=\"4\"/></element>\
         <element type=\"point\" label=\"B\"><coords x=\"0\" y=\"0\" z=\"1\"/></element>",
    );
    assert_eq!(
        r.object_styles["A"],
        ObjectStyle {
            caption: "Start".into(),
            show_label: Some(false),
            views: Some(3),
            ordering: Some(2.5),
            layer: Some(4),
            label_mode: Some(3),
            tooltip_mode: Some(2),
            color: Some([10, 20, 30]),
            alpha: Some(0.25),
            fill: Some(Box::new(Fill {
                pattern: 8,
                hatch: Some([60, 12]),
                symbol: Some("*".into()),
                inverse: Some(true),
                image: None,
                image_name: None,
            })),
            // An empty channel is 0, as the reference reader fills it in.
            dynamic_color: Some(Box::new(DynamicColor {
                red: "r".into(),
                green: "0".into(),
                blue: "1 - r".into(),
                alpha: Some("r".into()),
                space: 2,
            })),
            background: Some([1, 2, 3, 128]),
            line: Some(LineStyle {
                kind: 15,
                thickness: Some(7),
                hidden_kind: Some(2),
                opacity: Some(99),
                draw_arrow: None,
            }),
            point_size: Some(7),
            point_style: Some(3),
            fixed: Some(true),
            auxiliary: Some(true),
            selection_allowed: Some(false),
            trace: Some(true),
            decoration: Some(2),
            animation: Some(Box::new(SliderAnimation {
                step: Some("r".into()),
                speed: Some("2".into()),
                mode: 3,
                playing: false,
            })),
            ..ObjectStyle::default()
        }
    );
    assert_eq!(
        r.object_styles["a"].slider,
        Some(Box::new(SliderLayout {
            absolute: true,
            position: Some([20.0, 40.0]),
            width: Some(150.0),
            flags: Some(SliderFlags {
                fixed: true,
                show_algebra: true,
                horizontal: false,
            }),
        }))
    );
    assert_eq!(r.object_styles["t"].rounding, Some(Rounding::Decimals(4)));
    // An object without any tag still has an entry: its tags stay left out,
    // but for the layer of `A`, the highest used before it.
    assert_eq!(
        r.object_styles["B"],
        ObjectStyle {
            untagged: true,
            layer: Some(4),
            ..ObjectStyle::default()
        }
    );
    // Without a `<show>` tag there are no view bits.
    assert_eq!(r.object_styles["a"].views, None);
    assert!(!r.object_styles["A"].untagged);
    // The reference reader hides an object its element tag creates until a
    // `<show>` tag says otherwise (`ConsElementXMLHandler`).
    assert_eq!(r.hidden, ["r", "a", "B"]);
}

#[test]
fn expressions_the_kernel_does_not_evaluate_are_not_kept() {
    let r = ok(
        "<element type=\"point\" label=\"B\"><coords x=\"0\" y=\"0\" z=\"1\"/></element>\
         <element type=\"point\" label=\"A\"><coords x=\"1\" y=\"2\" z=\"1\"/>\
         <objColor r=\"10\" g=\"20\" b=\"30\" alpha=\"0\" \
         dynamicr=\"Execute[{&quot;Delete[B]&quot;}]\" dynamicg=\"1\" dynamicb=\"missing\"/>\
         <animation step=\"RunClickScript[A]\" speed=\"x(B) + 1\" type=\"1\"/></element>",
    );
    let style = &r.object_styles["A"];
    assert_eq!(style.color, Some([10, 20, 30]));
    assert_eq!(style.dynamic_color, None);
    let animation = style.animation.as_deref().unwrap();
    assert_eq!(animation.step, None);
    assert_eq!(animation.speed.as_deref(), Some("x(B) + 1"));
    let notes = r.notes.join("\n");
    assert!(notes.contains("dynamic colour of `A`"), "{notes}");
    assert!(notes.contains("animation step of `A`"), "{notes}");
}

#[test]
fn style_arithmetic_over_undefined_inputs_is_kept() {
    // `a` is negative when the file is read, so `Q` is undefined: the
    // expressions have no value right now, but the kernel evaluates them.
    let r = ok(
        "<element type=\"numeric\" label=\"a\"><value val=\"-1\"/></element>\
         <expression label=\"Q\" exp=\"(sqrt(a), 0)\" type=\"point\"/>\
         <element type=\"point\" label=\"Q\"><coords x=\"NaN\" y=\"NaN\" z=\"NaN\"/></element>\
         <element type=\"point\" label=\"A\"><coords x=\"1\" y=\"2\" z=\"1\"/>\
         <objColor r=\"10\" g=\"20\" b=\"30\" alpha=\"0\" \
         dynamicr=\"x(Q) / 10\" dynamicg=\"sqrt(a)\" dynamicb=\"1\"/>\
         <animation step=\"sqrt(a)\" speed=\"x(Q) + 1\" type=\"1\"/></element>\
         <element type=\"point\" label=\"B\"><coords x=\"1\" y=\"2\" z=\"1\"/>\
         <animation step=\"Sum(Sequence(k, k, 1, 10))\" speed=\"a := 3\" type=\"1\"/></element>",
    );
    let style = &r.object_styles["A"];
    let dynamic = style.dynamic_color.as_deref().unwrap();
    assert_eq!(
        [&dynamic.red, &dynamic.green, &dynamic.blue].map(String::as_str),
        ["x(Q) / 10", "sqrt(a)", "1"]
    );
    let animation = style.animation.as_deref().unwrap();
    assert_eq!(animation.step.as_deref(), Some("sqrt(a)"));
    assert_eq!(animation.speed.as_deref(), Some("x(Q) + 1"));
    let animation = r.object_styles["B"].animation.as_deref().unwrap();
    assert_eq!(
        animation.step.as_deref(),
        Some("Sum(Sequence(k, k, 1, 10))")
    );
    assert_eq!(animation.speed, None);
    let notes = r.notes.join("\n");
    assert!(!notes.contains("of `A`"), "{notes}");
    assert!(!notes.contains("animation step of `B`"), "{notes}");
    assert!(notes.contains("animation speed of `B`"), "{notes}");
}

/// One styled conic `k` and one slider `n`, with the given tags.
fn styled(conic: &str, slider: &str) -> Imported {
    ok(&format!(
        "{}{}<command name=\"Circle\"><input a0=\"A\" a1=\"B\"/><output a0=\"k\"/></command>\
         <element type=\"conic\" label=\"k\">{conic}</element>\
         <element type=\"numeric\" label=\"n\"><value val=\"2\"/>{slider}</element>",
        free("A", "1", "2"),
        free("B", "3", "1"),
    ))
}

/// `ConsElementXMLHandler.handleObjColor` reads the hatch angle, the hatch
/// distance, the fill pattern and the opacity outside any guard: a missing
/// or malformed one makes the reference reader give up the file, and the
/// import refuses it the same way.
#[test]
fn a_fill_the_reference_reader_cannot_read_refuses_the_file() {
    use geo_import::export::Fill;
    let refused = |tag: &str| {
        let body = format!(
            "{}{}<command name=\"Circle\"><input a0=\"A\" a1=\"B\"/><output a0=\"k\"/></command>\
             <element type=\"conic\" label=\"k\">{tag}</element>",
            free("A", "1", "2"),
            free("B", "3", "1"),
        );
        match import(file(&body).as_bytes()) {
            Err(e) => e.to_string().contains("`<objColor>` of `k`"),
            Ok(_) => false,
        }
    };
    for tag in [
        "<objColor r=\"10\" g=\"20\" b=\"30\" alpha=\"0.5\" hatchAngle=\"abc\" hatchDistance=\"7\" fillType=\"2\" inverseFill=\"true\"/>",
        "<objColor r=\"10\" g=\"20\" b=\"30\" alpha=\"0.5\" hatchAngle=\"60\" fillType=\"2\" inverseFill=\"true\"/>",
        "<objColor r=\"10\" g=\"20\" b=\"30\" alpha=\"0.5\" hatchAngle=\"60\" hatchDistance=\"7\" fillType=\"-1\" fillSymbol=\"x\"/>",
        "<objColor r=\"10\" g=\"20\" b=\"30\" alpha=\"abc\" fillType=\"3\"/>",
    ] {
        assert!(refused(tag), "{tag}");
    }
    // A complete tag reads everything.
    let r = styled(
        "<objColor r=\"10\" g=\"20\" b=\"30\" alpha=\"0.5\" hatchAngle=\"60\" hatchDistance=\"7\" fillType=\"2\"/>",
        "",
    );
    let style = &r.object_styles["k"];
    assert_eq!(style.color, Some([10, 20, 30]));
    assert_eq!(
        style.fill.as_deref(),
        Some(&Fill {
            pattern: 2,
            hatch: Some([60, 7]),
            symbol: None,
            inverse: None,
            image: None,
            image_name: None,
        })
    );
    assert_eq!(style.alpha, Some(0.5));
}

#[test]
fn colour_channels_keep_their_low_byte() {
    let r = styled(
        "<objColor r=\"300\" g=\"-1\" b=\"256\" alpha=\"0.5\"/>\
         <bgColor r=\"300\" g=\"20\" b=\"30\" alpha=\"300\"/>",
        "",
    );
    let style = &r.object_styles["k"];
    assert_eq!(style.color, Some([44, 255, 0]));
    assert_eq!(style.background, Some([44, 20, 30, 44]));
    // A channel that is no 32 bit integer leaves the whole tag unread.
    let r = styled("<objColor r=\"1e2\" g=\"0\" b=\"0\" alpha=\"0.5\"/>", "");
    assert_eq!(r.object_styles["k"].color, None);
    assert_eq!(r.object_styles["k"].alpha, None);
}

#[test]
fn a_line_style_is_read_pattern_first_and_keeps_any_thickness() {
    use geo_import::export::LineStyle;
    let line = |tag: &str| styled(tag, "").object_styles["k"].line;
    // Without a dash pattern nothing is set, not even the thickness.
    assert_eq!(line("<lineStyle thickness=\"7\"/>"), None);
    // The pattern alone is set; the reader stops at the missing thickness.
    assert_eq!(
        line("<lineStyle type=\"20\" typeHidden=\"2\" opacity=\"90\"/>"),
        Some(LineStyle {
            kind: 20,
            ..LineStyle::default()
        })
    );
    // The thickness has no upper bound; a negative one is 0.
    assert_eq!(
        line("<lineStyle thickness=\"300\" type=\"10\"/>")
            .unwrap()
            .thickness,
        Some(300)
    );
    assert_eq!(
        line("<lineStyle thickness=\"-4\" type=\"10\"/>")
            .unwrap()
            .thickness,
        Some(0)
    );
    // A hidden pattern that is no number stops the reader before the opacity.
    assert_eq!(
        line("<lineStyle thickness=\"3\" type=\"10\" typeHidden=\"x\" opacity=\"90\" drawArrow=\"true\"/>"),
        Some(LineStyle {
            kind: 10,
            thickness: Some(3),
            ..LineStyle::default()
        })
    );
    assert_eq!(
        line("<lineStyle thickness=\"3\" type=\"10\" opacity=\"90\" drawArrow=\"true\"/>"),
        Some(LineStyle {
            kind: 10,
            thickness: Some(3),
            hidden_kind: None,
            opacity: Some(90),
            draw_arrow: Some(true),
        })
    );
}

#[test]
fn a_slider_tag_is_read_up_to_the_number_the_reference_reader_stops_at() {
    use geo_import::export::{SliderFlags, SliderLayout};
    let layout = |tag: &str| *styled("", tag).object_styles["n"].slider.clone().unwrap();
    // Without a width the flags after it are not read.
    assert_eq!(
        layout("<slider min=\"0\" max=\"5\" x=\"10\" y=\"10\" fixed=\"true\" horizontal=\"false\" showAlgebra=\"true\"/>"),
        SliderLayout {
            absolute: false,
            position: Some([10.0, 10.0]),
            width: None,
            flags: None,
        }
    );
    // The reference reads `NaN` as a width.
    let nan = layout("<slider min=\"0\" max=\"5\" x=\"10\" y=\"10\" width=\"NaN\" fixed=\"true\" horizontal=\"false\" showAlgebra=\"true\"/>");
    assert!(nan.width.is_some_and(f64::is_nan));
    assert_eq!(
        nan.flags,
        Some(SliderFlags {
            fixed: true,
            show_algebra: true,
            horizontal: false,
        })
    );
    // A position without `y` stops the reader before the width.
    assert_eq!(
        layout(
            "<slider min=\"0\" max=\"5\" absoluteScreenLocation=\"true\" x=\"10\" width=\"100\"/>"
        ),
        SliderLayout {
            absolute: true,
            ..SliderLayout::default()
        }
    );
    // The bounds are read before any of this.
    let r = styled("", "<slider min=\"0\" max=\"5\" x=\"10\"/>");
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    assert_eq!(c.slider_bounds(c.id("n").unwrap()), [Some(0.0), Some(5.0)]);
}

#[test]
fn a_show_tag_shows_only_what_it_says() {
    // Without `object="true"` the reference reader hides the object and the
    // label follows `label`; earlier versions of the importer showed an
    // object unless the tag said `false`.
    let r = ok("<element type=\"point\" label=\"A\"><show label=\"true\"/>\
         <coords x=\"1\" y=\"2\" z=\"1\"/></element>\
         <element type=\"point\" label=\"B\"><show object=\"yes\"/>\
         <coords x=\"1\" y=\"2\" z=\"1\"/></element>\
         <element type=\"point\" label=\"C\"><show object=\"true\"/>\
         <coords x=\"1\" y=\"2\" z=\"1\"/></element>\
         <element type=\"point\" label=\"D\"><coords x=\"1\" y=\"2\" z=\"1\"/></element>");
    // No tag at all hides an object that its element tag creates.
    assert_eq!(r.hidden, ["A", "B", "D"]);
    assert_eq!(r.object_styles["A"].show_label, Some(true));
    assert_eq!(r.object_styles["C"].show_label, Some(false));
    assert!(r.object_styles["D"].untagged);
}

#[test]
fn a_style_expression_the_kernel_cannot_evaluate_is_reported() {
    let r = ok(
        "<element type=\"numeric\" label=\"n\"><value val=\"2\"/></element>\
         <element type=\"point\" label=\"A\"><coords x=\"1\" y=\"2\" z=\"1\"/>\
         <animation step=\"n / 4\" speed=\"Limit[x^2, 2]\" type=\"1\" playing=\"false\"/></element>",
    );
    let animation = r.object_styles["A"].animation.clone().unwrap();
    assert_eq!(animation.step.as_deref(), Some("n / 4"));
    assert_eq!(animation.speed, None);
    assert!(
        r.notes
            .iter()
            .any(|note| note.starts_with("animation speed of `A`:")),
        "{:?}",
        r.notes
    );
}

/// The reference's reader sets a slider's expression endpoints while it
/// reads the slider, so an optimizer saved after it searches at once; a
/// recorded reload gives `m = 3`, and `m = 2` after `w = 1`.
#[test]
fn an_optimizer_over_a_slider_with_expression_endpoints_searches_after_import() {
    use geo_kernel::{script, Value};

    let imported = ok(
        r#"<element type="numeric" label="b"><value val="6"/></element>
           <element type="numeric" label="a"><value val="2"/><slider min="0" max="b"/></element>
           <element type="numeric" label="w"><value val="2"/></element>
           <expression label="f" exp="(a - w - 1)^2"/>
           <element type="numeric" label="f"><value val="1"/></element>
           <command name="Minimize"><input a0="f" a1="a"/><output a0="m"/></command>
           <element type="numeric" label="m"><value val="3"/></element>"#,
    );
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let mut c = script::load(&imported.script.join("\n")).unwrap();
    let m = |c: &geo_kernel::Construction| match c.value(c.id("m").unwrap()) {
        Value::Number(v) => v,
        other => panic!("the optimizer is {other:?}"),
    };
    assert!((m(&c) - 3.0).abs() < 1e-6, "{}", m(&c));
    let w = c.id("w").unwrap();
    c.set_number(w, 1.0).unwrap();
    assert!((m(&c) - 2.0).abs() < 1e-6, "{}", m(&c));
}

#[test]
fn the_set_operators_survive_a_file_round_trip() {
    use geo_import::export::{ggb, Definition, Presentation};
    let lines = [
        "a = 2",
        "l = {1, 2, 3}",
        "b = a ∈ l",
        "c = {1, 2} ⊆ l",
        "d = {1, 2} ⊂ l",
        "e = l \\ {2}",
        "f = {1} ⊆ {1, 2} ⊆ l",
        "g = l \\ {2} \\ {1}",
        "h = {1, 2} \\ ({2} \\ {1})",
        "t = Text(b, false)",
        "u = FormulaText(g, false)",
    ];
    let c = geo_kernel::script::load(&lines.join("\n")).unwrap();
    let outputs: Vec<Vec<String>> = lines
        .iter()
        .map(|line| vec![line.split(" = ").next().unwrap().to_owned()])
        .collect();
    let definitions: Vec<Definition> = lines
        .iter()
        .zip(&outputs)
        .map(|(line, outputs)| Definition { line, outputs })
        .collect();
    let bytes = ggb(&c, definitions, &Presentation::default()).unwrap();
    // the expressions are saved as written, the backslash unescaped (the
    // writer also states the boolean type, which GeoGebra leaves out)
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains(r#"<expression label="b" exp="a ∈ l" type="boolean"/>"#));
    assert!(xml.contains(r#"<expression label="f" exp="{1} ⊆ {1, 2} ⊆ l" type="boolean"/>"#));
    assert!(xml.contains(r#"<expression label="h" exp="{1, 2} \ ({2} \ {1})" type="list"/>"#));
    let imported = import(&bytes).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let definitions: Vec<&str> = imported
        .script
        .iter()
        .filter(|line| !line.starts_with('$'))
        .map(String::as_str)
        .collect();
    assert_eq!(definitions, lines);
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    let value = |label: &str| c.value(c.id(label).unwrap());
    assert_eq!(value("b"), geo_kernel::Value::Bool(true));
    assert_eq!(value("c"), geo_kernel::Value::Bool(true));
    assert_eq!(value("d"), geo_kernel::Value::Bool(true));
    assert_eq!(value("f"), geo_kernel::Value::Bool(true));
    let list = |label: &str| c.elements(c.id(label).unwrap()).unwrap().len();
    assert_eq!((list("e"), list("g"), list("h")), (2, 1, 1));
    assert_eq!(c.text(c.id("t").unwrap()), Some("a ∈ l"));
    assert_eq!(
        c.text(c.id("u").unwrap()),
        Some(r"l \setminus \left\{2\right\} \setminus \left\{1\right\}")
    );
    // GeoGebra's own spelling: no type on a boolean, a list with its element
    let r = ok(
        "<element type=\"numeric\" label=\"a\"><value val=\"4\"/></element>\
         <expression label=\"l\" exp=\"{1, 2, 3}\"/><element type=\"list\" label=\"l\"/>\
         <expression label=\"b\" exp=\"a ∈ l\"/><element type=\"boolean\" label=\"b\"/>\
         <expression label=\"c\" exp=\"{1, 2} ⊆ l\"/>\
         <element type=\"boolean\" label=\"c\"/>\
         <expression label=\"d\" exp=\"l \\ {2}\" type=\"list\"/>\
         <element type=\"list\" label=\"d\"/>",
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    assert_eq!(c.value(c.id("b").unwrap()), geo_kernel::Value::Bool(false));
    assert_eq!(
        c.value(c.id("d").unwrap()),
        geo_kernel::Value::List { len: 2 }
    );
}

#[test]
fn the_line_operators_survive_a_file_round_trip() {
    use geo_import::export::{ggb, Definition, Presentation};
    let lines = [
        "A = (0, 0)",
        "B = (2, 0)",
        "C = (0, 3)",
        "g = Line(A, B)",
        "h = Line(A, C)",
        "k = Line(B, C)",
        "P = (1, 2)",
        "u = Vector(P)",
        "v = Vector(A, B)",
        "ba = g ∥ h",
        "bb = g ⟂ h",
        "bc = g ∥ h ⟂ k",
        "bd = (g ∥ h) ∈ {true}",
        "be = If(true, g, h) ∥ g",
        "ca = u ⊗ v",
        "cb = u ⊗ v + 1",
        "cc = (u ⊗ v) (v ⊗ u)",
        "cd = g ⟂ Line(A, C)",
        "da = {g, h} ∥ g",
        "t = Text(bc, false)",
        "tl = FormulaText(u ⊗ v + 1, false, true)",
        "la = LaTeX(da)",
    ];
    let c = geo_kernel::script::load(&lines.join("\n")).unwrap();
    let outputs: Vec<Vec<String>> = lines
        .iter()
        .map(|line| vec![line.split(" = ").next().unwrap().to_owned()])
        .collect();
    let definitions: Vec<Definition> = lines
        .iter()
        .zip(&outputs)
        .map(|(line, outputs)| Definition { line, outputs })
        .collect();
    let bytes = ggb(&c, definitions, &Presentation::default()).unwrap();
    // the expressions are saved as written
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains(r#"<expression label="ba" exp="g ∥ h" type="boolean"/>"#));
    assert!(xml.contains(r#"<expression label="bc" exp="g ∥ h ⟂ k" type="boolean"/>"#));
    assert!(xml.contains(r#"<expression label="cc" exp="(u ⊗ v) (v ⊗ u)" type="numeric"/>"#));
    let imported = import(&bytes).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let definitions: Vec<&str> = imported
        .script
        .iter()
        .filter(|line| !line.starts_with('$'))
        .map(String::as_str)
        .collect();
    assert_eq!(definitions, lines);
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    let value = |label: &str| c.value(c.id(label).unwrap());
    assert_eq!(value("ba"), geo_kernel::Value::Bool(false));
    assert_eq!(value("bb"), geo_kernel::Value::Bool(true));
    assert_eq!(value("bc"), geo_kernel::Value::Bool(false));
    assert_eq!(value("bd"), geo_kernel::Value::Bool(false));
    assert_eq!(value("be"), geo_kernel::Value::Bool(true));
    assert!(matches!(value("ca"), geo_kernel::Value::Number(v) if v == -4.0));
    assert!(matches!(value("cb"), geo_kernel::Value::Number(v) if v == -3.0));
    assert!(matches!(value("cc"), geo_kernel::Value::Number(v) if v == -16.0));
    assert_eq!(value("cd"), geo_kernel::Value::Bool(true));
    let list = |label: &str| c.elements(c.id(label).unwrap()).unwrap().len();
    assert_eq!(list("da"), 2);
    assert_eq!(c.text(c.id("t").unwrap()), Some("g ∥ h ⟂ k"));
    assert_eq!(c.text(c.id("tl").unwrap()), Some(r"u \otimes v + 1"));
    assert_eq!(c.text(c.id("la").unwrap()), Some(r"\left\{1,\;0\right\}"));
    // the booleans follow a move of a point after the import
    let mut c = c;
    c.move_point(c.id("C").unwrap(), 4.0, 0.0).unwrap();
    assert_eq!(c.value(c.id("ba").unwrap()), geo_kernel::Value::Bool(true));
    assert_eq!(c.value(c.id("bb").unwrap()), geo_kernel::Value::Bool(false));
    assert_eq!(c.value(c.id("be").unwrap()), geo_kernel::Value::Bool(true));
    assert_eq!(c.value(c.id("bc").unwrap()), geo_kernel::Value::Bool(false));
    assert!(matches!(c.value(c.id("ca").unwrap()), geo_kernel::Value::Number(v) if v == -4.0));
    // GeoGebra's own spelling of the operators, without a type on a boolean
    let r = ok(
        "<element type=\"point\" label=\"A\"><coords x=\"0\" y=\"0\" z=\"1\"/></element>\
         <element type=\"point\" label=\"B\"><coords x=\"2\" y=\"0\" z=\"1\"/></element>\
         <command name=\"Line\"><input a0=\"A\" a1=\"B\"/><output a0=\"f\"/></command>\
         <element type=\"line\" label=\"f\"/>\
         <expression label=\"b\" exp=\"f ‖ f\"/><element type=\"boolean\" label=\"b\"/>\
         <expression label=\"c\" exp=\"f ⊥ f\"/><element type=\"boolean\" label=\"c\"/>\
         <expression label=\"d\" exp=\"(1, 2) ⊗ (3, 4)\"/>\
         <element type=\"numeric\" label=\"d\"/>",
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    assert_eq!(c.value(c.id("b").unwrap()), geo_kernel::Value::Bool(true));
    assert_eq!(c.value(c.id("c").unwrap()), geo_kernel::Value::Bool(false));
    assert!(matches!(c.value(c.id("d").unwrap()), geo_kernel::Value::Number(v) if v == -2.0));
}

/// A file before format 3.3 gives its points the point style of its view
/// (`ConsElementXMLHandler.updatePointStyle`), `POINT_STYLE_DOT` when the view
/// names none; a later format keeps the style each point saves.
#[test]
fn an_old_file_gives_its_points_the_style_of_the_view() {
    let points = free("A", "1", "2")
        + "<element type=\"point\" label=\"B\"><coords x=\"3\" y=\"4\" z=\"1\"/>\
           <pointStyle val=\"-1\"/></element>"
        + "<element type=\"point\" label=\"C\"><coords x=\"5\" y=\"6\" z=\"1\"/>\
           <pointStyle val=\"4\"/></element>";
    let style = |text: String, label: &str| {
        import(text.as_bytes()).unwrap().object_styles[label].point_style
    };
    let old = |view: &str| {
        format!(
            "<geogebra format=\"3.2\"><euclidianView>{view}</euclidianView>\
             <construction>{points}</construction></geogebra>"
        )
    };
    let named = old("<evSettings axes=\"true\" grid=\"false\" pointStyle=\"2\"/>");
    assert_eq!(style(named.clone(), "A"), Some(2));
    assert_eq!(style(named.clone(), "B"), Some(2));
    assert_eq!(style(named, "C"), Some(4));
    let unnamed = old("<evSettings axes=\"true\" grid=\"false\"/>");
    assert_eq!(style(unnamed.clone(), "A"), Some(0));
    assert_eq!(style(unnamed, "B"), Some(0));
    let current = format!(
        "<geogebra format=\"5.0\"><euclidianView>\
         <evSettings axes=\"true\" grid=\"false\" pointStyle=\"2\"/></euclidianView>\
         <construction>{points}</construction></geogebra>"
    );
    assert_eq!(style(current.clone(), "A"), None);
    assert_eq!(style(current, "C"), Some(4));

    // The export writes the style the points have, not `-1`.
    let r = import(old("<evSettings pointStyle=\"2\"/>").as_bytes()).unwrap();
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let outputs: Vec<Vec<String>> = ["A", "B", "C"].map(|l| vec![l.to_owned()]).into();
    let options = geo_import::export::Presentation {
        object_styles: r
            .object_styles
            .iter()
            .map(|(l, s)| (l.as_str(), s))
            .collect(),
        ..Default::default()
    };
    let definitions = r
        .script
        .iter()
        .zip(&outputs)
        .map(|(line, outputs)| geo_import::export::Definition { line, outputs });
    let bytes = geo_import::export::ggb(&c, definitions, &options).unwrap();
    let again = import(&bytes).unwrap();
    for (label, expected) in [("A", 2), ("B", 2), ("C", 4)] {
        assert_eq!(
            again.object_styles[label].point_style,
            Some(expected),
            "{label}"
        );
    }
}

#[test]
fn a_number_parsed_from_a_text_is_saved_and_reopened() {
    let script = ["txt = \"6\"", "n = ParseToNumber(txt)"];
    let mut c = geo_kernel::Construction::new();
    for line in script {
        geo_kernel::script::exec(&mut c, line).unwrap();
    }
    let outputs = [vec!["txt".to_owned()], vec!["n".to_owned()]];
    let definitions = script
        .iter()
        .zip(&outputs)
        .map(|(line, outputs)| geo_import::export::Definition { line, outputs });
    let bytes = geo_import::export::ggb(&c, definitions, &Default::default()).unwrap();
    let again = geo_import::import(&bytes).unwrap();
    assert!(again.skipped.is_empty(), "{:?}", again.skipped);
    let mut c = geo_kernel::Construction::new();
    for line in &again.script {
        geo_kernel::script::exec(&mut c, line).unwrap();
    }
    assert_eq!(c.value(c.id("n").unwrap()), geo_kernel::Value::Number(6.0));
}

/// `ConstructionDefaults.setMaxLayerUsed`: an object without a `<layer>` tag
/// takes the highest layer of the tags read before it was made. The outputs
/// of a command are made before the element tag of the first of them.
#[test]
fn an_object_without_a_layer_tag_takes_the_highest_layer_used_before_it() {
    let r = ok(&(free("A", "0", "0")
        + &free("B", "1", "0")
        + "<command name=\"Segment\"><input a0=\"A\" a1=\"B\"/><output a0=\"s\"/></command>\
           <element type=\"segment\" label=\"s\"><layer val=\"3\"/></element>"
        + &free("C", "2", "0")
        + "<command name=\"Segment\"><input a0=\"A\" a1=\"C\"/><output a0=\"t\"/></command>\
           <element type=\"segment\" label=\"t\"><layer val=\"1\"/></element>"
        + &free("D", "3", "0")
        + "<command name=\"Segment\"><input a0=\"A\" a1=\"D\"/><output a0=\"u\"/></command>\
           <element type=\"segment\" label=\"u\"><layer val=\"9\"/></element>"
        + &free("E", "4", "0")));
    let layer = |label: &str| r.object_styles.get(label).and_then(|style| style.layer);
    assert_eq!(layer("A"), None);
    assert_eq!(layer("B"), None);
    assert_eq!(layer("s"), Some(3));
    assert_eq!(layer("C"), Some(3));
    // A lower tag does not lower the highest layer used.
    assert_eq!(layer("t"), Some(1));
    assert_eq!(layer("D"), Some(3));
    // A new object goes at most on layer 8.
    assert_eq!(layer("E"), Some(8));
    assert!(r
        .script
        .iter()
        .any(|line| line.starts_with("$drawingStyle(_44, 3,")));
}

/// `ConsElementXMLHandler.handleExtraTag` throws on a chart tag of a known
/// key whose numbers it cannot read, and the reference reader gives up the
/// file; the import refuses it. An empty attribute or an unknown key is
/// passed over.
#[test]
fn a_chart_tag_the_reference_reader_cannot_read_refuses_the_file() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../golden/ggb/saved/saved-property-review-001.xml"
    );
    let source = std::fs::read_to_string(path).unwrap();
    let tag = r#"<tag key="barFillType" barNumber="2" value="1"/>"#;
    assert!(source.contains(tag));
    let with = |replacement: &str| import(source.replacen(tag, replacement, 1).as_bytes());
    for refused in [
        r#"<tag key="barFillType" barNumber="2" value="invalid"/>"#,
        r#"<tag key="barFillType" barNumber="2" value="10"/>"#,
        r#"<tag key="barFillType" barNumber="x" value="1"/>"#,
        r#"<tag key="barAlpha" barNumber="2" value="half"/>"#,
        r#"<tag key="barHatchAngle" barNumber="2" value="1.5"/>"#,
        r#"<tag key="barColor" barNumber="2" value="rgba(1,2)"/>"#,
        r#"<tag key="barSymbol" value="x"/>"#,
        r#"<tag barNumber="2" value="1"/>"#,
    ] {
        let error = with(refused).map(|_| ()).unwrap_err().to_string();
        assert!(error.contains("`<tag>` of `pie`"), "{refused}: {error}");
    }
    for read in [
        r#"<tag key="barFillType" barNumber="2" value=""/>"#,
        r#"<tag key="barAlpha" barNumber="2" value="0x1.0p-1"/>"#,
        r#"<tag key="barColor" barNumber="2" value="rgba(1,2,3,1)"/>"#,
        r#"<tag key="unknown" barNumber="x" value="y"/>"#,
        r#"<tag key="" value="1"/>"#,
    ] {
        assert!(with(read).is_ok(), "{read}");
    }
}

/// `GeoElement.setLineThickness` keeps any thickness of a file; the 13 of
/// `MAX_LINE_WIDTH` bounds only the slider of the properties window.
#[test]
fn a_line_keeps_a_thickness_above_the_slider_range() {
    let r = styled("<lineStyle thickness=\"40\" type=\"0\"/>", "");
    assert!(r
        .script
        .iter()
        .any(|line| line.starts_with("$drawingStyle(_6b, 0, ") && line.contains(", 40")));
}

/// A comparison chain in the body of a dependent function is the whole
/// body, not the part after its last `=` (`<=` holds one).
#[test]
fn dependent_function_bodies_keep_comparisons_with_an_equals_sign() {
    for (exp, line) in [
        ("f(x) = a &lt; x &lt;= 4", "f(x) = a < x <= 4"),
        ("f(x) = a &lt; x ≤ 4", "f(x) = a < x ≤ 4"),
        ("a &lt; x &lt;= 4", "f(x) = a < x <= 4"),
        ("x &gt;= a", "f(x) = x >= a"),
    ] {
        let r = ok(&format!(
            "<element type=\"numeric\" label=\"a\"><value val=\"1\"/></element>\
             <expression label=\"f\" exp=\"{exp}\"/>\
             <element type=\"function\" label=\"f\"><simplifyCoefficients val=\"true\"/></element>"
        ));
        assert!(r.skipped.is_empty(), "{exp}: {:?}", r.skipped);
        assert!(r.notes.is_empty(), "{exp}: {:?}", r.notes);
        assert!(r.mismatched.is_empty(), "{exp}: {:?}", r.mismatched);
        assert_eq!(r.script, ["a = $double(1)", line], "{exp}");
    }
}

/// An older file keeps the equation of an independent implicit curve in
/// `<userinput value=>`, which the reader takes as its definition
/// (`ConsElementXMLHandler.handleUserInput`); one marked invalid is not read.
#[test]
fn legacy_user_input_defines_an_independent_implicit_curve() {
    let curve = |label: &str, userinput: &str| {
        format!(
            "<element type=\"implicitpoly\" label=\"{label}\">{userinput}\
             <coefficients rep=\"array\" \
             data=\"[[-2.0,0.0,0.0,1.0],[0.0,0.0,0.0,0.0],[0.0,0.0,0.0,0.0],[1.0,0.0,0.0,0.0]]\"/>\
             </element>"
        )
    };
    let r = ok(
        &(curve("c", "<userinput show=\"true\" value=\"x^3 + y^3 = 1\"/>")
            + &curve(
                "d",
                "<userinput show=\"true\" valid=\"false\" value=\"x^3 + y^3 = 1\"/>",
            )
            + &curve("e", "<userinput show=\"false\" value=\"x^3 + y^3 = 5\"/>")),
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(r.script[0], "c: x^3 + y^3 = 1");
    assert!(
        r.script[1].starts_with("$implicitCoefficients(d, "),
        "{}",
        r.script[1]
    );
    assert_eq!(r.script[2], "e: x^3 + y^3 = 5");
    // the coefficients of a curve with a definition are not read
    assert!(r.mismatched.is_empty(), "{:?}", r.mismatched);
}

/// `GeoNumeric.setEuclidianVisible` makes a shown free angle a slider with
/// the interval of the default angle, 0 to 2π, widened to a multiple of π
/// around a value outside it, before the endpoints the file names apply.
#[test]
fn a_shown_free_angle_is_a_slider() {
    // the angles b and c may leave 0 to 2π (`AngleStyle.UNBOUNDED` before
    // the value is read)
    let angle = |label: &str, value: f64, slider: &str| {
        format!(
            "<element type=\"angle\" label=\"{label}\">{}<value val=\"{value}\"/>{slider}\
             <show object=\"true\" label=\"true\"/></element>",
            if value > 2.0 * std::f64::consts::PI || value < 0.0 {
                "<angleStyle val=\"3\"/>"
            } else {
                ""
            }
        )
    };
    let r = ok(&(angle("a", 1.0, "")
        + &angle("b", 7.0, "")
        + &angle("c", -1.0, "")
        + &angle(
            "d",
            0.5,
            "<slider min=\"0\" max=\"3.141592653589793\" width=\"180\" fixed=\"true\"/>",
        )
        + "<element type=\"angle\" label=\"e\"><value val=\"1\"/>\
           <show object=\"false\" label=\"true\"/></element>"));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert!(r.notes.is_empty(), "{:?}\n{:?}", r.notes, r.script);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let interval = |label: &str| c.slider_interval(c.id(label).unwrap());
    let pi = std::f64::consts::PI;
    assert_eq!(interval("a"), Some((0.0, 2.0 * pi)));
    assert_eq!(interval("b"), Some((0.0, 3.0 * pi)));
    assert_eq!(interval("c"), Some((-pi, 2.0 * pi)));
    assert_eq!(interval("d"), Some((0.0, pi)));
    // hidden, it stays no slider
    assert_eq!(interval("e"), None);
}

#[test]
fn numbers_angles_and_lists_without_a_show_tag_load_hidden() {
    // `GeoNumeric` hides itself in its constructor and the writer leaves
    // `<show>` out of what cannot be drawn: a command or an expression keeps
    // that hidden state, while a segment it makes stays shown.
    let r = ok(
        "<element type=\"point\" label=\"A\"><show object=\"true\"/>\
         <coords x=\"0\" y=\"0\" z=\"1\"/></element>\
         <element type=\"point\" label=\"B\"><show object=\"true\"/>\
         <coords x=\"3\" y=\"4\" z=\"1\"/></element>\
         <command name=\"Distance\"><input a0=\"A\" a1=\"B\"/><output a0=\"d\"/></command>\
         <element type=\"numeric\" label=\"d\"><value val=\"5\"/></element>\
         <expression label=\"w\" exp=\"2d\"/>\
         <element type=\"numeric\" label=\"w\"><value val=\"10\"/></element>\
         <expression label=\"β\" exp=\"30°\"/>\
         <element type=\"angle\" label=\"β\"><value val=\"0.5235987755982988\"/></element>\
         <expression label=\"L\" exp=\"{1, 2, 3}\"/>\
         <element type=\"list\" label=\"L\"/>\
         <command name=\"Segment\"><input a0=\"A\" a1=\"B\"/><output a0=\"s\"/></command>\
         <element type=\"segment\" label=\"s\"/>",
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(r.hidden, ["d", "w", "β", "L"]);
}
#[test]
fn legacy_missing_graphics_origins_open_at_zero_in_both_views() {
    let xml = br#"<geogebra format="5.0">
<euclidianView>
  <size width="640" height="480"/>
  <coordSystem xZero="NaN" yZero="30" scale="40" yscale="50"/>
  <axis id="0" show="false"/><axis id="1" show="true"/>
</euclidianView>
<euclidianView>
  <viewNumber viewNo="2"/>
  <size width="500" height="300"/>
  <coordSystem xZero="undefined" yZero="null" scale="20"/>
  <evSettings grid="true"/>
</euclidianView>
<construction/>
</geogebra>"#;
    let imported = geo_import::import(xml).unwrap();
    let first = imported.view.unwrap();
    assert_eq!(first.origin, [0.0, 30.0]);
    assert_eq!(first.scale, [40.0, 50.0]);
    assert_eq!(first.axes, [false, true]);
    let second = imported.second_view.unwrap();
    assert_eq!(second.origin, [0.0, 0.0]);
    assert_eq!(second.scale, [20.0, 20.0]);
    assert!(second.grid);
}

/// A file may hold an object named like a built-in function: the object
/// hides the function, as in GeoGebra (`Construction.isFreeLabel` skips its
/// reserved names while a file loads).
#[test]
fn a_file_may_hold_an_object_named_like_a_function() {
    use geo_kernel::{script, Value};

    let body = "<element type=\"numeric\" label=\"sin\"><value val=\"3\"/></element>".to_string()
        + "<expression label=\"d\" exp=\"2 sin\"/>"
        + "<element type=\"numeric\" label=\"d\"><value val=\"6\"/></element>";
    let r = ok(&body);
    let mut c = geo_kernel::Construction::new();
    // The importer runs a file's script with the file's labels allowed.
    c.set_file_labels(true);
    for line in &r.script {
        script::exec(&mut c, line).unwrap();
    }
    assert_eq!(c.value(c.id("sin").unwrap()), Value::Number(3.0));
    assert_eq!(c.value(c.id("d").unwrap()), Value::Number(6.0));
}

#[test]
fn nested_tangent_readers_must_agree_on_one_order() {
    // nestedtangent-exchange-003: R immediately before and after reload.
    let before = ("1.7151456800114544", "2.0645103311554793");
    let after = ("-2.227256406655053", "-3.5247179436122265");
    let input = |r: (&str, &str), t: (&str, &str), extra: &str| {
        let doc = ok(&(free("O", "0", "0")
            + &free("P", "-2", "0.5")
            + &free("Q", "2", "1")
            + r#"<command name="Circle"><input a0="O" a1="1"/><output a0="c"/></command>
            <command name="Mirror"><input a0="Q" a1="Tangent(P, c)"/><output a0="R"/></command>"#
            + extra
            + &free("R", r.0, r.1)
            + r#"<command name="Midpoint"><input a0="R" a1="R"/><output a0="T"/></command>"#
            + &free("T", t.0, t.1)));
        assert!(doc.skipped.is_empty(), "{:?}", doc.skipped);
        doc
    };
    for saved in [before, after] {
        let doc = input(saved, saved, "");
        assert!(doc.mismatched.is_empty(), "{:?}", doc.mismatched);
        let c = geo_kernel::script::load(&doc.script.join("\n")).unwrap();
        let geo_kernel::Value::Point { x, y } = c.value(c.id("R").unwrap()) else {
            panic!("missing R")
        };
        assert!((x - after.0.parse::<f64>().unwrap()).abs() < 1e-12);
        assert!((y - after.1.parse::<f64>().unwrap()).abs() < 1e-12);
    }
    for (r, t) in [
        (before, after),
        (after, before),
        (("1.72", before.1), before),
    ] {
        assert!(!input(r, t, "").mismatched.is_empty());
    }
    let repeated = input(before, before, &free("R", "4", "5"));
    assert!(repeated.mismatched.iter().any(|m| m.label == "R"));
}

/// AlgoElement.setRandomValue restores the number in the construction
/// before a subsequent open or F9 can request a new draw.
#[test]
fn saved_random_numbers_are_read_before_their_dependents_and_checked() {
    for (command, args, valid) in [
        ("RandomBetween", r#"a0="1000" a1="1999""#, 1234.0),
        ("RandomUniform", r#"a0="3" a1="5""#, 4.25),
        ("RandomElement", r#"a0="{7, 17, 27}""#, 17.0),
    ] {
        for value in [valid, 99999.0] {
            let xml = format!(
                r#"<command name="{command}"><input {args}/><output a0="r"/></command>
                <element type="numeric" label="r"><value val="{value}"/></element>
                <expression label="d" exp="2 r" type="numeric"/>
                <element type="numeric" label="d"><value val="{}"/></element>"#,
                2.0 * value
            );
            let input = ok(&xml);
            assert!(input.skipped.is_empty(), "{command}: {:?}", input.skipped);
            let c = geo_kernel::script::load(&input.script.join("\n")).unwrap();
            let read = c.numeric_value("r").unwrap();
            assert_eq!(c.numeric_value("d"), Some(2.0 * read));
            if value == valid {
                assert!(
                    input.mismatched.is_empty(),
                    "{command}: {:?}",
                    input.mismatched
                );
                assert_eq!(read, value, "{command}");
            } else {
                assert_ne!(read, value, "{command}");
                assert!(input.mismatched.iter().any(|m| m.label == "r"), "{command}");
            }
        }
    }
}

#[test]
fn an_angle_reassigned_to_a_number_only_changes_expressions_that_follow_its_class() {
    // The element records the old angle. On read the expression makes
    // a number first, so twice that object is a number too. Its use
    // in the condition of an If cannot change the branches' class.
    let r = ok(r#"
        <expression label="a" exp="2"/>
        <element type="angle" label="a">
          <value val="2"/><slider min="0" max="5"/>
        </element>
        <expression label="b" exp="2a"/>
        <element type="angle" label="b"><value val="4"/></element>
        <expression label="c" exp="If(a &gt; 1, 3, 4)"/>
        <element type="angle" label="c"><value val="3"/></element>
        <expression label="p" exp="3b"/>
        <element type="angle" label="p"><value val="13"/></element>
    "#);
    assert_eq!(r.skipped.len(), 1, "{:?}", r.skipped);
    assert_eq!(r.skipped[0].label, "c");
    assert_eq!(r.mismatched.len(), 1, "{:?}", r.mismatched);
    assert_eq!(r.mismatched[0].label, "p");
}
