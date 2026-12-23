//! Edits while the lines of the journal do not have a label that came late.

use super::late_reader_tests::Do::*;
use super::late_reader_tests::{
    assert_rebuilds_alike, assert_same, run, state, value, without, CELLS,
};
use super::late_tests::{assert_replays, documents, labels, set};
use super::Workbench;
use crate::spreadsheet::{Insert, Selection};
use geo_kernel::spreadsheet::Address;

fn delete(wb: &mut Workbench, label: &str) -> bool {
    wb.delete(wb.construction().id(label).unwrap())
}

fn rename(wb: &mut Workbench, label: &str) -> bool {
    wb.rename_object(label, "W").is_ok()
}

fn type_into(wb: &mut Workbench, cell: &str, input: &str) -> bool {
    let cell = Address::parse(cell).unwrap();
    wb.edit_spreadsheet_cell(cell, input).is_ok()
}

fn cell(label: &str) -> Selection {
    let address = Address::parse(label).unwrap();
    Selection::cells(address, address)
}

/// The formula was typed before its cell, so the lines call the number `C1`
/// that is `C1_{1}` now, and no line has the vertex `C1`.
fn formula_first(mut wb: Workbench) -> Workbench {
    let steps = [Line("Z = (9, 9)"), Cell("E1", "=C1 + 1"), Cell("C1", "5")];
    run(&mut wb, &steps, "formula");
    set(&mut wb, "k", 4.0);
    assert_eq!(value(&wb, "E1"), geo_kernel::Value::Number(6.0));
    let vertex = wb.construction().id("C1").unwrap();
    wb.toggle_visible(vertex);
    wb
}

/// An edit that would reach the other object of the name, or give a label to
/// another one in the next rebuild, is refused and changes nothing.
#[test]
fn an_edit_by_a_name_that_the_lines_do_not_have_is_refused() {
    type Edit = fn(&mut Workbench) -> bool;
    let edits: &[(&str, Edit)] = &[
        ("delete the vertex", |wb| delete(wb, "C1")),
        ("delete the number", |wb| delete(wb, "C1_{1}")),
        ("delete another vertex", |wb| delete(wb, "A1")),
        ("delete the conic", |wb| delete(wb, "c")),
        ("delete two vertices", |wb| {
            wb.delete_objects(&["A1".to_owned(), "C1".to_owned()], false)
        }),
        ("rename the vertex", |wb| rename(wb, "C1")),
        ("rename the number", |wb| rename(wb, "C1_{1}")),
        ("rename another vertex", |wb| rename(wb, "A1")),
        ("define the vertex again", |wb| {
            wb.run_line("C1 = (1, 1)").is_ok()
        }),
        ("empty the cell", |wb| type_into(wb, "C1", "")),
        ("type into the cell", |wb| type_into(wb, "C1", "7")),
        ("delete the column", |wb| {
            wb.delete_columns(cell("C1")).is_ok()
        }),
        ("insert a column before it", |wb| {
            wb.insert_cells(cell("B1"), Insert::Left).is_ok()
        }),
        ("delete a column before it", |wb| {
            wb.delete_columns(cell("B1")).is_ok()
        }),
    ];
    for &(what, edit) in edits {
        for (at, wb) in documents(CELLS).into_iter().enumerate() {
            let what = format!("{what}, {}", ["typed", "opened"][at]);
            let mut wb = formula_first(wb);
            let before = state(&wb);
            assert!(!edit(&mut wb), "{what}: {:?}", labels(&wb));
            assert_same(&state(&wb), &before, &what);
            assert_rebuilds_alike(&mut wb, &what);
        }
    }
}

#[test]
fn other_edits_are_done_beside_a_label_that_is_in_no_line() {
    for wb in documents(CELLS) {
        let mut wb = formula_first(wb);
        let before = state(&wb);
        assert!(wb.run_line("C1_{1} = 2 k").is_ok());
        assert_eq!(value(&wb, "C1_{1}"), geo_kernel::Value::Number(8.0));
        assert_eq!(value(&wb, "E1"), geo_kernel::Value::Number(9.0));
        assert_rebuilds_alike(&mut wb, "defined again");
        assert!(wb.undo());
        assert_same(&state(&wb), &before, "undone");
        // The lines after the update have names of their own by now, so they
        // stay without the formula too.
        assert!(delete(&mut wb, "E1"));
        assert_same(&state(&wb), &without(&before, "E1"), "deleted");
        assert!(!rename(&mut wb, "C1_{1}") && !delete(&mut wb, "C1"));
        assert_rebuilds_alike(&mut wb, "deleted");
    }
}

