//! Late labels in cells, beside objects that were defined twice and in groups
//! that still wait.

use super::late_tests::{assert_replays, labels, set, HYPERBOLA};
use super::Workbench;
use geo_kernel::spreadsheet::Address;
use geo_kernel::Value;

const CONIC: &str = "k = -1\nc: x^2 + k y^2 = 4";

fn edit(wb: &mut Workbench, cell: &str, input: &str) {
    wb.edit_spreadsheet_cell(Address::parse(cell).unwrap(), input)
        .unwrap_or_else(|e| panic!("{cell}: {e}"));
}

fn input(wb: &Workbench, cell: &str) -> Option<String> {
    let input = wb
        .construction()
        .spreadsheet_input(Address::parse(cell).unwrap())?;
    Some(input.into_owned())
}

fn value(wb: &Workbench, label: &str) -> Value {
    let c = wb.construction();
    c.value(c.id(label).unwrap_or_else(|| panic!("no {label}")))
}

/// Deletes, renames, undoes and redoes beside the objects of the document.
fn assert_editable(wb: &mut Workbench, what: &str) {
    assert_replays(wb, what);
    let before = labels(wb);
    let step = |wb: &mut Workbench, line: &str| {
        wb.run_line(line)
            .unwrap_or_else(|e| panic!("{what}: {line}: {e}"));
    };
    step(wb, "Z = (9, 9)");
    step(wb, "Y = (8, 8)");
    assert!(wb.undo() && wb.redo(), "{what}: {:?}", wb.notice);
    wb.rename_object("Y", "X")
        .unwrap_or_else(|e| panic!("{what}: rename: {e}"));
    for label in ["X", "Z"] {
        let id = wb.construction().id(label).unwrap();
        assert!(wb.delete(id), "{what}: {label}: {:?}", wb.notice);
    }
    assert_eq!(labels(wb), before, "{what}");
    for _ in 0..5 {
        assert!(wb.undo(), "{what}: {:?}", wb.notice);
    }
    assert_eq!(labels(wb), before, "{what}: undone");
    for _ in 0..5 {
        assert!(wb.redo(), "{what}: {:?}", wb.notice);
    }
    assert_eq!(labels(wb), before, "{what}: redone");
    assert_replays(wb, what);
}

#[test]
fn a_late_label_of_a_sheet_formula() {
    let mut wb = Workbench::from_script(CONIC).unwrap();
    edit(&mut wb, "A1", "= Vertex( c )");
    assert_eq!(labels(&wb), ["A1", "B1", "c", "k"]);
    let typed = input(&wb, "A1");
    set(&mut wb, "k", 1.0);
    assert_eq!(labels(&wb), ["A1", "B1", "C1", "D1", "c", "k"]);
    assert_editable(&mut wb, "formula");
    assert_eq!(input(&wb, "A1"), typed);
    assert_eq!(wb.definition("C1"), Some("Vertex( c )"));
    // The editor shows the objects of the formula by their names.
    wb.rename_object("c", "d").unwrap();
    assert_eq!(input(&wb, "A1").as_deref(), Some("= Vertex( d )"));
    assert_replays(&wb, "renamed conic");
    assert!(wb.undo());
    wb.rename_object("C1", "W").unwrap();
    assert_eq!(labels(&wb), ["A1", "B1", "D1", "W", "c", "k"]);
    assert_replays(&wb, "renamed");
    assert!(wb.undo());
    let late = wb.construction().id("D1").unwrap();
    assert!(wb.delete(late));
    assert_eq!(labels(&wb), ["c", "k"]);
    assert!(wb.undo());
    assert_eq!(labels(&wb), ["A1", "B1", "C1", "D1", "c", "k"]);
    assert_replays(&wb, "undone");
}

#[test]
fn a_late_side_of_a_polygon_in_a_cell() {
    let script = "A = (0, 0)\nB = (2, 0)\nn = -1\nC = (0, sqrt(n))\nA1 = Polygon(A, B, C)";
    let mut wb = Workbench::from_script(script).unwrap();
    assert_eq!(labels(&wb), ["A", "A1", "B", "C", "c", "n"]);
    set(&mut wb, "n", 4.0);
    assert_eq!(labels(&wb), ["A", "A1", "B", "C", "a", "b", "c", "n"]);
    assert_eq!(wb.definition("b"), Some("Polygon(A, B, C)"));
    assert_editable(&mut wb, "polygon");
}

