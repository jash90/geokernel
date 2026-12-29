use super::*;

#[test]
fn point_context_keeps_complex_arithmetic_in_edits_and_saved_expressions() {
    let mut typed = Workbench::from_script("P = 1 + 2i").unwrap();
    let input = typed.point_redefinition("P = sqrt(-25)").unwrap();
    typed.run_line(&input).unwrap();
    let mut imported = Workbench::default();
    let xml = r#"<geogebra><construction>
        <expression label="P" type="point" exp="sqrt(-25)"/>
        <element type="point" label="P"><coords x="0" y="5" z="1"/></element>
        </construction></geogebra>"#;
    imported
        .load_bytes(xml.as_bytes(), "complex-point.ggb")
        .unwrap();
    for (source, book) in [("edited", typed), ("imported", imported)] {
        let c = book.construction();
        let id = c.id("P").unwrap();
        assert_eq!(
            c.coordinate_mode(id),
            Some(geo_kernel::algo::point::CoordMode::Complex),
            "{source}"
        );
        assert_eq!(c.coordinate_value(id).as_deref(), Some("5ί"), "{source}");
    }
}

#[test]
fn typed_text_preserves_punctuation_and_does_not_require_a_label() {
    let mut wb = Workbench::from_script("P = (3, 4)").unwrap();
    wb.run_line(r#""P = " + P"#).unwrap();
    wb.run_line(r#""Heading: value #1""#).unwrap();
    wb.run_line(r#"alias: "x = y""#).unwrap();
    let c = wb.construction();
    let texts: Vec<_> = c.ids().filter_map(|id| c.text(id)).collect();
    assert_eq!(texts, ["P = (3, 4)", "Heading: value #1", "x = y"]);
    assert_eq!(c.text(c.id("alias").unwrap()), Some("x = y"));
}

fn triangle() -> Workbench {
    Workbench::from_script(include_str!("../../../../examples/triangle.geo")).unwrap()
}

fn labels(w: &Workbench) -> Vec<String> {
    let c = w.construction();
    c.ids().map(|id| c.label(id).to_owned()).collect()
}

#[test]
fn run_line_adds_an_object_and_records_history() {
    let mut w = triangle();
    let n = w.construction().len();
    let v = w.version();
    w.run_line("Z = Midpoint(A, B)").unwrap();
    assert_eq!(w.construction().len(), n + 1);
    assert!(w.version() > v);
    assert_eq!(w.history.len(), 1);
}

#[test]
fn both_label_forms_and_bare_definitions_work() {
    let mut w = Workbench::default();
    w.run_line("A = (0, 0)").unwrap();
    w.run_line("B: (4, 0)").unwrap();
    w.run_line("f: Line(A, B)").unwrap();
    w.run_line("Midpoint(A, B)").unwrap();
    w.run_line("(1, 2)").unwrap();
    w.run_line("Circle(A, B)").unwrap();
    assert_eq!(labels(&w), ["A", "B", "f", "C", "D", "c"]);
    assert_eq!(w.rows()[2].head, "f = Line(A, B)");
}

/// A bare label defines nothing. Typed in the input bar it is an undo step
/// all the same; a script line (`run_lines`) stores none.
#[test]
fn bare_label_reads_leave_the_journal_and_version_unchanged() {
    let mut w = Workbench::default();
    w.run_line("A = (1, 2)").unwrap();
    let text = w.snapshot_text();
    let version = w.version();
    w.run_line("A").unwrap();
    assert_eq!(w.undo_depth(), (2, 0), "the typed label");
    w.run_lines(&[" A # read".into()]).unwrap();
    assert_eq!(w.version(), version);
    assert_eq!(w.undo_depth(), (2, 0), "a script line");
    assert_eq!(w.snapshot_text(), text);
    assert_eq!(w.log.rhs_of("A"), Some("(1, 2)"));
    assert_eq!(w.log.definitions().filter(|(l, _)| *l == "A").count(), 1);
    assert_eq!(labels(&w), ["A"]);

    let clean = Workbench::from_script("A = (1, 2)").unwrap();
    let clean_bytes = clean.export_ggb(None).unwrap();
    let expected_xml = geo_import::archive::extract_xml(&clean_bytes).unwrap();
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&format!("{text}\nA\nA # labels: A\n"))
        .unwrap()
        .is_empty());
    for document in [&w, &restored] {
        let bytes = document.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        assert_eq!(xml, expected_xml);
        assert!(xml.contains(r#"<coords x="1" y="2" z="1"/>"#));
    }

    // the step of the label is taken back alone, and A stays as typed
    let at_one_two = |w: &Workbench| {
        let c = w.construction();
        matches!(c.id("A").map(|a| c.value(a)), Some(Value::Point { x, y })
            if (x - 1.0).abs() < 1e-9 && (y - 2.0).abs() < 1e-9)
    };
    assert!(w.undo());
    assert_eq!(w.undo_depth(), (1, 1));
    assert!(at_one_two(&w), "first undo");
    assert_eq!(w.log.rhs_of("A"), Some("(1, 2)"));
    assert!(w.undo());
    assert_eq!(w.undo_depth(), (0, 2));
    assert!(w.construction().id("A").is_none());
    assert!(!w.undo());
    assert!(w.redo());
    assert_eq!(w.undo_depth(), (1, 1));
    assert!(at_one_two(&w), "first redo");
    assert!(w.redo());
    assert_eq!(w.undo_depth(), (2, 0));
    assert!(at_one_two(&w), "second redo");
    assert_eq!(w.snapshot_text(), text);
    assert!(!w.redo());

    // a label that does not exist at the current step is an error, no step
    let mut w = Workbench::default();
    w.run_line("A = (1, 2)").unwrap();
    w.run_line("B = (3, 4)").unwrap();
    assert!(w.set_construction_step(0));
    let depth = w.undo_depth();
    assert!(w.run_line("B").is_err());
    assert_eq!(w.undo_depth(), depth, "a label after the current step");
}

/// The number `k` and the slider `w` in the construction order k, w, with
/// the value and both ends of `w`.
fn check_end_follows(w: &Workbench, [value, min, max]: [f64; 3], at: &str) {
    let c = w.construction();
    let order: Vec<&str> = c.protocol_elements().map(|id| c.label(id)).collect();
    assert_eq!(order, ["k", "w"], "{at}");
    let id = c.id("w").unwrap_or_else(|| panic!("{at}: no w"));
    match c.value(id) {
        geo_kernel::Value::Number(v) => assert!((v - value).abs() < 1e-9, "{at}: w = {v}"),
        other => panic!("{at}: w is {other:?}"),
    }
    let bounds = c.slider_bounds(id);
    for (end, bound) in [min, max].into_iter().enumerate() {
        assert!(
            bounds[end].is_some_and(|b| (b - bound).abs() < 1e-9),
            "{at}: end {end} of {bounds:?}"
        );
    }
}

/// `k` is the number `value`, which `w` follows from `value` to `value + 10`.
fn check_numeric_end(w: &Workbench, value: f64, at: &str) {
    let c = w.construction();
    let k = c.id("k").unwrap_or_else(|| panic!("{at}: no k"));
    assert_eq!(c.kind(k), Kind::Number, "{at}");
    assert_eq!(c.value(k), geo_kernel::Value::Number(value), "{at}");
    check_end_follows(w, [value, value, value + 10.], at);
}

/// Desktop 112919f probe: k=false (or true), w=Slider(k,k+10), k=false
/// typed again, k=4, SetValue(k,7), undo, redo. The repeated boolean is set
/// in place (AlgebraProcessor: both independent, one class). `k + 10` is an
/// algorithm child, so k=4 makes Construction.replace build the construction
/// again with k once, in its place: 4/4/14, then 7/7/17.
#[test]
fn a_value_typed_again_does_not_keep_a_slider_end_from_its_redefinition() {
    for (start, again) in [
        ("false", "false"),
        ("true", "false"),
        ("true", "true"),
        ("false", "true"),
    ] {
        let at = format!("{start}, {again}");
        let mut w = Workbench::from_script(&format!("k={start}\nw=Slider(k,k+10)")).unwrap();
        w.run_line(&format!("k={again}")).unwrap();
        let c = w.construction();
        assert_eq!(c.kind(c.id("k").unwrap()), Kind::Boolean, "{at}");
        w.run_line("k=4").unwrap();
        check_numeric_end(&w, 4., &format!("{at}: redefined"));
        assert_eq!(w.log.rhs_of("k"), Some("4"), "{at}");
        assert_eq!(
            w.log.definitions().filter(|(l, _)| *l == "k").count(),
            1,
            "{at}"
        );
        w.run_line("SetValue(k,7)").unwrap();
        check_numeric_end(&w, 7., &format!("{at}: set"));
        assert!(w.undo(), "{at}");
        check_numeric_end(&w, 4., &format!("{at}: undo"));
        assert!(w.redo(), "{at}");
        check_numeric_end(&w, 7., &format!("{at}: redo"));
    }
}

/// Desktop 112919f probe: k=2, w=Slider(k,k+10), k=false, k=4, SetValue(k,7),
/// undo, redo. Both redefinitions build the construction again, and the
/// order stays k, w: 2 in 0..10, then 4/4/14 and 7/7/17.
#[test]
fn a_slider_end_follows_two_redefinitions_of_its_number() {
    let mut w = Workbench::from_script("k=2\nw=Slider(k,k+10)").unwrap();
    w.run_line("k=false").unwrap();
    check_end_follows(&w, [2., 0., 10.], "boolean");
    w.run_line("k=4").unwrap();
    check_numeric_end(&w, 4., "redefined");
    w.run_line("SetValue(k,7)").unwrap();
    check_numeric_end(&w, 7., "set");
    assert!(w.undo());
    check_numeric_end(&w, 4., "undo");
    assert!(w.redo());
    check_numeric_end(&w, 7., "redo");
}

/// Only a literal of the class of the first entry is a value set in place.
/// `Construction.replace` reads each object once, with its last definition:
/// the earlier ones go, also those of another class and those that read
/// something (`other-interval-*` in the recording of the redefinitions).
#[test]
fn earlier_definitions_of_an_object_go_with_its_first_line() {
    let w = Workbench::from_script("k=false\nw=Slider(k,k+10)").unwrap();
    for line in [
        "k = true",
        "k = 2",
        "k = w > 3",
        "k = !false",
        "k = true # note",
    ] {
        let mut log = w.log.clone();
        log.push_definition(vec!["k".to_owned()], line.to_owned());
        let moved = log.replaced("k", "k = 4").expect(line);
        assert_eq!(moved.rhs_of("k"), Some("4"), "{line}");
        let lines: Vec<_> = moved.definitions().map(|(label, _)| label).collect();
        assert_eq!(lines, ["k", "w"], "{line}");
    }
    // The other outputs of a command would lose their line.
    let pair = Workbench::from_script("c: x^2 + y^2 = 4\nl: y = 0\nP = Intersect(c, l)").unwrap();
    let mut log = pair.log.clone();
    log.push_definition(
        vec!["P_{1}".to_owned(), "P_{2}".to_owned()],
        "{P_{1}, P_{2}} = Intersect(l, c)".to_owned(),
    );
    assert!(log.replaced("P_{1}", "P_{1} = (1, 1)").is_none());
}

/// Types `line` and returns whether it stored an undo step. A line that
/// stores none leaves the journal as it was.
fn typed_stores_a_step(w: &mut Workbench, line: &str) -> bool {
    let (steps, text) = (w.undo_depth().0, w.snapshot_text());
    w.run_line(line).unwrap();
    let stored = w.undo_depth().0 - steps;
    assert!(stored <= 1, "{line}: {stored} steps");
    if stored == 0 {
        assert_eq!(w.snapshot_text(), text, "{line}");
    }
    stored == 1
}

fn has(w: &Workbench, label: &str) -> bool {
    w.construction().id(label).is_some()
}

/// Desktop 112919f, compiled FileAppState in the headless harness: k=false
/// (or true), P=(2,2), k=false again; the first undo keeps P, the second
/// removes it. AlgebraInputD evaluates with storeUndo = true and
/// UndoManagerD keeps the checkpoint, as FileAppState.equalsTo is always
/// false: the same literal is a step although the XML is the same. Typing
/// it once more is one more step, and so it is with w=Slider(k,10) between
/// k and P.
#[test]
fn a_boolean_literal_typed_again_stores_a_step() {
    for value in ["false", "true"] {
        for slider in [false, true] {
            let at = format!("{value}, slider {slider}");
            let is = |w: &Workbench, at: &str| {
                let c = w.construction();
                let k = c.id("k").unwrap_or_else(|| panic!("{at}: no k"));
                assert_eq!(c.value(k), Value::Bool(value == "true"), "{at}");
                assert_eq!(has(w, "w"), slider, "{at}");
            };
            let mut w = Workbench::default();
            w.run_line(&format!("k={value}")).unwrap();
            if slider {
                w.run_line("w=Slider(k,10)").unwrap();
            }
            w.run_line("P=(2,2)").unwrap();
            let steps = w.undo_depth().0;
            for _ in 0..2 {
                assert!(typed_stores_a_step(&mut w, &format!("k={value}")), "{at}");
                is(&w, &at);
            }
            assert_eq!(w.undo_depth(), (steps + 2, 0), "{at}");
            // each literal is taken back alone, and P stays
            assert!(w.undo(), "{at}");
            assert_eq!(w.undo_depth(), (steps + 1, 1), "{at}");
            assert!(has(&w, "P"), "{at}: first undo");
            is(&w, &at);
            assert!(w.undo(), "{at}");
            assert_eq!(w.undo_depth(), (steps, 2), "{at}");
            assert!(has(&w, "P"), "{at}: second undo");
            is(&w, &at);
            // only the step before them removes P
            assert!(w.undo(), "{at}");
            assert_eq!(w.undo_depth(), (steps - 1, 3), "{at}");
            assert!(!has(&w, "P"), "{at}: third undo");
            is(&w, &at);
            assert!(w.redo(), "{at}");
            assert!(has(&w, "P"), "{at}: first redo");
            assert!(w.redo(), "{at}");
            assert!(has(&w, "P"), "{at}: second redo");
            is(&w, &at);
            assert!(w.redo(), "{at}");
            assert_eq!(w.undo_depth(), (steps + 2, 0), "{at}");
            assert!(has(&w, "P"), "{at}: third redo");
            is(&w, &at);
            assert!(!w.redo(), "{at}");
        }
    }
}

/// The same probe with k=2, and with a slider: k=Slider(0,10), P=(2,2), k=0
/// is a step although the value stays, and so is every k=0 typed after it
/// (each undo keeps P until the steps of the literals are used up).
#[test]
fn a_numeric_literal_typed_again_stores_a_step() {
    for slider in [false, true] {
        let at = format!("slider {slider}");
        let is_two = |w: &Workbench, at: &str| {
            let c = w.construction();
            let k = c.id("k").unwrap_or_else(|| panic!("{at}: no k"));
            assert!(
                matches!(c.value(k), Value::Number(v) if (v - 2.0).abs() < 1e-9),
                "{at}: {:?}",
                c.value(k)
            );
            assert_eq!(has(w, "w"), slider, "{at}");
        };
        let mut w = Workbench::default();
        w.run_line("k=2").unwrap();
        if slider {
            w.run_line("w=Slider(k,10)").unwrap();
        }
        w.run_line("P=(2,2)").unwrap();
        let steps = w.undo_depth().0;
        for _ in 0..2 {
            assert!(typed_stores_a_step(&mut w, "k=2"), "{at}");
        }
        let c = w.construction();
        assert_eq!(c.value(c.id("k").unwrap()), Value::Number(2.), "{at}");
        assert_eq!(w.undo_depth(), (steps + 2, 0), "{at}");
        assert!(w.undo(), "{at}");
        assert!(has(&w, "P"), "{at}: first undo");
        is_two(&w, &at);
        assert!(w.undo(), "{at}");
        assert!(has(&w, "P"), "{at}: second undo");
        is_two(&w, &at);
        assert!(w.undo(), "{at}");
        assert_eq!(w.undo_depth(), (steps - 1, 3), "{at}");
        assert!(!has(&w, "P"), "{at}: third undo");
        assert!(has(&w, "k"), "{at}");
        is_two(&w, &at);
        assert!(w.redo(), "{at}");
        assert!(has(&w, "P"), "{at}: first redo");
        assert!(w.redo(), "{at}");
        assert!(w.redo(), "{at}");
        assert_eq!(w.undo_depth(), (steps + 2, 0), "{at}");
        assert!(has(&w, "P"), "{at}: third redo");
        is_two(&w, &at);
    }

    let mut w = Workbench::default();
    w.run_line("k=Slider(0,10)").unwrap();
    w.run_line("P=(2,2)").unwrap();
    let steps = w.undo_depth().0;
    assert!(typed_stores_a_step(&mut w, "k=0"));
    for _ in 0..2 {
        assert!(typed_stores_a_step(&mut w, "k=0"));
    }
    // the slider keeps its one name, with P after it
    assert_eq!(labels(&w), ["k", "P"]);
    for undone in 1..=3 {
        assert!(w.undo(), "undo {undone}");
        assert_eq!(w.undo_depth(), (steps + 3 - undone, undone));
        assert!(has(&w, "P"), "undo {undone}");
        assert_eq!(labels(&w), ["k", "P"], "undo {undone}");
    }
    assert!(w.undo());
    assert!(!has(&w, "P"));
    assert!(has(&w, "k"));
    for redone in 1..=4 {
        assert!(w.redo(), "redo {redone}");
        assert!(has(&w, "P"), "redo {redone}");
    }
    assert!(!w.redo());
    assert_eq!(labels(&w), ["k", "P"]);
}

/// A slider that was given the value it has, twice, is still the one object
/// `k` when it is typed as a slider again, and when another value follows.
#[test]
fn a_slider_keeps_its_label_when_it_is_retyped_after_a_repeated_literal() {
    let mut w = Workbench::default();
    w.run_line("k=Slider(0,10)").unwrap();
    w.run_line("P=(2,2)").unwrap();
    for _ in 0..2 {
        assert!(typed_stores_a_step(&mut w, "k=0"));
    }
    let steps = w.undo_depth().0;
    let value = |w: &Workbench| w.construction().value(w.construction().id("k").unwrap());
    w.run_line("k=Slider(0,10)").unwrap();
    assert_eq!(labels(&w), ["k", "P"], "typed as a slider again");
    let retyped = value(&w);
    assert!(typed_stores_a_step(&mut w, "k=3"));
    assert_eq!(labels(&w), ["k", "P"], "another value");
    let c = w.construction();
    assert_eq!(c.kind(c.id("k").unwrap()), Kind::Number);
    assert!(matches!(value(&w), Value::Number(v) if (v - 3.0).abs() < 1e-9));
    assert!(w.undo());
    assert_eq!(value(&w), retyped, "undo of the value");
    assert_eq!(labels(&w), ["k", "P"], "undo of the value");
    while w.undo_depth().0 > steps {
        assert!(w.undo());
        assert_eq!(labels(&w), ["k", "P"]);
    }
    assert!(w.redo());
    assert_eq!(labels(&w), ["k", "P"], "redo");
}

/// Desktop 112919f, the same harness: a `SetValue` typed in the input bar is
/// a step also when the value and the definition stay, and when a slider
/// clamps to the value it has. P=(2,2) before it survives the first undo.
#[test]
fn a_typed_set_value_to_the_same_value_stores_a_step() {
    let slider: &[&str] = &["k=Slider(0,10)"];
    // the first set takes the literal away; the next ones change nothing
    let boolean: &[&str] = &["k=false", "SetValue(k,false)"];
    for (first, set) in [
        (slider, "SetValue(k,0)"),
        (slider, "SetValue(k,k)"),
        // past the end of the slider: clamped to the value it has
        (slider, "SetValue(k,-5)"),
        (boolean, "SetValue(k,false)"),
        (boolean, "SetValue(k,7)"),
    ] {
        let at = format!("{first:?}, {set}");
        let mut w = Workbench::default();
        for line in first {
            w.run_line(line).unwrap();
        }
        w.run_line("P=(2,2)").unwrap();
        let value = |w: &Workbench| w.construction().value(w.construction().id("k").unwrap());
        let before = value(&w);
        let steps = w.undo_depth().0;
        for typed in 1..=2 {
            w.run_line(set).unwrap();
            assert_eq!(w.undo_depth(), (steps + typed, 0), "{at}");
            assert_eq!(value(&w), before, "{at}");
        }
        assert!(w.undo(), "{at}");
        assert!(has(&w, "P"), "{at}: first undo");
        assert!(w.undo(), "{at}");
        assert_eq!(w.undo_depth(), (steps, 2), "{at}");
        assert!(has(&w, "P"), "{at}: second undo");
        assert_eq!(value(&w), before, "{at}");
        assert!(w.undo(), "{at}");
        assert!(!has(&w, "P"), "{at}: third undo");
        assert!(has(&w, "k"), "{at}");
        assert!(w.redo(), "{at}");
        assert!(has(&w, "P"), "{at}: first redo");
        assert!(w.redo(), "{at}");
        assert!(w.redo(), "{at}");
        assert_eq!(w.undo_depth(), (steps + 2, 0), "{at}");
        assert_eq!(value(&w), before, "{at}");
    }
}

/// What is not typed keeps the rule it had: the internal `set_value`, a
/// script line (`run_command`) and a value set by hand store no step for
/// the value the object has, and a typed line that fails stores none.
#[test]
fn only_a_typed_set_value_stores_the_step_of_an_unchanged_value() {
    let mut w = Workbench::default();
    w.run_line("k=Slider(0,10)").unwrap();
    w.run_line("P=(2,2)").unwrap();
    w.run_line("SetValue(k,0)").unwrap();
    let depth = w.undo_depth();
    let text = w.snapshot_text();

    w.set_value("k", "0").unwrap();
    assert_eq!(w.undo_depth(), depth, "the internal set");
    let k = w.construction().id("k").unwrap();
    assert!(!w.set_number(k, 0.0));
    assert_eq!(w.undo_depth(), depth, "a value set by hand");
    w.set_scripts_allowed(true);
    w.run_command("SetValue(k,0)").unwrap();
    assert_eq!(w.undo_depth(), depth, "a script line");
    assert_eq!(w.snapshot_text(), text);

    // a line that fails invents no step
    assert!(w.run_line("SetValue(nope,0)").is_err());
    assert!(w.run_line("SetValue(k)").is_err());
    for _ in 0..2 {
        assert!(w.run_line("SetColor(P,1,0,0,1)").is_err());
    }
    assert_eq!(w.undo_depth(), depth, "a failed line");
    assert_eq!(w.snapshot_text(), text);

    // one typed set is one step, also when it changes the value
    w.run_line("SetValue(k,4)").unwrap();
    assert_eq!(w.undo_depth(), (depth.0 + 1, 0));
    assert!(w.undo());
    assert_eq!(w.undo_depth(), (depth.0, 1));
    assert!(has(&w, "P"));

    // a typed step command is a step of its own (`step-command-undo`)
    let mut w = Workbench::default();
    w.run_line("k=2").unwrap();
    w.run_line("P=(2,2)").unwrap();
    let depth = w.undo_depth().0;
    w.run_line("SetConstructionStep(1)").unwrap();
    assert_eq!(w.undo_depth(), (depth + 1, 0));
    assert!(w.undo());
    assert_eq!(w.undo_depth(), (depth, 1));
    assert!(has(&w, "k") && has(&w, "P"));
    assert_eq!(w.construction_step(), w.last_construction_step());
    assert!(w.undo());
    assert!(has(&w, "k") && !has(&w, "P"));
}

/// What the probes of the typed commands read of the point `A`: its value,
/// whether it is fixed, its caption, its colour, whether its label shows
/// and whether it is hidden.
type LookOfA = (
    Value,
    Option<bool>,
    Option<String>,
    Option<[u8; 3]>,
    bool,
    bool,
);

/// `None` when the document has no `A`.
fn look_of_a(w: &Workbench) -> Option<LookOfA> {
    let c = w.construction();
    let a = c.id("A")?;
    let (appearance, drawing) = (c.appearance(a), c.drawing_style(a));
    Some((
        c.value(a),
        appearance.fixed,
        appearance.caption.clone(),
        drawing.color,
        drawing.show_label,
        w.log.hidden.contains("A"),
    ))
}

/// The six commands probed with `A=(1,2)`, each written so that typing it
/// again changes nothing.
const REPEATED_EDITS: [&str; 6] = [
    "SetCoords(A,1,2)",
    "SetFixed(A,true)",
    "SetColor(A,1,0,0)",
    "SetCaption(A,\"ZZZ\")",
    "ShowLabel(A,true)",
    "SetVisibleInView(A,1,true)",
];

/// Desktop 112919f, the real FileAppState and AlgebraProcessor: A=(1,2),
/// then one of the commands typed twice. Each typed line is a checkpoint
/// (`storeUndo && geoElements != null`, and a scripting command gives an
/// empty array), also the second one, which leaves A as it is. The first
/// undo keeps the current state, the second gives A=(1,2) as it was typed,
/// the third removes A.
#[test]
fn an_object_edit_typed_again_stores_a_step() {
    let at_one_two = |look: &LookOfA| {
        matches!(&look.0, Value::Point { x, y }
            if (*x - 1.0).abs() < 1e-9 && (*y - 2.0).abs() < 1e-9)
    };
    // what each command leaves on A
    let set: [fn(&LookOfA) -> bool; 6] = [
        |_| true,
        |look| look.1 == Some(true),
        |look| look.3 == Some([255, 0, 0]),
        |look| look.2.as_deref() == Some("ZZZ"),
        |look| look.4,
        |look| !look.5,
    ];
    for (line, set) in REPEATED_EDITS.into_iter().zip(set) {
        let mut w = Workbench::default();
        w.run_line("A=(1,2)").unwrap();
        assert_eq!(w.undo_depth(), (1, 0), "{line}");
        let created = look_of_a(&w).unwrap_or_else(|| panic!("{line}: no A"));
        assert!(at_one_two(&created), "{line}: {created:?}");

        // the first typed line is a step, whether or not it changes A
        w.run_line(line).unwrap();
        assert_eq!(w.undo_depth(), (2, 0), "{line}: first");
        let first = look_of_a(&w).unwrap_or_else(|| panic!("{line}: no A"));
        assert!(at_one_two(&first), "{line}: {first:?}");
        assert!(set(&first), "{line}: {first:?}");

        // typed again it changes nothing, and is a step all the same
        w.run_line(line).unwrap();
        assert_eq!(w.undo_depth(), (3, 0), "{line}: again");
        assert_eq!(look_of_a(&w).as_ref(), Some(&first), "{line}: again");

        assert!(w.undo(), "{line}");
        assert_eq!(w.undo_depth(), (2, 1), "{line}: first undo");
        assert_eq!(look_of_a(&w).as_ref(), Some(&first), "{line}: first undo");
        assert!(w.undo(), "{line}");
        assert_eq!(w.undo_depth(), (1, 2), "{line}: second undo");
        assert_eq!(
            look_of_a(&w).as_ref(),
            Some(&created),
            "{line}: second undo"
        );
        assert!(w.undo(), "{line}");
        assert_eq!(w.undo_depth(), (0, 3), "{line}: third undo");
        assert_eq!(look_of_a(&w), None, "{line}: third undo");

        assert!(w.redo(), "{line}");
        assert_eq!(w.undo_depth(), (1, 2), "{line}: first redo");
        assert_eq!(look_of_a(&w).as_ref(), Some(&created), "{line}: first redo");
        assert!(w.redo(), "{line}");
        assert_eq!(w.undo_depth(), (2, 1), "{line}: second redo");
        assert_eq!(look_of_a(&w).as_ref(), Some(&first), "{line}: second redo");
        assert!(w.redo(), "{line}");
        assert_eq!(w.undo_depth(), (3, 0), "{line}: third redo");
        assert_eq!(look_of_a(&w).as_ref(), Some(&first), "{line}: third redo");
        assert!(!w.redo(), "{line}");
    }
}

/// Only the typed line asks for the step of an unchanged object. The
/// internal `set_coords`, a script line (`run_command`), the click script
/// and a typed line that fails store none.
#[test]
fn only_a_typed_edit_stores_the_step_of_an_unchanged_object() {
    let mut w = Workbench::default();
    w.run_line("A=(1,2)").unwrap();
    for (typed, line) in REPEATED_EDITS.into_iter().enumerate() {
        w.run_line(line).unwrap();
        assert_eq!(w.undo_depth(), (typed + 2, 0), "{line}");
    }
    let depth = w.undo_depth();
    let text = w.snapshot_text();
    let look = look_of_a(&w);
    assert!(look.is_some());

    // the internal call
    let a = w.construction().id("A").unwrap();
    w.set_coords(a, 1.0, 2.0).unwrap();
    assert_eq!(w.undo_depth(), depth, "the internal call");

    // a script line
    w.set_scripts_allowed(true);
    for line in REPEATED_EDITS {
        w.run_command(line).unwrap();
        assert_eq!(w.undo_depth(), depth, "{line}: a script line");
    }

    // a typed line that fails invents no step
    for line in [
        "SetCoords(A,1)",
        "SetCoords(nope,1,2)",
        "SetFixed(A)",
        "SetColor(A)",
        "SetCaption(A)",
        "ShowLabel(A)",
        "SetVisibleInView(A,1)",
    ] {
        assert!(w.run_line(line).is_err(), "{line}");
        assert_eq!(w.undo_depth(), depth, "{line}: a failed line");
    }
    assert_eq!(w.snapshot_text(), text);
    assert_eq!(look_of_a(&w), look);

    // Two successful typed edits, including an unchanged layer.
    w.run_line("SetLayer(A,0)").unwrap();
    w.run_line("SetLayer(A,0)").unwrap();
    assert_eq!(w.undo_depth(), (depth.0 + 2, 0));

    // the click script: its step is the one of the click, and a click
    // that changes nothing has none
    w.attach_script("A", "click", &REPEATED_EDITS.join("\n"))
        .unwrap();
    let depth = w.undo_depth();
    assert!(!w.click("A", None).unwrap());
    assert_eq!(w.undo_depth(), depth, "a click");
    assert_eq!(look_of_a(&w), look);

    // typed after all that, each is still exactly one step
    for (typed, line) in REPEATED_EDITS.into_iter().enumerate() {
        w.run_line(line).unwrap();
        assert_eq!(w.undo_depth(), (depth.0 + typed + 1, 0), "{line}");
    }
    assert_eq!(look_of_a(&w), look);
}

/// The update script of an object runs once for a literal typed again and
/// once for a typed set to the same value; either is one step with what
/// the script changes.
#[test]
fn a_repeated_assignment_runs_the_update_script_once_in_its_one_step() {
    for line in ["k=2", "SetValue(k,2)"] {
        let mut w = Workbench::default();
        for typed in ["k=2", "n=0", "P=(2,2)"] {
            w.run_line(typed).unwrap();
        }
        w.set_scripts_allowed(true);
        w.attach_script("k", "update", "SetValue(n,n+1)").unwrap();
        // the set leaves a plain value, which the next one does not change
        if line.starts_with("SetValue") {
            w.run_line(line).unwrap();
        }
        let count = |w: &Workbench| w.construction().numeric_value("n").unwrap();
        let (steps, n) = (w.undo_depth().0, count(&w));
        w.run_line(line).unwrap();
        assert!(
            (count(&w) - (n + 1.0)).abs() < 1e-9,
            "{line}: {}",
            count(&w)
        );
        assert_eq!(w.undo_depth(), (steps + 1, 0), "{line}");
        assert!(w.undo(), "{line}");
        assert!((count(&w) - n).abs() < 1e-9, "{line}: undo");
        assert!(has(&w, "P"), "{line}");
        assert!(w.redo(), "{line}");
        assert!((count(&w) - (n + 1.0)).abs() < 1e-9, "{line}: redo");
    }
}

/// A changed value, a value set since the literal (GeoNumeric.setValue and
/// GeoBoolean.setValue clear the definition, so the literal changes the XML
/// again) and a checkbox that never had an expression are steps, and so is
/// the literal typed once more after each of them.
#[test]
fn an_assignment_that_changes_the_value_or_the_definition_keeps_its_step() {
    for (first, next) in [
        ("false", "true"),
        ("true", "false"),
        ("2", "3"),
        ("2", "false"),
    ] {
        let at = format!("{first}, {next}");
        let mut w = Workbench::default();
        w.run_line(&format!("k={first}")).unwrap();
        w.run_line("P=(2,2)").unwrap();
        let before = w.construction().value(w.construction().id("k").unwrap());
        assert!(typed_stores_a_step(&mut w, &format!("k={next}")), "{at}");
        let now = w.construction().value(w.construction().id("k").unwrap());
        assert_ne!(now, before, "{at}");
        assert!(w.undo(), "{at}");
        assert!(has(&w, "P"), "{at}");
        let undone = w.construction().value(w.construction().id("k").unwrap());
        assert_eq!(undone, before, "{at}");
    }

    // SetValue(k, 2) on the literal k=2 removes the expression.
    let mut w = Workbench::default();
    w.run_line("k=2").unwrap();
    w.run_line("P=(2,2)").unwrap();
    w.run_line("SetValue(k,2)").unwrap();
    assert!(typed_stores_a_step(&mut w, "k=2"));
    // the literal that is there again is one more checkpoint
    assert!(typed_stores_a_step(&mut w, "k=2"));
    assert!(w.undo());
    assert!(has(&w, "P"));
    assert!(w.undo());
    assert!(has(&w, "P"));

    // The boolean is false again, but by a value set.
    let mut w = Workbench::default();
    w.run_line("k=false").unwrap();
    w.run_line("P=(2,2)").unwrap();
    w.run_line("SetValue(k,true)").unwrap();
    w.run_line("SetValue(k,false)").unwrap();
    assert!(typed_stores_a_step(&mut w, "k=false"));
    assert!(typed_stores_a_step(&mut w, "k=false"));
    assert!(w.undo());
    assert!(has(&w, "P"));
    assert!(w.undo());
    assert!(has(&w, "P"));

    // A checkbox of the tool shows false and has no expression.
    let mut w = Workbench::from_script("b = $checkBox(false, _)\nP = (2, 2)").unwrap();
    assert!(typed_stores_a_step(&mut w, "b=false"));
}

#[test]
fn failed_line_changes_nothing() {
    let mut w = triangle();
    let n = w.construction().len();
    let v = w.version();
    let err = w.run_line("Z = Midpoint(A, Nope)").unwrap_err();
    assert!(!err.is_empty());
    assert_eq!(w.construction().len(), n);
    assert_eq!(w.version(), v);
    assert_eq!(w.history.len(), 0);
    assert!(!w.can_undo());
    // a dependent object cannot take the value of a definition that reads it
    let before = w.snapshot_text();
    assert_eq!(
        w.run_line("Mc = Translate(Mc, (9, 9))"),
        Err("Circular definition".to_owned())
    );
    assert_eq!(w.snapshot_text(), before);
}

/// A free object takes the value once (`itself-point-02-*` in the recording
/// of the redefinitions).
#[test]
fn a_free_point_takes_the_value_of_a_definition_that_reads_it() {
    let mut w = triangle();
    let a = w.construction().id("A").unwrap();
    let Value::Point { x, y } = w.construction().value(a) else {
        panic!("a point");
    };
    w.run_line("A = A + (9, 9)").unwrap();
    let c = w.construction();
    assert_eq!(
        c.value(a),
        Value::Point {
            x: x + 9.0,
            y: y + 9.0
        }
    );
    assert!(c.is_independent(a));
    assert!(w.undo());
    assert_eq!(w.construction().value(a), Value::Point { x, y });
}

#[test]
fn redefinition_keeps_the_object_and_survives_undo_and_replay() {
    let mut w = triangle();
    let a = w.construction().id("A").unwrap();
    let before = w.construction().value(a);
    w.run_line("A = (9, 9)").unwrap();
    assert_eq!(w.construction().id("A"), Some(a));
    assert_eq!(w.construction().value(a), Value::Point { x: 9.0, y: 9.0 });
    let text = w.snapshot_text();
    assert!(w.undo());
    assert_eq!(w.construction().value(a), before);
    assert!(w.redo());
    assert_eq!(w.construction().value(a), Value::Point { x: 9.0, y: 9.0 });
    let (restored, _) = crate::scriptlog::Log::load(&text).unwrap();
    assert_eq!(restored.value(a), Value::Point { x: 9.0, y: 9.0 });
}

/// Desktop 112919f: `{A, B, C} = Roots(f, 1, b)`, then `k = 2`, then
/// `C = (k, 2)`. `Construction.replace` builds the construction again with
/// the new definition behind `k`, so `C` is the dependent point (2, 2) and
/// follows `SetValue(k, 3)` to (3, 2). The replay used to look for the new
/// inputs among the arguments of a call only and refused a coordinate pair
/// with "this definition cannot be replaced in place".
#[test]
fn an_output_redefined_by_coordinates_follows_a_number_made_after_its_command() {
    const ROOTS: &str = "P = (1, 1)\nb = 10\nf(x) = sin(x)\n{A, B, C} = Roots(f, 1, b)";
    let at = |w: &Workbench| {
        let c = w.construction();
        match c.id("C").map(|id| c.value(id)) {
            Some(Value::Point { x, y }) => (x, y),
            _ => (f64::NAN, f64::NAN),
        }
    };
    let near = |w: &Workbench, (x, y): (f64, f64)| {
        let (cx, cy) = at(w);
        (cx - x).abs() < 1e-9 && (cy - y).abs() < 1e-9
    };
    // `k` once, inside a coordinate expression, and twice.
    for (line, first, second) in [
        ("C = (k, 2)", (2., 2.), (3., 2.)),
        ("C = (k + 1, 2)", (3., 2.), (4., 2.)),
        ("C = (k, k + 1)", (2., 3.), (3., 4.)),
    ] {
        let mut w = Workbench::from_script(ROOTS).unwrap();
        w.run_line("k = 2").unwrap();
        let root = at(&w);
        assert!(root.0.is_finite(), "{line}");
        w.run_line(line).unwrap();
        assert!(near(&w, first), "{line}: {:?}", at(&w));
        let c = w.construction();
        assert!(!c.def(c.id("C").unwrap()).is_free(), "{line}");
        let k = c.id("k").unwrap();
        assert!(w.set_number(k, 3.0), "{line}");
        assert!(near(&w, second), "{line}: {:?}", at(&w));
        // The number and the definition are one undo step each.
        assert!(w.undo(), "{line}");
        assert!(near(&w, first), "{line}: {:?}", at(&w));
        assert!(w.undo(), "{line}");
        assert!(near(&w, root), "{line}: {:?}", at(&w));
        assert_eq!(w.construction().numeric_value("k"), Some(2.0), "{line}");
        assert!(w.redo(), "{line}");
        assert!(near(&w, first), "{line}: {:?}", at(&w));
    }
    // A number that reads the root cannot come before it: the circular
    // definition stays refused and nothing changes.
    let mut w = Workbench::from_script(ROOTS).unwrap();
    w.run_line("k = x(C)").unwrap();
    let root = at(&w);
    assert!(w.run_line("C = (k, 2)").is_err());
    assert!(near(&w, root), "{:?}", at(&w));
    let k = w.construction().numeric_value("k").unwrap();
    assert!((k - root.0).abs() < 1e-9, "{k}");
}

#[test]
fn a_group_with_a_failing_line_is_rolled_back_whole() {
    let mut w = triangle();
    let n = w.construction().len();
    let lines = vec![
        "Z1 = Midpoint(A, B)".to_owned(),
        "Z2 = Line(A, Nope)".to_owned(),
    ];
    assert!(w.run_lines(&lines).is_err());
    assert_eq!(w.construction().len(), n);
    assert!(w.construction().id("Z1").is_none());
    assert!(!w.can_undo());
    assert_eq!(w.rows().len(), n);
}

#[test]
fn a_view_change_refreshes_the_rows_of_view_dependent_objects() {
    let mut w = Workbench::from_script(
        "p = Corner(3)\ng = AxisStepX()\nh = AxisStepY()\ns = x(p) + g + h\n",
    )
    .unwrap();
    assert_eq!(row_value(&mut w, "g"), "1");
    assert_eq!(row_value(&mut w, "h"), "1");
    let v = w.version();
    let view = geo_kernel::svg::View {
        xmin: 100.0,
        ymin: 200.0,
        xmax: 116.0,
        ymax: 212.0,
    };
    let pan = crate::interact::ViewTransform::new(view, 800.0, 600.0);
    w.set_view(pan);
    assert!(w.version() > v);
    assert_eq!(row_value(&mut w, "p"), "(116.02, 212.02)");
    assert_eq!(row_value(&mut w, "s"), "118.02");

    let zoom = crate::interact::ViewTransform::new(view, 300.0, 240.0);
    w.set_view(zoom);
    assert_eq!(row_value(&mut w, "g"), "5");
    assert_eq!(row_value(&mut w, "h"), "2");
    assert_eq!(row_value(&mut w, "s"), "123.05");
    let v = w.version();
    w.set_view(zoom);
    assert_eq!(w.version(), v);

    w.run_line("extra = 1").unwrap();
    assert!(w.undo());
    // The rows can be read before the window publishes its view again.
    w.rows();
    w.set_view(zoom);
    assert_eq!(row_value(&mut w, "g"), "5");
    assert_eq!(row_value(&mut w, "h"), "2");
    assert_eq!(row_value(&mut w, "s"), "123.05");
}

fn row_value<'a>(w: &'a mut Workbench, label: &str) -> &'a str {
    w.rows()
        .iter()
        .find(|r| r.label == label)
        .and_then(|r| r.value.as_deref())
        .unwrap()
}

#[test]
fn axis_steps_follow_grid_options_after_edit_and_reopen() {
    use crate::options::Opt;

    let mut w =
        Workbench::from_script("a = AxisStepX()\nb = AxisStepY()\ns = (a + b) / pi").unwrap();
    w.set_option(Opt::YUnit, "π").unwrap();
    assert_eq!(row_value(&mut w, "s"), "1.32");
    w.set_option(Opt::GridX, "3").unwrap();
    w.set_option(Opt::GridY, "4").unwrap();
    assert_eq!(row_value(&mut w, "a"), "3");
    assert_eq!(row_value(&mut w, "b"), "4");
    let bytes = w.export_ggb(None).unwrap();
    let mut restored = Workbench::default();
    restored.load_for_export(&bytes, "manual grid").unwrap();
    assert_eq!(row_value(&mut restored, "a"), "3");
    assert_eq!(row_value(&mut restored, "b"), "4");
}

#[test]
fn a_construction_step_refreshes_rows_and_survives_replay() {
    let mut w = Workbench::from_script("s = ConstructionStep()\nA = (1, 2)\n").unwrap();
    assert_eq!(row_value(&mut w, "s"), "2");
    w.run_line("B = (3, 4)").unwrap();
    w.run_line("SetConstructionStep(1)").unwrap();
    assert_eq!(row_value(&mut w, "s"), "1");
    // The undo of the step command keeps `B` (`step-command-undo`), and
    // undo and redo end at the last step.
    assert!(w.undo());
    assert_eq!(row_value(&mut w, "s"), "3");
    assert!(w.undo());
    assert_eq!(row_value(&mut w, "s"), "2");
    assert!(w.redo());
    assert_eq!(row_value(&mut w, "s"), "3");
    assert!(w.redo());
    assert_eq!(row_value(&mut w, "s"), "3");
    w.run_line("SetConstructionStep(1)").unwrap();

    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(row_value(&mut restored, "s"), "1");

    let bad = ["SetConstructionStep(1/0)".into(), "q = Line(A, Z)".into()];
    assert!(w.run_lines(&bad).is_err());
    assert_eq!(row_value(&mut w, "s"), "1");
}

#[test]
fn comment_line_is_ok_and_not_a_change() {
    let mut w = triangle();
    let v = w.version();
    w.run_line("# nothing").unwrap();
    assert_eq!(w.version(), v);
    assert!(!w.can_undo());
}

#[test]
fn moving_a_point_updates_version_and_the_logged_position() {
    let mut w = triangle();
    let a = w.construction().id("A").unwrap();
    let v = w.version();
    assert!(w.move_point(a, 0.5, 0.5));
    assert!(w.version() > v);
    let v = w.version();
    assert!(!w.move_point(a, 0.5, 0.5));
    assert_eq!(w.version(), v);
    // Undo of another change and rebuild keep the moved position.
    w.run_line("Z = Midpoint(A, B)").unwrap();
    assert!(w.undo());
    let a = w.construction().id("A").unwrap();
    assert_eq!(w.construction().value(a), Value::Point { x: 0.5, y: 0.5 });
}

#[test]
fn a_whole_drag_is_one_undo_step() {
    let mut w = triangle();
    let a = w.construction().id("A").unwrap();
    w.begin_gesture();
    for i in 1..=10 {
        assert!(w.move_point(a, i as f64, 0.0));
    }
    w.end_gesture();
    assert!(w.undo());
    let a = w.construction().id("A").unwrap();
    assert_eq!(w.construction().value(a), Value::Point { x: 0.0, y: 0.0 });
    assert!(!w.can_undo(), "one step only");
    assert!(w.redo());
    let a = w.construction().id("A").unwrap();
    assert_eq!(w.construction().value(a), Value::Point { x: 10.0, y: 0.0 });
}

#[test]
fn a_drag_that_changes_nothing_records_nothing() {
    let mut w = triangle();
    let a = w.construction().id("A").unwrap();
    w.begin_gesture();
    assert!(!w.move_point(a, 0.0, 0.0));
    w.end_gesture();
    assert!(!w.can_undo());
}

#[test]
fn a_move_to_the_same_place_shows_a_kept_distribution_without_an_undo_step() {
    let mut w =
        Workbench::from_script("k = 2\nl = 3\nA = (1, 2)\na = Weibull(k,l,x(A))\nb = a + 1")
            .unwrap();
    let values = |w: &Workbench| {
        let c = w.construction();
        ["a", "b"].map(|label| c.value(c.id(label).unwrap()))
    };
    let shown = values(&w);
    assert!(w.set_number(w.construction().id("l").unwrap(), -1.0));
    assert_eq!(values(&w), [Value::Undefined; 2]);
    let (depth, version) = (w.undo_depth(), w.version());
    let a = w.construction().id("A").unwrap();
    // The reference computes the cascade of the point; the move is no edit.
    assert!(!w.move_point(a, 1.0, 2.0));
    assert_eq!(values(&w), shown);
    assert_eq!(w.undo_depth(), depth);
    assert_ne!(
        w.version(),
        version,
        "views that cache the values read them again"
    );
    // With nothing to show again, the same move computes nothing.
    let version = w.version();
    assert!(!w.move_point(a, 1.0, 2.0));
    assert_eq!(w.version(), version);
}

#[test]
fn an_identical_redefinition_shows_the_kept_distribution() {
    let mut w =
        Workbench::from_script("k = 2\nl = 3\nt = 1\na = Weibull(k,l,t)\nb = a + 1").unwrap();
    let values = |w: &Workbench| {
        let c = w.construction();
        ["a", "b"].map(|label| c.value(c.id(label).unwrap()))
    };
    let shown = values(&w);
    assert!(w.set_number(w.construction().id("l").unwrap(), -1.0));
    assert_eq!(values(&w), [Value::Undefined; 2]);
    w.run_line("a = Weibull(k,l,t)").unwrap();
    assert_eq!(values(&w), shown);
    // Undo rebuilds the algorithms, as the reference does: nothing is kept.
    assert!(w.undo());
    assert_eq!(values(&w), [Value::Undefined; 2]);
}

#[test]
fn moving_a_point_without_dependents_still_counts_as_a_change() {
    let mut w = Workbench::default();
    w.run_line("P = (1, 1)").unwrap();
    let p = w.construction().id("P").unwrap();
    let v = w.version();
    assert!(w.move_point(p, 2.0, 2.0));
    assert!(w.version() > v);
}

#[test]
fn moving_a_dependent_object_is_rejected() {
    let mut w = triangle();
    let o = w.construction().id("O").unwrap();
    let v = w.version();
    assert!(!w.move_point(o, 1.0, 1.0));
    assert_eq!(w.version(), v);
    assert!(!w.can_undo());
}

#[test]
fn outlying_intersections_are_an_edited_property_that_survives_undo_and_files() {
    use crate::properties::{EditError, Field};
    let mut w = Workbench::from_script(
        "A = (0, 0)\nB = (4, 0)\ns = Segment(A, B)\nt = Segment(A, B)\n\
         k = CircularArc(A, B, (0, 4))\nC = (6, -3)\nD = (6, 3)\ng = Line(C, D)\n\
         P = Intersect(s, g)\nQ = Intersect(t, g)\nR = Intersect(k, g, 1)\n",
    )
    .unwrap();
    let id = |w: &Workbench, label: &str| w.construction().id(label).unwrap();
    let value = |w: &Workbench, label: &str| w.construction().value(id(w, label));
    let crossing = Value::Point { x: 6.0, y: 0.0 };
    assert_eq!(value(&w, "P"), Value::Undefined);
    assert_eq!(
        w.property_value(id(&w, "s"), Field::OutlyingIntersections),
        "false"
    );
    // The dialog offers the flag to a segment, a ray, an arc or a sector.
    for label in ["s", "t", "k"] {
        assert!(Field::OutlyingIntersections.supports(w.construction(), id(&w, label)));
    }
    for label in ["g", "A", "P"] {
        assert!(!Field::OutlyingIntersections.supports(w.construction(), id(&w, label)));
    }
    w.edit_property(&["s".into()], Field::OutlyingIntersections, "true", None)
        .unwrap();
    assert_eq!(value(&w, "P"), crossing);
    assert_eq!(
        w.property_value(id(&w, "s"), Field::OutlyingIntersections),
        "true"
    );
    // The same value again edits nothing, and another kind refuses the flag.
    let version = w.version();
    w.edit_property(&["s".into()], Field::OutlyingIntersections, "true", None)
        .unwrap();
    assert_eq!(w.version(), version);
    assert_eq!(
        w.edit_property(&["g".into()], Field::OutlyingIntersections, "true", None),
        Err(EditError::InvalidValue)
    );
    // The journal keeps the line, so undo, redo and a snapshot keep the value.
    assert!(w
        .snapshot_text()
        .contains("$outlyingIntersections(_73, true)"));
    assert!(w.undo());
    assert_eq!(value(&w, "P"), Value::Undefined);
    assert!(w.redo());
    assert_eq!(value(&w, "P"), crossing);
    let mut snapshot = Workbench::default();
    assert!(snapshot
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(value(&snapshot, "P"), crossing);
    // The file saves the flag of every segment, ray, arc and sector, and no
    // other kind, as the reference does.
    let flag_of = |xml: &str, label: &str| {
        let start = xml.find(&format!("label=\"{label}\">")).unwrap();
        let block = &xml[start..start + xml[start..].find("</element>").unwrap()];
        [true, false]
            .into_iter()
            .find(|allowed| block.contains(&format!("<outlyingIntersections val=\"{allowed}\"/>")))
    };
    let bytes = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert_eq!(flag_of(&xml, "s"), Some(true));
    assert_eq!(flag_of(&xml, "t"), Some(false));
    assert_eq!(flag_of(&xml, "k"), Some(false));
    assert_eq!(flag_of(&xml, "g"), None);
    assert_eq!(flag_of(&xml, "P"), None);
    // The reader sets the flag before it reads the intersections the file
    // makes with the object, so the same construction comes back.
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "archive").unwrap();
    assert_eq!(value(&reopened, "P"), crossing);
    assert_eq!(value(&reopened, "Q"), Value::Undefined);
    assert_eq!(
        reopened.property_value(id(&reopened, "s"), Field::OutlyingIntersections),
        "true"
    );
    reopened
        .edit_property(&["s".into()], Field::OutlyingIntersections, "false", None)
        .unwrap();
    assert_eq!(value(&reopened, "P"), Value::Undefined);
    let bytes = reopened.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert_eq!(flag_of(&xml, "s"), Some(false));
}

#[test]
fn a_slow_plot_slider_assignment_survives_undo_and_redo() {
    let mut w = Workbench::from_script("f(x) = x\ng = SlowPlot(f)\np = g(2)\n").unwrap();
    let value = |w: &Workbench| {
        let c = w.construction();
        c.value(c.id("p").unwrap())
    };
    assert_eq!(value(&w), Value::Undefined);
    w.run_line("a = 2").unwrap();
    assert_eq!(value(&w), Value::Number(2.0));
    assert!(w.undo());
    assert_eq!(value(&w), Value::Undefined);
    assert!(w.redo());
    assert_eq!(value(&w), Value::Number(2.0));
}

#[test]
fn slow_plot_hides_its_source_and_plays_its_slider() {
    let mut w = Workbench::default();
    w.run_line("f(x) = sin(x)").unwrap();
    w.run_line("g = SlowPlot(f, false)").unwrap();
    let c = w.construction();
    let (f, a) = (c.id("f").unwrap(), c.id("a").unwrap());
    assert!(!w.is_visible(f));
    assert!(w.is_visible(a));
    assert!(w.is_animating());
    for _ in 0..400 {
        w.animate(30.0);
    }
    // played once to the upper end, without journal entries of its own
    assert!(!w.is_animating());
    assert_eq!(w.construction().value(a), Value::Number(1.0));
    assert!(w.undo());
    assert!(w.construction().id("g").is_none());
    assert!(w.is_visible(w.construction().id("f").unwrap()));
}

#[test]
fn a_rebuild_keeps_where_the_slow_plot_slider_was() {
    let mut w = Workbench::default();
    w.run_line("f(x) = x").unwrap();
    w.run_line("g = SlowPlot(f, false)").unwrap();
    for _ in 0..400 {
        w.animate(30.0);
    }
    assert!(!w.is_animating());
    w.run_line("B = (1, 1)").unwrap();
    let id = w.construction().id("B").unwrap();
    assert!(w.delete(id));
    let c = w.construction();
    assert_eq!(c.value(c.id("a").unwrap()), Value::Number(1.0));
    assert!(!w.is_animating());
    // a slider still playing goes on from where it was
    w.run_line("h = SlowPlot(f)").unwrap();
    for _ in 0..30 {
        w.animate(30.0);
    }
    let b = w.construction().id("b").unwrap();
    let before = w.construction().value(b);
    w.run_line("C = (2, 2)").unwrap();
    let id = w.construction().id("C").unwrap();
    assert!(w.delete(id));
    assert_eq!(w.construction().value(b), before);
    assert!(w.is_animating());
    w.set_animation_running(false);
    assert!(!w.is_animating() && w.has_animation());
}

#[test]
fn a_redone_slow_plot_plays_while_older_sliders_stay_paused() {
    let mut w = Workbench::default();
    w.run_line("f(x) = x").unwrap();
    w.run_line("g = SlowPlot(f)").unwrap();
    w.set_animation_running(false);
    w.run_line("h = SlowPlot(f)").unwrap();
    assert!(w.is_animating());
    w.set_animation_running(false);
    assert!(w.undo());
    assert!(w.construction().id("h").is_none());
    assert!(!w.is_animating());
    // the redone command starts its slider again, as running it did
    assert!(w.redo());
    assert!(w.construction().id("h").is_some());
    assert!(w.is_animating());
}

#[test]
fn a_typed_stroke_keeps_its_points_through_a_rebuild_in_another_view() {
    let mut w = Workbench::default();
    // 10 pixels per unit: the stroke is subdivided less than in the 50
    // pixels per unit of a construction a rebuild starts from
    w.set_view(crate::interact::ViewTransform::new(
        geo_kernel::svg::View {
            xmin: -40.0,
            xmax: 40.0,
            ymin: -40.0,
            ymax: 40.0,
        },
        800.0,
        800.0,
    ));
    w.run_line("s = PenStroke((-3, 3), (4, 3), (2, 5))")
        .unwrap();
    w.run_line("A = (1, 1)").unwrap();
    let bits = |w: &Workbench| {
        let c = w.construction();
        let stroke = c.stroke(c.id("s").unwrap()).unwrap();
        stroke
            .triplets()
            .iter()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>()
    };
    let before = bits(&w);
    assert_eq!(before.len(), 3 * 16, "smoothed at 10 pixels per unit");
    assert_eq!(
        w.definition("s"),
        Some("PenStroke((-3, 3), (4, 3), (2, 5))")
    );
    let id = w.construction().id("A").unwrap();
    assert!(w.delete(id));
    assert_eq!(bits(&w), before);
}

#[test]
fn set_number_recomputes_dependents_and_undoes() {
    let mut w = triangle();
    let r = w.construction().id("r").unwrap();
    let m = w.construction().id("m").unwrap();
    let before = w.construction().value(m);
    assert!(w.set_number(r, 4.0));
    assert_ne!(w.construction().value(m), before);
    assert!(!w.set_number(r, 4.0));
    let d = w.construction().id("d").unwrap();
    assert!(!w.set_number(d, 1.0));
    assert!(w.undo());
    let m = w.construction().id("m").unwrap();
    assert_eq!(w.construction().value(m), before);
}

#[test]
fn delete_removes_dependents_and_can_be_undone() {
    let mut w = Workbench::from_script(
        "A = (0, 0)\nB = (2, 0)\nC = (0, 3)\nf = Line(A, B)\ng = Line(A, C)\nE = Intersect(f, g)\n",
    )
    .unwrap();
    let b = w.construction().id("B").unwrap();
    assert!(w.delete(b));
    // f depends on B, E on f: both go. g and C stay.
    assert_eq!(labels(&w), ["A", "C", "g"]);
    assert!(w.undo());
    assert_eq!(labels(&w), ["A", "B", "C", "f", "g", "E"]);
    assert!(w.redo());
    assert_eq!(labels(&w), ["A", "C", "g"]);
}

#[test]
fn undo_after_a_new_object_removes_it_and_keeps_the_selection() {
    let mut w = triangle();
    w.selected = w.construction().id("B");
    w.run_line("Z = Midpoint(A, B)").unwrap();
    assert!(w.undo());
    assert!(w.construction().id("Z").is_none());
    assert_eq!(w.selected, w.construction().id("B"));
    assert!(!w.undo());
    assert!(w.redo());
    assert!(w.construction().id("Z").is_some());
}

#[test]
fn visibility_is_per_label_and_survives_a_rebuild() {
    let mut w = triangle();
    let a = w.construction().id("A").unwrap();
    assert!(w.is_visible(a));
    w.toggle_visible(a);
    assert!(!w.is_visible(a));
    w.run_line("Z = Midpoint(A, B)").unwrap();
    w.undo();
    let a = w.construction().id("A").unwrap();
    assert!(!w.is_visible(a));
    w.toggle_visible(a);
    assert!(w.is_visible(a));
}

#[test]
fn only_independent_booleans_can_show_as_checkboxes() {
    let mut w = Workbench::from_script("a = $checkBox(true, _)\nn = 5\nb = n > 3").unwrap();
    let a = w.construction().id("a").unwrap();
    let b = w.construction().id("b").unwrap();
    for id in [a, b] {
        if !w.show_flag(id) {
            w.toggle_visible(id);
        }
    }
    assert!(w.is_visible(a));
    assert!(w.show_flag(b));
    assert!(!w.is_visible(b));
}

#[test]
fn rows_describe_free_and_dependent_objects() {
    let mut w = Workbench::from_script(
        "A = (-5.644, 4.44)\nB = (3.3, 3.34)\nf = Line(A, B)\nr = 3\nE = Midpoint(A, B)\n",
    )
    .unwrap();
    let rows = w.rows().to_vec();
    assert_eq!(rows[0].head, "A = (-5.64, 4.44)");
    assert!(rows[0].free && rows[0].value.is_none());
    assert_eq!(rows[2].head, "f = Line(A, B)");
    assert_eq!(rows[2].value.as_deref(), Some("y = -0.12x + 3.75"));
    assert_eq!(rows[3].free_number, Some(3.0));
    assert_eq!(rows[3].head, "r =");
    assert_eq!(rows[4].head, "E = Midpoint(A, B)");
    assert_eq!(rows[4].value.as_deref(), Some("(-1.17, 3.89)"));
}

#[test]
fn equation_rows_keep_the_typed_form_after_a_coefficient_edit() {
    let mut w =
        Workbench::from_script("a = 2\nl: y = a x + 1\nm: 2x - y = -1\np: y = a x^2 - x + 1\n")
            .unwrap();
    let expected = [
        ("l", "y = 2 x + 1"),
        ("m", "2x - y = -1"),
        ("p", "y = 2 x² - x + 1"),
    ];
    for (label, value) in expected {
        let row = w.rows().iter().find(|row| row.label == label).unwrap();
        assert_eq!(row.value.as_deref(), Some(value), "{label}");
    }
    let a = w.construction().id("a").unwrap();
    assert!(w.set_number(a, -3.0));
    let row = w.rows().iter().find(|row| row.label == "p").unwrap();
    assert_eq!(row.value.as_deref(), Some("y = -3 x² - x + 1"));
}

#[test]
fn conditional_conic_rows_follow_the_selected_equation() {
    let mut w =
        Workbench::from_script("n = 1\np: x^2 + y^2 = 4\nr: y^2 + x^2 = 4\nq = If(n > 0, p, r)")
            .unwrap();
    let value = |w: &mut Workbench| {
        w.rows()
            .iter()
            .find(|row| row.label == "q")
            .unwrap()
            .value
            .clone()
    };
    assert_eq!(value(&mut w).as_deref(), Some("x² + y² = 4"));
    let n = w.construction().id("n").unwrap();
    assert!(w.set_number(n, -1.0));
    assert_eq!(value(&mut w).as_deref(), Some("y² + x² = 4"));
}

#[test]
fn imported_equation_rows_keep_the_saved_form_through_replay() {
    let saved = include_bytes!("../../../../golden/ggb/saved/saved-text-equations-001.xml");
    let mut w = Workbench::default();
    w.load_bytes(saved, "saved equation forms").unwrap();
    // the file asks for the values alone
    w.set_option(crate::options::Opt::AlgebraStyle, "3")
        .unwrap();
    let expected = [
        ("l", "y = 2 x + 1"),
        ("p", "y = 2 x² - x + 1"),
        ("e", "y = 2x + 1"),
        ("g", "-2x + y - 1 = 0"),
        ("r", "X = (0, 1) + u (1, 2)"),
    ];
    let assert_rows = |w: &mut Workbench| {
        for (label, value) in expected {
            let row = w.rows().iter().find(|row| row.label == label).unwrap();
            assert_eq!(row.value.as_deref(), Some(value), "{label}");
        }
    };
    assert_rows(&mut w);

    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_rows(&mut restored);
    restored.run_line("B' = (2, 4)").unwrap();
    assert!(restored.undo());
    assert_rows(&mut restored);
}

#[test]
fn rows_are_cached_until_something_changes() {
    let mut w = triangle();
    w.rows();
    w.rows();
    assert_eq!(w.rows_built(), 1);
    let a = w.construction().id("A").unwrap();
    w.move_point(a, 1.0, 1.0);
    w.rows();
    w.rows();
    assert_eq!(w.rows_built(), 2);
    w.move_point(a, 1.0, 1.0);
    w.rows();
    assert_eq!(w.rows_built(), 2);
    w.run_line("Z = Midpoint(A, B)").unwrap();
    assert_eq!(w.rows().len(), w.construction().len());
    assert_eq!(w.rows_built(), 3);
}

#[test]
fn undefined_objects_are_listed_as_undefined() {
    let mut w = triangle();
    let r = w.construction().id("r").unwrap();
    assert!(w.set_number(r, 100.0));
    let rows = w.rows().to_vec();
    let p = rows.iter().find(|r| r.label == "P").unwrap();
    assert_eq!(p.value.as_deref(), Some("niezdefiniowany"));
}

#[test]
fn load_script_resets_state_and_a_bad_script_changes_nothing() {
    let mut w = triangle();
    w.selected = w.construction().id("A");
    w.run_line("Z = Midpoint(A, B)").unwrap();
    let n = w.construction().len();
    assert!(w.load_script("A = (0, 0)\nB = Line(A, Q)").is_err());
    assert_eq!(w.construction().len(), n);
    w.load_script("A = (1, 1)").unwrap();
    assert_eq!(w.selected, None);
    assert!(!w.can_undo());
    assert_eq!(w.rows().len(), 1);
}

#[test]
fn a_reused_label_is_not_born_hidden() {
    let mut w = Workbench::from_script("A = (0, 0)\nB = (2, 0)\n").unwrap();
    let b = w.construction().id("B").unwrap();
    w.toggle_visible(b);
    assert!(w.delete(b));
    w.run_line("B = (5, 5)").unwrap();
    let b = w.construction().id("B").unwrap();
    assert!(w.is_visible(b));
    // Same when the object disappears through undo.
    w.toggle_visible(b);
    assert!(w.undo());
    assert!(w.undo());
    w.run_line("B = (7, 7)").unwrap();
    let b = w.construction().id("B").unwrap();
    assert!(w.is_visible(b));
}

#[test]
fn stale_ids_are_ignored_instead_of_panicking() {
    let mut w = Workbench::from_script("A = (0, 0)\nB = (1, 1)\n").unwrap();
    let b = w.construction().id("B").unwrap();
    assert!(w.delete(b));
    assert!(!w.move_point(b, 3.0, 3.0));
    assert!(!w.set_number(b, 3.0));
    assert!(!w.delete(b));
}

#[test]
fn cancelling_a_gesture_restores_the_state_and_leaves_no_undo_step() {
    let mut w = Workbench::from_script("A = (0, 0)\n").unwrap();
    let a = w.construction().id("A").unwrap();
    w.begin_gesture();
    assert!(w.move_point(a, 4.0, 4.0));
    w.cancel_gesture();
    let a = w.construction().id("A").unwrap();
    assert_eq!(
        w.construction().value(a),
        geo_kernel::kernel::Value::Point { x: 0.0, y: 0.0 }
    );
    assert!(!w.can_undo());
}

#[test]
fn a_number_set_to_any_value_keeps_the_tangent_labels_through_undo_and_redo() {
    let script =
        "A = (0, 0)\nr = 2\nk = Circle(A, r)\nP = (5, 0)\nt = Tangent(P, k)\nQ = (-4, 3)\n";
    let mut w = Workbench::from_script(script).unwrap();
    let r = w.construction().id("r").unwrap();
    assert!(w.set_number(r, 6.0));
    let state = labels(&w);
    assert_eq!(state, ["A", "r", "k", "P", "t_{1}", "t_{2}", "Q"]);
    let q = w.construction().id("Q").unwrap();
    assert!(w.delete(q));
    assert!(w.undo());
    assert!(w.undo());
    assert!(w.redo());
    assert!(w.redo());
    assert_eq!(labels(&w), ["A", "r", "k", "P", "t_{1}", "t_{2}"]);
    assert!(w.notice.is_none());
}

#[test]
fn the_sides_of_a_polygon_name_the_polygon() {
    let mut w =
        Workbench::from_script("A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nt1 = Polygon(A, B, C)\n")
            .unwrap();
    let rows = w.rows().to_vec();
    let heads: Vec<&str> = rows.iter().map(|r| r.head.as_str()).collect();
    assert!(heads.contains(&"t1 = Polygon(A, B, C)"), "{heads:?}");
    assert!(heads.contains(&"a = Segment(B, C, t1)"), "{heads:?}");
    let t1 = rows.iter().find(|r| r.label == "t1").unwrap();
    assert_eq!(t1.value.as_deref(), Some("6"));
}

#[test]
fn a_failed_rollback_keeps_the_change_without_pretending_it_can_be_undone() {
    let mut w = Workbench::from_script("A = (0, 0)\n").unwrap();
    w.run_line("C = (5, 5)").unwrap();
    w.run_line("D = (6, 6)").unwrap();
    assert!(w.undo() && w.can_redo());
    // Every rebuild fails from now on, as a real one would on each replay.
    w.fail_rebuilds = Some("test".into());
    let lines = ["B = (1, 1)".to_owned(), "f = Line(B, Nope)".to_owned()];
    assert!(w.run_lines(&lines).is_err());
    assert_eq!(
        w.notice.as_deref(),
        Some("Nie można cofnąć ostatniej zmiany: test")
    );
    assert_eq!(labels(&w), ["A", "C", "B"]);
    assert!(!w.can_redo(), "the redo steps no longer follow");
    // The log holds only the line that succeeded and matches the
    // construction.
    w.fail_rebuilds = None;
    let replayed = w.log.rebuild().unwrap().0;
    let replayed: Vec<&str> = replayed.ids().map(|id| replayed.label(id)).collect();
    assert_eq!(replayed, ["A", "C", "B"]);
    // The kept change is not an undo step; the step before it still is.
    assert!(w.can_undo());
    assert!(w.undo());
    assert_eq!(labels(&w), ["A"], "undo went to the state before C");
    assert!(!w.can_undo());

    // Normally the rollback succeeds and nothing stays.
    let mut w = Workbench::from_script("A = (0, 0)\n").unwrap();
    assert!(w.run_lines(&lines).is_err());
    assert_eq!(labels(&w), ["A"]);
    assert!(w.notice.is_none() && !w.undo());
}

#[test]
fn a_cancelled_drag_that_cannot_be_rolled_back_stays_but_is_not_an_undo_step() {
    let mut w = Workbench::from_script("A = (0, 0)\n").unwrap();
    let a = w.construction().id("A").unwrap();
    w.begin_gesture();
    w.move_point(a, 2.0, 1.0);
    w.fail_rebuilds = Some("test".into());
    w.cancel_gesture();
    assert_eq!(
        w.notice.as_deref(),
        Some("Nie można cofnąć ostatniej zmiany: test")
    );
    assert!(!w.can_undo());
    let a = w.construction().id("A").unwrap();
    assert_eq!(
        w.construction().value(a),
        geo_kernel::kernel::Value::Point { x: 2.0, y: 1.0 }
    );
    w.fail_rebuilds = None;
    let (replayed, _) = w.log.rebuild().unwrap();
    assert_eq!(
        replayed.value(replayed.id("A").unwrap()),
        geo_kernel::kernel::Value::Point { x: 2.0, y: 1.0 },
        "the log has the move"
    );
}

#[test]
fn every_kind_of_the_kernel_is_known_listed_and_described() {
    // One object of each kind the kernel has. `Kind` is `#[non_exhaustive]`,
    // so this list is kept by hand: a kind added to the kernel goes here once
    // the window shows it, and until then its objects keep their rows with
    // `describe::NOT_DRAWN_YET` (the drawing and picking skip them).
    let mut wb = Workbench::from_script(
        "A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nf = Line(A, B)\ns = Segment(A, C)\n\
         c = Circle(A, B)\nn = 2\nv = (1, 2)\nr = Ray(A, C)\nt = AreCollinear(A, B, C)\n\
         q = Polygon(A, B, C)\np = PolyLine(A, B, C)\nm = 3\ne = Ellipse(A, B, m)\n\
         g(x) = x^2\n",
    )
    .unwrap();
    let c = wb.construction();
    let mut kinds: Vec<Kind> = c.ids().map(|id| c.kind(id)).collect();
    kinds.dedup();
    for kind in [
        Kind::Point,
        Kind::Line,
        Kind::Segment,
        Kind::Circle,
        Kind::Number,
        Kind::Vector,
        Kind::Ray,
        Kind::Boolean,
        Kind::Polygon,
        Kind::PolyLine,
        Kind::Conic,
        Kind::Function,
    ] {
        assert!(kinds.contains(&kind), "no {kind:?} in the sample");
    }
    for id in c.ids() {
        assert!(describe::is_known(&c.value(id)), "{}", c.label(id));
    }
    let n = c.len();
    let rows = wb.rows();
    assert_eq!(rows.len(), n, "every object has a row");
    assert!(rows
        .iter()
        .all(|r| r.value.as_deref() != Some(describe::NOT_DRAWN_YET)));
}

/// `GeoPoint.movePoint` without an end position: free points translated
/// together, each coordinate cleaned at the fifth decimal, all in one undo
/// step of the drag.
#[test]
fn translating_points_in_a_drag_is_one_undo_step() {
    let mut w = Workbench::from_script("A = (0.1, 1)\nB = (3, 2)\nf = Line(A, B)\n").unwrap();
    let (a, b) = (
        w.construction().id("A").unwrap(),
        w.construction().id("B").unwrap(),
    );
    w.begin_gesture();
    assert!(w.translate(&[a, b], (0.2, 0.0)));
    assert!(w.translate(&[a, b], (0.0, -0.5)));
    w.end_gesture();
    // 0.1 + 0.2 is 0.30000000000000004 before the cleaning.
    assert_eq!(w.construction().value(a), Value::Point { x: 0.3, y: 0.5 });
    assert_eq!(w.construction().value(b), Value::Point { x: 3.2, y: 1.5 });
    assert!(w.undo());
    let a = w.construction().id("A").unwrap();
    assert_eq!(w.construction().value(a), Value::Point { x: 0.1, y: 1.0 });
    assert!(!w.can_undo(), "one step for the whole drag");
}

/// A label offset is no undo step of its own; it goes with its object, so a
/// later object of the same label starts in place.
#[test]
fn label_offsets_are_no_step_and_go_with_their_object() {
    let mut w = Workbench::from_script("A = (0, 0)\nB = (1, 1)\n").unwrap();
    let b = w.construction().id("B").unwrap();
    w.set_label_offset(b, (40.0, 30.0));
    assert!(!w.can_undo());
    assert!(w.move_point(w.construction().id("A").unwrap(), 2.0, 0.0));
    assert!(w.undo());
    let b = w.construction().id("B").unwrap();
    assert_eq!(w.label_offset(b), Some((40.0, 30.0)));
    assert!(w.delete(b));
    w.run_line("B = (5, 5)").unwrap();
    let b = w.construction().id("B").unwrap();
    assert_eq!(w.label_offset(b), None);
}

fn lines(src: &[&str]) -> Vec<String> {
    src.iter().map(|l| l.to_string()).collect()
}

#[test]
fn a_tool_use_with_its_new_points_is_one_undo_step() {
    // Spec F1: the points a tool places are no steps of their own; the
    // completed use is one step (`storeUndoInfoAndStateForModeStarting`).
    let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
    w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
    assert!(w.tool_use_pending());
    assert_eq!(w.undo_depth(), (0, 0), "the first click is no step");
    w.run_tool_lines(&lines(&["B = (4, 3)"])).unwrap();
    w.run_tool_lines(&lines(&["f = Line(A, B)"])).unwrap();
    w.end_tool_use();
    assert!(!w.tool_use_pending());
    assert_eq!(w.undo_depth(), (1, 0));
    assert!(w.undo());
    assert_eq!(labels(&w), ["Z"]);
    assert!(w.redo());
    assert_eq!(labels(&w), ["Z", "A", "B", "f"]);
}

#[test]
fn a_cancelled_tool_use_takes_its_points_away_and_is_no_step() {
    // Spec E5: Escape or a tool switch removes the pending points.
    let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
    w.run_line("Y = (8, 8)").unwrap();
    assert!(w.undo());
    assert_eq!(w.undo_depth(), (0, 1));
    w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
    assert!(w.cancel_tool_use());
    assert_eq!(labels(&w), ["Z"]);
    assert_eq!(w.undo_depth(), (0, 1), "no step, and the redo step stays");
    assert!(!w.cancel_tool_use(), "nothing more to cancel");
}

#[test]
fn undo_in_the_middle_of_a_tool_use_only_takes_the_use_back() {
    // Spec F4: `Kernel.undo` restores the state from before the tool use
    // and undoes no step.
    let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
    w.run_line("Y = (8, 8)").unwrap();
    w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
    w.run_tool_lines(&lines(&["B = (2, 1)"])).unwrap();
    assert!(w.can_undo());
    assert!(w.undo());
    assert_eq!(labels(&w), ["Z", "Y"]);
    assert_eq!(w.undo_depth(), (1, 0));
    assert!(w.undo());
    assert_eq!(labels(&w), ["Z"]);
}

#[test]
fn a_failed_tool_step_keeps_the_points_of_the_earlier_picks_pending() {
    let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
    w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
    assert!(w
        .run_tool_lines(&lines(&["B = (2, 1)", "f = Line(A, Nope)"]))
        .is_err());
    assert_eq!(labels(&w), ["Z", "A"]);
    assert!(w.tool_use_pending());
    assert!(w.cancel_tool_use());
    assert_eq!(labels(&w), ["Z"]);
}

#[test]
fn other_changes_take_an_unfinished_tool_use_back() {
    // A typed line, a deletion, a visibility toggle or a drag in the middle
    // of a tool use: the use does not finish, so its points go (the rule for
    // what the reference leaves open), and the change is the only step.
    for change in 0..5 {
        let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
        w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
        let z = w.construction().id("Z").unwrap();
        match change {
            0 => w.run_line("Y = (8, 8)").unwrap(),
            1 => assert!(w.delete(z)),
            2 => w.toggle_visible(z),
            3 => w.run_line("SetConstructionStep(1)").unwrap(),
            _ => {
                w.begin_gesture();
                assert!(w.move_point(z, 7.0, 7.0));
                w.end_gesture();
            }
        }
        assert!(!w.tool_use_pending(), "change {change}");
        assert!(w.construction().id("A").is_none(), "change {change}");
        assert_eq!(w.undo_depth(), (1, 0), "change {change}");
        assert!(w.undo(), "change {change}");
        assert!(!w.undo(), "change {change}");
        assert_eq!(labels(&w), ["Z"], "change {change}");
        assert_eq!(
            w.construction().value(z),
            Value::Point { x: 9.0, y: 9.0 },
            "change {change}"
        );
    }
}

#[test]
fn a_line_that_fails_mid_use_leaves_the_use_open() {
    for line in ["Nonsense((", "SetConstructionStep(nope)"] {
        let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
        w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
        assert!(w.run_line(line).is_err());
        assert!(w.tool_use_pending(), "{line}");
        assert_eq!(labels(&w), ["Z", "A"], "{line}");
        assert_eq!(w.undo_depth(), (0, 0), "{line}");
        // The use goes on and is still one step when it finishes.
        w.run_tool_lines(&lines(&["B = (2, 2)", "f = Segment(A, B)"]))
            .unwrap();
        w.end_tool_use();
        assert_eq!(w.undo_depth(), (1, 0), "{line}");
        assert!(w.undo());
        assert_eq!(labels(&w), ["Z"], "{line}");
    }
}

#[test]
fn a_line_typed_mid_use_takes_the_labels_of_the_points_it_removed() {
    let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
    w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
    w.run_line("(3, 3)").unwrap();
    assert_eq!(labels(&w), ["Z", "A"]);
    let a = w.construction().id("A").unwrap();
    assert_eq!(w.construction().value(a), Value::Point { x: 3.0, y: 3.0 });
    assert_eq!(w.undo_depth(), (1, 0));
}

#[test]
fn deleting_a_point_of_the_open_use_takes_the_use_back() {
    let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
    w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
    let a = w.construction().id("A").unwrap();
    w.delete(a);
    assert!(!w.tool_use_pending());
    assert_eq!(labels(&w), ["Z"]);
    assert_eq!(w.undo_depth(), (0, 0));
}

#[test]
fn a_point_put_where_the_pointer_was_belongs_to_the_tool_use() {
    let mut w = Workbench::from_script("Z = (9, 9)\n").unwrap();
    w.run_tool_lines(&lines(&["A = (1, 1)"])).unwrap();
    let a = w.construction().id("A").unwrap();
    assert!(w.move_pending_point(a, 2.0, 2.0));
    assert_eq!(w.undo_depth(), (0, 0));
    w.end_tool_use();
    assert_eq!(w.undo_depth(), (1, 0));
    assert!(w.undo());
    assert_eq!(labels(&w), ["Z"]);
}

#[test]
fn every_deletion_of_one_gesture_is_one_undo_step() {
    // The eraser's stroke (spec E11) deletes several objects as one step
    // (`ModeDeleteLocus.storeUndoAfterDrag`).
    let mut w = Workbench::from_script("A = (1, 1)\nB = (2, 2)\nC = (3, 3)\n").unwrap();
    w.begin_gesture();
    let a = w.construction().id("A").unwrap();
    assert!(w.delete(a));
    let b = w.construction().id("B").unwrap();
    assert!(w.delete(b));
    w.end_gesture();
    assert_eq!(labels(&w), ["C"]);
    assert_eq!(w.undo_depth(), (1, 0));
    assert!(w.undo());
    assert_eq!(labels(&w), ["A", "B", "C"]);
}

/// A locus freezes the start point of a line without one (the foot from the
/// origin, `PathMoverLine.init` installing `setStandardStartPoint`): the
/// parameter of a point on the line is measured from it. GeoGebra keeps that
/// start when the locus is deleted (it was installed on the line itself), so
/// the point stays where it was; the rebuild of a deletion keeps it too.
#[test]
fn deleting_a_locus_keeps_the_frozen_start_of_its_line() {
    let src = "M = (0, 0)\nR = (2, 0)\nk = Circle(M, R)\nQ = (5, 1)\nh = Polar(Q, k)\n\
               P = Point(h)\nt = PathParameter(P)\nB = (1, 3)\nC = Midpoint(P, B)\nL = Locus(C, P)\n";
    let mut w = Workbench::from_script(src).unwrap();
    let p = w.construction().id("P").unwrap();
    let t = w.construction().id("t").unwrap();
    let q = w.construction().id("Q").unwrap();
    // the line moves after the locus froze its start: the parameter of P is
    // measured from the start it had then, which stays with the line
    assert!(w.move_point(q, 3.0, 2.0));
    assert!(w.move_point(p, 1.0, 1.0));
    let (at, param) = (w.construction().value(p), w.construction().value(t));
    let l = w.construction().id("L").unwrap();
    assert!(w.delete(l));
    assert_eq!(
        w.construction().value(p),
        at,
        "the point stays where it was"
    );
    assert_eq!(
        w.construction().value(t),
        param,
        "its parameter keeps the frozen start"
    );
}

/// Moves recorded before the locus were made with no frozen start on the
/// line: the live foot of the line was the origin (`PathMoverLine` before
/// `init` installed the start point). A rebuild of a deletion must not
/// install the start before the entry that froze it, or those moves
/// replay from a different origin and the point ends up elsewhere. Moves
/// after the locus are measured from the frozen start, as in GeoGebra, which
/// does not rebuild on a deletion at all.
#[test]
fn a_deletion_keeps_a_point_moved_before_the_locus() {
    let src = "M = (0, 0)\nR = (2, 0)\nk = Circle(M, R)\nQ = (5, 1)\nh = Polar(Q, k)\n\
               P = Point(h)\nB = (1, 3)\nC = Midpoint(P, B)\nZ = (7, 7)\n";
    let mut w = Workbench::from_script(src).unwrap();
    let p = w.construction().id("P").unwrap();
    let q = w.construction().id("Q").unwrap();
    // before the locus: P moves along h, then h itself moves and P follows
    assert!(w.move_point(p, 1.0, 1.0));
    assert!(w.move_point(q, 3.0, 2.0));
    // the locus freezes the foot of h as it is then
    w.run_line("L = Locus(C, P)").unwrap();
    // after the locus: h moves again and P follows from the frozen start
    assert!(w.move_point(q, 4.0, 1.0));
    let at = w.construction().value(p);
    let z = w.construction().id("Z").unwrap();
    assert!(w.delete(z));
    assert_eq!(
        w.construction().value(p),
        at,
        "P stays exactly where it was before the deletion"
    );
}

/// A start whose locus entry is gone has to live in the journal, not only
/// in the construction: GeoGebra keeps the start for the rest of the
/// session (it installed it on the line itself), so deleting the locus
/// writes the start where the locus entry was, and every later replay —
/// further deletions, and the undo and redo of them — installs it at the
/// same place again, reproducing the points bit for bit.
#[test]
fn later_deletions_and_their_undo_keep_the_frozen_start() {
    let src = "M = (0, 0)\nR = (2, 0)\nk = Circle(M, R)\nQ = (5, 1)\nh = Polar(Q, k)\n\
               P = Point(h)\nB = (1, 3)\nC = Midpoint(P, B)\nZ = (7, 7)\nY = (8, 8)\n";
    let mut w = Workbench::from_script(src).unwrap();
    let p = w.construction().id("P").unwrap();
    let q = w.construction().id("Q").unwrap();
    // before the locus: P moves along h, then h itself moves and P follows
    assert!(w.move_point(p, 1.0, 1.0));
    assert!(w.move_point(q, 3.0, 2.0));
    // the locus freezes the foot of h as it is then
    w.run_line("L = Locus(C, P)").unwrap();
    // after the locus: h moves again and P follows from the frozen start
    assert!(w.move_point(q, 4.0, 1.0));
    let at = w.construction().value(p);
    // Every deletion rebuilds the construction, which renumbers the
    // objects, so each id is read again just before it goes.
    assert!(w.delete(w.construction().id("L").unwrap()));
    assert_eq!(w.construction().value(p), at, "deleting the locus keeps P");
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_eq!(
        w.construction().value(p),
        at,
        "the first later deletion keeps P"
    );
    assert!(w.delete(w.construction().id("Y").unwrap()));
    assert_eq!(
        w.construction().value(p),
        at,
        "the second later deletion keeps P"
    );
    // the deletions undone replay the journal again, and the locus comes
    // back with the state before its own deletion
    assert!(w.undo());
    assert_eq!(
        w.construction().value(p),
        at,
        "undo of the second deletion keeps P"
    );
    assert!(w.undo());
    assert_eq!(
        w.construction().value(p),
        at,
        "undo of the first deletion keeps P"
    );
    assert!(w.undo());
    assert_eq!(
        w.construction().value(p),
        at,
        "undo of the locus deletion keeps P"
    );
    assert!(w.redo());
    assert_eq!(
        w.construction().value(p),
        at,
        "redo of the locus deletion keeps P"
    );
    assert!(w.redo());
    assert_eq!(
        w.construction().value(p),
        at,
        "redo of the first deletion keeps P"
    );
}

/// A saved script does not keep the frozen start (GeoGebra's files do not
/// save the point either): the journal entry that carries the start over
/// rebuilds is internal and never written, so a reload starts without one —
/// the moves replay from the live foot of the line — and the next locus
/// computation installs a fresh one, on the line as it is then.
#[test]
fn a_saved_script_does_not_keep_the_frozen_start() {
    let src = "M = (0, 0)\nR = (2, 0)\nk = Circle(M, R)\nQ = (5, 1)\nh = Polar(Q, k)\n\
               P = Point(h)\nB = (1, 3)\nC = Midpoint(P, B)\n";
    let mut w = Workbench::from_script(src).unwrap();
    let p = w.construction().id("P").unwrap();
    let q = w.construction().id("Q").unwrap();
    assert!(w.move_point(p, 1.0, 1.0));
    assert!(w.move_point(q, 3.0, 2.0));
    w.run_line("L = Locus(C, P)").unwrap();
    assert!(w.move_point(q, 4.0, 1.0));
    let at = w.construction().value(p);
    assert!(w.delete(w.construction().id("L").unwrap()));
    assert_eq!(w.construction().value(p), at, "deleting the locus keeps P");

    let mut re = Workbench::default();
    assert!(re.restore_text(&w.snapshot_text()).unwrap().is_empty());
    let value = |w: &Workbench| w.construction().value(w.construction().id("P").unwrap());
    assert_ne!(
        value(&re),
        at,
        "a reload does not keep the start the locus froze"
    );
    // the next locus computation installs a fresh one, and the entry its
    // own deletion writes keeps that one too
    re.run_line("L = Locus(C, P)").unwrap();
    let fresh = value(&re);
    assert!(re.delete(re.construction().id("L").unwrap()));
    assert_eq!(
        value(&re),
        fresh,
        "the fresh start stays when its locus goes"
    );
}

/// A start entry whose line is deleted goes with the line: the rebuild
/// drops it like the entries that used the line, instead of failing on a
/// label that is no longer there.
#[test]
fn deleting_the_line_drops_the_start_entry_it_kept() {
    let src = "M = (0, 0)\nR = (2, 0)\nk = Circle(M, R)\nQ = (5, 1)\nh = Polar(Q, k)\n\
               P = Point(h)\nB = (1, 3)\nC = Midpoint(P, B)\n";
    let mut w = Workbench::from_script(src).unwrap();
    let p = w.construction().id("P").unwrap();
    let q = w.construction().id("Q").unwrap();
    assert!(w.move_point(p, 1.0, 1.0));
    w.run_line("L = Locus(C, P)").unwrap();
    assert!(w.move_point(q, 4.0, 1.0));
    // the deletion of the locus writes the start entry into the journal
    assert!(w.delete(w.construction().id("L").unwrap()));
    // the circle goes, and with it the line, the point on it and the entry
    // that kept the line's start
    assert!(w.delete(w.construction().id("k").unwrap()));
    assert!(w.construction().id("P").is_none());
    assert!(w.construction().id("h").is_none());
    assert_eq!(labels(&w), ["M", "R", "Q", "B"]);
}

/// The same with the locus itself deleted: the journal entry its deletion
/// writes belongs after the moves the locus found in place (they replayed
/// with no start, the live foot of the line) and before the moves made
/// after it (measured from the start, as the frozen start stays with the
/// line in GeoGebra).
#[test]
fn deleting_the_locus_keeps_a_point_moved_before_it() {
    let src = "M = (0, 0)\nR = (2, 0)\nk = Circle(M, R)\nQ = (5, 1)\nh = Polar(Q, k)\n\
               P = Point(h)\nB = (1, 3)\nC = Midpoint(P, B)\n";
    let mut w = Workbench::from_script(src).unwrap();
    let p = w.construction().id("P").unwrap();
    let q = w.construction().id("Q").unwrap();
    assert!(w.move_point(p, 1.0, 1.0));
    assert!(w.move_point(q, 3.0, 2.0));
    w.run_line("L = Locus(C, P)").unwrap();
    assert!(w.move_point(q, 4.0, 1.0));
    let at = w.construction().value(p);
    let l = w.construction().id("L").unwrap();
    assert!(w.delete(l));
    assert_eq!(
        w.construction().value(p),
        at,
        "P stays exactly where it was before the deletion"
    );
}

const BOUNDARY_GROWTH: &str = "A = (0, 0)\nB = (2, 0)\nC = (2, 2)\nD = (0, 2)\n\
    p = Polygon(A, B, C, D)\nG = (-1, 3)\nH = (3, 3)\ng = Line(G, H)\nR = Intersect(g, p)";

#[test]
fn boundary_outputs_grow_only_after_the_whole_translation() {
    let mut w = Workbench::from_script(BOUNDARY_GROWTH).unwrap();
    let points = ["G", "H"].map(|label| w.construction().id(label).unwrap());
    let labels_before = labels(&w);
    w.begin_gesture();
    assert!(w.translate(&points, (0.0, -6.0)));
    w.end_gesture();
    // The intermediate tilted line crosses the square twice. The line as
    // a whole has moved from above the square to below it.
    assert_eq!(labels(&w), labels_before);
    assert!(w.undo());
    assert!(w.redo());
    assert_eq!(labels(&w), labels_before);

    let mut saved = Workbench::default();
    saved
        .load_bytes(w.snapshot_text().as_bytes(), "construction")
        .unwrap();
    assert_eq!(labels(&saved), labels_before);

    let points = ["G", "H"].map(|label| saved.construction().id(label).unwrap());
    assert!(saved.translate(&points, (0.0, 4.0)));
    let second = saved.construction().id("R_{2}").unwrap();
    assert!(matches!(
        saved.construction().value(second),
        Value::Point { y: 1.0, .. }
    ));

    assert!(saved.delete(points[0]));
    let c = saved.construction();
    assert_eq!(c.value(c.id("H").unwrap()), Value::Point { x: 3.0, y: 1.0 });
    assert!(c.id("R_{2}").is_none());
}

#[test]
fn interleaved_boundary_groups_replay_after_unrelated_deletion() {
    let src = "Z = (9, 9)\nA = (0, 0)\nB = (2, 0)\nC = (2, 2)\nD = (0, 2)\n\
        p = Polygon(A, B, C, D)\nn = 3\nE = (n, 0.5)\nF = (n + 2, 0.5)\n\
        G = (n + 2, 1.5)\nH = (n, 1.5)\nq = Polygon(E, F, G, H)\nR = Intersect(p, q)\n\
        u = 3\nsLine: y = u\nS = Intersect(sLine, p)\nv = 3\ntLine: y = v\nT = Intersect(tLine, q)";
    let mut w = Workbench::from_script(src).unwrap();
    let [n, u, v] = ["n", "u", "v"].map(|label| w.construction().id(label).unwrap());
    for label in ["R_{2}", "S_{2}", "T_{2}"] {
        assert!(w.construction().id(label).is_none());
    }

    assert!(w.set_number(u, 0.5));
    assert!(w.set_number(n, 1.0));
    let pair_points = ["R_{1}", "R_{2}"].map(|label| {
        let c = w.construction();
        c.value(c.id(label).unwrap())
    });
    assert!(pair_points.contains(&Value::Point { x: 2.0, y: 0.5 }));
    assert!(pair_points.contains(&Value::Point { x: 2.0, y: 1.5 }));
    assert!(w.set_number(u, 3.0));
    assert!(w.set_number(v, 1.0));
    assert!(w.set_number(n, 3.0));
    w.run_line("W = Midpoint(T_{1}, T_{2})").unwrap();

    let before = labels(&w);
    assert!(w.delete(w.construction().id("Z").unwrap()));
    let after = &before[1..];
    assert_eq!(labels(&w), after);
    assert!(w.undo());
    assert_eq!(labels(&w), before);
    assert!(w.redo());
    assert_eq!(labels(&w), after);

    let mut saved = Workbench::default();
    assert!(saved.restore_text(&w.snapshot_text()).unwrap().is_empty());
    assert_eq!(labels(&saved), after);
    for (label, rhs) in [
        ("R_{2}", "Intersect(p, q)"),
        ("S_{2}", "Intersect(sLine, p)"),
    ] {
        let id = saved.construction().id(label).unwrap();
        assert_eq!(saved.construction().value(id), Value::Undefined);
        assert_eq!(saved.definition(label), Some(rhs));
    }
    let c = saved.construction();
    assert_eq!(c.value(c.id("W").unwrap()), Value::Point { x: 4.0, y: 1.0 });
    assert!(saved.set_number(c.id("n").unwrap(), 1.0));
    assert_eq!(labels(&saved), after);
}

#[test]
fn a_boundary_output_born_during_a_drag_survives_replay() {
    let mut w = Workbench::from_script(BOUNDARY_GROWTH).unwrap();
    let point = w.construction().id("G").unwrap();
    assert!(w.construction().id("R_{2}").is_none());
    w.begin_gesture();
    assert!(w.move_point(point, -1.0, 1.0));
    let born = w.construction().id("R_{2}").unwrap();
    assert!(matches!(w.construction().value(born), Value::Point { .. }));
    assert!(w.move_point(point, -1.0, 3.0));
    w.end_gesture();
    assert_eq!(w.construction().value(born), Value::Undefined);

    assert!(w.undo());
    assert!(w.construction().id("R_{2}").is_none());
    assert!(w.redo());
    assert_eq!(
        w.construction()
            .value(w.construction().id("R_{2}").unwrap()),
        Value::Undefined
    );

    let mut saved = Workbench::default();
    saved
        .load_bytes(w.snapshot_text().as_bytes(), "construction")
        .unwrap();
    let born = saved.construction().id("R_{2}").unwrap();
    assert_eq!(saved.construction().value(born), Value::Undefined);
    assert_eq!(saved.definition("R_{2}"), Some("Intersect(g, p)"));
    assert_eq!(saved.siblings(born), ["R_{1}"]);
    saved.run_line("S = Midpoint(R_{1}, R_{2})").unwrap();
    assert!(saved.delete(born));
    for label in ["R_{1}", "R_{2}", "S"] {
        assert!(saved.construction().id(label).is_none());
    }
    assert!(saved.undo());
    assert!(saved.construction().id("R_{2}").is_some());
}

#[test]
fn a_boundary_output_grown_by_a_slider_keeps_its_label_after_deletion() {
    let src = "A = (0, 0)\nB = (2, 0)\nC = (2, 2)\nD = (0, 2)\np = Polygon(A, B, C, D)\n\
        n = 3\ng: y = n\nR_{1} = (8, 9)\nR = Intersect(g, p)";
    let mut w = Workbench::from_script(src).unwrap();
    let number = w.construction().id("n").unwrap();
    assert!(w.construction().id("R_{2}").is_some());
    assert!(w.set_number(number, 1.0));
    assert!(w.set_number(number, 3.0));
    assert!(w.construction().id("R_{3}").is_some());

    assert!(w.delete(w.construction().id("R_{1}").unwrap()));
    assert!(w.construction().id("R_{1}").is_none());
    for label in ["R_{2}", "R_{3}"] {
        let id = w.construction().id(label).unwrap();
        assert_eq!(w.construction().value(id), Value::Undefined);
    }
    let text = w.snapshot_text();
    let mut restored = Workbench::default();
    assert_eq!(restored.restore_text(&text).unwrap(), vec![]);
    assert_eq!(restored.snapshot_text(), text);
    let mut w = Workbench::from_script(&text).unwrap();
    let number = w.construction().id("n").unwrap();
    assert!(w.set_number(number, 1.0));
    assert!(w.construction().id("R_{1}").is_none());
    let id = w.construction().id("R_{3}").unwrap();
    assert!(matches!(w.construction().value(id), Value::Point { .. }));
}

#[test]
fn script_moves_can_reveal_boundary_outputs_used_by_later_lines() {
    let script = format!("{BOUNDARY_GROWTH}\nSetCoords(G, -1, 1)\nS = Midpoint(R_{{1}}, R_{{2}})");
    let w = Workbench::from_script(&script).unwrap();
    let id = w.construction().id("S").unwrap();
    assert!(matches!(w.construction().value(id), Value::Point { .. }));
}

#[test]
fn inequality_vertices_keep_grown_labels_through_replay() {
    let src = "P_{1} = (8, 9)\nh = -1\nP = Vertex(x > 0 && y > 0 && x + y < h)";
    let mut w = Workbench::from_script(src).unwrap();
    let h = w.construction().id("h").unwrap();
    assert!(w.construction().id("P_{2}").is_some());
    assert!(w.construction().id("P_{3}").is_none());
    assert!(w.set_number(h, 2.0));
    assert!(w.construction().id("P_{4}").is_some());
    assert!(w.set_number(h, -1.0));
    assert!(w.delete(w.construction().id("P_{1}").unwrap()));

    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert!(restored.construction().id("P_{1}").is_none());
    for label in ["P_{2}", "P_{3}", "P_{4}"] {
        let c = restored.construction();
        assert_eq!(c.value(c.id(label).unwrap()), Value::Undefined);
    }
    assert!(restored.set_number(restored.construction().id("h").unwrap(), 3.0));
    let c = restored.construction();
    let last = c.id("P_{4}").unwrap();
    assert_eq!(c.value(last), Value::Point { x: 3.0, y: 0.0 });
    assert!(restored.delete(last));
    for label in ["P_{2}", "P_{3}", "P_{4}"] {
        assert!(restored.construction().id(label).is_none());
    }
}

#[test]
fn implicit_tangents_keep_grown_labels_through_replay() {
    let src = "h = 1\nA = (h, 0)\nc: x^4 + y^4 = 1\nt_{1} = Line(A, xAxis)\nt = Tangent(A, c)";
    let mut w = Workbench::from_script(src).unwrap();
    let h = w.construction().id("h").unwrap();
    assert!(w.construction().id("t_{2}").is_some());
    assert!(w.construction().id("t_{3}").is_none());
    assert!(w.set_number(h, 2.0));
    assert!(w.construction().id("t_{3}").is_some());
    assert!(w.set_number(h, 0.0));
    assert!(w.delete(w.construction().id("t_{1}").unwrap()));

    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    let c = restored.construction();
    assert!(c.id("t_{1}").is_none());
    let tangents = ["t_{2}", "t_{3}"].map(|label| c.id(label).unwrap());
    assert!(tangents.iter().all(|&id| c.value(id) == Value::Undefined));
    assert!(restored.set_number(c.id("h").unwrap(), 2.0));
    assert!(tangents
        .iter()
        .all(|&id| matches!(restored.construction().value(id), Value::Line { .. })));
}

#[test]
fn automatic_intersection_follows_its_root_through_journal_replay() {
    let mut w = Workbench::default();
    for line in [
        "a = 0",
        "f(x) = sin(x - a)",
        "R = Intersect(f, xAxis)",
        "U = (2, 3)",
    ] {
        w.run_line(line).unwrap();
    }
    let a = w.construction().id("a").unwrap();
    for x in 1..=4 {
        assert!(w.set_number(a, f64::from(x)));
    }
    let check = |w: &Workbench, expected: f64| {
        let c = w.construction();
        let Value::Point { x, y } = c.value(c.id("R").unwrap()) else {
            panic!("undefined intersection");
        };
        assert!(
            (x - expected).abs() < 1e-9 && y.abs() < 1e-9,
            "R = ({x}, {y})"
        );
    };
    check(&w, 4.0);
    assert!(w.undo());
    check(&w, 3.0);
    assert!(w.redo());
    check(&w, 4.0);
    assert!(w.delete(w.construction().id("U").unwrap()));
    check(&w, 4.0);
    let mut reloaded = Workbench::default();
    let problems = reloaded.restore_text(&w.snapshot_text()).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    check(&reloaded, 4.0);
}

#[test]
fn base_and_relation_text_rows_update_and_survive_undo() {
    let mut w = Workbench::default();
    for input in [
        "a = 15",
        "b = 15",
        "s = ToBase(a, 16)",
        "r = Relation(a, b)",
    ] {
        w.run_line(input).unwrap();
    }
    let text = |w: &mut Workbench, name: &str| {
        w.rows()
            .iter()
            .find(|row| row.label == name)
            .unwrap()
            .value
            .clone()
            .unwrap()
    };
    assert_eq!(text(&mut w, "s"), "F");
    let equal = text(&mut w, "r");
    assert!(equal.contains("equal"));
    let id = w.construction().id("a").unwrap();
    assert!(w.set_number(id, 16.0));
    assert_eq!(text(&mut w, "s"), "10");
    assert_ne!(text(&mut w, "r"), equal);
    assert!(w.undo());
    assert_eq!(text(&mut w, "s"), "F");
    assert_eq!(text(&mut w, "r"), equal);
}

#[test]
fn a_literal_circle_radius_uses_no_object_id() {
    let mut w = Workbench::from_script("A = (1, 2)\n").unwrap();
    w.run_line("Circle(A, 2)").unwrap();
    w.run_line("P = Center(c)").unwrap();
    w.run_line("n = Radius(c)").unwrap();

    let check = |w: &mut Workbench, cx, cy| {
        let c = w.construction();
        assert_eq!(c.len(), 4);
        for (index, label) in ["A", "c", "P", "n"].into_iter().enumerate() {
            assert_eq!(c.id(label).unwrap().index(), index);
        }
        assert_eq!(
            c.value(c.id("c").unwrap()),
            Value::Circle { cx, cy, r: 2.0 }
        );
        let rows: Vec<_> = w.rows().iter().map(|r| r.label.as_str()).collect();
        assert_eq!(rows, ["A", "c", "P", "n"]);
    };
    check(&mut w, 1.0, 2.0);
    assert!(w.move_point(w.construction().id("A").unwrap(), -3.0, 4.0));
    check(&mut w, -3.0, 4.0);
    assert!(w.undo());
    check(&mut w, 1.0, 2.0);
    assert!(w.redo());
    check(&mut w, -3.0, 4.0);

    let mut loaded = Workbench::default();
    let issues = loaded.restore_text(&w.snapshot_text()).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    check(&mut loaded, -3.0, 4.0);
}

#[test]
fn a_hash_inside_text_survives_a_script_and_saved_snapshot() {
    let mut w = Workbench::default();
    w.run_line(r#"n = Length("a# labels: b") # trailing comment"#)
        .unwrap();
    let mut loaded = Workbench::default();
    let issues = loaded.restore_text(&w.snapshot_text()).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    let c = loaded.construction();
    assert_eq!(c.value(c.id("n").unwrap()), Value::Number(12.0));
}

#[test]
fn equation_sides_keep_their_inputs_through_rebuild_and_undo() {
    let mut w = Workbench::from_script(
        "unused(x) = x+1\n\
         a = 2\n\
         j: a*x+y = a*x+5*x+1\n\
         f = LeftSide(j)\n\
         g = RightSide(j)\n\
         n = f(3,4)\n\
         m = g(3,4)\n",
    )
    .unwrap();
    let check = |w: &Workbench, left, right| {
        let c = w.construction();
        for (side, number, expected) in [("f", "n", left), ("g", "m", right)] {
            assert_eq!(
                c.function_value_xy(c.id(side).unwrap(), 3.0, 4.0),
                Some(expected)
            );
            assert_eq!(c.value(c.id(number).unwrap()), Value::Number(expected));
        }
    };
    check(&w, 10.0, 22.0);
    // Both sides depend on a, although it cancels in the line's coefficients.
    assert!(w.set_number(w.construction().id("a").unwrap(), -1.0));
    check(&w, 1.0, 13.0);
    assert!(w.undo());
    check(&w, 10.0, 22.0);
    assert!(w.redo());
    check(&w, 1.0, 13.0);
    assert!(w.delete(w.construction().id("unused").unwrap()));
    check(&w, 1.0, 13.0);
    assert!(w.undo());
    check(&w, 1.0, 13.0);
}

#[test]
fn deleting_a_replacement_parent_removes_the_active_dependents() {
    let mut w = Workbench::from_script("X = (1, 1)\nA = (0, 0)\nB = 2 A\nC = (4, 1)\n").unwrap();
    w.run_line("A = X + (1, 0)").unwrap();
    let check = |w: &Workbench, exists| {
        let c = w.construction();
        for label in ["X", "A", "B"] {
            assert_eq!(c.id(label).is_some(), exists, "{label}");
        }
        assert!(c.id("C").is_some());
        if exists {
            assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x: 2.0, y: 1.0 });
        }
    };
    assert!(w.delete(w.construction().id("X").unwrap()));
    check(&w, false);
    assert!(w.undo());
    check(&w, true);
    assert!(w.redo());
    check(&w, false);
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    check(&restored, false);
}

