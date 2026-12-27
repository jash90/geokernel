//! A shape in the place of a number or of a function.

use super::*;
use geo_kernel::Value;

const SHAPES: &str = "A = (1, 2)\nB = (4, 3)\nC = (0, 6)\nl = Line(A, B)\nr = Ray(A, B)\n\
                      s = Segment(A, B)\nc: y = x^2 - x(B)\nk = Circle(A, B)\n\
                      d = CircularArc(A, B, C)\nf(x) = x^2 - 4\np = Polygon(A, B, C)\n";

#[test]
fn the_two_images_share_a_draw_until_their_separate_xml_commands_reload() {
    // Desktop writes two Translate commands and a Segment. Each Translate
    // evaluates the inline expression again on load, so compare the ranges
    // and dependencies without assuming that two random draws differ.
    for offset in ["(random(), 0)", "(RandomBetween(1, 10), 0)"] {
        let mut wb = Workbench::from_script("A = (0, 0)\nB = (2, 2)\ns = Segment(A, B)").unwrap();
        wb.run_line(&format!("u = Translate(s, {offset})")).unwrap();
        let endpoints = |wb: &Workbench| {
            let c = wb.construction();
            let id = c.id("u").unwrap();
            let (a, b) = c.segment_endpoints(id).unwrap();
            assert_eq!(c.label(a), "A'");
            assert_eq!(c.label(b), "B'");
            let Value::Segment { x1, y1, x2, y2 } = c.value(id) else {
                panic!("missing segment")
            };
            assert_eq!((y1, y2), (0., 2.));
            (x1, x2 - 2.)
        };
        let (a, b) = endpoints(&wb);
        assert!((a - b).abs() <= 1e-9);
        let bytes = wb.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        for src in ["A", "B"] {
            assert!(xml.contains(&format!(r#"<input a0="{src}" a1="{offset}"/>"#)));
        }
        let mut loaded = Workbench::default();
        loaded.load_bytes(&bytes, "translation.ggb").unwrap();
        let (a, b) = endpoints(&loaded);
        for value in [a, b] {
            if offset.contains("RandomBetween") {
                assert!(value.fract() == 0. && (1.0..=10.0).contains(&value));
            } else {
                assert!((0.0..=1.0).contains(&value));
            }
        }
    }
}

#[test]
fn a_call_of_a_line_or_a_conic() {
    for (line, input) in [
        ("w = s(2)", "s"),
        ("w = l(2) + r(1)", "r"),
        ("w = c(2)", "c"),
        ("W = (2, s(2))", "s"),
        ("w(x) = s(x) + 1", "s"),
        ("w(x) = c(x) l(x)", "c"),
        ("w = Integral(s(x), 0, 2)", "s"),
        ("w = Sum(s(j), j, 1, 3)", "s"),
        ("w: y = s(2) x", "s"),
    ] {
        check(SHAPES, line, input);
    }
}

#[test]
fn a_shape_that_is_no_graph_leaves_a_function_undefined() {
    let mut wb = Workbench::from_script(SHAPES).unwrap();
    wb.run_line("u(x) = x + k(2)").unwrap();
    wb.run_line("v(x) = r(x) + d(x)").unwrap();
    wb.run_line("w(x) = c(x)").unwrap();
    let c = wb.construction();
    let defined = |label| c.value(c.id(label).unwrap()).is_defined();
    assert_eq!(["u", "v", "w"].map(defined), [false, false, true]);
}

#[test]
fn many_nested_calls_of_shapes_take_no_long_time() {
    let mut wb = Workbench::from_script(SHAPES).unwrap();
    let nest = |depth, open: &str| format!("{}2{}", open.repeat(depth), ")".repeat(depth));
    let start = std::time::Instant::now();
    for depth in [30, 2000] {
        for (open, name) in [
            ("s(", "w"),
            ("c(", "w"),
            ("l(1 + ", "w(x)"),
            ("Max(s(", "w: x + y"),
        ] {
            let close = if open.starts_with("Max") { ")" } else { "" };
            let line = format!("{name} = {}{}", nest(depth, open), close.repeat(depth));
            let _ = wb.run_line(&line);
        }
    }
    wb.run_line("w(x) = s(x) + 1").unwrap();
    for name in 'A'..='Z' {
        let wide = ["s(x) c(x)"; 40].join(" + ");
        wb.run_line(&format!("w_{name}(x) = {wide}")).unwrap();
        wb.run_line(&format!("v_{name}(x) = w_{name}'(x)")).unwrap();
    }
    let time = start.elapsed();
    assert!(time < std::time::Duration::from_secs(20), "{time:?}");
}

#[test]
fn a_shape_in_the_place_of_a_number() {
    for (line, input) in [
        ("W = Dilate(A, s)", "s"),
        ("W = Rotate(A, s, B)", "s"),
        ("w = Integral(f, 0, s)", "s"),
        ("w = Integral(f, 0, s)", "f"),
        ("w = NIntegral(f, 0, p)", "p"),
        ("w = LowerSum(f, 0, d, 4)", "d"),
        ("w = Ellipse(A, C, s)", "s"),
        ("w(x) = Function(f, 0, s)", "s"),
        ("w = Element({1, 2, 3, 4}, s)", "s"),
        ("W = Dilate(Dilate(A, s), s)", "s"),
    ] {
        check(SHAPES, line, input);
    }
    let mut wb = Workbench::from_script(SHAPES).unwrap();
    for line in [
        "w = Sum(n, n, 1, s)",
        "w = Root(p)",
        "w = Function(d, 0, 2)",
        "w = LowerSum(s, 0, 2, 4)",
    ] {
        let count = wb.construction().len();
        assert!(wb.run_line(line).is_err(), "{line}");
        assert_eq!(wb.construction().len(), count, "{line}");
    }
}

#[test]
fn a_line_or_a_conic_in_the_place_of_a_function() {
    // CmdFunction saves the restriction as an If with the function body.
    check_saved_definition(
        SHAPES,
        "w = Function(l, 0, 2)",
        "l",
        Some("If(0 ≤ x ≤ 2, l(x))"),
    );
    for (line, input) in [
        ("w = Integral(l, 0, 2)", "l"),
        ("w = Integral(s, 0, 2)", "s"),
        ("w = IntegralBetween(f, r, 0, 1)", "r"),
        ("w = Tangent(1, c)", "c"),
        ("w = Tangent(A, l)", "l"),
        ("w = Integral(c)", "c"),
        ("W = Root(l)", "l"),
        ("W = Extremum(c)", "c"),
    ] {
        check(SHAPES, line, input);
    }
}

#[test]
fn a_free_t_is_the_variable_of_a_function() {
    let mut wb = Workbench::from_script("A = (0, 0)\n").unwrap();
    wb.run_line("q = Slope(t)").unwrap();
    wb.run_line("P = Root(t)").unwrap();
    wb.run_line("t = 3").unwrap();
    wb.run_line("v = Integral(t, 0, 2)").unwrap();
    let numbers = |wb: &Workbench| {
        let c = wb.construction();
        ["q", "v"].map(|label| c.value(c.id(label).unwrap()))
    };
    assert_eq!(numbers(&wb), [Value::Number(1.0), Value::Number(6.0)]);
    assert_eq!(
        numbers(&reopened(&wb)),
        [Value::Number(1.0), Value::Number(6.0)]
    );
    assert!(wb.undo() && wb.undo() && wb.redo() && wb.redo());
    assert_eq!(numbers(&wb), [Value::Number(1.0), Value::Number(6.0)]);
    assert!(wb.run_line("w = Slope(a)").is_err());
}

#[test]
fn many_nested_commands_of_shapes_take_no_long_time() {
    let mut wb = Workbench::from_script(SHAPES).unwrap();
    let start = std::time::Instant::now();
    for depth in [12, 60, 2000] {
        for (open, close) in [
            ("Dilate(", ", s)"),
            ("Rotate(", ", s, B)"),
            ("Tangent(", ", l)"),
        ] {
            let line = format!("W = {}A{}", open.repeat(depth), close.repeat(depth));
            let _ = wb.run_line(&line);
        }
    }
    let time = start.elapsed();
    assert!(time < std::time::Duration::from_secs(20), "{time:?}");
}

#[test]
fn a_copy_of_a_line_a_segment_or_a_curve() {
    let script = format!("{SHAPES}j = Curve(t2 + x(A), t2^2, t2, 0, 2)\n");
    for input in ["l", "r", "s", "c", "k", "j"] {
        check(&script, &format!("w = {input}"), input);
    }
    let mut wb = Workbench::from_script(&script).unwrap();
    for line in ["D1 = s", "E1 = D1", "w = xAxis", "v = E1 + 1"] {
        wb.run_line(line)
            .unwrap_or_else(|error| panic!("{line}: {error}"));
    }
    let kinds = |wb: &Workbench| {
        let c = wb.construction();
        ["D1", "E1", "w", "v"].map(|label| c.kind(c.id(label).unwrap()))
    };
    use geo_kernel::Kind::{Line, Number, Segment};
    assert_eq!(kinds(&wb), [Segment, Segment, Line, Number]);
    assert_eq!(kinds(&reopened(&wb)), [Segment, Segment, Line, Number]);
}

#[test]
fn a_shape_at_the_end_of_a_range() {
    for line in [
        "w = Sequence(n, n, 1, s)",
        "w = Sequence(n, n, s, 9)",
        "w = Sequence(n, n, 1, 9, s)",
        "w = Sequence(1, s)",
        "w = RandomBetween(3, s)",
    ] {
        check(SHAPES, line, "s");
    }
    let mut wb = Workbench::from_script(SHAPES).unwrap();
    // An integral length gives exactly one possible draw on every replay.
    // With sqrt(10) on both sides GeoGebra swaps ceil and floor and can
    // draw either 3 or 4. A reload is free to draw again (AlgoRandom).
    check(
        &SHAPES.replace("B = (4, 3)", "B = (4, 2)"),
        "w = RandomBetween(s, s)",
        "s",
    );
    wb.run_line("r0 = RandomBetween(s, s)").unwrap();
    let check_draw = |wb: &Workbench| {
        let c = wb.construction();
        assert!(matches!(
            c.value(c.id("r0").unwrap()),
            Value::Number(3.0 | 4.0)
        ));
    };
    check_draw(&wb);
    assert!(wb.undo());
    assert!(wb.redo());
    check_draw(&wb);
    wb.run_line("w = RandomBetween(6, p)").unwrap();
    wb.run_line("v = RandomBetween(1, p, 20)").unwrap();
    let c = wb.construction();
    assert_eq!(c.value(c.id("w").unwrap()), Value::Number(6.0));
    assert_eq!(c.kind(c.id("v").unwrap()), geo_kernel::Kind::List);
}
