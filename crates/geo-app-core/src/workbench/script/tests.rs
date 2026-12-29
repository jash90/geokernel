use super::*;
use crate::workbench::FileView;
use geo_kernel::{Def, Kind};

fn number(wb: &Workbench, label: &str) -> f64 {
    let c = wb.construction();
    match c.value(c.id(label).expect("the object exists")) {
        geo_kernel::Value::Number(v) => v,
        other => panic!("`{label}` is {other:?}"),
    }
}

fn allowed(wb: &mut Workbench, script: &str) {
    wb.load_script(script).unwrap();
    wb.set_scripts_allowed(true);
}

#[test]
fn an_unknown_view_background_reports_invalid_input_and_the_script_continues() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1\nB = (0, 0)");
    let background = wb.option_value(crate::options::Opt::Background);
    let line = r#"SetBackgroundColor("NoSuchColor")"#;
    assert_eq!(wb.run_line(line).unwrap_err(), "Please check your input");
    wb.attach_script("B", "click", &format!("{line}\nSetValue(a, 2)"))
        .unwrap();
    assert!(wb.click("B", None).unwrap());
    assert_eq!(wb.option_value(crate::options::Opt::Background), background);
    assert_eq!(number(&wb, "a"), 2.0);
    assert_eq!(
        wb.script_error(),
        Some("Błąd w skrypcie w wierszu 1 (o nazwie od B)\nSprawdź swoje dane wejściowe")
    );
}

#[test]
fn a_click_script_runs_its_lines_as_one_undo_step() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1\nb = 0\nB = (0, 0)");
    wb.attach_script("B", "click", "SetValue(a, a + 1)\nSetValue(b, 2 a)")
        .unwrap();
    let depth = wb.undo_depth();
    assert!(wb.click("B", None).unwrap());
    assert_eq!((number(&wb, "a"), number(&wb, "b")), (2.0, 4.0));
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert!(wb.undo());
    assert_eq!((number(&wb, "a"), number(&wb, "b")), (1.0, 0.0));
    assert!(wb.redo());
    assert_eq!((number(&wb, "a"), number(&wb, "b")), (2.0, 4.0));
    let text = wb.snapshot_text();
    let mut again = Workbench::default();
    again.load_script(&text).unwrap();
    assert_eq!((number(&again, "a"), number(&again, "b")), (2.0, 4.0));
}

#[test]
fn the_four_object_events_wait_for_consent_each_time_a_file_opens() {
    let mut source = Workbench::default();
    allowed(&mut source, "a = 3\nn = 0\nA = (1, 2)");
    source.run_line("field = InputBox(a)").unwrap();
    for (label, event, change) in [
        ("A", CLICK, 1),
        ("a", UPDATE, 10),
        ("A", DRAG_END, 100),
        ("field", CHANGE, 1000),
    ] {
        source
            .attach_script(label, event, &format!("SetValue(n, n + {change})"))
            .unwrap();
    }
    for consent in [Consent::Undecided, Consent::Refused, Consent::Allowed] {
        let mut wb = saved_and_reopened(&source);
        assert_eq!(wb.script_consent(), Consent::Undecided);
        let allowed = consent == Consent::Allowed;
        if consent != Consent::Undecided {
            wb.set_scripts_allowed(allowed);
        }
        let expected = |v| if allowed { v } else { 0.0 };
        assert_eq!(wb.click("A", None).unwrap(), allowed);
        assert_eq!(number(&wb, "n"), expected(1.0));
        assert!(wb.set_number(wb.construction().id("a").unwrap(), 4.0));
        assert_eq!(number(&wb, "n"), expected(11.0));
        wb.begin_gesture();
        let point = wb.construction().id("A").unwrap();
        assert!(wb.move_point(point, 3.0, 4.0));
        wb.end_drag(Some(point), true);
        assert_eq!(number(&wb, "n"), expected(111.0));
        let before = wb.undo_depth().0;
        assert_eq!(wb.editor_key("field", "7 +").unwrap(), allowed);
        assert_eq!(number(&wb, "n"), expected(1111.0));
        assert_eq!(number(&wb, "a"), 4.0);
        assert_eq!(wb.undo_depth().0, before);
        assert_eq!(wb.script_consent(), consent);
        if allowed {
            wb.submit_input_box(wb.construction().id("field").unwrap(), "7")
                .unwrap();
            assert_eq!(wb.undo_depth().0, before + 1);
            assert_eq!(number(&wb, "n"), 1121.0);
            assert!(wb.undo());
            assert_eq!(number(&wb, "a"), 4.0);
            assert_eq!(number(&wb, "n"), 111.0);
            assert!(wb.redo());
            assert_eq!(number(&wb, "n"), 1121.0);
            assert_eq!(wb.script_consent(), consent);
        }
        let mut opened = saved_and_reopened(&wb);
        assert_eq!(opened.script_consent(), Consent::Undecided);
        assert!(!opened.editor_key("field", "9").unwrap());
        assert_eq!(number(&opened, "n"), expected(1121.0));
    }
}

#[test]
fn validation_does_not_submit_the_draft_or_change_the_document() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 3\nb = 2 a\nl = {{1, 2}, {3, 4}}\nEditor0 = 7");
    wb.run_line("field = InputBox(a)").unwrap();
    wb.run_line("grid = InputBox(l)").unwrap();
    let snapshot = wb.snapshot_text();
    let history = wb.undo_depth();
    for (label, draft, valid) in [
        ("field", "b + 1", true),
        // Variable.acceptLabelInputbox allows one letter and subscripts.
        ("field", "Editor0 + 1", false),
        ("field", "3 +", false),
        ("field", "true", false),
        ("field", "1\nc = 5", false),
        ("grid", "{{?,?},{?,?}}", true),
        ("grid", "{{?,?},{?,?}", false),
    ] {
        assert_eq!(
            wb.validate_editor_input(label, draft).unwrap(),
            (draft.into(), valid),
            "{draft}"
        );
        assert_eq!(wb.snapshot_text(), snapshot);
        assert_eq!(wb.undo_depth(), history);
        assert_eq!(number(&wb, "b"), 6.0);
        assert_eq!(number(&wb, "Editor0"), 7.0);
    }
}

#[test]
fn only_a_linked_symbolic_box_sends_an_editor_event() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "a = 3\nn = 0\nfield = $inputBox(a, _)\nempty = $inputBox(, _)\n$symbolic(empty, true)",
    );
    for label in ["empty", "field"] {
        wb.attach_script(label, CHANGE, "SetValue(n, 5)").unwrap();
        assert!(!wb.editor_key(label, "123").unwrap());
    }
    assert!(wb.editor_key("a", "123").is_err());
    assert!(wb.editor_key("missing", "123").is_err());
    assert_eq!(number(&wb, "n"), 0.0);
}

#[test]
fn without_consent_a_script_is_data() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1\nB = (0, 0)");
    wb.attach_script("B", "click", "SetValue(a, 5)").unwrap();
    for consent in [Consent::Undecided, Consent::Refused] {
        wb.set_scripts_allowed(consent == Consent::Allowed);
        assert!(!wb.click("B", None).unwrap());
        assert_eq!(number(&wb, "a"), 1.0);
    }
    assert!(wb.has_scripts());
    assert_eq!(wb.script_consent(), Consent::Refused);
    // A new document asks again.
    wb.load_script("a = 1").unwrap();
    assert_eq!(wb.script_consent(), Consent::Undecided);
}

#[test]
fn a_changed_slider_runs_the_update_scripts_in_order() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(0, 10)\nb = a + 1\nc = 0");
    wb.attach_script("a", "update", "SetValue(c, c + 1)")
        .unwrap();
    wb.attach_script("b", "update", "SetValue(c, 10 c)")
        .unwrap();
    let depth = wb.undo_depth();
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 2.0));
    // a's script makes c = 1, then the script of its dependent b makes c = 10.
    assert_eq!(number(&wb, "c"), 10.0);
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert!(wb.undo());
    assert_eq!(number(&wb, "c"), 0.0);
    assert!(wb.redo());
    assert_eq!(
        (number(&wb, "a"), number(&wb, "b"), number(&wb, "c")),
        (2.0, 3.0, 10.0)
    );
}

#[test]
fn a_failing_line_is_reported_and_the_script_goes_on() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1\nB = (0, 0)");
    wb.attach_script(
        "B",
        "click",
        "SetValue(a, 2)\nSetValue(q, 1)\nSetValue(a, a + 10)",
    )
    .unwrap();
    assert!(wb.click("B", None).unwrap());
    assert_eq!(number(&wb, "a"), 12.0);
    let notice = wb.notice.take().expect("the error is reported");
    assert!(
        notice.starts_with("Błąd w skrypcie w wierszu 2 obiektu `B`"),
        "{notice}"
    );
}

#[test]
fn an_error_in_an_update_script_blocks_the_update_scripts_of_the_document() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1\nc = 0");
    wb.attach_script("a", "update", "SetValue(q, 1)").unwrap();
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 2.0));
    assert!(wb.notice.take().is_some());
    // Blocked: the failing script does not run again.
    assert!(wb.set_number(a, 3.0));
    assert!(wb.notice.is_none());
}

#[test]
fn update_scripts_do_not_nest_and_a_click_runs_them() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 0\nb = 0\nB = (0, 0)");
    wb.attach_script("a", "update", "SetValue(b, b + 1)")
        .unwrap();
    wb.attach_script("b", "update", "SetValue(b, 100)").unwrap();
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 1.0));
    // b's script is blocked while a's runs; b is no dependent of a.
    assert_eq!(number(&wb, "b"), 1.0);
    wb.attach_script("B", "click", "SetValue(a, 5)\nRunUpdateScript(b)")
        .unwrap();
    assert!(wb.click("B", None).unwrap());
    assert_eq!(number(&wb, "b"), 100.0);
}

#[test]
fn repeat_execute_and_nested_clicks_are_bounded() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 0\nB = (0, 0)");
    wb.attach_script("B", "click", "RunClickScript(B)").unwrap();
    assert!(!wb.click("B", None).unwrap());
    let notice = wb.notice.take().expect("the bound is reported");
    assert!(notice.contains("nested deeper than 32"), "{notice}");

    wb.attach_script("B", "click", "Repeat(100000, SetValue(a, a + 1))")
        .unwrap();
    assert!(wb.click("B", None).unwrap());
    let notice = wb.notice.take().expect("the bound is reported");
    assert!(notice.contains("more than 4096 lines"), "{notice}");
    // The `Repeat` line itself is one of the lines.
    assert_eq!(number(&wb, "a"), 4095.0);

    // `%1` and `%2` give way to the labels of the parameters.
    wb.attach_script(
        "B",
        "click",
        "Execute({\"SetValue(a, %1)\", \"SetCoords(B, %1, %2)\"}, 3, 4)",
    )
    .unwrap();
    assert_eq!(number(&wb, "a"), 4095.0);
    assert!(wb.click("B", None).unwrap());
    assert!(wb.notice.is_none(), "{:?}", wb.notice);
    assert_eq!(number(&wb, "a"), 3.0);
    let c = wb.construction();
    assert_eq!(
        c.value(c.id("B").unwrap()),
        geo_kernel::Value::Point { x: 3.0, y: 4.0 }
    );
}

#[test]
fn construction_lines_and_delete_are_journaled() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "A = (1, 1)\nB = (0, 0)");
    wb.attach_script(
        "B",
        "click",
        "C = Midpoint(A, B)\nSetCoords(A, 2, 2)\n(5, 5)\nDelete(A)",
    )
    .unwrap();
    let depth = wb.undo_depth();
    assert!(wb.click("B", None).unwrap());
    let c = wb.construction();
    assert!(
        c.id("A").is_none() && c.id("C").is_none(),
        "{:?}",
        wb.notice
    );
    let made: Vec<&str> = c
        .ids()
        .filter(|&id| !c.label(id).starts_with('\0'))
        .map(|id| c.label(id))
        .collect();
    assert!(made.contains(&"D"), "{made:?}");
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert!(wb.undo());
    assert!(wb.construction().id("A").is_some());
    assert!(wb.redo());
    let text = wb.snapshot_text();
    let mut again = Workbench::default();
    again.load_script(&text).unwrap();
    assert!(again.construction().id("A").is_none());
    assert!(again.construction().id("D").is_some());
}

#[test]
fn the_scripts_of_a_document_block_updates_after_an_error_until_it_is_loaded_again() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1");
    wb.attach_script("a", "update", "SetValue(q, 1)").unwrap();
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 2.0));
    assert!(wb.notice.take().is_some());
    // `RunUpdateScript` runs whatever the block and unblocks when it succeeds.
    wb.attach_script("a", "update", "SetValue(a, 7)").unwrap();
    wb.run_command("RunUpdateScript(a)").unwrap();
    assert_eq!(number(&wb, "a"), 7.0);
    // Unblocked: the script of `a` runs again and sets it back to 7.
    assert!(wb.set_number(a, 8.0));
    assert_eq!(number(&wb, "a"), 7.0);
}

#[test]
fn a_computed_argument_is_read_by_its_value() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "a = 3\nb = false\nA = (1, 2)\nP = (0, 0)\nv = (1, 1)\nw = Vector(A)",
    );
    let value = |wb: &Workbench, label: &str| {
        wb.construction()
            .value(wb.construction().id(label).unwrap())
    };
    for (line, label, expected) in [
        ("SetValue(b, true)", "b", Value::Bool(true)),
        ("SetValue(b, a > 5)", "b", Value::Bool(false)),
        ("SetValue(b, a > 2)", "b", Value::Bool(true)),
        ("SetValue(b, false)", "b", Value::Bool(false)),
        (
            "SetValue(P, A + (1, 0))",
            "P",
            Value::Point { x: 2.0, y: 2.0 },
        ),
        (
            "SetValue(P, (x(A), 7))",
            "P",
            Value::Point { x: 1.0, y: 7.0 },
        ),
        ("SetValue(v, 2 w)", "v", Value::Vector { x: 2.0, y: 4.0 }),
    ] {
        wb.run_command(line)
            .unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(value(&wb, label), expected, "{line}");
    }
}

#[test]
fn a_boolean_set_by_a_script_runs_its_update_script_once() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "n = 0\nb = true\nB = (0, 0)");
    wb.attach_script("b", "update", "SetValue(n, n + 1)")
        .unwrap();
    wb.attach_script("B", "click", "SetValue(b, 2)").unwrap();
    assert!(wb.click("B", None).unwrap());
    assert_eq!(number(&wb, "n"), 1.0);
}

#[test]
fn rename_writes_the_journal_again() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "A = (1, 2)\nB = (3, 4)\nf = Line(A, B)\nM = Midpoint(A, B)\nt = \"A and B\"",
    );
    wb.attach_script("B", "click", "Rename(A, \"  P Q \")")
        .unwrap();
    let depth = wb.undo_depth();
    assert!(wb.click("B", None).unwrap());
    assert!(wb.notice.is_none(), "{:?}", wb.notice);
    let c = wb.construction();
    assert!(c.id("A").is_none() && c.id("P").is_some());
    assert_eq!(
        c.value(c.id("M").unwrap()),
        geo_kernel::Value::Point { x: 2.0, y: 3.0 }
    );
    // The text keeps its string, the lines their references.
    let text = wb.snapshot_text();
    assert!(text.contains("f = Line(P, B)"), "{text}");
    assert!(text.contains("\"A and B\""), "{text}");
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert!(wb.undo());
    assert!(wb.construction().id("A").is_some() && wb.construction().id("P").is_none());
    assert!(wb.redo());
    let mut again = Workbench::default();
    again.load_script(&text).unwrap();
    let c = again.construction();
    assert_eq!(
        c.value(c.id("M").unwrap()),
        geo_kernel::Value::Point { x: 2.0, y: 3.0 }
    );
    // A taken or reserved name is refused and changes nothing.
    for name in ["B", "x", "1z", ""] {
        wb.attach_script("B", "click", &format!("Rename(P, \"{name}\")"))
            .unwrap();
        assert!(!wb.click("B", None).unwrap(), "{name}");
        assert!(wb.construction().id("P").is_some(), "{name}");
        let notice = wb.notice.take().expect("the refusal is reported");
        assert!(notice.contains("obiektu `B`"), "{notice}");
    }
}