#[test]
fn deleting_a_superseded_parent_keeps_the_redefined_object_and_its_dependents() {
    for (replacement, tail, expected) in [
        ("(0, 0)", "C = (4, 1)", Value::Point { x: 0.0, y: 0.0 }),
        ("(n, 1 / n)", "n = 2", Value::Point { x: 4.0, y: 1.0 }),
    ] {
        let mut w = Workbench::from_script(&format!("X = (1, 1)\nA = X + (1, 0)\nB = 2 A\n{tail}"))
            .unwrap();
        w.run_line(&format!("A = {replacement}")).unwrap();
        let before = w.snapshot_text();
        let check = |w: &Workbench| {
            let c = w.construction();
            assert!(c.id("X").is_none());
            let tail = tail.split_once(' ').unwrap().0;
            assert_eq!(labels(w), ["A", "B", tail]);
            assert_eq!(c.value(c.id("B").unwrap()), expected);
            assert_eq!(w.log.rhs_of("A"), Some(replacement));
        };
        assert!(w.delete(w.construction().id("X").unwrap()));
        check(&w);
        assert!(w.undo());
        assert_eq!(w.snapshot_text(), before);
        assert!(w.redo());
        check(&w);
        let mut restored = Workbench::default();
        assert!(restored
            .restore_text(&w.snapshot_text())
            .unwrap()
            .is_empty());
        check(&restored);
    }
}

