//! Commands of lines that have never had a defined one: the first output has
//! its label, but the document does not list the command.

use geo_kernel::kernel::output_labels::LateLabel;
use geo_kernel::script::{exec, load};
use geo_kernel::Construction;

const CIRCLE: &str = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\n";
/// `h` is not defined.
const LINES: &str = "A = (0, 0)\nB = (1, 0)\nC = (0, 2)\nD = (0, 2)\n\
                     g = Line(A, B)\nh = Line(C, D)\n";

fn slots(c: &Construction, label: &str) -> Vec<String> {
    let slots = c.output_slots(c.id(label).unwrap()).unwrap();
    let name = |id| Some(c.label(id)).filter(|label| !label.starts_with('\0'));
    let label = |id| name(id).unwrap_or_default().to_owned();
    slots.into_iter().map(label).collect()
}

fn place(c: &mut Construction, label: &str, x: f64, y: f64) {
    c.move_point(c.id(label).unwrap(), x, y).unwrap();
}

/// Runs lines of the program, which can have all names in quotes.
fn run(c: &mut Construction, lines: &str) {
    for line in lines.lines() {
        c.with_unseen_names(true, |c| exec(c, line))
            .unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

fn made(lines: &str) -> Construction {
    let mut c = Construction::new();
    run(&mut c, lines);
    c
}

/// The lines of a journal, before the outputs are released.
fn replayed(lines: &str) -> Construction {
    let mut c = Construction::new();
    c.hold_outputs();
    run(&mut c, lines);
    c
}

fn waits(c: &Construction, label: &str) -> bool {
    c.awaits_first_label(c.id(label).unwrap())
}

#[test]
fn a_command_waits_for_its_first_defined_line() {
    for line in ["t = Bisector(g, h)", r#"{"t", "t"} = Bisector(g, h)"#] {
        let line = line.replace("Bisector", "AngularBisector");
        // With parallel lines only the first bisector is defined.
        for (at, names) in [((1.0, 3.0), ["t_{1}", "t"]), ((1.0, 2.0), ["t", ""])] {
            let mut c = made(&format!("{LINES}{line}"));
            let owner = c.id("t").unwrap();
            assert!(waits(&c, "t"), "{line}");
            place(&mut c, "B", 2.0, 0.0);
            assert!(waits(&c, "t"), "{line}");
            assert_eq!(slots(&c, "t"), ["t", ""], "{line}");
            place(&mut c, "D", at.0, at.1);
            assert_eq!(slots(&c, "t"), names, "{line}");
            assert_eq!(c.take_output_label_changes().shown, [owner], "{line}");
            // From now on it is listed, also without a defined line.
            place(&mut c, "D", 0.0, 2.0);
            assert!(!c.awaits_first_label(owner), "{line}");
            assert_eq!(c.take_output_label_changes().shown, [], "{line}");
        }
    }
    // The names without a line of their own.
    let mut c = made(&format!("{CIRCLE}{{\"f\", \"\"}} = Tangent(P, c)"));
    assert!(waits(&c, "f"));
    place(&mut c, "P", 2.0, 0.0);
    assert_eq!(slots(&c, "f"), ["f", "g"]);
    // The names are in quotes, but the lines are defined.
    let lines = CIRCLE.replace("0.5", "2");
    let c = made(&format!("{lines}{{\"t\", \"t\"}} = Tangent(P, c)"));
    assert_eq!(slots(&c, "t"), ["t_{1}", "t"]);
    assert!(!waits(&c, "t_{1}"));
    // One line is defined, or a name is not in quotes: the command is listed.
    for (x, line) in [
        ("1", "t = Tangent(P, c)"),
        ("0.5", r#"{t, "t"} = Tangent(P, c)"#),
    ] {
        let lines = CIRCLE.replace("0.5", x);
        let c = made(&format!("{lines}{line}"));
        assert!(!waits(&c, "t"), "{line}");
    }
    // The first output has the name.
    for list in [r#"{"", "t"}"#, r#"{"", ""}"#] {
        let mut c = made(CIRCLE);
        let before = c.len();
        let line = format!("{list} = Tangent(P, c)");
        let result = c.with_unseen_names(true, |c| exec(c, &line));
        assert!(result.is_err(), "{line}");
        assert_eq!(c.len(), before, "{line}");
    }
}

/// A plain line of a journal or a text is about a command that is listed.
#[test]
fn the_lines_of_a_journal_say_which_command_waits() {
    let mut c = replayed(&format!("{CIRCLE}t = Tangent(P, c)\n"));
    assert!(!waits(&c, "t"));
    c.release_outputs();
    assert!(!waits(&c, "t"));

    // What the lines define in between decides nothing.
    let lines = format!("{CIRCLE}{{\"t\", \"t\"}} = Tangent(P, c)\n");
    let mut c = replayed(&lines);
    place(&mut c, "P", 2.0, 0.0);
    place(&mut c, "P", 0.5, 0.0);
    c.release_outputs();
    assert!(waits(&c, "t"));
    assert_eq!(slots(&c, "t"), ["t", ""]);
    let mut c = replayed(&lines);
    place(&mut c, "P", 2.0, 0.0);
    c.release_outputs();
    assert!(!waits(&c, "t_{1}"));
    assert_eq!(slots(&c, "t"), ["t_{1}", "t"]);
}

#[test]
fn a_line_that_is_read_is_listed() {
    let mut c = load(&format!("{CIRCLE}t = Tangent(P, c)\n")).unwrap();
    let owner = c.id("t").unwrap();
    c.show_read_outputs();
    assert!(waits(&c, "t"));
    let before = c.checkpoint();
    exec(&mut c, "p = PerpendicularLine(A, t)").unwrap();
    assert!(!waits(&c, "t"));
    c.rollback(before).unwrap();
    assert!(waits(&c, "t"));
    // It stays so without what read it.
    exec(&mut c, "p = PerpendicularLine(A, t)").unwrap();
    c.show_read_outputs();
    assert_eq!(c.take_output_label_changes().shown, [owner]);
    assert_eq!(c.awaited_label(owner), None);
}

#[test]
fn a_command_that_goes_again_waits_for_nothing() {
    let mut c = load(CIRCLE).unwrap();
    let before = c.checkpoint();
    exec(&mut c, "t = Tangent(P, c)").unwrap();
    c.rollback(before).unwrap();
    assert_eq!(c.unlabelled_outputs().count(), 0);
    // An empty name in a file is a default one, but the first has its label.
    exec(&mut c, "t = Tangent(P, c)").unwrap();
    let owner = c.id("t").unwrap();
    c.restore_empty_output_labels();
    assert_eq!(c.awaited_label(owner), Some(&LateLabel::Unseen));
    let other = c.output_slots(owner).unwrap()[1];
    assert_eq!(c.awaited_label(other), Some(&LateLabel::Default));
}

/// Points, a single line and the cells of a table stay as they are.
#[test]
fn other_outputs_are_listed_at_once() {
    let lines = "c: x^2 + y^2 = -4\nu = Focus(c)\nl = Line((0, 0), (0, 0))\n";
    let c = load(&format!("{CIRCLE}E1 = Tangent(P, c)\n")).unwrap();
    assert!(!waits(&c, "E1"));
    let c = load(lines).unwrap();
    assert!(!waits(&c, "u") && !waits(&c, "l"));
}