#[test]
fn copy_free_object_freezes_a_function_in_a_list_through_reopening() {
    let mut wb = Workbench::from_script("a = 1\nf(x) = 3a\nL = {f}").unwrap();
    wb.run_line("M = CopyFreeObject(L)").unwrap();
    wb.run_line("a = 2").unwrap();

    let check = |wb: &Workbench| {
        let c = wb.construction();
        let sample = |label| {
            c.elements(c.id(label).unwrap())
                .unwrap()
                .function_sample_at(c, 0, -8.0)
        };
        assert_eq!(sample("L"), Some(6.0));
        assert_eq!(sample("M"), Some(3.0));
    };
    check(&wb);

    let saved = wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&saved, "copied-function-list").unwrap();
    check(&reopened);
}

#[test]
fn copy_free_object_makes_independent_copies() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "A = (1, 2)\nc = Circle(A, 3)\nP = Point(c)\nn = 2\nt = \"hi\"\nf(x) = x + n\nL = {1, 2, 3}\n\
         s = Segment(A, (1, 5))\nv = Vector((1, 1))\nB = (0, 0)",
    );
    let point = |wb: &Workbench, label: &str| match wb
        .construction()
        .value(wb.construction().id(label).unwrap())
    {
        geo_kernel::Value::Point { x, y } => (x, y),
        other => panic!("{other:?}"),
    };
    let before = point(&wb, "P");
    wb.attach_script(
        "B",
        "click",
        "Q = CopyFreeObject(P)\nm = CopyFreeObject(n)\nu = CopyFreeObject(t)\ng = CopyFreeObject(f)\n\
         M = CopyFreeObject(L)\nd = CopyFreeObject(s)\nw = CopyFreeObject(v)\nCopyFreeObject(n)",
    )
    .unwrap();
    let numbers = |wb: &Workbench| {
        wb.object_ids()
            .filter(|&id| wb.construction().kind(id) == Kind::Number)
            .count()
    };
    let count = numbers(&wb);
    assert!(wb.click("B", None).unwrap(), "{:?}", wb.notice);
    assert!(wb.notice.is_none(), "{:?}", wb.notice);
    let c = wb.construction();
    assert_eq!(point(&wb, "Q"), before);
    assert!(c.is_movable(c.id("Q").unwrap()));
    assert!(matches!(c.def(c.id("m").unwrap()), Def::Number(2.0)));
    assert_eq!(c.text(c.id("u").unwrap()), Some("hi"));
    assert_eq!(c.function_value(c.id("g").unwrap(), 1.0), Some(3.0));
    assert_eq!(c.elements(c.id("M").unwrap()).unwrap().len(), 3);
    assert_eq!(c.kind(c.id("d").unwrap()), Kind::Segment);
    assert_eq!(c.kind(c.id("w").unwrap()), Kind::Vector);
    assert_eq!(numbers(&wb), count + 2);
    // The copy is free: the source may go.
    assert!(wb.run_command("Delete(P)").is_ok());
    assert!(wb.construction().id("Q").is_some());
    let text = wb.snapshot_text();
    let mut again = Workbench::default();
    again.load_script(&text).unwrap();
    assert_eq!(point(&again, "Q"), before);
}

#[test]
fn set_value_uses_the_alternate_subscript_spelling_for_its_target() {
    for (saved, typed) in [("c_{1}", "c_1"), ("c_1", "c_{1}")] {
        let mut wb = Workbench::default();
        allowed(&mut wb, &format!("{saved} = 2\na = {saved} + 1"));
        wb.run_command(&format!("SetValue({typed}, 7)")).unwrap();
        assert_eq!(number(&wb, saved), 7.);
        assert_eq!(number(&wb, "a"), 8.);
        assert!(wb.undo());
        assert_eq!(number(&wb, saved), 2.);
        assert!(wb.redo());
        assert_eq!(number(&wb, "a"), 8.);
    }
}

#[test]
fn set_value_covers_the_free_kinds_and_undefined_numbers() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "a = Slider(0, 10)\nb = true\nP = (1, 2)\nv = (1, 1)\nt = \"x\"\nL = {1, 2}\nn = 3",
    );
    wb.run_command("SetValue(a, 20)").unwrap();
    assert_eq!(number(&wb, "a"), 10.0, "a slider keeps to its interval");
    wb.run_command("SetValue(a, ?)").unwrap();
    let c = wb.construction();
    assert!(!c.value(c.id("a").unwrap()).is_defined());
    wb.run_command("SetValue(n, ?)").unwrap();
    assert!(!wb
        .construction()
        .value(wb.construction().id("n").unwrap())
        .is_defined());
    wb.run_command("SetValue(b, 1)").unwrap();
    assert_eq!(
        wb.construction().value(wb.construction().id("b").unwrap()),
        geo_kernel::Value::Bool(true)
    );
    wb.run_command("SetValue(b, 2)").unwrap();
    assert_eq!(
        wb.construction().value(wb.construction().id("b").unwrap()),
        geo_kernel::Value::Bool(false)
    );
    wb.run_command("SetValue(P, (3, 4))").unwrap();
    wb.run_command("SetValue(v, P)").unwrap();
    wb.run_command("SetValue(t, \"A is \" + x(P))").unwrap();
    wb.run_command("SetValue(L, {5, 6})").unwrap();
    let c = wb.construction();
    assert_eq!(
        c.value(c.id("v").unwrap()),
        geo_kernel::Value::Vector { x: 3.0, y: 4.0 }
    );
    assert_eq!(c.text(c.id("t").unwrap()), Some("A is 3"));
    let list = c.elements(c.id("L").unwrap()).unwrap();
    let values: Vec<geo_kernel::Value> = (0..list.len())
        .map(|k| match list.get(k) {
            Some(geo_kernel::expr::Element::Value(_, v)) => v,
            _ => panic!("an element of the list"),
        })
        .collect();
    assert_eq!(
        values,
        [
            geo_kernel::Value::Number(5.0),
            geo_kernel::Value::Number(6.0)
        ]
    );
    // A dependent object is left alone (`setValue2`).
    wb.load_script("a = 1\nb = a + 1").unwrap();
    wb.set_scripts_allowed(true);
    wb.run_command("SetValue(b, 5)").unwrap();
    assert_eq!(number(&wb, "b"), 2.0);
}

/// GeoGebra 112919f on the JVM: `k = 2`, `w = Slider(k, 10)`,
/// `SetValue(k, true)` gives `k = 1` and the minimum 1; with
/// `w = Slider(-10, k)` it gives `k = 1` and the maximum 1.
#[test]
fn set_value_of_a_number_takes_a_boolean_as_one_or_zero() {
    for (slider, end) in [("Slider(k, 10)", 0), ("Slider(-10, k)", 1)] {
        let mut wb = Workbench::default();
        allowed(&mut wb, &format!("k = 2\nw = {slider}"));
        wb.run_command("SetValue(k, true)")
            .unwrap_or_else(|e| panic!("{slider}: {e}"));
        assert!((number(&wb, "k") - 1.0).abs() < 1e-9, "{slider}");
        let c = wb.construction();
        let bounds = c.slider_bounds(c.id("w").unwrap());
        let bound = bounds[end].unwrap_or_else(|| panic!("{slider}: {bounds:?}"));
        assert!((bound - 1.0).abs() < 1e-9, "{slider}: {bounds:?}");
        wb.run_command("SetValue(k, false)").unwrap();
        assert!(number(&wb, "k").abs() < 1e-9, "{slider}");
    }
}

/// `GeoBoolean.getDouble` whatever way the boolean is written: the literal,
/// a named boolean and an expression (`setValueIndependent`).
#[test]
fn set_value_reads_literal_named_and_computed_booleans_alike() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "n = 5\na = 3\nb = true\nc = false");
    for (line, expected) in [
        ("SetValue(n, true)", 1.0),
        ("SetValue(n, false)", 0.0),
        ("SetValue(n, b)", 1.0),
        ("SetValue(n, c)", 0.0),
        ("SetValue(n, a > 2)", 1.0),
        ("SetValue(n, a > 5)", 0.0),
        // a number is read as before
        ("SetValue(n, 2.5)", 2.5),
        ("SetValue(n, a + 1)", 4.0),
    ] {
        wb.run_command(line)
            .unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(number(&wb, "n"), expected, "{line}");
    }
    // the booleans that were read keep their values
    let c = wb.construction();
    assert_eq!(c.value(c.id("b").unwrap()), Value::Bool(true));
    assert_eq!(c.value(c.id("c").unwrap()), Value::Bool(false));
    // a text is still no number
    assert!(wb.run_command("SetValue(n, \"x\")").is_err());
    assert_eq!(number(&wb, "n"), 4.0);
    // the undefined number still leaves the number undefined
    wb.run_command("SetValue(n, ?)").unwrap();
    let c = wb.construction();
    assert!(!c.value(c.id("n").unwrap()).is_defined());
    // a dependent number is left alone (`setValue2`)
    wb.load_script("a = 1\nd = a + 4\nb = true").unwrap();
    wb.set_scripts_allowed(true);
    wb.run_command("SetValue(d, b)").unwrap();
    assert_eq!(number(&wb, "d"), 5.0);
}

/// A boolean is the number 1 or 0 for a slider, an angle and undo too:
/// the same clamping (`GeoNumeric.setValue`) and the same steps.
#[test]
fn set_value_of_a_boolean_clamps_and_undoes_as_its_number_does() {
    let script = "s = Slider(2, 5)\nt = Slider(-5, 0.5)\nα = Slider(0°, 90°, 15°)\nb = true";
    let mut wb = Workbench::default();
    allowed(&mut wb, script);
    wb.run_command("SetValue(s, true)").unwrap();
    assert_eq!(number(&wb, "s"), 2.0, "1 is under the minimum");
    wb.run_command("SetValue(t, b)").unwrap();
    assert_eq!(number(&wb, "t"), 0.5, "1 is over the maximum");
    for (boolean, numeric) in [
        ("SetValue(s, true)", "SetValue(s, 1)"),
        ("SetValue(s, false)", "SetValue(s, 0)"),
        ("SetValue(t, b)", "SetValue(t, 1)"),
        ("SetValue(t, 1 > 2)", "SetValue(t, 0)"),
        ("SetValue(α, true)", "SetValue(α, 1)"),
        ("SetValue(α, false)", "SetValue(α, 0)"),
    ] {
        let label: &str = boolean["SetValue(".len()..].split(',').next().unwrap();
        let run = |line: &str| {
            let mut wb = Workbench::default();
            allowed(&mut wb, script);
            let before = number(&wb, label);
            let depth = wb.undo_depth();
            wb.run_command(line)
                .unwrap_or_else(|e| panic!("{line}: {e}"));
            let c = wb.construction();
            let id = c.id(label).unwrap();
            let set = (number(&wb, label), c.kind(id), wb.undo_depth());
            let undone = wb.undo();
            if undone {
                assert_eq!(number(&wb, label), before, "{line}");
                assert!(wb.redo(), "{line}");
                assert_eq!(number(&wb, label), set.0, "{line}");
            }
            (set, undone, depth)
        };
        let (with_boolean, with_number) = (run(boolean), run(numeric));
        assert_eq!(with_boolean, with_number, "{boolean}");
        // an angle stays an angle
        let ((_, kind, _), _, _) = with_boolean;
        assert_eq!(kind == Kind::Angle, label == "α", "{boolean}");
    }
}

#[test]
fn set_coords_moves_screen_objects_and_parse_reads_a_text() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "a = Slider(0, 10)\nb = $checkBox(true, _)\nf(x) = x\nP = (0, 0)",
    );
    wb.run_command("SetCoords(a, 100.6, 200.2)").unwrap();
    let a = wb.construction().id("a").unwrap();
    assert_eq!(
        wb.construction()
            .slider_position(a, wb.construction().slider_style(a)),
        (100.0, 200.0)
    );
    wb.run_command("SetCoords(P, 2, 3)").unwrap();
    wb.run_command("SetCoords(b, 5, 5)").unwrap();
    let b = wb.construction().id("b").unwrap();
    assert_eq!(wb.construction().checkbox_position(b), Some((5.0, 5.0)));
    wb.run_command("ParseToNumber(a, \"2 + 3\")").unwrap();
    assert_eq!(number(&wb, "a"), 5.0);
    wb.run_command("ParseToNumber(a, \"no number\")").unwrap();
    assert!(!wb.construction().value(a).is_defined());
    wb.run_command("ParseToFunction(f, \"x^2\")").unwrap();
    let f = wb.construction().id("f").unwrap();
    assert_eq!(wb.construction().function_value(f, 3.0), Some(9.0));
    let text = wb.snapshot_text();
    let mut again = Workbench::default();
    again.load_script(&text).unwrap();
    assert_eq!(
        again
            .construction()
            .function_value(again.construction().id("f").unwrap(), 3.0),
        Some(9.0)
    );
    assert!(again
        .construction()
        .slider_interval(again.construction().id("a").unwrap())
        .is_some());
    // A text that is no function makes the function undefined.
    wb.run_command("ParseToFunction(f, \"hello\")").unwrap();
    assert_eq!(wb.construction().function_value(f, 3.0), None);
}

#[test]
fn nested_commands_and_lists_stop_at_a_depth() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 0\nB = (0, 0)\nl = {\"Execute(l)\"}");
    wb.run_command("Execute(l)").unwrap_err();
    let deep = format!(
        "{}SetValue(a, 1){}",
        "Repeat(1, ".repeat(5000),
        ")".repeat(5000)
    );
    wb.attach_script("B", "click", &deep).unwrap();
    wb.click("B", None).unwrap();
    assert_eq!(number(&wb, "a"), 0.0);
    assert!(wb.notice.is_some());
    let list = format!("SetValue(a, {}1{})", "{".repeat(1500), "}".repeat(1500));
    assert!(wb.run_command(&list).is_err());
    // what real scripts nest runs
    wb.run_command("Repeat(2, Repeat(3, SetValue(a, a + 1)))")
        .unwrap();
    assert_eq!(number(&wb, "a"), 6.0);
}

#[test]
fn growing_texts_lists_and_replays_stop_within_the_bounds() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 0\nB = (0, 0)\nt = \"ab\"\nl = {1, 2}");
    wb.attach_script("B", "click", "Repeat(4000, SetValue(t, t + t))")
        .unwrap();
    wb.click("B", None).unwrap();
    wb.attach_script("B", "click", "Repeat(4000, SetValue(l, Join(l, l)))")
        .unwrap();
    wb.click("B", None).unwrap();
    wb.attach_script("B", "click", &"%0".repeat(30_000))
        .unwrap();
    wb.click("B", Some(&"x".repeat(1 << 20))).unwrap();
    wb.attach_script("B", "click", "UpdateConstruction(1000000000)")
        .unwrap();
    wb.click("B", None).unwrap();
    assert!(
        wb.construction()
            .text(wb.construction().id("t").unwrap())
            .unwrap()
            .len()
            <= 1 << 20
    );
}

