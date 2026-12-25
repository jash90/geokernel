//! A command of lines that is typed while none of its lines is defined:
//! nothing is listed until an update defines one, and a document that is made
//! again before that has the command no longer.

use super::bare_group_tests::RUNS;
use super::keys::{KeyModifiers, MoveKey};
use super::late_reader_tests::{assert_same, content, run, state, value, without, Do};
use super::late_tests::{assert_replays, documents, labels, opened, set, typed};
use super::undo_after_drag_tests::{play, Step, Z};
use super::waiting_group_tests::{assert_defined, place, reopen, slots};
use super::Workbench;
use crate::properties::Field;
use crate::protocol::ProtocolRows;
use crate::view::Camera;
use geo_kernel::Value;
use Step::{Redo, Undo};

/// `P` is inside the circle.
const INSIDE: &str = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\nZ = (9, 9)\nt = Tangent(P, c)";
const INPUTS: [&str; 4] = ["A", "P", "Z", "c"];
const LISTED: [&str; 6] = ["A", "P", "Z", "c", "t", "t_{1}"];
type Way = (&'static str, fn(&mut Workbench));

/// What the document, its algebra list and its protocol list.
pub(super) fn listed(wb: &mut Workbench) -> Vec<String> {
    let all = labels(wb);
    let rows: Vec<_> = wb.rows().iter().map(|row| row.id).collect();
    let mut protocol = ProtocolRows::default();
    let steps: Vec<_> = protocol.refresh(wb).iter().map(|row| row.id).collect();
    for (what, ids) in [("rows", rows), ("protocol", steps)] {
        let name = |id| wb.construction().label(id).to_owned();
        let mut names: Vec<_> = ids.into_iter().map(name).collect();
        names.sort();
        assert_eq!(names, all, "{what}");
    }
    all
}

/// The point goes out and in again: from then on both lines are listed.
fn assert_waits(wb: &mut Workbench, what: &str) {
    let before = listed(wb);
    place(wb, "P", 2.0, 0.0);
    assert_eq!(slots(wb, "t"), ["t_{1}", "t"], "{what}");
    assert_defined(wb, &["t_{1}", "t"]);
    assert_replays(wb, what);
    place(wb, "P", 0.5, 0.0);
    let mut both = before.clone();
    both.extend(["t".to_owned(), "t_{1}".to_owned()]);
    both.sort();
    assert_eq!(listed(wb), both, "{what}");
    assert!(wb.undo() && wb.undo(), "{what}: {:?}", wb.notice);
}

#[test]
fn a_command_is_listed_from_its_first_defined_line() {
    let mut wb = opened(INSIDE);
    assert_eq!(listed(&mut wb), INPUTS);
    assert_replays(&wb, "typed");
    place(&mut wb, "P", 0.2, 0.0);
    assert_eq!(listed(&mut wb), INPUTS);
    place(&mut wb, "P", 2.0, 0.0);
    assert_eq!(listed(&mut wb), LISTED);
    assert_eq!(slots(&wb, "t"), ["t_{1}", "t"]);
    assert_eq!(wb.definition("t"), Some("Tangent(P, c)"));
    assert_defined(&wb, &["t_{1}", "t"]);
    assert_replays(&wb, "outside");
    // From here on the lines are objects of the document, also undefined.
    place(&mut wb, "P", 0.5, 0.0);
    assert_eq!(listed(&mut wb), LISTED);
    assert_replays(&wb, "inside again");
    wb.run_line("u = 1").unwrap();
    assert!(wb.undo());
    assert_eq!(listed(&mut wb), LISTED);
    assert_eq!(listed(&mut reopen(&wb)), LISTED);
    let mut read = Workbench::default();
    read.restore_text(&wb.snapshot_text()).unwrap();
    assert_eq!(listed(&mut read), LISTED);
}

/// A point of the circle has both tangents, which are one line then.
#[test]
fn a_point_that_moves_onto_the_circle_lists_both_lines() {
    let mut wb = opened(INSIDE);
    place(&mut wb, "P", 1.0, 0.0);
    assert_eq!(listed(&mut wb), LISTED);
    assert_eq!(slots(&wb, "t"), ["t_{1}", "t"]);
    assert_replays(&wb, "on the circle");
    place(&mut wb, "P", 0.5, 0.0);
    assert_eq!(listed(&mut wb), LISTED);
    assert_replays(&wb, "inside again");
    assert!(wb.undo() && wb.undo());
    assert_eq!(listed(&mut wb), INPUTS);
}

/// Parallel lines have one bisector.
#[test]
fn a_command_with_one_defined_line_stays_listed() {
    let start = "D = (1, 3)\ng: y = 0\nh = Line((0, 2), D)\nD = (0, 2)\nt = AngularBisector(g, h)";
    let (none, one) = (["D", "g", "h"], ["D", "g", "h", "t"]);
    let mut wb = opened(start);
    assert_eq!(listed(&mut wb), none);
    place(&mut wb, "D", 1.0, 2.0);
    assert_eq!(listed(&mut wb), one);
    assert_defined(&wb, &["t"]);
    assert_replays(&wb, "parallel");
    place(&mut wb, "D", 0.0, 2.0);
    assert_eq!(listed(&mut wb), one);
    assert_replays(&wb, "undefined again");
    assert_eq!(listed(&mut reopen(&wb)), one);
    place(&mut wb, "D", 1.0, 3.0);
    assert_eq!(listed(&mut wb), ["D", "g", "h", "t", "t_{1}"]);
    assert_replays(&wb, "both lines");
    for names in [&one[..], &one, &none] {
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), names);
    }
}