/// A failed undo keeps its step: the stacks go back to exactly what they
/// were, so the undo can be taken again and still reaches the state the
/// step holds (the recovery used to push a fresh state of the current
/// journal, which replaced the step with a no-op).
#[test]
fn a_failed_undo_keeps_its_step() {
    let mut w = Workbench::from_script("A = (0, 0)\n").unwrap();
    w.run_line("C = (5, 5)").unwrap();
    w.run_line("D = (6, 6)").unwrap();
    assert_eq!(w.undo_depth(), (2, 0));
    // Every rebuild fails, as a replay of an undo step would.
    w.fail_rebuilds = Some("test".into());
    assert!(!w.undo());
    w.fail_rebuilds = None;
    assert_eq!(w.undo_depth(), (2, 0), "the stacks are as they were");
    assert!(w.undo());
    assert_eq!(labels(&w), ["A", "C"], "the step still holds its state");
    assert!(w.undo());
    assert_eq!(labels(&w), ["A"]);
    assert!(w.redo());
    assert_eq!(labels(&w), ["A", "C"]);
}

/// The same for a failed redo: the redo step stays, so trying again still
/// goes to the state it holds.
#[test]
fn a_failed_redo_keeps_its_step() {
    let mut w = Workbench::from_script("A = (0, 0)\n").unwrap();
    w.run_line("C = (5, 5)").unwrap();
    w.run_line("D = (6, 6)").unwrap();
    assert!(w.undo() && w.undo());
    assert_eq!(labels(&w), ["A"]);
    assert_eq!(w.undo_depth(), (0, 2));
    w.fail_rebuilds = Some("test".into());
    assert!(!w.redo());
    w.fail_rebuilds = None;
    assert_eq!(w.undo_depth(), (0, 2), "the stacks are as they were");
    assert!(w.redo());
    assert_eq!(labels(&w), ["A", "C"], "the step still holds its state");
    assert!(w.redo());
    assert_eq!(labels(&w), ["A", "C", "D"]);
}