#[test]
fn a_sheet_formula_with_several_results_after_a_late_label() {
    let script = format!("{HYPERBOLA}\nD = (5, 0)\ne: x^2 / 9 + y^2 / 4 = 1");
    let mut wb = Workbench::from_script(&script).unwrap();
    edit(&mut wb, "A2", "=Tangent(D, e)");
    edit(&mut wb, "A3", "=x(D) + 1");
    edit(&mut wb, "A4", "some text");
    let before = labels(&wb);
    set(&mut wb, "k", 1.0);
    assert_eq!(labels(&wb).len(), before.len() + 2);
    assert_editable(&mut wb, "formula");
    assert_eq!(input(&wb, "A2").as_deref(), Some("=Tangent(D, e)"));
}

#[test]
fn an_object_defined_twice_makes_room_for_a_late_label() {
    let mut wb = Workbench::from_script(HYPERBOLA).unwrap();
    wb.run_line("V_{3} = (5, 5)").unwrap();
    wb.run_line("V_{3} = (6, 6)").unwrap();
    set(&mut wb, "k", 1.0);
    let all = ["V_{1}", "V_{2}", "V_{3}", "V_{4}", "V_{5}", "c", "k"];
    assert_eq!(labels(&wb), all);
    assert_eq!(value(&wb, "V_{4}"), Value::Point { x: 6.0, y: 6.0 });
    assert_eq!(wb.definition("V_{3}"), Some("Vertex(c)"));
    assert_eq!(wb.definition("V_{5}"), Some("Vertex(c)"));
    assert_eq!(wb.definition("V_{4}"), Some("(6, 6)"));
    assert_editable(&mut wb, "point");
}

#[test]
fn a_cell_makes_room_for_a_late_label() {
    let inputs: [&[&str]; 9] = [
        &["5"],
        &["5", "7"],
        &["=k + 1"],
        &["(3, 4)"],
        &["some text"],
        &["\"quoted\""],
        &["5", "some text"],
        &["some text", "5"],
        &["(3, 4)", "5"],
    ];
    for typed in inputs {
        let mut wb = Workbench::from_script(&format!("{CONIC}\nA1 = Vertex(c)")).unwrap();
        for input in typed {
            edit(&mut wb, "C1", input);
        }
        wb.run_line("r = C1").unwrap();
        let shown = wb
            .construction()
            .spreadsheet_display(Address::parse("C1").unwrap());
        set(&mut wb, "k", 1.0);
        let what = format!("{typed:?}");
        let all = ["A1", "B1", "C1", "C1_{1}", "D1", "c", "k", "r"];
        assert_eq!(labels(&wb), all, "{what}");
        assert_eq!(wb.definition("C1"), Some("Vertex(c)"), "{what}");
        assert_eq!(wb.definition("r"), Some("C1_{1}"), "{what}");
        if typed != ["=k + 1"] {
            let c = wb.construction();
            let id = c.id("C1_{1}").unwrap();
            let now = match c.text(id) {
                Some(text) => text.to_owned(),
                None => c.object_literal(id, true).unwrap(),
            };
            assert_eq!(now, shown, "{what}");
        }
        assert_editable(&mut wb, &what);
    }
}

/// The formula reads the empty cell that was there first, a replay with the
/// label in the line of the command would give it the vertex.
#[test]
fn a_line_that_would_replay_otherwise_stays_as_it_is() {
    let mut wb = Workbench::from_script(&format!("{CONIC}\nA1 = Vertex(c)\nS = C1 + 1")).unwrap();
    set(&mut wb, "k", 1.0);
    assert_eq!(labels(&wb), ["A1", "B1", "C1", "D1", "S", "c", "k"]);
    let text = wb.snapshot_text();
    assert!(
        text.contains("\nA1 = Vertex(c) # labels: A1, B1\n"),
        "{text}"
    );
    assert_editable(&mut wb, "empty cell");
}

/// The same in a script that moves the objects itself.
#[test]
fn a_script_gives_late_labels() {
    let script = format!("{HYPERBOLA}\nV_{{3}} = (5, 5)\nV_{{3}} = (6, 6)\nSetValue(k, 1)");
    let mut wb = Workbench::from_script(&script).unwrap();
    assert_eq!(wb.definition("V_{3}"), Some("Vertex(c)"));
    assert_eq!(wb.definition("V_{4}"), Some("(6, 6)"));
    assert_editable(&mut wb, "script");
    let script = format!("{CONIC}\nA1 = Vertex(c)\nS = C1 + 1\nSetValue(k, 1)");
    let mut wb = Workbench::from_script(&script).unwrap();
    assert_eq!(labels(&wb), ["A1", "B1", "C1", "D1", "S", "c", "k"]);
    let text = wb.snapshot_text();
    assert!(
        text.contains("\nA1 = Vertex(c) # labels: A1, B1\n"),
        "{text}"
    );
    assert_editable(&mut wb, "empty cell");
}

