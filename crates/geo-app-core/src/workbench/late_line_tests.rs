//! Edits while the lines of the journal do not have a label that came late.

use super::late_reader_tests::Do::*;
use super::late_reader_tests::{
    assert_rebuilds_alike, assert_same, run, state, value, without, CELLS,
};
use super::late_tests::{assert_replays, documents, labels, set, Document};
use super::sheet::{SheetChange, SheetLine};
use super::waiting_group_tests::slots;
use super::{late_tests, Workbench};
use crate::spreadsheet::{Insert, Selection};
use geo_kernel::spreadsheet::Address;

type Edit = fn(&mut Workbench) -> bool;
type Steps = fn(&mut Workbench);
type Update = fn(Document) -> Workbench;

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

/// An edit that would reach the other object of the name, or give the cell
/// back to the number with all that is said of the vertex, is refused and
/// changes nothing.
#[test]
fn an_edit_by_a_name_that_the_lines_do_not_have_is_refused() {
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
        ("type over another vertex", |wb| type_into(wb, "A1", "7")),
        ("define another vertex again", |wb| {
            wb.run_line("B1 = 7").is_ok()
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

/// A rebuild gives a label again that is in no line. A default name that is
/// free by then goes to another vertex.
#[test]
fn a_rebuild_gives_default_names_again() {
    // The undo step names the vertices `B` and `C`, the text is in the way.
    let script = "k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)\nA = (1, 1)";
    for text in [true, false] {
        for renamed in [true, false] {
            for mut wb in documents(script) {
                run(&mut wb, &[Cell("E1", "B"), Line("Z = (9, 9)")], "undo");
                assert!(wb.undo());
                set(&mut wb, "k", 4.0);
                assert!(labels(&wb).contains(&"C".to_owned()), "{:?}", labels(&wb));
                if !text {
                    assert!(delete(&mut wb, "E1"));
                }
                let before = state(&wb);
                let done = if renamed {
                    rename(&mut wb, "A")
                } else {
                    delete(&mut wb, "A")
                };
                assert!(done, "{:?}", wb.notice);
                let mut names = labels(&wb);
                names
                    .retain(|label| !["E1", "V_{1}", "V_{2}", "W", "c", "k"].contains(&&label[..]));
                assert_eq!(
                    names,
                    if text { ["A", "B"] } else { ["B", "C"] },
                    "{renamed}"
                );
                assert_replays(&wb, "undo");
                assert!(wb.undo());
                assert_same(&state(&wb), &before, "undone");
            }
        }
    }
}

const NAMES: [&str; 2] = ["V_{3}", "V_{4}"];

/// Plays the slider `k` until the conic is an ellipse with four vertices.
pub(super) fn play(wb: &mut Workbench) {
    wb.set_scripts_allowed(true);
    wb.run_command("StartAnimation(k)").unwrap();
    for _ in 0..1000 {
        wb.animate(30.0);
        if matches!(value(wb, "k"), geo_kernel::Value::Number(k) if k > 0.0) {
            break;
        }
    }
    wb.set_animation_running(false);
}

/// The text keeps `V_{3}` and `V_{4}` out of the line, and the update that
/// gave them is in no line either.
fn updates() -> [(&'static str, Update); 3] {
    fn text(document: Document, script: &str) -> Workbench {
        let mut wb = document(script);
        run(&mut wb, &[Line("Z = (9, 9)"), Cell("E1", "V_{3}")], script);
        wb
    }
    [
        ("frame", |document| {
            let script = "k = Slider(-1, 1, 0.5)\nk = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)";
            let mut wb = text(document, script);
            play(&mut wb);
            wb
        }),
        ("window", |document| {
            let script = "Q = Corner(6)\nc: x^2 + (x(Q) - 2000) y^2 = 4\nV = Vertex(c)";
            let mut wb = text(document, script);
            wb.set_window_size([3000, 500]);
            wb
        }),
        ("step", |document| {
            let script = "s = ConstructionStep()\nc: x^2 + (1.5 - s) y^2 = 4\nV = Vertex(c)";
            let mut wb = text(document, script);
            assert!(wb.set_construction_step(0));
            wb
        }),
    ]
}

/// The slider and the step stay as they are in a rebuild, the window tells
/// its size again.
#[test]
fn an_update_that_is_in_no_line_keeps_no_edit_from_being_done() {
    let edits: [(&str, Edit); 4] = [
        ("Z", |wb| delete(wb, "Z")),
        ("E1", |wb| delete(wb, "E1")),
        ("Z", |wb| rename(wb, "Z")),
        ("c", |wb| rename(wb, "c")),
    ];
    for (what, update) in updates() {
        for (gone, edit) in edits {
            for document in [late_tests::typed as Document, late_tests::opened] {
                let mut wb = update(document);
                let mut all = labels(&wb);
                assert!(NAMES.iter().all(|name| all.contains(&(*name).to_owned())));
                assert!(edit(&mut wb), "{what}: {gone}: {:?}", wb.notice);
                all.retain(|label| label != gone);
                let mut now = labels(&wb);
                now.retain(|label| label != "W");
                if what == "window" {
                    all.retain(|label| !NAMES.contains(&&label[..]));
                    assert_eq!(now, all, "{gone}");
                    wb.set_window_size([3000, 500]);
                    assert!(labels(&wb).contains(&"V_{4}".to_owned()), "{gone}");
                } else {
                    assert_eq!(now, all, "{what}: {gone}");
                }
                assert!(wb.undo() && wb.redo(), "{what}: {gone}: {:?}", wb.notice);
            }
        }
    }
}

/// A frame is in no line, so the lines after it can say only the new name of
/// the point that made room.
#[test]
fn an_object_that_made_room_in_a_frame_has_its_new_name_in_its_line() {
    let script = "k = Slider(-1, 1, 0.5)\nk = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)\n\
                  A = (1, 1)\nZ = (9, 9)";
    let point = |wb: &Workbench, label: &str| {
        let c = wb.construction();
        (
            value(wb, label),
            c.drawing_style(c.id(label).unwrap()).color,
        )
    };
    let edits: [(&str, bool, Edit); 6] = [
        ("read the point", true, |wb| {
            wb.run_line("M = Midpoint(V_{4}, A)").is_ok()
        }),
        ("read the vertex", false, |wb| {
            wb.run_line("M = Midpoint(V_{3}, A)").is_ok()
        }),
        ("move the point", true, |wb| place(wb, "V_{4}", 6.0)),
        ("colour the point", true, |wb| {
            wb.run_command("SetColor(V_{4}, \"red\")").is_ok()
        }),
        ("move a point", true, |wb| place(wb, "A", 3.0)),
        ("nothing", true, |_| true),
    ];
    for (what, rebuilt, edit) in edits {
        for mut wb in documents(script) {
            let steps = [
                Cell("E1", "V_{3}"),
                Line("V_{3} = (5, 5)"),
                Line("s = Segment(V_{3}, A)"),
            ];
            run(&mut wb, &steps, what);
            play(&mut wb);
            assert_eq!(labels(&wb).len(), 11, "{:?}", labels(&wb));
            place(&mut wb, "A", 2.0);
            assert!(edit(&mut wb), "{what}: {:?}", wb.notice);
            let before = (state(&wb), point(&wb, "V_{4}"));
            assert_eq!(before.1 .1.is_some(), what == "colour the point");
            assert_eq!(delete(&mut wb, "Z"), rebuilt, "{what}: {:?}", wb.notice);
            if !rebuilt {
                assert_same(&state(&wb), &before.0, what);
                continue;
            }
            assert_same(&state(&wb), &without(&before.0, "Z"), what);
            assert_eq!(point(&wb, "V_{4}"), before.1, "{what}");
            assert_eq!(reopened(&wb, "E1").as_deref(), Some("V_{3}"), "{what}");
            assert!(wb.undo() && wb.undo(), "{what}: {:?}", wb.notice);
            assert!(wb.redo() && wb.redo(), "{what}: {:?}", wb.notice);
            assert_eq!(point(&wb, "V_{4}"), before.1, "{what}: redone");
            assert!(rename(&mut wb, "V_{4}"), "{what}: {:?}", wb.notice);
            assert_eq!(point(&wb, "W"), before.1, "{what}: renamed");
            assert!(delete(&mut wb, "W"), "{what}: {:?}", wb.notice);
        }
    }
}

/// Outputs that wait for their labels get the same ones after a rebuild,
/// also when one of their command made room.
#[test]
fn a_group_that_made_room_still_waits_for_its_names() {
    let vertices = "k = Slider(-1, 1, 0.5)\nk = -1\nn = -1\nc: x^2 + k y^2 = 4\n\
                    h: x^2 + n y^2 = 4\nV = Vertex(c)\nV_{3} = Vertex(h)\nZ = (9, 9)";
    let roots = "f(x) = sin(x)\nh(x) = 0\nb = 10\nR = Intersect(f, h, 1, b)\nd = x(R_{3})\n\
                 n = -1\nq: x^2 + n y^2 = 4\nZ = (9, 9)";
    let cases: [(&str, Steps, Edit); 2] = [
        (vertices, play, |wb| delete(wb, "Z")),
        (
            roots,
            |wb| {
                set(wb, "b", 2.0);
                wb.run_line("R = (6, 8)").unwrap();
                wb.run_line("R_{1} = Vertex(q)").unwrap();
                set(wb, "b", 10.0);
            },
            |wb| rename(wb, "Z"),
        ),
    ];
    for (script, update, edit) in cases {
        for document in [late_tests::typed as Document, late_tests::opened] {
            let named = |rebuilt: bool| {
                let mut wb = document(script);
                update(&mut wb);
                if rebuilt {
                    assert!(edit(&mut wb), "{:?}", wb.notice);
                }
                set(&mut wb, "n", 4.0);
                let mut all: Vec<_> = labels(&wb)
                    .into_iter()
                    .filter(|label| label != "Z" && label != "W")
                    .map(|label| format!("{label} = {:?}", value(&wb, &label)))
                    .collect();
                all.sort();
                all
            };
            assert_eq!(named(true), named(false), "{script}");
        }
    }
}

fn place(wb: &mut Workbench, label: &str, x: f64) -> bool {
    let id = wb.construction().id(label).unwrap();
    wb.move_point(id, x, 1.0)
}

#[test]
fn a_cancelled_drag_takes_its_late_labels_back() {
    for mut wb in documents("k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)") {
        run(&mut wb, &[Cell("E1", "V_{3}")], "drag");
        let before = (state(&wb), wb.undo_depth());
        wb.begin_gesture();
        set(&mut wb, "k", 1.0);
        assert!(labels(&wb).contains(&"V_{4}".to_owned()));
        wb.cancel_gesture();
        assert_same(&state(&wb), &before.0, "cancelled");
        assert_eq!((wb.undo_depth(), wb.notice.clone()), (before.1, None));
    }
}

#[test]
fn a_sheet_edit_that_fails_takes_its_late_labels_back() {
    for mut wb in documents("A1 = -1\nc: x^2 + A1 y^2 = 4\nV = Vertex(c)") {
        run(&mut wb, &[Cell("E1", "V_{3}")], "sheet");
        let before = (state(&wb), wb.undo_depth());
        let lines = ["A1 = 1", "A2 = Midpoint(A1, A1)"];
        let change = SheetChange {
            lines: lines.map(|line| SheetLine::from(line.to_owned())).to_vec(),
            ..SheetChange::default()
        };
        assert!(wb.change_sheet(&change).is_err());
        assert_same(&state(&wb), &before.0, "failed");
        assert_eq!((wb.undo_depth(), wb.notice.clone()), (before.1, None));
    }
}

/// The new line would stand where the tangents were: before the update that
/// gave `C1` to the vertex.
#[test]
fn a_definition_in_an_older_place_names_no_label_that_is_in_no_line() {
    let script = format!("{CELLS}\nP = (5, 5)\ne: x^2 + y^2 = 4\n{{r, s}} = Tangent(P, e)");
    for wb in documents(&script) {
        let mut wb = formula_first(wb);
        let before = state(&wb);
        for line in ["r = C1 + 1", "r = C1_{1} + 1", "r = C1_1 + 1", "r = 2 D1"] {
            assert!(
                wb.run_line(line).is_err(),
                "{line}: {:?}",
                wb.definition("r")
            );
            assert_same(&state(&wb), &before, line);
        }
        wb.run_line("r = A1 + 1").unwrap();
        assert_eq!(wb.definition("r"), Some("A1 + 1"));
        assert_rebuilds_alike(&mut wb, "defined");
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
    let edits: [(&str, Edit); 3] = [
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

/// A formula with a name that a line gets in a frame of an animation left a
/// text in its cell. The command has to list both names all the same: no line
/// has them, and no other step brings the update back.
#[test]
fn a_frame_names_the_lines_beside_a_text_with_one_of_the_names() {
    let script = "A = (0, 0)\nN = (7, 7)\nZ = (6, 6)\nk = Slider(-1, 1, 0.5)\nk = -1\n\
                  P = (k + 1.25, 0)\nc = Circle(A, 1)\nt = Tangent(P, c)";
    fn read(wb: &mut Workbench) {
        run(wb, &[Line("q = Slope(t)")], "a reader");
    }
    let undone: Steps = |wb| {
        read(wb);
        assert!(wb.undo());
    };
    let deleted: Steps = |wb| assert!(delete(wb, "N"));
    let both_deleted: Steps = |wb| {
        read(wb);
        assert!(delete(wb, "N") && delete(wb, "q"));
    };
    for (steps, what) in [
        (undone, "undone"),
        (deleted, "deleted"),
        (both_deleted, "read"),
    ] {
        for mut wb in documents(script) {
            run(&mut wb, &[Cell("E5", "=Slope(t_{1})")], "a text");
            play(&mut wb);
            let before = without(&state(&wb), "N");
            steps(&mut wb);
            // No line has the frames of an animation.
            set(&mut wb, "k", 0.0);
            set(&mut wb, "k", 0.5);
            assert_same(&without(&state(&wb), "N"), &before, what);
            // The first replay without the frames keeps one step more: the one
            // that fixes the order of the two lines there.
            assert!(wb.undo() && wb.redo(), "{what}");
            assert_same(&without(&state(&wb), "N"), &before, what);
            assert_rebuilds_alike(&mut wb, what);
        }
    }
}

/// A new circle right after the frame that named the lines, while the journal
/// does not have the names: both lines keep them, and the cell stays a text.
#[test]
fn a_new_input_right_after_a_frame_keeps_the_names_of_the_lines() {
    let script = "A = (0, 0)\nZ = (6, 6)\nk = Slider(0, 3, 0.5)\nk = 0\n\
                  P = (k, 0)\nc = Circle(A, 1)\nt = Tangent(P, c)";
    for mut wb in documents(script) {
        run(&mut wb, &[Cell("E5", "=Slope(t_{1})")], "a text");
        let text = value(&wb, "E5");
        let named = |wb: &Workbench| slots(wb, "t") == ["t_{1}", "t"];
        play(&mut wb);
        wb.set_animation_running(true);
        for _ in 0..1000 {
            if named(&wb) {
                break;
            }
            wb.animate(30.0);
        }
        wb.set_animation_running(false);
        wb.run_line("c = Circle(A, 1.5)").unwrap();
        assert!(named(&wb), "typed");
        assert_eq!(value(&wb, "E5"), text, "typed");
        let saved = wb.snapshot_text();
        wb.restore_text(&saved).unwrap();
        assert!(named(&wb), "restored");
        assert_eq!(value(&wb, "E5"), text, "restored");
        assert_rebuilds_alike(&mut wb, "restored");
    }
}

/// The definition that a text gets beside such a name is no longer a formula. A
/// text with a random number has to stay one: it draws again.
#[test]
fn a_text_with_a_random_number_stays_a_formula_beside_a_new_name() {
    let script = "A = (0, 0)\nN = (7, 7)\nk = Slider(-1, 1, 0.5)\nk = -1\n\
                  P = (k + 1.25, 0)\nc = Circle(A, 1)\nt = Tangent(P, c)";
    for mut wb in documents(script) {
        let text = Cell("E5", "=Slope(t_{1})");
        let random = Cell("E6", "=\"roll \" + RandomBetween(1, 1000000)");
        run(&mut wb, &[text, random], "two texts");
        set(&mut wb, "k", 0.5);
        assert!(delete(&mut wb, "N"));
        let c = wb.construction();
        assert!(c.has_own_random_draws(c.id("E6").unwrap()));
    }
}
