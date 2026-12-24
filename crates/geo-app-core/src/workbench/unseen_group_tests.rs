//! A command of lines that is typed while none of its lines is defined:
//! nothing is listed until an update defines one, and a document that is made
//! again before that has the command no longer.

use super::late_reader_tests::{assert_same, content, state, value, without};
use super::late_tests::{assert_replays, labels, opened, typed};
use super::waiting_group_tests::{assert_defined, place, reopen, slots};
use super::Workbench;
use crate::protocol::ProtocolRows;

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

#[test]
fn a_drag_out_and_in_again_lists_both_lines() {
    let mut wb = opened(INSIDE);
    wb.begin_gesture();
    let point = wb.construction().id("P").unwrap();
    for x in [0.9, 1.5, 2.0, 0.7] {
        assert!(wb.drag_point(point, x, 0.0));
    }
    wb.end_gesture();
    assert_eq!(listed(&mut wb), LISTED);
    assert_eq!(slots(&wb, "t"), ["t_{1}", "t"]);
    assert_replays(&wb, "dragged");
    assert_eq!(listed(&mut reopen(&wb)), LISTED);
    assert!(wb.undo());
    assert_eq!(listed(&mut wb), INPUTS);
    assert!(wb.redo());
    assert_eq!(listed(&mut wb), LISTED);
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