/// A name that is no cell address takes what was typed.
#[test]
fn a_typed_cell_can_take_another_name() {
    let script = format!("{CONIC}\ne: x^2 / 9 + y^2 / 4 = 1");
    for (typed, definition) in [
        ("5", "5"),
        ("=k + 1", "k + 1"),
        ("some text", "\"some text\""),
        ("=Vertex(e)", "Vertex(e)"),
    ] {
        let mut wb = Workbench::from_script(&script).unwrap();
        edit(&mut wb, "A1", typed);
        let before = (labels(&wb).len(), value(&wb, "A1"));
        wb.rename_object("A1", "W")
            .unwrap_or_else(|e| panic!("{typed}: {e}"));
        assert_eq!((labels(&wb).len(), value(&wb, "W")), before, "{typed}");
        assert_eq!(wb.definition("W"), Some(definition), "{typed}");
        assert_editable(&mut wb, typed);
    }
}

/// `V = Vertex(c)` waits for `V_{3}` twice, and the one that comes first
/// moves on to the first free index (`lateoutputs-latepartial-002`). A
/// rename after which the line would wait for other names is refused.
#[test]
fn a_rename_never_changes_the_names_that_outputs_wait_for() {
    let first: &[_] = &[("V_{1}", "U", true)];
    let both: &[_] = &[("V_{1}", "U", true), ("V_{2}", "W", false)];
    let renames = [
        (first, ["V_{1}", "V_{3}"]),
        (both, ["V_{1}", "V_{3}"]),
        (&[("V_{1}", "P_{7}", false)], ["V_{3}", "V_{4}"]),
        (&[("V_{2}", "V_{9}", false)], ["V_{3}", "V_{4}"]),
    ];
    for (pairs, late) in renames {
        let mut wb = Workbench::from_script(HYPERBOLA).unwrap();
        for &(from, to, done) in pairs {
            let state = |wb: &Workbench| (labels(wb), wb.snapshot_text(), wb.undo_depth());
            let before = state(&wb);
            let renamed = wb.rename_object(from, to);
            assert_eq!(renamed.is_ok(), done, "{pairs:?}: {to}: {renamed:?}");
            assert_eq!(state(&wb) == before, !done, "{pairs:?}: {to}");
        }
        let before = labels(&wb);
        set(&mut wb, "k", 1.0);
        let mut new = labels(&wb);
        new.retain(|label| !before.contains(label));
        assert_eq!(new, late, "{pairs:?}");
        assert_editable(&mut wb, &format!("{pairs:?}"));
    }
}

#[test]
fn a_rename_touches_no_other_group_that_waits() {
    for typed in [false, true] {
        let mut wb = Workbench::from_script(&format!("{CONIC}\nV = Vertex(c)")).unwrap();
        if typed {
            edit(&mut wb, "A1", "=Vertex(c)");
        } else {
            wb.run_line("A1 = Vertex(c)").unwrap();
        }
        wb.rename_object("k", "m").unwrap();
        wb.rename_object("V_{1}", "U").unwrap();
        let line = if typed {
            "\nA1 = $cell(\"=Vertex(c)\")"
        } else {
            "\nA1 = Vertex(c)"
        };
        assert!(wb.snapshot_text().contains(line), "{}", wb.snapshot_text());
        set(&mut wb, "m", 1.0);
        let all = [
            "A1", "B1", "C1", "D1", "U", "V_{1}", "V_{2}", "V_{3}", "c", "m",
        ];
        assert_eq!(labels(&wb), all, "{typed}");
        assert_editable(&mut wb, "cells");
    }
}

/// The names of the other outputs follow from the cell of the first one, so
/// a cell of a group that waits keeps its address.
#[test]
fn a_cell_of_a_group_that_waits_keeps_its_name() {
    for label in ["A1", "B1"] {
        let mut wb = Workbench::from_script(&format!("{CONIC}\nA1 = Vertex(c)")).unwrap();
        let before = wb.snapshot_text();
        assert!(wb.rename_object(label, "W").is_err(), "{label}");
        assert_eq!(wb.snapshot_text(), before);
        set(&mut wb, "k", 1.0);
        assert_eq!(labels(&wb), ["A1", "B1", "C1", "D1", "c", "k"]);
        assert_editable(&mut wb, label);
    }
}
