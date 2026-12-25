//! Commands of lines of which one output has a label and the other one never
//! gets one: the label stays on its line when the journal is replayed with
//! another line in it.

use super::late_reader_tests::{assert_rebuilds_alike, value};
use super::late_tests::{assert_replays, documents};
use super::waiting_group_tests::{place, reopen, slots};
use super::Workbench;
use geo_kernel::spreadsheet::Address;
use geo_kernel::Value;

/// A point on the circle has one tangent, a point outside two. Smaller or
/// larger, the circle has none or two where the command stands.
const POINT: &str = "E = (1.5, 0)\nQ = (0.5, 0)\nB1 = 1\nA = (0, 0)\nP = (1, 0)\n\
                     c = Circle(A, B1)\nZ = (9, 9)\nt = Tangent(P, c)";

fn assert_slope(wb: &Workbench, slope: f64, what: &str) {
    let Value::Number(q) = value(wb, "q") else {
        panic!("{what}: {:?}", value(wb, "q"));
    };
    assert!((q - slope).abs() < 1e-3, "{what}: {q}");
}

/// The slope holds in the saved file and after another replay too.
fn assert_stays(wb: &mut Workbench, slope: f64, what: &str) {
    assert_replays(wb, what);
    assert_slope(&reopen(wb), slope, what);
    let z = wb.construction().id("Z").unwrap();
    assert!(wb.delete(z), "{what}");
    assert_slope(wb, slope, what);
    assert!(wb.undo(), "{what}");
    assert_slope(wb, slope, what);
}

fn cell(wb: &mut Workbench, cell: &str, input: &str) {
    wb.edit_spreadsheet_cell(Address::parse(cell).unwrap(), input)
        .unwrap_or_else(|e| panic!("{cell}: {input}: {e}"));
}

fn read_line(wb: &mut Workbench, line: &str) {
    wb.run_line(&format!("p = PerpendicularLine(A, {line})"))
        .unwrap();
    wb.run_line(&format!("q = Slope({line})")).unwrap();
}