#[test]
fn many_renames_and_deletions_stop_within_the_bounds() {
    let mut wb = Workbench::default();
    let points: String = (0..600)
        .map(|i| format!("P_{{{i}}} = ({i}, 0)\n"))
        .collect();
    allowed(&mut wb, &format!("{points}a = 0\nB = (0, 0)"));
    let lines: String = (0..1500)
        .map(|i| format!("Rename(a, \"b{i}\")\nRename(b{i}, \"a\")\n"))
        .collect();
    wb.attach_script("B", "click", &lines).unwrap();
    wb.click("B", None).unwrap();
    assert!(wb.notice.take().is_some());
    let lines: String = (0..1500).map(|i| format!("Delete(P_{{{i}}})\n")).collect();
    wb.attach_script("B", "click", &lines).unwrap();
    wb.click("B", None).unwrap();
    assert!(wb.notice.take().is_some());
}

#[test]
fn a_rename_follows_into_slider_bounds_and_undo() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "n = 5\na = Slider(0, n)\nA = (0, 0)\nB = (0, 0)\nC = A + (n, 1)\ns = Segment(A, C)",
    );
    wb.attach_script("B", "update", "SetValue(a, n)").unwrap();
    wb.run_command("Rename(n, \"count\")").unwrap();
    // the reference keeps the text of the scripts
    assert_eq!(
        wb.construction().object_scripts("B")[0].text,
        "SetValue(a, n)"
    );
    let n = wb.construction().id("count").unwrap();
    assert!(wb.set_number(n, 7.0));
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 9.0));
    assert_eq!(number(&wb, "a"), 7.0);
    let saved = wb.snapshot_text();
    let mut again = Workbench::default();
    again.load_script(&saved).unwrap();
    assert_eq!(number(&again, "a"), 7.0);
    assert!(wb.undo() && wb.undo() && wb.undo());
    assert!(wb.construction().id("n").is_some());
}

#[test]
fn a_rename_or_deletion_inside_a_drag_is_one_step() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "n = 5\nA = (0, 0)");
    wb.attach_script("A", "update", "Rename(n, \"m\")\nDelete(m)")
        .unwrap();
    let depth = wb.undo_depth().0;
    wb.begin_gesture();
    for i in 1..=4 {
        let a = wb.construction().id("A").unwrap();
        assert!(wb.move_point(a, f64::from(i), 0.0));
    }
    wb.end_gesture();
    assert_eq!(wb.undo_depth(), (depth + 1, 0));
    assert!(wb.undo());
    let c = wb.construction();
    assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x: 0.0, y: 0.0 });
    assert!(c.id("n").is_some());
}

#[test]
fn script_lines_inside_a_drag_are_one_step() {
    for script in ["c = x(A)", "SetValue(t, \"moved \" + x(A))"] {
        let mut wb = Workbench::default();
        allowed(&mut wb, "c = 0\nt = \"a\"\nA = (0, 0)");
        wb.attach_script("A", "update", script).unwrap();
        let depth = wb.undo_depth().0;
        let drag = |wb: &mut Workbench| {
            wb.begin_gesture();
            for i in 1..=4 {
                let a = wb.construction().id("A").unwrap();
                assert!(wb.move_point(a, f64::from(i), 0.0));
            }
        };
        let before = wb.snapshot_text();
        drag(&mut wb);
        wb.cancel_gesture();
        assert_eq!(wb.undo_depth().0, depth, "{script}");
        assert_eq!(wb.snapshot_text(), before, "{script}");
        drag(&mut wb);
        wb.end_gesture();
        assert_eq!(wb.undo_depth(), (depth + 1, 0), "{script}");
        assert!(wb.undo());
        assert_eq!(wb.snapshot_text(), before, "{script}");
    }
}

/// The document read again from the file it saves.
fn saved_and_reopened(wb: &Workbench) -> Workbench {
    let bytes = wb.export_ggb(None).unwrap();
    let mut again = Workbench::default();
    again.load_bytes(&bytes, "again.ggb").unwrap();
    again
}

#[test]
fn style_commands_are_one_step_and_survive_undo_and_a_saved_file() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "A = (1, 2)\nB = (4, 6)\nC = (5, 0)\ns = Segment(A, B)\nq = Polygon(A, B, C)",
    );
    wb.attach_script(
        "A",
        "click",
        "SetColor(s, \"#102030\")\nSetLineThickness(s, 9)\nSetLineStyle(s, 3)\n\
         SetLineOpacity(s, 0.5)\nSetDecoration(s, 10, 11)\nSetTrace(s, true)\n\
         SetCaption(s, \"side\")\nShowLabel(s, true)\nSetLayer(s, 4)\n\
         SetPointSize(q, 8)\nSetFilling(q, 0.5)\nSetDecoration(q, 5)\n\
         SetTooltipMode(s, 2)\nSetFixed(B, true, false)\nSetDynamicColor(B, x(A), 0, 1)",
    )
    .unwrap();
    let depth = wb.undo_depth();
    assert!(wb.click("A", None).unwrap());
    assert_eq!(wb.notice, None);
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    let check = |wb: &Workbench| {
        let style = wb.exported_style("s").unwrap();
        let line = style.line.unwrap();
        assert_eq!((line.kind, line.opacity), (20, Some(128)));
        assert_eq!(line.thickness, Some(9));
        assert_eq!(
            style.ends.map(|end| end.unwrap().xml_name()),
            ["diamond_outline", "diamond"]
        );
        assert_eq!((style.trace, style.layer), (Some(true), Some(4)));
        assert_eq!(
            (style.caption.as_str(), style.label_mode),
            ("side", Some(3))
        );
        assert_eq!(style.tooltip_mode, Some(2));
        let fill = wb.exported_style("q").unwrap();
        assert_eq!(fill.alpha, Some(0.5));
        assert_eq!(fill.fill.unwrap().pattern, 5);
        for vertex in ["A", "B", "C"] {
            assert_eq!(wb.exported_style(vertex).unwrap().point_size, Some(8));
        }
        let fixed = wb.exported_style("B").unwrap();
        assert_eq!(
            (fixed.fixed, fixed.selection_allowed),
            (Some(true), Some(false))
        );
        assert_eq!(fixed.dynamic_color.unwrap().red, "x(A)");
        let id = wb.construction().id("s").unwrap();
        let color = wb.construction().drawing_style(id).color;
        assert_eq!(color.or(style.color), Some([16, 32, 48]));
    };
    check(&wb);
    assert!(wb.undo());
    assert_eq!(wb.undo_depth(), (depth.0, 1));
    assert!(wb.exported_style("s").is_none_or(|s| s.trace.is_none()));
    assert!(wb.exported_style("q").is_none_or(|s| s.fill.is_none()));
    assert!(wb.redo());
    check(&wb);
    check(&saved_and_reopened(&wb));
    let mut again = Workbench::default();
    again.restore_text(&wb.snapshot_text()).unwrap();
    check(&again);
}

#[test]
fn a_style_command_that_changes_nothing_is_no_step() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "A = (1, 2)\nB = (4, 6)\ns = Segment(A, B)");
    let lines = [
        "SetColor(s, \"Red\")",
        "SetLineThickness(s, 4)",
        "SetLayer(s, 2)",
        "ShowLabel(s, true)",
        "HideLayer(2)",
    ];
    for line in lines {
        let depth = wb.undo_depth().0;
        wb.run_command(line).unwrap();
        assert_eq!(wb.undo_depth().0, depth + 1, "{line}");
        wb.run_command(line).unwrap();
        assert_eq!(wb.undo_depth().0, depth + 1, "{line}");
    }
}

#[test]
fn a_condition_set_by_a_script_is_undone_and_saved() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(0, 5)\nA = (1, 2)\nB = (3, 3)");
    let shown = |wb: &Workbench| wb.is_visible(wb.construction().id("A").unwrap());
    wb.run_command("SetConditionToShowObject(A, a > 2)")
        .unwrap();
    assert!(!shown(&wb));
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 3.0));
    assert!(shown(&wb));
    let again = saved_and_reopened(&wb);
    assert_eq!(again.visibility_condition("A"), Some("a > 2"));
    assert!(wb.undo() && wb.undo());
    assert!(shown(&wb));
    assert_eq!(wb.visibility_condition("A"), None);
    assert!(wb.redo());
    assert!(!shown(&wb));
    // A condition may read its object, as the reference allows.
    wb.run_command("SetConditionToShowObject(A, x(A) > 0)")
        .unwrap();
    assert!(shown(&wb));
    let again = saved_and_reopened(&wb);
    assert_eq!(again.visibility_condition("A"), Some("x(A) > 0"));
    assert!(wb.undo());
    assert_eq!(wb.visibility_condition("A"), Some("a > 2"));
}

#[test]
fn style_commands_inside_a_drag_are_part_of_its_step() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "A = (1, 2)\nB = (4, 6)\ns = Segment(A, B)");
    wb.attach_script("A", "update", "SetLineThickness(s, 8)\nHideLayer(0)")
        .unwrap();
    let depth = wb.undo_depth().0;
    let a = wb.construction().id("A").unwrap();
    wb.begin_gesture();
    for x in 2..6 {
        assert!(wb.move_point(a, f64::from(x), 2.0));
    }
    wb.end_gesture();
    assert_eq!(wb.undo_depth().0, depth + 1);
    let s = wb.construction().id("s").unwrap();
    assert!(!wb.is_visible(s));
    assert!(wb.undo());
    let s = wb.construction().id("s").unwrap();
    assert!(wb.is_visible(s));
    assert_eq!(wb.construction().drawing_style(s).line_thickness, 5);
}

#[test]
fn an_animation_started_by_a_script_plays() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(0, 5)\nb = true");
    let depth = wb.undo_depth().0;
    wb.run_command("StartAnimation(a)").unwrap();
    assert!(wb.construction().is_animating());
    assert_eq!(wb.undo_depth().0, depth + 1);
    assert!(wb.animate(30.0));
    wb.run_command("StartAnimation(false)").unwrap();
    assert!(!wb.construction().is_animating());
    assert!(wb.construction().has_animations());
    wb.run_command("StartAnimation(a, false)").unwrap();
    assert!(!wb.construction().has_animations());
}

#[test]
fn a_stopped_slider_resumes_in_the_direction_of_its_last_bounce() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(-10, 10, 0.1)");
    wb.run_command("SetValue(a, 10)").unwrap();
    wb.run_command("StartAnimation(a, true)").unwrap();
    wb.animate(30.0);
    wb.animate(30.0);
    assert!(number(&wb, "a") < 10.0);
    wb.run_command("StartAnimation(a, false)").unwrap();
    wb.run_command("SetValue(a, 0)").unwrap();
    wb.run_command("StartAnimation(a, true)").unwrap();
    wb.animate(30.0);
    assert!(number(&wb, "a") < 0.0);
}

#[test]
fn a_script_plays_an_angle_slider_by_its_increment() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "α = Slider(0°, 90°, 15°)");
    let alpha = wb.construction().id("α").unwrap();
    wb.run_command("StartAnimation(α)").unwrap();
    assert!(wb.construction().is_animating());
    let mut frames = 0;
    while !wb.animate(30.0) {
        frames += 1;
        assert!(frames < 100, "the angle does not move");
    }
    let geo_kernel::Value::Number(value) = wb.construction().value(alpha) else {
        panic!("α is undefined");
    };
    assert!((value - 15f64.to_radians()).abs() < 1e-9, "{value}");
    assert!(matches!(
        wb.construction().def(alpha),
        geo_kernel::Def::Angle(_)
    ));
}

#[test]
fn file_and_script_zoom_follow_the_window_scale_limits() {
    use crate::app::{App, OwnerRules};
    use crate::view::ScaleLimits;

    for scale in [1e-10, 1e12] {
        let mut wb = Workbench::default();
        allowed(&mut wb, "B = (0, 0)");
        let bytes = wb
            .export_ggb(Some(FileView {
                scale: [scale; 2],
                origin: [400.0, 300.0],
                ..Default::default()
            }))
            .unwrap();
        let mut wb = Workbench::default();
        wb.load_bytes(&bytes, "zoom.ggb").unwrap();
        wb.set_scripts_allowed(true);
        assert_eq!(wb.current_view().xscale, scale);
        wb.attach_script("B", "click", "ZoomIn(2)").unwrap();
        wb.click("B", None).unwrap();
        assert_eq!(wb.current_view().xscale, 2.0 * scale);
        assert_eq!(wb.current_view().yscale, 2.0 * scale);
    }

    let mut wb = Workbench::default();
    allowed(&mut wb, "B = (0, 0)");
    wb.attach_script("B", "click", "ZoomIn(2)").unwrap();
    let mut app = App::new(wb, None);
    let mut rules = OwnerRules::OURS;
    rules.scale_limits = ScaleLimits {
        min: 1.0,
        max: 50.0,
    };
    app.set_rules(rules);
    app.wb.click("B", None).unwrap();
    assert_eq!(app.wb.current_view().xscale, 50.0);
}

#[test]
fn view_commands_are_one_step_with_the_objects_they_change() {
    use crate::app::Decor;
    use crate::view::Camera;
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1\nB = (0, 0)");
    let start = Camera::uniform(1.0, 2.0, 50.0);
    wb.set_camera(start);
    wb.set_view_size(800.0, 600.0);
    wb.set_decor(Decor {
        grid: true,
        axes: true,
    });
    wb.attach_script(
        "B",
        "click",
        "SetValue(a, 5)\nZoomIn(2)\nCenterView((3, 4))\nShowAxes(false)\nShowGrid(false)",
    )
    .unwrap();
    let depth = wb.undo_depth();
    wb.click("B", None).unwrap();
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    let end = wb.current_view();
    assert_eq!((end.cx, end.cy), (3.0, 4.0));
    assert!((end.xscale - 100.0).abs() < 1e-9);
    // The window reports the old view until it has taken over the new one.
    wb.set_camera(start);
    assert_eq!(wb.take_restored_view(), Some(end));
    assert!(wb.take_restored_decor().is_some());
    wb.set_camera(end);
    wb.set_decor(wb.decor());
    assert!(wb.undo());
    assert_eq!(wb.current_view(), start);
    assert_eq!((wb.decor().axes, wb.decor().grid), (true, true));
    assert_eq!(number(&wb, "a"), 1.0);
    assert!(wb.redo());
    assert_eq!(wb.current_view(), end);
    assert_eq!((wb.decor().axes, wb.decor().grid), (false, false));
    assert_eq!(number(&wb, "a"), 5.0);

    let (width, height) = wb.view_size();
    let bytes = wb
        .export_ggb(Some(FileView {
            size: [800, 600],
            origin: [
                0.5 * width - end.cx * end.xscale,
                0.5 * height + end.cy * end.yscale,
            ],
            scale: [end.xscale, end.yscale],
            axes: [wb.decor().axes; 2],
            grid: wb.decor().grid,
        }))
        .unwrap();
    let mut again = Workbench::default();
    again.load_bytes(&bytes, "again.ggb").unwrap();
    let saved = again.current_view();
    assert!((saved.cx - 3.0).abs() < 1e-9 && (saved.xscale - 100.0).abs() < 1e-9);
    assert_eq!((again.decor().axes, again.decor().grid), (false, false));
}

#[test]
fn a_script_that_only_moves_the_view_is_a_step_that_replays_nothing() {
    use crate::view::Camera;
    let mut wb = Workbench::default();
    allowed(&mut wb, "B = (0, 0)");
    wb.set_camera(Camera::STANDARD);
    wb.attach_script("B", "click", "Pan(50, 0)\nPan(0, 100)")
        .unwrap();
    let (depth, rebuilds) = (wb.undo_depth(), wb.rebuilds());
    wb.click("B", None).unwrap();
    assert_eq!(wb.current_view(), Camera::uniform(-1.0, -2.0, 50.0));
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert!(wb.undo());
    assert_eq!(wb.current_view(), Camera::STANDARD);
    assert!(wb.redo());
    assert_eq!(wb.current_view(), Camera::uniform(-1.0, -2.0, 50.0));
    assert_eq!(wb.rebuilds(), rebuilds);
    // Nothing changed: no step.
    wb.attach_script("B", "click", "Pan(0, 0)\nZoomIn(0, B)")
        .unwrap();
    let depth = wb.undo_depth();
    wb.click("B", None).unwrap();
    assert_eq!(wb.undo_depth(), depth);
}