/// Every line then gets a default name.
#[test]
fn a_command_without_a_name_waits_too() {
    let mut wb = opened(INSIDE.rsplit_once('\n').unwrap().0);
    wb.run_line("Tangent(P, c)").unwrap();
    assert_eq!(listed(&mut wb), INPUTS);
    assert_replays(&wb, "without a name");
    place(&mut wb, "P", 2.0, 0.0);
    assert_eq!(slots(&wb, "f"), ["f", "g"]);
    assert_defined(&wb, &["f", "g"]);
    assert_replays(&wb, "without a name, outside");
    place(&mut wb, "P", 0.5, 0.0);
    assert_eq!(listed(&mut wb), ["A", "P", "Z", "c", "f", "g"]);
    assert!(wb.undo() && wb.undo());
    assert_eq!(listed(&mut wb), INPUTS);
}

#[test]
fn a_drag_out_and_in_again_lists_both_lines() {
    let mut wb = opened(INSIDE);
    let point = wb.construction().id("P").unwrap();
    wb.begin_drag(Some(point));
    for x in [0.9, 1.5, 2.0, 0.7] {
        assert!(wb.drag_point(point, x, 0.0));
    }
    wb.end_drag(Some(point), true);
    assert_eq!(slots(&wb, "t"), ["t_{1}", "t"]);
    // The undo of a drag only puts the point back.
    let steps: [Way; 3] = [
        ("dragged", |_| ()),
        ("undone", |wb| assert!(wb.undo())),
        ("redone", |wb| assert!(wb.redo())),
    ];
    for (what, step) in steps {
        step(&mut wb);
        assert_eq!(listed(&mut wb), LISTED, "{what}");
        assert_replays(&wb, what);
        assert_eq!(listed(&mut reopen(&wb)), LISTED, "{what}");
    }
}

