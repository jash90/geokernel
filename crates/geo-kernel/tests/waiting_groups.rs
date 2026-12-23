//! Commands with a fixed number of outputs of which some are not defined
//! when the command runs: which label each output has or waits for.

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
    // The list of a journal line says the same.
    for (line, inner) in [
        ("{t_{1}, t, , }", ["t_{3}", "t"]),
        ("{t_{1}, w, , }", ["t_{2}", "t_{3}"]),
    ] {
        let mut c = load(&format!("{CIRCLES}{line} = Tangent(c, d)\n")).unwrap();
        place(&mut c, "B", 6.0, 0.0);
        assert_eq!(slots(&c, "t_{1}")[2..], inner, "{line}");
    }
    // A cell stays with its one output, and points label the first at once.
    let circle = "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\n";
    let mut c = load(&format!("{circle}A1 = Tangent(P, c)\n")).unwrap();
    place(&mut c, "P", 2.0, 0.0);
    assert_eq!(slots(&c, "A1"), ["A1", ""]);
}