#[test]
fn a_view_command_inside_a_drag_belongs_to_the_drag() {
    use crate::app::Decor;
    use crate::view::Camera;
    let mut wb = Workbench::default();
    allowed(&mut wb, "A = (0, 0)");
    wb.set_camera(Camera::STANDARD);
    wb.set_decor(Decor {
        grid: true,
        axes: true,
    });
    wb.attach_script("A", "update", "CenterView(A)\nShowGrid(x(A) < 2)")
        .unwrap();
    let depth = wb.undo_depth();
    let a = wb.construction().id("A").unwrap();
    wb.begin_gesture();
    wb.move_point(a, 1.0, 1.0);
    wb.move_point(a, 3.0, 1.0);
    wb.end_gesture();
    assert_eq!(wb.current_view(), Camera::uniform(3.0, 1.0, 50.0));
    assert!(!wb.decor().grid);
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert!(wb.undo());
    assert_eq!(wb.current_view(), Camera::STANDARD);
    assert!(wb.decor().grid);
    // A drag that is taken back takes the view back too.
    wb.begin_gesture();
    let a = wb.construction().id("A").unwrap();
    wb.move_point(a, 4.0, 4.0);
    assert!(!wb.decor().grid);
    wb.cancel_gesture();
    assert_eq!(wb.current_view(), Camera::STANDARD);
    assert!(wb.decor().grid);
    assert_eq!(wb.undo_depth().0, depth.0);
}

#[test]
fn select_objects_reaches_the_selection_of_the_window() {
    let mut app = crate::app::App::new(Workbench::default(), None);
    allowed(&mut app.wb, "A = (0, 0)\nB = (1, 1)\nC = (2, 0)");
    app.wb
        .attach_script("A", "click", "SelectObjects(A, C)")
        .unwrap();
    let depth = app.wb.undo_depth();
    app.wb.click("A", None).unwrap();
    app.take_script_view();
    let labels: Vec<_> = app.property_selection.iter().cloned().collect();
    assert_eq!(labels, ["A", "C"]);
    assert_eq!(app.wb.selected, app.wb.construction().id("C"));
    assert_eq!(app.wb.undo_depth(), depth);
    app.wb
        .attach_script("A", "click", "SelectObjects()")
        .unwrap();
    app.wb.click("A", None).unwrap();
    app.take_script_view();
    assert!(app.wb.selected.is_none() && app.property_selection.is_empty());

    app.wb.run_line("n = 2").unwrap();
    app.wb.run_line("box = InputBox(n)").unwrap();
    app.wb.run_command("SelectObjects(A, box)").unwrap();
    app.take_script_view();
    assert_eq!(app.wb.selected, app.wb.construction().id("A"));
    assert_eq!(app.wb.take_script_input_box_focus().as_deref(), Some("box"));
}

/// The recording `typed-select` through the input row: the next frame takes
/// the selection over, and the undo and the redo of the step keep it.
#[test]
fn a_typed_selection_stays_through_the_undo_and_redo_of_its_step() {
    let mut app = crate::app::App::new(Workbench::default(), None);
    let submit = |app: &mut crate::app::App, line: &str| {
        app.set_input_draft(line.into());
        app.submit_input();
        assert_eq!(app.input_error, None, "{line}");
        app.take_script_view();
    };
    for line in [
        "A=(0,0)",
        "B=(4,0)",
        "C=(1,3)",
        "f=Line(A,B)",
        "g=Line(B,C)",
    ] {
        submit(&mut app, line);
    }
    let depth = app.wb.undo_depth().0;
    submit(&mut app, "SelectObjects(C,f)");
    assert_eq!(app.selected_labels(), ["C", "f"], "typed");
    assert_eq!(app.wb.selected, app.wb.construction().id("f"));
    assert_eq!(app.wb.undo_depth(), (depth + 1, 0));

    assert!(app.undo());
    app.take_script_view();
    assert_eq!(app.wb.undo_depth(), (depth, 1));
    assert_eq!(app.selected_labels(), ["C", "f"], "undo");
    assert!(app.redo());
    app.take_script_view();
    assert_eq!(app.wb.undo_depth(), (depth + 1, 0));
    assert_eq!(app.selected_labels(), ["C", "f"], "redo");
    assert_eq!(app.wb.selected, app.wb.construction().id("f"));
    assert!(app.wb.construction().id("g").is_some());
}

#[test]
fn set_perspective_can_open_and_close_properties() {
    let mut app = crate::app::App::new(Workbench::default(), None);
    app.wb.run_line("A = (0, 0)").unwrap();
    app.wb.run_line("SelectObjects(A)").unwrap();
    app.wb.run_line("SetPerspective(\"GP\")").unwrap();
    app.take_script_view();
    assert!(app.properties.is_some());
    app.wb.run_line("SetPerspective(\"-P\")").unwrap();
    app.take_script_view();
    assert!(app.properties.is_none());
}

#[test]
fn set_coords_moves_screen_and_world_images() {
    use geo_kernel::kernel::image::{ImageCorner, ImagePlacement};

    let mut wb = Workbench::default();
    wb.load_bytes(
        include_bytes!("../../../../../golden/ggb/saved/saved-images-001.ggb"),
        "images.ggb",
    )
    .unwrap();
    wb.run_line("SetCoords(fixedImage, 53.75, 79.9)").unwrap();
    wb.run_line("SetCoords(worldImage, 3.25, 2.5)").unwrap();
    wb.run_line("SetCoords(anchoredImage, 1.5, 2.5)").unwrap();

    let archive = wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&archive, "images.ggb").unwrap();
    let c = reopened.construction();
    let placement = |label| c.image(c.id(label).unwrap()).unwrap().placement;
    assert_eq!(
        placement("fixedImage"),
        ImagePlacement::Screen([53.0, 79.0])
    );
    assert_eq!(
        placement("worldImage"),
        ImagePlacement::World {
            corners: [
                Some(ImageCorner::Coordinates([3.25, 2.5])),
                Some(ImageCorner::Coordinates([5.0, 1.0])),
                None,
            ],
            centered: false,
            screen_coords: false,
        }
    );
    assert_eq!(
        c.value(c.id("A").unwrap()),
        geo_kernel::Value::Point { x: 1.5, y: 2.5 }
    );
}

#[test]
fn controls_made_by_a_script_survive_undo_redo_and_a_saved_file() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "A = (1, 2)\nn = 3\nB = (0, 0)");
    wb.attach_script(
        "B",
        "click",
        "Button(\"a = b\")\nc = Checkbox(\"Show\", {A})\nInputBox(n)\n\
         s = Slider(0, 8, 2, 1, 150, false, false, false, true)",
    )
    .unwrap();
    let labels = ["button1", "c", "InputBox1", "s"];
    let depth = wb.undo_depth();
    assert!(wb.click("B", None).unwrap(), "{:?}", wb.notice);
    assert_eq!(wb.notice, None);
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    let check = |wb: &Workbench| {
        let c = wb.construction();
        let id = |label: &str| c.id(label).expect(label);
        assert_eq!(c.control(id("button1")).unwrap().caption, "a = b");
        assert_eq!(c.kind(id("c")), Kind::Boolean);
        assert_eq!(wb.visibility_condition("A"), Some("c"));
        assert_eq!(c.def(id("InputBox1")), Def::InputBox(Some(id("n"))));
        assert_eq!(c.slider_interval(id("s")), Some((0.0, 8.0)));
        let style = c.slider_style(id("s"));
        assert_eq!((style.width, style.horizontal), (150.0, false));
        assert!(c.is_random_slider(id("s")));
    };
    check(&wb);
    assert!(wb.undo());
    assert!(labels.iter().all(|l| wb.construction().id(l).is_none()));
    assert_eq!(wb.visibility_condition("A"), None);
    assert!(wb.redo());
    check(&wb);
    check(&saved_and_reopened(&wb));
}

#[test]
fn set_value_replaces_one_element_of_a_free_list() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "l = {1, 2, 3}\ns = Sum(l)\nd = 2 s\nB = (0, 0)");
    wb.attach_script("B", "click", "SetValue(l, 2, 10)\nSetValue(l, 4, 20)")
        .unwrap();
    wb.click("B", None).unwrap();
    assert_eq!(number(&wb, "s"), 34.0);
    let again = saved_and_reopened(&wb);
    assert_eq!(number(&again, "s"), 34.0);
    assert!(wb.undo());
    assert_eq!(number(&wb, "s"), 6.0);
    assert!(wb.redo());
    assert_eq!(number(&wb, "s"), 34.0);
    // The undefined number undefines an expression for good.
    wb.run_command("SetValue(d, ?)").unwrap();
    wb.run_command("SetValue(l, 1, 5)").unwrap();
    let d = wb.construction().id("d").unwrap();
    assert_eq!(wb.construction().value(d), geo_kernel::Value::Undefined);
}

#[test]
fn media_commands_check_their_arguments_and_change_nothing() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "f(x) = x\nA = (1, 1)\nt = \"hi\"\nb = true");
    let before = wb.snapshot_text();
    let depth = wb.undo_depth();
    for line in [
        "PlaySound(t)",
        "PlaySound(b)",
        "PlaySound(60, 1)",
        "PlaySound(\"C\", 0)",
        "PlaySound(f, 0, 1)",
        "PlaySound(f, 0, 1, 44100, 16)",
        "ReadText(t)",
        "StartRecord(b)",
        "SetSeed(7)",
    ] {
        assert!(wb.run_command(line).is_ok(), "{line}");
    }
    for line in [
        "PlaySound()",
        "PlaySound(A)",
        "PlaySound(t, A)",
        "PlaySound(A, 1, 2)",
        "PlaySound(f, 1, 2, 3)",
        "ReadText(A)",
        "StartRecord(A)",
        "SetSeed(A)",
    ] {
        assert!(wb.run_command(line).is_err(), "{line}");
    }
    assert_eq!(wb.snapshot_text(), before);
    assert_eq!(wb.undo_depth(), depth);
}

#[test]
fn a_drag_end_script_belongs_to_a_step_that_holds_the_document() {
    for deferred in [false, true] {
        let mut wb = Workbench::default();
        allowed(&mut wb, "A = (0, 0)\nn = 0");
        wb.attach_script("A", "dragEnd", "SetValue(n, n + 1)\nB = A + (1, 0)")
            .unwrap();
        let depth = wb.undo_depth().0;
        let before = wb.snapshot_text();
        if deferred {
            wb.defer_scripts();
        }
        wb.begin_gesture();
        let a = wb.construction().id("A").unwrap();
        for i in 1..=3 {
            assert!(wb.move_point(a, f64::from(i), 0.0));
        }
        assert_eq!(number(&wb, "n"), 0.0);
        wb.end_drag(Some(a), true);
        wb.run_deferred_scripts();
        assert!(!wb.gesture_open());
        assert_eq!(number(&wb, "n"), 1.0);
        assert_eq!(wb.undo_depth(), (depth + 1, 0));
        let after = wb.snapshot_text();
        assert!(wb.undo());
        assert_eq!(wb.snapshot_text(), before);
        assert!(wb.redo());
        assert_eq!(wb.snapshot_text(), after);
        let mut again = saved_and_reopened(&wb);
        assert_eq!(number(&again, "n"), 1.0);
        again.set_scripts_allowed(true);
        again.begin_gesture();
        let a = again.construction().id("A").unwrap();
        // A drag that moved nothing and one that keeps no step leave the
        // change of the script to the next step.
        again.end_drag(Some(a), true);
        assert_eq!((number(&again, "n"), again.undo_depth().0), (2.0, 0));
        again.begin_gesture();
        let a = again.construction().id("A").unwrap();
        again.move_point(a, 5.0, 5.0);
        again.end_drag(Some(a), false);
        assert_eq!((number(&again, "n"), again.undo_depth().0), (3.0, 0));
        again.run_line("C = (1, 2)").unwrap();
        assert!(again.undo());
        assert_eq!(number(&again, "n"), 1.0);
        again.set_scripts_allowed(false);
        again.begin_gesture();
        again.end_drag(again.construction().id("A"), true);
        assert_eq!(number(&again, "n"), 1.0);
    }
}

#[test]
fn a_change_script_is_kept_and_only_an_input_box_has_one() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "n = 1\nA = (0, 0)");
    wb.run_command("field = InputBox(n)").unwrap();
    assert!(wb.attach_script("A", "change", "SetValue(n, 2)").is_err());
    wb.attach_script("field", "change", "SetValue(n, 2)")
        .unwrap();
    let again = saved_and_reopened(&wb);
    let kept = again.construction().ggbscript("field", "change").unwrap();
    assert_eq!(kept.text, "SetValue(n, 2)");
    assert!(wb.undo());
    assert!(wb.construction().ggbscript("field", "change").is_none());
}

#[test]
fn the_scripts_of_an_animation_run_are_one_step() {
    for deferred in [false, true] {
        let mut wb = Workbench::default();
        allowed(&mut wb, "a = Slider(0, 5, 0.01)\nn = 0\nm = 0");
        wb.attach_script("a", "update", "SetValue(n, n + 1)")
            .unwrap();
        wb.run_command("StartAnimation(a)").unwrap();
        let depth = wb.undo_depth().0;
        let frames = |wb: &mut Workbench, count: usize| {
            for _ in 0..count {
                if deferred {
                    wb.defer_scripts();
                }
                assert!(wb.animate(30.0));
                wb.run_deferred_scripts();
            }
        };
        frames(&mut wb, 5);
        assert_eq!(number(&wb, "n"), 5.0);
        assert_eq!(wb.undo_depth(), (depth + 1, 0));
        // A change by hand in the run is a step of its own; the frames that
        // follow record none.
        let m = wb.construction().id("m").unwrap();
        assert!(wb.set_number(m, 3.0));
        frames(&mut wb, 5);
        assert_eq!(wb.undo_depth(), (depth + 2, 0));
        assert!(wb.undo());
        assert_eq!((number(&wb, "n"), number(&wb, "m")), (5.0, 0.0));
        assert!(wb.is_animating());
        assert!(wb.undo());
        assert_eq!(number(&wb, "n"), 0.0);
        assert!(wb.redo() && wb.redo());
        assert_eq!((number(&wb, "n"), number(&wb, "m")), (10.0, 3.0));
        // The next run has a step of its own.
        wb.set_animation_running(false);
        assert!(!wb.animate(30.0));
        wb.set_animation_running(true);
        let depth = wb.undo_depth().0;
        frames(&mut wb, 3);
        assert_eq!((number(&wb, "n"), wb.undo_depth().0), (13.0, depth + 1));
        assert_eq!(number(&saved_and_reopened(&wb), "n"), 13.0);
        assert!(wb.undo());
        assert_eq!(number(&wb, "n"), 10.0);
    }
}

#[test]
fn a_frame_stays_within_the_bounds_of_an_event() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(0, 5, 0.01)\nn = 0");
    wb.attach_script("a", "update", "Repeat(100000, SetValue(n, n + 1))")
        .unwrap();
    wb.run_command("StartAnimation(a)").unwrap();
    assert!(wb.animate(30.0));
    assert!(number(&wb, "n") <= MAX_LINES as f64);
    assert!(wb.notice.take().is_some());
    // The failed script leaves the update scripts blocked: the animation
    // plays on without them.
    let n = number(&wb, "n");
    assert!(wb.animate(30.0));
    assert!(wb.notice.is_none());
    assert_eq!(number(&wb, "n"), n);
}