/// The documents recorded from the reference after these steps: the points
/// with their places and the lines, an undefined one with `?`.
#[test]
fn the_undo_of_a_drag_keeps_the_command_and_the_undo_of_a_state_loses_it() {
    const OUT: Step = Step::Point("P", 3.0, 1.0);
    const IN: Step = Step::Point("P", 0.5, 0.0);
    const OTHER: Step = Step::Point("B", 5.0, 2.0);
    let inside = "B(4, 3) P(0.5, 0) c";
    let outside = "B(4, 3) P(3, 1) c";
    let undefined = "B(4, 3) P(0.5, 0) c t? t_{1}?";
    let defined = "B(4, 3) P(3, 1) c t t_{1}";
    let other = "B(5, 2) P(3, 1) c t t_{1}";
    let undefined_and_z = "B(4, 3) P(0.5, 0) Z(-4, 3) c t? t_{1}?";
    let defined_and_z = "B(4, 3) P(3, 1) Z(-4, 3) c t t_{1}";
    let recorded: [(&[Step], &str); 24] = [
        (&[], inside),
        (&[Undo], inside),
        (&[Undo, Redo], inside),
        (&[Undo, Redo, OUT], outside),
        (&[OUT], defined),
        (&[OUT, Undo], undefined),
        (&[OUT, Undo, Redo], defined),
        (&[OUT, Undo, Undo], inside),
        (&[OUT, Undo, OUT], defined),
        (&[OUT, Undo, Z], undefined_and_z),
        (&[OUT, Z, Undo], inside),
        (&[OUT, Z, Undo, Redo], defined_and_z),
        (&[OUT, Z, Undo, Undo], inside),
        (&[OUT, Z, Undo, Undo, Redo], outside),
        (&[OUT, IN], undefined),
        (&[OUT, IN, Undo], defined),
        (&[OUT, IN, Undo, Undo], undefined),
        (&[OTHER, Undo, OUT], defined),
        (&[OTHER, OUT], other),
        (&[OTHER, Undo, Redo, OUT], other),
        (&[Z, Undo, OUT], outside),
        (&[Z, OUT], defined_and_z),
        (&[Z, OUT, Undo], undefined_and_z),
        (&[Z, OUT, Undo, Undo], inside),
    ];
    let mut wrong = Vec::new();
    for (at, (steps, expected)) in recorded.into_iter().enumerate() {
        for window in [false, true] {
            let mut wb = opened("c = Circle((0, 0), 2)\nP = (0.5, 0)\nB = (4, 3)");
            wb.run_line("t = Tangent(P, c)").unwrap();
            for step in steps {
                play(&mut wb, step, 5, window);
            }
            let object = |label: String| match value(&wb, &label) {
                Value::Point { x, y } => format!("{label}({x}, {y})"),
                value if value.is_defined() => label,
                _ => format!("{label}?"),
            };
            let shown: Vec<_> = labels(&wb).into_iter().map(object).collect();
            if shown.join(" ") != expected {
                wrong.push((at, window, shown, expected));
            }
            assert_replays(&wb, &format!("{at}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Also when the place is the text that somebody typed.
#[test]
fn the_undo_of_another_drag_keeps_a_command_that_is_not_listed() {
    let start = "r = Slider(1, 3, 0.1)\nr = 1\nA = (1/10, 0)\nP = (1/2, 0)\n\
                 c = Circle(A, r)\nZ = (9, 9)\nt = Tangent(P, c)";
    let drags = [
        Step::Point("P", 0.4, 0.2),
        Step::Point("A", 0.2, 0.1),
        Step::Point("Z", 8.0, 8.0),
        Step::Number("r", 1.5),
        Step::Body("c", 0.1, 0.1),
    ];
    for (at, drag) in drags.iter().enumerate() {
        for steps in [&[Undo][..], &[Undo, Redo], &[Undo, Redo, Undo]] {
            let mut wb = opened(start);
            let before = listed(&mut wb);
            play(&mut wb, drag, 5, false);
            for step in steps {
                play(&mut wb, step, 1, false);
            }
            let what = format!("drag {at}, {} steps", steps.len());
            assert_eq!(listed(&mut wb), before, "{what}");
            assert_replays(&wb, &what);
            assert_waits(&mut wb, &what);
        }
    }
}

/// Whatever makes the document again as a file does has no such command.
#[test]
fn a_command_that_is_not_listed_is_lost_when_the_document_is_made_again() {
    let ways: [Way; 5] = [
        ("undo", |wb| {
            wb.run_line("u = 1").unwrap();
            assert!(wb.undo());
        }),
        ("undo of a move with the keys", |wb| {
            let (point, keys) = (["A".to_owned()], KeyModifiers::default());
            assert!(wb
                .press_move_key(&point, MoveKey::Right, keys, None)
                .is_some());
            assert!(wb.undo());
        }),
        ("redo", |wb| assert!(wb.undo() && wb.redo())),
        ("reopened", |wb| *wb = reopen(wb)),
        ("snapshot", |wb| {
            let text = wb.snapshot_text();
            wb.restore_text(&text).unwrap();
        }),
    ];
    for (what, make_again) in ways {
        let mut wb = opened(INSIDE);
        make_again(&mut wb);
        assert_eq!(listed(&mut wb), INPUTS, "{what}");
        assert_eq!(wb.construction().id("t"), None, "{what}");
        assert_replays(&wb, what);
        place(&mut wb, "P", 2.0, 0.0);
        assert_eq!(listed(&mut wb), INPUTS, "{what}");
        // The name is free again.
        wb.run_line("t = 5").unwrap();
        assert_eq!(listed(&mut wb), ["A", "P", "Z", "c", "t"], "{what}");
    }
}

/// Edits rebuild the document too, and keep the command.
#[test]
fn an_edit_keeps_a_command_that_is_not_listed() {
    let edits: [Way; 7] = [
        ("nothing", |_| ()),
        ("a new object", |wb| wb.run_line("u = 1").unwrap()),
        ("the circle again", |wb| {
            wb.run_line("c = Circle(A, 1.2)").unwrap()
        }),
        ("the center again", |wb| {
            wb.run_line("A = (0.1, 0)").unwrap()
        }),
        ("an unrelated object deleted", |wb| {
            let id = wb.construction().id("Z").unwrap();
            assert!(wb.delete(id));
        }),
        ("an unrelated object renamed", |wb| {
            wb.rename_object("Z", "Y").unwrap()
        }),
        ("an input renamed", |wb| {
            wb.rename_object("c", "d").unwrap();
            wb.rename_object("A", "O").unwrap();
        }),
    ];
    for (what, edit) in edits {
        let mut wb = opened(INSIDE);
        edit(&mut wb);
        let names = labels(&wb);
        assert!(!names.contains(&"t".to_owned()), "{what}: {names:?}");
        assert_replays(&wb, what);
        assert_waits(&mut wb, what);
        assert_eq!(listed(&mut wb), names, "{what}");
    }
}

#[test]
fn a_command_that_is_not_listed_goes_with_its_input() {
    for label in ["P", "c", "A"] {
        let mut wb = opened(INSIDE);
        let id = wb.construction().id(label).unwrap();
        assert!(wb.delete(id), "{label}: {:?}", wb.notice);
        assert_eq!(wb.construction().id("t"), None, "{label}");
        assert_replays(&wb, label);
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), INPUTS, "{label}");
        place(&mut wb, "P", 2.0, 0.0);
        assert_eq!(listed(&mut wb), INPUTS, "{label}");
    }
}

/// GeoGebra builds the construction again from its file when an object that
/// others read gets a new definition, unless only constants in it change.
#[test]
fn a_new_definition_of_an_object_that_is_read_loses_the_command() {
    let start = INSIDE
        .replace("c = ", "B = (3, 3)\nc = ")
        .replace("Z = ", "C = (4, 4)\nl = Line(B, C)\nZ = ");
    let lines = [
        ("C = B + (1, 0)", false),
        ("C = Midpoint(A, B)", false),
        // Only the command reads the point.
        ("P = A + (0.5, 0)", false),
        ("c = Circle(B, 1)", false),
        ("C = (5, 5)", true),
        ("c = Circle(A, 1.2)", true),
        // No object reads the line.
        ("l = Line(A, B)", true),
    ];
    for (line, kept) in lines {
        let mut wb = opened(&start);
        wb.run_line(line).unwrap();
        let inputs = ["A", "B", "C", "P", "Z", "c", "l"];
        assert_eq!(listed(&mut wb), inputs, "{line}");
        assert_eq!(wb.construction().id("t").is_some(), kept, "{line}");
        assert_replays(&wb, line);
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), inputs, "{line}");
        assert_eq!(wb.construction().id("t"), None, "{line}");
        assert!(wb.redo());
        assert_eq!(listed(&mut wb), inputs, "{line}");
        assert_eq!(wb.construction().id("t"), None, "{line}");
        assert_replays(&wb, line);
    }
}

/// Another constant is no new definition there: a free object takes the value
/// of one of its class, and so do the arguments of a command.
#[test]
fn another_constant_keeps_the_command() {
    let function = "r = 2\nf(x) = x^2\ny1 = f(2)";
    let number = "r = 2\nk = r + 1";
    let circle = "B = (3, 3)\nd = Circle(B, 1)\nX = Point(d)";
    let cases = [
        (function, "f(x) = x^3", true),
        (function, "f(x) = If(x > 0, x)", true),
        // The variable, not the number.
        (function, "f(r) = r^3", true),
        (function, "f(x) = 3", true),
        (function, "f = 3", false),
        (function, "f(x) = x + r", false),
        (function, "f(x) = Derivative(x^3)", false),
        (number, "r = 2 + 3", true),
        (number, "r = 1 / 0", true),
        (number, "r = random()", false),
        (number, "r = If(1 < 2, 3, 4)", false),
        (number, "r = (1, 1)", false),
        ("s = Slider(1, 5)\nk = s + 1", "s = 2", true),
        ("α = 30°\nβ = 2 α", "α = 2", true),
        ("g: y = 0\nX = Point(g)", "g: x^2 + y^2 = 4", false),
        ("e: x^2 + y^2 = 4\nX = Point(e)", "e: y = x^2", true),
        ("C = (4, 4)\nn = x(C)", "C = (1, 1) + (2, 3)", true),
        (circle, "d = Circle(B, sqrt(2))", true),
        (circle, "d = Circle(B, 1 / 0)", true),
        (circle, "d = Circle(B, 30°)", false),
        (circle, "d = Circle(B, (3, 5))", false),
        ("n = Mean({1, 2, 3})\nk = n + 1", "n = Mean({1, 2})", true),
        (
            "q = Sequence(k^2, k, 1, 3)\nn = Length(q)",
            "q = Sequence(k^2, k, 1, 4)",
            false,
        ),
    ];
    for (script, line, kept) in cases {
        let mut wb = opened(&INSIDE.replace("Z = ", &format!("{script}\nZ = ")));
        wb.run_line(line).unwrap();
        assert_eq!(wb.construction().id("t").is_some(), kept, "{line}");
        assert_replays(&wb, line);
        place(&mut wb, "P", 2.0, 0.0);
        let lines = labels(&wb)
            .iter()
            .filter(|label| label.starts_with('t'))
            .count();
        assert_eq!(lines, if kept { 2 } else { 0 }, "{line}");
        assert_replays(&wb, line);
    }
}

/// `Construction.replace` only updates an object whose new definition prints as
/// the one it has.
#[test]
fn the_same_definition_in_another_notation_keeps_the_command() {
    let start = INSIDE.replace(
        "t = ",
        "r = 2\nk = 2 r\nn = k + 1\nM = Midpoint(A, Z)\nN = M + (1, 0)\n\
         f(x) = 2 r x\nF = (1, f(1))\ng: y = 2 r x\nh = PerpendicularLine(A, g)\n\
         d = Circle(A, 2 r)\nD = Center(d)\n\
         e: x^2 + y^2 = r^2\nE = Center(e)\nb = r == 2\nB = If(b, A, Z)\nt = ",
    );
    for (line, kept) in [
        ("k=2r", true),
        ("k = 2 * r", true),
        ("k = r * 2", false),
        ("M = Midpoint[A,Z]", true),
        ("M = Midpoint(Z, A)", false),
        ("f(x) = 2 * r * x", true),
        ("f(x) = r * 2 * x", false),
        ("g: y=2r*x", true),
        ("d = Circle(A, 2 * r)", true),
        ("d = Circle(A, 2 (r))", true),
        ("d = Circle(A, r + r)", false),
        ("e: x²+y² = r²", true),
        ("k = 2 (r)", true),
        ("f(x) = (2 r) x", true),
        ("f(x) = 2 (r + x)", false),
        ("g: y = (2 r) x", true),
        ("g: y = 2 (r + x)", false),
        ("b = (r) == 2", true),
        ("b = 2 == r", false),
    ] {
        let mut wb = opened(&start);
        wb.run_line(line).unwrap();
        assert_eq!(wb.construction().id("t").is_some(), kept, "{line}");
        assert_replays(&wb, line);
        if kept {
            assert_waits(&mut wb, line);
        }
    }
}

/// What the new definition reads is listed from then on, so it stays.
#[test]
fn a_new_definition_that_reads_the_command_keeps_it() {
    let start = format!("{INSIDE}\nl = Line(A, Z)\nm: x + y = 1\nD = Point(l)\nE = Point(m)");
    for line in ["l = PerpendicularLine(A, t)", "m: Slope(t) x + y = 1"] {
        let mut wb = opened(&start);
        wb.run_line(line).unwrap();
        let all = ["A", "D", "E", "P", "Z", "c", "l", "m", "t"];
        assert_eq!(listed(&mut wb), all, "{line}");
        assert_replays(&wb, line);
        assert_eq!(listed(&mut reopen(&wb)), all, "{line}");
        wb.run_line("u = 1").unwrap();
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), all, "{line}");
    }
}

