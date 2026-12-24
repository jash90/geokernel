//! Commands of several lines of which one is defined later than the command
//! was typed. The journal says which line has the label and what the others
//! wait for, so that no replay decides it again from what is defined there.

use super::late_reader_tests::{assert_same, content, run, state, value, without, Do};
use super::late_tests::documents;
use super::waiting_group_tests::{place, reopen, slots};
use super::Workbench;
use crate::properties::Field;
use crate::scriptlog::Log;
use crate::spreadsheet::{Insert, Selection};
use geo_kernel::spreadsheet::Address;
use geo_kernel::Value;

type Change = fn(&mut Workbench);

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
        ("2.5", -0.474, ["t_{1}", "t_{2}", "t", ""]),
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
                           R = (3, 0)\nS = (2, 0)\nc = Circle(A, R)\nd = Circle(B, 1)";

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
            for mut wb in documents(TWO_CIRCLES) {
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
