//! Commands of lines whose outputs are all undefined when the command runs:
//! the first update that defines them labels the others too.

use super::late_reader_tests::Do::*;
use super::late_reader_tests::{assert_rebuilds_alike, assert_same, run, state, value, Do};
use super::late_tests::{assert_replays, documents, labels, set};
use super::waiting_group_tests::{assert_defined, place, reopen, slots};
use super::Workbench;
use crate::properties::Field;

/// The lines before the command, the command and what defines its outputs.
type Group = (&'static str, &'static str, fn(&mut Workbench));

const GROUPS: [Group; 7] = [
    ("P = (0.5, 0)\nc = Circle(A, 1)", "Tangent(P, c)", |wb| {
        place(wb, "P", 2.0, 1.0)
    }),
    ("P = (0.5, 0)\nc: x^2 + 2y^2 = 4", "Tangent(P, c)", |wb| {
        place(wb, "P", 3.0, 1.0)
    }),
    ("k = 1\nc: x^2 + k y^2 = 4", "Asymptote(c)", |wb| {
        set(wb, "k", -1.0)
    }),
    (
        "B = (1, 0)\nC = (0, 2)\nD = (0, 2)\ng = Line(A, B)\nh = Line(C, D)",
        "AngularBisector(g, h)",
        |wb| place(wb, "D", 1.0, 3.0),
    ),
    (
        "B = (0, 0)\nc = Circle(A, 1)\ng = Line(A, B)",
        "Tangent(g, c)",
        |wb| place(wb, "B", 1.0, 2.0),
    ),
    (NESTED, "Tangent(c, d)", |wb| place(wb, "B", 3.5, 0.5)),
    (NESTED, "Tangent(c, d)", |wb| place(wb, "B", 6.0, 0.5)),
];
const NESTED: &str = "B = (0.5, 0)\nc = Circle(A, 3)\nd = Circle(B, 1)";

/// The document with the undefined group `t`.
fn undefined((lines, command, _): Group) -> [Workbench; 2] {
    documents(&format!("A = (0, 0)\n{lines}\nZ = (9, 9)\nt = {command}"))
}

/// The labels that the outputs of `t` have, in the order of the slots.
fn defined_names(wb: &Workbench) -> Vec<String> {
    let mut names = slots(wb, "t");
    names.retain(|name| !name.is_empty());
    names
}

#[test]
fn every_line_of_an_undefined_group_gets_a_label_when_it_is_defined() {
    for group in GROUPS {
        for mut wb in undefined(group) {
            let what = format!("{}, {}", group.0, group.1);
            let all = slots(&wb, "t");
            assert!(all[1..].iter().all(String::is_empty), "{what}: {all:?}");
            group.2(&mut wb);
            let names = defined_names(&wb);
            let expected: &[&str] = match names.len() {
                2 => &["t_{1}", "t"],
                _ => &["t_{1}", "t_{2}", "t_{3}", "t"],
            };
            assert_eq!(names, expected, "{what}");
            assert_defined(&wb, expected);
            let slot = |name: String| {
                if name.is_empty() {
                    "\"t\"".to_owned()
                } else {
                    name
                }
            };
            let written: Vec<_> = slots(&wb, "t").into_iter().map(slot).collect();
            let written = format!("{{{}}} = {}", written.join(", "), group.1);
            assert!(
                wb.snapshot_text().contains(&written),
                "{}",
                wb.snapshot_text()
            );
            assert_eq!(slots(&reopen(&wb), "t"), slots(&wb, "t"), "{what}");
            assert_rebuilds_alike(&mut wb, &what);
        }
    }
}