/// `Construction.replace` again: a point that something reads.
#[test]
fn a_point_that_goes_into_another_one_loses_the_command_when_it_is_read() {
    let start = INSIDE.replace("Z = ", "B = (3, 3)\nC = B + (1, 0)\nQ = (0, 0.3)\nZ = ");
    let all = ["A", "B", "C", "P", "Q", "Z", "c"];
    for (from, into, kept) in [("Z", "Q", true), ("B", "Q", false), ("P", "Q", false)] {
        let mut wb = opened(&start);
        let id = |label| wb.construction().id(label).unwrap();
        let (from_id, into_id) = (id(from), id(into));
        assert!(wb.merge_point(from_id, into_id), "{from}: {:?}", wb.notice);
        let rest: Vec<_> = all.into_iter().filter(|&label| label != from).collect();
        assert_eq!(listed(&mut wb), rest, "{from}");
        assert_eq!(wb.construction().id("t").is_some(), kept, "{from}");
        assert_replays(&wb, from);
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), all, "{from}");
        assert_eq!(wb.construction().id("t"), None, "{from}");
    }
}

/// A script finds the command by its name. Only its first line has it.
#[test]
fn a_command_that_is_not_listed_can_be_renamed_and_styled() {
    let mut wb = opened(INSIDE);
    wb.set_scripts_allowed(true);
    wb.run_command("SetColor(t, \"Red\")").unwrap();
    wb.rename_object("t", "s").unwrap();
    assert_eq!(listed(&mut wb), INPUTS);
    assert_replays(&wb, "renamed");
    assert_eq!(listed(&mut reopen(&wb)), INPUTS);
    place(&mut wb, "P", 2.0, 0.0);
    assert_eq!(slots(&wb, "s"), ["s", "t"]);
    let c = wb.construction();
    let color = c.drawing_style(c.id("s").unwrap()).color;
    assert_eq!(color, Some([255, 0, 0]));
    assert_replays(&wb, "renamed, outside");
    assert!(wb.undo());
    assert_eq!(listed(&mut wb), INPUTS);
    assert_eq!(wb.construction().id("s"), None);
    assert_replays(&wb, "undone");
}