/// The line of a later command whose outputs still wait stays as it is: in a
/// list the cells would have no name to wait for.
#[test]
fn a_late_label_leaves_the_names_of_a_later_group_alone() {
    let script = "k = -1\nn = -1\nc: x^2 + k y^2 = 4\nh: x^2 + n y^2 = 4\nV = Vertex(c)\n\
                  Z = (9, 9)";
    for mut wb in documents(script) {
        run(&mut wb, &[Cell("A1", "=Vertex(h)")], "group");
        set(&mut wb, "k", 4.0);
        assert_eq!(wb.definition("V_{3}"), Some("Vertex(c)"));
        let unrelated = wb.construction().id("Z").unwrap();
        assert!(wb.delete(unrelated));
        set(&mut wb, "n", 4.0);
        for label in ["B1", "C1", "D1"] {
            assert_eq!(wb.definition(label), Some("Vertex(h)"), "{label}");
        }
        assert_replays(&wb, "group");
    }
}

/// A rebuild gives a label again that is in no line: it has to go to the same
/// object, or the edit is refused.
#[test]
fn no_edit_moves_a_label_that_is_in_no_line() {
    // The undo step names the vertices `B` and `C`, the text is in the way.
    let script = "k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)\nA = (1, 1)";
    for mut wb in documents(script) {
        run(&mut wb, &[Cell("E1", "B"), Line("Z = (9, 9)")], "undo");
        assert!(wb.undo());
        set(&mut wb, "k", 4.0);
        assert!(labels(&wb).contains(&"C".to_owned()), "{:?}", labels(&wb));
        let before = state(&wb);
        // Without the point the vertices would be `A` and `B`.
        let point = wb.construction().id("A").unwrap();
        assert!(!wb.delete(point));
        assert_same(&state(&wb), &before, "refused");
        let text = wb.construction().id("E1").unwrap();
        assert!(wb.delete(text));
        let point = wb.construction().id("A").unwrap();
        assert!(wb.delete(point));
        let names = labels(&wb);
        assert_eq!(names, ["B", "C", "V_{1}", "V_{2}", "c", "k"]);
        assert_replays(&wb, "undo");
    }
}

/// The rebuild that deletes the text writes the labels down.
#[test]
fn a_label_goes_into_the_line_once_the_text_is_deleted() {
    for mut wb in documents("k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)\nZ = (9, 9)") {
        run(&mut wb, &[Cell("E1", "V_{3}")], "text");
        set(&mut wb, "k", 4.0);
        assert_eq!(wb.definition("V_{3}"), None);
        assert!(!rename(&mut wb, "V_{3}"));
        assert!(delete(&mut wb, "E1"));
        assert_eq!(wb.definition("V_{3}"), Some("Vertex(c)"));
        assert!(rename(&mut wb, "V_{3}"));
        assert_replays(&wb, "written");
    }
}

/// The text keeps every late label out of the lines. A list of the renamed
/// output and the one beside it would leave the others without a name.
#[test]
fn a_rename_beside_outputs_that_are_in_no_line_is_refused() {
    let script = "k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)\nZ = (9, 9)";
    for mut wb in documents(script) {
        let steps = [Cell("E1", "V_{3}"), Line("A1 = Vertex(c)")];
        run(&mut wb, &steps, "rename");
        set(&mut wb, "k", 4.0);
        let before = state(&wb);
        for label in ["A1", "B1", "C1", "V_{1}", "V_{3}"] {
            assert!(!rename(&mut wb, label), "{label}: {:?}", labels(&wb));
            assert_same(&state(&wb), &before, label);
        }
        assert_rebuilds_alike(&mut wb, "rename");
    }
}