/// What reads the only name that the undefined group has reads the same
/// output under its new name.
#[test]
fn a_reader_of_an_undefined_group_keeps_its_output() {
    let readers: &[&[Do]] = &[
        &[Line("R = PerpendicularLine(A, t)")],
        &[Cell("E1", "=Slope(t)")],
        &[Cell("E1", "Slope(t) + 1")],
        &[Cell("E1", "t")],
        &[Cell("E1", "=t")],
        &[Cell("E1", "t is a line")],
        &[Line("R = \"at \" + t")],
        &[Line("R = Slope(t)"), Line("R_2 = R + Slope(t)")],
        &[Line("R = {t, A}")],
        &[Line("R = Mirror(A, t)")],
        &[Line("R = Intersect(t, y = 1)")],
        &[Line("R = AngularBisector(t, Line(A, (1, 5)))")],
        &[Line("R(t) = t^2 + 1"), Line("Q = Curve(t, t^2, t, 0, 1)")],
        &[
            Line("R = (1, 1)"),
            Edit("R", Field::Condition, "Slope(t) < 9"),
        ],
        &[Line("R = (1, 1)"), Edit("R", Field::DynamicRed, "Slope(t)")],
        &[
            Line("R = Slider(0, 9)"),
            Edit("R", Field::SliderMax, "Slope(t)"),
        ],
        &[
            Line("R = (1, 1)"),
            Script("R", "SetColor(t, \"red\")"),
            Script("t", "SetColor(R, \"red\")"),
        ],
        &[
            Edit("t", Field::Color, "#123456"),
            Edit("t", Field::Condition, "x(A) < 1"),
        ],
        &[Line("t_{1} = 7"), Line("R = t_{1} + Slope(t)")],
    ];
    let mut failed = Vec::new();
    for group in GROUPS {
        for steps in readers {
            for (at, mut wb) in undefined(group).into_iter().enumerate() {
                let what = format!(
                    "{}, {:?}, {at}",
                    group.1,
                    steps.iter().map(show).collect::<Vec<_>>()
                );
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(&mut wb, steps, &what);
                    let first = wb.construction().id("t").unwrap();
                    let read = readers_of(&wb, first);
                    let color = wb.property_value(first, Field::Color);
                    group.2(&mut wb);
                    let c = wb.construction();
                    assert!(c.label(first).starts_with("t_{"), "{}", c.label(first));
                    assert_ne!(c.id("t"), Some(first));
                    let now = readers_of(&wb, first);
                    assert!(read.iter().all(|label| now.contains(label)), "{what}");
                    assert_eq!(wb.property_value(first, Field::Color), color);
                    assert_rebuilds_alike(&mut wb, &what);
                }));
                if result.is_err() {
                    failed.push(what);
                }
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// `LabelManager.setLabels` gives every line of a command without a name a
/// default one, and one name while none is defined.
#[test]
fn the_lines_of_an_undefined_group_typed_without_a_name_get_default_ones() {
    for (lines, command, define) in GROUPS {
        for mut wb in documents(&format!("A = (0, 0)\n{lines}\nZ = (9, 9)")) {
            wb.run_line(command).unwrap();
            let before = slots(&wb, "f");
            assert_eq!(before[0], "f", "{command}");
            assert!(before[1..].iter().all(String::is_empty), "{command}");
            define(&mut wb);
            let named = slots(&wb, "f");
            let mut defined = named.iter().filter(|name| !name.is_empty());
            let free = ["f", "g", "h", "i", "j"].into_iter();
            let mut free = free.filter(|name| !lines.contains(&format!("{name} =")));
            assert!(defined.clone().count() > 1, "{command}: {named:?}");
            assert!(defined.all(|name| free.next() == Some(name)), "{named:?}");
            assert_rebuilds_alike(&mut wb, command);
            assert_eq!(slots(&reopen(&wb), "f"), named, "{command}");
        }
    }
}

fn show(step: &Do) -> String {
    match step {
        Line(line) => (*line).to_owned(),
        Cell(cell, input) => format!("{cell}: {input}"),
        Edit(label, _, value) => format!("{label} shows {value}"),
        Script(label, text) => format!("{label} runs {text}"),
    }
}

/// The labels of the objects that read `id`, without the outputs beside it.
fn readers_of(wb: &Workbench, id: geo_kernel::Id) -> Vec<String> {
    let c = wb.construction();
    let mut readers = labels(wb);
    readers.retain(|label| c.reads(c.id(label).unwrap()).contains(&id));
    readers
}

#[test]
fn the_lines_of_a_group_that_was_undefined_can_be_edited() {
    for group in GROUPS {
        for mut wb in undefined(group) {
            group.2(&mut wb);
            let before = state(&wb);
            for label in defined_names(&wb) {
                let what = format!("{}: {label}", group.1);
                wb.rename_object(&label, "W")
                    .unwrap_or_else(|e| panic!("{what}: {e}"));
                assert_rebuilds_alike(&mut wb, &what);
                assert!(wb.undo(), "{what}");
                assert_same(&state(&wb), &before, &what);
                let id = wb.construction().id(&label).unwrap();
                assert!(wb.delete(id), "{what}: {:?}", wb.notice);
                assert_replays(&wb, &what);
                assert!(!labels(&wb).iter().any(|label| label.starts_with('t')));
                assert!(wb.undo(), "{what}");
                assert_same(&state(&wb), &before, &what);
            }
        }
    }
}

/// Rename, undo and replacement while no output is defined.
#[test]
fn an_undefined_group_can_be_edited_before_it_is_defined() {
    for group in GROUPS {
        // The undo loses the one that is typed line by line, which is not
        // listed (`unseen_group_tests`).
        for mut wb in undefined(group).into_iter().take(1) {
            let before = state(&wb);
            wb.rename_object("t", "s").unwrap();
            assert_rebuilds_alike(&mut wb, "renamed");
            assert!(wb.undo());
            assert_same(&state(&wb), &before, "undone");
            let z = wb.construction().id("Z").unwrap();
            assert!(wb.delete(z));
            wb.run_line("Z = (8, 8)").unwrap();
            // An undo step does not say what the outputs wait for.
            group.2(&mut wb);
            let named = slots(&wb, "t");
            assert_eq!(named[0], "t", "{}", group.1);
            assert_rebuilds_alike(&mut wb, "defined");
        }
        for mut wb in undefined(group) {
            wb.rename_object("t", "s").unwrap();
            group.2(&mut wb);
            // The others keep the name that they wait for, as in GeoGebra
            // once one of them is defined (`waitinggroups-changed-007`).
            let named = slots(&wb, "s");
            let last = named.iter().rfind(|name| !name.is_empty());
            assert_eq!((&named[0][..], &last.unwrap()[..]), ("s", "t"));
            assert_rebuilds_alike(&mut wb, "renamed and defined");
        }
        for mut wb in undefined(group) {
            wb.run_line("t = 5").unwrap();
            let before = labels(&wb);
            group.2(&mut wb);
            assert_eq!(labels(&wb), before, "{}", group.1);
            assert_eq!(value(&wb, "t"), geo_kernel::Value::Number(5.0));
            assert_rebuilds_alike(&mut wb, "replaced");
        }
    }
}

/// The circles cross first and are apart later, in one drag or in two, with
/// edits in between.
#[test]
fn common_tangents_that_appear_in_two_stages_can_be_edited_at_each() {
    let group = GROUPS[5];
    for edited in [false, true] {
        for mut wb in undefined(group) {
            place(&mut wb, "B", 3.5, 0.0);
            assert_eq!(slots(&wb, "t"), ["t_{1}", "t", "", ""]);
            if edited {
                let z = wb.construction().id("Z").unwrap();
                assert!(wb.delete(z), "{:?}", wb.notice);
                wb.run_line("Z = (8, 8)").unwrap();
            }
            place(&mut wb, "B", 6.0, 0.0);
            // As in GeoGebra (`waitinggroups-common-001`).
            assert_eq!(slots(&wb, "t"), ["t_{1}", "t_{2}", "t_{3}", "t"]);
            assert_rebuilds_alike(&mut wb, "apart");
            place(&mut wb, "B", 0.5, 0.0);
            assert_eq!(slots(&wb, "t"), ["t_{1}", "t_{2}", "t_{3}", "t"]);
            assert_rebuilds_alike(&mut wb, "nested again");
        }
    }
    for mut wb in undefined(group) {
        place(&mut wb, "B", 3.5, 0.0);
        assert_rebuilds_alike(&mut wb, "crossing");
        for (from, to) in [("t", "v"), ("t_{1}", "w")] {
            wb.rename_object(from, to).unwrap();
            assert_rebuilds_alike(&mut wb, to);
        }
        place(&mut wb, "B", 6.0, 0.0);
        assert_eq!(slots(&wb, "v"), ["w", "v", "f", "g"]);
        assert_rebuilds_alike(&mut wb, "renamed, apart");
    }
}

/// Names that a user gives to the outer tangents of circles that cross, and
/// the names of all once the circles are apart (`lateoutputs-latecommon-008`
/// to `-013`).
#[test]
fn an_outer_tangent_can_take_every_name_while_the_inner_ones_wait() {
    type Rename = (&'static str, &'static str);
    const RENAMES: [(&[Rename], [&str; 4]); 5] = [
        (&[("t_{2}", "t")], ["t_{1}", "t", "t_{2}", "t_{3}"]),
        (
            &[("t_{2}", "s"), ("s", "t_{2}")],
            ["t_{1}", "t_{2}", "t_{4}", "t_{3}"],
        ),
        (
            &[("t_{1}", "v"), ("t_{2}", "w")],
            ["v", "w", "t_{1}", "t_{3}"],
        ),
        (&[("t_{1}", "v")], ["v", "t_{2}", "t_{1}", "t_{3}"]),
        (&[("t_{2}", "t_{3}")], ["t_{1}", "t_{2}", "t_{4}", "t_{3}"]),
    ];
    let crossing = NESTED.replace("0.5", "3.5");
    let script = format!("A = (0, 0)\n{crossing}\nZ = (9, 9)\nt = Tangent(c, d)");
    for (renames, expected) in RENAMES {
        for mut wb in documents(&script) {
            for (from, to) in renames {
                wb.rename_object(from, to)
                    .unwrap_or_else(|e| panic!("{from} to {to}: {e}"));
            }
            let z = wb.construction().id("Z").unwrap();
            assert!(wb.delete(z));
            wb.run_line("Z = (9, 9)").unwrap();
            place(&mut wb, "B", 6.0, 0.0);
            assert_eq!(slots(&wb, expected[0]), expected, "{renames:?}");
            assert_rebuilds_alike(&mut wb, "apart");
        }
    }
}