#[test]
fn frames_of_a_document_without_consent_run_no_script() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(0, 5, 0.01)\nn = 0");
    wb.attach_script("a", "update", "SetValue(n, n + 1)")
        .unwrap();
    wb.run_command("StartAnimation(a)").unwrap();
    wb.set_scripts_allowed(false);
    let depth = wb.undo_depth();
    assert!(wb.animate(30.0));
    assert_eq!((number(&wb, "n"), wb.undo_depth()), (0.0, depth));
}

#[test]
fn a_frame_that_moves_the_view_each_time_is_one_step() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(0, 5, 0.01)");
    wb.set_camera(crate::view::Camera::STANDARD);
    wb.attach_script("a", "update", "Pan(1, 0)").unwrap();
    wb.run_command("StartAnimation(a)").unwrap();
    let depth = wb.undo_depth().0;
    for _ in 0..4 {
        assert!(wb.animate(30.0));
    }
    assert_ne!(wb.current_view(), crate::view::Camera::STANDARD);
    assert_eq!(wb.undo_depth().0, depth + 1);
    assert!(wb.undo());
    assert_eq!(wb.current_view(), crate::view::Camera::STANDARD);
}

#[test]
fn an_edited_script_is_one_step_and_lifts_the_block_of_the_failed_one() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "a = 1\nb = true\nA = (0, 0)\nB = A + (1, 1)\nn = 0",
    );
    let offered = |wb: &Workbench, label: &str| {
        let id = wb.construction().id(label).unwrap();
        EVENTS.map(|event| wb.offers_script(id, event))
    };
    assert_eq!(offered(&wb, "A"), [true, true, true, false]);
    assert_eq!(offered(&wb, "a"), [false, true, false, false]);
    assert_eq!(offered(&wb, "b"), [false, true, false, false]);
    assert!(wb.edit_script("a", "click", "SetValue(n, 1)").is_err());
    assert!(wb.edit_script("q", "click", "SetValue(n, 1)").is_err());
    let depth = wb.undo_depth().0;
    wb.edit_script("a", "update", "SetValue(q, 1)").unwrap();
    wb.edit_script("a", "update", "SetValue(q, 1)").unwrap();
    assert_eq!(wb.undo_depth().0, depth + 1);
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 2.0));
    assert!(wb.notice.take().is_some());
    wb.edit_script("a", "update", "SetValue(n, a)").unwrap();
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 3.0));
    assert_eq!(number(&wb, "n"), 3.0);
    assert_eq!(
        saved_and_reopened(&wb).object_script("a", "update"),
        ObjectScript::Ggb("SetValue(n, a)")
    );
    wb.edit_script("a", "update", "").unwrap();
    assert_eq!(wb.object_script("a", "update"), ObjectScript::Ggb(""));
    assert!(wb.undo());
    assert_eq!(
        wb.object_script("a", "update"),
        ObjectScript::Ggb("SetValue(n, a)")
    );
}

#[test]
fn frames_after_an_undo_or_a_cancelled_drag_have_a_step_of_their_own() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(0, 5, 0.01)\nn = 0\nA = (0, 0)");
    wb.attach_script("a", "update", "SetValue(n, n + 1)")
        .unwrap();
    wb.run_command("StartAnimation(a)").unwrap();
    let depth = wb.undo_depth().0;
    assert!(wb.animate(30.0) && wb.animate(30.0));
    assert!(wb.undo());
    assert_eq!((number(&wb, "n"), wb.undo_depth()), (0.0, (depth, 1)));
    assert!(wb.animate(30.0) && wb.animate(30.0));
    assert_eq!((number(&wb, "n"), wb.undo_depth()), (2.0, (depth + 1, 0)));
    assert!(wb.undo() && wb.redo());
    assert_eq!(number(&wb, "n"), 2.0);
    assert!(wb.animate(30.0));
    assert_eq!(wb.undo_depth(), (depth + 2, 0));
    // A drag takes the frames in, and its cancel takes them back.
    wb.set_animation_running(false);
    wb.set_animation_running(true);
    let depth = wb.undo_depth().0;
    wb.begin_gesture();
    let a = wb.construction().id("A").unwrap();
    assert!(wb.move_point(a, 1.0, 1.0));
    assert!(wb.animate(30.0) && wb.animate(30.0));
    assert_eq!((number(&wb, "n"), wb.undo_depth().0), (5.0, depth + 1));
    wb.cancel_gesture();
    assert_eq!((number(&wb, "n"), wb.undo_depth().0), (3.0, depth));
    assert!(wb.animate(30.0) && wb.animate(30.0));
    assert_eq!((number(&wb, "n"), wb.undo_depth().0), (5.0, depth + 1));
    assert!(wb.undo());
    assert_eq!(number(&wb, "n"), 3.0);
}

#[test]
fn a_drag_without_a_step_belongs_with_its_scripts_to_the_next_one() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "A = (0, 0)\nn = 0\nm = 0");
    wb.attach_script("A", "update", "SetValue(m, m + 1)")
        .unwrap();
    wb.attach_script("A", "dragEnd", "SetValue(n, n + 1)")
        .unwrap();
    let depth = wb.undo_depth().0;
    wb.defer_scripts();
    wb.begin_gesture();
    let a = wb.construction().id("A").unwrap();
    assert!(wb.move_point(a, 1.0, 1.0));
    wb.end_drag(Some(a), false);
    wb.run_deferred_scripts();
    assert_eq!((number(&wb, "n"), number(&wb, "m")), (1.0, 1.0));
    assert_eq!(wb.undo_depth().0, depth);
    wb.run_line("B = (1, 1)").unwrap();
    assert!(wb.undo());
    assert_eq!((number(&wb, "n"), number(&wb, "m")), (0.0, 0.0));
}

/// The journal joins the values a run of frames sets one object to; a script
/// that sets more of them, or defines one anew, adds its lines to the journal.
#[test]
fn a_long_animation_is_undone_and_saved() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = Slider(0, 5, 0.01)\nn = 0\nA = (0, 0)");
    wb.attach_script("a", "update", "SetValue(n, n + 1)")
        .unwrap();
    wb.run_command("StartAnimation(a)").unwrap();
    wb.animate(30.0);
    let length = wb.snapshot_text().len();
    for _ in 0..200 {
        wb.animate(30.0);
    }
    assert!(wb.snapshot_text().len() <= length + 8);
    wb.attach_script("a", "update", "SetValue(n, n + 1)\nSetCoords(A, a, n)")
        .unwrap();
    let (depth, n) = (wb.undo_depth().0, number(&wb, "n"));
    for _ in 0..2000 {
        wb.animate(30.0);
    }
    assert_eq!(wb.undo_depth().0, depth);
    // the frames at the ends of the interval may change nothing
    let end = number(&wb, "n");
    assert!(end > n + 1900.0);
    assert_eq!(number(&saved_and_reopened(&wb), "n"), end);
    assert!(wb.undo());
    assert_eq!(number(&wb, "n"), n);
}

#[test]
fn a_turtle_keeps_its_path_until_the_construction_is_read_again() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1");
    let steps = |wb: &Workbench, label: &str| {
        let c = wb.construction();
        c.turtle(c.id(label).unwrap()).unwrap().steps().len()
    };
    wb.run_command("T = Turtle()").unwrap();
    wb.run_command("TurtleForward(T, 2)").unwrap();
    let depth = wb.undo_depth();
    // nothing that is saved changes
    wb.run_command("TurtleLeft(T, pi / 2)").unwrap();
    wb.run_command("TurtleUp(T)").unwrap();
    wb.run_command("StartAnimation(T, false)").unwrap();
    assert_eq!(wb.undo_depth(), depth);
    let walked = steps(&wb, "T");
    wb.run_command("Delete(a)").unwrap();
    wb.run_command("Rename(T, \"U\")").unwrap();
    assert_eq!(steps(&wb, "U"), walked);
    let u = wb.construction().id("U").unwrap();
    assert!(!wb.construction().animation(u).unwrap().playing);
    assert!(wb.undo());
    assert_eq!(steps(&wb, "T"), 5);
    let t = wb.construction().id("T").unwrap();
    assert_eq!(
        wb.construction().value(t),
        geo_kernel::Value::Point { x: 2.0, y: 0.0 }
    );
    assert!(wb.construction().animation(t).unwrap().playing);
}

#[test]
fn a_turtle_script_stops_at_the_bounds() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "T = Turtle()\nB = (0, 0)");
    wb.attach_script("B", "click", "Repeat(100000, \"TurtleLeft(T, 1)\")")
        .unwrap();
    wb.click("B", None).unwrap();
    assert!(wb.notice.take().is_some());
    let id = wb.construction().id("T").unwrap();
    assert!(wb.construction().turtle(id).unwrap().steps().len() <= MAX_LINES + 5);
    // one script that fills the path: the rest is reported and changes nothing
    let full = geo_kernel::kernel::turtle::MAX_TURTLE_COMMANDS;
    let mut error = None;
    for _ in 0..full {
        error = wb.run_command("TurtleUp(T)").err();
        if error.is_some() {
            break;
        }
    }
    assert!(error.is_some_and(|e| e.contains("steps")));
    assert!(wb.run_command("SetCoords(T, 1, 1)").is_err());
    assert!(wb.run_command("U = Turtle()").is_ok());
    assert!(wb.construction().turtle(id).unwrap().steps().len() <= full);
}

#[test]
fn ticking_animating_on_a_turtle_starts_the_timer() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1");
    wb.run_command("T = Turtle()").unwrap();
    wb.run_command("TurtleForward(T, 2)").unwrap();
    wb.run_command("StartAnimation(T, false)").unwrap();
    assert!(!wb.construction().animation_running());
    wb.edit_property(
        &["T".to_owned()],
        crate::properties::Field::Animating,
        "true",
        None,
    )
    .unwrap();
    assert!(wb.construction().animation_running());
}

#[test]
fn a_selected_element_is_kept_by_the_journal_and_the_file() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "L = {5, 6, 7}");
    wb.run_command("SetValue(L, 3)").unwrap();
    let index = |wb: &Workbench| wb.selected_index(wb.construction().id("L").unwrap());
    assert_eq!(index(&wb), 2);
    let mut copy = Workbench::default();
    copy.restore_text(&wb.snapshot_text()).unwrap();
    assert_eq!(index(&copy), 2);
    let mut read = Workbench::default();
    read.load_bytes(&wb.export_ggb(None).unwrap(), "file")
        .unwrap();
    assert_eq!(index(&read), 2);
    // The first element leaves no tag.
    read.set_scripts_allowed(true);
    read.run_command("SetValue(L, 1)").unwrap();
    let bytes = read.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(!xml.contains("selectedIndex"));
    for value in ["1e300", "-1e300", "Infinity", "2147483649"] {
        wb.run_command(&format!("SetValue(L, {value})")).unwrap();
        assert_eq!(index(&wb), 0, "{value}");
    }
}

#[test]
fn a_typed_scripting_command_runs_without_the_consent_its_scripts_need() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1\nc = 0\nB = (0, 0)");
    wb.attach_script("a", "update", "SetValue(c, c + 1)")
        .unwrap();
    wb.attach_script("B", "click", "SetValue(c, 10)").unwrap();
    wb.set_scripts_allowed(false);
    let depth = wb.undo_depth();
    // The user typed it: it runs, and is one undo step.
    wb.run_line("SetValue(a, 3)").unwrap();
    assert_eq!(number(&wb, "a"), 3.0);
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    // The scripts of the file still wait for the consent.
    assert_eq!(number(&wb, "c"), 0.0);
    wb.run_line("RunClickScript(B)").unwrap();
    assert_eq!(number(&wb, "c"), 0.0);
    // the typed command ran no script and is a step all the same
    assert_eq!(wb.undo_depth(), (depth.0 + 2, 0));
    assert!(wb.undo());
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 1));
    assert_eq!((number(&wb, "a"), number(&wb, "c")), (3.0, 0.0));
    assert!(wb.undo());
    assert_eq!(wb.undo_depth(), (depth.0, 2));
    assert_eq!(number(&wb, "a"), 1.0);
    // With the consent, the update script follows the typed command.
    wb.set_scripts_allowed(true);
    wb.run_line("SetValue(a, 4)").unwrap();
    assert_eq!((number(&wb, "a"), number(&wb, "c")), (4.0, 1.0));
    assert!(wb.undo());
    assert_eq!((number(&wb, "a"), number(&wb, "c")), (1.0, 0.0));
    // A failed command is the error of the input bar.
    assert!(wb.run_line("SetValue(a)").is_err());
    // A slider with a width and a free copy are typed lines too.
    wb.run_line("s = Slider(0, 5, 1, 1, 200)").unwrap();
    wb.run_line("d = CopyFreeObject(a)").unwrap();
    assert_eq!(number(&wb, "d"), 1.0);
}

#[test]
fn a_free_copy_of_a_list_keeps_the_values_of_its_functions() {
    let mut wb = Workbench::default();
    for line in [
        "a = 1",
        "f(x, y) = 3a + x + y",
        "g(x) = a x",
        "L = {f, g}",
        "M = CopyFreeObject(L)",
        "a = 2",
    ] {
        wb.run_line(line).unwrap();
    }
    // `GeoList.copy` copies each function with the tree of its value
    let c = wb.construction();
    let list = c.elements(c.id("M").unwrap()).unwrap();
    let [nvar, function] = [0, 1].map(|k| list.object_at(k).unwrap());
    assert_eq!(c.kind(nvar), Kind::FunctionNVar);
    assert_eq!(c.function_value_xy(nvar, 1.0, 2.0), Some(6.0));
    assert_eq!(c.function_value(function, 5.0), Some(5.0));
    assert_eq!(wb.definition("M"), Some("{(3 * 1) + x + y, (1 * x)}"));
}

#[test]
fn an_element_of_a_literal_list_of_functions_survives_a_saved_file() {
    let mut wb = Workbench::default();
    for line in [
        "f = Element({x y, x + y}, 2)",
        "g = Element({x y}, 2)",
        "l = {}",
        "h(x) := Element(l, 3)",
    ] {
        wb.run_line(line).unwrap();
    }
    let check = |wb: &Workbench| {
        let c = wb.construction();
        let id = |label: &str| c.id(label).unwrap();
        // `AlgoListElement` copies the second function of the list
        assert_eq!(c.kind(id("f")), Kind::FunctionNVar);
        assert_eq!(c.function_value_xy(id("f"), 2.0, 3.0), Some(5.0));
        // past the end: the class of the first element, undefined
        assert_eq!(c.kind(id("g")), Kind::FunctionNVar);
        assert!(!c.value(id("g")).is_defined());
        // An empty list supplies the default numeric output of
        // AlgoListElement, even with a function head (heads-045).
        assert_eq!(c.kind(id("h")), Kind::Number);
        assert!(!c.value(id("h")).is_defined());
    };
    check(&wb);
    check(&saved_and_reopened(&wb));
}

#[test]
fn execute_shows_the_error_of_a_line_and_stops_there() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 0");
    // `CmdExecute` shows the error and breaks; the command itself succeeds.
    wb.run_command("Execute({\"x^2 + = 3\", \"SetValue(a, 1)\"})")
        .unwrap();
    assert_eq!(number(&wb, "a"), 0.0);
    assert!(wb.notice.take().is_some());
    // `42=42-1` is no error: an equation without variables, an undefined line
    wb.run_command("Execute({\"42=42-1\", \"SetValue(a, 1)\"})")
        .unwrap();
    assert_eq!(number(&wb, "a"), 1.0);
    assert!(wb.notice.is_none());
    let c = wb.construction();
    let line = c.id("eq1").unwrap();
    assert_eq!(c.kind(line), Kind::Line);
    assert!(!c.value(line).is_defined());
    wb.run_command("Execute({\"SetValue(a, 2)\"})").unwrap();
    assert_eq!(number(&wb, "a"), 2.0);
    assert!(wb.notice.is_none());
}

