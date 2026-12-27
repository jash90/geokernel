//! Texts of objects that commands make. The recordings of the group
//! `commandtexts` hold the reference's side.

use geo_kernel::{script, Construction, Value};

fn construction(lines: &[&str]) -> Construction {
    let mut c = Construction::new();
    for line in lines {
        script::exec(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    c
}

fn text(c: &Construction, label: &str) -> String {
    c.text(c.id(label).expect("a text"))
        .expect("a text")
        .to_string()
}

#[test]
fn simplify_keeps_the_previous_text_while_its_input_is_empty() {
    let mut c = construction(&[
        "n = 1",
        "t = If(n > 0, \"x+\" + n, \"\")",
        "result = Simplify(t)",
    ]);
    let n = c.id("n").unwrap();
    assert_eq!(text(&c, "result"), "x + 1");
    c.set_number(n, 0.0).unwrap();
    assert_eq!(text(&c, "t"), "");
    assert_eq!(text(&c, "result"), "x + 1");
    c.set_number(n, 2.0).unwrap();
    assert_eq!(text(&c, "result"), "x + 2");
}

#[test]
fn a_definition_text_names_the_command() {
    let c = construction(&[
        "L = {3, 1, 2}",
        "a = First(L, 2)",
        "b = Element(L, 2)",
        "d = Join(L, {4})",
        "g = Sequence(k^2, k, 1, 3)",
        "ta = Text(a, false)",
        "tb = Text(b, false)",
        "td = Text(d, false)",
        "tg = Text(g, false)",
        "la = FormulaText(a, false, true)",
        "va = Text(a)",
    ]);
    assert_eq!(text(&c, "ta"), "First(L, 2)");
    assert_eq!(text(&c, "tb"), "Element(L, 2)");
    assert_eq!(text(&c, "td"), "Join({L, {4}})");
    assert_eq!(text(&c, "tg"), "Sequence(k², k, 1, 3)");
    assert_eq!(text(&c, "la"), r"a\, = \,First\left(L, 2 \right)");
    assert_eq!(text(&c, "va"), "{3, 1}");
}

#[test]
fn a_tangent_to_a_function_is_explicit() {
    let c = construction(&[
        "f(x) = x^2",
        "A = (1, 1)",
        "B = (2, 3)",
        "g = Tangent(A, f)",
        "h = Line(A, B)",
        "tg = Text(g)",
        "th = Text(h)",
        "dg = Text(g, false)",
    ]);
    assert_eq!(text(&c, "tg"), "y = 2x - 1");
    assert_eq!(text(&c, "th"), "-2x + y = -1");
    assert_eq!(text(&c, "dg"), "Tangent(A, f)");
}

#[test]
fn vectors_in_latex() {
    let c = construction(&[
        "a = 3",
        "u = (3, 4)",
        "w = (a, 2a)",
        "q = 2u",
        "d = (1.5, 2.25)",
        "r = (1; 30°)",
        "tw = FormulaText(w, false)",
        "tq = FormulaText(q, false)",
        "td = FormulaText(d)",
        "tr = FormulaText(r)",
    ]);
    assert_eq!(
        text(&c, "tw"),
        r"\left( \begin{align}a \\ 2 \; a \end{align} \right)"
    );
    assert_eq!(text(&c, "tq"), r"2 \; u");
    assert_eq!(
        text(&c, "td"),
        r"\left( \begin{align}1\hspace{-0.2em} &.5 \\ 2\hspace{-0.2em} &.25 \end{align} \right)"
    );
    assert_eq!(text(&c, "tr"), "(1; 30°)");
}

#[test]
fn an_exponential_distribution_writes_its_rate() {
    let c = construction(&[
        "r = 3",
        "a = Exponential(2, x, true)",
        "b = Exponential(r, x, false)",
        "ta = Text(a)",
        "tb = Text(b, false)",
    ]);
    assert_eq!(text(&c, "ta"), "If(x < 0, 0, 1 - ℯ^(-2x))");
    assert_eq!(text(&c, "tb"), "If(x < 0, 0, 3 ℯ^(-3 x))");
}

#[test]
fn calls_take_square_brackets() {
    let mut c = construction(&[
        "a = 2",
        "b = Min[a, 3]",
        "d = Sum[{1, 2, a}]",
        "f(x) = sin[a x]",
        "g = Max(Min[a, 2], 5) + 1",
    ]);
    let number = |c: &Construction, label| match c.value(c.id(label).unwrap()) {
        Value::Number(value) => value,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        [number(&c, "b"), number(&c, "d"), number(&c, "g")],
        [2.0, 5.0, 6.0]
    );
    for line in [
        "h = f[2]",
        "k[x] = x^2",
        "m = Mod({1, 2}, 2)",
        "m = Div(7, {2, 3})",
    ] {
        assert!(script::exec(&mut c, line).is_err(), "{line}");
    }
}

#[test]
fn a_copied_arc_prints_its_command() {
    let c = construction(&[
        "A = (0, 0)",
        "B = (2, 0)",
        "C = (0, 1)",
        "ar = CircularArc(A, B, C)",
        "L = {ar}",
        "e = Element(L, 1)",
        "tde = Text(e, false)",
        "tne = FormulaText(e, false, true)",
        "tle = FormulaText(e)",
    ]);
    let e = c.id("e").expect("the copy");
    let arc = c.arc(e).expect("an arc record");
    // `AlgoListElement` copies the parameters but not the arc length
    assert_eq!(arc.arc_length(), 0.0);
    assert_eq!(text(&c, "tde"), "Element(L, 1)");
    assert_eq!(text(&c, "tne"), r"e\, = \,Element\left(L, 1 \right)");
    assert_eq!(text(&c, "tle"), r"\pi ");
}

#[test]
fn a_tree_with_the_imaginary_unit_takes_complex_roots() {
    let c = construction(&[
        "a = 25",
        "Q = sqrt(-a) + i",
        "Q2 = cbrt(-a) + i",
        "Q3 = asin(a / 10) + i",
        "Q4 = ln(-a) + i",
        "Q6 = sqrt(a - 30) i",
        "q1 = sqrt(-a)",
        "tvQ = Text(Q)",
        "tdQ3 = Text(Q3, false)",
    ]);
    let point = |label: &str| match c.value(c.id(label).expect("a point")) {
        Value::Point { x, y } => (x, y),
        other => panic!("{label}: {other:?}"),
    };
    let close =
        |(x, y): (f64, f64), (u, v): (f64, f64)| (x - u).abs() < 1e-9 && (y - v).abs() < 1e-9;
    assert!(close(point("Q"), (0.0, 6.0)));
    // `cbrt` and `ln` stay real, so these keep the real values
    assert!(close(point("Q2"), (-(25f64.cbrt()), 1.0)));
    assert!(close(
        point("Q3"),
        (std::f64::consts::FRAC_PI_2, -0.5667992369724109)
    ));
    assert!(!c.value(c.id("Q4").unwrap()).is_defined());
    assert!(close(point("Q6"), (-(5f64.sqrt()), 0.0)));
    // a list, a pair or `If` keeps its root real (`forceComplexArithmetic`
    // descends into operations only), and `real(i)` forces a complex root
    let c2 = construction(&[
        "a = 25",
        "P5 = Element({sqrt(-a)}, 1) + i",
        "P6 = sqrt(-a) + real(i)",
        "P9 = nroot(-a, 3) + i",
    ]);
    assert!(!c2.value(c2.id("P5").unwrap()).is_defined());
    // a list element, an `If` branch and the argument of a function are
    // roots of their own; a function's tree is never forced
    let c4 = construction(&[
        "a = 25",
        "M = If(a > 0, sqrt(-a) + i)",
        "g(x) = x^2",
        "G = g(sqrt(-a)) + i",
        "f(x) = sqrt(x) + real(i)",
        "b = f(4)",
        "d = f(-4)",
        "tL = Text({sqrt(-a) + i})",
    ]);
    for (label, expected) in [("M", (0.0, 6.0)), ("G", (-25.0, 1.0))] {
        match c4.value(c4.id(label).unwrap()) {
            Value::Point { x, y } => assert!(close((x, y), expected), "{label}"),
            other => panic!("{label}: {other:?}"),
        }
    }
    assert_eq!(c4.value(c4.id("b").unwrap()), Value::Number(2.0));
    assert!(!c4.value(c4.id("d").unwrap()).is_defined());
    assert_eq!(text(&c4, "tL"), "{6\u{3af}}");
    // a free complex number keeps the expression it was made by
    let c3 = construction(&["W = nroot(-64, 4) + i", "tdW = Text(W, false)"]);
    assert_eq!(text(&c3, "tdW"), "nroot(-64,4) + \u{3af}");
    match c2.value(c2.id("P6").unwrap()) {
        Value::Point { x, y } => assert!(close((x, y), (0.0, 5.0))),
        other => panic!("P6: {other:?}"),
    }
    match c2.value(c2.id("P9").unwrap()) {
        Value::Point { x, y } => assert!(close((x, y), (1.462008869106433, 3.532273642408658))),
        other => panic!("P9: {other:?}"),
    }
    // without the imaginary unit the root of a negative number is undefined
    assert!(!c.value(c.id("q1").unwrap()).is_defined());
    assert_eq!(text(&c, "tvQ"), "6\u{3af}");
    assert_eq!(text(&c, "tdQ3"), "sin\u{207b}\u{b9}(a / 10) + \u{3af}");
}

#[test]
fn the_frequency_table_size_limit_includes_escaped_percent_signs() {
    // The formatting and the single count take 66 bytes. The table
    // switches to its LaTeX template on the next evaluation.
    let mut c = construction(&[
        "n = 524256",
        r#"s = "%" ^ n"#,
        "v = FrequencyTable({s})",
        "m = Length(v)",
    ]);
    let n = c.id("n").unwrap();
    let v = c.id("v").unwrap();
    let m = c.id("m").unwrap();
    assert_eq!(c.text(v).unwrap().len(), 524256 + 66);
    assert!(c.read_frequency_table(v));
    assert!(!c.read_frequency_table(v));
    assert_eq!(c.value(v), Value::Undefined);
    assert_eq!(c.value(m), Value::Undefined);
    c.set_number(n, 524255.0).unwrap();
    assert_eq!(c.text(v).unwrap().len(), 1 << 20);
    assert_eq!(c.value(m), Value::Number(1048576.0));
}

#[test]
fn long_repeated_labels_respect_the_shared_frequency_work_budget() {
    use geo_kernel::expr::{with_evaluation_budget, work_done};
    for line in ["v = FrequencyTable(l)", "v = BarChart(l, 1)"] {
        let mut c = construction(&[r#"s = "word" ^ 250"#, "l = {s,s,s,s,s,s,s,s}"]);
        let before = work_done();
        with_evaluation_budget(12000, || script::exec(&mut c, line)).unwrap();
        assert_eq!(c.value(c.id("v").unwrap()), Value::Undefined, "{line}");
        assert!(work_done() - before <= 12000);
        assert!(script::exec(&mut c, "w = FrequencyTable(l)").is_ok());
        assert!(text(&c, "w").contains("&8"));
    }
}
