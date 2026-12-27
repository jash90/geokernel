//! The life of a line with a command inside a command: its hidden objects
//! come and go with it, and its text stays as typed.

use super::*;

mod shape_operands;

/// The first opening may write a definition in another way, a second does not.
fn reopened(wb: &Workbench) -> Workbench {
    let open = |wb: &Workbench| {
        let mut again = Workbench::default();
        let bytes = wb.export_ggb(None).unwrap();
        again.load_bytes(&bytes, "file.ggb").unwrap();
        again
    };
    let once = open(wb);
    let same = once.export_ggb(None).unwrap() == open(&once).export_ggb(None).unwrap();
    assert!(same, "a second saving changes the file");
    once
}

/// The objects, hidden ones too, with their values. A hidden name holds a
/// number that counts objects, so only the kind of it is told.
fn objects(wb: &Workbench) -> Vec<String> {
    let c = wb.construction();
    let name = |id| match c.label(id).strip_prefix('\0') {
        Some(hidden) => hidden.trim_end_matches(|c: char| c.is_ascii_digit()),
        None => c.label(id),
    };
    c.ids()
        .map(|id| format!("{} = {:?}", name(id), c.value(id)))
        .collect()
}

fn definition(wb: &Workbench, label: &str) -> String {
    wb.property_value(wb.construction.id(label).unwrap(), Field::Definition)
}

/// `line` defines `w` or `W`, and reads the object `input`.
fn check(script: &str, line: &str, input: &str) {
    check_saved_definition(script, line, input, None);
}

fn check_saved_definition(script: &str, line: &str, input: &str, saved: Option<&str>) {
    let label = line.split([' ', '(', ':']).next().unwrap();
    let mut wb = Workbench::from_script(script).unwrap();
    let before = objects(&wb);
    wb.run_line(line)
        .unwrap_or_else(|error| panic!("{line}: {error}"));
    let after = objects(&wb);
    let typed = definition(&wb, label);

    assert!(wb.undo(), "{line}");
    assert_eq!(objects(&wb), before, "undone: {line}");
    assert!(wb.redo(), "{line}");
    assert_eq!(objects(&wb), after, "redone: {line}");

    let again = reopened(&wb);
    assert_eq!(objects(&again).last(), after.last(), "opened: {line}");
    assert_eq!(
        definition(&again, label),
        saved.unwrap_or(&typed),
        "opened: {line}"
    );
    let mut text = Workbench::default();
    assert_eq!(text.restore_text(&wb.snapshot_text()).unwrap(), []);
    assert_eq!(objects(&text), after, "the text of the document: {line}");

    let renamed = format!("{input}_7");
    wb.rename_object(input, &renamed).unwrap();
    assert_ne!(definition(&wb, label), typed, "{line}");
    assert!(definition(&wb, label).contains(&renamed), "{line}");
    assert_eq!(objects(&wb).last(), after.last(), "renamed: {line}");
    assert!(wb.undo(), "{line}");

    // An edit in place can leave hidden objects behind; no file has them.
    wb.run_line(&format!("{label} = \"text\"")).unwrap();
    assert_eq!(
        objects(&reopened(&wb)).len(),
        before.len() + 1,
        "redefined: {line}"
    );
    assert!(wb.undo(), "{line}");
    assert_eq!(objects(&wb), after, "{line}");

    let id = wb.construction.id(label).unwrap();
    assert!(wb.delete(id), "{line}");
    assert_eq!(objects(&wb), before, "deleted: {line}");
    assert!(wb.undo(), "{line}");
    let id = wb.construction.id(input).unwrap();
    assert!(wb.delete(id), "{line}");
    assert!(wb.construction.id(label).is_none(), "{line}");
    let left = objects(&wb);
    assert!(left.iter().all(|object| before.contains(object)), "{line}");
}

const PLANE: &str = "A = (1, 2)\nB = (4, 1)\nC = (2, 5)\nn = 3\nf(x) = x^3 - 3x + 1\n\
                     k = Ellipse((-2, 0), (2, 0), B)\nc = Circle((0, 0), 2)\nq = Polygon(A, B, C)\n";