/// The spline `s` of the tests below at 0.35; `None` while it is undefined.
fn spline_sample(wb: &Workbench) -> Option<(f64, f64)> {
    let c = wb.construction();
    c.curve_sample(c.id("s").expect("the spline exists"), 0.35)
}

const SPLINE_DOCUMENT: &str =
    "n = 6\nm = 0\nB = (0, 0)\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, n), 5)";

/// Measured at the reference pin: `SetValue(n, 3)` throws from
/// `AlgoSpline.compute` after `n` became 3, and `s` keeps its solution;
/// `SetValue(n, 6)` then succeeds and leaves `s` undefined.
#[test]
fn set_value_reports_the_exception_of_a_spline_after_the_number_changed() {
    use geo_kernel::SplineFault::IndexOutOfBounds;
    let mut wb = Workbench::default();
    allowed(&mut wb, SPLINE_DOCUMENT);
    let before = spline_sample(&wb);
    assert!(before.is_some());
    let error = wb.run_line("SetValue(n, 3)").unwrap_err();
    assert_eq!(error, crate::errors::INVALID_INPUT);
    // the number was set before the throw, and the curve was not touched
    assert_eq!(number(&wb, "n"), 3.0);
    assert_eq!(spline_sample(&wb), before);
    let n = wb.construction().id("n").unwrap();
    assert_eq!(wb.construction().update_fault(n), Some(IndexOutOfBounds));
    // the set is journaled like one that succeeded
    let mut again = Workbench::default();
    again.load_script(&wb.snapshot_text()).unwrap();
    assert_eq!(number(&again, "n"), 3.0);
    // The same value again runs the cascade once more, as measured at the
    // pin: `compute` finds the three points it remembered at the throw,
    // refuses degree 5 and leaves `s` undefined; nothing is thrown.
    wb.run_line("SetValue(n, 3)").unwrap();
    assert_eq!(number(&wb, "n"), 3.0);
    assert_eq!(spline_sample(&wb), None);
    let (n, s) = {
        let c = wb.construction();
        (c.id("n").unwrap(), c.id("s").unwrap())
    };
    assert!(!wb.construction().value(s).is_defined());
    assert_eq!(wb.construction().update_fault(n), None);
    assert_eq!(wb.construction().spline_fault(s), None);
    // later commands run as usual
    wb.run_line("SetValue(m, 7)").unwrap();
    assert_eq!(number(&wb, "m"), 7.0);
    wb.run_line("SetValue(n, 6)").unwrap();
    assert_eq!(number(&wb, "n"), 6.0);
    let n = wb.construction().id("n").unwrap();
    assert_eq!(wb.construction().update_fault(n), None);
    assert_eq!(spline_sample(&wb), None);
}

/// The document of the measurement at the reference pin: four points and
/// the default degree 3.
const SHRUNK_SPLINE_DOCUMENT: &str =
    "n = 4\nl0 = Sequence((k, Mod(k^2, 7)), k, 1, n)\ns = Spline(l0)";

/// `n`, whether `s` is defined, its sample, the exception of the update
/// below `n` and the exception `s` itself holds.
type SplineState = (
    f64,
    bool,
    Option<(f64, f64)>,
    Option<geo_kernel::SplineFault>,
    Option<geo_kernel::SplineFault>,
);

fn spline_state(wb: &Workbench) -> SplineState {
    let c = wb.construction();
    let n = c.id("n").expect("the number exists");
    let s = c.id("s").expect("the spline exists");
    (
        number(wb, "n"),
        c.value(s).is_defined(),
        spline_sample(wb),
        c.update_fault(n),
        c.spline_fault(s),
    )
}

/// The error of `line` in the recordings: an assignment to an object has
/// its own (`funcrest-splinefault-002` and `-003`).
fn exception_of(line: &str) -> &'static str {
    if line.starts_with("SetValue") {
        crate::errors::INVALID_INPUT
    } else {
        crate::errors::REPLACE_FAILED
    }
}

/// Measured at the reference pin (`n = 4`, `l0 = Sequence(...)`,
/// `s = Spline(l0)`): `first` throws `ArrayIndexOutOfBoundsException`
/// while `n` already is 1 and `s` keeps its curve; `second`, the same
/// value again, succeeds and leaves `s` undefined without a failure;
/// `SetValue(n, 4)` then succeeds and `s` stays undefined.
/// `AlgoSpline.compute` resized `doublePoints` to one point before
/// `getLinearSystemParametric` threw, so every later `compute` refuses the
/// degree (`degreeValue > doublePoints.length + 1`) before it resizes.
fn check_one_point_spline(first: &str, second: &str) {
    use geo_kernel::SplineFault::IndexOutOfBounds;
    let case = format!("`{first}`, then `{second}`");
    let mut wb = Workbench::default();
    allowed(&mut wb, SHRUNK_SPLINE_DOCUMENT);
    let before = spline_sample(&wb);
    assert!(before.is_some(), "{case}");
    assert_eq!(spline_state(&wb), (4.0, true, before, None, None), "{case}");
    let depth = wb.undo_depth();

    let error = wb.run_line(first).unwrap_err();
    assert_eq!(error, exception_of(first), "{case}");
    // the number took its value before the throw; the curve was not touched
    assert_eq!(
        spline_state(&wb),
        (
            1.0,
            true,
            before,
            Some(IndexOutOfBounds),
            Some(IndexOutOfBounds)
        ),
        "{case}"
    );
    // The exception leaves `AlgebraProcessor` before `storeUndoInfo`: the
    // change stays without a step of its own.
    assert_eq!(wb.undo_depth(), depth, "{case}");
    // It is journaled like one that succeeded.
    let mut again = Workbench::default();
    again.load_script(&wb.snapshot_text()).unwrap();
    assert_eq!(number(&again, "n"), 1.0, "{case}");

    // the same value again: no exception, the spline is undefined now
    wb.run_line(second).unwrap();
    assert_eq!(spline_state(&wb), (1.0, false, None, None, None), "{case}");
    // once more: nothing is left to recompute, and nothing is reported
    wb.run_line(second).unwrap();
    assert_eq!(spline_state(&wb), (1.0, false, None, None, None), "{case}");

    // the remembered single point refuses degree 3 on four points as well
    wb.run_line("SetValue(n, 4)").unwrap();
    assert_eq!(spline_state(&wb), (4.0, false, None, None, None), "{case}");
}

#[test]
fn a_repeated_set_value_undefines_the_spline_that_threw() {
    check_one_point_spline("SetValue(n, 1)", "SetValue(n, 1)");
}

#[test]
fn a_typed_assignment_reports_the_exception_of_a_spline_and_its_repeat_succeeds() {
    check_one_point_spline("n = 1", "n = 1");
}

#[test]
fn a_typed_assignment_and_set_value_repeat_each_other_after_a_spline_threw() {
    check_one_point_spline("n = 1", "SetValue(n, 1)");
    check_one_point_spline("SetValue(n, 1)", "n = 1");
}

/// The value is used again in both forms, in turn. `SetValue(n, 1)` after
/// the typed `n = 1` only drops the literal of the number: the list keeps
/// its value, and the cascade of the reference still runs
/// `AlgoSpline.compute`, which refuses the degree for the one point it
/// remembered at the throw (measured at the pin: no exception, `s`
/// undefined). The same holds with the degree overload and three points.
#[test]
fn the_forms_of_a_repeated_value_alternate_after_a_spline_threw() {
    use geo_kernel::SplineFault::IndexOutOfBounds;
    for (document, value, back) in [
        (SHRUNK_SPLINE_DOCUMENT, 1.0, 4.0),
        (SPLINE_DOCUMENT, 3.0, 6.0),
    ] {
        let typed = format!("n = {value}");
        let set = format!("SetValue(n, {value})");
        let mut wb = Workbench::default();
        allowed(&mut wb, document);
        let before = spline_sample(&wb);
        assert!(before.is_some(), "{document}");
        let error = wb.run_line(&typed).unwrap_err();
        assert_eq!(error, crate::errors::REPLACE_FAILED);
        assert_eq!(
            spline_state(&wb),
            (
                value,
                true,
                before,
                Some(IndexOutOfBounds),
                Some(IndexOutOfBounds)
            ),
            "{document}"
        );
        let undefined = (value, false, None, None, None);
        for line in [&set, &typed, &set, &set, &typed, &typed, &set] {
            wb.run_line(line).unwrap();
            assert_eq!(spline_state(&wb), undefined, "{document}: {line}");
        }
        // the journal replays to the same number
        let mut again = Workbench::default();
        again.load_script(&wb.snapshot_text()).unwrap();
        assert_eq!(number(&again, "n"), value, "{document}");
        // growing back meets the remembered count: undefined, no exception
        wb.run_line(&format!("SetValue(n, {back})")).unwrap();
        assert_eq!(
            spline_state(&wb),
            (back, false, None, None, None),
            "{document}"
        );
    }
}

/// A number without a spline below it: a set to the value it has reports
/// nothing and changes nothing. Its step is the one that the input bar
/// stores for every typed SetValue
/// (`a_typed_set_value_to_the_same_value_stores_a_step`).
#[test]
fn a_repeated_value_of_a_number_without_splines_stays_a_plain_update() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 2\nb = a + 1");
    let a = wb.construction().id("a").unwrap();
    assert_eq!(wb.construction().update_fault(a), None);
    wb.run_line("SetValue(a, 5)").unwrap();
    assert_eq!((number(&wb, "a"), number(&wb, "b")), (5.0, 6.0));
    let (depth, redo) = wb.undo_depth();
    wb.run_line("SetValue(a, 5)").unwrap();
    assert_eq!((number(&wb, "a"), number(&wb, "b")), (5.0, 6.0));
    assert_eq!(wb.undo_depth(), (depth + 1, redo));
    wb.run_line("a = 5").unwrap();
    assert_eq!((number(&wb, "a"), number(&wb, "b")), (5.0, 6.0));
    let a = wb.construction().id("a").unwrap();
    assert_eq!(wb.construction().update_fault(a), None);
}

/// `n`, `m`, `u = 2 n` and whether `s` is defined, with the undo and redo
/// steps left, after each line. `<` is an undo and `>` a redo.
fn check_steps(document: &str, steps: &[(&str, [f64; 3], bool, [bool; 2])]) {
    let mut wb = Workbench::default();
    allowed(&mut wb, document);
    for &(line, values, defined, left) in steps {
        match line {
            "<" => assert!(wb.undo(), "{line}"),
            ">" => assert!(wb.redo(), "{line}"),
            _ => match line.strip_prefix('!') {
                Some(line) => assert!(wb.run_line(line).is_err(), "{line}"),
                None => wb.run_line(line).unwrap(),
            },
        }
        let c = wb.construction();
        let s = c.value(c.id("s").unwrap()).is_defined();
        let (undo, redo) = wb.undo_depth();
        assert_eq!(
            (
                ["n", "m", "u"].map(|label| number(&wb, label)),
                s,
                [undo > 0, redo > 0]
            ),
            (values, defined, left),
            "{line} of {steps:?}"
        );
    }
}

/// Measured at the reference pin with undo active. The exception leaves
/// `AlgebraProcessor` before it stores a checkpoint, so the change goes with
/// the next step, and what was undone stays available. An undo reads the
/// file of the step: the spline is a new one with the count of its list, and
/// nothing is stale.
#[test]
fn a_line_that_ends_with_the_exception_of_a_spline_stores_no_step() {
    const FIVE: &str = "n = 6\nm = 0\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, n), 5)\nu = 2 n";
    for set in ["SetValue(n, 3)", "n = 3"] {
        let fails = format!("!{set}");
        check_steps(
            FIVE,
            &[
                ("m = 1", [6.0, 1.0, 12.0], true, [true, false]),
                (&fails, [3.0, 1.0, 12.0], true, [true, false]),
                (set, [3.0, 1.0, 6.0], false, [true, false]),
                ("<", [6.0, 1.0, 12.0], true, [true, true]),
                ("<", [6.0, 0.0, 12.0], true, [false, true]),
                (">", [6.0, 1.0, 12.0], true, [true, true]),
                (">", [3.0, 1.0, 6.0], false, [true, false]),
            ],
        );
        check_steps(
            FIVE,
            &[
                ("m = 1", [6.0, 1.0, 12.0], true, [true, false]),
                (&fails, [3.0, 1.0, 12.0], true, [true, false]),
                ("<", [6.0, 0.0, 12.0], true, [false, true]),
                (">", [6.0, 1.0, 12.0], true, [true, false]),
                (&fails, [3.0, 1.0, 12.0], true, [true, false]),
                ("m = 2", [3.0, 2.0, 12.0], true, [true, false]),
                ("<", [6.0, 1.0, 12.0], true, [true, true]),
                ("<", [6.0, 0.0, 12.0], true, [false, true]),
                (">", [6.0, 1.0, 12.0], true, [true, true]),
                (">", [3.0, 2.0, 6.0], false, [true, false]),
            ],
        );
        check_steps(
            FIVE,
            &[
                (&fails, [3.0, 0.0, 12.0], true, [false, false]),
                ("m = 2", [3.0, 2.0, 12.0], true, [true, false]),
                ("n = 6", [6.0, 2.0, 12.0], false, [true, false]),
                ("<", [3.0, 2.0, 6.0], false, [true, true]),
                ("<", [6.0, 0.0, 12.0], true, [false, true]),
                (">", [3.0, 2.0, 6.0], false, [true, true]),
                (">", [6.0, 2.0, 12.0], true, [true, false]),
            ],
        );
    }
    // without an exception the count alone makes the spline undefined
    check_steps(
        "n = 6\nm = 0\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, n))\nu = 2 n",
        &[
            ("n = 2", [2.0, 0.0, 4.0], true, [true, false]),
            ("n = 6", [6.0, 0.0, 12.0], false, [true, false]),
            ("m = 3", [6.0, 3.0, 12.0], false, [true, false]),
            ("<", [6.0, 0.0, 12.0], true, [true, true]),
            (">", [6.0, 3.0, 12.0], true, [true, false]),
            ("n = 5", [5.0, 3.0, 10.0], true, [true, false]),
            ("<", [6.0, 3.0, 12.0], true, [true, true]),
        ],
    );
}

