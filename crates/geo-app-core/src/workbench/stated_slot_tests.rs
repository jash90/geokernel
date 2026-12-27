//! Commands of several lines of which one is defined later than the command
//! was typed. The journal says which line has the label and what the others
//! wait for, so that no replay decides it again from what is defined there.

use super::late_line_tests::play;
use super::late_reader_tests::{
    assert_rebuilds_alike, assert_same, content, run, state, value, without, Do,
};
use super::late_tests::{assert_replays, documents, labels, set};
use super::waiting_group_tests::{place, reopen, slots};
use super::Workbench;
use crate::properties::Field;
use crate::scriptlog::Log;
use crate::spreadsheet::{copy_cells, Insert, Selection};
use geo_kernel::spreadsheet::Address;
use geo_kernel::Value;

type Change = fn(&mut Workbench);
type Again = fn(&mut Workbench, &str, &str);

fn number(wb: &Workbench, label: &str) -> f64 {
    match value(wb, label) {
        Value::Number(value) => value,
        other => panic!("{label}: {other:?}"),
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

/// Every case is run, and all that fail are named.
fn check_all<T>(cases: impl IntoIterator<Item = (String, T)>, check: impl Fn(&str, T)) {
    let mut failed = Vec::new();
    for (name, case) in cases {
        let run = std::panic::AssertUnwindSafe(|| check(&name, case));
        if std::panic::catch_unwind(run).is_err() {
            failed.push(name);
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The lines are parallel until `P` or `M` moves (`waitinggroups-changed`).
const BISECTOR: &str = "O = (0, 0)\nC = (0, 2)\nP = (1, 2)\nM = (1, 0)\nN = (3, 1)\nE = (5, 5)\n\
                        Z = (9, 9)\nc = Line(O, M)\nh = Line(C, P)";

fn late_bisector(mut wb: Workbench) -> Workbench {
    place(&mut wb, "P", 0.0, 2.0);
    wb.run_line("t = AngularBisector(c, h)").unwrap();
    place(&mut wb, "P", 1.0, 2.0);
    assert_eq!(slots(&wb, "t"), ["t", ""]);
    wb
}

/// What reads the line reads it by its name in the document.
#[test]
fn readers_stay_on_the_line_that_was_defined_first() {
    const READERS: [(&str, &[Do]); 7] = [
        ("slope", &[Do::Line("R = Slope(t)")]),
        ("line", &[Do::Line("R = PerpendicularLine(O, t)")]),
        ("list", &[Do::Line("R = {t, O}")]),
        ("cell", &[Do::Cell("E1", "=Slope(t)")]),
        (
            "condition",
            &[
                Do::Line("R = (1, 1)"),
                Do::Edit("R", Field::Condition, "Slope(t) < 9"),
            ],
        ),
        (
            "color",
            &[
                Do::Line("R = (1, 1)"),
                Do::Edit("R", Field::DynamicRed, "Slope(t)"),
            ],
        ),
        ("its color", &[Do::Edit("t", Field::Color, "#123456")]),
    ];
    const CHANGES: [(&str, Change); 3] = [
        ("typed", |wb| wb.run_line("c = Line(O, (3, 1))").unwrap()),
        ("merged", |wb| {
            let c = wb.construction();
            let (from, into) = (c.id("M").unwrap(), c.id("N").unwrap());
            assert!(wb.merge_point(from, into));
        }),
        ("dragged", |wb| place(wb, "M", 3.0, 1.0)),
    ];
    let mut cases = Vec::new();
    for (reader, steps) in READERS {
        for (change, apply) in CHANGES {
            for name in ["t", "s"] {
                for at in 0..2 {
                    let what = format!("{reader}, {change}, {name}, document {at}");
                    cases.push((what, (reader, steps, change, apply, name, at)));
                }
            }
        }
    }
    check_all(cases, |what, (reader, steps, change, apply, name, at)| {
        let [typed, opened] = documents(BISECTOR);
        let mut wb = late_bisector(if at == 0 { typed } else { opened });
        run(&mut wb, steps, what);
        if name != "t" {
            wb.rename_object("t", name).unwrap();
        }
        apply(&mut wb);
        let first = if name == "t" { "t_{1}" } else { name };
        let check = |wb: &mut Workbench, when: &str| {
            let what = format!("{what}: {when}");
            let c = wb.construction();
            let id = c.id(first).unwrap_or_else(|| panic!("{what}: no {first}"));
            wb.run_line(&format!("q = Slope({first})")).unwrap();
            assert!(close(number(wb, "q"), 0.162), "{what}: {}", number(wb, "q"));
            let c = wb.construction();
            let reads = |label: &str| c.reads(c.id(label).unwrap()).contains(&id);
            let shown = |id, field| format!("{:?}", wb.property_value(id, field));
            let text = |field| shown(c.id("R").unwrap(), field).contains(&format!("({first})"));
            let follows = match reader {
                "cell" => reads("E1"),
                "condition" => text(Field::Condition),
                "color" => text(Field::DynamicRed),
                "its color" => shown(id, Field::Color).contains("123456"),
                _ => reads("R"),
            };
            assert!(follows, "{what}: {:?}", slots(wb, first));
            assert!(wb.undo());
        };
        // A merged point is a rebuild that has no recording.
        if change != "merged" {
            assert_eq!(slots(&wb, first), [first, "t"], "{what}");
        }
        check(&mut wb, "changed");
        check(&mut reopen(&wb), "reopened");
        assert!(wb.undo(), "{what}");
        assert!(wb.redo(), "{what}");
        check(&mut wb, "redone");
    });
}

/// A replay starts with a window of no size: `P` is in the circle there.
const WINDOW: [&str; 11] = [
    "E = (5, 5)",
    "F = (6, 5)",
    "Z = (9, 9)",
    "n = 1",
    "G = (n, 7)",
    "W = Corner(6)",
    "P = (x(W) / 100, 0)",
    "A = (0, 0)",
    "c = Circle(A, 1)",
    "t = Tangent(P, c)",
    "u = 1",
];

fn cell(wb: &mut Workbench, cell: &str, input: &str) {
    wb.edit_spreadsheet_cell(Address::parse(cell).unwrap(), input)
        .unwrap_or_else(|e| panic!("{cell}: {input}: {e}"));
}

fn midpoint_tool(wb: &Workbench) -> geo_kernel::kernel::tools::Tool {
    let mut source = Workbench::default();
    for line in ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)"] {
        source.run_line(line).unwrap();
    }
    let texts = geo_import::tools::draft::Texts {
        command: "Mid".into(),
        name: "Mid".into(),
        ..Default::default()
    };
    let draft = source.tool_draft().unwrap();
    let (inputs, outputs) = (["A".to_owned(), "B".to_owned()], ["C".to_owned()]);
    draft
        .create(&inputs, &outputs, &texts, wb.custom_tools())
        .unwrap()
}

/// A journal is replayed at many places. None of them moves the label.
#[test]
fn every_replay_leaves_the_label_on_its_line() {
    const CHANGES: [(&str, Change); 20] = [
        ("deleted", |wb| {
            let z = wb.construction().id("Z").unwrap();
            assert!(wb.delete(z));
        }),
        ("undone", |wb| {
            place(wb, "Z", 8.0, 8.0);
            assert!(wb.undo());
        }),
        ("redone", |wb| {
            place(wb, "Z", 8.0, 8.0);
            assert!(wb.undo() && wb.redo());
        }),
        ("renamed", |wb| wb.rename_object("Z", "Y").unwrap()),
        ("redefined", |wb| wb.run_line("n = 2 u").unwrap()),
        ("redefined by a tool", |wb| {
            let refused = "cannot be replaced in place".to_owned();
            wb.redefine_rebuilding("G = (n, 6)", refused).unwrap();
            wb.end_tool_use();
        }),
        ("merged", |wb| {
            let c = wb.construction();
            let (from, into) = (c.id("E").unwrap(), c.id("F").unwrap());
            assert!(wb.merge_point(from, into));
        }),
        ("rolled back", |wb| {
            let lines = ["v = 1".to_owned(), "w = NoCommand(1, 2)".to_owned()];
            assert!(wb.run_tool_lines(&lines).is_err());
        }),
        ("pinned", |wb| {
            wb.run_line("pen = PenStroke((1, 1), (2, 3))").unwrap();
            wb.edit_property(&["pen".into()], Field::Absolute, "true", None)
                .unwrap()
        }),
        ("tool renamed", |wb| {
            wb.edit_custom_tool("Mid", |tool| tool.command = "Other".into())
                .unwrap();
        }),
        ("tool overwritten", |wb| {
            let tool = midpoint_tool(wb);
            wb.overwrite_custom_tool(tool).unwrap();
        }),
        ("pasted", |wb| {
            let mut copy = wb.copy_objects(&["E".to_owned()]).unwrap().unwrap();
            assert!(!wb.paste_objects(&mut copy).unwrap().is_empty());
        }),
        ("inserted", |wb| {
            let source = Workbench::from_script("K = (3, 3)").unwrap();
            let mut copy = source.copy_for_insert().unwrap().unwrap();
            wb.insert_objects(&mut copy, false).unwrap();
        }),
        ("cell edited", |wb| cell(wb, "D7", "=n + 1")),
        ("cell cleared", |wb| cell(wb, "D7", "")),
        ("cells shifted", |wb| {
            let at = Address::parse("D7").unwrap();
            wb.insert_cells(Selection::cells(at, at), Insert::Left)
                .unwrap();
        }),
        ("filled", |wb| wb.run_line("FillRow(9, {1, 2})").unwrap()),
        ("snapshot", |wb| {
            let text = wb.snapshot_text();
            wb.restore_text(&text).unwrap();
        }),
        ("reopened", |wb| {
            let bytes = wb.export_ggb(None).unwrap();
            *wb = Workbench::default();
            wb.load_bytes(&bytes, "saved.ggb").unwrap();
        }),
        ("moved after a replay", |wb| {
            let z = wb.construction().id("Z").unwrap();
            assert!(wb.delete(z));
            place(wb, "A", 0.0, 0.0);
            place(wb, "A", -2.0, 0.0);
        }),
    ];
    let cases = CHANGES.map(|(what, change)| (what.to_owned(), change));
    check_all(cases, |what, change| {
        let mut wb = Workbench::default();
        wb.set_window_size([100, 100]);
        for line in WINDOW {
            wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        cell(&mut wb, "D7", "=n");
        wb.run_line("n = 3").unwrap();
        let tool = midpoint_tool(&wb);
        wb.add_custom_tool(tool).unwrap();
        wb.run_line("H = Mid(E, F)").unwrap();
        assert_eq!(slots(&wb, "t"), ["t", ""], "{what}: typed");
        place(&mut wb, "A", -2.0, 0.0);
        assert_eq!(slots(&wb, "t"), ["t", ""], "{what}: moved");
        wb.run_line("q = Slope(t)").unwrap();
        let slope = number(&wb, "q");
        change(&mut wb);
        // The next frame.
        wb.set_window_size([100, 100]);
        let c = wb.construction();
        let (t, q) = (c.id("t").unwrap(), c.id("q").unwrap());
        assert_eq!(c.output_slots(t).unwrap()[0], t, "{what}");
        assert!(c.reads(q).contains(&t), "{what}");
        assert!(close(number(&wb, "q"), slope), "{what}: {slope}");
    });
}

/// Nested circles have no common tangent. Then two of them are defined, and
/// a new circle defines the others (`waitinggroups-changed`). The second
/// inner tangent of circles that touch is not defined here.
#[test]
fn more_common_tangents_leave_the_labels_on_their_lines() {
    let cases = [
        ("2", -0.298, ["t_{1}", "t_{2}", "t_{3}", "t"]),
        // expressionargs-touching-008: changing the first operand by
        // definition yields both coincident lines at the contact.
        ("2.5", -0.474, ["t_{1}", "t_{2}", "t_{3}", "t"]),
    ];
    let cases = cases.map(|case| (format!("radius {}", case.0), case));
    check_all(cases, |what, (radius, slope, all)| {
        for mut wb in documents(
            "A = (0, 0)\nB = (1, 0)\nZ = (9, 9)\nc = Circle(A, 3)\nd = Circle(B, 1)\n\
             t = Tangent(c, d)",
        ) {
            place(&mut wb, "B", 3.5, 0.0);
            assert_eq!(slots(&wb, "t"), ["t_{1}", "t", "", ""], "{what}");
            wb.run_line("q = Slope(t)").unwrap();
            wb.run_line(&format!("c = Circle(A, {radius})")).unwrap();
            for when in ["typed", "undone and redone"] {
                assert_eq!(slots(&wb, "t_{1}"), all, "{what}: {when}");
                let c = wb.construction();
                let (second, q) = (c.id("t_{2}").unwrap(), c.id("q").unwrap());
                assert!(c.reads(q).contains(&second), "{what}: {when}");
                let q = number(&wb, "q");
                assert!(close(q, slope), "{what}: {when}: {q}");
                assert!(wb.undo() && wb.redo(), "{what}");
            }
        }
    });
}

/// The line is not defined in the window, but in one of no size: a replay and
/// a text begin there.
#[test]
fn a_line_that_the_window_does_not_define_gets_no_label() {
    const CHANGES: [(&str, Change); 2] = [
        ("undone", |wb| {
            place(wb, "Z", 8.0, 8.0);
            assert!(wb.undo());
        }),
        ("snapshot", |wb| {
            let text = wb.snapshot_text();
            wb.restore_text(&text).unwrap();
        }),
    ];
    let cases = CHANGES.map(|(what, change)| (what.to_owned(), change));
    check_all(cases, |what, change| {
        let mut wb = Workbench::default();
        wb.set_window_size([200, 200]);
        for line in [
            "W = Corner(6)",
            "P = (2 - x(W) / 100, 0)",
            "A = (0, 0)",
            "Z = (9, 9)",
            "c = Circle(A, 1)",
            "t = Tangent(P, c)",
            // Without a reader the command is lost.
            "p = PerpendicularLine(A, t)",
        ] {
            wb.run_line(line).unwrap();
        }
        assert_eq!(slots(&wb, "t"), ["t", ""], "{what}: typed");
        change(&mut wb);
        assert_eq!(slots(&wb, "t"), ["t", ""], "{what}");
    });
}

/// A file has its own window size until the window tells its size again, with a
/// line that waits too.
#[test]
fn an_opened_file_keeps_its_window_size() {
    let waiting = late_bisector(Workbench::from_script(BISECTOR).unwrap());
    for mut wb in [Workbench::default(), waiting] {
        wb.set_window_size([1200, 800]);
        let bytes = wb.export_ggb(None).unwrap();
        let mut opened = Workbench::default();
        opened.set_window_size([800, 600]);
        opened.load_bytes(&bytes, "saved.ggb").unwrap();
        let size = reopen(&opened).document_window_size();
        assert_eq!(size, Some([1200.0, 800.0]));
    }
}

/// The text says where the random point is: no other size of the window may
/// draw it again.
#[test]
fn a_restored_text_draws_no_random_point_again() {
    let mut wb = Workbench::default();
    wb.set_window_size([800, 600]);
    for line in [
        "W = Corner(6)",
        "a = 0",
        "b = 2 - x(W) / 800",
        "u = 1",
        "P = RandomPointIn(a, b, a, u)",
    ] {
        wb.run_line(line).unwrap();
    }
    let point = value(&wb, "P");
    let text = wb.snapshot_text();
    wb.restore_text(&text).unwrap();
    assert_eq!(value(&wb, "P"), point);
}

/// The text starts with the point outside the circle, where both lines are
/// there, and ends inside: it opens with the names of the saved document.
#[test]
fn a_loaded_text_names_no_line_on_the_way() {
    for mut wb in documents("A = (0, 0)\nP = (3, 0)\nc = Circle(A, 1)\nt = Line(A, P)") {
        place(&mut wb, "P", 0.5, 0.0);
        wb.run_line("t = Tangent(P, c)").unwrap();
        let before = state(&wb);
        let text = wb.snapshot_text();
        wb.load_script(&text).unwrap();
        assert_eq!(slots(&wb, "t"), ["t", ""]);
        assert_same(&state(&wb), &before, "loaded");
    }
}

/// Commands without a name, at the window of the document.
#[test]
fn a_command_without_a_name_names_the_lines_of_the_document() {
    type Run = fn(&mut Workbench, &str);
    const RUNS: [(&str, Run); 2] = [
        ("input bar", |wb, line| {
            wb.run_input_line(line).unwrap();
        }),
        ("script", |wb, line| {
            wb.set_scripts_allowed(true);
            wb.run_command(line).unwrap();
        }),
    ];
    let commands = [
        ("Tangent(P, c)", ["f", "g"]),
        // A parabola has one directrix. The replay that finds the kind of the
        // outputs says which are defined when the input is no object.
        ("Directrix(x^2 + x(W) / 100 y^2 - y = 0)", ["g", "f"]),
    ];
    let cases = RUNS.into_iter().flat_map(|(what, run)| {
        commands.map(|(line, names)| (format!("{what}: {line}"), (run, line, names)))
    });
    check_all(cases, |what, (run, line, names)| {
        let mut wb = Workbench::default();
        wb.set_window_size([200, 200]);
        for line in &WINDOW[5..9] {
            wb.run_line(line).unwrap();
        }
        run(&mut wb, line);
        assert_eq!(slots(&wb, names[0]), names, "{what}");
    });
}

/// The replay that finds the kind of the outputs draws other numbers.
#[test]
fn a_command_without_a_name_reads_the_random_numbers_of_the_document() {
    let script = "c = Circle((0, 0), 1)\nk = RandomBetween(1, 2)\np: x^2 + k y^2 = 4";
    for (command, one, two) in [
        ("Directrix(p)", ["f", ""], ["g", "f"]),
        ("Tangent((2 k - 2, 0), c)", ["f", ""], ["f", "g"]),
    ] {
        for _ in 0..32 {
            let mut wb = Workbench::from_script(script).unwrap();
            wb.run_line(command).unwrap();
            let names = if number(&wb, "k") == 1.0 { one } else { two };
            assert_eq!(slots(&wb, "f"), names, "{}", wb.log.to_script());
        }
    }
}

/// The alphabet of lines is taken up to the index 9: the names have braces
/// (`lateoutputs-latebare-002` without the index).
#[test]
fn default_names_with_two_digits_name_no_index_of_the_command() {
    for mut wb in documents("A = (0, 0)\nB = (3.5, 0)\nC = Circle(A, 3)\nD = Circle(B, 1)") {
        let names = "fghijklmnpqrstabcde";
        for name in names.chars() {
            wb.run_line(&format!("{name} = 1")).unwrap();
            for index in 1..10 {
                wb.run_line(&format!("{name}_{{{index}}} = 1")).unwrap();
            }
        }
        wb.run_line("Tangent(C, D)").unwrap();
        assert_eq!(slots(&wb, "f_{10}"), ["f_{10}", "g_{10}", "", ""]);
        wb.run_line("g_{11} = 7").unwrap();
        place(&mut wb, "B", 6.0, 0.0);
        let all = ["f_{10}", "g_{10}", "h_{10}", "i_{10}"];
        assert_eq!(slots(&wb, "f_{10}"), all);
        assert!(close(number(&wb, "g_{11}"), 7.0));
    }
}

/// Two of the tangents wait for the name of a number: it can go, get another
/// name or be left out of a text, and nobody sees the name.
#[test]
fn a_name_that_an_output_waits_for_is_no_object() {
    let script = "A = (0, 0)\nB = (3.5, 0)\nc = Circle(A, 3)\nd = Circle(B, 1)\nt = Tangent(c, d)";
    let waits = "{t_{1}, t_{2}, \"t_{3}\", \"t_{3}\"} = Tangent(c, d)";
    for change in ["deleted", "renamed"] {
        let mut wb = Workbench::from_script(script).unwrap();
        wb.run_line("t_{3} = 7").unwrap();
        if change == "deleted" {
            assert!(wb.delete(wb.construction().id("t_{3}").unwrap()));
        } else {
            wb.rename_object("t_{3}", "n").unwrap();
        }
        assert!(wb.log.to_script().contains(waits), "{}", wb.log.to_script());
        assert_eq!(
            wb.shown_definition("t_{1}").as_deref(),
            Some("Tangent(c, d)")
        );
        assert_eq!(wb.redefinition_head("t_{1}").as_deref(), Some("t_{1} ="));
        let text = format!("t_{{3}} = NoCommand(1)\n{}", wb.log.to_script());
        let (_, _, rejected) = Log::load_tolerant(&text, false).unwrap();
        let rejected: Vec<_> = rejected.iter().map(|line| line.line).collect();
        assert_eq!(rejected, [1], "{change}: {text}");
        place(&mut wb, "B", 6.0, 0.0);
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}", "t_{4}", "t_{3}"]);
    }
}

/// `S` reads an empty cell, so the label stays out of the line of the
/// tangents. Here a line of the journal gives it, and a later one reads it.
#[test]
fn a_label_that_a_line_of_the_journal_gives_is_there_for_the_next_line() {
    let mut wb = Workbench::default();
    for line in [
        "A = (0, 0)",
        "k = 3.5",
        "B = (k, 0)",
        "c = Circle(A, 3)",
        "d = Circle(B, 1)",
        "Z = (9, 9)",
        "A1 = Tangent(c, d)",
        "S = C1 + 1",
        "SetValue(k, 6)",
        "q = Slope(C1)",
    ] {
        wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    let script = wb.log.to_script();
    assert!(
        script.contains("{A1, B1, ~\"C1\", ~\"D1\"} = Tangent(c, d)\n"),
        "{script}"
    );
    assert!(wb.delete(wb.construction().id("Z").unwrap()));
    for when in ["deleted", "undone"] {
        assert_eq!(slots(&wb, "A1"), ["A1", "B1", "C1", "D1"], "{when}");
        assert!(
            close(number(&wb, "q"), 0.894),
            "{when}: {}",
            number(&wb, "q")
        );
        assert!(wb.undo(), "{when}");
    }
}

const TWO_CIRCLES: &str = "A = (0, 0)\nB = (3.5, 0)\nP = (0.5, 0)\nQ = (0, 5)\nZ = (9, 9)\n\
                           R = (3, 0)\nS = (2, 0)\nc = Circle(A, 3)\nd = Circle(B, 1)";

/// Undoes and redoes an edit that has nothing to do with the rest.
fn undo_and_redo(wb: &mut Workbench, what: &str) {
    let before = state(wb);
    assert!(wb.delete(wb.construction().id("Z").unwrap()), "{what}");
    assert!(wb.undo(), "{what}: {:?}", wb.notice);
    assert_same(&state(wb), &before, &format!("{what}: undone"));
    assert!(wb.redo(), "{what}: {:?}", wb.notice);
    assert_same(
        &state(wb),
        &without(&before, "Z"),
        &format!("{what}: redone"),
    );
}

/// A cell shows a formula with an unknown name as a text. It stays one when an
/// output gets the name (`spreadsheet-textname-003` to `-005`), also at the end
/// of a replay, where no update between the lines gives it.
#[test]
fn a_text_in_a_cell_with_the_name_of_an_output_stays() {
    let cases = [
        ("t = Tangent(P, c)", "t_{1}", "c = Circle(A, 0.2)"),
        ("t = Tangent(c, d)", "t_{3}", "c = Circle(A, 2)"),
        ("t = Tangent(c, d)", "t_{1}", "t_{2} = Tangent(Q, c)"),
    ];
    let cases = cases.map(|case| (format!("{case:?}"), case));
    check_all(cases, |what, (command, name, change)| {
        for mut wb in documents(TWO_CIRCLES) {
            wb.run_line(command).unwrap();
            let input = format!("=Slope({name})");
            cell(&mut wb, "E4", &input);
            wb.run_line(change).unwrap();
            wb.run_line(&format!("q = Slope({name})")).unwrap();
            assert!(number(&wb, "q").is_finite(), "{what}");
            undo_and_redo(&mut wb, what);
            let shown = |wb: &Workbench| {
                let c = wb.construction();
                let id = c.id("E4").unwrap();
                let edited = c.spreadsheet_input(Address::parse("E4").unwrap());
                (c.text(id).map(str::to_owned), edited.map(String::from))
            };
            let text = Some(format!("Slope({name})"));
            assert_eq!(shown(&wb), (text, Some(input)), "{what}");
            wb.rename_object(name, "w").unwrap();
            assert!(close(number(&wb, "q"), number(&reopen(&wb), "q")), "{what}");
        }
    });
}

/// The text in a cell is what its last edit made: what read the cell before
/// that edit read a number.
#[test]
fn a_label_after_the_lines_leaves_the_earlier_edits_of_a_cell() {
    for mut wb in documents(TWO_CIRCLES) {
        wb.run_line("t = Tangent(P, c)").unwrap();
        cell(&mut wb, "A1", "2");
        wb.run_line("r = Cell(1, 1)").unwrap();
        cell(&mut wb, "A1", "hi");
        wb.run_line("c = Circle(A, 0.2)").unwrap();
        let before = state(&wb);
        wb.rename_object("Z", "w").unwrap();
        assert_same(
            &without(&state(&wb), "w"),
            &without(&before, "Z"),
            "renamed",
        );
    }
}

/// Only the last edit of a cell becomes a definition of its text, also when an
/// earlier one was typed alike.
#[test]
fn a_label_after_the_lines_keeps_the_last_of_two_equal_edits() {
    for mut wb in documents(TWO_CIRCLES) {
        wb.run_line("t = Tangent(P, c)").unwrap();
        for text in ["hi", "bye", "hi"] {
            cell(&mut wb, "A1", text);
        }
        let edits = |wb: &Workbench| {
            let script = wb.log.to_script();
            let edits = script.lines().filter(|line| line.starts_with("A1 ="));
            edits.map(str::to_owned).collect::<Vec<_>>()
        };
        let before = edits(&wb);
        wb.run_line("c = Circle(A, 0.2)").unwrap();
        let after = edits(&wb);
        assert_ne!(after[2], before[2]);
        assert_eq!(after[..2], before[..2]);
    }
}

/// A formula stays an edit of its cell: the cell is there without what the
/// formula reads.
#[test]
fn a_label_after_the_lines_leaves_the_formulas_in_cells() {
    let left = |lines: &[&str]| {
        documents(TWO_CIRCLES).map(|mut wb| {
            for line in lines {
                wb.run_line(line).unwrap();
            }
            cell(&mut wb, "E5", "=x(Q)");
            wb.run_line("c = Circle(A, 0.2)").unwrap();
            assert!(wb.delete(wb.construction().id("Q").unwrap()));
            let c = wb.construction();
            c.id("E5").and_then(|id| c.text(id).map(str::to_owned))
        })
    };
    assert_eq!(left(&["t = Tangent(P, c)"]), left(&[]));
}

/// An empty cell that a formula reads is in no line of the journal, so the
/// lines cannot say that an output takes its name. A definition that needs it
/// is refused and changes nothing; GeoGebra calls the cell `C1_{1}` then.
#[test]
fn a_definition_that_gives_an_output_the_name_of_a_cell_in_use_changes_nothing() {
    type Change = fn(&mut Workbench) -> bool;
    const CHANGES: [(&str, Change); 2] = [
        ("typed", |wb| wb.run_line("c = Circle(A, 2)").is_ok()),
        ("merged", |wb| {
            let c = wb.construction();
            let (from, into) = (c.id("R").unwrap(), c.id("S").unwrap());
            wb.merge_point(from, into)
        }),
    ];
    for reader in ["T = C1 + 1", "T = A1:D1", "T = Cell(3, 1)"] {
        for (how, change) in CHANGES {
            for mut wb in documents(&TWO_CIRCLES.replace("(A, 3)", "(A, R)")) {
                let what = format!("{reader}, {how}");
                wb.run_line("A1 = Tangent(c, d)").unwrap();
                wb.run_line(reader).unwrap();
                let before = state(&wb);
                assert!(!change(&mut wb), "{what}");
                assert_same(&state(&wb), &before, &what);
                undo_and_redo(&mut wb, &what);
            }
        }
    }
}

/// Two more tangents are defined where a replay begins, in a window of no
/// size: in the one of the document nothing takes the name of the cell.
#[test]
fn a_definition_that_gives_no_label_in_the_window_is_accepted() {
    for mut wb in documents(&format!("W = Corner(6)\n{TWO_CIRCLES}")) {
        wb.set_window_size([200, 200]);
        for line in [
            "A1 = Tangent(c, d)",
            "T = C1 + 1",
            "c = Circle(A, 2 + x(W) / 200)",
        ] {
            wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        assert_eq!(slots(&wb, "A1"), ["A1", "B1", "", ""]);
    }
}

/// A file has no name for a line that waits, and the text of the journal says
/// which one the line got.
#[test]
fn the_text_of_a_reopened_document_says_which_line_came_later() {
    for wb in documents(BISECTOR) {
        let mut wb = reopen(&late_bisector(wb));
        wb.rename_object("t", "s").unwrap();
        wb.run_line("c = Line(O, (3, 1))").unwrap();
        for when in ["changed", "restored"] {
            assert_eq!(slots(&wb, "s"), ["s", "f"], "{when}");
            let text = wb.snapshot_text();
            wb.restore_text(&text).unwrap();
        }
    }
}

/// `P` leaves the circle between the lines (`waitinggroups-redefined`). What
/// reads an object reads the first line of its new command.
#[test]
fn a_new_definition_says_which_line_has_the_label() {
    const START: &str = "A = (0, 0)\nB = (3, 1)\nP = (0.5, 0)\nQ = (0, 3)\nZ = (9, 9)\n\
                         c = Circle(A, 1)\nd = Circle(Z, 1)";
    const LINE: &str = "t = Line(A, B)";
    const TANGENT: &str = "t = Tangent(P, c)";
    const Q: &str = "q = Slope(t)";
    const Q1: &str = "q = Slope(t_{1})";
    const R2: &str = "r = Slope(t_{2})";
    const CONSTANT: &str = "t = Tangent((0, 3), c)";
    type Lines = &'static [&'static str];
    const CASES: [(Lines, Lines, [&str; 2], &[&str]); 14] = [
        // Another object becomes the command.
        (&[LINE, Q], &[TANGENT], ["t", "f"], &["q"]),
        (&[LINE, Q, TANGENT], &[], ["t", "f"], &["q"]),
        (&[LINE, "f = Line(B, Q)", Q], &[TANGENT], ["t", "g"], &["q"]),
        (&[LINE], &[TANGENT], ["t", "t_{2}"], &[]),
        (&["t = Polygon(A, B, Q)"], &[TANGENT], ["t", "f"], &[]),
        (&[LINE, TANGENT], &[], ["t_{1}", "t"], &[]),
        // Another command takes the place of the old one.
        (
            &[],
            &[TANGENT, Q1, R2, "t_{1} = Tangent(Q, c)"],
            ["t_{1}", "f"],
            &["q"],
        ),
        (
            &[],
            &[TANGENT, Q1, R2, "t_{2} = Tangent(Q, c)"],
            ["t_{2}", "f"],
            &["r"],
        ),
        (
            &[],
            &[TANGENT, R2, "t_{1} = Tangent(Q, c)"],
            ["t_{1}", "t_{2}"],
            &[],
        ),
        (&[TANGENT], &[Q, "t = Tangent(Q, c)"], ["t", "f"], &["q"]),
        (
            &[],
            &[
                TANGENT,
                Q1,
                "f = PerpendicularLine(A, t_{2})",
                "t_{1} = Tangent(Q, c)",
            ],
            ["t_{1}", "f"],
            &["q"],
        ),
        // The command stays: it is the same one, or only a constant changes.
        (
            &[],
            &[TANGENT, Q1, R2, "t_{1} = Tangent(P, c)"],
            ["t_{1}", "t_{2}"],
            &["q", "r"],
        ),
        (&[TANGENT], &[Q, TANGENT], ["t_{1}", "t"], &["q"]),
        (
            &[CONSTANT, Q1, R2],
            &["t_{2} = Tangent((0, 4), c)"],
            ["t_{1}", "t_{2}"],
            &["q", "r"],
        ),
    ];
    let cases = CASES.map(|case| (format!("{case:?}"), case));
    check_all(cases, |what, (before, after, labels, readers)| {
        for mut wb in documents(START) {
            let run = |wb: &mut Workbench, lines: Lines| {
                for line in lines {
                    wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
                }
            };
            run(&mut wb, before);
            place(&mut wb, "P", 2.0, 0.0);
            run(&mut wb, after);
            let known = |wb: &Workbench| {
                let c = wb.construction();
                ["q", "r"].map(|name| c.id(name).map(|_| number(wb, name)))
            };
            let numbers = known(&wb);
            let check = |wb: &Workbench, when: &str| {
                let log = wb.log.to_script();
                let first = labels[0];
                assert_eq!(slots(wb, first), labels, "{when}\n{log}");
                assert_eq!(known(wb), numbers, "{when}\n{log}");
                for (reader, number) in ["q", "r"].iter().zip(numbers) {
                    assert_eq!(number.is_some(), readers.contains(reader), "{when}\n{log}");
                }
            };
            check(&wb, "typed");
            assert!(wb.undo() && wb.redo());
            check(&wb, "redone");
            // The labels are in the line of the command.
            wb.rename_object(labels[0], "s").unwrap();
            wb.run_line("c = Circle(A, 0.5)").unwrap();
            assert_eq!(slots(&wb, "s"), ["s", labels[1]], "{what}");
            assert!(wb.undo() && wb.undo());
            check(&wb, "undone");
        }
    });
}

/// The new command is tried beside the old one, under a name that the document
/// can have. A definition that is refused is not followed by a replay.
#[test]
fn a_new_definition_leaves_an_object_with_the_name_of_the_probe() {
    for mut wb in documents("A = (0, 0)\nB = (3, 1)\nProbe_ = (5, 5)\nt = Line(A, B)\nq = Slope(t)")
    {
        let before = state(&wb);
        assert!(wb.run_line("t = (1, 2)").is_err());
        assert_same(&state(&wb), &before, "refused");
    }
}

/// The lines of a cell go into the cells to the right of it.
#[test]
fn a_cell_that_is_defined_again_fills_the_next_cell() {
    for mut wb in documents("A = (0, 0)\nB = (3, 1)\nQ = (0, 3)\nc = Circle(A, 1)\nA1 = Line(A, B)")
    {
        wb.run_line("A1 = Tangent(Q, c)").unwrap();
        assert_eq!(slots(&wb, "A1"), ["A1", "B1"]);
    }
}

/// The line of a command with a list of its outputs does not say what was
/// typed into the cell: the journal has it beside the line.
#[test]
fn a_cell_shows_its_new_definition_in_the_editor() {
    let start = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)";
    let b1 = Address::parse("B1").unwrap();
    let cases = [None, Some("q = Slope(B1)")];
    check_all(
        cases.map(|case| (format!("{case:?}"), case)),
        |_, reader| {
            for mut wb in documents(start) {
                let check = |wb: &Workbench, input: &str| {
                    let shown = wb.construction().spreadsheet_input(b1);
                    assert_eq!(shown.as_deref(), Some(input), "{}", wb.log.to_script());
                };
                cell(&mut wb, "B1", "=Tangent(P, c)");
                if let Some(line) = reader {
                    wb.run_line(line).unwrap();
                }
                check(&wb, "=Tangent(P, c)");
                cell(&mut wb, "B1", "=Line(A, P)");
                check(&wb, "=Line(A, P)");
                assert!(wb.undo());
                check(&wb, "=Tangent(P, c)");
                assert!(wb.redo());
                check(&wb, "=Line(A, P)");
                check(&reopen(&wb), "=Line(A, P)");
            }
        },
    );
}

/// Only two of the four lines are there. The editor of the cell still has the
/// text as it was typed, also without the equals sign or with square brackets.
#[test]
fn a_cell_with_lines_that_wait_shows_the_typed_text_in_the_editor() {
    const START: &str = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nd = Circle(P, 0.8)";
    let b2 = Address::parse("B2").unwrap();
    for input in ["Tangent(c, d)", "=Tangent[c, d]"] {
        for mut wb in documents(START) {
            let check = |wb: &Workbench, when: &str| {
                assert_eq!(slots(wb, "B2"), ["B2", "C2", "", ""], "{input}: {when}");
                let shown = wb.construction().spreadsheet_input(b2);
                assert_eq!(shown.as_deref(), Some(input), "{when}");
            };
            cell(&mut wb, "B2", input);
            check(&wb, "typed");
            check(&reopen(&wb), "reopened");
            assert!(wb.undo() && wb.redo());
            check(&wb, "undone and redone");
        }
    }
}

/// A command in a cell fills the next cell as well. The line there can get the
/// name of any other cell, and the first cell keeps its command.
#[test]
fn the_line_in_the_next_cell_can_get_the_name_of_another_cell() {
    for mut wb in documents("A = (0, 0)\nP = (3, 0)") {
        cell(&mut wb, "D2", "=Tangent(P, Circle(A, 1))");
        assert_eq!(slots(&wb, "D2"), ["D2", "E2"]);
        wb.rename_object("E2", "B3").unwrap();
        assert_lines(&mut wb, "D2", &["D2", "B3"], &[], "renamed");
    }
}

/// The journal says in quotes what an output waits for, the user does not: an
/// empty place is an output without a label.
#[test]
fn a_typed_list_of_names_has_no_quotes() {
    for mut wb in documents("P = (3, 0)\nc = Circle((0, 0), 1)\nh: x^2 + 4 y^2 = 4") {
        let before = content(&wb);
        for line in [
            "{A, \"\", , } = Vertex(h)",
            "{t, \"u\"} = Tangent(P, c)",
            "{t, ~\"u\"} = Tangent(P, c)",
        ] {
            assert!(wb.run_line(line).is_err(), "{line}");
            assert_eq!(content(&wb), before, "{line}");
        }
        wb.run_line("{t, } = Tangent(P, c)").unwrap();
        assert_eq!(slots(&wb, "t"), ["t", ""]);
    }
}

/// A name in a string is no object, in either spelling.
#[test]
fn a_rename_reads_no_name_in_a_string() {
    for text in ["t_1", "t_{1}"] {
        let list = format!("Sequence(\"{text}\" + u, u, 1, 2)");
        for mut wb in documents(&format!("t_{{1}} = 3\nL = {list}\nR = 2 t_{{1}}")) {
            wb.rename_object("t_{1}", "u").unwrap();
            assert_eq!(number(&wb, "R"), 6.0);
            assert_eq!(wb.definition("L"), Some(&*list), "{}", wb.log.to_script());
        }
    }
}

/// The index of a name is no object either.
#[test]
fn a_rename_leaves_the_index_of_another_name() {
    for mut wb in documents("a = 1\nt_{a} = 2\nR = a + t_{a}") {
        wb.rename_object("a", "b").unwrap();
        assert_eq!(wb.definition("R"), Some("b + t_{a}"));
        assert_eq!(number(&wb, "R"), 3.0);
    }
}

/// Two circles that cross: the copy has the lines of the source, and its own
/// readers and scripts.
#[test]
fn a_copy_of_two_common_tangents_has_its_own_readers() {
    for mut wb in documents(
        "A = (0, 0)\nB = (3.5, 0)\nc = Circle(A, 3)\nd = Circle(B, 1)\n\
         {a, b, , } = Tangent(c, d)\nq = Slope(b)\nG = Intersect(a, b)",
    ) {
        run(
            &mut wb,
            &[Do::Script("A", "SetColor(b, \"red\")")],
            "script",
        );
        assert_eq!(slots(&wb, "a"), ["a", "b", "", ""]);
        let mut copy = wb.copy_for_insert().unwrap().unwrap();
        let mut target = Workbench::from_script("b = 1").unwrap();
        for (names, fresh) in [
            (["a", "b_{1}", "q", "G", "A"], true),
            (["a_{1}", "b_{1}", "q_{1}", "G_{1}", "A_{1}"], false),
        ] {
            let wb = if fresh { &mut target } else { &mut wb };
            wb.insert_objects(&mut copy, false).unwrap();
            let [a, b, q, g, point] = names;
            assert_eq!(slots(wb, a), [a, b, "", ""], "{}", wb.log.to_script());
            let c = wb.construction();
            let id = |label: &str| c.id(label).unwrap_or_else(|| panic!("no {label}"));
            assert_eq!(c.reads(id(q)), [id(b)]);
            assert!(c.reads(id(g)).contains(&id(a)) && c.reads(id(g)).contains(&id(b)));
            assert_eq!(
                c.object_scripts(point)[0].text,
                format!("SetColor({b}, \"red\")")
            );
        }
    }
}

/// A user has these ways to give a name a definition again.
const AGAIN: [(&str, Again); 4] = [
    ("typed", |wb, label, text| {
        wb.run_line(&format!("{label} = {text}")).unwrap();
    }),
    ("dialog", |wb, label, text| {
        let head = wb.redefinition_head(label).unwrap();
        wb.run_input_line(&format!("{head} {text}")).unwrap();
    }),
    ("property", |wb, label, text| {
        wb.edit_property(&[label.to_owned()], Field::Definition, text, None)
            .unwrap();
    }),
    ("script", |wb, label, text| {
        wb.set_scripts_allowed(true);
        wb.run_command(&format!("{label} = {text}")).unwrap();
    }),
];

/// The names of the lines of the command that made `label` and the values of
/// its readers, now, after an undo with a redo and in the saved file.
fn assert_lines(
    wb: &mut Workbench,
    label: &str,
    names: &[&str],
    readers: &[(&str, f64)],
    what: &str,
) {
    let check = |wb: &Workbench, when: &str| {
        assert_eq!(slots(wb, label), names, "{what}: {when}");
        for &(reader, slope) in readers {
            let found = number(wb, reader);
            assert!(close(found, slope), "{what}: {when}: {reader} = {found}");
        }
    };
    check(wb, "at once");
    check(&reopen(wb), "reopened");
    let before = state(wb);
    assert!(wb.undo() && wb.redo(), "{what}");
    check(wb, "undone and redone");
    assert_eq!(state(wb), before, "{what}");
}

/// The place of the old definition is not the one where the points are now:
/// there no line is defined and all of them would wait for the one name. The
/// first line has it and its readers, `Construction.replace` gives the others
/// names of their own (`waitinggroups-changed`).
#[test]
fn a_new_definition_gives_its_name_to_the_first_line() {
    const POINT: &str = "P = (0.5, 0)\nc = Circle(A, 1)\nt = Line(A, P)";
    const GROUP: &str = "P = (0.5, 0)\nc = Circle(A, 1)\nt = Tangent(P, c)";
    const CIRCLES: &str = "P = (0.5, 0)\nc = Circle(A, 3)\nd = Circle(P, 1)\nt = Line(A, P)";
    const BISECTOR: &str = "P = (0, 0)\nG = (1, 1)\ng = Line(A, G)\nh = Line(A, P)\n\
                            t = Line(G, (3, 0))";
    let starts = [
        (POINT, 2.0, "Tangent(P, c)", vec!["t", "f"], -0.577),
        (
            GROUP,
            2.0,
            "Tangent(P, Circle(A, 1.2))",
            vec!["t", "f"],
            -0.75,
        ),
        (
            CIRCLES,
            6.0,
            "Tangent(c, d)",
            vec!["t", "f", "g", "h"],
            0.354,
        ),
        (
            BISECTOR,
            2.0,
            "AngularBisector(g, h)",
            vec!["t", "f"],
            0.414,
        ),
    ];
    let mut cases = Vec::new();
    for (start, x, text, names, slope) in starts {
        for (way, again) in AGAIN {
            let case = (start, x, again, text, names.clone(), slope);
            cases.push((format!("{text}, {way}"), case));
        }
    }
    check_all(cases, |what, (start, x, again, text, names, slope)| {
        for mut wb in documents(&format!("A = (0, 0)\nZ = (9, 9)\n{start}")) {
            place(&mut wb, "P", x, 0.0);
            wb.run_line("q = Slope(t)").unwrap();
            again(&mut wb, "t", text);
            wb.run_line("r = Slope(t)").unwrap();
            assert_lines(&mut wb, "t", &names, &[("q", slope), ("r", slope)], what);
            assert_rebuilds_alike(&mut wb, what);
            // The name can have another definition after this one.
            again(&mut wb, "t", "Line(Z, (0, 0))");
            assert!(close(number(&wb, "q"), 1.0), "{what}");
            again(&mut wb, "t", text);
            assert_lines(&mut wb, "t", &names, &[("q", slope), ("r", slope)], what);
        }
    });
}

/// The same with a later drag, one new definition after the other, and with a
/// definition that is typed while nothing is defined.
#[test]
fn a_name_that_was_defined_again_stays_on_the_first_line() {
    const START: &str = "A = (0, 0)\nP = (0.5, 0)\nZ = (9, 9)\nc = Circle(A, 1)\n\
                         t = Line(A, P)\nq = Slope(t)";
    check_all(
        AGAIN.map(|(way, again)| (way.to_owned(), again)),
        |what, again| {
            for mut wb in documents(START) {
                again(&mut wb, "t", "Tangent(P, c)");
                assert!(!wb
                    .construction()
                    .value(wb.construction().id("q").unwrap())
                    .is_defined());
                place(&mut wb, "P", 2.0, 0.0);
                assert_lines(&mut wb, "t", &["t", "f"], &[("q", -0.577)], what);
                again(&mut wb, "t", "Tangent(P, Circle(A, 1.2))");
                assert_lines(&mut wb, "t", &["t", "f"], &[("q", -0.75)], what);
                place(&mut wb, "P", 3.0, 0.0);
                assert_lines(&mut wb, "t", &["t", "f"], &[("q", -0.436)], what);
                place(&mut wb, "P", 5.5, 0.0);
                again(&mut wb, "t", "Tangent(P, c)");
                assert_lines(&mut wb, "t", &["t", "f"], &[("q", -0.185)], what);
            }
        },
    );
}

/// The two lines do not trade their names after two drags, also with an undo
/// and a redo between them, nor when the document is built again.
#[test]
fn a_drag_after_a_redo_leaves_the_names_on_their_lines() {
    const START: &str = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nt = Tangent(P, c)";
    let drag = |wb: &mut Workbench, spots: [(f64, f64); 2]| {
        wb.begin_gesture();
        for (x, y) in spots {
            place(wb, "P", x, y);
        }
        wb.end_gesture();
    };
    for (redone, what) in [(false, "two drags"), (true, "a redo between two drags")] {
        for mut wb in documents(START) {
            drag(&mut wb, [(6.0, 1.0), (1.5, 0.5)]);
            assert!(!redone || wb.undo() && wb.redo());
            drag(&mut wb, [(1.0, 0.0), (0.0, 2.0)]);
            wb.run_line("q = Slope(t_{1})").unwrap();
            wb.run_line("r = Slope(t)").unwrap();
            let readers = [("q", 1.732), ("r", -1.732)];
            assert_lines(&mut wb, "t", &["t_{1}", "t"], &readers, what);
        }
    }
}

/// The order of the two lines is fixed one step after the step that defines
/// both. The journal keeps these two steps of a drag that goes on around the
/// circle, so every name is on its line when the document is built again.
#[test]
fn a_drag_around_the_circle_leaves_the_names_on_their_lines() {
    const START: &str = "A = (0, 0)\nP = (0.5, 0)\nZ = (9, 9)\nc = Circle(A, 1)\n\
                         t = Tangent(P, c)";
    const SPOTS: [(f64, f64); 9] = [
        (0.8, 0.0),
        (0.95, 0.05),
        (1.1, 0.1),
        (1.2, 0.3),
        (1.1, 0.6),
        (0.9, 0.9),
        (0.6, 1.1),
        (0.3, 1.2),
        (0.0, 1.3),
    ];
    for mut wb in documents(START) {
        wb.begin_gesture();
        for (x, y) in SPOTS {
            place(&mut wb, "P", x, y);
        }
        wb.end_gesture();
        wb.run_line("q = Slope(t_{1})").unwrap();
        wb.run_line("r = Slope(t)").unwrap();
        let slope = number(&wb, "q");
        let readers = [("q", slope), ("r", -slope)];
        assert_lines(&mut wb, "t", &["t_{1}", "t"], &readers, "a drag");
        assert_rebuilds_alike(&mut wb, "a drag");
    }
}

/// A text of a cell that names a line that is not there stays a text when a
/// later drag gives a line this name and the document is built again.
#[test]
fn a_text_of_a_cell_stays_a_text_when_a_line_gets_the_name_in_it() {
    const START: &str = "A = (0, 0)\nP = (1, 0)\nZ = (9, 9)\nc = Circle(A, 1)\n\
                         t = Tangent(P, c)";
    let drag = |wb: &mut Workbench, spots: [(f64, f64); 3]| {
        wb.begin_gesture();
        for (x, y) in spots {
            place(wb, "P", x, y);
        }
        wb.end_gesture();
    };
    for mut wb in documents(START) {
        drag(&mut wb, [(1.5, 0.1), (2.2, 0.3), (3.0, 0.5)]);
        cell(&mut wb, "C2", "=Slope(f)");
        assert_eq!(value(&wb, "C2"), Value::Text);
        drag(&mut wb, [(1.8, 0.3), (0.9, 0.1), (0.2, 0.0)]);
        assert!(wb.undo() && wb.redo());
        drag(&mut wb, [(0.6, 0.0), (0.9, 0.05), (1.1, 0.1)]);
        assert_eq!(value(&wb, "C2"), Value::Text);
        assert_rebuilds_alike(&mut wb, "a text in a cell");
        assert_eq!(value(&wb, "C2"), Value::Text);
    }
}

/// `Construction.replace` updates an object that has the definition already,
/// whatever its spaces, and does nothing else: the lines, their readers and
/// the journal stay.
#[test]
fn the_same_definition_of_a_line_changes_nothing() {
    const POINT: &str = "A = (0, 0)\nP = (0.5, 0)\nZ = (9, 9)\nc = Circle(A, 1)\n\
                         t = Tangent(P, c)";
    const CIRCLES: &str = "A = (0, 0)\nP = (0.5, 0)\nZ = (9, 9)\nc = Circle(A, 3)\n\
                           d = Circle(P, 1)\nt = Tangent(c, d)";
    const PAIR: [&str; 2] = ["t_{1}", "t"];
    const FOUR: [&str; 4] = ["t_{1}", "t_{2}", "t_{3}", "t"];
    let starts = [
        (POINT, 2.0, "Tangent(P,c)", &PAIR[..], [-0.577, 0.577]),
        (CIRCLES, 6.0, "Tangent(c,d)", &FOUR[..], [0.354, -0.894]),
    ];
    let mut cases = Vec::new();
    for (start, x, text, names, slopes) in starts {
        for (way, again) in AGAIN {
            for label in names {
                let case = (start, x, again, *label, text, names, slopes);
                cases.push((format!("{label} = {text}, {way}"), case));
            }
        }
    }
    check_all(
        cases,
        |what, (start, x, again, label, text, names, slopes)| {
            for mut wb in documents(start) {
                place(&mut wb, "P", x, 0.0);
                wb.run_line("q = Slope(t_{1})").unwrap();
                wb.run_line("r = Slope(t)").unwrap();
                let readers = [("q", slopes[0]), ("r", slopes[1])];
                assert_lines(&mut wb, "t", names, &readers, what);
                let all = |wb: &Workbench| {
                    format!("{:?} {}", state(wb), wb.log.to_script()).replace(' ', "")
                };
                let (before, steps) = (all(&wb), wb.stored_steps());
                again(&mut wb, label, text);
                assert_eq!(all(&wb), before, "{what}");
                assert_eq!(wb.stored_steps(), steps + 1, "{what}");
                assert_lines(&mut wb, "t", names, &readers, what);
            }
        },
    );
}

/// `Tangent` takes its point and its conic in any order, and both orders are
/// one definition, also with a point that is written in the place of the
/// argument (`waitinggroups-redefined-039`).
#[test]
fn the_same_definition_in_another_order_keeps_the_readers() {
    const START: &str = "B = (3, 1)\nc = Circle((0, 0), 1)\nt = Tangent((x(B), 5), c)\n\
                         q = Slope(t_{1})\nr = Slope(t_{2})";
    let readers = [("q", 1.157), ("r", 2.593)];
    for (way, again) in AGAIN {
        for mut wb in documents(START) {
            again(&mut wb, "t_{1}", "Tangent(c, (x(B), 5))");
            assert_lines(&mut wb, "t_{1}", &["t_{1}", "t_{2}"], &readers, way);
        }
    }
}

/// A plus sign before a number changes nothing, whether the line names the
/// command of the number or not (`waitinggroups-redefined-044`, `-045`).
#[test]
fn a_plus_sign_in_a_written_input_keeps_the_readers() {
    let cases = [
        (
            "Tangent((x(B), 1), Circle((0, 0), 1))",
            "1))",
            "+1))",
            [0.0, 0.75],
        ),
        (
            "AngularBisector(Tangent(1, f), y = 1)",
            "(1,",
            "(+1,",
            [0.618, -1.618],
        ),
    ];
    for (text, plain, signed, [q, r]) in cases {
        let start =
            format!("B = (3, 1)\nf(x) = x^2\nt = {text}\nq = Slope(t_{{1}})\nr = Slope(t_{{2}})");
        let signed = text.replace(plain, signed);
        assert_ne!(signed, text);
        for (way, again) in AGAIN {
            for mut wb in documents(&start) {
                again(&mut wb, "t_{1}", &signed);
                let readers = [("q", q), ("r", r)];
                assert_lines(&mut wb, "t_{1}", &["t_{1}", "t_{2}"], &readers, way);
            }
        }
    }
}

/// The same text is the same definition, also when its number picks another
/// conic now: the second line keeps its name and its reader.
#[test]
fn a_written_input_that_picks_another_conic_keeps_the_readers() {
    const START: &str = "A = (0, 0)\nP = (5, 0)\nn = 1\nc = Circle(A, 1)\n\
                         e: x^2 / 9 + y^2 / 4 = 1\nL = {c, e}\nt = Tangent(P, L(n))\n\
                         q = Slope(t_{1})\nr = Slope(t_{2})";
    let readers = [("q", -0.5), ("r", 0.5)];
    for (way, again) in AGAIN {
        for mut wb in documents(START) {
            set(&mut wb, "n", 2.0);
            again(&mut wb, "t_{1}", "Tangent(P, L(n))");
            assert_lines(&mut wb, "t_{1}", &["t_{1}", "t_{2}"], &readers, way);
        }
    }
}

/// One input is written as before, but it is no constant, and the other one is
/// new: a new command, whose second line gets a name of its own
/// (`waitinggroups-redefined-041` to `-043`). A number in a written input is
/// as good as the input itself (`-046`, `-047`).
#[test]
fn a_new_input_beside_one_that_is_written_as_before_makes_a_new_command() {
    const CIRCLE: &str = "Circle((0, 0), sqrt(y(B) + 1))";
    const ONE: &str = "Circle((0, 0), 1)";
    const TWO: &str = "Circle((0, 0), 2)";
    const FIRST: &str = "Vertex(Polygon((x(B), 0), (0, 5), (4, 5)), 1)";
    const SECOND: &str = "Vertex(Polygon((x(B), 0), (0, 5), (4, 5)), 2)";
    let cases = [
        (ONE, FIRST, SECOND, 4.899),
        ("(x(B), 5)", "x^2 + y^2 = 1", "x^2 + y^2 = 2", 1.0),
        ("(x(B), 2)", ONE, TWO, 0.0),
        (CIRCLE, "(0, 5)", "(3, 5)", 1.0),
    ];
    for (kept, old, new, slope) in cases {
        let start = format!(
            "B = (3, 1)\nt = Tangent({kept}, {old})\n\
             q = Slope(t_{{1}})\nr = Slope(t_{{2}})"
        );
        for (first, second) in [(kept, new), (new, kept)] {
            let text = format!("Tangent({first}, {second})");
            for (way, again) in AGAIN {
                for mut wb in documents(&start) {
                    again(&mut wb, "t_{1}", &text);
                    assert!(wb.construction().id("r").is_none(), "{text}, {way}");
                    assert_lines(&mut wb, "t_{1}", &["t_{1}", "f"], &[("q", slope)], way);
                }
            }
        }
    }
}

/// Another command with the same input is a new command as well: what reads the
/// second asymptote goes and does not read the second axis.
#[test]
fn another_command_with_the_same_input_is_a_new_command() {
    const PAIR: [&str; 2] = ["t_{1}", "f"];
    const FOUR: [&str; 4] = ["t_{1}", "A", "B", "C"];
    let cases = [
        ("Asymptote(h)", "Axes(h)", "Slope", &PAIR[..], 0.0),
        ("Focus(e)", "Vertex(e)", "x", &FOUR[..], -3.0),
    ];
    for (old, new, read, names, first) in cases {
        let start = format!(
            "e: x^2 / 9 + y^2 / 4 = 1\nh: x^2 - y^2 = 1\nt = {old}\n\
             q = {read}(t_{{1}})\nr = {read}(t_{{2}})"
        );
        for (way, again) in AGAIN {
            for mut wb in documents(&start) {
                again(&mut wb, "t_{1}", new);
                assert!(wb.construction().id("r").is_none(), "{new}, {way}");
                assert_lines(&mut wb, "t_{1}", names, &[("q", first)], way);
            }
        }
    }
}

/// Of two lines in opposite directions only the second bisector is there.
/// Nothing reads the old object, so that line gets the name.
#[test]
fn a_new_definition_gives_its_name_to_the_only_line_that_is_there() {
    for (way, again) in AGAIN {
        for mut wb in documents("A = (0, 0)\nB = (1, 1)\nt = Line(A, B)") {
            again(&mut wb, "t", "AngularBisector(y = 0, -y = 1)");
            wb.run_line("h = Distance((0, 0), t)").unwrap();
            assert_lines(&mut wb, "t", &["", "t"], &[("h", 0.5)], way);
        }
    }
}

/// Nothing reads the old object: the new command labels its lines itself, and
/// the last one that waits for the name keeps it. The second line of
/// `Directrix` waits for the name in any case (`waitinggroups-changed`).
#[test]
fn a_new_definition_can_leave_its_name_to_the_last_line() {
    const LINE: &str = "c = Circle(A, 1)\nt = Line(A, P)";
    const CONIC: &str = "k = 0\nc: x^2 + k y^2 - y = 0\nt = Line(A, (1, 1))\nq = Slope(t)";
    let starts: [(&str, String, &str, Change, [&str; 2]); 4] = [
        (
            "typed inside",
            format!("P = (0.5, 0)\n{LINE}"),
            "Tangent(P, c)",
            |_| (),
            ["t_{1}", "t"],
        ),
        (
            "dragged inside",
            format!("P = (1, 0)\n{LINE}"),
            "Tangent(P, c)",
            |wb| place(wb, "P", 0.5, 0.0),
            ["t_{1}", "t"],
        ),
        (
            "dragged onto the circle",
            format!("P = (0.5, 0)\n{LINE}"),
            "Tangent(P, c)",
            |wb| place(wb, "P", 1.0, 0.0),
            ["t", ""],
        ),
        (
            "a directrix",
            format!("P = (0.5, 0)\n{CONIC}"),
            "Directrix(c)",
            |_| (),
            ["t_{1}", "t"],
        ),
    ];
    let mut cases = Vec::new();
    for (what, start, text, before, names) in starts {
        for (way, again) in AGAIN {
            let case = (start.clone(), text, before, names, again);
            cases.push((format!("{what}, {way}"), case));
        }
    }
    check_all(cases, |what, (start, text, before, names, again)| {
        for mut wb in documents(&format!("A = (0, 0)\nZ = (9, 9)\n{start}")) {
            before(&mut wb);
            again(&mut wb, "t", text);
            place(&mut wb, "P", 2.0, 0.0);
            if text == "Directrix(c)" {
                set(&mut wb, "k", 2.0);
            }
            assert_eq!(slots(&wb, "t"), names, "{what}");
            assert!(wb.undo() && wb.redo(), "{what}");
            let line = |wb: &Workbench| slots(wb, "t").iter().position(|name| name == "t");
            let at = names.iter().position(|name| *name == "t");
            assert_eq!(line(&wb), at, "{what}: undone and redone");
            assert_eq!(line(&reopen(&wb)), at, "{what}: reopened");
        }
    });
}

/// The document says which lines are defined: a replay begins in a window of
/// no size and plays no frame of an animation again.
#[test]
fn a_new_definition_names_the_lines_of_the_document() {
    let starts: [(&str, &[&str], Change); 2] = [
        ("window", &["W = Corner(6)", "P = (x(W) / 100, 0)"], |_| ()),
        (
            "animation",
            &["k = Slider(-1, 1, 0.5)", "k = -1", "P = (k + 1.5, 0)"],
            play,
        ),
    ];
    let mut cases = Vec::new();
    for (what, start, change) in starts {
        for (way, again) in AGAIN {
            cases.push((format!("{what}, {way}"), (start, change, again)));
        }
    }
    check_all(cases, |what, (start, change, again)| {
        let mut wb = Workbench::default();
        wb.set_window_size([200, 200]);
        let lines = ["A = (0, 0)", "c = Circle(A, 1)", "t = Line(A, (1, 1))"];
        for line in start.iter().chain(&lines) {
            wb.run_line(line).unwrap();
        }
        change(&mut wb);
        again(&mut wb, "t", "Tangent(P, c)");
        assert_eq!(slots(&wb, "t"), ["t", "t_{2}"], "{what}");
    });
}

/// Ways to read a document again with the names forgotten that its outputs
/// wait for.
const REOPENED: [(&str, Change); 2] = [
    ("undone", |wb| assert!(wb.undo() && wb.redo())),
    ("opened", |wb| *wb = reopen(wb)),
];

/// A document that was read again forgets the names that its outputs wait for,
/// not those of a later definition (`waitinggroups-reopened`).
#[test]
fn a_new_definition_names_its_outputs_in_a_reopened_document() {
    for (way, again) in REOPENED {
        let mut wb = Workbench::default();
        for line in [
            "A = (0, 0)",
            "P = (3, 0)",
            "R = (0, 3)",
            "c = Circle(A, 1)",
            "s = Vertex(x^2 - y^2 = 1)",
            "t = Tangent(P, c)",
        ] {
            wb.run_line(line).unwrap();
        }
        again(&mut wb);
        wb.run_line("t_{1} = Tangent(R, c)").unwrap();
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}"], "{way}");
        assert_replays(&wb, way);
    }
}

/// What a document forgot stays forgotten when its lines run again.
#[test]
fn a_rebuild_does_not_bring_forgotten_names_back() {
    for (way, again) in REOPENED {
        let named = |rebuilt: bool| {
            let mut wb = Workbench::default();
            for line in ["Z = (9, 9)", "k = 1", "t = Line((0, 0), (1, 1))"] {
                wb.run_line(line).unwrap();
            }
            wb.run_line("t = Vertex(x^2 - k y^2 = 1)").unwrap();
            again(&mut wb);
            if rebuilt {
                let unrelated = wb.construction().id("Z").unwrap();
                assert!(wb.delete(unrelated), "{way}");
            }
            set(&mut wb, "k", -2.0);
            slots(&wb, "t")
        };
        let names = named(false);
        assert!(
            names.iter().all(|name| !name.is_empty()),
            "{way}: {names:?}"
        );
        assert_eq!(named(true), names, "{way}");
    }
}

/// The second line takes no name that another line has, also in a document that
/// was undone and redone while the lines of a command were not there
/// (`waitinggroups-reopened`).
#[test]
fn a_new_definition_takes_no_name_of_another_line() {
    const START: &str = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nd = Circle(A, 2)\n\
                         e: x^2 / 9 + y^2 / 4 = 1\nl: x = 0\nm: y = x";
    for (reader, name) in [(None, "d_{2}"), (Some("q = Distance(P, d)"), "h")] {
        for mut wb in documents(START) {
            wb.run_line("t = Tangent(P, c)").unwrap();
            assert!(wb.undo() && wb.redo());
            wb.run_line("{f, g} = AngularBisector(l, m)").unwrap();
            for line in reader.into_iter().chain(["d = Directrix(e)"]) {
                wb.run_line(line).unwrap();
            }
            assert_eq!(slots(&wb, "f"), ["f", "g"]);
            assert_lines(&mut wb, "d", &["d", name], &[], name);
        }
    }
}

/// The other lines go with their readers, also with those that read `t_{2}` as
/// `t_2`, wherever the new input is (`waitinggroups-changed-026` to `-029`).
#[test]
fn a_new_definition_takes_the_readers_of_the_other_lines() {
    let cases = [
        ("t_1 = Tangent(Z, c)", "r: "),
        ("t_2 = Tangent(Z, c)", "q: "),
        ("t_1 = Line(Z, A)", "r: "),
    ];
    let cases = cases.map(|case| (case.0.to_owned(), case));
    check_all(cases, |what, (again, gone)| {
        let after = |readers: [&str; 2], input: usize| {
            let mut lines = vec!["A = (0, 0)", "P = (2, 0)", "c = Circle(A, 1)"];
            lines.push("t = Tangent(P, c)");
            lines.extend(readers);
            lines.insert(input, "Z = (0, 2)");
            lines.push(again);
            let mut wb = Workbench::default();
            for line in lines {
                wb.run_line(line)
                    .unwrap_or_else(|e| panic!("{what} {line}: {e}"));
            }
            let mut content = content(&wb);
            content.sort();
            content
        };
        let (short, long) = (
            ["q = Slope(t_1)", "r = Slope(t_2)"],
            ["q = Slope(t_{1})", "r = Slope(t_{2})"],
        );
        let first = after(long, 0);
        assert!(!first.iter().any(|line| line.starts_with(gone)), "{what}");
        for (readers, input) in [(short, 0), (long, 6), (short, 6)] {
            assert_eq!(after(readers, input), first, "{what} {readers:?} {input}");
        }
    });
}

/// A copy of a cell is its command, whichever line has the name of the cell
/// and whether the user or the journal wrote the command.
#[test]
fn a_copy_of_a_cell_is_its_command() {
    fn block(cell: &str) -> Selection {
        let at = Address::parse(cell).unwrap();
        Selection::cells(at, at)
    }
    let copies: [(&str, Change); 3] = [
        ("paste", |wb| {
            let clip = copy_cells(wb, block("E1")).unwrap().unwrap();
            let text = clip.text.clone();
            wb.paste_cells(Some(&clip), &text, block("E3")).unwrap();
        }),
        ("drag", |wb| {
            wb.fill_cells(block("E1"), block("E3").bounds()).unwrap();
        }),
        ("command", |wb| wb.run_line("FillCells(E3:E3, E1)").unwrap()),
    ];
    let states: [(&str, Change); 4] = [
        ("inside", |_| ()),
        ("dragged", |wb| place(wb, "P", 2.0, 0.0)),
        ("redone", |wb| {
            place(wb, "P", 2.0, 0.0);
            assert!(wb.undo() && wb.redo());
        }),
        ("reopened", |wb| {
            place(wb, "P", 2.0, 0.0);
            *wb = reopen(wb);
        }),
    ];
    let mut cases = Vec::new();
    for (kind, lines) in [
        ("new", ""),
        ("unread", "E1 = Line(A, P)"),
        ("read", "E1 = Line(A, P)\nq = Slope(E1)"),
    ] {
        for (copied, copy) in copies {
            for (when, change) in states {
                for conic in ["c", "Circle(A, 1)"] {
                    let what = format!("{copied}: {kind}, {when}, {conic}");
                    cases.push((what, (lines, change, copy, conic)));
                }
            }
        }
    }
    check_all(cases, |what, (lines, change, copy, conic)| {
        let mut wb = Workbench::default();
        let lines = format!("A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\n{lines}");
        for line in lines.lines().filter(|line| !line.is_empty()) {
            wb.run_line(line).unwrap();
        }
        cell(&mut wb, "E1", &format!("=Tangent(P, {conic})"));
        change(&mut wb);
        copy(&mut wb);
        place(&mut wb, "P", 5.5, 0.0);
        wb.run_line("s = Slope(E3)").unwrap();
        let slope = number(&wb, "s");
        assert!(close(slope, -0.185), "{what}: {slope}");
    });
}

/// A copied row of points keeps each of its points, also in an opened file.
#[test]
fn a_copied_row_of_points_keeps_its_first_point() {
    let mut wb = Workbench::default();
    wb.run_line("c: x^2 + 4 y^2 = 4").unwrap();
    cell(&mut wb, "E1", "=Focus(c)");
    let mut wb = reopen(&wb);
    let at = |cell: &str| Address::parse(cell).unwrap();
    let clip = copy_cells(&wb, Selection::cells(at("E1"), at("F1")))
        .unwrap()
        .unwrap();
    let text = clip.text.clone();
    wb.paste_cells(Some(&clip), &text, Selection::cells(at("E3"), at("E3")))
        .unwrap();
    for name in ["E3", "F3"] {
        assert!(wb.construction().id(name).is_some(), "{name}");
    }
}

/// So does a text that the cell had before another edit: the bound of the
/// slider comes from it. A cell that had a value keeps the `=` in its text.
#[test]
fn an_earlier_text_of_a_cell_stays_when_a_line_gets_the_name_in_it() {
    const START: &str = "A = (0, 0)\nP = (1, 0)\nZ = (9, 9)\nc = Circle(A, 1)\n\
                         t = Tangent(P, c)";
    for (edits, length) in [(&["=Slope(f)"][..], 8.0), (&["5", "=Slope(f)"][..], 9.0)] {
        for mut wb in documents(START) {
            place(&mut wb, "P", 3.0, 0.5);
            for input in edits {
                cell(&mut wb, "C2", input);
            }
            wb.run_line("n = Length(C2)").unwrap();
            wb.run_line("a = Slider(0, n)").unwrap();
            set(&mut wb, "a", 15.0);
            assert_eq!(number(&wb, "a"), length);
            cell(&mut wb, "C2", "abcdefghijklmnopqrst");
            place(&mut wb, "P", 0.2, 0.0);
            assert!(wb.undo() && wb.redo());
            place(&mut wb, "P", 1.1, 0.1);
            assert!(labels(&wb).contains(&"f".to_owned()), "{:?}", labels(&wb));
            assert_rebuilds_alike(&mut wb, "an earlier text");
            assert_eq!(number(&wb, "a"), length);
        }
    }
}