#[test]
fn the_first_result_of_a_nested_command() {
    for (line, input) in [
        ("w = Circle(Focus(k), 2)", "k"),
        ("w = Slope(Tangent(B, c))", "c"),
        ("w = Slope(Tangent(A, x^2 + y^2 = 1))", "A"),
        ("w = Distance(B, Root(f, 0, 3))", "f"),
        ("W = Midpoint(Vertex(q), C)", "q"),
        ("W = Rotate(A, Angle(q), B)", "q"),
        ("w = Length(Segment(A, 3))", "A"),
        ("w = Area(Translate(q, (1, 1)))", "q"),
        ("w = Slope(Tangent(Focus(k), Circle(Vertex(k), 1)))", "k"),
    ] {
        check(PLANE, line, input);
    }
}

#[test]
fn an_equation_with_a_nested_command() {
    for (line, input) in [
        ("w = Radius(x^2 + y^2 = Distance(A, B))", "A"),
        ("w = Slope(y = Distance(A, B) x + 1)", "B"),
    ] {
        check(PLANE, line, input);
    }
}

#[test]
fn a_nested_polygon_of_expressions() {
    for (line, input) in [
        ("w = Area(Polygon(A, B, (1, n)))", "n"),
        ("w = Area(Polygon(A, Midpoint(B, C), C))", "B"),
        ("w = Perimeter(Polygon(A, B, n + 1))", "n"),
    ] {
        check(PLANE, line, input);
    }
}

#[test]
fn a_formula_with_a_nested_command() {
    for (line, input) in [
        ("w = Area(Polygon(A, B, C)) / 2", "A"),
        ("w = Slope(Tangent(B, c)) + 1", "c"),
        ("w = \"f' = \" + Derivative(f)", "f"),
        ("w = If(Area(q) > 2, 1, 0)", "q"),
        ("W = Centroid(Polygon(A, B, C)) + (0, 1)", "B"),
        ("w = Circle(A, Area(q) / 2)", "q"),
        ("w = Radius(x^2 + y^2 = Distance(A, Midpoint(B, C)))", "B"),
        ("w = Sequence(k + Area(q), k, 1, 3)", "q"),
        (
            "w = Iteration(Distance((k, 1), Midpoint(A, B)), k, {1}, 3)",
            "A",
        ),
    ] {
        check(PLANE, line, input);
    }
    // A slider with the name of a local variable.
    let mut wb =
        Workbench::from_script(&format!("{PLANE}k = 7\n").replace("k = Ell", "e = Ell")).unwrap();
    wb.run_line("w = Sum(k Area(Polygon(A, B, C)), k, 1, 3)")
        .unwrap();
    let sum = |wb: &Workbench| wb.construction.value(wb.construction.id("w").unwrap());
    let first = sum(&wb);
    assert_eq!(first, Value::Number(30.0));
    wb.run_line("k = 2").unwrap();
    assert_eq!(sum(&wb), first);
}

#[test]
fn a_function_with_nested_commands_lives_like_a_plain_line() {
    for (line, input) in [
        ("w = 2 Derivative(f)", "f"),
        ("w = Derivative(f)(2)", "f"),
        ("w(x) = sin(Derivative(f)) + x", "f"),
        ("w(t) = t^2 + Area(Polygon(A, B, C))", "B"),
        ("w(x, y) = x y + Area(Polygon(A, B, C))", "B"),
        ("w(x) = Function(x^2 + Area(Polygon(A, B, C)), 0, 4)", "B"),
    ] {
        check(PLANE, line, input);
    }
    let list = format!("{PLANE}l = {{2, 1, 4}}\n");
    for line in [
        "w(x) = x^2 + Element(l, 1)",
        "w(x) = Element(l, 1) x^2 + l(2) x",
        "w(x) = x Length(l) - Max(l)",
        "w(x, y) = x y + Length(l)",
    ] {
        check(&list, line, "l");
    }
}

