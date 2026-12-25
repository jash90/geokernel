//! Files of the reference application read as `MyXMLHandler` reads them.

use geo_import::{import, Imported};

fn file(body: &str) -> String {
    format!("<geogebra format=\"4.2\"><construction>{body}</construction></geogebra>")
}

fn ok(body: &str) -> Imported {
    import(file(body).as_bytes()).unwrap()
}

#[test]
fn a_numeric_definition_survives_an_undefined_cached_value() {
    let imported = ok(r#"
        <expression label="a" exp="3"/>
        <element type="numeric" label="a"><value val="NaN"/><symbolic val="true"/></element>
        <element type="numeric" label="b"><value val="NaN"/></element>
        <command name="SurdText"><input a0="a"/><output a0="result"/></command>
        <element type="text" label="result"><isLaTeX val="true"/></element>
    "#);
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    assert_eq!(c.value(c.id("a").unwrap()), geo_kernel::Value::Number(3.0));
    assert!(!c.value(c.id("b").unwrap()).is_defined());
    assert_eq!(c.text(c.id("result").unwrap()), Some("3"));
}

#[test]
fn a_coordinate_reads_the_intersection_of_an_inline_line_and_polyline() {
    let imported = ok(r#"
        <element type="numeric" label="a"><value val="1"/></element>
        <expression label="L" exp="{(0,0), (2,2), (4,6)}"/>
        <element type="list" label="L"/>
        <command name="PolyLine"><input a0="L"/><output a0="p"/></command>
        <element type="polyline" label="p"/>
        <expression label="n" exp="y(Intersect[OrthogonalLine[(a,0), xAxis], p])"/>
        <element type="numeric" label="n"><value val="1"/></element>
    "#);
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let mut c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    let n = c.id("n").unwrap();
    assert_eq!(c.value(n), geo_kernel::Value::Number(1.0));
    c.set_number(c.id("a").unwrap(), 3.0).unwrap();
    assert_eq!(c.value(n), geo_kernel::Value::Number(4.0));
}

#[test]
fn a_line_saved_as_coefficients_remains_available_to_later_commands() {
    let imported = ok(r#"
        <element type="line" label="g">
            <coords x="2" y="0" z="-6"/><eqnStyle style="implicit"/>
        </element>
        <element type="line" label="h">
            <coords x="0" y="-0.5" z="2"/><eqnStyle style="explicit"/>
        </element>
        <command name="Intersect"><input a0="g" a1="h"/><output a0="P"/></command>
        <element type="point" label="P"><coords x="3" y="4" z="1"/></element>
    "#);
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    let g = c.id("g").unwrap();
    let h = c.id("h").unwrap();
    assert_eq!(
        c.value(g),
        geo_kernel::Value::Line {
            a: 2.0,
            b: 0.0,
            c: -6.0
        }
    );
    assert_eq!(
        c.value(h),
        geo_kernel::Value::Line {
            a: 0.0,
            b: -0.5,
            c: 2.0
        }
    );
    assert_eq!(
        c.equation_form(g),
        Some(&geo_kernel::kernel::EquationForm::Implicit)
    );
    assert_eq!(
        c.equation_form(h),
        Some(&geo_kernel::kernel::EquationForm::Explicit)
    );
    assert_eq!(
        c.value(c.id("P").unwrap()),
        geo_kernel::Value::Point { x: 3.0, y: 4.0 }
    );
}

#[test]
fn conditional_functions_read_the_variables_of_the_saved_command() {
    let imported = ok(r#"
        <element type="numeric" label="a"><value val="2"/></element>
        <command name="If" var="t">
            <input a0="t ≥ 0" a1="a * t"/><output a0="f"/>
        </command>
        <element type="function" label="f"/>
        <expression label="n" exp="f(3)"/><element type="numeric" label="n"/>
    "#);
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let mut c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    let n = c.id("n").unwrap();
    assert_eq!(c.value(n), geo_kernel::Value::Number(6.0));
    c.set_number(c.id("a").unwrap(), 4.0).unwrap();
    assert_eq!(c.value(n), geo_kernel::Value::Number(12.0));
}

#[test]
fn legacy_multivariate_functions_drive_saved_point_expressions() {
    let r = ok(r#"
        <element type="point" label="A"><coords x="5" y="2" z="1"/></element>
        <expression label="f" exp="f(x, y) = x + y"/>
        <element type="functionNVar" label="f"/>
        <expression label="B" exp="(Mod[f(A), 4], f(0, y(A)))" type="point"/>
        <element type="point" label="B"><coords x="3" y="2" z="1"/></element>
        <expression label="C" exp="(f(B), 0)" type="point"/>
        <element type="point" label="C"><coords x="5" y="0" z="1"/></element>
    "#);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let mut c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let a = c.id("A").unwrap();
    let b = c.id("B").unwrap();
    let dependent = c.id("C").unwrap();
    assert_eq!(c.value(b), geo_kernel::Value::Point { x: 3.0, y: 2.0 });
    c.move_point(a, 2.0, 3.0).unwrap();
    assert_eq!(c.value(b), geo_kernel::Value::Point { x: 1.0, y: 3.0 });
    assert_eq!(
        c.value(dependent),
        geo_kernel::Value::Point { x: 4.0, y: 0.0 }
    );
}

#[test]
fn saved_text_juxtaposition_and_equality_drive_a_show_condition() {
    let r = ok(r#"
        <element type="numeric" label="a"><value val="7"/></element>
        <expression label="message" exp="&quot;N=&quot; a"/>
        <element type="text" label="message"/>
        <expression label="same" exp="message ≟ &quot;N=7&quot;"/>
        <element type="boolean" label="same"><value val="true"/></element>
        <expression label="different" exp="message ≠ &quot;N=7&quot;"/>
        <element type="boolean" label="different"><value val="false"/></element>
        <element type="point" label="A">
            <coords x="1" y="2" z="1"/><condition showObject="same"/>
        </element>
    "#);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(r.conditions, [("A".into(), "same".into())]);
    let mut c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let source = c.id("a").unwrap();
    let text = c.id("message").unwrap();
    let same = c.id("same").unwrap();
    let different = c.id("different").unwrap();
    for (number, expected_text, equal) in [(7.0, "N=7", true), (8.0, "N=8", false)] {
        c.set_number(source, number).unwrap();
        assert_eq!(c.text(text), Some(expected_text));
        assert_eq!(c.value(same), geo_kernel::Value::Bool(equal));
        assert_eq!(c.value(different), geo_kernel::Value::Bool(!equal));
    }
}

#[test]
fn saved_circles_copied_as_conics_follow_their_source() {
    let r = ok(r#"
        <element type="point" label="A"><coords x="1" y="2" z="1"/></element>
        <command name="Circle"><input a0="A" a1="3"/><output a0="c"/></command>
        <element type="conic" label="c"/>
        <expression label="d" exp="c" type="conic"/>
        <element type="conic" label="d"/>
    "#);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let mut c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let center = c.id("A").unwrap();
    let copy = c.id("d").unwrap();
    for (x, y) in [(1.0, 2.0), (4.0, 5.0)] {
        c.move_point(center, x, y).unwrap();
        assert_eq!(
            c.value(copy),
            geo_kernel::Value::Circle {
                cx: x,
                cy: y,
                r: 3.0
            }
        );
    }
}

#[test]
fn saved_if_text_keeps_its_literal_latex_backslashes() {
    let r = ok(r#"
        <element type="numeric" label="a"><value val="1"/></element>
        <command name="If">
            <input a0="a &gt; 0" a1="&quot;\text{on}&quot;" a2="&quot;\text{off}&quot;"/>
            <output a0="message"/>
        </command>
        <element type="text" label="message"><isLaTeX val="true"/></element>
    "#);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let mut c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let a = c.id("a").unwrap();
    let text = c.id("message").unwrap();
    assert_eq!(c.text(text), Some(r"\text{on}"));
    c.set_number(a, -1.0).unwrap();
    assert_eq!(c.text(text), Some(r"\text{off}"));
}

#[test]
fn legacy_commands_without_labelled_outputs_are_quietly_ignored() {
    let r = ok(
        r#"<command name="Intersect"><input a0="f" a1="g"/><output a0="" a1=""/></command>
           <element type="point" label="A"><coords x="3" y="2" z="1"/></element>"#,
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(
        c.value(c.id("A").unwrap()),
        geo_kernel::Value::Point { x: 3.0, y: 2.0 }
    );
}

#[test]
fn a_saved_point_with_a_view_expression_keeps_its_dependency() {
    let r = ok(
        r#"<expression label="Q" exp="(x(Corner[1]), 3)" type="point"/>
           <element type="point" label="Q"><coords x="2" y="3" z="1"/></element>"#,
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let mut c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let point = c.id("Q").unwrap();
    for (xmin, expected) in [(0.0, -0.05), (2.0, 1.95)] {
        assert!(c.set_view(xmin, 10.0, -5.0, 5.0, 20.0, 20.0));
        let geo_kernel::Value::Point { x, y } = c.value(point) else {
            panic!("saved view point is undefined");
        };
        assert!((x - expected).abs() < 1e-9);
        assert_eq!(y, 3.0);
    }
}

/// `processLinkedGeoList` links each older input box once the construction
/// is read, to an object before or after it; the box keeps its place.
#[test]
fn older_input_boxes_are_linked_after_the_construction() {
    let r = ok(
        "<element type=\"numeric\" label=\"a\"><value val=\"2\"/></element>\
         <element type=\"textfield\" label=\"early\"><linkedGeo exp=\"a\"/></element>\
         <element type=\"textfield\" label=\"late\"><linkedGeo exp=\"b\"/></element>\
         <element type=\"textfield\" label=\"none\"><linkedGeo exp=\"nothing\"/></element>\
         <element type=\"numeric\" label=\"b\"><value val=\"5\"/></element>",
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let position = |prefix: &str| r.script.iter().position(|line| line.starts_with(prefix));
    let (early, late, b) = (position("early = "), position("late = "), position("b = "));
    assert!(early.is_some() && late < b, "{:?}", r.script);
    let links: Vec<_> = r
        .script
        .iter()
        .filter(|line| line.starts_with("$linkInputBox("))
        .collect();
    assert_eq!(links.len(), 2, "{:?}", r.script);
    assert!(position("$linkInputBox(") > b);
    let c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let link = |label: &str| {
        c.input_box_link(c.id(label).unwrap())
            .map(|id| c.label(id).to_owned())
    };
    assert_eq!(link("early").as_deref(), Some("a"));
    assert_eq!(link("late").as_deref(), Some("b"));
    assert_eq!(link("none"), None);
    // the boxes stay free, as `GeoInputBox` without `AlgoInputBox` is
    for label in ["early", "late", "none"] {
        assert!(c.def(c.id(label).unwrap()).is_free());
    }
    assert_eq!(c.input_box_value_text(c.id("late").unwrap()), "5");
}

/// `CmdDataFunction.simplify`: a data function beside other terms of a
/// saved function (`ExpressionSerializer` writes `DataFunction[xs, ys, x]`).
#[test]
fn data_functions_beside_other_terms_load() {
    let r = ok(
        "<expression label=\"f\" exp=\"f(x) = DataFunction[{1, 2, 3}, {4, 5, 6}, x] + 1\"/>\
         <element type=\"function\" label=\"f\"><show object=\"true\"/></element>\
         <expression label=\"g\" exp=\"g(t) = 2DataFunction[{0, 10}, {0, 5}, x^2] - DataFunction[{0, 4}, {4, 0}]\"/>\
         <element type=\"function\" label=\"g\"><show object=\"true\"/></element>\
         <command name=\"Text\"><input a0=\"f\"/><output a0=\"text\"/></command>\
         <element type=\"text\" label=\"text\"><show object=\"true\"/></element>",
    );
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert!(r.script.iter().any(|line| line == "text = Text(f)"));
    let mut c = geo_kernel::script::load(&r.script.join("\n")).unwrap();
    let value = |c: &mut geo_kernel::Construction, text: &str| {
        let id = geo_kernel::script::exec(c, text).unwrap().unwrap();
        c.value(id)
    };
    assert_eq!(value(&mut c, "a = f(2.5)"), geo_kernel::Value::Number(6.5));
    // 2 (t² / 2) - (4 - t) at t = 2
    assert_eq!(value(&mut c, "b = g(2)"), geo_kernel::Value::Number(2.0));
    assert!(!value(&mut c, "d = f(4)").is_defined());
}

#[test]
fn rejected_data_functions_discard_anonymous_arguments() {
    let mut c = geo_kernel::Construction::new();
    for line in [
        "f(x) = DataFunction[{1, 2}, 3]",
        "f(x) = DataFunction[{1, 2}, {3, 4}, x] + missingObject",
    ] {
        assert!(geo_kernel::script::exec(&mut c, line).is_err());
        assert!(c.is_empty(), "{line} left anonymous objects");
    }
}

/// A triangle p and its image m as this program saves them: one command with
/// the polygon, its vertices and its sides as outputs.
fn saved_image(command: &str, outputs: [&str; 7]) -> Imported {
    let attributes = |values: &[&str]| {
        let named = values.iter().enumerate();
        named
            .map(|(n, value)| format!(" a{n}=\"{value}\""))
            .collect::<String>()
    };
    let [name, inputs @ ..] = &command.split(' ').collect::<Vec<_>>()[..] else {
        unreachable!()
    };
    let points = [("A", 0, 0), ("B", 4, 0), ("C", 3, 2), ("D", 1, 5)]
        .map(|(label, x, y)| {
            format!(
                "<element type=\"point\" label=\"{label}\"><coords x=\"{x}\" y=\"{y}\" z=\"1\"/></element>"
            )
        })
        .concat();
    ok(&format!(
        "{points}<expression label=\"M\" exp=\"{{{{1, 2}}, {{0, 1}}}}\"/><element type=\"list\" label=\"M\"/>
         <command name=\"Polygon\"><input a0=\"A\" a1=\"B\" a2=\"C\"/><output a0=\"p\" a1=\"c\" a2=\"a\" a3=\"b\"/></command>
         <command name=\"{name}\"><input{}/><output{}/></command>",
        attributes(inputs),
        attributes(&outputs)
    ))
}

#[test]
fn a_saved_image_of_a_polygon_keeps_its_names_or_is_left_out_whole() {
    let names = ["m", "A'", "B'", "C'", "c'", "a'", "b'"];
    let renamed = ["m", "A'", "Z", "C'", "s", "a'", "b'"];
    for (command, outputs) in [
        ("Mirror p D", names),
        ("Mirror p D", renamed),
        ("ApplyMatrix M p", names),
        // A number or a matrix written in the command.
        ("Dilate p 2 D", names),
        ("Dilate p 0.5", renamed),
        ("Rotate p 1 D", names),
        ("ApplyMatrix {{1,2},{0,1}} p", names),
    ] {
        let imported = saved_image(command, outputs);
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
        for label in outputs {
            assert!(c.value(c.id(label).unwrap()).is_defined(), "{label}");
        }
        let (x, y) = c.vertices(c.id("m").unwrap()).nth(1).unwrap().unwrap();
        assert_eq!(
            c.value(c.id(outputs[2]).unwrap()),
            geo_kernel::Value::Point { x, y }
        );
    }
    let nameless = ["m", "A'", "B'", "C'", "", "a'", "b'"];
    for (command, outputs) in [
        // The kernel names these images itself.
        ("ApplyMatrix M p", renamed),
        ("Mirror p D", nameless),
        ("Mirror D p", names),
        ("RigidPolygon p", names),
    ] {
        let imported = saved_image(command, outputs);
        let named = outputs.iter().filter(|label| !label.is_empty());
        assert!(named.eq(imported.skipped.iter().map(|s| &s.label)));
        for skipped in &imported.skipped {
            assert_eq!(
                skipped.reason,
                "the file lists 7 outputs, the kernel makes one object for this command"
            );
        }
        assert!(imported.script.iter().all(|line| !line.contains("A'")));
    }
}

#[test]
fn a_function_typed_as_an_equation_stays_a_function() {
    let function = |exp: &str, kind: &str| {
        ok(&format!(
            "<expression label=\"n\" exp=\"1\"/><element type=\"numeric\" label=\"n\"><value val=\"1\"/></element>
             <expression label=\"f\" exp=\"{exp}\" type=\"{kind}\"/><element type=\"{kind}\" label=\"f\"/>"
        ))
    };
    for (exp, kind, line) in [
        ("f: y = sin(x)", "function", "f: y = sin(x)"),
        ("y = sin(x)", "function", "f: y = sin(x)"),
        // Alone these would be a line and two conics.
        ("f: y = 2 x", "function", "f(x) = 2 x"),
        ("y = x²", "function", "f(x) = x²"),
        ("f: y = n x²", "function", "f(x) = n x²"),
        ("f: z = x y", "functionnvar", "f(x, y) = x y"),
        // Other left sides are no typed function.
        ("f(x) = 2 x", "function", "f(x) = 2 x"),
        ("y &gt; 2", "function", "f(y) = y > 2"),
        ("y = 2 x", "line", "f: y = 2 x"),
        ("y = x²", "conic", "f: y = x²"),
    ] {
        let imported = function(exp, kind);
        assert!(imported.skipped.is_empty(), "{exp}: {:?}", imported.skipped);
        assert!(
            imported.script.iter().any(|made| made == line),
            "{exp}: {:?}",
            imported.script
        );
        geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    }
    for (exp, kind) in [("g: y = sin(x)", "function"), ("f: y = $", "function")] {
        let imported = function(exp, kind);
        assert_eq!(imported.skipped.len(), 1, "{exp}");
    }
}

/// A square p and a line l that crosses it, with the command after them.
fn crossed_square(command: &str) -> Imported {
    let points = [
        ("A", 0, 0),
        ("B", 6, 0),
        ("C", 6, 5),
        ("D", 0, 5),
        ("U", -2, 2),
        ("V", 9, 2),
    ]
    .map(|(label, x, y)| {
        format!(
            "<element type=\"point\" label=\"{label}\"><coords x=\"{x}\" y=\"{y}\" z=\"1\"/></element>"
        )
    })
    .concat();
    ok(&format!(
        "{points}<command name=\"Polygon\"><input a0=\"A\" a1=\"B\" a2=\"C\" a3=\"D\"/><output a0=\"p\"/></command>
         <command name=\"Line\"><input a0=\"U\" a1=\"V\"/><output a0=\"l\"/></command>
         {command}
         <command name=\"Midpoint\"><input a0=\"A\" a1=\"C\"/><output a0=\"M\"/></command>"
    ))
}

#[test]
fn a_command_that_gives_other_objects_is_left_out_alone() {
    let imported = crossed_square(
        "<command name=\"IntersectPath\"><input a0=\"l\" a1=\"p\"/><output a0=\"s\"/></command>
         <command name=\"Length\"><input a0=\"s\"/><output a0=\"n\"/></command>",
    );
    let reasons: Vec<_> = imported
        .skipped
        .iter()
        .map(|s| (s.label.as_str(), s.reason.as_str()))
        .collect();
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert_eq!(reasons[0].0, "s");
    assert!(reasons[0].1.contains("objects, expected"), "{reasons:?}");
    assert_eq!(reasons[1], ("n", "depends on the skipped object `s`"));
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    assert!(c.value(c.id("M").unwrap()).is_defined());
    // Nothing of the refused command stays.
    assert!(c
        .ids()
        .all(|id| c.label(id) != "s" && !c.label(id).starts_with("s_")));
}

/// The one output that this program writes of the intersection of a path with
/// a circle about the origin through (4, 0).
#[test]
fn a_single_saved_point_of_an_intersection_keeps_its_name() {
    for ((path, a, b), [x, y]) in [
        (("Segment", "(0, 0)", "(9, 0)"), [4.0, 0.0]),
        (("Segment", "(-9, 0)", "(0, 0)"), [-4.0, 0.0]),
        // Of two points the one where the file has it.
        (("Line", "(0, 0)", "(0, 1)"), [0.0, 4.0]),
        (("Line", "(0, 0)", "(0, 1)"), [0.0, -4.0]),
    ] {
        let imported = ok(&format!(
            "<command name=\"Circle\"><input a0=\"(0, 0)\" a1=\"4\"/><output a0=\"k\"/></command>
             <command name=\"{path}\"><input a0=\"{a}\" a1=\"{b}\"/><output a0=\"l\"/></command>
             <command name=\"Intersect\"><input a0=\"l\" a1=\"k\"/><output a0=\"P\"/></command>
             <element type=\"point\" label=\"P\"><coords x=\"{x}\" y=\"{y}\" z=\"1\"/></element>"
        ));
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
        let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
        assert!(c.value(c.id("P").unwrap()).is_defined());
        assert!(c.id("P_{1}").is_none() && c.id("P_{2}").is_none());
    }
}

/// The name of the one saved point can have an index or be that of a cell,
/// which the kernel gives to all of several points, and points that are not
/// there still have their places.
#[test]
fn a_single_saved_point_keeps_its_name_beside_other_points() {
    let conic = |label: &str, exp: &str| {
        format!(
            "<expression label=\"{label}\" exp=\"{exp}\"/><element type=\"conic\" label=\"{label}\"/>"
        )
    };
    let function =
        "<expression label=\"f\" exp=\"f(x) = x^2 - 1\"/><element type=\"function\" label=\"f\"/>";
    let curve = "<expression label=\"g\" exp=\"y = 1\"/><element type=\"line\" label=\"g\"/>
         <command name=\"CurveCartesian\"><input a0=\"t\" a1=\"t^2\" a2=\"t\" a3=\"-2\" a4=\"2\"/><output a0=\"q\"/></command>";
    let circle = conic("c", "x^2 + y^2 = 4");
    let parabola = conic("d", "y = x^2");
    let (x, y) = (1.2496210676876531, 1.5615528128088303);
    for (before, command, places) in [
        (&circle, "Intersect|c|y = 0", [[-2.0, 0.0], [2.0, 0.0]]),
        // Two of the four points are there.
        (
            &(circle.clone() + &parabola),
            "Intersect|c|d",
            [[-x, y], [x, y]],
        ),
        (&function.to_owned(), "Root|f", [[-1.0, 0.0], [1.0, 0.0]]),
        (
            &function.to_owned(),
            "Roots|f|-3|3",
            [[-1.0, 0.0], [1.0, 0.0]],
        ),
        (
            &curve.to_owned(),
            "Intersect|g|q",
            [[-1.0, 1.0], [1.0, 1.0]],
        ),
    ] {
        for (name, [x, y]) in ["P", "P_1", "P_{1}", "A1"]
            .into_iter()
            .flat_map(|name| places.map(|place| (name, place)))
        {
            let mut parts = command.split('|');
            let command_name = parts.next().unwrap();
            let inputs: String = parts
                .enumerate()
                .map(|(n, input)| format!(" a{n}=\"{input}\""))
                .collect();
            let imported = ok(&format!(
                "{before}<command name=\"{command_name}\"><input{inputs}/><output a0=\"{name}\"/></command>
                 <element type=\"point\" label=\"{name}\"><coords x=\"{x}\" y=\"{y}\" z=\"1\"/></element>"
            ));
            let case = format!("{command} {name} ({x}, {y})");
            assert!(
                imported.skipped.is_empty(),
                "{case}: {:?}",
                imported.skipped
            );
            assert!(
                imported.mismatched.is_empty(),
                "{case}: {:?}",
                imported.mismatched
            );
            let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
            let geo_kernel::Value::Point { x: u, y: v } = c.value(c.id(name).unwrap()) else {
                panic!("{case} is undefined");
            };
            assert!(
                (u - x).abs() < 1e-6 && (v - y).abs() < 1e-6,
                "{case}: ({u}, {v})"
            );
            let points = c.ids().filter(|&id| {
                c.kind(id) == geo_kernel::kernel::Kind::Point && !c.label(id).starts_with('\0')
            });
            assert_eq!(points.count(), 1, "{case}");
        }
    }
}

/// 50d: a drag leaves a conic with its matrix alone.
#[test]
fn a_conic_without_an_expression_is_made_from_its_matrix() {
    let conic = |matrix: [&str; 6]| {
        let values = matrix.iter().enumerate();
        let values: String = values.map(|(n, v)| format!(" A{n}=\"{v}\"")).collect();
        ok(&format!(
            "<element type=\"conic\" label=\"c\"><matrix{values}/></element>
             <command name=\"Center\"><input a0=\"c\"/><output a0=\"C\"/></command>"
        ))
    };
    for (matrix, center) in [
        (["1", "2", "5", "0", "-1", "4"], [1.0, -2.0]),
        (["1", "-1", "-0.25", "0", "1", "0.5"], [-1.0, 0.5]),
        (["1", "1", "6", "0", "-3", "-1"], [3.0, 1.0]),
        (["1.0E-3", "1.0E-3", "0", "0", "-1.0E-3", "0"], [1.0, 0.0]),
    ] {
        let imported = conic(matrix);
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
        let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
        let geo_kernel::Value::Point { x, y } = c.value(c.id("C").unwrap()) else {
            panic!("{matrix:?} has no center");
        };
        assert!((x - center[0]).abs() < 1e-9 && (y - center[1]).abs() < 1e-9);
        // It has no definition that it could show (`GeoConicND.toValueString`).
        let form = c.equation_form(c.id("c").unwrap());
        assert_eq!(form, Some(&geo_kernel::kernel::EquationForm::Implicit));
    }
    // A line is no conic for the kernel, and `x` is no number.
    for matrix in [
        ["0", "0", "1", "0", "1", "1"],
        ["1", "x", "1", "0", "1", "1"],
    ] {
        let skipped = conic(matrix).skipped;
        assert_eq!(skipped.len(), 2, "{skipped:?}");
        assert_eq!(skipped[0].label, "c");
        assert_eq!(skipped[1].reason, "depends on the skipped object `c`");
    }
}

/// 48c: free objects that the file has without a value.
#[test]
fn free_objects_without_a_value_are_undefined() {
    let nan = "<coords x=\"NaN\" y=\"NaN\" z=\"NaN\"/>";
    let matrix = |v: &str| {
        let values: String = (0..6).map(|n| format!(" A{n}=\"{v}\"")).collect();
        format!("<matrix{values}/>")
    };
    for (kind, label, inner) in [
        ("point", "A", nan.to_owned()),
        ("point", "a", nan.to_owned()),
        ("point", "A1", nan.to_owned()),
        // As this program writes an undefined point.
        ("point", "A", String::new()),
        ("vector", "v", nan.to_owned()),
        ("vector", "V", nan.to_owned()),
        ("line", "g", nan.to_owned()),
        ("angle", "a", "<value val=\"NaN\"/>".to_owned()),
        ("list", "L", String::new()),
        ("conic", "c", matrix("NaN")),
        ("conic", "c", matrix("0")),
    ] {
        let imported = ok(&format!(
            "<element type=\"{kind}\" label=\"{label}\">{inner}</element>
             <expression label=\"t\" exp=\"Defined({label})\"/><element type=\"boolean\" label=\"t\"/>"
        ));
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
        let id = c.id(label).unwrap();
        let made = c.kind(id).to_string();
        assert!(made == kind || kind == "angle", "{label}: {made}");
        assert!(!c.value(id).is_defined(), "{label}");
        assert_eq!(c.value(c.id("t").unwrap()), geo_kernel::Value::Bool(false));
    }
}

/// The reader finds the object of the label and has no value to set on it.
#[test]
fn a_second_element_without_a_value_leaves_the_point_as_it_is() {
    let imported = ok(
        "<element type=\"point\" label=\"A\"><coords x=\"1\" y=\"2\" z=\"1\"/></element>
         <element type=\"point\" label=\"A\"/>
         <element type=\"point\" label=\"B\"><coords x=\"3\" y=\"4\" z=\"1\"/></element>
         <command name=\"Midpoint\"><input a0=\"A\" a1=\"B\"/><output a0=\"M\"/></command>",
    );
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert_eq!(
        imported.script,
        ["A = (1, 2)", "B = (3, 4)", "M = Midpoint(A, B)"]
    );
}

/// `If` gives a copy of any element, and a condition can ask for a polygon
/// that is written in it.
#[test]
fn conditions_read_arcs_and_polygons() {
    let imported = ok(
        "<element type=\"point\" label=\"A\"><coords x=\"0\" y=\"0\" z=\"1\"/></element>
         <element type=\"point\" label=\"B\"><coords x=\"3\" y=\"0\" z=\"1\"/></element>
         <element type=\"point\" label=\"C\"><coords x=\"0\" y=\"3\" z=\"1\"/></element>
         <element type=\"boolean\" label=\"b\"><value val=\"true\"/></element>
         <command name=\"CircleArc\"><input a0=\"A\" a1=\"B\" a2=\"C\"/><output a0=\"k\"/></command>
         <command name=\"Polygon\"><input a0=\"A\" a1=\"B\" a2=\"C\"/><output a0=\"p\"/></command>
         <command name=\"PolyLine\"><input a0=\"A\" a1=\"B\" a2=\"C\"/><output a0=\"l\"/></command>
         <command name=\"If\"><input a0=\"b\" a1=\"k\"/><output a0=\"d\"/></command>
         <element type=\"conicpart\" label=\"d\"/>
         <command name=\"If\"><input a0=\"b\" a1=\"p\"/><output a0=\"q\"/></command>
         <element type=\"polygon\" label=\"q\"/>
         <command name=\"If\"><input a0=\"b\" a1=\"l\"/><output a0=\"m\"/></command>
         <element type=\"polyline\" label=\"m\"/>
         <expression label=\"t\" exp=\"!Defined(Polygon(A, B, C))\" type=\"boolean\"/>
         <element type=\"boolean\" label=\"t\"><value val=\"false\"/></element>",
    );
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    for (label, source) in [("d", "k"), ("q", "p"), ("m", "l")] {
        let [label, source] = [label, source].map(|label| c.id(label).unwrap());
        assert_eq!(c.kind(label), c.kind(source));
        assert!(c.value(label).is_defined());
    }
    assert_eq!(c.value(c.id("t").unwrap()), geo_kernel::Value::Bool(false));
}
