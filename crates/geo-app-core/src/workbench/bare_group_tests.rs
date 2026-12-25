//! Commands with a fixed number of outputs that are typed without a name.

use super::late_reader_tests::{assert_rebuilds_alike, value};
use super::late_tests::{documents, labels, set};
use super::waiting_group_tests::{place, reopen, slots};
use super::Workbench;

const OBJECTS: &str =
    "O = (0, 0)\nP = (5, 0)\nQ = (3, 0)\nk = 2\nr = 3\np: x^2 + k y^2 = 4\nc = Circle(O, r)\n\
                       d = Circle(P, 3)\ng = Line(O, P)\nh = Line(O, (1, 5))\ne: x^2 - y^2 = 4\n\
                       Z = (9, 9)";

/// Every command and the names of its outputs in the order of the algorithm,
/// as GeoGebra gives them (`lateoutputs-latebare`).
const COMMANDS: [(&str, &[&str]); 10] = [
    ("Tangent(P, c)", &["f", "i"]),
    ("Tangent((5, 1), p)", &["f", "i"]),
    ("Tangent(g, c)", &["f", "i"]),
    ("Tangent(c, d)", &["f", "i", "", ""]),
    ("AngularBisector(g, h)", &["f", "i"]),
    ("Asymptote(e)", &["f", "i"]),
    // `AlgoDirectrix` names its second line first.
    ("Directrix(p)", &["i", "f"]),
    ("Focus(p)", &["A", "B"]),
    ("Vertex(p)", &["A", "B", "C", "D"]),
    ("Vertex(e)", &["A", "B", "", ""]),
];

pub(super) type Run = fn(&mut Workbench, &str) -> Result<(), String>;

/// The input bar and a line of a script.
pub(super) const RUNS: [Run; 2] = [Workbench::run_line, |wb, command| {
    wb.set_scripts_allowed(true);
    wb.run_command(command)
}];

#[test]
fn a_command_without_a_name_gives_each_output_a_default_one() {
    for (command, names) in COMMANDS {
        for run in RUNS {
            for mut wb in documents(OBJECTS) {
                let before = labels(&wb);
                run(&mut wb, command).unwrap_or_else(|e| panic!("{command}: {e}"));
                assert_eq!(slots(&wb, names[0]), names, "{command}");
                assert_eq!(slots(&reopen(&wb), names[0]), names, "{command}");
                let after = labels(&wb);
                assert!(wb.undo());
                assert_eq!(labels(&wb), before, "{command}");
                assert!(wb.redo());
                assert_eq!(labels(&wb), after, "{command}");
                assert_rebuilds_alike(&mut wb, command);
            }
        }
    }
}

/// A line that waits for a default name takes none that an object has.
#[test]
fn default_names_with_an_index_do_not_ask_for_the_next_one() {
    let taken = ('a'..='t').map(|name| format!("{name} = 1\n"));
    let taken: String = taken.filter(|line| !line.starts_with(['c', 'd'])).collect();
    for mut wb in documents(&format!(
        "O = (0, 0)\nP = (5, 0)\nc = Circle(O, 3)\nd = Circle(P, 3)\n{taken}g_{{3}} = 7\nZ = (9, 9)"
    )) {
        wb.run_line("Tangent(c, d)").unwrap();
        assert_eq!(slots(&wb, "f_1"), ["f_1", "g_1", "", ""]);
        place(&mut wb, "P", 9.0, 0.0);
        assert_eq!(slots(&wb, "f_1"), ["f_1", "g_1", "h_1", "i_1"]);
        assert_eq!(value(&wb, "g_{3}"), geo_kernel::Value::Number(7.0));
        assert_rebuilds_alike(&mut wb, "apart");
    }
}