/// What a script set for the command goes with it, also what the text of the
/// document has after its lines.
#[test]
fn the_styles_of_a_command_that_is_not_listed_are_not_saved() {
    for set in [
        "SetColor(t, \"Red\")",
        "SetLayer(t, 3)",
        "SetCaption(t, \"line\")",
        "SetTrace(t, true)",
        "SetVisibleInView(t, 1, false)",
        "SetVisibleInView(t, 2, true)",
        "SetConditionToShowObject(t, x(Z) > 10)",
    ] {
        let mut wb = opened(INSIDE);
        wb.set_scripts_allowed(true);
        wb.run_command(set).unwrap();
        assert_eq!(listed(&mut wb), INPUTS, "{set}");
        let mut read = Workbench::default();
        let rejected = read.restore_text(&wb.snapshot_text()).unwrap();
        assert_eq!(rejected, [], "{set}");
        for (what, wb) in [("snapshot", &mut read), ("reopened", &mut reopen(&wb))] {
            assert_eq!(listed(wb), INPUTS, "{what}: {set}");
            assert_eq!(wb.construction().id("t"), None, "{what}: {set}");
        }
        // A new object of the name starts without them.
        wb.run_line("u = 1").unwrap();
        assert!(wb.undo());
        wb.run_line("t = Line(A, Z)").unwrap();
        let t = wb.construction().id("t").unwrap();
        let style = wb.construction().drawing_style(t);
        assert!(
            wb.is_visible(t) && style.color.is_none() && style.layer == 0,
            "{set}"
        );
        assert_replays(&wb, set);
    }
}