/// Measured at the reference pin: `Delete` does not build the construction
/// again, so the spline is as the sets before it left it. The journal keeps
/// those sets apart, also two of the same number in a row.
#[test]
fn a_deletion_keeps_what_the_sets_before_it_left_of_a_spline() {
    let spline = |degree: u32| {
        format!("n = 6\nj = 1\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, n), {degree})\nu = 2 n")
    };
    // each line with `n`, `u` and whether `s` is defined after it
    type Steps = [(&'static str, [f64; 2], bool); 4];
    let cases: [(u32, Steps); 4] = [
        (
            3,
            [
                ("SetValue(n, 2)", [2.0, 4.0], true),
                ("SetValue(n, 6)", [6.0, 12.0], false),
                ("Delete(j)", [6.0, 12.0], false),
                ("SetValue(n, 5)", [5.0, 10.0], false),
            ],
        ),
        (
            5,
            [
                ("!SetValue(n, 3)", [3.0, 12.0], true),
                ("SetValue(n, 3)", [3.0, 6.0], false),
                ("Delete(j)", [3.0, 6.0], false),
                ("SetValue(n, 6)", [6.0, 12.0], false),
            ],
        ),
        (
            5,
            [
                ("!SetValue(n, 3)", [3.0, 12.0], true),
                ("Delete(j)", [3.0, 12.0], true),
                ("SetValue(n, 3)", [3.0, 6.0], false),
                ("SetValue(n, 6)", [6.0, 12.0], false),
            ],
        ),
        (
            3,
            [
                ("SetValue(n, 2)", [2.0, 4.0], true),
                ("Delete(j)", [2.0, 4.0], true),
                ("SetValue(n, 2)", [2.0, 4.0], false),
                ("SetValue(n, 6)", [6.0, 12.0], false),
            ],
        ),
    ];
    for (degree, steps) in cases {
        let mut wb = Workbench::default();
        allowed(&mut wb, &spline(degree));
        for (line, values, defined) in steps {
            match line.strip_prefix('!') {
                Some(line) => assert!(wb.run_line(line).is_err(), "{line}"),
                None => wb.run_line(line).unwrap(),
            }
            let c = wb.construction();
            assert_eq!(
                (
                    ["n", "u"].map(|label| number(&wb, label)),
                    c.value(c.id("s").unwrap()).is_defined()
                ),
                (values, defined),
                "{line} of {steps:?}"
            );
        }
        assert!(wb.construction().id("j").is_none());
    }
}

/// Measured at the reference pin: the update events of the objects before
/// the spline are delivered, the spline and what comes after it have none.
#[test]
fn an_exception_of_a_spline_ends_the_update_events() {
    for lines in [
        ["!SetValue(n, 3)", "SetValue(n, 3)", "SetValue(n, 6)"],
        ["!n = 3", "n = 3", "n = 6"],
    ] {
        let mut wb = Workbench::default();
        allowed(
            &mut wb,
            "c = 0\na = 0\ng = 0\nh = 0\nn = 6\nj = n + 1\n\
             s = Spline(Sequence((k, Mod(k, 3)), k, 1, n), 5)\nu = 2 n",
        );
        for (object, counter) in [("n", "c"), ("j", "a"), ("s", "g"), ("u", "h")] {
            wb.attach_script(
                object,
                "update",
                &format!("SetValue({counter}, {counter} + 1)"),
            )
            .unwrap();
        }
        for (line, counts) in lines.into_iter().zip([
            [1.0, 1.0, 0.0, 0.0],
            [2.0, 2.0, 1.0, 1.0],
            [3.0, 3.0, 2.0, 2.0],
        ]) {
            match line.strip_prefix('!') {
                Some(line) => assert!(wb.run_line(line).is_err(), "{line}"),
                None => wb.run_line(line).unwrap(),
            }
            assert_eq!(
                ["c", "a", "g", "h"].map(|label| number(&wb, label)),
                counts,
                "{line}"
            );
        }
    }
}

#[test]
fn a_script_goes_on_after_a_set_value_whose_spline_update_failed() {
    let mut wb = Workbench::default();
    allowed(&mut wb, SPLINE_DOCUMENT);
    let before = spline_sample(&wb);
    wb.attach_script("B", "click", "SetValue(n, 3)\nSetValue(m, 7)")
        .unwrap();
    let depth = wb.undo_depth();
    assert!(wb.click("B", None).unwrap());
    // the failing line is reported, both lines took effect
    assert_eq!((number(&wb, "n"), number(&wb, "m")), (3.0, 7.0));
    assert_eq!(spline_sample(&wb), before);
    assert_eq!(
        wb.script_error(),
        Some("Błąd w skrypcie w wierszu 1 (o nazwie od B)\nSprawdź swoje dane wejściowe")
    );
    // one undo step for the click, as for a script without a failure
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert!(wb.undo());
    assert_eq!((number(&wb, "n"), number(&wb, "m")), (6.0, 0.0));
}

#[test]
fn set_value_gives_a_function_an_expression_or_undefines_it() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "f(x) = sin(x)\ninterval = 2 < x < 3\nA = (1, 2)");
    let f = wb.construction().id("f").unwrap();
    wb.run_command("SetValue(f, x^2)").unwrap();
    assert_eq!(wb.construction().kind(f), Kind::Function);
    assert_eq!(wb.construction().function_value(f, 3.0), Some(9.0));
    wb.run_command("SetValue(f, 4)").unwrap();
    assert_eq!(wb.construction().function_value(f, 3.0), Some(4.0));
    wb.run_command("SetValue(f, ?)").unwrap();
    assert_eq!(wb.construction().function_value(f, 3.0), None);
    let interval = wb.construction().id("interval").unwrap();
    assert_eq!(wb.construction().function_value(interval, 2.5), Some(1.0));
    // an undefined inequality is false (`RedefineTest`)
    wb.run_command("SetValue(interval, ?)").unwrap();
    let interval = wb.construction().id("interval").unwrap();
    assert_eq!(wb.construction().function_value(interval, 2.5), Some(0.0));
    wb.run_command("SetValue(A, ?)").unwrap();
    let a = wb.construction().id("A").unwrap();
    assert!(
        matches!(
            wb.construction().value(a),
            geo_kernel::Value::Point { x, .. } if x.is_nan()
        ) || wb.construction().value(a) == geo_kernel::Value::Undefined
    );
    let text = wb.snapshot_text();
    let mut again = Workbench::default();
    again.load_script(&text).unwrap();
    let c = again.construction();
    assert_eq!(c.function_value(c.id("interval").unwrap(), 2.5), Some(0.0));
    assert_eq!(c.function_value(c.id("f").unwrap(), 3.0), None);
}

#[test]
fn start_animation_takes_an_unnamed_point() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1\nb = 2");
    let before = wb.construction().len();
    // The point goes away with the command, but the reference's animation
    // manager keeps it playing: the timer runs, with its play button.
    wb.run_command("StartAnimation(Point(x^2 + y^2 = 1))")
        .unwrap();
    assert_eq!(wb.construction().len(), before);
    assert!(wb.construction().is_animating() && wb.has_animation());
    // a frame moves nothing that is drawn
    assert!(!wb.animate(30.0));
    wb.run_command("StartAnimation(false)").unwrap();
    assert!(!wb.construction().animation_running());
    assert!(wb.construction().has_animations());
    wb.run_command("StartAnimation()").unwrap();
    assert!(wb.construction().is_animating());
    // stopping another unnamed point changes nothing
    wb.run_command("StartAnimation(Point(x^2 + y^2 = 1), false)")
        .unwrap();
    assert!(wb.construction().is_animating());
    // a deletion rebuilds here but not in the reference: the point plays on
    wb.run_command("Delete(b)").unwrap();
    assert!(wb.construction().is_animating());
    // an undo step clears the reference's construction, and with it the
    // animated objects (a redo step takes the same way, `step_back`)
    assert!(wb.undo());
    assert!(!wb.construction().has_animations());
    assert!(!wb.construction().animation_running());
    let start = |wb: &mut Workbench| {
        wb.run_command("StartAnimation(Point(x^2 + y^2 = 1))")
            .unwrap();
        assert!(wb.construction().is_animating());
    };
    // a redefinition rebuilds when the object has dependents, unless a free
    // value is set in place
    start(&mut wb);
    wb.run_line("c = 2a").unwrap();
    wb.run_line("a = 3").unwrap();
    wb.run_line("b = 4").unwrap();
    assert!(wb.construction().is_animating());
    wb.run_line("a = 2b").unwrap();
    assert!(!wb.construction().has_animations());
    // also a redefinition a script makes
    start(&mut wb);
    wb.run_command("a = b + 1").unwrap();
    assert!(!wb.construction().has_animations());
    // and a new file
    start(&mut wb);
    wb.load_script("").unwrap();
    assert!(!wb.construction().has_animations());
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 1");
    // a number without an interval does not move
    assert!(wb.run_command("StartAnimation(5)").is_err());
}

#[test]
fn parse_into_a_value_written_in_the_argument_does_nothing() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "n = 1");
    let before = wb.construction().len();
    wb.run_command("ParseToNumber(42, \"GeoGebra\")").unwrap();
    wb.run_command("ParseToFunction(x^2, \"x\")").unwrap();
    assert_eq!(wb.construction().len(), before);
    assert!(wb.run_command("ParseToNumber(x^2, \"1\")").is_err());
    assert!(wb.run_command("ParseToNumber(42, 7)").is_err());
}

#[test]
fn parse_to_function_reads_a_function_definition() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "f(x) = 3x^2 + 2\ntxt = \"f(x) = 3x + 1\"\ng(t) = t",
    );
    wb.run_command("ParseToFunction(f, txt)").unwrap();
    let c = wb.construction();
    assert_eq!(c.function_value(c.id("f").unwrap(), 2.0), Some(7.0));
    wb.run_command("ParseToFunction(g, \"h(u) = 2u\")").unwrap();
    let c = wb.construction();
    let g = c.id("g").unwrap();
    assert_eq!(c.function_value(g, 2.0), Some(4.0));
    assert_eq!(c.function_variable(g), Some("u"));
    wb.run_command("ParseToFunction(g, \"y = 5\")").unwrap();
    let c = wb.construction();
    assert_eq!(c.function_value(c.id("g").unwrap(), 2.0), Some(5.0));
}

#[test]
fn parse_to_number_of_one_text_is_a_number_of_the_kernel() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "txt = \"6\"");
    // one text is no script command; the kernel computes it
    assert!(!Workbench::is_app_line("ParseToNumber(txt)"));
    assert!(Workbench::is_app_line("ParseToNumber(n, txt)"));
    let label = "n";
    wb.run_command("n = ParseToNumber(txt)").unwrap();
    assert_eq!(number(&wb, label), 6.0);
    wb.run_command("txt = \"7\"").unwrap();
    assert_eq!(number(&wb, label), 7.0);
    let text = wb.snapshot_text();
    let mut again = Workbench::default();
    again.load_script(&text).unwrap();
    assert_eq!(number(&again, label), 7.0);
}

/// F9 (`Kernel.updateConstruction(true)` stores no checkpoint): undo takes
/// the new random value back with the step before it.
#[test]
fn recomputing_joins_the_step_before_it() {
    let xml = "<geogebra><construction>\
        <element type=\"numeric\" label=\"a\"><value val=\"3\" random=\"true\"/>\
        <slider min=\"0\" max=\"1000\" width=\"200\" x=\"40\" y=\"40\" horizontal=\"true\"/>\
        <animation step=\"1\"/></element>\
        <element type=\"point\" label=\"A\"><coords x=\"1\" y=\"1\" z=\"1\"/></element>\
        </construction></geogebra>";
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "random.ggb").unwrap();
    let a = wb.construction().id("A").unwrap();
    let n = wb.construction().id("a").unwrap();
    let value = |wb: &Workbench| wb.construction().value(n);
    let start = (value(&wb), wb.construction().value(a));
    assert!(wb.move_point(a, 2.0, 2.0));
    let depth = wb.undo_depth().0;
    assert!((0..5).any(|_| wb.recompute_construction() && value(&wb) != start.0));
    assert_eq!(wb.undo_depth().0, depth);
    assert!(wb.undo());
    assert_eq!((value(&wb), wb.construction().value(a)), start);
}

#[test]
fn parse_commands_of_one_text_make_objects_that_follow_the_text() {
    // `ParseToNumber` and `ParseToFunction` of one text are objects the
    // kernel computes, typed or run by a script
    let mut wb = Workbench::default();
    allowed(&mut wb, "t = \"x^2\"");
    wb.run_command("ParseToFunction(t)").unwrap();
    wb.run_command("ParseToNumber(\"7\")").unwrap();
    let c = wb.construction();
    let f = c.id("f").unwrap();
    assert_eq!(c.function_value(f, 3.0), Some(9.0));
    assert_eq!(c.value(c.id("a").unwrap()), geo_kernel::Value::Number(7.0));
    wb.run_command("SetValue(t, \"x^3\")").unwrap();
    assert_eq!(wb.construction().function_value(f, 2.0), Some(8.0));
}

#[test]
fn a_function_copy_checkpoints_a_deferred_update_script() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "n = 2\nf(x) = n x");
    wb.attach_script("n", UPDATE, "g = CopyFreeObject(f)\nSetValue(n, 6)")
        .unwrap();
    wb.defer_scripts();
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 5.0));
    wb.run_deferred_scripts();

    assert_eq!(number(&wb, "n"), 6.0);
    assert!(wb.undo());
    assert_eq!(number(&wb, "n"), 5.0);
    assert!(wb.construction().id("g").is_some());
    assert!(wb.undo());
    assert_eq!(number(&wb, "n"), 2.0);
    assert!(wb.construction().id("g").is_none());
}

#[test]
fn inline_geometry_in_free_lists_survives_source_edits_and_reopening() {
    use geo_kernel::expr::Element;

    let mut wb =
        Workbench::from_script("n = 2\nA = (1, 2)\nB = (3, 4)\nC = (0, 0)\nL = {}").unwrap();
    let shapes = "{PieChart({n, 3}, A, n), CircularArc(C, A, B), ConvexHull({A, B, C})}";
    wb.run_line(&format!("M = CopyFreeObject({shapes})"))
        .unwrap();
    wb.run_line(&format!("SetValue(L, 1, {shapes})")).unwrap();
    wb.run_line("SetValue(n, 5)").unwrap();
    wb.run_line("SetCoords(A, 3, 4)").unwrap();
    assert_eq!(number(&wb, "n"), 5.0);
    assert_eq!(
        wb.construction().point(wb.construction().id("A").unwrap()),
        Some((3.0, 4.0))
    );

    let mut native = Workbench::default();
    assert!(native.restore_text(&wb.snapshot_text()).unwrap().is_empty());
    let archive = saved_and_reopened(&wb);
    for reopened in [&wb, &native, &archive] {
        let c = reopened.construction();
        let outer = c.elements(c.id("L").unwrap()).unwrap();
        let Some(Element::List(nested)) = outer.get(0) else {
            panic!("SetValue must append a complete list");
        };
        for list in [c.elements(c.id("M").unwrap()).unwrap(), nested] {
            let pie = c
                .chart(list.object(0).unwrap())
                .unwrap()
                .pie
                .as_ref()
                .unwrap();
            assert_eq!(pie.center, (1.0, 2.0));
            assert_eq!(pie.radius, 2.0);
            assert_eq!(pie.fractions, [0.4, 0.6]);
            let arc = list.part_at(c, 1).unwrap();
            assert!((arc.value - 13.647464810554228).abs() < 1e-9);
            assert_eq!(arc.arc_length(), 0.0);
            let hull = c.locus(list.object(2).unwrap()).unwrap();
            assert!(hull
                .points
                .iter()
                .any(|point| (point.x, point.y) == (1.0, 2.0)));
        }
    }
}

#[test]
fn frozen_script_copies_survive_native_and_ggb_reopening() {
    let mut wb = Workbench::from_script(
        "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\na = CircularArc(A, B, C)\nl = ConvexHull({A, B, C})\nL = {}",
    ).unwrap();
    for line in [
        "b = CopyFreeObject(a)",
        "k = CopyFreeObject(l)",
        "SetValue(L, 1, a)",
        "SetValue(L, 2, l)",
    ] {
        wb.run_line(line).unwrap();
    }
    let b = wb.construction().id("B").unwrap();
    assert!(wb.move_point(b, 5.0, 0.0));

    let mut native = Workbench::default();
    assert!(native.restore_text(&wb.snapshot_text()).unwrap().is_empty());
    let archive = saved_and_reopened(&wb);
    for reopened in [&native, &archive] {
        let c = reopened.construction();
        let list = c.elements(c.id("L").unwrap()).unwrap();
        let arc = c.arc(c.id("b").unwrap()).unwrap();
        assert_eq!(arc.conic.half_axes, [4.0, 4.0]);
        assert_eq!(arc.arc_length(), 0.0);
        let locus = c.locus(c.id("k").unwrap()).unwrap();
        assert_eq!(locus.points[2].x, 4.0);
        assert_eq!(list.part_at(c, 0).unwrap().conic.half_axes, [4.0, 4.0]);
        assert_eq!(c.locus(list.object(1).unwrap()).unwrap().points[2].x, 4.0);
    }
}