/// A view-only step changed no object, so neither its undo nor its redo
/// replays the journal: the construction is never rebuilt on the way
/// (`step_back`), in either direction — the state the stacks keep for the
/// way back is view-only too.
#[test]
fn the_undo_and_redo_of_a_view_only_step_do_not_replay() {
    let mut w = Workbench::from_script("A = (0, 0)\n").unwrap();
    w.run_line("C = (5, 5)").unwrap();
    w.set_camera(crate::view::Camera::uniform(0.0, 0.0, 50.0));
    w.record_view_step(crate::view::Camera::uniform(3.0, 1.0, 50.0));
    assert_eq!(w.undo_depth(), (2, 0));
    let (rebuilds, version) = (w.rebuilds(), w.version());
    assert!(w.undo());
    assert_eq!(
        (w.rebuilds(), w.version()),
        (rebuilds, version),
        "the undo replayed the journal"
    );
    assert!(w.redo());
    assert_eq!(
        (w.rebuilds(), w.version()),
        (rebuilds, version),
        "the redo replayed the journal"
    );
    assert_eq!(labels(&w), ["A", "C"]);
}

/// A long run of view changes cannot evict construction steps from the
/// undo history: the oldest view-only step goes first, and none being left
/// to take, the history just grows past its bound until a construction
/// step comes (`Undo::record_view`). The reference app, which has no
/// bound, keeps them all; this keeps as many as the bound allows.
#[test]
fn sustained_view_changes_do_not_evict_construction_history() {
    let mut w = Workbench::from_script("A = (0, 0)\n").unwrap();
    w.run_line("C = (5, 5)").unwrap();
    w.run_line("D = (6, 6)").unwrap();
    for k in 0..600 {
        let before = crate::view::Camera::uniform(k as f64, 0.0, 50.0);
        w.set_camera(crate::view::Camera::uniform(k as f64 + 1.0, 0.0, 50.0));
        w.record_view_step(before);
    }
    // Undo to the beginning: the two construction steps survived all 600
    // view steps (a view-only undo replays nothing, so this is quick).
    let mut undos = 0;
    while w.undo() {
        undos += 1;
    }
    assert_eq!(labels(&w), ["A"], "a construction step was evicted");
    assert!(undos >= 2, "only {undos} steps left");
}