/// The lines are defined in a window of no size, where a replay begins.
#[test]
fn a_command_that_the_window_does_not_define_is_lost_too() {
    let ways: [Way; 2] = [
        ("undo", |wb| {
            place(wb, "Z", 8.0, 8.0);
            assert!(wb.undo());
        }),
        ("snapshot", |wb| {
            let text = wb.snapshot_text();
            wb.restore_text(&text).unwrap();
        }),
    ];
    for (what, make_again) in ways {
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
        assert_eq!(listed(&mut wb), ["A", "P", "W", "Z", "c"], "{what}: typed");
        make_again(&mut wb);
        assert_eq!(listed(&mut wb), ["A", "P", "W", "Z", "c"], "{what}");
        assert_eq!(wb.construction().id("t"), None, "{what}");
    }
}

/// The undo of a step that changed only the view reads a file too.
#[test]
fn the_undo_of_a_view_step_loses_the_command() {
    let mut wb = opened(INSIDE);
    wb.set_camera(Camera::uniform(1.0, 0.0, 50.0));
    wb.record_view_step(Camera::uniform(0.0, 0.0, 50.0));
    assert!(wb.construction().id("t").is_some());
    assert!(wb.undo());
    assert_eq!(wb.construction().id("t"), None);
    assert_eq!(listed(&mut wb), INPUTS);
    assert!(wb.redo());
    place(&mut wb, "P", 2.0, 0.0);
    assert_eq!(listed(&mut wb), INPUTS);
}

/// The name of the command is typed again.
#[test]
fn a_line_with_the_name_replaces_a_command_that_is_not_listed() {
    let one = ["A", "P", "Q", "Z", "c", "t"];
    let start = INSIDE.replace("Z = ", "Q = (0, 0.3)\nZ = ");
    for line in ["t = 5", "t = Line(A, P)"] {
        let mut wb = opened(&start);
        wb.run_line(line).unwrap();
        assert_eq!(listed(&mut wb), one, "{line}");
        assert_replays(&wb, line);
        assert_eq!(listed(&mut reopen(&wb)), one, "{line}");
        wb.run_line("u = 1").unwrap();
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), one, "{line}");
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), ["A", "P", "Q", "Z", "c"], "{line}");
    }
    let mut wb = opened(&start);
    wb.run_line("t = Tangent(Q, c)").unwrap();
    assert_eq!(listed(&mut wb), ["A", "P", "Q", "Z", "c"]);
    assert_replays(&wb, "another command");
    place(&mut wb, "P", 2.0, 0.0);
    assert_eq!(listed(&mut wb), ["A", "P", "Q", "Z", "c"]);
    place(&mut wb, "Q", 0.0, 2.0);
    assert_eq!(slots(&wb, "t"), ["t_{1}", "t"]);
    assert_eq!(wb.definition("t"), Some("Tangent(Q, c)"));
    assert_replays(&wb, "another command, outside");
}

