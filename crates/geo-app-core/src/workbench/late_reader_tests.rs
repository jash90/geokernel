//! What reads the name of an output before or after the output gets it: a
//! rebuild of the document changes no value, no kind and no definition.

use super::late_tests::{assert_replays, documents, labels, set, HYPERBOLA};
use super::Workbench;
use crate::properties::Field;
use geo_kernel::spreadsheet::Address;

pub(super) const CELLS: &str = "k = -1\nc: x^2 + k y^2 = 4\nA1 = Vertex(c)";
pub(super) const POLYGON: &str =
    "A = (0, 0)\nB = (2, 0)\nk = -1\nC = (0, sqrt(k))\np = Polygon(A, B, C)";

pub(super) enum Do {
    Line(&'static str),
    Cell(&'static str, &'static str),
    Edit(&'static str, Field, &'static str),
    Script(&'static str, &'static str),
}
use Do::*;

pub(super) fn run(wb: &mut Workbench, steps: &[Do], what: &str) {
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
pub(super) fn state(wb: &Workbench) -> Vec<String> {
    describe(wb, |label| format!("{:?}", wb.definition(label)))
}

/// The same with the objects that a definition reads in the place of its
/// text: a saved file writes another one.
pub(super) fn content(wb: &Workbench) -> Vec<String> {
    let c = wb.construction();
    // A script shows its numbers, a file does not.
    let shown = |line: String| {
        line.replace(", true, [", ", _, [")
            .replace(", false, [", ", _, [")
    };
    let lines = describe(wb, |label| {
        let reads = c.reads(c.id(label).unwrap());
        // The label of an object without a name says when it was made.
        let name = |id| Some(c.label(id)).filter(|label| !label.starts_with('\0'));
        let reads: Vec<_> = reads.into_iter().map(name).collect();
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

pub(super) fn value(wb: &Workbench, label: &str) -> geo_kernel::Value {
    let c = wb.construction();
    c.value(c.id(label).unwrap())
}

pub(super) fn without(state: &[String], label: &str) -> Vec<String> {
    let mut state = state.to_vec();
    state.retain(|line| !line.starts_with(&format!("{label}: ")));
    state
}

pub(super) fn assert_same(now: &[String], before: &[String], what: &str) {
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
pub(super) fn assert_rebuilds_alike(wb: &mut Workbench, what: &str) {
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
            "a slider with ends beside a formula that comes first",
            CELLS,
            &[
                Cell("E1", "=C1 + 1"),
                Cell("C1", "5"),
                Line("s = Slider(0, 9)"),
                Edit("s", Field::SliderMin, "C1 - 6"),
                Edit("s", Field::SliderMax, "C1"),
            ],
        ),
        (
            "a colour with a cell that was empty",
            CELLS,
            &[
                Line("S = (1, 1)"),
                Cell("E1", "=C1 + 1"),
                Edit("S", Field::DynamicRed, "C1 / 10"),
                Cell("C1", "5"),
                Cell("E1", "7"),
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

/// An input with an equals sign follows a rename even if it left a text: the
/// next rebuild shows the new name.
#[test]
fn a_text_that_a_formula_left_follows_the_new_name() {
    for mut wb in documents(&format!("{HYPERBOLA}\nZ = (9, 9)\nV_{{3}} = \"note\"")) {
        let steps = [Cell("E1", "=x(V_{3})"), Cell("E2", "V_{3} is it")];
        run(&mut wb, &steps, "text");
        set(&mut wb, "k", 4.0);
        let before = without(&state(&wb), "Z");
        let unrelated = wb.construction().id("Z").unwrap();
        assert!(wb.delete(unrelated));
        let texts = ["E1", "E2", "V_{4}"].map(|label| {
            let c = wb.construction();
            c.text(c.id(label).unwrap()).unwrap().to_owned()
        });
        assert_eq!(texts, ["x(V_{4})", "V_{3} is it", "note"]);
        assert_same(&without(&state(&wb), "E1"), &without(&before, "E1"), "text");
        assert_replays(&wb, "text");
    }
}