/// The function and all that reads it stay one object when its line changes.
#[test]
fn a_function_takes_and_loses_a_nested_command() {
    let mut wb = Workbench::from_script(&format!(
        "{PLANE}l = {{2, 1, 4}}\nw(x) = x^2\nu = w(3)\nd = Derivative(w)\ne = d(1)\n"
    ))
    .unwrap();
    let value = |wb: &Workbench, name: &str| {
        let c = wb.construction();
        c.value(c.id(name).unwrap())
    };
    for (line, u, e) in [
        ("w(x) = x^2 Length(l)", 27.0, 6.0),
        ("w(x) = x^2 Length(l) + Element(l, 1)", 29.0, 6.0),
        ("w(x) = x^2", 9.0, 2.0),
    ] {
        wb.run_line(line).unwrap();
        assert_eq!(value(&wb, "u"), Value::Number(u), "{line}");
        assert_eq!(value(&wb, "e"), Value::Number(e), "{line}");
    }
    let before = objects(&wb);
    for line in [
        "w(x) = Length(l)",
        "w(x) = x Length(nothing)",
        "w(x) = x + A",
    ] {
        assert!(wb.run_line(line).is_err(), "{line}");
        assert_eq!(objects(&wb), before, "{line}");
    }
}

#[test]
fn the_class_of_an_empty_list_survives_rename_and_replay_until_the_next_assignment() {
    fn check(mut wb: Workbench, label: &str, kind: Kind) {
        wb.run_line(&format!("f(x) = Element({label}, 3)")).unwrap();
        let c = wb.construction();
        let f = c.id("f").unwrap();
        assert_eq!(c.kind(f), kind);
        assert_eq!(c.value(f), Value::Undefined);
    }
    fn restored(wb: &Workbench) -> Workbench {
        let mut copy = Workbench::default();
        assert_eq!(copy.restore_text(&wb.snapshot_text()).unwrap(), []);
        copy
    }

    let mut wb = Workbench::from_script("l = {x}").unwrap();
    wb.run_line("l = {}").unwrap();
    check(restored(&wb), "l", Kind::Function);
    let mut opened = reopened(&wb);
    opened.rename_object("l", "items").unwrap();
    check(restored(&opened), "items", Kind::Function);
    check(reopened(&opened), "items", Kind::Function);
    opened.run_line("items = {3}").unwrap();
    assert!(opened.undo());
    check(restored(&opened), "items", Kind::Function);
    assert!(opened.redo());
    opened.run_line("items = {}").unwrap();
    check(restored(&opened), "items", Kind::Number);
    check(reopened(&opened), "items", Kind::Number);
}

#[test]
fn an_element_of_an_empty_sequence_keeps_its_class_when_filled_again() {
    let mut wb =
        Workbench::from_script("n = 0\nl = Sequence((k,k), k, 1, n)\nf = Element(l,1)").unwrap();
    let f = wb.construction().id("f").unwrap();
    assert_eq!(wb.construction().kind(f), Kind::Point);
    assert_eq!(wb.construction().value(f), Value::Undefined);
    wb.run_line("SetValue(n, 2)").unwrap();
    assert_eq!(wb.construction().value(f), Value::Point { x: 1.0, y: 1.0 });
    let mut again = reopened(&wb);
    again.run_line("SetValue(n, 0)").unwrap();
    let c = again.construction();
    let f = c.id("f").unwrap();
    assert_eq!(c.kind(f), Kind::Point);
    assert_eq!(c.value(f), Value::Undefined);
}

#[test]
fn a_list_takes_the_results_of_its_members() {
    for (line, input, count) in [
        ("w = {Focus(k)}", "k", 2),
        ("w = {Derivative(f), f}", "f", 2),
        ("w = {Polygon(A, B, C)}", "A", 1),
        ("w = {Tangent(B, c), A}", "c", 3),
        ("w = {Angle(q), 1}", "q", 4),
        ("w = {Tangent((0, 0), c), A}", "c", 2),
        ("w = {Circle(A, 1), Area(q) / 2}", "q", 2),
    ] {
        check(PLANE, line, input);
        let mut wb = Workbench::from_script(PLANE).unwrap();
        wb.run_line(line).unwrap();
        wb.run_line("m = Length(w)").unwrap();
        let length = wb.construction.value(wb.construction.id("m").unwrap());
        assert_eq!(length, Value::Number(f64::from(count)), "{line}");
    }
    check(PLANE, "w = Length({Tangent(B, c)})", "c");
    check(PLANE, "w = \"a\" + {Focus(k)}", "k");
    check(PLANE, "w = Reverse({Focus(k)})", "k");
}