/// `SelectionManager.selectAllDescendants` takes the objects with a label.
#[test]
fn a_command_that_is_not_listed_is_no_descendant_of_its_inputs() {
    let mut wb = opened(INSIDE);
    let descendants = |wb: &Workbench| {
        let c = wb.construction();
        let all = wb.with_descendants(&[c.id("P").unwrap()]);
        all.into_iter()
            .map(|id| c.label(id).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(descendants(&wb), ["P"]);
    place(&mut wb, "P", 2.0, 0.0);
    assert_eq!(descendants(&wb), ["P", "t_{1}", "t"]);
}

/// The command stays when an object reads it, in every way to make the
/// document again.
#[test]
fn a_command_that_is_read_is_listed_and_kept() {
    let kept = ["A", "P", "Z", "c", "p", "t"];
    let mut wb = opened(INSIDE);
    wb.run_line("p = PerpendicularLine(A, t)").unwrap();
    assert_eq!(listed(&mut wb), kept);
    // The same lines, read from a file.
    let same = typed(&format!("{INSIDE}\np = PerpendicularLine(A, t)"));
    assert_same(&content(&wb), &content(&same), "typed");
    assert_replays(&wb, "read");
    let ways: [Way; 4] = [
        ("undo", |wb| {
            wb.run_line("u = 1").unwrap();
            assert!(wb.undo());
        }),
        ("redo", |wb| {
            wb.run_line("u = 1").unwrap();
            assert!(wb.undo() && wb.redo() && wb.undo());
        }),
        ("reopened", |wb| *wb = reopen(wb)),
        ("snapshot", |wb| {
            let text = wb.snapshot_text();
            wb.restore_text(&text).unwrap();
        }),
    ];
    for (what, make_again) in ways {
        make_again(&mut wb);
        assert_eq!(listed(&mut wb), kept, "{what}");
        assert_same(&content(&wb), &content(&same), what);
        assert_replays(&wb, what);
    }
    place(&mut wb, "P", 1.0, 0.0);
    assert_defined(&wb, &["t", "p"]);
}

/// A text that is no definition, such as a dynamic color, makes no child of the
/// command that it names. The document is the same as one that lists the command
/// from the start.
#[test]
fn a_command_that_a_property_names_is_listed_and_kept() {
    use Do::{Edit, Line};
    use Field::*;
    let start = INSIDE.replace(
        "t = ",
        "n = Slider(0, 5)\nw = Slider(0°, 360°)\nv = Vector((1, 2))\nt = ",
    );
    let edits = [
        ("condition", Edit("Z", Condition, "IsDefined(t)")),
        (
            "condition of a script",
            Line("SetConditionToShowObject(Z, IsDefined(t))"),
        ),
        ("color", Edit("Z", DynamicRed, "Slope(t)")),
        (
            "color of a script",
            Line("SetDynamicColor(Z, Slope(t), 0, 0)"),
        ),
        ("end", Edit("n", SliderMax, "If(IsDefined(t), 6, 7)")),
        ("speed", Edit("n", AnimationSpeed, "If(IsDefined(t), 1, 2)")),
        ("step", Edit("w", SliderStep, "If(IsDefined(t), 5°, 10°)")),
        ("typed step", Line("s = Slider(0, 5, Slope(t))")),
        ("typed speed", Line("s = Slider(0, 5, 0.1, Slope(t))")),
        (
            "start point",
            Edit("v", StartPoint, "(If(IsDefined(t), 1, 2), 1)"),
        ),
        ("view", Line("ZoomIn(-5, -5, If(IsDefined(t), 5, 6), 5)")),
    ];
    let shown = |wb: &mut Workbench| {
        let names = listed(wb);
        let texts = [
            ("Z", Condition),
            ("Z", DynamicRed),
            ("n", SliderMax),
            ("n", AnimationSpeed),
            ("w", SliderStep),
            ("v", StartPoint),
        ]
        .map(|(label, field)| wb.property_value(wb.construction().id(label).unwrap(), field));
        let bounds = wb.view_bounds().map(|bounds| bounds.map(str::to_owned));
        (names, texts, bounds)
    };
    let ways: [Way; 4] = [
        ("edited", |_| ()),
        ("undo", |wb| {
            wb.run_line("u = 1").unwrap();
            assert!(wb.undo());
        }),
        ("snapshot", |wb| {
            let text = wb.snapshot_text();
            assert!(wb.restore_text(&text).unwrap().is_empty());
        }),
        ("reopened", |wb| *wb = reopen(wb)),
    ];
    for (edited, edit) in edits {
        for (what, make_again) in ways {
            let what = format!("{edited}, {what}");
            let [mut same, mut wb] = documents(&start);
            for wb in [&mut same, &mut wb] {
                run(wb, std::slice::from_ref(&edit), &what);
                make_again(wb);
                assert_replays(wb, &what);
            }
            assert_eq!(shown(&mut wb), shown(&mut same), "{what}");
            assert_same(&content(&wb), &content(&same), &what);
        }
    }
}

/// It was an object of the document, and it stays one without its reader.
#[test]
fn a_command_that_was_read_stays_listed() {
    let kept = ["A", "P", "Z", "c", "t"];
    let mut wb = opened(INSIDE);
    wb.run_line("p = PerpendicularLine(A, t)").unwrap();
    let reader = wb.construction().id("p").unwrap();
    assert!(wb.delete(reader));
    assert_eq!(listed(&mut wb), kept);
    assert_replays(&wb, "without the reader");
    assert_eq!(listed(&mut reopen(&wb)), kept);
    assert!(wb.undo());
    assert_eq!(listed(&mut wb), ["A", "P", "Z", "c", "p", "t"]);
}

/// `t` was listed and its point was typed again. When an object that the
/// first definition of the point read is deleted, the lines are made with the
/// new point, which defines none of them.
#[test]
fn a_command_that_was_listed_is_never_hidden() {
    let start =
        "A = (0, 0)\nB = (1, 0)\nP = B + (0, 0)\nc = Circle(A, 1)\nZ = (9, 9)\nt = Tangent(P, c)";
    for documents in [typed, opened] {
        let mut wb = documents(start);
        assert_defined(&wb, &["t"]);
        wb.run_line("P = (0.5, 0)").unwrap();
        let all = ["A", "B", "P", "Z", "c", "t"];
        assert_eq!(listed(&mut wb), all);
        let first = wb.construction().id("B").unwrap();
        assert!(wb.delete(first), "{:?}", wb.notice);
        let rest = ["A", "P", "Z", "c", "t"];
        assert_eq!(listed(&mut wb), rest);
        assert_replays(&wb, "deleted");
        assert_eq!(listed(&mut reopen(&wb)), rest);
        wb.run_line("u = 1").unwrap();
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), rest);
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), all);
    }
}

/// A script that is loaded lists the command, as a file does: its lines are
/// taken as those of a saved document.
#[test]
fn a_loaded_command_without_a_defined_line_is_listed() {
    let one = ["A", "P", "Z", "c", "t"];
    let mut wb = typed(INSIDE);
    assert_eq!(listed(&mut wb), one);
    wb.run_line("u = 1").unwrap();
    assert!(wb.undo());
    assert_eq!(listed(&mut wb), one);
    assert_eq!(listed(&mut reopen(&wb)), one);
    assert_replays(&wb, "loaded");
}