/// An output that is not defined yet waits for a default name, a command with
/// one output or with any number of them keeps the name for itself.
#[test]
fn a_command_without_a_name_says_which_output_has_it() {
    for (command, line) in [
        ("Tangent(O, c)", "{\"f\", \"\"} = Tangent(O, c)"),
        ("Tangent((3, 0), c)", "{f, \"\"} = Tangent((3, 0), c)"),
        ("Tangent(Q, c)", "{f, \"\"} = Tangent(Q, c)"),
        ("Vertex(e)", "{A, B, \"\", \"\"} = Vertex(e)"),
        ("Focus(x^2 = y)", "{A, \"\"} = Focus(x^2 = y)"),
        ("MajorAxis(e)", "f = MajorAxis(e)"),
        ("Midpoint(O, P)", "A = Midpoint(O, P)"),
        ("Intersect(g, c)", "A = Intersect(g, c)"),
        ("Polygon(O, P, Z)", "a = Polygon(O, P, Z)"),
    ] {
        for run in RUNS {
            for mut wb in documents(OBJECTS) {
                set(&mut wb, "k", 3.0);
                run(&mut wb, command).unwrap();
                let text = wb.log.to_script();
                assert!(text.contains(line), "{command}: {text}");
            }
        }
    }
}

/// Plays the slider `k` until it is at `value`.
fn play_to(wb: &mut Workbench, at: f64, paused: bool) {
    wb.set_scripts_allowed(true);
    wb.run_command("StartAnimation(k)").unwrap();
    for _ in 0..1000 {
        if value(wb, "k") == geo_kernel::Value::Number(at) {
            wb.set_animation_running(!paused);
            return;
        }
        wb.animate(30.0);
    }
    panic!("k is never {at}");
}

/// The replay that finds the outputs has no frame of the animation: there the
/// slider is at the value where it started.
#[test]
fn a_command_without_a_name_reads_the_frame_of_an_animation() {
    let script = "k = Slider(-1, 1, 0.5)\nk = -1\nc = Circle((0, 0), 1)";
    for (command, names) in [
        ("Focus(x^2 + k y^2 - y = 0)", &["A", ""][..]),
        ("Vertex(x^2 + k y^2 - y = 0)", &["A", "", "", ""]),
        ("Directrix(x^2 + k y^2 - y = 0)", &["f", ""]),
        ("AngularBisector(y = 0, -y = k x + 1)", &["", "f"]),
        (
            "Tangent(c, (x - 4 k - 5)^2 + y^2 = 1)",
            &["f", "g", "h", "i"],
        ),
    ] {
        for paused in [false, true] {
            for mut wb in documents(script) {
                play_to(&mut wb, 0.0, paused);
                wb.run_line(command).unwrap();
                let label = names.iter().find(|name| !name.is_empty()).unwrap();
                assert_eq!(slots(&wb, label), names, "{command}");
                let c = wb.construction();
                let made = c.output_slots(c.id(label).unwrap()).unwrap();
                let defined = made.iter().map(|&id| c.value(id).is_defined());
                let named = names.iter().map(|name| !name.is_empty());
                assert!(defined.eq(named), "{command}");
            }
        }
    }
}

/// From the index 10 on default names have braces, as the index of a command
/// has: what the points without a label wait for does not follow from them.
#[test]
fn a_rename_leaves_what_points_without_a_name_wait_for() {
    let mut taken = String::new();
    for name in 'A'..='Z' {
        taken += &format!("{name} = (0, 0)\n");
        for index in 1..10 {
            taken += &format!("{name}_{{{index}}} = (0, {index})\n");
        }
    }
    for mut wb in documents(&format!("k = -1\nc: x^2 + k y^2 = 4\n{taken}")) {
        wb.run_line("Vertex(c)").unwrap();
        assert_eq!(slots(&wb, "A_{10}"), ["A_{10}", "B_{10}", "", ""]);
        wb.rename_object("A_{10}", "Q_{0}").unwrap();
        set(&mut wb, "k", 1.0);
        let mut late = slots(&wb, "Q_{0}");
        late.sort();
        assert_eq!(late, ["A_{10}", "B_{10}", "C_{10}", "Q_{0}"]);
    }
}