#[test]
fn typed_slider_assignments_reveal_interval_roots() {
    let src = "b = Slider(1, 13)\nb = 4\nf(x) = sin(x)\nh(x) = 0\nR = Intersect(f, h, 1, b)";
    let check = |w: &Workbench| {
        let c = w.construction();
        for (label, x) in [("A", 2.0), ("B", 3.0)] {
            let id = c.id(label).unwrap_or_else(|| panic!("no {label}"));
            let Value::Point { x: px, .. } = c.value(id) else {
                panic!("{label} is undefined");
            };
            assert!(
                (px - x * std::f64::consts::PI).abs() < 1e-6,
                "{label}: {px}"
            );
        }
    };
    let mut w = Workbench::from_script(src).unwrap();
    assert!(w.construction().id("A").is_none());
    w.run_line("b = 10").unwrap();
    check(&w);
    // A replay of the journal keeps the grown labels.
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    check(&restored);
    // A plain script with the assignment grows the same outputs.
    check(&Workbench::from_script(&format!("{src}\nb = 10")).unwrap());
}

#[test]
fn rigid_polygon_removes_siblings_and_saves_the_replacement_vertices() {
    let source = [
        "A = (0, 0)",
        "B = (0, 3)",
        "g = Line(A, (1, 0))",
        "c = Circle(A, 2)",
        "I = Intersect(g, c)",
        "D = I_{2} + (0, 1)",
    ]
    .join("\n");
    let mut w = Workbench::from_script(&source).unwrap();
    let sibling = w.construction().id("I_{2}").unwrap();
    w.run_line("p = RigidPolygon(A, I_{1}, B)").unwrap();
    let c = w.construction();
    assert!(!c.exists(sibling));
    assert!(c.id("I_{2}").is_none());
    assert!(c.id("D").is_none());
    assert!(w.undo());
    assert!(w.construction().id("I_{2}").is_some());
    assert!(w.construction().id("D").is_some());
    assert!(w.redo());
    assert!(w.construction().id("I_{2}").is_none());
    w.run_line("I_{2} = 7").unwrap();

    let pivot = w.construction().id("I_{1}").unwrap();
    assert!(w.move_point(pivot, 0.0, 2.0));
    let archive = w.export_ggb(None).unwrap();
    let mut restored = Workbench::default();
    restored.load_for_export(&archive, "Rigid polygon").unwrap();
    let c = restored.construction();
    assert_eq!(c.value(c.id("I_{2}").unwrap()), Value::Number(7.0));
    assert!(c.id("D").is_none());
    for label in ["A", "B", "I_{1}"] {
        let expected = w
            .construction()
            .point(w.construction().id(label).unwrap())
            .unwrap();
        let actual = c.point(c.id(label).unwrap()).unwrap();
        assert!((actual.0 - expected.0).abs() < 1e-8, "{label}: {actual:?}");
        assert!((actual.1 - expected.1).abs() < 1e-8, "{label}: {actual:?}");
    }
}

#[test]
fn a_saved_surplus_list_point_stays_undefined_when_the_list_regrows() {
    let src = "a = 1\nl = If(a > 0, {{a, 2}}, {{a, 2}, {3, 4}})\nP = Point(l)";
    let mut w = Workbench::from_script(src).unwrap();
    assert!(w.construction().id("A").is_none());
    w.run_line("a = 0").unwrap();
    let id = w.construction().id("A").unwrap();
    assert_eq!(w.construction().value(id), Value::Point { x: 3.0, y: 4.0 });
    w.run_line("a = 1").unwrap();
    assert_eq!(w.construction().value(id), Value::Undefined);
    let bytes = w.export_ggb(None).unwrap();
    let mut restored = Workbench::default();
    restored.load_for_export(&bytes, "coordinate list").unwrap();
    let id = restored.construction().id("A").unwrap();
    assert_eq!(restored.construction().value(id), Value::Undefined);
    restored.run_line("a = 0").unwrap();
    assert_eq!(restored.construction().value(id), Value::Undefined);
    let b = restored.construction().id("B").unwrap();
    assert_eq!(
        restored.construction().value(b),
        Value::Point { x: 3.0, y: 4.0 }
    );
}

#[test]
fn recorded_slots_do_not_stop_later_growth() {
    let src = concat!(
        "b = Slider(1, 13)\nb = 4\nf(x) = sin(x)\nh(x) = 0\nR = Intersect(f, h, 1, b)\n",
        "b = 7\nA = $boundarySlot(R, 2)\nb = 10"
    );
    let w = Workbench::from_script(src).unwrap();
    let c = w.construction();
    for (label, x) in [("A", 2.0), ("B", 3.0)] {
        let id = c.id(label).unwrap_or_else(|| panic!("no {label}"));
        let Value::Point { x: px, .. } = c.value(id) else {
            panic!("{label} is undefined");
        };
        assert!(
            (px - x * std::f64::consts::PI).abs() < 1e-6,
            "{label}: {px}"
        );
    }
    assert!(c.id("C").is_none());
}

/// The labelled objects with their values, by label.
fn labelled_values(w: &Workbench) -> Vec<String> {
    let c = w.construction();
    let mut values: Vec<_> = c
        .ids()
        .filter(|&id| !c.label(id).starts_with('\0'))
        .map(|id| format!("{} = {:?}", c.label(id), c.value(id)))
        .collect();
    values.sort();
    values
}

/// A script, the slider it edits, the values it takes, and the labels
/// present and absent at the end.
type LabelCase<'a> = (&'a str, &'a str, &'a [f64], &'a [&'a str], &'a [&'a str]);

#[test]
fn interval_roots_free_labels_and_take_new_ones_through_every_replay() {
    let cases: [LabelCase; 3] = [
        (
            "f(x) = sin(x)\nh(x) = 0\nb = 10\nR = Intersect(f, h, 1, b)\nd = x(R_{3})",
            "b",
            &[2.0, 10.0, 13.0, 2.0, 13.0],
            &["R", "R_{3}", "A", "B", "d"],
            &["R_{1}", "R_{2}"],
        ),
        (
            "f(x) = x^2 - 1\nh(x) = 0\na = 3\nb = -3\nR = Intersect(f, h, a, b)",
            "a",
            &[-3.0, 1.0, 0.5, -0.5],
            &["R_{1}"],
            &["R_{2}", "A"],
        ),
        (
            concat!(
                "b = 1.5\nf(x) = (x - 1) (x - 2)\ng(x) = (x - 3) (x - 4) (x - 5)\n",
                "h(x) = 0\nR = Intersect(f, h, b, 3)\nS = Intersect(g, h, 0, b)"
            ),
            "b",
            &[0.5, 5.5, 0.5, 1.5, 5.5],
            &["R", "S", "A", "B"],
            &["C"],
        ),
    ];
    for (src, slider, values, present, absent) in cases {
        let mut w = Workbench::from_script(src).unwrap();
        let mut states = vec![labelled_values(&w)];
        for &value in values {
            let id = w.construction().id(slider).unwrap();
            assert!(w.set_number(id, value));
            states.push(labelled_values(&w));
        }
        let last = states.last().unwrap();
        let c = w.construction();
        for label in present {
            assert!(c.id(label).is_some(), "{label} missing after {src:?}");
        }
        for label in absent {
            assert!(c.id(label).is_none(), "{label} kept after {src:?}");
        }
        // The snapshot, its script without the header and the bare lines
        // reproduce the labels.
        let snapshot = w.snapshot_text();
        let mut restored = Workbench::default();
        assert!(restored.restore_text(&snapshot).unwrap().is_empty());
        assert_eq!(labelled_values(&restored), *last, "{snapshot}");
        let script: String = snapshot.lines().skip(1).map(|l| format!("{l}\n")).collect();
        restored.load_script(&script).unwrap();
        assert_eq!(labelled_values(&restored), *last, "{script}");
        let bare: String = script
            .lines()
            .map(|l| format!("{}\n", geo_kernel::script::split_comment(l).0))
            .collect();
        assert!(restored.restore_text(&bare).unwrap().is_empty());
        assert_eq!(labelled_values(&restored), *last, "{bare}");
        // Undo and redo rebuild every state from the journal.
        for back in 1..=values.len() {
            assert!(w.undo());
            assert_eq!(labelled_values(&w), states[values.len() - back]);
        }
        for state in &states[1..=values.len()] {
            assert!(w.redo());
            assert_eq!(labelled_values(&w), *state);
        }
    }
}

#[test]
fn a_grown_polynomial_root_keeps_its_label_after_reopen() {
    let mut w =
        Workbench::from_script("a = 0\nb = 0\nf(x) = x * (a*x - 1) * (b*x - 1)\nR = Root(f)")
            .unwrap();
    assert!(w.set_number(w.construction().id("a").unwrap(), 0.5));
    assert!(w.construction().id("A").is_some());
    assert!(w.set_number(w.construction().id("a").unwrap(), 0.0));
    let bytes = w.export_ggb(None).unwrap();
    let mut restored = Workbench::default();
    restored
        .load_for_export(&bytes, "grown polynomial roots")
        .unwrap();
    let c = restored.construction();
    let a = c.id("a").unwrap();
    let b = c.id("b").unwrap();
    let root = c.id("A").unwrap();
    assert_eq!(c.value(root), Value::Undefined);
    assert!(restored.set_number(a, 0.25));
    assert_eq!(
        restored.construction().value(root),
        Value::Point { x: 4.0, y: 0.0 }
    );
    assert!(restored.set_number(b, 0.5));
    let c = restored.construction();
    assert_eq!(c.value(c.id("B").unwrap()), Value::Point { x: 4.0, y: 0.0 });
}

#[test]
fn export_reopens_interval_roots_with_a_freed_label() {
    let src = "f(x) = x^2 - 1\nh(x) = 0\na = 3\nb = -3\nR = Intersect(f, h, a, b)";
    let mut w = Workbench::from_script(src).unwrap();
    assert!(w.export_ggb(None).is_ok());
    let a = w.construction().id("a").unwrap();
    assert!(w.set_number(a, -3.0));
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_for_export(&bytes, "interval.ggb").unwrap();
    assert_eq!(labels(&reopened), labels(&w));
}

#[test]
fn deleting_a_reader_keeps_an_interval_root_that_a_later_line_reads() {
    let src = "f(x) = sin(x)\nh(x) = 0\nb = 10\nR = Intersect(f, h, 1, b)\nd = x(R_{2})";
    let mut w = Workbench::from_script(src).unwrap();
    let b = w.construction().id("b").unwrap();
    // d keeps R_{2} labelled while it is undefined; e reads it then
    assert!(w.set_number(b, 4.0));
    w.run_line("e = x(R_{2}) + 1").unwrap();
    assert!(w.set_number(b, 10.0));
    let d = w.construction().id("d").unwrap();
    assert!(w.delete(d));
    let c = w.construction();
    assert!(c.id("d").is_none());
    let root = c.id("R_{2}").expect("R_{2} stays labelled");
    let Value::Point { x, .. } = c.value(root) else {
        panic!("R_{{2}} is undefined");
    };
    assert!((x - 2.0 * std::f64::consts::PI).abs() < 1e-6, "{x}");
    let e = c.id("e").expect("e survives");
    assert!(matches!(c.value(e), Value::Number(v) if (v - x - 1.0).abs() < 1e-9));
    // Every replay of the journal the deletion left gives the same labels.
    let after = labelled_values(&w);
    assert!(w.undo());
    assert!(w.construction().id("d").is_some());
    assert!(w.redo());
    assert_eq!(labelled_values(&w), after);
    let b = w.construction().id("b").unwrap();
    assert!(w.set_number(b, 7.0));
    assert!(w.undo());
    assert_eq!(labelled_values(&w), after);
    let snapshot = w.snapshot_text();
    let mut restored = Workbench::default();
    assert!(restored.restore_text(&snapshot).unwrap().is_empty());
    assert_eq!(labelled_values(&restored), after, "{snapshot}");
    let script: String = snapshot.lines().skip(1).map(|l| format!("{l}\n")).collect();
    restored.load_script(&script).unwrap();
    assert_eq!(labelled_values(&restored), after, "{script}");
    let bare: String = script
        .lines()
        .map(|l| format!("{}\n", geo_kernel::script::split_comment(l).0))
        .collect();
    assert!(restored.restore_text(&bare).unwrap().is_empty());
    assert_eq!(labelled_values(&restored), after, "{bare}");
    // Later edits free outputs again: with e gone, R_{2} loses its label
    // when b leaves it without a root.
    let e = w.construction().id("e").unwrap();
    assert!(w.delete(e));
    let b = w.construction().id("b").unwrap();
    assert!(w.set_number(b, 4.0));
    assert!(w.construction().id("R_{2}").is_none());
}

#[test]
fn deleting_an_object_replays_labels_another_command_took() {
    let src = concat!(
        "P = (1, 1)\nb = 1.5\nf(x) = (x - 1) (x - 2)\ng(x) = (x - 3) (x - 4) (x - 5)\n",
        "h(x) = 0\nR = Intersect(f, h, b, 3)\nS = Intersect(g, h, 0, b)"
    );
    let mut w = Workbench::from_script(src).unwrap();
    for value in [0.5, 5.5] {
        let b = w.construction().id("b").unwrap();
        assert!(w.set_number(b, value));
    }
    // R freed A, which S took
    let before: Vec<_> = labelled_values(&w)
        .into_iter()
        .filter(|row| !row.starts_with("P "))
        .collect();
    let p = w.construction().id("P").unwrap();
    assert!(w.delete(p));
    assert_eq!(labelled_values(&w), before);
}

#[test]
fn deleting_a_slider_keeps_the_surviving_sliders_default_position() {
    for script in [
        "a = Slider(0, 1)\nb = Slider(0, 1)",
        "m = 10\na = Slider(0, m)\nb = Slider(0, m)",
        "n = -1\nm = sqrt(n)\na = Slider(0, m)\nb = Slider(0, m)",
        "m = 2\na = Slider((?), (?))\nb = Slider(m, (?))",
    ] {
        let mut w = Workbench::from_script(script).unwrap();
        let c = w.construction();
        assert_eq!(c.value(c.id("b").unwrap()), Value::Number(0.0));
        let position = |w: &Workbench| {
            let c = w.construction();
            let b = c.id("b").unwrap();
            c.slider_position(b, c.slider_style(b))
        };
        assert_eq!(position(&w), (38.0, 98.0));
        assert!(w.delete(w.construction().id("a").unwrap()));
        assert_eq!(position(&w), (38.0, 98.0));
        assert!(w.undo());
        assert_eq!(position(&w), (38.0, 98.0));
        assert!(w.redo());
        assert_eq!(position(&w), (38.0, 98.0));
        assert_eq!(
            position(&Workbench::from_script(&w.snapshot_text()).unwrap()),
            (38.0, 98.0)
        );
    }
}

#[test]
fn replay_and_redo_keep_successful_takes_before_an_invalid_update() {
    let mut w = Workbench::from_script("m = 3\nt = Take({1, 2}, m)\nn = Length(t + 1)\nD = (0, 0)")
        .unwrap();
    let m = w.construction().id("m").unwrap();
    let n = |w: &Workbench| w.construction().value(w.construction().id("n").unwrap());
    assert_eq!(n(&w), Value::Number(0.0));
    assert!(w.set_number(m, 1.0));
    assert!(w.set_number(m, 4.0));
    assert_eq!(n(&w), Value::Number(2.0));
    assert!(w.delete(w.construction().id("D").unwrap()));
    assert_eq!(n(&w), Value::Number(2.0));
    assert!(w.undo());
    assert!(w.redo());
    assert_eq!(n(&w), Value::Number(2.0));
}

#[test]
fn adding_a_construction_step_can_grow_point_outputs() {
    let mut w = Workbench::from_script(
        "s = ConstructionStep()\nl = If(s == 4, {{1, 2}, {3, 4}}, {{1, 2}})\nP = Point(l)",
    )
    .unwrap();
    assert!(w.construction().id("A").is_none());
    w.run_line("Z = (7, 7)").unwrap();
    let check = |w: &Workbench| {
        let c = w.construction();
        assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x: 3.0, y: 4.0 });
    };
    check(&w);
    assert!(w.undo());
    assert!(w.construction().id("A").is_none());
    assert!(w.redo());
    check(&w);
}

#[test]
fn moving_a_workbench_point_after_rolling_back_its_anchored_text() {
    let mut w = Workbench::from_script("A = (0, 0)").unwrap();
    let a = w.construction.id("A").unwrap();
    let at = w.construction.checkpoint();
    geo_kernel::script::exec(&mut w.construction, r#"t = "abc""#).unwrap();
    let t = w.construction.id("t").unwrap();
    TextProperties {
        label: "t",
        overrides: TextOverrides {
            position: Some(TextPosition::Point("A")),
            ..TextOverrides::default()
        },
    }
    .apply(&mut w.construction)
    .unwrap();
    assert_eq!(w.construction.direct_dependents(a).collect::<Vec<_>>(), [t]);

    w.construction.rollback(at).unwrap();
    assert!(w.move_point(a, 1.0, 1.0));
    assert_eq!(w.construction.value(a), Value::Point { x: 1.0, y: 1.0 });
}

#[test]
fn adjacent_reset_markers_cost_one_reset_in_a_snapshot() {
    use std::fmt::Write;

    let mut text = format!("# geokernel snapshot {}\n", SNAPSHOT_VERSION);
    for i in 0..100_000 {
        writeln!(text, "a{i} = 1").unwrap();
    }
    text.push_str(concat!(
        "n = 2\n",
        "q(x,y) = y > x^n && x > 4 && y > 0 # labels: q\n",
        "P = Vertex(q) # labels: P_{1}\n",
    ));
    text.push_str("SetValue(n, 0.5)\n$resetInequalityHelpers()\n");
    let restore = |text: &str| {
        let mut w = Workbench::default();
        let before = geo_kernel::expr::work_done();
        assert!(w.restore_text(text).unwrap().is_empty());
        let work = geo_kernel::expr::work_done() - before;
        let c = w.construction();
        assert_eq!(c.value(c.id("P_{1}").unwrap()), Value::Undefined);
        assert_eq!(
            w.snapshot_text()
                .matches("$resetInequalityHelpers()")
                .count(),
            1
        );
        work
    };
    let single = restore(&text);
    // Detect repeated resets before trying the full run of markers.
    text.push_str("$resetInequalityHelpers()\n");
    assert_eq!(restore(&text), single);
    text.push_str(&"$resetInequalityHelpers()\n".repeat(99_998));
    assert_eq!(restore(&text), single);
}

#[test]
fn same_value_edits_do_not_repeat_snapshot_helper_resets() {
    use std::fmt::Write;

    let mut text = format!("# geokernel snapshot {}\n", SNAPSHOT_VERSION);
    text.push_str(concat!(
        "a = 1\nn = 2\n",
        "q(x,y) = y > x^n && x > 4 && y > 0 # labels: q\n",
    ));
    for i in 0..1000 {
        writeln!(text, "P{i} = Vertex(q) # labels: P{i}_{{1}}").unwrap();
    }
    // The first assignment drops the literal's exact decimal. Later ones
    // leave the value and definition unchanged.
    text.push_str("SetValue(n, 0.5)\nSetValue(a, 1)\n$resetInequalityHelpers()\n");
    let restore = |text: &str| {
        let mut w = Workbench::default();
        let before = geo_kernel::expr::work_done();
        assert!(w.restore_text(text).unwrap().is_empty());
        let work = geo_kernel::expr::work_done() - before;
        let c = w.construction();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(1.0));
        for i in 0..1000 {
            assert_eq!(
                c.value(c.id(&format!("P{i}_{{1}}")).unwrap()),
                Value::Undefined
            );
        }
        assert_eq!(w.snapshot_text().matches("SetValue(a, 1)").count(), 1);
        assert_eq!(
            w.snapshot_text()
                .matches("$resetInequalityHelpers()")
                .count(),
            1
        );
        work
    };
    let single = restore(&text);
    let no_op = "SetValue(a, 1)\n$resetInequalityHelpers()\n";
    text.push_str(no_op);
    assert_eq!(restore(&text), single);
    text.push_str(&no_op.repeat(99_998));
    assert_eq!(restore(&text), single);
}

#[test]
fn alternating_snapshot_edits_share_one_helper_reset_budget() {
    use std::fmt::Write;

    let mut text = format!("# geokernel snapshot {}\n", SNAPSHOT_VERSION);
    text.push_str(concat!(
        "a = 1\nn = 2\n",
        "q(x,y) = y > x^n && x > 4 && y > 0 # labels: q\n",
    ));
    for i in 0..1000 {
        writeln!(text, "P{i} = Vertex(q) # labels: P{i}_{{1}}").unwrap();
    }
    text.push_str("SetValue(n, 0.5)\n");
    let alternating =
        "SetValue(a, 0)\n$resetInequalityHelpers()\nSetValue(a, 1)\n$resetInequalityHelpers()\n";
    let mut w = Workbench::from_script("existing = 7").unwrap();
    for pairs in [501, 50_000] {
        let input = text.clone() + &alternating.repeat(pairs);
        let before = geo_kernel::expr::work_done();
        let error = w.restore_text(&input).unwrap_err();
        let work = geo_kernel::expr::work_done() - before;
        assert!(error.contains("inequality helper resets exceed"), "{error}");
        assert!(work < geo_kernel::expr::MAX_EVALUATION_WORK, "{work}");
        let c = w.construction();
        assert_eq!(c.value(c.id("existing").unwrap()), Value::Number(7.0));
        assert_eq!(c.len(), 1);
    }
}