/// Only the journal has all names of a command in quotes. From a user it is
/// the error that it always was, and no command waits in the document.
#[test]
fn the_form_of_the_journal_is_an_error_for_a_user() {
    let start = INSIDE.rsplit_once('\n').unwrap().0;
    let unnamed = "no output is given a label";
    let assert_unchanged = |wb: &mut Workbench, what: &str| {
        assert_eq!(listed(wb), INPUTS, "{what}");
        assert_eq!(wb.construction().id("t"), None, "{what}");
        assert_eq!(wb.construction().unlabelled_outputs().count(), 0, "{what}");
    };
    for names in [r#"{"t", "t"}"#, r#"{"t", ""}"#, r#"{~"t", ~"t"}"#] {
        // `Z` is outside the circle.
        for definition in [
            " = Tangent(P, c)",
            ": Tangent(P, c)",
            " = Tangent(Z, c)",
            " = Focus(x^2 = y)",
        ] {
            let line = format!("{names}{definition}");
            let mut wb = opened(start);
            let first = names[1..].split(',').next().unwrap();
            let refused = [
                format!("`{first}` is not a valid object name"),
                unnamed.to_owned(),
            ];
            for (run, refused) in std::iter::zip(RUNS, refused) {
                assert_eq!(run(&mut wb, &line), Err(refused), "{line}");
                assert_unchanged(&mut wb, &line);
            }
            assert_eq!(
                wb.run_lines(std::slice::from_ref(&line)),
                Err(unnamed.to_owned()),
                "{line}"
            );
            assert_unchanged(&mut wb, &line);
            for labels in ["", " # labels: t"] {
                let line = format!("{line}{labels}");
                let error = Workbench::from_script(&format!("{start}\n{line}")).err();
                assert_eq!(error, Some(format!("line 5: {unnamed}")), "{line}");
                let mut read = Workbench::default();
                let text = format!("{}{line}", wb.snapshot_text());
                let rejected = read.restore_text(&text).unwrap();
                let reasons: Vec<_> = rejected.iter().map(|line| &line.reason).collect();
                assert_eq!(reasons, [unnamed], "{line}");
                assert_unchanged(&mut read, &line);
            }
        }
    }
}

/// The commands with a fixed number of lines, each with a step that defines
/// its lines.
#[test]
fn every_command_of_lines_waits_for_its_first_line() {
    type Step = fn(&mut Workbench);
    let conic = "k = 1\nc: x^2 + k y^2 = 4\nZ = (9, 9)";
    let lines = "D = (1, 3)\ng: y = 0\nh = Line((0, 2), D)\nZ = (9, 9)\nD = (0, 2)";
    let circles = "A = (0, 0)\nB = (0.5, 0)\nc = Circle(A, 3)\nd = Circle(B, 1)\nZ = (9, 9)";
    let commands: [(&str, &str, Step, &[&str]); 5] = [
        (
            conic,
            "Asymptote(c)",
            |wb| set(wb, "k", -1.0),
            &["t_{1}", "t"],
        ),
        (
            conic,
            "Directrix(c)",
            |wb| set(wb, "k", -1.0),
            &["t_{1}", "t"],
        ),
        (
            lines,
            "AngularBisector(g, h)",
            |wb| place(wb, "D", 1.0, 3.0),
            &["t_{1}", "t"],
        ),
        (
            circles,
            "Tangent(c, d)",
            |wb| place(wb, "B", 3.5, 0.0),
            &["t_{1}", "t", "", ""],
        ),
        (
            circles,
            "Tangent(c, d)",
            |wb| place(wb, "B", 6.0, 0.0),
            &["t_{1}", "t_{2}", "t_{3}", "t"],
        ),
    ];
    for (start, command, define, names) in commands {
        let mut wb = opened(start);
        let before = labels(&wb);
        wb.run_line(&format!("t = {command}")).unwrap();
        assert_eq!(listed(&mut wb), before, "{command}");
        assert_replays(&wb, command);
        define(&mut wb);
        assert_eq!(slots(&wb, "t"), names, "{command}");
        assert_replays(&wb, command);
        assert!(wb.undo());
        assert_eq!(listed(&mut wb), before, "{command}");
        assert_eq!(wb.construction().id("t"), None, "{command}");
    }
}

/// What the document says of its other objects does not depend on the command.
#[test]
fn a_command_that_is_not_listed_changes_no_other_object() {
    let (mut hidden, mut shown) = (opened(INSIDE), typed(INSIDE));
    let compare = |hidden: &Workbench, shown: &Workbench, what: &str| {
        assert_same(&state(hidden), &without(&state(shown), "t"), what);
        assert_eq!(value(hidden, "s"), value(shown, "s"), "{what}");
    };
    for wb in [&mut hidden, &mut shown] {
        wb.run_line("s = ConstructionStep()").unwrap();
        wb.run_line("Q = P + (1, 0)").unwrap();
    }
    compare(&hidden, &shown, "typed");
    for wb in [&mut hidden, &mut shown] {
        let id = wb.construction().id("Z").unwrap();
        assert!(wb.delete(id));
    }
    compare(&hidden, &shown, "deleted");
}
