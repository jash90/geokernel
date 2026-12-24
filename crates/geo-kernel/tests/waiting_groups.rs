//! Commands with a fixed number of outputs of which some are not defined
//! when the command runs: which label each output has or waits for.

use geo_kernel::bound::{renaming, Bound};
use geo_kernel::script::{exec, load};
use geo_kernel::Construction;

/// Two circles that cross: the outer tangents are defined, the inner ones
/// are once the circles are apart.
const CIRCLES: &str = "A = (0, 0)\nB = (3.5, 0)\nc = Circle(A, 3)\nd = Circle(B, 1)\n";

/// The labels of a command in the order of its outputs, empty for an output
/// without one.
fn slots(c: &Construction, label: &str) -> Vec<String> {
    let id = c.id(label).unwrap_or_else(|| panic!("no {label}"));
    let name = |id| Some(c.label(id)).filter(|label| !label.starts_with('\0'));
    let slots = c.output_slots(id).expect("a command with fixed outputs");
    let label = |id| name(id).unwrap_or_default().to_owned();
    slots.into_iter().map(label).collect()
}

fn place(c: &mut Construction, label: &str, x: f64, y: f64) {
    let id = c.id(label).unwrap();
    c.move_point(id, x, y).unwrap();
}

/// Reads `script` as the lines of a file.
fn read(script: &str) -> Construction {
    let mut c = Construction::new();
    c.set_file_labels(true);
    for line in script.lines() {
        exec(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    c
}

#[test]
fn common_tangents_that_are_not_defined_wait_for_their_labels() {
    for line in ["t = Tangent(c, d)", "{t_{1}, t_{2}, , } = Tangent(c, d)"] {
        let mut c = load(&format!("{CIRCLES}{line}\n")).unwrap();
        assert_eq!(slots(&c, "t_{1}"), ["t_{1}", "t_{2}", "", ""], "{line}");
        place(&mut c, "B", 6.0, 0.0);
        let all = ["t_{1}", "t_{2}", "t_{4}", "t_{3}"];
        assert_eq!(slots(&c, "t_{1}"), all, "{line}");
        assert_eq!(c.take_output_label_changes().published.len(), 2);
    }
    // Names without an index do not tell the next one.
    let mut c = load(&format!("{CIRCLES}{{v, w, , }} = Tangent(c, d)\n")).unwrap();
    place(&mut c, "B", 6.0, 0.0);
    assert_eq!(slots(&c, "v"), ["v", "w", "f", "g"]);
    // Only an index in braces is one of the command.
    let mut c = load(&format!(
        "{CIRCLES}g_{{3}} = 7\n{{f_1, g_1, , }} = Tangent(c, d)\n"
    ))
    .unwrap();
    place(&mut c, "B", 6.0, 0.0);
    assert_eq!(slots(&c, "f_1"), ["f_1", "g_1", "f", "g"]);
    assert!(c.id("g_{3}").is_some());
    let mut c = load(&format!("{CIRCLES}{{s_5, t_{{2}}, , }} = Tangent(c, d)\n")).unwrap();
    place(&mut c, "B", 6.0, 0.0);
    assert_eq!(slots(&c, "s_5"), ["s_5", "t_{2}", "t_{1}", "t_{3}"]);
    // A file has no name for them.
    let mut c = read(&format!(
        "{CIRCLES}{{t_{{1}}, t_{{2}}, , }} = Tangent(c, d)"
    ));
    place(&mut c, "B", 6.0, 0.0);
    assert_eq!(slots(&c, "t_{1}"), ["t_{1}", "t_{2}", "f", "g"]);
    // An older file can list the first two only, a typed list has all four.
    let short = format!("{CIRCLES}{{v, w}} = Tangent(c, d)");
    assert_eq!(slots(&read(&short), "v"), ["v", "w", "", ""]);
    assert!(load(&short).is_err());
    let mut c = Construction::new();
    for line in CIRCLES.lines() {
        exec(&mut c, line).unwrap();
    }
    let before = c.len();
    // GeoGebra refuses a list without all four too (`waitinggroups-short`).
    for line in [
        "{, } = Tangent(c, d)",
        "{a, b} = Tangent(c, d)",
        "{a, b, e, f, g} = Tangent(c, d)",
    ] {
        assert!(exec(&mut c, line).is_err(), "{line}");
        assert_eq!(c.len(), before, "{line}");
    }
}

/// `LabelManager.setLabels` gives the name of the command to every output
/// when none is defined, and `GeoElement.setLabel` moves the object that has
/// it on to the next index.
#[test]
fn every_line_of_an_undefined_command_waits_for_its_name() {
    type Define = fn(&mut Construction);
    let nested = CIRCLES.replace("3.5", "0.5");
    let cases: [(&str, &str, Define, &[&str]); 7] = [
        (
            "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\n",
            "Tangent(P, c)",
            |c| place(c, "P", 2.0, 0.0),
            &["t_{1}", "t"],
        ),
        (
            "k = 1\nc: x^2 + k y^2 = 4\n",
            "Asymptote(c)",
            |c| c.set_number(c.id("k").unwrap(), -1.0).map(|_| ()).unwrap(),
            &["t_{1}", "t"],
        ),
        (
            "A = (0, 0)\nB = (1, 0)\nC = (0, 2)\nD = (0, 2)\ng = Line(A, B)\nh = Line(C, D)\n",
            "AngularBisector(g, h)",
            |c| place(c, "D", 1.0, 3.0),
            &["t_{1}", "t"],
        ),
        (
            "A = (0, 0)\nB = (0, 0)\nc = Circle(A, 1)\ng = Line(A, B)\n",
            "Tangent(g, c)",
            |c| place(c, "B", 1.0, 0.0),
            &["t_{1}", "t"],
        ),
        (
            &nested,
            "Tangent(c, d)",
            |c| place(c, "B", 3.5, 0.0),
            &["t_{1}", "t", "", ""],
        ),
        (
            &nested,
            "Tangent(c, d)",
            |c| place(c, "B", 6.0, 0.0),
            &["t_{1}", "t_{2}", "t_{3}", "t"],
        ),
        (
            &nested,
            "Tangent(c, d)",
            |c| {
                place(c, "B", 3.5, 0.0);
                place(c, "B", 6.0, 0.0);
            },
            &["t_{1}", "t_{2}", "t_{3}", "t"],
        ),
    ];
    for (script, command, define, names) in cases {
        let mut c = load(&format!("{script}t = {command}\n")).unwrap();
        let mut hidden = vec![""; names.len()];
        hidden[0] = "t";
        assert_eq!(slots(&c, "t"), hidden, "{command}");
        define(&mut c);
        assert_eq!(slots(&c, "t"), names, "{command}");
    }
    // A cell stays with its one output, and points label the first at once.
    let circle = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\n";
    let mut c = load(&format!("{circle}A1 = Tangent(P, c)\n")).unwrap();
    place(&mut c, "P", 2.0, 0.0);
    assert_eq!(slots(&c, "A1"), ["A1", ""]);
}

/// A name in quotes is the one that an output of the list waits for.
#[test]
fn a_list_can_state_the_names_that_outputs_wait_for() {
    let two = [
        (r#"{t, "t"}"#, ["t_{1}", "t"]),
        (r#"{t, "s"}"#, ["t", "s"]),
        (r#"{t, ""}"#, ["t", "f"]),
        (r#"{"t", t}"#, ["t", "t_{1}"]),
        (r#"{"t", "t"}"#, ["t_{1}", "t"]),
        (r#"{"t", ""}"#, ["t", "f"]),
        (r#"{t, ~"t"}"#, ["t_{1}", "t"]),
        ("{t, }", ["t", ""]),
    ];
    let lines = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\n";
    for (list, names) in two {
        let mut c = load(&format!("{lines}{list} = Tangent(P, c)\n")).unwrap();
        place(&mut c, "P", 2.0, 0.0);
        assert_eq!(slots(&c, names[0]), names, "{list}");
    }
    let four = [
        (r#"{v, w, "t_{3}", "t_{3}"}"#, ["v", "w", "t_{1}", "t_{3}"]),
        (r#"{v, w, "", ""}"#, ["v", "w", "f", "g"]),
        (r#"{v, w, "", }"#, ["v", "w", "f", "g"]),
    ];
    for (list, names) in four {
        let mut c = load(&format!("{CIRCLES}{list} = Tangent(c, d)\n")).unwrap();
        place(&mut c, "B", 6.0, 0.0);
        assert_eq!(slots(&c, "v"), names, "{list}");
    }
    let mut c = load(lines).unwrap();
    let before = c.len();
    for list in [
        r#"{"", "t"}"#,
        r#"{"", ""}"#,
        r#"{t, "1"}"#,
        r#"{t, "x y"}"#,
        r#"{t, "s}"#,
    ] {
        assert!(
            exec(&mut c, &format!("{list} = Tangent(P, c)")).is_err(),
            "{list}"
        );
        assert_eq!(c.len(), before, "{list}");
    }
    // It names no object of the line.
    let bound = Bound::new(r#"{t, "t_{3}"} = Tangent(P, c)"#);
    let named: Vec<_> = bound.free_tokens().collect();
    assert_eq!(named, ["t", "Tangent", "P", "c"]);
}

/// In a replay the name in quotes is that of an output without a label at the
/// end of the lines.
#[test]
fn an_output_that_waits_at_the_end_of_the_lines_takes_no_label_in_between() {
    let lines = "A = (0, 0)\nP = (2, 0)\nc = Circle(A, 1)\n";
    let load = |lines: &str| {
        let mut c = Construction::new();
        c.hold_outputs();
        for line in lines.lines() {
            exec(&mut c, line).unwrap();
        }
        c
    };
    let mut c = load(&format!("{lines}{{t, \"t\"}} = Tangent(P, c)\n"));
    assert_eq!(slots(&c, "t"), ["t", ""]);
    place(&mut c, "P", 0.5, 0.0);
    c.release_outputs();
    assert_eq!(slots(&c, "t"), ["t", ""]);
    place(&mut c, "P", 2.0, 0.0);
    assert_eq!(slots(&c, "t"), ["t_{1}", "t"]);
    // One that is defined at the end takes it then, and a default name as in
    // a file: `f` is that of a later object.
    let later = "f = Line(A, (1, 1))\n";
    for (list, names) in [
        ("{t, \"t\"}", ["t_{1}", "t"]),
        ("{t, \"\"}", ["t", "f_{1}"]),
    ] {
        let mut c = load(&format!("{lines}{list} = Tangent(P, c)\n{later}"));
        assert_eq!(slots(&c, "t"), ["t", ""], "{list}");
        c.release_outputs();
        assert_eq!(slots(&c, names[0]), names, "{list}");
        assert!(!c.holds_outputs());
    }
    // `~` does not leave it waiting.
    let c = load(&format!("{lines}{{t, ~\"t\"}} = Tangent(P, c)\n"));
    assert_eq!(slots(&c, "t_{1}"), ["t_{1}", "t"]);
}

/// The text of a reader can have the other spelling of a label. In a file the
/// two spellings can also be two objects.
#[test]
fn the_text_of_a_reader_follows_the_line_that_makes_room() {
    for (number, before, after) in [
        ("n = 8", "R = {t_{5}, (n, 0)}", "R = {t_{1}, (n, 0)}"),
        (
            "t_{5} = 8",
            "R = {t_5, (t_{5}, 0)}",
            "R = {t_{1}, (t_{5}, 0)}",
        ),
    ] {
        let lines = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nt_5 = Tangent(P, c)\n";
        let mut c = load(lines).unwrap();
        c.with_explicit_labels(|c| exec(c, number)).unwrap();
        exec(&mut c, before).unwrap();
        let reader = c.id("R").unwrap();
        c.retain_file_definition(reader, before);
        place(&mut c, "P", 2.0, 0.0);
        assert_eq!(slots(&c, "t_5"), ["t_{1}", "t_5"], "{before}");
        assert_eq!(c.file_definition(reader), Some(after));
    }
}

/// One wrong name refuses the whole list before `v` makes room for a line.
#[test]
fn a_refused_list_of_names_moves_no_object() {
    let mut c = load(&format!("{CIRCLES}v = 5\n")).unwrap();
    let names = |c: &Construction| c.ids().map(|id| c.label(id).to_owned()).collect::<Vec<_>>();
    let before = names(&c);
    let error = exec(&mut c, "{t, ~\"v\", \"bad name\", s} = Tangent(c, d)").unwrap_err();
    assert_eq!(error, "`bad name` is not a valid object name");
    assert_eq!(names(&c), before);
}

/// A string names no object: its words are passed once, however many there are.
#[test]
fn a_rename_passes_a_long_string_once() {
    let words = "A ".repeat(100_000);
    let line = format!(r#"L = Sequence(If("{words}" == "", k, A), k, 1, 1)"#);
    let only_in_the_string = line.replace("k, A)", "k, 0)");
    let captured = |line: &str| Bound::new(line).captures(&renaming("A", "k")).is_some();
    assert!(captured(&line));
    assert!(!captured(&only_in_the_string));
}