#[test]
fn a_hidden_slider_does_not_take_a_default_placement_slot() {
    let mut w = Workbench::from_script("a = Slider(0, 10)").unwrap();
    w.toggle_visible(w.construction().id("a").unwrap());
    w.run_line("b = Slider(0, 10)").unwrap();
    let position = |w: &Workbench| {
        let c = w.construction();
        let b = c.id("b").unwrap();
        c.slider_position(b, c.slider_style(b))
    };
    assert_eq!(position(&w), (38.0, 58.0));
    w.toggle_visible(w.construction().id("a").unwrap());
    assert_eq!(position(&w), (38.0, 58.0));
    assert_eq!(
        position(&Workbench::from_script(&w.snapshot_text()).unwrap()),
        (38.0, 58.0)
    );
}

#[test]
fn unrelated_snapshot_edits_do_no_vertex_refresh_work() {
    let mut text = format!("# geokernel snapshot {}\n", SNAPSHOT_VERSION);
    text.push_str(concat!(
        "a = 1\nn = 2\n",
        "q(x,y) = y > x^n && x > 4 && y > 0 # labels: q\n",
        "P = Vertex(q) # labels: P_{1}\n",
        "SetValue(n, 0.5)\n$refreshInequalityHelpers()\n",
    ));
    let restore = |text: &str| {
        let mut w = Workbench::default();
        let before = geo_kernel::expr::work_done();
        assert!(w.restore_text(text).unwrap().is_empty());
        let work = geo_kernel::expr::work_done() - before;
        let c = w.construction();
        assert_eq!(c.value(c.id("P_{1}").unwrap()), Value::Undefined);
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(1.0));
        assert_eq!(
            w.snapshot_text()
                .matches("$refreshInequalityHelpers()")
                .count(),
            1
        );
        work
    };
    let edits = "SetValue(a, 0)\nSetValue(a, 1)\n";
    let alternating =
        "SetValue(a, 0)\n$refreshInequalityHelpers()\nSetValue(a, 1)\n$refreshInequalityHelpers()\n";
    assert_eq!(
        restore(&(text.clone() + &alternating.repeat(50_000))),
        restore(&(text + &edits.repeat(50_000)))
    );
}

#[test]
fn deleting_a_reader_keeps_the_circle_from_the_intermediate_edit() {
    let mut w = Workbench::default();
    for line in [
        "O = (0, 0)",
        "r = 2",
        "k = Circle(O, r)",
        "j = Circle(O, 3)",
        "ar = Area(k)",
        "t = AreEqual(k, j)",
    ] {
        w.run_line(line).unwrap();
    }
    let r = w.construction.id("r").unwrap();
    assert!(w.set_number(r, 3.0));
    assert!(w.set_number(r, -1.0));
    assert_eq!(
        w.construction.value(w.construction.id("t").unwrap()),
        Value::Bool(true)
    );
    assert!(w.delete(w.construction.id("ar").unwrap()));
    assert_eq!(
        w.construction.value(w.construction.id("t").unwrap()),
        Value::Bool(true)
    );
}

#[test]
fn checkbox_caption_formats_the_adjacent_number_without_rounding_literal_text() {
    use geo_kernel::kernel::control::encode_text;

    let pattern = encode_text("Measure: %c / 0.333333");
    let literal = encode_text("0.333333");
    let w = Workbench::from_script(&format!(
        "$numberRounding(figures, 4)\nB1 = 7\nB2 = 1 / 3\n\
         A2 = $checkBox(true, {pattern})\nA3 = $checkBox(true, {literal})",
    ))
    .unwrap();
    let c = w.construction();
    assert_eq!(
        c.checkbox_caption(c.id("A2").unwrap()),
        "Measure: 0.3333 / 0.333333"
    );
    assert_eq!(c.checkbox_caption(c.id("A3").unwrap()), "0.333333");

    let svg = geo_kernel::svg::render(c, geo_kernel::svg::View::fit(c), 800, 600);
    assert!(svg.contains(">Measure: 0.3333 / 0.333333</text>"), "{svg}");
}

#[test]
fn checkbox_caption_substitutions_have_bounded_output() {
    let caption = "%v".repeat(5_000);
    let encoded = geo_kernel::kernel::control::encode_text(&caption);
    let w = Workbench::from_script(&format!("b = $checkBox(false, {encoded})")).unwrap();
    let c = w.construction();
    assert_eq!(c.checkbox_caption(c.id("b").unwrap()), caption);
}

#[test]
fn repeated_edit_and_undo_keeps_inequality_vertex_history() {
    let mut w = Workbench::from_script(concat!(
        "n = 2\nq(x,y) = y > x^n && x > 4 && y > 0\nP = Vertex(q)\n",
        "s = Sequence(If(IsDefined(P_{1}), x(P_{1}), 0) + k, k, 1, 256)\n",
        "a = 0\nZ = (0, 0)",
    ))
    .unwrap();
    let vertex = |w: &Workbench| {
        let c = w.construction();
        c.value(c.id("P_{1}").unwrap())
    };
    for edit in 0..500 {
        let polynomial = edit % 2 != 0;
        let n = w.construction().id("n").unwrap();
        assert!(w.set_number(n, if polynomial { 2.0 } else { 0.5 }));
        let a = w.construction().id("a").unwrap();
        assert!(w.set_number(a, 1.0));
        assert!(w.undo(), "undo after retained edit {edit}");
        let expected = if polynomial {
            Value::Point { x: 4.0, y: 16.0 }
        } else {
            Value::Undefined
        };
        assert_eq!(vertex(&w), expected, "retained edit {edit}");
    }

    assert!(w.undo());
    assert_eq!(vertex(&w), Value::Undefined);
    assert!(w.redo());
    assert_eq!(vertex(&w), Value::Point { x: 4.0, y: 16.0 });
    let z = w.construction().id("Z").unwrap();
    assert!(w.delete(z));
    let mut reopened = Workbench::default();
    assert!(reopened
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(labelled_values(&reopened), labelled_values(&w));
    let n = reopened.construction().id("n").unwrap();
    assert!(reopened.set_number(n, 0.5));
    assert_eq!(vertex(&reopened), Value::Point { x: 4.0, y: 2.0 });
}

#[test]
fn undo_redo_and_snapshot_reload_rebuild_inequality_vertex_helpers() {
    let mut w = Workbench::from_script(
        "n = 2\nq(x,y) = y > x^n && x > 4 && y > 0\nP = Vertex(q)\nZ = (0, 0)",
    )
    .unwrap();
    let n = w.construction().id("n").unwrap();
    assert!(w.set_number(n, 0.5));
    let vertex = |w: &Workbench| {
        let c = w.construction();
        c.value(c.id("P_{1}").unwrap())
    };
    assert_eq!(vertex(&w), Value::Point { x: 4.0, y: 2.0 });

    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(vertex(&restored), Value::Undefined);
    assert!(restored.delete(restored.construction().id("Z").unwrap()));
    assert_eq!(vertex(&restored), Value::Undefined);

    assert!(w.undo());
    assert_eq!(vertex(&w), Value::Point { x: 4.0, y: 16.0 });
    assert!(w.redo());
    assert_eq!(vertex(&w), Value::Undefined);
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_eq!(vertex(&w), Value::Undefined);
}

#[test]
fn a_construction_step_round_trip_keeps_the_selected_newton_vertex_helper() {
    let mut w =
        Workbench::from_script("n = 0\nq(x,y) = n*y > x^n && x > 4 && y > 0\nP = Vertex(q)")
            .unwrap();
    let n = w.construction().id("n").unwrap();
    assert!(w.set_number(n, 0.5));
    assert!(w.set_number(n, 2.0));
    let assert_undefined = |w: &Workbench| {
        let c = w.construction();
        assert_eq!(c.value(c.id("P_{1}").unwrap()), Value::Undefined);
    };
    assert_undefined(&w);

    let current = w.construction().step();
    w.run_line("SetConstructionStep(1)").unwrap();
    w.run_line(&format!("SetConstructionStep({})", current + 1))
        .unwrap();
    assert_undefined(&w);
}

#[test]
fn deleting_an_unrelated_object_keeps_regular_polygon_vertices_from_the_intermediate_edit() {
    let mut w = Workbench::from_script(
        "n = 0\nU = (0, 0)\nA = If(n > 0, U)\nB = (2, 0)\np = Polygon(A, B, 5)\nZ = (5, 5)",
    )
    .unwrap();
    let vertices = |w: &Workbench| {
        ["C", "D", "E"].map(|label| w.construction.value(w.construction.id(label).unwrap()))
    };
    let initial = vertices(&w);
    let n = w.construction.id("n").unwrap();

    assert!(w.set_number(n, 1.0));
    let defined = vertices(&w);
    for (before, after) in initial.into_iter().zip(defined) {
        assert!(matches!(after, Value::Point { .. }));
        assert_ne!(before, after);
    }

    assert!(w.set_number(n, 0.0));
    assert_eq!(vertices(&w), defined);
    let z = w.construction.id("Z").unwrap();
    assert!(w.delete(z));
    assert_eq!(vertices(&w), defined);
}

#[test]
fn redoing_an_undefined_circle_restores_it_from_the_snapshot() {
    let mut w = Workbench::default();
    for line in [
        "O = (0, 0)",
        "r = 2",
        "k = Circle(O, r)",
        "j = Circle(O, 2)",
        "t = AreEqual(k, j)",
        "ar = Area(k)",
    ] {
        w.run_line(line).unwrap();
    }
    assert!(w.set_number(w.construction.id("r").unwrap(), -1.0));
    assert_eq!(
        w.construction.value(w.construction.id("t").unwrap()),
        Value::Bool(true)
    );
    assert!(w.undo());
    assert!(w.redo());
    assert_eq!(
        w.construction.value(w.construction.id("t").unwrap()),
        Value::Bool(false)
    );
    assert!(w.delete(w.construction.id("ar").unwrap()));
    assert_eq!(
        w.construction.value(w.construction.id("t").unwrap()),
        Value::Bool(false)
    );
}

#[test]
fn undo_reloads_an_undefined_circumcircle_arc() {
    let mut w = Workbench::default();
    w.load_script(
        "n = 1\nU = (0, 0)\nA = If(n > 0, U)\nB = (1, 2)\nC = (2, 0)\n\
         a = CircumcircleArc(A, B, C)\ng = FirstAxis(a)\nh: y = 0.75\ne = AreEqual(g, h)",
    )
    .unwrap();
    let actual = |w: &Workbench, label| w.construction.value(w.construction.id(label).unwrap());
    assert_eq!(actual(&w, "e"), Value::Bool(true));
    assert!(w.set_number(w.construction.id("n").unwrap(), 0.0));
    assert_eq!(actual(&w, "e"), Value::Bool(true));
    w.run_line("P = (3, 4)").unwrap();
    assert!(w.undo());
    assert_eq!(actual(&w, "g"), Value::Undefined);
    assert_eq!(actual(&w, "e"), Value::Bool(false));
    assert!(w.redo());
    assert!(w.delete(w.construction.id("P").unwrap()));
    assert_eq!(actual(&w, "e"), Value::Bool(false));
}

#[test]
fn round2_undo_restarts_nested_transform_slots() {
    for command in ["Dilate(L, 2)", "ApplyMatrix({{2, 0}, {0, 2}}, L)"] {
        let mut w = Workbench::from_script(&format!(
            "t = 2\nA = (1, 2)\nB = (3, 5)\n\
             L = If(t > 1, {{{{A}}, {{B}}}}, If(t > 0, {{{{A}}, 4}}, {{3, 4}}))\nM = {command}"
        ))
        .unwrap();
        let t = w.construction().id("t").unwrap();
        assert!(w.set_number(t, 1.0));
        assert!(w.set_number(t, 0.0));
        assert!(w.undo());
        let c = w.construction();
        let list = c.elements(c.id("M").unwrap()).unwrap();
        let Some(geo_kernel::expr::Element::List(first)) = list.get(0) else {
            panic!("expected nested list");
        };
        assert!(matches!(
            first.get(0),
            Some(geo_kernel::expr::Element::Value(
                Kind::Point,
                Value::Point { x: 4.0, y: 8.0 }
            ))
        ));
        assert!(matches!(
            list.get(1),
            Some(geo_kernel::expr::Element::Value(
                Kind::Number,
                Value::Number(4.0)
            ))
        ));
    }
}

#[test]
fn undo_snapshot_reopens_at_the_transform_reset_budget_boundary() {
    use std::fmt::Write as _;

    let mut script = String::from("A = (1, 2)\nL = {{A}}\nM = Dilate(L, 2)\n");
    for i in 1..=1000 {
        writeln!(script, "n_{{{i}}} = {i}").unwrap();
    }
    let slots = Workbench::from_script(&script)
        .unwrap()
        .construction()
        .len();
    assert_eq!(slots * 997, 999_991);
    script.push_str(&"$resetTransformOutputs()\n".repeat(997));
    script.push_str("B = (2, 3)\n");
    let mut w = Workbench::from_script(&script).unwrap();
    assert_eq!(999_991 + w.construction().len(), 1_000_995);
    let over_budget = format!("{script}$resetTransformOutputs()\n");
    assert_eq!(
        Workbench::from_script(&over_budget).err().as_deref(),
        Some("line 2002: transform output resets exceed the replay work budget")
    );

    w.run_line("C = (3, 4)").unwrap();
    assert!(w.undo());
    assert!(w.construction().id("C").is_none());
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(labelled_values(&restored), labelled_values(&w));
    for wb in [&w, &restored] {
        use geo_kernel::expr::Element;

        let c = wb.construction();
        let list = c.elements(c.id("M").unwrap()).unwrap();
        let Some(Element::List(inner)) = list.get(0) else {
            panic!("expected nested list");
        };
        assert_eq!(list.len(), 1);
        assert_eq!(inner.len(), 1);
        assert!(matches!(
            inner.get(0),
            Some(Element::Value(Kind::Point, Value::Point { x: 2.0, y: 4.0 }))
        ));
    }
}

const PROJECTIVE_PROJECTION: &str = "A = (0, 0)\nB = (2, 1)\nC = (0, 3)\n\
    l = Line(A, B)\nm = Line(C, D)\nS = Intersect(l, m)\n";

fn projection_bits(c: &Construction) -> [u64; 2] {
    let Value::Point { x, y } = c.value(c.id("R").unwrap()) else {
        panic!("R is undefined");
    };
    [x.to_bits(), y.to_bits()]
}

#[test]
fn undo_keeps_the_intermediate_closest_circle_angle() {
    let mut w = Workbench::from_script(&format!(
        "D = (2, 4)\n{PROJECTIVE_PROJECTION}k = Circle(A, B)\nR = ClosestPoint(k, S)"
    ))
    .unwrap();
    let d = w.construction().id("D").unwrap();
    assert!(w.move_point(d, 2.0, 5.0));
    assert!(w.move_point(d, 0.0, 3.0));
    assert!(w.move_point(d, 2.0, 4.0));
    let expected = projection_bits(w.construction());
    w.run_line("J = (5, 5)").unwrap();
    assert!(w.undo());
    assert_eq!(projection_bits(w.construction()), expected);
    assert!(w.delete(w.construction().id("B").unwrap()));
    assert!(w.construction().id("R").is_none());
    assert!(w.undo());
    assert_eq!(projection_bits(w.construction()), expected);
}

#[test]
fn ggb_reload_restores_the_closest_circle_angle() {
    let mut w = Workbench::from_script(&format!(
        "D = (2, 4)\n{PROJECTIVE_PROJECTION}k = Circle(A, B)\nR = ClosestPoint(k, S)"
    ))
    .unwrap();
    let d = w.construction().id("D").unwrap();
    assert!(w.move_point(d, 2.0, 5.0));
    assert!(w.move_point(d, 2.0, 4.0));
    let expected = projection_bits(w.construction());
    let ggb = w.export_ggb(None).unwrap();
    let mut restored = Workbench::default();
    restored.load_for_export(&ggb, "projection.ggb").unwrap();
    assert_eq!(projection_bits(restored.construction()), expected);
    assert_eq!(
        projection_bits(&restored.log.rebuild().unwrap().0),
        expected
    );
}

#[test]
fn fixed_infinite_projection_coalesces_radius_edits() {
    let mut w = Workbench::from_script(&format!(
        "D = (2, 4)\n{PROJECTIVE_PROJECTION}r = 2\nk = Circle(A, r)\nR = ClosestPoint(k, S)"
    ))
    .unwrap();
    let radius = w.construction().id("r").unwrap();
    let entries = w.snapshot_text().lines().count();
    for r in [3.0_f64, 4.0, 5.0] {
        assert!(w.set_number(radius, r));
        assert_eq!(
            projection_bits(w.construction()),
            [r.to_bits(), 0.0_f64.to_bits()]
        );
    }
    assert_eq!(w.snapshot_text().lines().count(), entries + 1);
    assert_eq!(
        projection_bits(w.construction()),
        projection_bits(&w.log.rebuild().unwrap().0)
    );
}

#[test]
fn finite_projection_drag_coalesces_replay() {
    let mut w =
        Workbench::from_script("O = (0, 0)\nP = (1, 2)\nk = Circle(O, 2)\nR = ClosestPoint(k, P)")
            .unwrap();
    let point = w.construction().id("P").unwrap();
    let entries = w.snapshot_text().lines().count();
    w.begin_gesture();
    for _ in 0..128 {
        assert!(w.move_point(point, 2.0, 1.0));
        assert!(w.move_point(point, 1.0, 2.0));
    }
    assert!(w.move_point(point, 2.0, 1.0));
    w.end_gesture();
    assert_eq!(w.snapshot_text().lines().count(), entries + 1);
    let expected = projection_bits(w.construction());
    w.run_line("J = (5, 5)").unwrap();
    assert!(w.undo());
    assert_eq!(projection_bits(w.construction()), expected);
}

#[test]
fn selecting_polygon_outputs_charges_entries_and_outputs() {
    let wb = Workbench::from_script(
        "A = (0, 0)\nB = (1, 0)\nC = (0, 1)\np = Polygon(A, B, C)\nD = (2, 2)",
    )
    .unwrap();
    let c = wb.construction();
    let p = c.id("p").unwrap();
    let sides = c
        .ids()
        .filter(|&id| wb.polygon_of_side(id) == Some(p))
        .collect::<BTreeSet<_>>();
    assert_eq!(sides.len(), 3);
    let selected = sides.iter().copied().chain([p]).collect();
    assert!(wb.selected_polygon_outputs(&selected, &mut 4).is_none());
    let mut left = 5;
    assert_eq!(
        wb.selected_polygon_outputs(&selected, &mut left),
        Some(sides)
    );
    assert_eq!(left, 0);
}

#[test]
fn moved_spreadsheet_point_round_trips_through_the_archive() {
    let mut wb = Workbench::default();
    let a1 = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
    wb.edit_spreadsheet_cell(a1, "=(1,2)").unwrap();
    let id = wb.construction().id("A1").unwrap();
    assert!(wb.move_point(id, 3.0, 4.0));
    let bytes = wb.export_ggb(None).unwrap();
    wb.load_bytes(&bytes, "Spreadsheet").unwrap();
    assert_eq!(wb.spreadsheet_display(a1), "(3, 4)");
}

fn slider_sheet(w: &Workbench) -> (Option<Value>, Value, [Option<f64>; 2], Value) {
    let c = w.construction();
    (
        c.id("A1").map(|id| c.value(id)),
        c.value(c.id("B1").unwrap()),
        c.slider_bounds(c.id("B1").unwrap()),
        c.value(c.id("q").unwrap()),
    )
}

#[test]
fn a_fill_over_a_slider_survives_undo_redo_and_reopen() {
    // FillRow sets the slider's value and widens its literal interval.
    let mut w = Workbench::from_script("B1 = Slider(0,10)\nq = B1 * 2").unwrap();
    let before = (
        None,
        Value::Number(0.0),
        [Some(0.0), Some(10.0)],
        Value::Number(0.0),
    );
    let after = (
        Some(Value::Number(7.0)),
        Value::Number(50.0),
        [Some(0.0), Some(50.0)],
        Value::Number(100.0),
    );
    assert_eq!(slider_sheet(&w), before);
    w.run_line("FillRow(1,{7,50})").unwrap();
    // The command stores a step and the line another one (the recording
    // `typed-fill-row`).
    assert_eq!((w.undo_depth(), slider_sheet(&w)), ((2, 0), after));
    assert!(w.undo());
    assert_eq!(slider_sheet(&w), after);
    assert!(w.undo());
    assert_eq!(slider_sheet(&w), before);
    assert!(w.redo() && w.redo());
    assert_eq!(slider_sheet(&w), after);
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&bytes, "Spreadsheet fill over a slider")
        .unwrap();
    assert_eq!(slider_sheet(&reopened), after);
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(slider_sheet(&restored), after);
    // The sheet goes on from the reopened file.
    reopened.run_line("FillRow(1,{7,8})").unwrap();
    assert_eq!(
        slider_sheet(&reopened),
        (
            Some(Value::Number(7.0)),
            Value::Number(8.0),
            [Some(0.0), Some(50.0)],
            Value::Number(16.0)
        )
    );
}

#[test]
fn an_assignment_past_a_slider_interval_survives_undo_and_reopen() {
    let state = |w: &Workbench| {
        let c = w.construction();
        let a = c.id("a").unwrap();
        (c.value(a), c.slider_bounds(a))
    };
    // An expression endpoint clamps the value; a literal one widens, to
    // infinity for an infinite value.
    for (line, value, max) in [
        ("a = Slider(0, m)", 10.0, 10.0),
        ("a = Slider(0, 10)", 50.0, 50.0),
    ] {
        let mut w = Workbench::from_script(&format!("m = 10\n{line}")).unwrap();
        let before = state(&w);
        w.run_line("a = 50").unwrap();
        let after = (Value::Number(value), [Some(0.0), Some(max)]);
        assert_eq!(state(&w), after);
        assert!(w.undo());
        assert_eq!(state(&w), before);
        assert!(w.redo());
        assert_eq!(state(&w), after);
        let bytes = w.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "Assigned slider").unwrap();
        assert_eq!(state(&reopened), after);
    }
    for (slider, line, max) in [
        ("a = Slider(0, 10)", "a = infinity", f64::INFINITY),
        ("a = Slider(0, 10)", "a = ?", 10.0),
        ("a = Slider(0, m)", "a = ?", 10.0),
    ] {
        let mut w = Workbench::from_script(&format!("m = 10\n{slider}")).unwrap();
        w.run_line(line).unwrap();
        let after = state(&w);
        let active = max.is_finite().then_some(max);
        assert_eq!(after.1, [Some(0.0), active], "{line}");
        let c = w.construction();
        assert_eq!(
            c.slider_bound_values(c.id("a").unwrap()),
            [Some(0.), Some(max)],
            "{line}"
        );
        let bytes = w.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "Assigned slider").unwrap();
        let (value, bounds) = state(&reopened);
        // GeoNumeric.resolveMinMax runs again when a live endpoint
        // updates. With two literals the same NaN stays undefined.
        let expected = if slider == "a = Slider(0, m)" {
            assert_eq!(after.0, Value::Undefined);
            Value::Number(1.)
        } else {
            after.0
        };
        assert_eq!(value, expected, "{line} over {slider}");
        if max.is_infinite() {
            assert_eq!(bounds, [Some(0.0), None], "{line}");
        } else {
            assert_eq!(bounds, after.1, "{line}");
        }
    }
}

#[test]
fn reopening_restores_the_default_for_an_infinite_literal_slider_bound() {
    let b1 = geo_kernel::spreadsheet::Address::parse("B1").unwrap();
    let mut wb = Workbench::from_script("B1 = Slider(0, 10)").unwrap();
    wb.run_line("B1 = infinity").unwrap();
    let b1_id = wb.construction().spreadsheet_cell(b1).unwrap();
    assert!(wb.set_number(b1_id, 4.0));
    let slider = wb.construction().spreadsheet_cell(b1).unwrap();
    assert_eq!(
        wb.construction().slider_literal_bounds(slider),
        [Some(0.0), Some(f64::INFINITY)]
    );

    let bytes = wb.export_ggb(None).unwrap();
    wb.load_bytes(&bytes, "Infinite slider bound").unwrap();
    let c = wb.construction();
    let slider = c.spreadsheet_cell(b1).unwrap();
    assert_eq!(c.value(slider), Value::Number(4.0));
    assert_eq!(c.slider_interval(slider), Some((0.0, 5.0)));
}

#[test]
fn cells_from_a_loaded_fill_can_be_copied_and_cleared_individually() {
    let a2 = geo_kernel::spreadsheet::Address::parse("A2").unwrap();
    let mut source = Workbench::from_script("FillRow(2, {3, 5})\nq = A2 + 2").unwrap();
    let mut clip = source
        .copy_objects(&["A2".into(), "q".into()])
        .unwrap()
        .unwrap();
    let mut pasted = Workbench::default();
    pasted.paste_objects(&mut clip).unwrap();
    assert_eq!(pasted.spreadsheet_display(a2), "3");
    assert!(pasted.construction().id("B2").is_none());
    pasted.edit_spreadsheet_cell(a2, "7").unwrap();
    let bytes = pasted.export_ggb(None).unwrap();
    pasted.load_bytes(&bytes, "Copied filled cells").unwrap();
    let c = pasted.construction();
    assert_eq!(c.value(c.id("q").unwrap()), Value::Number(9.0));

    source.delete_cells(a2, a2, false).unwrap();
    assert!(source.construction().spreadsheet_cell(a2).is_none());
    assert!(source.construction().id("q").is_none());
    assert_eq!(
        source.spreadsheet_display(geo_kernel::spreadsheet::Address::parse("B2").unwrap()),
        "5"
    );
    assert!(source.undo());
    assert_eq!(source.spreadsheet_display(a2), "3");
}

#[test]
fn clearing_one_cell_from_a_legacy_labelled_fill_keeps_its_neighbours() {
    let mut wb = Workbench::default();
    let rejected = wb
        .restore_text(
            "# geokernel snapshot 1\n\
         r = FillRow(2, {3, 5}) # labels: A2, B2, r\n\
         q = A2 + 2\n",
        )
        .unwrap();
    assert!(rejected.is_empty(), "{rejected:?}");
    let a2 = geo_kernel::spreadsheet::Address::parse("A2").unwrap();
    let b2 = geo_kernel::spreadsheet::Address::parse("B2").unwrap();
    assert_eq!(wb.spreadsheet_display(a2), "3");
    wb.delete_cells(a2, a2, false).unwrap();
    let check = |wb: &Workbench| {
        assert_eq!(wb.spreadsheet_display(a2), "");
        assert_eq!(wb.spreadsheet_display(b2), "5");
        let c = wb.construction();
        assert!(c.id("q").is_none());
        assert!(c.id("r").is_some());
    };
    check(&wb);
    assert!(wb.undo());
    assert_eq!(wb.spreadsheet_display(a2), "3");
    assert!(wb.redo());
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "legacy-fill.ggb")
        .unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    check(&reopened);
}