#[test]
fn renaming_a_marker_word_keeps_the_equation_value_after_replay() {
    for label in ["value", "equation"] {
        let mut wb = Workbench::from_script(&format!(
            "{label} = 2\ng: y = {label} x\nh: y = x + 1\ns = Slope(h)"
        ))
        .unwrap();
        wb.run_line("SetValue(h, g)").unwrap();
        wb.rename(label, "v2").unwrap();
        wb.run_line("v2 = 4").unwrap();
        assert!(wb.undo());
        assert!(wb.redo());
        let snapshot = wb.snapshot_text();
        assert!(snapshot.contains("# equation value"), "{snapshot}");
        let mut reopened = Workbench::default();
        assert!(reopened.restore_text(&snapshot).unwrap().is_empty());
        assert_eq!(number(&reopened, "s"), 2.0);
    }
}

#[test]
fn setting_a_nonpolynomial_implicit_curve_retains_its_residual_until_reload() {
    let mut wb = Workbench::from_script("f:y^2=sin(x)").unwrap();
    let f = wb.construction().id("f").unwrap();
    assert!(wb.construction().value(f).is_defined());
    wb.run_line("SetValue(f, y = sin(x))").unwrap();
    let c = wb.construction();
    assert_eq!(c.kind(f), Kind::ImplicitCurve);
    assert!(!c.value(f).is_defined());
    assert!((c.implicit_value(f, 2.0, 1.0).unwrap() - 0.09070257317431829).abs() < 1e-9);
    let reopened = saved_and_reopened(&wb);
    let c = reopened.construction();
    let f = c.id("f").unwrap();
    assert_eq!(c.kind(f), Kind::ImplicitCurve);
    assert!(!c.value(f).is_defined());
    assert!(!c.is_expression_implicit(f));

    let mut dependent = Workbench::from_script("a = 2\nf:y^2=a*sin(x)").unwrap();
    dependent.run_line("SetValue(f, y = sin(x))").unwrap();
    let c = dependent.construction();
    let f = c.id("f").unwrap();
    assert!(c.value(f).is_defined());
    assert!((c.implicit_value(f, 2.0, 1.0).unwrap() + 0.8185948536513634).abs() < 1e-9);
}

#[test]
fn setting_an_implicit_curve_to_a_function_keeps_its_kind_when_undefined() {
    for source in ["y = sin(x)", "g"] {
        let mut wb =
            Workbench::from_script("f: x^3 + y^3 = 0\ng(x) = sin(x)\nok = IsDefined(f)").unwrap();
        let check = |wb: &Workbench, defined| {
            let c = wb.construction();
            let id = c.id("f").unwrap();
            assert_eq!(c.kind(id), Kind::ImplicitCurve);
            assert_eq!(c.value(id).is_defined(), defined);
            assert_eq!(c.value(c.id("ok").unwrap()), Value::Bool(defined));
        };
        check(&wb, true);
        wb.run_line(&format!("SetValue(f, {source})")).unwrap();
        check(&wb, false);
        let mut native = Workbench::default();
        assert!(native.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        check(&native, false);
        check(&saved_and_reopened(&wb), false);
        assert!(wb.undo());
        check(&wb, true);
        assert!(wb.redo());
        check(&wb, false);
    }
}

#[test]
fn setting_a_free_equation_survives_native_and_ggb_reopening() {
    let mut wb = Workbench::from_script("n = 2\ng: y = n x\nh: y = x + 1\ns = Slope(h)").unwrap();
    wb.run_line("SetValue(h, g)").unwrap();
    wb.run_line("n = 4").unwrap();
    assert_eq!(number(&wb, "s"), 2.0);

    let mut reopened = Workbench::default();
    assert!(reopened
        .restore_text(&wb.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(number(&reopened, "s"), 2.0);
    assert_eq!(number(&saved_and_reopened(&wb), "s"), 2.0);
}

#[test]
fn a_parsed_function_of_several_variables_follows_its_text_and_reopens() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "t = \"u v\"\ng = ParseToFunction(t, {\"u\", \"v\"})\nb = g(3, 4)",
    );
    assert_eq!(number(&wb, "b"), 12.0);
    wb.run_command("SetValue(t, \"u + v\")").unwrap();
    assert_eq!(number(&wb, "b"), 7.0);
    let mut reopened = Workbench::default();
    assert!(reopened
        .restore_text(&wb.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(number(&reopened, "b"), 7.0);
    reopened.run_line("t = \"u - v\"").unwrap();
    assert_eq!(number(&reopened, "b"), -1.0);
}

#[test]
fn an_unlabelled_parse_to_function_with_a_variable_list_creates_a_function() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "txt = \"u + v\"\nvars = {\"u\", \"v\"}");
    wb.run_line("ParseToFunction(txt, vars)").unwrap();
    wb.run_command("ParseToFunction(\"x * y\", {})").unwrap();
    let c = wb.construction();
    let functions: Vec<_> = c
        .ids()
        .filter(|&id| c.kind(id) == geo_kernel::Kind::FunctionNVar)
        .collect();
    assert_eq!(functions.len(), 2);
    assert_eq!(c.function_value_xy(functions[0], 2.0, 3.0), Some(5.0));
    assert_eq!(c.function_value_xy(functions[1], 2.0, 3.0), Some(6.0));
}

#[test]
fn a_drag_step_that_keeps_a_point_runs_the_update_scripts() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "A = (1, 2)\nB = A + (1, 0)\nc = 0");
    wb.attach_script("A", "update", "SetValue(c, c + 1)")
        .unwrap();
    wb.attach_script("B", "update", "SetValue(c, 10 c)")
        .unwrap();
    let a = wb.construction().id("A").unwrap();
    let depth = wb.undo_depth();
    // `movePointWithOffset` updates the cascade at every drag step.
    assert!(!wb.drag_point(a, 1.0, 2.0));
    assert_eq!(number(&wb, "c"), 10.0);
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert!(wb.drag_point(a, 3.0, 2.0));
    assert_eq!(number(&wb, "c"), 110.0);
    // A plain move to the same place is no update.
    assert!(!wb.move_point(a, 3.0, 2.0));
    assert_eq!(number(&wb, "c"), 110.0);
    assert!(wb.undo() && wb.undo());
    assert_eq!(number(&wb, "c"), 0.0);
}

#[test]
fn an_unchanged_value_runs_the_update_scripts_once_and_no_step_without_a_change() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "a = 3\nb = 2 a\nc = 0");
    wb.attach_script("b", "update", "SetValue(c, c + 1)")
        .unwrap();
    let a = wb.construction().id("a").unwrap();
    let depth = wb.undo_depth();
    wb.update_unchanged(a);
    assert_eq!(number(&wb, "c"), 1.0);
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    // Without a script that changes something there is no step.
    wb.attach_script("b", "update", "").unwrap();
    let depth = wb.undo_depth();
    wb.update_unchanged(a);
    assert_eq!(wb.undo_depth(), depth);
    // Scripts that are not allowed do not run.
    wb.attach_script("b", "update", "SetValue(c, c + 1)")
        .unwrap();
    wb.set_scripts_allowed(false);
    wb.update_unchanged(a);
    assert_eq!(number(&wb, "c"), 1.0);
}

#[test]
fn a_shrunk_list_resets_the_selected_element() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "n = 3\nL = Sequence(k, k, 1, n)");
    wb.run_command("SetValue(L, 3)").unwrap();
    let index = |wb: &Workbench| wb.selected_index(wb.construction().id("L").unwrap());
    assert_eq!(index(&wb), 2);
    wb.run_command("n = 1").unwrap();
    assert_eq!(index(&wb), 0);
}

#[test]
fn a_value_that_is_no_list_undefineds_an_independent_list() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "L = {1, 2, 3}");
    wb.run_command("SetValue(L, \"x\")").unwrap();
    let c = wb.construction();
    assert!(!c.value(c.id("L").unwrap()).is_defined());
}

#[test]
fn bracketed_free_copies_keep_their_label_in_an_executed_script() {
    let mut wb = Workbench::default();
    allowed(&mut wb, "n = 8\nP = (2, 1)");
    wb.attach_script(
        "P",
        "click",
        r#"Execute[{"R = CopyFreeObject[(n, n+1)]"}]
saved = CopyFreeObject[n]
SetValue[n, 12]"#,
    )
    .unwrap();
    assert!(wb.click("P", None).unwrap());
    assert_eq!(wb.script_error(), None);
    assert_eq!(number(&wb, "saved"), 8.0);
    assert_eq!(number(&wb, "n"), 12.0);
    let c = wb.construction();
    assert_eq!(
        c.value(c.id("R").unwrap()),
        geo_kernel::Value::Point { x: 8.0, y: 9.0 }
    );
    assert!(wb.undo());
    assert!(wb.construction().id("R").is_none());
    assert_eq!(number(&wb, "n"), 8.0);
}

#[test]
fn a_script_can_replace_a_segment_with_a_different_definition() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "P = (0, 0)\nQ = (3, 0)\nR = (0, 7)\ns = Segment(P, Q)\nlength = Length(s)",
    );
    wb.attach_script("P", "click", "s = Segment[P, R]").unwrap();
    assert!(wb.click("P", None).unwrap());
    assert_eq!(wb.script_error(), None);
    assert_eq!(number(&wb, "length"), 7.0);
    assert!(wb.undo());
    assert_eq!(number(&wb, "length"), 3.0);
    assert!(wb.redo());
    assert_eq!(number(&wb, "length"), 7.0);
}

const TRIANGLES: &str = "P = (0, 0)
Q = (4, 0)
R = (4, 3)
S = (0, 3)
T = (1, 1)
spin = 0.25
f = 2
g = 4
{paper, edgeA, edgeB, edgeC} = Polygon(P, Q, R)
{turn, oldA, oldB, oldC} = Polygon(P, R, S)";

#[test]
fn script_polygon_sides_reserve_names_across_the_whole_construction() {
    let mut wb = Workbench::default();
    allowed(&mut wb, TRIANGLES);
    wb.attach_script(
        "T",
        "click",
        "turn = Rotate[paper, spin, T]\npaper = Polygon[P,Q,R,S]",
    )
    .unwrap();
    assert!(wb.click("T", None).unwrap());
    assert_eq!(wb.script_error(), None);
    let check = |wb: &Workbench| {
        assert_eq!(wb.log.siblings("turn"), ["h", "i", "j"]);
        assert_eq!(wb.log.siblings("paper"), ["k", "l", "m", "n"]);
        let c = wb.construction();
        for (name, expected) in [("turn", 6.0), ("paper", 12.0)] {
            let Value::Polygon { area, .. } = c.value(c.id(name).unwrap()) else {
                panic!("expected polygon")
            };
            assert!((area - expected).abs() < 1e-9);
        }
    };
    check(&wb);
    assert!(wb.undo());
    assert_eq!(wb.log.siblings("paper"), ["edgeA", "edgeB", "edgeC"]);
    assert_eq!(wb.log.siblings("turn"), ["oldA", "oldB", "oldC"]);
    assert!(wb.redo());
    check(&wb);
    let mut again = Workbench::default();
    again.load_script(&wb.snapshot_text()).unwrap();
    check(&again);
}

#[test]
fn input_bar_polygon_replacement_gives_the_sides_default_names() {
    // `other-named-sides-two` in the recording of the redefinitions
    let mut wb = Workbench::default();
    allowed(&mut wb, TRIANGLES);
    wb.run_line("paper = Polygon(P,Q,R,S)").unwrap();
    assert_eq!(wb.log.siblings("paper"), ["h", "i", "j", "k"]);
    assert_eq!(wb.log.siblings("turn"), ["oldA", "oldB", "oldC"]);
}

#[test]
fn an_inline_free_copy_replaces_the_vector_it_reads() {
    let mut wb = Workbench::default();
    allowed(
        &mut wb,
        "P = (1, 2)\nQ = (5, 1)\nv = Vector(P, Q)\nu = (1, 3)",
    );
    wb.attach_script("P", "click", "v = CopyFreeObject[Vector[P, P + (v + u)]]")
        .unwrap();
    assert!(wb.click("P", None).unwrap());
    assert_eq!(wb.script_error(), None);
    let value = |wb: &Workbench| {
        let c = wb.construction();
        c.value(c.id("v").unwrap())
    };
    assert_eq!(value(&wb), Value::Vector { x: 5.0, y: 2.0 });
    assert!(wb.undo());
    assert_eq!(value(&wb), Value::Vector { x: 4.0, y: -1.0 });
    assert!(wb.redo());
    assert_eq!(value(&wb), Value::Vector { x: 5.0, y: 2.0 });
}

#[test]
fn nested_geometry_copies_stop_before_expanding_the_rest_of_a_list() {
    let mut wb = Workbench::from_script("h = ConvexHull({(1,2), (3,4), (0,0)})\nL = {}").unwrap();
    let c = wb.construction();
    let h = c.id("h").unwrap();
    let size = c.locus(h).unwrap().frozen_definition().len();
    let count = MAX_SCRIPT_BYTES / size + 1;
    let members = vec!["h"; count].join(",");
    let shapes = format!("{{PieChart({{1,2}}), {{{members}}}}}");
    assert!(shapes.len() < args::MAX_ARGUMENT_BYTES);
    for command in [
        format!("M = CopyFreeObject({shapes})"),
        format!("SetValue(L, 1, {shapes})"),
    ] {
        let before = wb.snapshot_text();
        let err = wb.run_line(&command).unwrap_err();
        assert!(err.contains("the script is too long to run"), "{err}");
        assert_eq!(wb.snapshot_text(), before);
    }

    // A trailing unsupported member must never be reached. Even a nested
    // sublist that fits on its own has only the parent's remaining bytes.
    let mut copy = CopyBuffer {
        text: " ".repeat(MAX_SCRIPT_BYTES - size),
        items: 0,
        lines: MAX_LINES,
    };
    let nested = Arg::List(vec![Arg::Object(h), Arg::Unnamed(Kind::Image)]);
    let error = copy.item(wb.construction(), &nested, 1).unwrap_err();
    assert_eq!(error, "the script is too long to run");
    assert_eq!(copy.items, 2);
}

#[test]
fn short_nested_lists_share_the_event_item_allowance() {
    let mut copy = CopyBuffer {
        text: String::new(),
        items: 0,
        lines: 0,
    };
    let nested = Arg::List(vec![Arg::List(vec![Arg::Number(1.0); 15]); 2]);
    let err = copy
        .item(Workbench::default().construction(), &nested, 0)
        .unwrap_err();
    assert!(err.contains("evaluation limit"));
    assert_eq!(copy.items, 32);
}

#[test]
fn temporary_sequences_share_the_copy_allowance() {
    let mut wb = Workbench::from_script("L = {}").unwrap();
    // A size error alone would also pass if the reader cloned every item
    // before the writer checked the length.
    let top = wb.start();
    let source = "{Sequence(3), Sequence(2)}";
    assert_eq!(
        wb.read_for_copy(source).unwrap(),
        Arg::List(vec![Arg::Unnamed(Kind::List); 2])
    );
    wb.finish(top);
    for command in [
        "M = CopyFreeObject({Sequence(13000), Sequence(13000)})",
        "SetValue(L, 1, {Sequence(13000), Sequence(13000)})",
    ] {
        let before = wb.snapshot_text();
        let err = wb.run_line(command).unwrap_err();
        assert!(err.contains("the script is too long to run"), "{err}");
        assert_eq!(wb.snapshot_text(), before);
    }
    wb.run_line("M = CopyFreeObject({Sequence(3), Sequence(2)})")
        .unwrap();
    wb.run_line("SetValue(L, 1, {Sequence(3), Sequence(2)})")
        .unwrap();
    assert!(wb.snapshot_text().contains("{{1, 2, 3}, {1, 2}}"));
}
