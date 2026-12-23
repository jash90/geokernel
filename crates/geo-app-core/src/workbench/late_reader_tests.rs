//! What reads the name of an output before or after the output gets it: a
//! rebuild of the document changes no value, no kind and no definition.

use super::late_tests::{assert_replays, documents, labels, set, HYPERBOLA};
use super::Workbench;
use crate::properties::Field;
use geo_kernel::spreadsheet::Address;

const CELLS: &str = "k = -1\nc: x^2 + k y^2 = 4\nA1 = Vertex(c)";
const POLYGON: &str = "A = (0, 0)\nB = (2, 0)\nk = -1\nC = (0, sqrt(k))\np = Polygon(A, B, C)";

enum Do {
    Line(&'static str),
    Cell(&'static str, &'static str),
    Edit(&'static str, Field, &'static str),
    Script(&'static str, &'static str),
}
use Do::*;

fn run(wb: &mut Workbench, steps: &[Do], what: &str) {
    for step in steps {
        let done = match *step {
            Line(line) => wb.run_line(line),
            Cell(cell, input) => wb.edit_spreadsheet_cell(Address::parse(cell).unwrap(), input),
            Edit(label, field, value) => wb
                .edit_property(&[label.to_owned()], field, value, None)
                .map_err(|e| format!("{e:?}")),
            Script(label, text) => {
                wb.set_scripts_allowed(true);
                let done = wb.attach_script(label, "click", text);
                wb.set_scripts_allowed(false);
                done
            }
        };
        done.unwrap_or_else(|e| panic!("{what}: {e}"));
    }
}

/// Everything the document says of its objects, one line each.
fn state(wb: &Workbench) -> Vec<String> {
    describe(wb, |label| format!("{:?}", wb.definition(label)))
}

/// The same with the objects that a definition reads in the place of its
/// text: a saved file writes another one.
fn content(wb: &Workbench) -> Vec<String> {
    let c = wb.construction();
    // A script shows its numbers, a file does not.
    let shown = |line: String| {
        line.replace(", true, [", ", _, [")
            .replace(", false, [", ", _, [")
    };
    let lines = describe(wb, |label| {
        let reads = c.reads(c.id(label).unwrap());
        let reads: Vec<_> = reads.into_iter().map(|id| c.label(id)).collect();
        format!("{reads:?}")
    });
    lines.into_iter().map(shown).collect()
}

fn describe(wb: &Workbench, definition: impl Fn(&str) -> String) -> Vec<String> {
    let c = wb.construction();
    labels(wb)
        .iter()
        .map(|label| {
            let id = c.id(label).unwrap();
            let shown = [
                Field::Condition,
                Field::SliderMin,
                Field::SliderMax,
                Field::DynamicRed,
            ]
            .map(|field| wb.property_value(id, field));
            let scripts: Vec<_> = c.object_scripts(label).iter().map(|s| &s.text).collect();
            let input = Address::parse(label).and_then(|cell| c.spreadsheet_input(cell));
            format!(
                "{label}: {:?} {:?} = {} {input:?}, {shown:?}, {}, {scripts:?}",
                c.kind(id),
                c.text(id)
                    .map_or_else(|| format!("{:?}", c.value(id)), str::to_owned),
                definition(label),
                wb.is_visible(id),
            )
        })
        .collect()
}

fn value(wb: &Workbench, label: &str) -> geo_kernel::Value {
    let c = wb.construction();
    c.value(c.id(label).unwrap())
}

fn without(state: &[String], label: &str) -> Vec<String> {
    let mut state = state.to_vec();
    state.retain(|line| !line.starts_with(&format!("{label}: ")));
    state
}

fn assert_same(now: &[String], before: &[String], what: &str) {
    let only = |a: &[String], b: &[String]| -> Vec<String> {
        a.iter().filter(|line| !b.contains(line)).cloned().collect()
    };
    let (now, before) = (only(now, before), only(before, now));
    assert!(
        now.is_empty() && before.is_empty(),
        "{what}: now {now:#?}, before {before:#?}"
    );
}

fn assert_opens_alike(wb: &Workbench, what: &str) {
    let bytes = wb
        .export_ggb(None)
        .unwrap_or_else(|e| panic!("{what}: {e:?}"));
    let mut opened = Workbench::default();
    opened.load_bytes(&bytes, "saved.ggb").unwrap();
    assert_same(&content(&opened), &content(wb), &format!("{what}: opened"));
    let first = state(&opened);
    let unrelated = opened.construction().id("Z").unwrap();
    assert!(opened.delete(unrelated), "{what}: {:?}", opened.notice);
    let rest = without(&first, "Z");
    assert_same(&state(&opened), &rest, &format!("{what}: opened, rebuilt"));
}

/// Rebuilds the document in every way there is.
fn assert_rebuilds_alike(wb: &mut Workbench, what: &str) {
    let before = state(wb);
    assert_opens_alike(wb, what);
    assert_replays(wb, what);
    // A script that somebody saved, read again.
    let mut read = Workbench::from_script(&wb.log.to_script()).unwrap();
    assert_same(&content(&read), &content(wb), &format!("{what}: read"));
    assert_replays(&read, &format!("{what}: read"));
    let first = state(&read);
    let unrelated = read.construction().id("Z").unwrap();
    assert!(read.delete(unrelated), "{what}: read: {:?}", read.notice);
    let rest = without(&first, "Z");
    assert_same(&state(&read), &rest, &format!("{what}: read, rebuilt"));

    let rest = without(&before, "Z");
    let unrelated = wb.construction().id("Z").unwrap();
    assert!(wb.delete(unrelated), "{what}: {:?}", wb.notice);
    assert_same(&state(wb), &rest, &format!("{what}: deleted"));
    assert!(wb.undo(), "{what}: {:?}", wb.notice);
    assert_same(&state(wb), &before, &format!("{what}: undone"));
    assert!(wb.redo(), "{what}: {:?}", wb.notice);
    assert_same(&state(wb), &rest, &format!("{what}: redone"));
    assert!(wb.undo(), "{what}: {:?}", wb.notice);
    wb.rename_object("Z", "Y").unwrap();
    let renamed = without(&state(wb), "Y");
    assert_same(&renamed, &rest, &format!("{what}: renamed"));
    assert!(wb.undo(), "{what}: {:?}", wb.notice);

    assert_opens_alike(wb, &format!("{what}: rebuilt"));
}

#[test]
fn a_late_label_changes_nothing_that_reads_a_name() {
    let cases: &[(&str, &str, &[Do])] = &[
        (
            "a formula typed before its cell",
            CELLS,
            &[Cell("E1", "=C1 + 1"), Cell("C1", "5")],
        ),
        (
            "a formula typed before a cell with a point",
            CELLS,
            &[Cell("E1", "=x(C1)"), Cell("C1", "(3, 4)")],
        ),
        (
            "a formula typed after its cell",
            CELLS,
            &[Cell("C1", "5"), Cell("E1", "=C1 + 1")],
        ),
        (
            "a formula that left a text",
            CELLS,
            &[Cell("C1", "note"), Cell("E1", "=x(C1)")],
        ),
        (
            "a point that took a number",
            CELLS,
            &[Cell("C1", "(3, 4)"), Cell("C1", "=x(C1)")],
        ),
        (
            "a group in cells that waits for names of its own",
            "k = -1\nn = -1\nc: x^2 + k y^2 = 4\nh: x^2 + n y^2 = 4\nV = Vertex(c)",
            &[Cell("A1", "=Vertex(h)")],
        ),
        (
            "a text that names its cell",
            CELLS,
            &[Cell("C1", "5"), Cell("E1", "C1 is five")],
        ),
        (
            "a formula without an equals sign",
            CELLS,
            &[Cell("C1", "5"), Cell("E1", "C1 + 1")],
        ),
        ("a cell with the name", HYPERBOLA, &[Cell("E1", "V_{3}")]),
        (
            "a cell with an expression of the name",
            HYPERBOLA,
            &[Cell("E1", "V_{3} + (1, 1)")],
        ),
        ("a cell beside a side", POLYGON, &[Cell("E1", "b + 1")]),
        ("a cell with a side", POLYGON, &[Cell("E1", "a")]),
        (
            "a number that a side moves",
            POLYGON,
            &[Line("b = 7"), Line("q = b + 1")],
        ),
        ("a function of a side", POLYGON, &[Line("g(b) = b + 1")]),
        (
            "a text with the name of a cell",
            CELLS,
            &[Line("T = \"at \" + C1"), Cell("C1", "5")],
        ),
        (
            "a text with a moved point",
            HYPERBOLA,
            &[Line("V_{3} = (5, 5)"), Line("T = \"at \" + V_{3}")],
        ),
        (
            "a text cell beside a name",
            HYPERBOLA,
            &[Cell("E1", "\"at \" + V_{3}")],
        ),
        (
            "a condition with a cell that was empty",
            CELLS,
            &[
                Line("S = C1 + (1, 1)"),
                Cell("C1", "5"),
                Edit("S", Field::Condition, "C1 > 3"),
            ],
        ),
        (
            "a condition with a moved point",
            HYPERBOLA,
            &[
                Line("V_{3} = (5, 5)"),
                Line("S = (1, 1)"),
                Edit("S", Field::Condition, "x(V_{3}) > 4"),
            ],
        ),
        (
            "a condition beside a formula that comes first",
            CELLS,
            &[
                Cell("E1", "=C1 + 1"),
                Cell("C1", "5"),
                Line("S = (1, 1)"),
                Edit("S", Field::Condition, "C1 > 3"),
            ],
        ),
        (
            "a slider with a cell as its end",
            CELLS,
            &[
                Cell("C1", "5"),
                Line("s = Slider(0, 9)"),
                Edit("s", Field::SliderMax, "C1"),
            ],
        ),
        (
            "a slider with a moved end",
            POLYGON,
            &[
                Line("b = 7"),
                Line("s = Slider(0, 9)"),
                Edit("s", Field::SliderMax, "b"),
            ],
        ),
        (
            "a colour with a moved point",
            HYPERBOLA,
            &[
                Line("V_{3} = (5, 5)"),
                Line("S = (1, 1)"),
                Edit("S", Field::DynamicRed, "x(V_{3}) / 10"),
            ],
        ),
        (
            "a reader of a moved point",
            HYPERBOLA,
            &[
                Line("V_{3} = (5, 5)"),
                Line("M = Midpoint(V_{3}, (0, 0))"),
                Line("N = 2 V_{3} + M"),
            ],
        ),
        (
            "a cell with the name of a moved point",
            HYPERBOLA,
            &[Cell("E1", "V_{3}"), Line("V_{3} = (5, 5)")],
        ),
        (
            "a script with the name",
            HYPERBOLA,
            &[
                Line("V_{3} = (5, 5)"),
                Script("V_{3}", "SetValue(V_{3}, (1, 1))"),
                Script("c", "SetValue(V_{3}, (1, 1))"),
            ],
        ),
    ];
    let mut failed = Vec::new();
    for (what, script, steps) in cases {
        for (at, mut wb) in documents(script).into_iter().enumerate() {
            let what = format!("{what}, {}", ["typed", "opened"][at]);
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run(&mut wb, &[Line("Z = (9, 9)")], &what);
                run(&mut wb, steps, &what);
                let before = labels(&wb).len();
                set(&mut wb, "k", 4.0);
                assert!(labels(&wb).len() > before, "{what}: no late label");
                assert_rebuilds_alike(&mut wb, &what);
            }));
            if result.is_err() {
                failed.push(what);
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The journal kept its lines, so its names for `C1` and `C1_{1}` are other
/// ones than the names they have now: an edit does what it says or nothing.
#[test]
fn an_edit_never_reaches_another_object_with_the_name() {
    type Edit = fn(&mut Workbench) -> bool;
    fn delete(wb: &mut Workbench, label: &str) -> bool {
        wb.delete(wb.construction().id(label).unwrap())
    }
    fn delete_all(wb: &mut Workbench, labels: &[&str]) -> bool {
        let labels: Vec<_> = labels.iter().map(|&label| label.to_owned()).collect();
        wb.delete_objects(&labels, false)
    }
    fn cell(wb: &mut Workbench, cell: &str, input: &str) -> bool {
        let cell = Address::parse(cell).unwrap();
        wb.edit_spreadsheet_cell(cell, input).is_ok()
    }
    // What goes, and what comes, when the edit is done.
    let edits: &[(&str, Edit, &[&str], &[&str])] = &[
        (
            "delete the vertex",
            |wb| delete(wb, "C1"),
            &["A1", "B1", "C1", "D1"],
            &[],
        ),
        (
            "delete the number",
            |wb| delete(wb, "C1_{1}"),
            &["C1_{1}", "E1"],
            &[],
        ),
        (
            "delete the conic",
            |wb| delete(wb, "c"),
            &["A1", "B1", "C1", "D1", "c"],
            &[],
        ),
        (
            "delete the vertices",
            |wb| delete_all(wb, &["A1", "C1"]),
            &["A1", "B1", "C1", "D1"],
            &[],
        ),
        ("delete the formula", |wb| delete(wb, "E1"), &["E1"], &[]),
        (
            "rename the vertex",
            |wb| wb.rename_object("C1", "W").is_ok(),
            &["C1"],
            &["W"],
        ),
        (
            "rename the number",
            |wb| wb.rename_object("C1_{1}", "W").is_ok(),
            &["C1_{1}"],
            &["W"],
        ),
        (
            "empty the cell of the vertex",
            |wb| cell(wb, "C1", ""),
            &["A1", "B1", "C1", "D1"],
            &[],
        ),
        (
            "type into the cell of the vertex",
            |wb| cell(wb, "C1", "7"),
            &["A1", "B1", "D1"],
            &[],
        ),
        (
            "define the number again",
            |wb| wb.run_line("C1_{1} = 2 k").is_ok(),
            &[],
            &[],
        ),
    ];
    for &(what, edit, gone, new) in edits {
        for (at, mut wb) in documents(CELLS).into_iter().enumerate() {
            let what = format!("{what}, {}", ["typed", "opened"][at]);
            let steps = [Line("Z = (9, 9)"), Cell("E1", "=C1 + 1"), Cell("C1", "5")];
            run(&mut wb, &steps, &what);
            set(&mut wb, "k", 4.0);
            let vertex = wb.construction().id("C1").unwrap();
            wb.toggle_visible(vertex);
            let before = state(&wb);
            let (mut names, looks) = (labels(&wb), looks(&wb));
            if edit(&mut wb) {
                names.retain(|name| !gone.contains(&name.as_str()));
                names.extend(new.iter().map(|&name| name.to_owned()));
                names.sort();
                assert_eq!(labels(&wb), names, "{what}");
                let typed = what.starts_with("type");
                for look in self::looks(&wb).iter().filter(|_| !typed) {
                    let known = looks.contains(look) || new.contains(&look.0.as_str());
                    assert!(known, "{what}: {look:?}");
                }
            } else {
                assert_same(&state(&wb), &before, &what);
            }
            assert_rebuilds_alike(&mut wb, &what);
        }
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
    // The list of the renamed outputs would leave the late ones out.
    let script = "k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)\nA1 = Vertex(c)";
    for mut wb in documents(script) {
        run(&mut wb, &[Cell("E1", "=C1 + 1")], "rename");
        set(&mut wb, "k", 4.0);
        let before = state(&wb);
        if wb.rename_object("A1", "a").is_err() {
            assert_same(&state(&wb), &before, "refused");
        }
        assert_eq!(labels(&wb).len(), before.len());
        assert_replays(&wb, "rename");
    }
}

/// The kind of every object and whether it shows.
fn looks(wb: &Workbench) -> Vec<(String, String, bool)> {
    let c = wb.construction();
    let look = |label: String| {
        let id = c.id(&label).unwrap();
        (label, format!("{:?}", c.kind(id)), wb.is_visible(id))
    };
    labels(wb).into_iter().map(look).collect()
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

/// The lines of a file that leave a name out are read with default names in
/// every rebuild, the ones typed after them are not.
#[test]
fn a_file_keeps_default_names_that_its_lines_do_not_state() {
    let file = "k = -1\nc: x^2 + k y^2 = 4\n{V_{1}, V_{2}, , } = Vertex(c)\n\
                E1 = $cell(\"A\")\nSetValue(k, 1)";
    let mut wb = Workbench::default();
    wb.load_imported(file, &[], None).unwrap();
    let names = ["A", "B", "E1", "V_{1}", "V_{2}", "c", "k"];
    assert_eq!(labels(&wb), names);
    for line in [
        "n = -1",
        "h: x^2 + n y^2 = 4",
        "W = Vertex(h)",
        "Z = (9, 9)",
    ] {
        wb.run_line(line).unwrap();
    }
    for n in [4.0, 5.0] {
        let before = state(&wb);
        wb.rename_object("Z", "Y").unwrap();
        assert_same(
            &without(&state(&wb), "Y"),
            &without(&before, "Z"),
            "renamed",
        );
        wb.rename_object("Y", "Z").unwrap();
        assert!(wb.log.rebuild().is_ok_and(|(_, log)| log == wb.log));
        set(&mut wb, "n", n);
        assert!(
            labels(&wb).contains(&"W_{3}".to_owned()),
            "{:?}",
            labels(&wb)
        );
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
        let unrelated = wb.construction().id("Z").unwrap();
        assert!(wb.delete(unrelated));
        assert_same(&state(&wb), &without(&before, "Z"), "deleted");
        assert!(wb.undo());
        assert_same(&state(&wb), &before, "undone");
    }
}

/// An opened file has its own rules for the outputs it lists without a name,
/// a line that is typed into it has those of every other document.
#[test]
fn a_polygon_typed_into_an_opened_file_waits_for_the_names_of_its_vertices() {
    let script = "A = (0, 0)\nB = (2, 0)\nn = -1\nm = -1\nC = (2, sqrt(n))\n\
                  D = (sqrt(m) - 1, 1)\np = Polygon(A, B, C, D)";
    for (at, mut wb) in documents(script).into_iter().enumerate() {
        set(&mut wb, "n", 4.0);
        wb.run_line("Z = (9, 9)").unwrap();
        let z = wb.construction().id("Z").unwrap();
        assert!(wb.delete(z));
        set(&mut wb, "m", 1.0);
        let all = ["A", "B", "C", "D", "a", "b", "c", "d", "m", "n", "p"];
        assert_eq!(labels(&wb), all, "{at}");
        assert_replays(&wb, "sides");
    }
}

#[test]
fn a_rename_beside_waiting_sides_is_done_in_an_opened_file_too() {
    for (from, to) in [("p", "q"), ("c", "w")] {
        for (at, mut wb) in documents(POLYGON).into_iter().enumerate() {
            wb.rename_object(from, to)
                .unwrap_or_else(|e| panic!("{from}, {at}: {e}"));
            set(&mut wb, "k", 4.0);
            let mut all = vec!["A", "B", "C", "a", "b", "c", "k", "p"];
            all.retain(|label| *label != from);
            all.push(to);
            all.sort_unstable();
            assert_eq!(labels(&wb), all, "{at}");
            assert_replays(&wb, "renamed");
        }
    }
}

/// The groups of the file take default names, the typed ones do not, in
/// whatever order they get them.
#[test]
fn a_file_with_waiting_outputs_takes_typed_ones_beside_them() {
    let bytes = Workbench::from_script(HYPERBOLA)
        .unwrap()
        .export_ggb(None)
        .unwrap();
    let typed = "A_{1} = (0, 0)\nB_{1} = (2, 0)\nn = -1\nC_{1} = (0, sqrt(n))\n\
                 p = Polygon(A_{1}, B_{1}, C_{1})\nh: x^2 + n y^2 = 4\nW = Vertex(h)\nZ = (9, 9)";
    for file_first in [false, true] {
        let mut wb = Workbench::default();
        wb.load_bytes(&bytes, "waiting.ggb").unwrap();
        for line in typed.lines() {
            wb.run_line(line).unwrap();
        }
        wb.rename_object("W_{1}", "U").unwrap();
        wb.rename_object("U", "W_{1}").unwrap();
        let mut order = ["n", "k"];
        if file_first {
            order.reverse();
        }
        for name in order {
            set(&mut wb, name, 4.0);
            wb.run_line("Y = (8, 8)").unwrap();
            let y = wb.construction().id("Y").unwrap();
            assert!(wb.delete(y));
        }
        for label in ["A", "B", "a_{1}", "b_{1}", "c_{1}", "W_{3}", "W_{4}"] {
            assert!(
                wb.construction().id(label).is_some(),
                "{label}: {:?}",
                labels(&wb)
            );
        }
        assert_replays(&wb, "both");
    }
}

/// The input of a cell follows a rename as the cell itself does: a text does
/// not.
#[test]
fn a_saved_cell_input_follows_a_rename_only_as_a_formula() {
    let mut wb = Workbench::from_script("k = 3").unwrap();
    for (cell, input) in [
        ("E1", "k value"),
        ("E2", "=k + 1"),
        ("E3", "\"k\""),
        ("E4", "k + 1"),
    ] {
        wb.edit_spreadsheet_cell(Address::parse(cell).unwrap(), input)
            .unwrap();
    }
    let bytes = wb.export_ggb(None).unwrap();
    let mut opened = Workbench::default();
    opened.load_bytes(&bytes, "cells.ggb").unwrap();
    let shown = |wb: &Workbench, cell: &str| {
        let (c, cell) = (wb.construction(), Address::parse(cell).unwrap());
        let input = c.spreadsheet_input(cell).unwrap().into_owned();
        (input, c.spreadsheet_display(cell))
    };
    for mut wb in [wb, opened] {
        let texts = ["E1", "E3"].map(|cell| shown(&wb, cell));
        assert_eq!(texts[0].0, "k value");
        wb.rename_object("k", "m").unwrap();
        assert_eq!(["E1", "E3"].map(|cell| shown(&wb, cell)), texts);
        assert_eq!(shown(&wb, "E2"), ("=m + 1".to_owned(), "4".to_owned()));
        assert_eq!(shown(&wb, "E4"), ("m + 1".to_owned(), "4".to_owned()));
    }
}

/// A command typed without the equals sign is a formula too.
#[test]
fn a_command_typed_without_an_equals_sign_follows_a_rename() {
    for mut wb in documents("k = -1\nc: x^2 + k y^2 = 4") {
        wb.edit_spreadsheet_cell(Address::parse("A1").unwrap(), "Vertex(c)")
            .unwrap();
        set(&mut wb, "k", 1.0);
        wb.rename_object("c", "d").unwrap();
        let cell = Address::parse("A1").unwrap();
        let input = wb.construction().spreadsheet_input(cell).unwrap();
        assert_eq!(input, "Vertex(d)");
        assert_replays(&wb, "typed");
    }
}