#[test]
fn a_fill_that_replaces_a_slider_survives_undo_redo_and_reopen() {
    // FillCells removes the destination with its dependents
    // (`removePossibleGeo`): the reopened file has no slider and no `q`.
    let mut w = Workbench::from_script("B1 = Slider(0,10)\nq = B1 * 2").unwrap();
    w.run_line("FillCells(A1:B1, 3)").unwrap();
    let c = w.construction();
    assert_eq!(c.value(c.id("A1").unwrap()), Value::Number(3.0));
    assert_eq!(c.value(c.id("B1").unwrap()), Value::Number(3.0));
    assert!(!c.has_slider_bounds(c.id("B1").unwrap()));
    assert_eq!(c.id("q"), None);
    assert!(w.undo());
    assert_eq!(
        slider_sheet(&w),
        (
            None,
            Value::Number(0.0),
            [Some(0.0), Some(10.0)],
            Value::Number(0.0)
        )
    );
    assert!(w.redo());
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&bytes, "Spreadsheet fill over a slider")
        .unwrap();
    let c = reopened.construction();
    let b1 = c.id("B1").unwrap();
    assert_eq!(c.value(b1), Value::Number(3.0));
    assert!(!c.has_slider_bounds(b1));
    assert_eq!(c.id("q"), None);
}

#[test]
fn filling_an_occupied_cell_keeps_all_the_intersection_outputs() {
    let wb = Workbench::from_script("O = (0, 0)\ng: y = 0\nc = Circle(O, 2)\nB1 = 7\nq = B1 + 1")
        .unwrap();
    let mut app = crate::app::App::new(wb, None);
    app.set_input_draft("FillCells(B1:B1, Intersect(g, c))".into());
    app.submit_input();
    assert_eq!(app.input_error, None);

    let check = |wb: &Workbench| {
        let c = wb.construction();
        let b1 = c.id("B1").unwrap();
        let c1 = c.id("C1").unwrap();
        assert_eq!(c.output_owner(c1), Some(b1));
        assert_eq!(c.id("q"), None);
        let mut xs = [b1, c1].map(|id| match c.value(id) {
            Value::Point { x, y } => {
                assert_eq!(y, 0.0);
                x
            }
            other => panic!("expected an intersection point, got {other:?}"),
        });
        xs.sort_by(f64::total_cmp);
        assert_eq!(xs, [-2.0, 2.0]);
    };
    check(&app.wb);
    assert!(app.wb.undo());
    let c = app.wb.construction();
    assert_eq!(c.value(c.id("B1").unwrap()), Value::Number(7.0));
    assert_eq!(c.value(c.id("q").unwrap()), Value::Number(8.0));
    assert_eq!(c.id("C1"), None);
    assert!(app.wb.redo());
    check(&app.wb);
    check(&Workbench::from_script(&app.wb.snapshot_text()).unwrap());

    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&app.wb.export_ggb(None).unwrap(), "fill-intersections.ggb")
        .unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    check(&reopened);
}

#[test]
fn a_labelled_fill_survives_undo_redo_and_reopen() {
    // The label names no object (`CmdFillRow` returns its list unlabelled);
    // the cells keep what the fill wrote.
    let mut w = Workbench::default();
    let a1 = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
    let b1 = geo_kernel::spreadsheet::Address::parse("B1").unwrap();
    let result = |w: &Workbench| {
        w.construction().id("r").map(|id| {
            let c = w.construction();
            c.elements(id)
                .unwrap()
                .iter()
                .map(|element| match element {
                    geo_kernel::expr::Element::Text(text) => text.to_owned(),
                    geo_kernel::expr::Element::Value(_, Value::Number(value)) => value.to_string(),
                    _ => "?".to_owned(),
                })
                .collect::<Vec<_>>()
        })
    };
    let cells = |w: &Workbench| {
        (
            w.spreadsheet_display(a1),
            w.spreadsheet_display(b1),
            result(w),
        )
    };
    let after = ("text".to_owned(), "9".to_owned(), None);
    w.edit_spreadsheet_cell(a1, "3").unwrap();
    w.run_line(r#"r = FillRow(1,{"text",A1^2})"#).unwrap();
    assert_eq!(cells(&w), after);
    // the step of the line and that of the command
    assert!(w.undo());
    assert_eq!(cells(&w), after);
    assert!(w.undo());
    assert_eq!(cells(&w), ("3".to_owned(), String::new(), None));
    assert!(w.redo() && w.redo());
    assert_eq!(cells(&w), after);
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&bytes, "Labelled spreadsheet fill")
        .unwrap();
    assert_eq!(cells(&reopened), after);
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(cells(&restored), after);
    // A cell the list came from may still change its kind.
    reopened.run_line("A1 = 7").unwrap();
    assert_eq!(reopened.spreadsheet_display(a1), "7");
    assert_eq!(result(&reopened), after.2);
}

#[test]
fn label_tool_changes_only_label_visibility_and_replays_it() {
    let mut wb = Workbench::from_script("A = (1, 2)").unwrap();
    let a = wb.construction().id("A").unwrap();
    assert!(wb.construction().drawing_style(a).show_label);
    wb.toggle_label(a);
    assert!(!wb.construction().drawing_style(a).show_label);
    assert!(wb.is_visible(a));
    assert!(wb.undo());
    assert!(wb.construction().drawing_style(a).show_label);
    assert!(wb.redo());
    assert!(!wb.construction().drawing_style(a).show_label);
}

#[test]
fn image_tool_rejects_excessive_raster_dimensions_without_creating_anchors() {
    let mut wb = Workbench::from_script("").unwrap();
    let request = crate::editor::ImageRequest {
        corners: Vec::new(),
        at: (0.0, 0.0),
        scale: 50.0,
        yscale: 50.0,
        xmax: 10.0,
        ymax: 10.0,
    };
    // A PNG declares a canvas 8192 by 8192 in IHDR, before any pixel data.
    let mut png =
        include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png").to_vec();
    png[16..20].copy_from_slice(&8192_u32.to_be_bytes());
    png[20..24].copy_from_slice(&8192_u32.to_be_bytes());
    let error = wb.insert_image(&request, png).unwrap_err();
    assert!(error.contains("limit"), "{error}");
    assert!(wb.construction().is_empty());
    assert_eq!(wb.undo_depth(), (0, 0));
}

#[test]
fn a_label_tool_click_joins_the_next_step() {
    let mut wb = Workbench::from_script("A = (2, 1)").unwrap();
    let a = wb.construction().id("A").unwrap();
    let state = |wb: &Workbench| {
        let c = wb.construction();
        (
            c.drawing_style(c.id("A").unwrap()).show_label,
            wb.cas_rows().len(),
            match c.value(c.id("A").unwrap()) {
                Value::Point { x, y } => (x, y),
                value => panic!("A: {value:?}"),
            },
        )
    };

    // `tool_label_then_cas_undo`: one undo after the CAS submission restores
    // the label and removes the row.
    wb.toggle_label_in_mode(a);
    assert!(wb.submit_cas(0, "1 + 2"));
    wb.finish_style_edits();
    assert!(wb.undo());
    assert_eq!(state(&wb), (true, 0, (2.0, 1.0)));
    assert!(!wb.undo());
    assert!(wb.redo());
    assert_eq!(state(&wb), (false, 1, (2.0, 1.0)));
    assert!(!wb.redo());

    wb.toggle_label_in_mode(a);
    assert!(wb.delete_cas(0));
    assert!(wb.undo());
    assert_eq!(state(&wb), (false, 1, (2.0, 1.0)));

    wb.toggle_label_in_mode(a);
    assert!(wb.move_point(a, 3.0, 4.0));
    assert!(wb.undo());
    assert_eq!(state(&wb), (false, 1, (2.0, 1.0)));
}

#[test]
fn round_one_copied_color_survives_opening_the_export() {
    let mut wb = Workbench::from_script(
        "A = (2, 1)\nB = (4, 1)\n$drawingStyle(_41, 2, false, 7, rgb285aa0)",
    )
    .unwrap();
    let c = wb.construction();
    wb.copy_visual_style(c.id("A").unwrap(), c.id("B").unwrap());
    let file = wb.export_ggb(None).unwrap();
    let mut restored = Workbench::default();
    restored.load_bytes(&file, "copied color").unwrap();
    let c = restored.construction();
    assert_eq!(
        restored.palette().color(c.id("B").unwrap()),
        crate::geom::Rgba::from_rgb(40, 90, 160)
    );
}

#[test]
fn round_one_image_insertion_reserves_archive_entries() {
    let bytes = include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    let mut wb = Workbench::default();
    let asset = std::sync::Arc::new(
        geo_kernel::kernel::image::RasterAsset::decode(bytes.to_vec()).unwrap(),
    );
    for i in 0..4094 {
        wb.construction
            .register_image_asset(format!("asset{i}").into(), asset.clone())
            .unwrap();
    }
    let request = crate::editor::ImageRequest {
        corners: Vec::new(),
        at: (0.0, 0.0),
        scale: 50.0,
        yscale: 50.0,
        xmax: 8.0,
        ymax: 6.0,
    };
    assert!(wb.insert_image(&request, bytes.to_vec()).is_err());
    assert!(wb.construction().is_empty());
    assert_eq!(wb.undo_depth().0, 0);
}

#[test]
fn the_label_tool_toggles_the_saved_label_flag_of_an_image() {
    // `showHideLabel` flips the flag of any top hit but an axis; an image
    // draws no label, and its flag is saved.
    let bytes = include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    let mut wb = Workbench::default();
    let request = crate::editor::ImageRequest {
        corners: Vec::new(),
        at: (0.0, 0.0),
        scale: 50.0,
        yscale: 50.0,
        xmax: 8.0,
        ymax: 6.0,
    };
    wb.insert_image(&request, bytes.to_vec()).unwrap();
    let image = wb.construction().images().next().unwrap().0;
    let shown = wb.construction().drawing_style(image).show_label;
    let depth = wb.undo_depth().0;
    wb.toggle_label_in_mode(image);
    wb.finish_style_edits();
    assert_eq!(wb.construction().drawing_style(image).show_label, !shown);
    assert_eq!(wb.undo_depth().0, depth + 1);
    let label = wb.construction().label(image).to_owned();
    let saved = wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&saved, "archive").unwrap();
    let id = reopened.construction().id(&label).unwrap();
    assert_eq!(reopened.construction().drawing_style(id).show_label, !shown);
    assert!(wb.undo());
    assert_eq!(wb.construction().drawing_style(image).show_label, shown);
}

#[test]
fn round_one_point_label_visibility_reaches_svg() {
    let mut wb = Workbench::from_script("A = (2, 1)").unwrap();
    let view = geo_kernel::svg::View {
        xmin: 0.0,
        xmax: 4.0,
        ymin: 0.0,
        ymax: 2.0,
    };
    let visible = geo_kernel::svg::render(wb.construction(), view, 400, 200);
    assert!(visible.contains(">A</text>"));
    wb.toggle_label(wb.construction().id("A").unwrap());
    let hidden = geo_kernel::svg::render(wb.construction(), view, 400, 200);
    assert!(!hidden.contains(">A</text>"));
    assert!(hidden.contains("<circle"));
}

#[test]
fn round_one_label_tool_toggles_the_stored_flag_on_text() {
    let mut wb = Workbench::from_script("A = (2, 1)\nt = \"Canvas text\"").unwrap();
    let t = wb.construction().id("t").unwrap();
    let was_shown = wb.construction().drawing_style(t).show_label;
    wb.toggle_label(t);
    assert_ne!(wb.construction().drawing_style(t).show_label, was_shown);
}

#[test]
fn round_one_rotation_dependency_search_is_bounded() {
    use std::fmt::Write as _;
    let mut script = String::from("A = (0, 0)\nB = (1, 0)\nC = (0, 1)\n");
    for i in 0..2050 {
        writeln!(script, "M_{{{i}}} = Midpoint(A, B)").unwrap();
    }
    let wb = Workbench::from_script(&script).unwrap();
    let c = wb.construction();
    let c_id = c.id("C").unwrap();
    assert!(
        crate::interact::Drag::rotation(c, c.id("A").unwrap(), c_id, (0.0, 1.0), (0.0, 0.0))
            .is_none()
    );
}

#[test]
fn image_dimension_limit_applies_below_the_raster_memory_limit() {
    let mut png =
        include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png").to_vec();
    // A 4097-by-1 image only needs about 16 KiB of pixels.
    png[16..20].copy_from_slice(&4097_u32.to_be_bytes());
    let error = geo_kernel::kernel::image::RasterAsset::decode(png).unwrap_err();
    assert_eq!(error, "image dimensions exceed the limit");
}

#[test]
fn the_kept_corner_of_an_undefined_text_survives_replay_until_a_reload() {
    let mut w = Workbench::from_script(concat!(
        "n = 1\nA = (sqrt(n), 0)\nt = Text(\"hi\", A)\nP = Corner(t, 1)\n",
        "B = (0, n)\ns = \"fixed\"\n$textProperties(s, -, -, -, -, -, screen, 5, 5)\n",
        "Q = Corner(s, 1)\na = 0",
    ))
    .unwrap();
    let corner = |w: &Workbench| {
        let c = w.construction();
        match c.value(c.id("P").unwrap()) {
            Value::Point { x, y } => Some((x, y)),
            _ => None,
        }
    };
    let set = |w: &mut Workbench, label: &str, v: f64| {
        let id = w.construction().id(label).unwrap();
        assert!(w.set_number(id, v));
    };
    let markers = |text: &str| text.matches("$resetTextBoxes()").count();
    set(&mut w, "n", 4.0);
    let kept = corner(&w);
    assert!(kept.is_some());
    for i in 1..100 {
        set(&mut w, "n", -f64::from(i));
        assert_eq!(corner(&w), kept);
    }
    let text = w.snapshot_text();
    assert!(text.matches("SetValue(n").count() <= 3, "{text}");
    assert_eq!(markers(&text), 0);
    let strict = Workbench::from_script(&text).unwrap();
    assert_eq!(corner(&strict), kept);

    // a reload draws the text anew
    let mut reopened = Workbench::default();
    assert!(reopened.restore_text(&text).unwrap().is_empty());
    let empty = corner(&reopened);
    assert!(empty.is_some() && empty != kept);
    let saved = reopened.snapshot_text();
    assert_eq!(markers(&saved), 1);
    for _ in 0..2 {
        assert!(reopened.restore_text(&saved).unwrap().is_empty());
        assert_eq!(reopened.snapshot_text(), saved);
        assert_eq!(corner(&reopened), empty);
    }

    // an undo reloads the construction
    for _ in 0..3 {
        set(&mut w, "a", 1.0);
        assert!(w.undo());
        assert_eq!(corner(&w), empty);
        assert!(w.redo());
        assert_eq!(corner(&w), empty);
        assert_eq!(markers(&w.snapshot_text()), 1);
        assert!(w.undo());
    }
    set(&mut w, "n", 4.0);
    assert_eq!(corner(&w), kept);
}

/// The image of an implicit curve under a literal factor or angle keeps the
/// line as typed, not the hidden object the literal argument resolved to:
/// the document saves and the reopened file rebuilds the image.
#[test]
fn implicit_curve_images_with_literal_arguments_save_as_typed() {
    for line in ["Dilate(m, 2)", "Rotate(m, 90°)", "Rotate(m, 90°, A)"] {
        let mut w = Workbench::from_script("A = (1, 2)\nm: x^3 + y^3 = 2").unwrap();
        w.run_line(&format!("d = {line}")).unwrap();
        let c = w.construction();
        let d = c.id("d").unwrap();
        assert_eq!(c.kind(d), geo_kernel::Kind::ImplicitCurve, "{line}");
        assert_eq!(c.construction_source(d), Some(line));
        let value = format!("{:?}", c.value(d));
        let bytes = w.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "archive").unwrap();
        let c = reopened.construction();
        let d = c.id("d").unwrap();
        assert_eq!(c.kind(d), geo_kernel::Kind::ImplicitCurve, "{line}");
        assert_eq!(c.construction_source(d), Some(line));
        assert_eq!(format!("{:?}", c.value(d)), value, "{line}");
    }
}

/// `GeoElement` references: the caption text, the start point and the
/// animation step of the properties window follow a rename of the object
/// they name, live and after saving and reopening.
#[test]
fn a_rename_keeps_the_window_references_to_the_object() {
    use crate::properties::Field;
    let mut w = Workbench::default();
    for line in [
        "A = (1, 1)",
        "T = \"hi\"",
        "v = Vector((1, 2))",
        "a = 0.25",
        "c = Circle((0, 0), 1)",
        "P = Point(c)",
    ] {
        w.run_line(line).unwrap();
    }
    let edits = [
        ("A", Field::DynamicCaption, "T"),
        ("v", Field::StartPoint, "A"),
        ("P", Field::AnimationStep, "a"),
    ];
    for (label, field, raw) in edits {
        w.edit_property(&[label.into()], field, raw, None).unwrap();
    }
    for (from, to) in [("T", "memo"), ("A", "Q"), ("a", "b")] {
        w.rename_object(from, to).unwrap();
    }
    let expected = [
        ("Q", Field::DynamicCaption, "memo"),
        ("v", Field::StartPoint, "Q"),
        ("P", Field::AnimationStep, "b"),
    ];
    let mut native = Workbench::default();
    assert!(native.restore_text(&w.snapshot_text()).unwrap().is_empty());
    let mut archive = Workbench::default();
    archive
        .load_bytes(&w.export_ggb(None).unwrap(), "renamed references")
        .unwrap();
    for (name, document) in [("live", &w), ("snapshot", &native), ("archive", &archive)] {
        for (label, field, value) in expected {
            let id = document.construction().id(label).unwrap();
            assert_eq!(
                document.property_value(id, field),
                value,
                "{name} {label} {field:?}"
            );
        }
    }
}

/// A drag that keeps no step of its own leaves a change before it that
/// stored no checkpoint waiting for the next step.
#[test]
fn a_dropped_drag_step_keeps_the_unstored_change_before_it() {
    let mut wb = Workbench::from_script("A = (1, 1)\nB = (2, 2)").unwrap();
    let [a, b] = ["A", "B"].map(|label| wb.construction().id(label).unwrap());
    wb.without_checkpoint(|w| w.move_point(a, 5.0, 5.0));
    wb.begin_gesture();
    assert!(wb.move_point(b, 3.0, 3.0));
    wb.end_gesture_without_step();
    assert_eq!(wb.undo_depth().0, 0);
    wb.run_line("C = (0, 0)").unwrap();
    assert!(wb.undo());
    let c = wb.construction();
    assert_eq!(c.value(a), Value::Point { x: 1.0, y: 1.0 });
    assert_eq!(c.value(b), Value::Point { x: 2.0, y: 2.0 });
    assert!(c.id("C").is_none());
}

#[test]
fn the_distances_of_the_grid_are_set_together() {
    use crate::options::Opt;
    let mut w = Workbench::from_script("A = (1, 1)").unwrap();
    w.set_option(Opt::GridX, "2").unwrap();
    assert_eq!(w.option_value(Opt::GridX), "2");
    // the other takes what the grid shows at 50 pixels a unit
    assert_eq!(w.option_value(Opt::GridY), "1");
    w.set_option(Opt::GridY, "3").unwrap();
    assert_eq!(w.option_value(Opt::GridX), "2");
    w.set_option(Opt::GridX, "").unwrap();
    assert_eq!(w.option_value(Opt::GridY), "", "both automatic");
}

#[test]
fn typed_cells_that_depend_on_their_old_value_replay_the_same() {
    use geo_kernel::spreadsheet::Address;
    let at = |label: &str| Address::parse(label).unwrap();
    let mut w = Workbench::default();
    for (cell, input) in [
        // a text keeps an input that does not read (`updateOldValue`)
        ("A1", "hello"),
        ("A1", "=1+"),
        // a free point given a number stays a point
        ("A2", "(1, 1)"),
        ("A2", "5"),
        // a free number that reads itself takes the new value
        ("A3", "2"),
        ("A3", "=A3+1"),
        // a cell with a dependent keeps a failed input out
        ("A4", "2"),
        ("B4", "=A4*10"),
        ("A4", "=1+"),
    ] {
        let _ = w.edit_spreadsheet_cell(at(cell), input);
    }
    let cells =
        |w: &Workbench| ["A1", "A2", "A3", "A4", "B4"].map(|cell| w.spreadsheet_display(at(cell)));
    let typed = ["=1+", "(5, 0)", "3", "2", "20"].map(String::from);
    assert_eq!(cells(&w), typed);
    assert!(w.undo());
    assert!(w.redo());
    assert_eq!(cells(&w), typed);
    // a rename replays the journal
    w.run_line("q = 1").unwrap();
    w.rename_object("q", "r").unwrap();
    assert_eq!(cells(&w), typed);
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&w.export_ggb(None).unwrap(), "Typed cells")
        .unwrap();
    assert_eq!(cells(&reopened), typed);
}

#[test]
fn a_fixed_cell_function_can_be_filled_and_becomes_deletable_when_unlocked() {
    use crate::properties::Field;
    use crate::spreadsheet::Selection;
    use geo_kernel::spreadsheet::Address;

    let [a1, a2] = ["A1", "A2"].map(|cell| Address::parse(cell).unwrap());
    let mut wb = Workbench::from_script("A1 = x^2\nA2 = x + 1").unwrap();
    let function = wb.construction().spreadsheet_cell(a2).unwrap();
    assert!(wb.is_fixed(function));
    wb.fill_cells(Selection::cells(a1, a1), (a2, a2)).unwrap();
    let function = wb.construction().spreadsheet_cell(a2).unwrap();
    assert_eq!(wb.construction().function_value(function, 3.0), Some(9.0));
    wb.delete_cells(a2, a2, false).unwrap();
    assert!(wb.construction().spreadsheet_cell(a2).is_some());

    wb.edit_property(&[a2.label()], Field::Fixed, "false", None)
        .unwrap();
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "unlocked.ggb")
        .unwrap();
    reopened.delete_cells(a2, a2, false).unwrap();
    assert!(reopened.construction().spreadsheet_cell(a2).is_none());
    assert!(reopened.undo());
    assert!(reopened.construction().spreadsheet_cell(a2).is_some());
}

#[test]
fn turned_independent_objects_survive_the_journal_and_a_saved_file() {
    let mut w =
        Workbench::from_script("A = (0, 0)\nf: y = 1\nc: x^2 / 4 + y^2 = 1\nu = (2, 1)\n").unwrap();
    for label in ["f", "c"] {
        let id = w.construction().id(label).unwrap();
        let mut style = w.construction().appearance(id).clone();
        style.fixed = Some(false);
        let property = Property::Appearance {
            label: label.into(),
            style: Box::new(style),
        };
        property.apply(&mut w.construction).unwrap();
        w.log.record_saved_property(property);
    }
    let ids = ["f", "c", "u"].map(|label| w.construction().id(label).unwrap());
    for id in ids {
        assert!(w.rotate(id, (1.0, 0.5), 0.3));
    }
    let values = |w: &Workbench| {
        ["f", "c", "u"].map(|label| {
            let c = w.construction();
            let id = c.id(label).unwrap();
            let numbers = match c.value(id) {
                Value::Line { a, b, c } => vec![a, b, c],
                Value::Vector { x, y } => vec![x, y],
                _ => c.conic(id).unwrap().matrix.to_vec(),
            };
            let norm = numbers.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
            numbers.into_iter().map(|v| v / norm).collect::<Vec<_>>()
        })
    };
    let turned = values(&w);
    // the line turns about (1, 0.5): its normal turns by 0.3
    let (sin, cos) = 0.3_f64.sin_cos();
    assert!((turned[0][0] / turned[0][1] - (-sin / cos)).abs() < 1e-12);
    let reopened = Workbench::from_script(&w.snapshot_text()).unwrap();
    assert_eq!(values(&reopened), turned);
    let bytes = w.export_ggb(None).unwrap();
    let mut loaded = Workbench::default();
    loaded.load_bytes(&bytes, "turned.ggb").unwrap();
    assert_eq!(loaded.file_import_losses, (0, 0));
    for (got, want) in values(&loaded).iter().zip(&turned) {
        assert!(
            got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9),
            "{got:?} {want:?}"
        );
    }
}

#[test]
fn a_turned_image_placed_by_coordinates_survives_the_journal_and_a_saved_file() {
    use geo_kernel::kernel::image::{encode_png, ImageCorner, ImagePlacement, ImageStyle};
    let mut w = Workbench::default();
    let bytes = encode_png(2, 1, &[1, 2, 3, 4, 5, 6]).unwrap();
    let name: std::sync::Arc<str> = "pic1".into();
    let asset = w
        .construction
        .decode_image_asset(name.clone(), bytes)
        .unwrap()
        .unwrap();
    w.log
        .record_saved_property(Property::ImageAsset { name, asset });
    let placement = ImagePlacement::World {
        corners: [
            Some(ImageCorner::Coordinates([1.0, 1.0])),
            Some(ImageCorner::Coordinates([3.0, 1.0])),
            None,
        ],
        centered: false,
        screen_coords: false,
    };
    let definition =
        geo_kernel::script::image::definition("pic1", placement, ImageStyle::default());
    w.run_line(&format!("pic1 = {definition}")).unwrap();
    // an image whose corner is a named point keeps its place
    w.run_line("P = (5, 5)").unwrap();
    let pinned = ImagePlacement::World {
        corners: [Some(ImageCorner::Point("P")), None, None],
        centered: false,
        screen_coords: false,
    };
    let pinned = geo_kernel::script::image::definition("pic1", pinned, ImageStyle::default());
    w.run_line(&format!("pic2 = {pinned}")).unwrap();
    let c = w.construction();
    let pic2 = c.id("pic2").unwrap();
    assert!(!crate::interact::turns_itself(c, pic2));
    let id = c.id("pic1").unwrap();
    assert!(crate::interact::turns_itself(c, id));
    assert!(w.rotate(id, (1.0, 1.0), std::f64::consts::FRAC_PI_2));
    let corners = |w: &Workbench| {
        let c = w.construction();
        c.image_corners(c.id("pic1").unwrap()).unwrap()
    };
    let turned = corners(&w);
    // `GeoImage.rotate`: the first, second and fourth corners turn about
    // (1, 1); the fourth was (1, 2) by the image's aspect
    for (got, want) in turned.iter().zip([[1.0, 1.0], [1.0, 3.0], [0.0, 1.0]]) {
        assert!(
            (got[0] - want[0]).abs() < 1e-12 && (got[1] - want[1]).abs() < 1e-12,
            "{turned:?}"
        );
    }
    let reopened = Workbench::from_script(&w.snapshot_text()).unwrap();
    assert_eq!(corners(&reopened), turned);
    let bytes = w.export_ggb(None).unwrap();
    let mut loaded = Workbench::default();
    loaded.load_bytes(&bytes, "turned.ggb").unwrap();
    assert_eq!(loaded.file_import_losses, (0, 0));
    for (got, want) in corners(&loaded).iter().zip(&turned) {
        assert!(
            (got[0] - want[0]).abs() < 1e-9 && (got[1] - want[1]).abs() < 1e-9,
            "{got:?} {want:?}"
        );
    }
}