fn shown(script: &str, lines: &[&str], label: &str) -> String {
    let mut wb = Workbench::from_script(script).unwrap();
    for line in lines {
        wb.run_line(line)
            .unwrap_or_else(|error| panic!("{line}: {error}"));
    }
    let rows = wb.rows();
    let row = rows.iter().find(|row| row.label == label).unwrap();
    row.value.clone().unwrap_or_default()
}

/// The values themselves are recorded in `inlineargs-memberparts-*`.
#[test]
fn parts_of_lists_live_like_other_nested_commands() {
    let script = format!("{PLANE}g = Line(A, B)\n");
    for (line, input) in [
        ("w = {Focus(k) + 1}", "k"),
        ("w = {(Focus(k)), A}", "k"),
        ("w = {Angle(A, B, 30°), 1}", "B"),
        ("w = {Intersect(g, k), x^2 + y^2 = 3}", "k"),
        ("w = Slope(Element({Line(A, C), g}, 1))", "g"),
        ("w = Sequence({Circle(A, j), j}, j, 1, 3)", "A"),
        ("w = Zip({P, Distance(P, B)}, P, {A, C})", "B"),
        (
            "w = Sequence(x^2 + y^2 = Distance(A, (j, 9)), j, 1, 2)",
            "A",
        ),
        ("w = Sequence(j + Integral(f, 0, Area(q)), j, 1, 3)", "q"),
        ("w = Integral(Derivative(f), 0, 1) + 1", "f"),
    ] {
        check(&script, line, input);
    }
}

#[test]
fn each_step_of_a_list_shows_its_own_value() {
    for (line, value) in [
        (
            "w = Sequence({Distance(A, (j, 2)), j}, j, 2, 3)",
            "{{1, 2}, {2, 3}}",
        ),
        (
            "w = Zip({P, Distance(P, C)}, P, {C, (2, 6)})",
            "{{(2, 5), 0}, {(2, 6), 1}}",
        ),
        (
            "w = Sequence(x² + y² = Distance(A, (j, 2)), j, 2, 3)",
            "{x² + y² = 1, x² + y² = 2}",
        ),
        (
            "w = Sequence({\"a\" + j, Area(q)}, j, 1, 2)",
            "{{\"a1\", 5}, {\"a2\", 5}}",
        ),
    ] {
        assert_eq!(shown(PLANE, &[line], "w"), value, "{line}");
    }
}

/// A hidden name has no meaning to the user.
#[test]
fn no_hidden_name_is_shown() {
    for line in [
        "w = {ConvexHull({A, B, C})}",
        "w = {Locus(Midpoint(A, P), P), (1, 2)}",
    ] {
        let value = shown(PLANE, &["P = Point(k)", line], "w");
        assert!(!value.contains('\0'), "{line}: {value:?}");
    }
}

#[test]
fn a_list_reports_the_member_that_fails() {
    let mut wb = Workbench::from_script(PLANE).unwrap();
    for (line, part) in [
        ("w = {Intersect(xAxis, k), nothing}", "`nothing`"),
        ("w = {Intersect(xAxis, k), Foo(A)}", "`Foo`"),
    ] {
        let error = wb.run_line(line).unwrap_err();
        assert!(error.contains(part), "{line}: {error}");
    }
}

/// The reference takes them.
/// shortcut: a control has no value inside a list, add one with the first file that needs it.
#[test]
fn a_list_takes_no_sliders_and_buttons() {
    let mut wb = Workbench::from_script(PLANE).unwrap();
    let before = objects(&wb);
    for line in [
        "w = {Slider(0, 1)}",
        "w = {Slider(0, 1), 2}",
        "w = {Checkbox()}",
        "w = {Button(\"a\")}",
        "w = {InputBox()}",
        "w = {Focus(nothing)}",
    ] {
        assert!(wb.run_line(line).is_err(), "{line}");
        assert_eq!(objects(&wb), before, "{line}");
    }
}