#[test]
fn a_copy_takes_the_object_that_has_the_name() {
    for mut wb in documents(CELLS) {
        let steps = [Line("S = C1 + k"), Cell("C1", "5"), Line("q = 2 C1")];
        run(&mut wb, &steps, "copy");
        set(&mut wb, "k", 4.0);
        // The vertex has no line of its own.
        assert!(wb.copy_objects(&["C1".to_owned()]).unwrap().is_none());
        let mut copied = wb.copy_objects(&["q".to_owned()]).unwrap().unwrap();
        let q = value(&wb, "q");
        for name in wb.paste_objects(&mut copied).unwrap() {
            let kept = !name.starts_with('q') || value(&wb, &name) == q;
            assert!(kept, "{name}: {:?}", value(&wb, &name));
        }
        assert_eq!(value(&wb, "q"), q);
        assert_replays(&wb, "copy");
    }
}

/// A range whose cells lost their addresses keeps its cells.
#[test]
fn a_range_typed_before_its_cells_keeps_them() {
    for mut wb in documents(CELLS) {
        let steps = [
            Line("Z = (9, 9)"),
            Cell("E1", "=Sum(C1:D1)"),
            Cell("C1", "5"),
            Cell("D1", "6"),
        ];
        run(&mut wb, &steps, "range");
        set(&mut wb, "k", 4.0);
        let before = state(&wb);
        assert_replays(&wb, "range");
        // A file has no way to say it.
        assert_eq!(reopened(&wb, "E1").as_deref(), Some("Sum(C1_{1}:D1_{1})"));
        let unrelated = wb.construction().id("Z").unwrap();
        assert!(wb.delete(unrelated));
        assert_same(&state(&wb), &without(&before, "Z"), "deleted");
        assert!(wb.undo());
        assert_same(&state(&wb), &before, "undone");
    }
}

/// The text of an object in the saved file.
fn reopened(wb: &Workbench, label: &str) -> Option<String> {
    let bytes = wb.export_ggb(None).unwrap();
    let mut opened = Workbench::default();
    opened.load_bytes(&bytes, "saved.ggb").unwrap();
    let c = opened.construction();
    c.text(c.id(label).unwrap()).map(str::to_owned)
}

/// The empty cell has no address any more: it is an undefined number then.
#[test]
fn an_empty_cell_that_makes_room_is_a_number_in_a_file() {
    for mut wb in documents(CELLS) {
        run(&mut wb, &[Cell("E1", "=C1 + 1")], "empty");
        set(&mut wb, "k", 4.0);
        assert_eq!(value(&wb, "E1"), geo_kernel::Value::Undefined);
        assert!(!labels(&wb).contains(&"C1_{1}".to_owned()));
        assert_replays(&wb, "empty");
        let bytes = wb.export_ggb(None).unwrap();
        let mut opened = Workbench::default();
        opened.load_bytes(&bytes, "saved.ggb").unwrap();
        for label in ["E1", "C1_{1}"] {
            assert_eq!(value(&opened, label), geo_kernel::Value::Undefined);
        }
        assert_eq!(labels(&opened).len(), labels(&wb).len() + 1);
    }
}

/// Without the vertices the formula reads the empty cell again.
#[test]
fn the_command_beside_an_empty_cell_can_be_deleted() {
    let edits: [(&str, fn(&mut Workbench) -> bool); 3] = [
        ("conic", |wb| delete(wb, "c")),
        ("vertex", |wb| delete(wb, "A1")),
        ("column", |wb| wb.delete_columns(cell("B1")).is_ok()),
    ];
    for (what, edit) in edits {
        for mut wb in documents(CELLS) {
            run(&mut wb, &[Line("Z = (9, 9)"), Cell("E1", "=C1 + 1")], what);
            set(&mut wb, "k", 4.0);
            assert!(edit(&mut wb), "{what}: {:?}", wb.notice);
            let mut names = labels(&wb);
            names.retain(|label| label != "c" && label != "k");
            let formula = if what == "column" { "D1" } else { "E1" };
            assert_eq!(names, [formula, "Z"], "{what}");
            assert_eq!(value(&wb, formula), geo_kernel::Value::Undefined);
            assert_replays(&wb, what);
            assert!(wb.undo());
            assert!(labels(&wb).contains(&"D1".to_owned()), "{what}");
        }
    }
}
