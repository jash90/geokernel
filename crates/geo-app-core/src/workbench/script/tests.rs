use super::*;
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