#[test]
fn a_changed_line_leaves_the_label_on_its_output() {
    type Change = fn(&mut Workbench);
    let changes: [(&str, Change, f64); 5] = [
        (
            "typed",
            |wb| wb.run_line("c = Circle(A, 1.5)").unwrap(),
            -1.134,
        ),
        (
            "in a tool",
            |wb| {
                let refused = "cannot be replaced in place".to_owned();
                wb.redefine_rebuilding("c = Circle(A, 1.5)", refused)
                    .unwrap();
                wb.end_tool_use();
            },
            -1.134,
        ),
        ("in a cell", |wb| cell(wb, "B1", "=(1.5, 0)"), -1.134),
        (
            "filled",
            |wb| wb.run_line("FillRow(1, {(0, 1), (1.5, 0)})").unwrap(),
            -1.134,
        ),
        (
            "merged",
            |wb| {
                let c = wb.construction();
                let (from, into) = (c.id("P").unwrap(), c.id("Q").unwrap());
                assert!(wb.merge_point(from, into));
                place(wb, "Q", 2.0, 0.0);
            },
            -0.577,
        ),
    ];
    let mut failed = Vec::new();
    for (what, change, slope) in changes {
        for (at, mut wb) in documents(POINT).into_iter().enumerate() {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                assert_eq!(slots(&wb, "t"), ["t", ""], "{what}");
                place(&mut wb, "P", 2.0, 0.0);
                read_line(&mut wb, "t");
                assert_slope(&wb, -0.577, what);
                change(&mut wb);
                assert_eq!(slots(&wb, "t"), ["t", ""], "{what}");
                assert_slope(&wb, slope, what);
                assert_stays(&mut wb, slope, what);
            }));
            if result.is_err() {
                failed.push((what, at));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// `SetValue` leaves an implicit curve undefined, and with it the point.
#[test]
fn an_undefined_curve_leaves_the_label_on_its_output() {
    for mut wb in documents(
        "A = (0, 0)\nc = Circle(A, 1)\ni: x^3 + y^3 = 1\nP = Intersect(i, y = 0, 1)\n\
         Z = (9, 9)\nt = Tangent(P, c)",
    ) {
        assert_eq!(slots(&wb, "t"), ["t", ""]);
        wb.run_line("SetValue(i, sin(x))").unwrap();
        wb.run_line("i: x^3 + y^3 = 8").unwrap();
        assert_eq!(slots(&wb, "t"), ["t", ""]);
        read_line(&mut wb, "t");
        assert_stays(&mut wb, -0.577, "defined again");
    }
}

#[test]
fn a_changed_circle_leaves_the_label_on_its_common_tangent() {
    for mut wb in documents(
        "A = (0, 0)\nB = (2, 0)\nc = Circle(A, 3)\nd = Circle(B, 1)\nZ = (9, 9)\n\
         t = Tangent(c, d)",
    ) {
        assert_eq!(slots(&wb, "t"), ["t", "", "", ""]);
        place(&mut wb, "B", 6.0, 0.0);
        read_line(&mut wb, "t");
        wb.run_line("d = Circle(B, 0.5)").unwrap();
        assert_eq!(slots(&wb, "t"), ["t", "", "", ""]);
        assert_stays(&mut wb, 0.458, "typed");
    }
}

/// The line of a cell keeps its name, and so does the object that the cell
/// becomes.
#[test]
fn a_renamed_cell_leaves_its_label_on_its_output() {
    for mut wb in documents("A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nZ = (9, 9)") {
        cell(&mut wb, "A1", "=Tangent(P, c)");
        place(&mut wb, "P", 2.0, 0.0);
        assert_eq!(slots(&wb, "A1"), ["A1", ""]);
        read_line(&mut wb, "A1");
        wb.rename_object("A1", "u").unwrap();
        assert_eq!(slots(&wb, "u"), ["u", ""]);
        assert_stays(&mut wb, -0.577, "renamed");
    }
}

/// `=t` in a cell leaves a text when `t` is not defined, and the text stays
/// as it is when `t` goes to the other line (`spreadsheet-textname`).
#[test]
fn a_text_cell_with_the_name_changes_no_label() {
    type Change = fn(&mut Workbench);
    let changes: [(&str, Change); 5] = [
        ("kept", |_| ()),
        ("emptied", |wb| cell(wb, "D1", "")),
        ("another text", |wb| cell(wb, "D1", "word")),
        ("deleted", |wb| {
            let d = wb.construction().id("D1").unwrap();
            assert!(wb.delete(d));
        }),
        ("renamed", |wb| wb.rename_object("D1", "w").unwrap()),
    ];
    for (what, change) in changes {
        for mut wb in
            documents("A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nZ = (9, 9)\nt = Tangent(P, c)")
        {
            cell(&mut wb, "D1", "=t");
            place(&mut wb, "P", 2.0, 0.0);
            assert_eq!(slots(&wb, "t"), ["t_{1}", "t"], "{what}");
            read_line(&mut wb, "t");
            assert_slope(&wb, 0.577, what);
            let text = |wb: &Workbench, label: &str| {
                let c = wb.construction();
                c.id(label).and_then(|id| c.text(id)).map(str::to_owned)
            };
            assert_eq!(text(&wb, "D1").as_deref(), Some("t"), "{what}");
            assert_rebuilds_alike(&mut wb, what);
            assert_eq!(text(&wb, "D1").as_deref(), Some("t"), "{what}");
            change(&mut wb);
            assert_eq!(slots(&wb, "t"), ["t_{1}", "t"], "{what}");
            assert_slope(&wb, 0.577, what);
            assert_rebuilds_alike(&mut wb, what);
        }
    }
}

/// The same in an opened file: what was typed is a property of the cell then,
/// and no line of the journal.
#[test]
fn a_text_cell_of_an_opened_file_changes_no_label() {
    for mut wb in
        documents("A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nZ = (9, 9)\nt = Line(A, A)")
    {
        cell(&mut wb, "D1", "=t");
        let mut wb = reopen(&wb);
        wb.run_line("t = Tangent(P, c)").unwrap();
        place(&mut wb, "P", 2.0, 0.0);
        assert_eq!(slots(&wb, "t"), ["t_{1}", "t"]);
        assert_rebuilds_alike(&mut wb, "opened");
        let input = wb
            .construction()
            .spreadsheet_input(Address::parse("D1").unwrap());
        assert_eq!(input.as_deref(), Some("=t"));
    }
}

/// The Redefine dialog puts this before a new definition.
#[test]
fn the_head_for_a_new_definition_has_no_list_of_one_name() {
    for mut wb in documents(POINT) {
        assert!(wb.snapshot_text().contains("{t, } = Tangent(P, c)"));
        assert_eq!(wb.redefinition_head("t").as_deref(), Some("t ="));
        wb.run_line("t = Line(A, P)").unwrap();
        assert_replays(&wb, "a new definition");
    }
    for mut wb in documents("A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)") {
        wb.run_line("Tangent(P, c)").unwrap();
        let text = wb.log.to_script();
        assert!(text.contains("{\"f\", \"\"} = Tangent(P, c)"));
        assert_eq!(wb.redefinition_head("f").as_deref(), Some("f ="));
        wb.run_line("f = Line(A, P)").unwrap();
        assert_replays(&wb, "a new definition");
    }
}

/// `t_5` and `t_{5}` are one object, which makes room for the first line.
#[test]
fn a_reader_with_the_other_spelling_follows_its_line() {
    for (label, other) in [("t_{5}", "t_5"), ("t_5", "t_{5}"), ("t_{12}", "t_12")] {
        reader_with_the_other_spelling(label, other);
    }
}

fn reader_with_the_other_spelling(label: &str, other: &str) {
    for mut wb in documents(&format!(
        "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nZ = (9, 9)\n{label} = Tangent(P, c)\n\
         R = {{{other}, A}}"
    )) {
        let first = wb.construction().id(label).unwrap();
        place(&mut wb, "P", 2.0, 0.0);
        assert_eq!(slots(&wb, label), ["t_{1}", label]);
        let r = wb.construction().id("R").unwrap();
        assert!(wb.construction().reads(r).contains(&first));
        assert_rebuilds_alike(&mut wb, "moved");
        let first = wb.construction().id("t_{1}").unwrap();
        let r = wb.construction().id("R").unwrap();
        assert!(wb.construction().reads(r).contains(&first));
        assert!(wb.delete(first), "{label}: {}", wb.log.to_script());
        assert!(wb.construction().id("R").is_none());
    }
}

/// After an undo step the other line waits for a default name.
#[test]
fn a_changed_line_leaves_the_label_after_an_undo_step_too() {
    for mut wb in documents(POINT) {
        let z = wb.construction().id("Z").unwrap();
        assert!(wb.delete(z) && wb.undo());
        wb.run_line("c = Circle(A, 0.5)").unwrap();
        assert_eq!(slots(&wb, "t"), ["t", "f"]);
        read_line(&mut wb, "t");
        assert_stays(&mut wb, -0.577, "typed");
    }
}