#[test]
fn a_locus_equation_of_unnamed_operands() {
    let script = "A = (-3, -1)\nB = (3, 1)\ng = Line(A, B)\nP = Point(g)\nQ = (1, 2)\n";
    for line in [
        "w = LocusEquation(Midpoint(P, Q), P)",
        "w = LocusEquation(Locus(Midpoint(P, Q), P))",
        "w = LocusEquation(Distance(A, Q) == Distance(B, Q), Q)",
        "w = Envelope(PerpendicularBisector(P, Q), P)",
        "w = Envelope(Line(P, Q), P)",
    ] {
        check(script, line, "Q");
    }
    let mut wb = Workbench::from_script(script).unwrap();
    let before = objects(&wb);
    for line in [
        "w = LocusEquation(Distance(P, Q), P)",
        "w = LocusEquation(3, P)",
        "w = LocusEquation(Locus(Midpoint(P, Q), P), P)",
        "w = Envelope(Midpoint(P, Q), P)",
        "w = Envelope(Line(P, Q))",
        "w = Envelope(Line(P, nothing), P)",
    ] {
        assert!(wb.run_line(line).is_err(), "{line}");
        assert_eq!(objects(&wb), before, "{line}");
    }
}

#[test]
fn an_equation_with_commands_in_its_coefficients() {
    let script = format!("{PLANE}l = {{2, 1, 4}}\n");
    for (line, input) in [
        ("w: x^2 + Length({n, 1}) y^2 = 4", "n"),
        ("w: x^2 + Sum(l) y^2 = 4", "l"),
        ("w: Length(l) x + Element(l, 2) y = 3", "l"),
        ("w: Area(q) x + y = 1", "q"),
        ("w: x^2 + Area(Polygon(A, B, C)) y^2 = 4", "A"),
    ] {
        check(&script, line, input);
    }
    let mut wb = Workbench::from_script(&script).unwrap();
    let before = objects(&wb);
    for line in [
        "w: x^2 + Length(nothing) y^2 = 4",
        "w: x^2 + Area(nothing) y^2 = 4",
        "w: x^2 + Area(Polygon(A, B, x)) y^2 = 4",
    ] {
        assert!(wb.run_line(line).is_err(), "{line}");
        assert_eq!(objects(&wb), before, "{line}");
    }
}

#[test]
fn many_nested_commands_take_no_long_time() {
    let mut wb = Workbench::from_script(PLANE).unwrap();
    let nest = |depth: usize, open: &str, inner: &str, close: &str| {
        format!("{}{inner}{}", open.repeat(depth), close.repeat(depth))
    };
    let before = objects(&wb);
    let start = std::time::Instant::now();
    wb.run_line(&format!(
        "w = {} / 2",
        nest(12, "Distance(A, (1, ", "Area(q)", "))")
    ))
    .unwrap();
    assert!(wb.undo());
    for (open, inner, close) in [
        ("1 + Area(Polygon(A, B, (1, ", "nothing", ")))"),
        ("Radius(Circle(A, 1 + ", "nothing", "))"),
        ("Sequence(1 + ", "Area(nothing)", ", k, 1, 2)"),
        ("Iteration(1 + ", "Area(nothing)", ", k, {1}, 2)"),
        ("Zip(1 + ", "Area(nothing)", ", k, {1, 2})"),
        ("Tangent(Focus(", "nothing", "), c)"),
        ("Area(", "nothing", ")"),
        ("Length({Midpoint(A, ", "nothing", ")})"),
        ("Length({1, ", "Area(nothing)", "})"),
        ("Length({Intersect(c, Circle(A, ", "nothing", "))})"),
        ("Length({Intersect(c, Circle(A, ", "nothing", ")) + 1})"),
        ("Length({Vertex(Polygon(A, B, (1, ", "nothing", ")))})"),
        ("Length({Angle(A, B, ", "nothing", ")})"),
        ("Integral(f, 0, ", "Area(nothing)", ")"),
        ("Integral(f, 0, 1 + ", "Area(nothing)", ")"),
    ] {
        for depth in [12, 100] {
            let line = format!("w = 1 + {}", nest(depth, open, inner, close));
            assert!(wb.run_line(&line).is_err());
            assert_eq!(objects(&wb), before, "{depth} {open}");
        }
    }
    let wide = vec!["Area(Polygon(A, B, C))"; 40].join(" + ");
    wb.run_line(&format!("w = {wide}")).unwrap();
    let time = start.elapsed();
    assert!(time < std::time::Duration::from_secs(20), "{time:?}");
}