#[test]
fn sides_of_a_polygon_name_their_vertices_and_the_polygon() {
    let mut w = Workbench::from_script("A = (1, -1)\nt1 = Polygon(A, (2,-2), (1,-2))\n").unwrap();
    let rows: Vec<_> = w.rows().iter().map(|r| r.head.clone()).collect();
    assert_eq!(
        rows[2..],
        [
            "f = Segment(A, (2,-2), t1)",
            "a = Segment((2,-2), (1,-2), t1)",
            "g = Segment((1,-2), A, t1)",
        ],
        "{rows:?}"
    );
    assert_eq!(
        w.shown_definition("a").as_deref(),
        Some("Segment((2,-2), (1,-2), t1)")
    );
    assert_eq!(
        w.shown_definition("t1").as_deref(),
        Some("Polygon(A, (2,-2), (1,-2))")
    );
}

#[test]
fn the_description_style_names_what_made_an_object_in_words() {
    // `AlgebraViewCellRenderer`, DESCRIPTION: `addLabelText(getDefinitionDescription)`
    let mut w =
        Workbench::from_script("A = (0, 0)\nB = (4, 0)\nf = Segment(A, B)\nM = Midpoint(A, B)")
            .unwrap();
    w.set_option(crate::options::Opt::AlgebraStyle, "1")
        .unwrap();
    let head = |w: &mut Workbench, label: &str| {
        let row = w.rows().iter().find(|row| row.label == label).unwrap();
        (row.head.clone(), row.value.clone())
    };
    let c = w.construction();
    let f = c.id("f").unwrap();
    let words = crate::tooltip::made_by(c, w.definition("f").unwrap());
    assert_eq!(head(&mut w, "f"), (format!("f = {words}"), None));
    assert!(!words.contains("Segment("), "{words}");
    // a free point keeps its value
    assert_eq!(head(&mut w, "A").0, "A = (0, 0)");
    // the definition style again
    w.set_option(crate::options::Opt::AlgebraStyle, "2")
        .unwrap();
    assert_eq!(head(&mut w, "f").0, "f = Segment(A, B)");
    let _ = f;
}

#[test]
fn a_sorted_algebra_view_has_group_headings_that_collapse() {
    // `AlgebraViewD`: the children of the root, `<collapsed val="…"/>`
    let mut w = Workbench::from_script("A = (0, 0)\nB = (4, 0)\nf = Segment(A, B)").unwrap();
    let headings = |w: &mut Workbench| {
        w.refresh_rows();
        let rows: Vec<_> = w.shown_rows().cloned().collect();
        rows.iter()
            .map(|row| w.row_group(row).map(|group| group.title().into_owned()))
            .collect::<Vec<_>>()
    };
    // the construction order has none
    assert_eq!(headings(&mut w), [None, None, None]);
    w.set_option(crate::options::Opt::AlgebraSort, "0").unwrap();
    let free = Some("Obiekty swobodne".to_owned());
    let dependent = Some("Obiekty zależne".to_owned());
    assert_eq!(headings(&mut w), [free.clone(), free, dependent]);
    w.set_option(crate::options::Opt::AlgebraSort, "1").unwrap();
    // the groups in the order of their names
    let segment = Some("Odcinek".to_owned());
    let point = Some("Punkt".to_owned());
    assert_eq!(headings(&mut w), [segment, point.clone(), point]);
    w.toggle_group(1);
    w.toggle_group(0);
    assert_eq!(w.collapsed_groups(), [0, 1]);
    w.toggle_group(0);
    assert_eq!(w.collapsed_groups(), [1]);
    assert_eq!(
        w.options().get(
            geo_import::options::Section::Algebra,
            "collapsed",
            None,
            "val"
        ),
        Some("1")
    );
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&w.export_ggb(None).unwrap(), "Groups.ggb")
        .unwrap();
    assert_eq!(reopened.collapsed_groups(), [1]);
    assert_eq!(headings(&mut reopened), headings(&mut w));
}

#[test]
fn deleting_the_first_list_point_keeps_the_later_ones() {
    // AlgoPointsFromList.remove: the command keeps its other outputs
    let src = "m = 1\nl = If(m == 1, {{1, 2}}, {{1, 2}, {3, 4}})\nP = Point(l)";
    let mut w = Workbench::from_script(src).unwrap();
    let m = w.construction().id("m").unwrap();
    w.set_number(m, 2.0);
    let p = w.construction().id("P").unwrap();
    assert!(w.delete(p));
    let a = vec![
        "A = Point { x: 3.0, y: 4.0 }",
        "l = List { len: 2 }",
        "m = Number(2.0)",
    ];
    assert_eq!(labelled_values(&w), a);
    let text = w.snapshot_text();
    let mut restored = Workbench::default();
    assert_eq!(restored.restore_text(&text).unwrap(), vec![]);
    assert_eq!(labelled_values(&restored), a);
    // the label is free again, and undo brings the point back
    w.run_line("P = (5, 6)").unwrap();
    assert!(w.undo() && w.undo());
    assert!(labelled_values(&w).contains(&"P = Point { x: 1.0, y: 2.0 }".to_owned()));
}

#[test]
fn a_point_on_a_list_of_paths_follows_its_element() {
    // GeoList as a path: the parameter names the element and its own
    // parameter, and an undefined element leaves it as it was
    let src = "n = 1\nU = (-2, 0)\nA = If(n > 0, U)\nB = (0, 2)\nC = (2, 0)\n\
               paths = {CircumcircleArc(A, B, C)}\nP = Point(paths)";
    let mut w = Workbench::from_script(src).unwrap();
    let n = w.construction().id("n").unwrap();
    let p = w.construction().id("P").unwrap();
    let end = Value::Point { x: 2.0, y: 0.0 };
    assert_eq!(w.construction().value(p), end);
    w.set_number(n, 0.0);
    assert_eq!(w.construction().value(p), Value::Undefined);
    w.set_number(n, 1.0);
    assert_eq!(w.construction().value(p), end);

    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "paths.ggb").unwrap();
    let n = reopened.construction().id("n").unwrap();
    let p = reopened.construction().id("P").unwrap();
    for (enabled, expected) in [(0.0, Value::Undefined), (1.0, end)] {
        reopened.set_number(n, enabled);
        assert_eq!(reopened.construction().value(p), expected);
    }
}
#[test]
fn an_empty_polygon_clip_reopens_with_its_unnamed_edge() {
    let wb = Workbench::from_script(concat!(
        "A = (0, 0)\nB = (2, 0)\nC = (0, 2)\np = Polygon(A, B, C)\n",
        "D = (4, 4)\nE = (5, 4)\nF = (4, 5)\nq = Polygon(D, E, F)\n",
        "r = IntersectPath(p, q)"
    ))
    .unwrap();
    let archive = wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&archive, "empty-clip.ggb").unwrap();
    for book in [wb, reopened] {
        let c = book.construction();
        let edge = c
            .ids()
            .find(|&id| c.label(id).starts_with("\0clipEdge"))
            .unwrap();
        assert_eq!(c.kind(edge), Kind::Segment);
        assert_eq!(c.value(edge), Value::Undefined);
        assert!(c.output_owner(edge).is_some());
    }
}

#[test]
fn zip_function_arguments_survive_reload_and_stay_live() {
    let source = Workbench::from_script(
        "n = 1\nlist1 = Zip[f(1), f, {x, x+n}]\nlist2 = Zip[f(1,2), f, {x+y, y+x+n}]\na = Element(list1, 2)\nb = Element(list2, 2)",
    ).unwrap();
    let mut archive = Workbench::default();
    archive
        .load_bytes(&source.export_ggb(None).unwrap(), "zip.ggb")
        .unwrap();
    let mut native = Workbench::default();
    assert!(native
        .restore_text(&source.snapshot_text())
        .unwrap()
        .is_empty());
    for mut book in [source, archive, native] {
        let n = book.construction().id("n").unwrap();
        for v in [1., 5.] {
            book.set_number(n, v);
            let c = book.construction();
            for (name, expected) in [("a", 1. + v), ("b", 3. + v)] {
                assert_eq!(
                    c.value(c.id(name).unwrap()),
                    geo_kernel::Value::Number(expected)
                );
            }
        }
    }
}

#[test]
fn undo_freezes_the_lists_used_by_data_functions() {
    let mut wb = Workbench::from_script("a=2\nX={0,1}\nY={a,8}\nf=DataFunction(X,Y)").unwrap();
    let value = |w: &Workbench| {
        let c = w.construction();
        c.function_value(c.id("f").unwrap(), 0.0).unwrap()
    };
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 4.0));
    assert_eq!(value(&wb), 4.0);
    assert!(wb.undo());
    assert_eq!(value(&wb), 2.0);
    assert!(wb.redo());
    assert_eq!(value(&wb), 4.0);
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 6.0));
    assert_eq!(value(&wb), 4.0);
}

#[test]
fn conic_intersection_slots_follow_undo_and_redo() {
    let mut wb = Workbench::from_script(
        "A=(-3,0)\nB=(3,0)\ne=Ellipse(A,B,5)\nC=(0,-3)\nD=(0,3)\nk=Ellipse(C,D,5)\nS=Intersect(e,k)\nn=0",
    ).unwrap();
    wb.set_scripts_allowed(true);
    wb.attach_script("A", "update", "SetValue(n, n + 1)")
        .unwrap();
    let points = |w: &Workbench| {
        let c = w.construction();
        c.ids()
            .filter(|&id| c.label(id).starts_with("S_"))
            .map(|id| c.value(id))
            .collect::<Vec<_>>()
    };
    let before = points(&wb);
    assert_eq!(before.iter().filter(|value| value.is_defined()).count(), 4);
    let a = wb.construction().id("A").unwrap();
    let snapshots = wb.conic_snapshots.get();
    wb.begin_gesture();
    assert!(wb.drag_point(a, -2.0, -1.0));
    assert!(wb.drag_point(a, -4.0, -1.5));
    wb.end_gesture();
    assert_eq!(wb.conic_snapshots.get() - snapshots, 1);
    assert_eq!(
        wb.construction().value(wb.construction().id("n").unwrap()),
        Value::Number(2.0)
    );
    let after = points(&wb);
    assert_ne!(before, after);
    assert!(wb.undo());
    assert_eq!(points(&wb), before);
    assert!(wb.redo());
    assert_eq!(points(&wb), after);
}

#[test]
fn conic_intersection_labels_survive_typed_edits_rotation_and_boolean_changes() {
    let tail = "\nC=(0,-3)\nD=(0,3)\nk=Ellipse(C,D,5)\nS=Intersect(e,k)";
    let read = |wb: &Workbench| {
        let c = wb.construction();
        ["S_{1}", "S_{2}", "S_{3}", "S_{4}"].map(|label| c.value(c.id(label).unwrap()))
    };
    let check = |mut wb: Workbench, edit: fn(&mut Workbench)| {
        let before = read(&wb);
        assert!(before.iter().all(Value::is_defined));
        edit(&mut wb);
        let after = read(&wb);
        assert_ne!(before, after);
        assert!(wb.undo());
        assert_eq!(read(&wb), before);
        assert!(wb.redo());
        assert_eq!(read(&wb), after);
        assert!(wb.undo());
        assert_eq!(read(&wb), before);
    };
    let construct = |head| Workbench::from_script(&format!("{head}{tail}")).unwrap();
    check(construct("A=(-3,0)\nB=(3,0)\ne=Ellipse(A,B,5)"), |wb| {
        wb.run_line("A=(3,3)").unwrap();
    });
    check(
        Workbench::from_script("c: x^2/4 + y^2 = 1\nk: x^2 + y^2/4 = 1\nS=Intersect(c,k)").unwrap(),
        |wb| {
            let c = wb.construction().id("c").unwrap();
            assert!(wb.turn(c, (0.0, 0.0), 0.35));
        },
    );
    check(
        construct("s=true\nA=If(s,(-3,0),(3,3))\nB=(3,0)\ne=Ellipse(A,B,5)"),
        |wb| {
            let s = wb.construction().id("s").unwrap();
            assert!(wb.set_boolean(s, false));
        },
    );
}

#[test]
fn a_reclaimed_root_label_leaves_the_displaced_objects_presentation_with_it() {
    let mut w = Workbench::from_script(
        "f(x) = sin(x)\nh(x) = 0\nb = 10\nR = Intersect(f, h, 1, b)\nd = x(R_{3})",
    )
    .unwrap();
    let b = w.construction().id("b").unwrap();
    assert!(w.set_number(b, 2.0));
    w.run_line("R = (6, 8)").unwrap();
    let point = w.construction().id("R").unwrap();
    w.set_label_offset(point, (40.0, 30.0));
    let labels = ["R".to_owned()];
    w.edit_property(&labels, Field::Caption, "Displaced point", None)
        .unwrap();
    w.edit_property(&labels, Field::Layer, "4", None).unwrap();
    w.toggle_visible(point);
    let check = |w: &Workbench, label| {
        let id = w.construction().id(label).unwrap();
        assert_eq!(w.construction().value(id), Value::Point { x: 6.0, y: 8.0 });
        assert_eq!(w.label_offset(id), Some((40.0, 30.0)));
        assert!(!w.is_visible(id));
        assert_eq!(w.property_value(id, Field::Caption), "Displaced point");
        assert_eq!(w.construction().drawing_style(id).layer, 4);
    };
    assert!(w.set_number(b, 10.0));
    check(&w, "R_{1}");
    let root = w.construction().id("R").unwrap();
    assert_eq!(w.label_offset(root), None);
    assert!(w.is_visible(root));
    assert_ne!(w.construction().drawing_style(root).layer, 4);
    assert!(w.undo());
    check(&w, "R");
    assert!(w.redo());
    check(&w, "R_{1}");
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "roots.ggb").unwrap();
    check(&reopened, "R_{1}");
    assert_eq!(
        reopened.label_offset(reopened.construction().id("R").unwrap()),
        None
    );
}

#[test]
fn free_booleans_get_the_first_visible_checkbox_position_when_shown() {
    let mut w = Workbench::default();
    for line in ["a=true", "b=false", "c=true"] {
        w.run_line(line).unwrap();
    }
    let [a, b, c] = ["a", "b", "c"].map(|label| w.construction().id(label).unwrap());
    assert!(!w.is_visible(a) && !w.is_visible(b) && !w.is_visible(c));
    w.toggle_visible(c);
    assert_eq!(w.construction().checkbox_position(c), Some((5.0, 5.0)));
    w.toggle_visible(a);
    assert_eq!(w.construction().checkbox_position(a), Some((5.0, 35.0)));
    w.toggle_visible(c);
    w.toggle_visible(c);
    assert_eq!(w.construction().checkbox_position(c), Some((5.0, 5.0)));
}

#[test]
fn a_literal_list_is_in_the_free_algebra_group() {
    let mut w = Workbench::from_script("L={1,2}\nM=Reverse(L)").unwrap();
    w.refresh_rows();
    let c = w.construction();
    let [l, m] = ["L", "M"].map(|label| c.id(label).unwrap());
    assert!(c.is_independent_list(l));
    assert!(!c.is_independent_list(m));
}

#[test]
fn replacing_a_point_sum_with_readers_reloads_an_unrelated_tangent() {
    for (last, defined) in [
        ("", true),
        ("\nN = 2 V", false),
        ("\nN = Locus(V, U)", false),
    ] {
        let mut wb = Workbench::from_script(&format!(
            "r = 3\nO = (0, 0)\nd = Circle(O, r)\nc = Circle(O, 1)\nP = Point(d)\n\
             g = Tangent(P, c)\nJ = (7, 7)\nj = Circle(J, 1)\nU = Point(j)\nV = U + (1, 0){last}"
        ))
        .unwrap();
        let second = |wb: &Workbench| {
            let c = wb.construction();
            c.value(c.id("g_{2}").unwrap()).is_defined()
        };
        let r = wb.construction().id("r").unwrap();
        assert!(wb.set_number(r, 1.0));
        assert!(second(&wb));
        wb.run_line("V = U + (2, 0)").unwrap();
        assert_eq!(second(&wb), defined, "{last}");
        let c = wb.construction();
        let point = |name| c.value(c.id(name).unwrap());
        let Value::Point { x, y } = point("U") else {
            panic!("missing U")
        };
        assert_eq!(point("V"), Value::Point { x: x + 2.0, y });
        if last == "\nN = 2 V" {
            assert_eq!(
                point("N"),
                Value::Point {
                    x: 2.0 * (x + 2.0),
                    y: 2.0 * y
                }
            );
        }
        let r = wb.construction().id("r").unwrap();
        assert!(wb.set_number(r, 3.0));
        assert!(second(&wb));
    }
}

#[test]
fn undo_repositions_anonymous_anchors_on_the_current_circle() {
    use crate::properties::Field;
    let mut w = Workbench::from_script(
        "n = 2\nB = (2, 0)\nM = (3*(n - 1),3*(2 - n))\nq = Circle(M,1)\nv = (1,2)\nL = {2,n,8}",
    )
    .unwrap();
    let check = |w: &Workbench, x: f64, y: f64| {
        let c = w.construction();
        let v = c.vector_anchor(c.id("v").unwrap()).unwrap().unwrap();
        let [a, b, z] = crate::start_point::tag(c, c.id("L").unwrap())
            .unwrap()
            .unwrap();
        let l = (a / z, b / z);
        for (u, t) in [v, l] {
            assert!(
                (u - x).abs() <= 1e-9 && (t - y).abs() <= 1e-9,
                "expected ({x},{y}), got ({u},{t})"
            );
        }
    };
    w.edit_property(
        &["v".into(), "L".into()],
        Field::StartPoint,
        "Point(q)",
        None,
    )
    .unwrap();
    check(&w, 2., 0.);
    assert!(w.set_number(w.construction().id("n").unwrap(), 1.));
    check(&w, -1., 3.);
    assert!(w.move_point(w.construction().id("B").unwrap(), 2., 1.));
    check(&w, -1., 3.);
    assert!(w.undo());
    check(&w, 0., 2.);
    assert!(w.redo());
    check(&w, 0., 2.);
    assert!(w.set_number(w.construction().id("n").unwrap(), 3.));
    check(&w, 6., -4.);
}

/// The recorded document (`b`, `f(x) = sin(x)`, `j = 0`) with `lines` typed
/// after it.
fn typed_after_sine(b: &str, lines: &[&str]) -> Workbench {
    let mut w = Workbench::default();
    let first = format!("b = {b}");
    for line in [first.as_str(), "f(x) = sin(x)", "j = 0"]
        .iter()
        .chain(lines)
    {
        w.run_line(line).unwrap();
    }
    w
}

/// The labelled points in the order they were made.
fn point_labels(w: &Workbench) -> String {
    let c = w.construction();
    let points = c
        .ids()
        .filter(|&id| c.kind(id) == Kind::Point && !c.label(id).starts_with('\0'));
    points.map(|id| c.label(id)).collect::<Vec<_>>().join(" ")
}

/// The saved output slots of the first `Roots` command, `_` for an empty one.
fn root_slots(w: &Workbench) -> String {
    let bytes = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let command = xml.split_once("<command name=\"Roots\">").unwrap().1;
    let output = command.split_once("<output ").unwrap().1;
    let slots = output.split_once("/>").unwrap().0.split_whitespace();
    slots
        .map(|slot| match slot.split('"').nth(1) {
            Some("") | None => "_",
            Some(label) => label,
        })
        .collect()
}

/// Desktop 112919f. A typed `Roots(f, 1, b)` gives `AlgoRoots` no labels, so
/// `LabelManager.setLabels(null, points)` names every point with
/// `setLabel(null)`: the next free point names, not indexed ones. One typed
/// name still makes the indexed labels.
#[test]
fn a_typed_bare_roots_command_takes_the_next_free_point_names() {
    const BARE: &str = "Roots(f, 1, b)";
    for (b, lines, found) in [
        ("10", &[BARE][..], "A B C"),
        ("10", &["A = (2, 3)", BARE], "A B C D"),
        ("10", &["B = (2, 3)", BARE], "B A C D"),
        ("10", &[BARE, BARE], "A B C D E F"),
        ("2", &[BARE], "A"),
        ("4", &[BARE], "A"),
        ("7", &[BARE], "A B"),
        ("10", &["R = Roots(f, 1, b)"], "R_{1} R_{2} R_{3}"),
    ] {
        let w = typed_after_sine(b, lines);
        assert_eq!(point_labels(&w), found, "b = {b}: {lines:?}");
    }
    // The names follow the order of the roots (the recorded coordinates).
    let w = typed_after_sine("10", &[BARE]);
    let c = w.construction();
    for (label, x) in [("A", 3.141592653612576), ("B", 6.28318530725133)] {
        let Value::Point { x: found, .. } = c.value(c.id(label).unwrap()) else {
            panic!("{label} is undefined");
        };
        assert!((found - x).abs() < 1e-9, "{label}: {found}");
    }
    assert_eq!(root_slots(&w), "ABC");
}

/// Desktop 112919f, the recorded steps after the typed bare command: the
/// saved slots of `AlgoElement.getCmdOutputXML` at every step.
#[test]
fn the_slots_of_a_typed_bare_roots_command_follow_edits_reload_undo_and_redo() {
    let mut w = typed_after_sine("10", &["Roots(f, 1, b)"]);
    for (step, slots) in [
        ("SetValue(b,13)", "ABCD"),
        ("SetValue(b,4)", "A___"),
        ("reload", "A___"),
        ("SetValue(b,10)", "ABC_"),
        ("undo", "A___"),
        ("redo", "ABC_"),
    ] {
        match step {
            "reload" => {
                let bytes = w.export_ggb(None).unwrap();
                w = Workbench::default();
                w.load_for_export(&bytes, "roots.ggb").unwrap();
            }
            "undo" => assert!(w.undo()),
            "redo" => assert!(w.redo()),
            line => w.run_line(line).unwrap(),
        }
        assert_eq!(root_slots(&w), slots, "{step}");
    }
}

/// `AlgoRoots` looks for its roots in the window, and each gets a name.
#[test]
fn a_root_command_without_a_name_has_the_roots_of_the_window() {
    let view = geo_kernel::svg::View {
        xmin: 1.0,
        xmax: 10.0,
        ymin: -5.0,
        ymax: 5.0,
    };
    let view = crate::interact::ViewTransform::new(view, 900.0, 1000.0);
    let mut w = Workbench::default();
    w.set_locus_view(view);
    w.run_line("f(x) = sin(x)").unwrap();
    for (line, first) in [
        ("Root(f)", 1.0),
        ("A = Root(f + 0)", 1.0),
        ("A = Extremum(f)", 0.5),
    ] {
        w.run_line(line).unwrap();
        // The next frame: a replay starts without the window.
        w.set_locus_view(view);
        for (label, at) in [("A", first), ("B", first + 1.0), ("C", first + 2.0)] {
            let Value::Point { x, .. } =
                w.construction().value(w.construction().id(label).unwrap())
            else {
                panic!("{line}: {label} is no point");
            };
            let expected = at * std::f64::consts::PI;
            assert!((x - expected).abs() < 1e-6, "{line}: {label} = {x}");
        }
        let c = w.construction();
        let labels: Vec<_> = w.object_ids().map(|id| c.label(id)).collect();
        assert_eq!(labels, ["f", "A", "B", "C"], "{line}");
        // The file has this window, and the default one shows other roots.
        let file_view = FileView {
            size: [900, 1000],
            origin: [-100.0, 500.0],
            scale: [100.0, 100.0],
            ..FileView::default()
        };
        let bytes = w.export_ggb(Some(file_view)).unwrap();
        let mut opened = Workbench::default();
        opened.load_bytes(&bytes, "window.ggb").unwrap();
        assert_eq!(opened.file_import_losses(), (0, 0), "{line}");
        opened.set_locus_view(view);
        let c = opened.construction();
        let labels: Vec<_> = opened.object_ids().map(|id| c.label(id)).collect();
        assert_eq!(labels, ["f", "A", "B", "C"], "{line}");
    }
}

/// A replay starts without the window of the file, where a command has
/// other roots than the file has names.
#[test]
fn the_roots_of_a_file_survive_a_replay_in_another_window() {
    let window = |xmax: f64| {
        let view = geo_kernel::svg::View {
            xmin: 1.0,
            xmax,
            ymin: -5.0,
            ymax: 5.0,
        };
        let size = 100.0 * (xmax - 1.0);
        let file = FileView {
            size: [size as u32, 1000],
            origin: [-100.0, 500.0],
            scale: [100.0, 100.0],
            ..FileView::default()
        };
        (
            crate::interact::ViewTransform::new(view, size, 1000.0),
            file,
        )
    };
    let names = |w: &Workbench| {
        let c = w.construction();
        let labels: Vec<_> = w.object_ids().map(|id| c.label(id).to_owned()).collect();
        labels.join(" ")
    };
    // The roots in the window of the document, and in the one of the file.
    for (first, second, found) in [
        (10.0, 4.0, "f A k"),
        (4.0, 20.0, "f A B C D E F k"),
        (4.0, 4.0, "f A k"),
    ] {
        let mut w = Workbench::default();
        w.set_locus_view(window(first).0);
        for line in ["f(x) = sin(x)", "Root(f)", "k = 1"] {
            w.run_line(line).unwrap();
        }
        let bytes = w.export_ggb(Some(window(second).1)).unwrap();
        let mut opened = Workbench::default();
        opened.load_bytes(&bytes, "window.ggb").unwrap();
        opened.set_locus_view(window(second).0);
        assert_eq!(names(&opened), found, "{first} {second}");
        opened.rename_object("k", "m").unwrap();
        opened.set_locus_view(window(second).0);
        assert_eq!(names(&opened), found.replace('k', "m"), "{first} {second}");
        assert!(opened.undo());
        opened.set_locus_view(window(second).0);
        assert_eq!(names(&opened), found, "{first} {second}");
    }
}
