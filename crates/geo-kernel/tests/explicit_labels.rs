//! The explicit output labels `{a, b} = Command(...)` and the forced forms
//! `$point(x, y)` and `$vector(x, y)` of the script language: what they do,
//! that existing lines keep their meaning, and that damaged lines of these
//! forms fail without changing the construction or panicking.

mod common;

use common::Rng;
use geo_kernel::script::{exec, load, multi_output_count};
use geo_kernel::{Construction, Kind, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};

const BASE: &str = "A = (0, 0)\nr = 2\nk = Circle(A, r)\nP = (5, 1)\nB = (4, 0)\nC = (0, 1)\n\
                    l = Line(A, B)\nm = Line(A, C)\n";

fn labels(c: &Construction) -> Vec<String> {
    c.ids().map(|id| c.label(id).to_string()).collect()
}

#[test]
fn explicit_labels_replace_the_rule_of_the_kernel() {
    // The same command, labelled by the rule and by the line.
    let by_rule = load(&format!("{BASE}t = Tangent(P, k)\n")).unwrap();
    let explicit = load(&format!("{BASE}{{t_{{1}}, t_{{2}}}} = Tangent(P, k)\n")).unwrap();
    for label in ["t_{1}", "t_{2}"] {
        assert_eq!(
            by_rule.value(by_rule.id(label).unwrap()),
            explicit.value(explicit.id(label).unwrap())
        );
    }
    assert_eq!(labels(&by_rule), labels(&explicit));
    // any names, in the order of GeoGebra's outputs
    let c = load(&format!("{BASE}{{first, second}} = Tangent(P, k)\n")).unwrap();
    let (first, second) = (
        c.value(c.id("first").unwrap()),
        c.value(c.id("second").unwrap()),
    );
    assert_ne!(first, second);
    assert_eq!(first, explicit.value(explicit.id("t_{1}").unwrap()));
    // The empty slot is retained without a public label.
    let c = load(&format!("{BASE}{{, second}} = Tangent(P, k)\n")).unwrap();
    let second = c.id("second").unwrap();
    let hidden = c.ids().last().unwrap();
    assert_eq!(c.output_owner(hidden), Some(second));
    assert!(c.label(hidden).starts_with('\0'));
    assert_eq!(c.len(), load(BASE).unwrap().len() + 2);
}

#[test]
fn explicit_labels_do_not_depend_on_what_is_defined() {
    // Tangents from the centre are undefined; the rule labels one slot.
    let rule = load(&format!("{BASE}t = Tangent(A, k)\n")).unwrap();
    assert_eq!(rule.len(), load(BASE).unwrap().len() + 2);
    let hidden = rule.ids().last().unwrap();
    assert_eq!(rule.output_owner(hidden), rule.id("t"));
    assert!(rule.label(hidden).starts_with('\0'));
    let c = load(&format!("{BASE}{{u, v}} = Tangent(A, k)\n")).unwrap();
    assert_eq!(c.len(), load(BASE).unwrap().len() + 2);
    assert_eq!(c.value(c.id("u").unwrap()), Value::Undefined);
    // and they keep following their parents
    let mut c = c;
    let a = c.id("A").unwrap();
    c.move_point(a, 1.0, 1.0).unwrap();
    assert_eq!(c.kind(c.id("v").unwrap()), Kind::Line);
}

#[test]
fn an_empty_slot_waits_for_the_name_of_the_command() {
    let names = |c: &Construction, id| -> Vec<String> {
        let label = |id| c.label(id).trim_start_matches('\0').to_owned();
        c.output_slots(id).unwrap().into_iter().map(label).collect()
    };
    let conic = "k = -1\nc: x^2 + k y^2 = 4\n";
    for (line, third) in [
        ("V = Vertex(c)", "V_{4}"),
        ("{V_{1}, V_{2}, , } = Vertex(c)", "V_{4}"),
        ("{W, V_{2}, , } = Vertex(c)", "V_{1}"),
        ("{V_{1}, W, , } = Vertex(c)", "V_{2}"),
    ] {
        let mut c = load(&format!("{conic}{line}\n")).unwrap();
        let k = c.id("k").unwrap();
        c.set_number(k, 1.0).unwrap();
        // The fourth vertex waits for the name of the third one as well.
        let fourth = c.id("V_{3}").unwrap_or_else(|| panic!("{line}"));
        assert_eq!(names(&c, fourth)[2..], [third, "V_{3}"], "{line}");
        let changes = c.take_output_label_changes();
        assert_eq!(changes.published.len(), 2);
        assert!(c.take_output_label_changes().published.is_empty());
    }
    // One labelled output tells nothing about the others.
    let mut c = load(&format!("{BASE}Q = (2, 0)\n{{t, }} = Tangent(Q, k)\n")).unwrap();
    let q = c.id("Q").unwrap();
    c.move_point(q, 3.0, 0.0).unwrap();
    assert!(c.take_output_label_changes().published.is_empty());

    let polygon =
        "D = (0, 0)\nE = (2, 0)\nn = -1\nF = (0, sqrt(n))\n{p, f_{1}, , } = Polygon(D, E, F)\n";
    let mut c = load(polygon).unwrap();
    let n = c.id("n").unwrap();
    c.set_number(n, 4.0).unwrap();
    assert_eq!(names(&c, c.id("p").unwrap()), ["p", "f_{1}", "d", "e"]);
}

/// Only while a file is read does an empty slot mean that the output has no
/// name and takes a default one.
#[test]
fn an_empty_slot_of_a_file_takes_a_default_name() {
    let conic = "k = -1\nc: x^2 + k y^2 = 4\n{V_{1}, V_{2}, , } = Vertex(c)";
    let sides = "D = (0, 0)\nE = (2, 0)\nk = -1\nF = (0, sqrt(k))\n{p, f, , } = Polygon(D, E, F)";
    for (script, file, native) in [
        (conic, ["A", "B"], ["V_{3}", "V_{4}"]),
        (sides, ["g", "h"], ["d", "e"]),
    ] {
        for (ended, late) in [(false, file), (true, native)] {
            let mut c = Construction::new();
            c.set_file_labels(true);
            if ended {
                c.end_file_slots();
            }
            assert!(c.file_labels());
            for line in script.lines() {
                exec(&mut c, line).unwrap();
            }
            let k = c.id("k").unwrap();
            c.set_number(k, 1.0).unwrap();
            for label in late {
                assert!(c.id(label).is_some(), "{label}: {:?}", labels(&c));
            }
        }
    }
}

/// A polygon in a cell keeps its cell in a list of labels; the list makes no
/// other cell.
#[test]
fn a_list_of_labels_can_start_with_the_cell_of_a_polygon() {
    let points = "D = (0, 0)\nE = (2, 0)\nF = (0, 2)\n";
    let c = load(&format!("{points}{{A1, r, s, t}} = Polygon(D, E, F)\n")).unwrap();
    assert_eq!(labels(&c), ["D", "E", "F", "A1", "r", "s", "t"]);
    let cell = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
    assert_eq!(c.spreadsheet_cell(cell), c.id("A1"));
    for line in [
        "{p, A1, s, t} = Polygon(D, E, F)",
        "{A1, B1, s, t} = Polygon(D, E, F)",
        "{D, r, s, t} = Polygon(D, E, F)",
    ] {
        assert!(load(&format!("{points}{line}\n")).is_err(), "{line}");
    }
}

#[test]
fn deprecated_clip_commands_accept_explicit_conic_output_labels() {
    let input = "O = (0, 0)\nk = Circle(O, 2)\nA = (-4, 0)\nB = (4, 0)\ns = Segment(A, B)";
    let expected = load(&format!("{input}\n{{cut}} = IntersectPath(s, k)")).unwrap();
    let expected = expected.value(expected.id("cut").unwrap());
    assert!(expected.is_defined());
    for alias in ["IntersectRegion", "IntersectionPaths"] {
        let mut c = load(input).unwrap();
        let call = format!("{alias}(s, k)");
        assert_eq!(multi_output_count(&c, &call), Some(Ok(1)));
        let id = exec(&mut c, &format!("{{cut}} = {call}")).unwrap().unwrap();
        assert_eq!(c.label(id), "cut");
        assert_eq!(c.value(id), expected);
    }
}

#[test]
fn existing_lines_mean_what_they_did() {
    for line in [
        "t = Tangent(P, k)",
        "b = AngularBisector(l, m)",
        "w_7 = AngularBisector(l, m)",
        "X = Intersect(l, k, 2)",
        "u = (1, 2)",
        "Q = (1, 2)",
    ] {
        let mut c = load(BASE).unwrap();
        exec(&mut c, line).unwrap();
    }
    // a lower-case free point and an upper-case free vector come only from the new forms
    let c = load("u = (1, 2)\nQ = (1, 2)\n").unwrap();
    assert_eq!(c.kind(c.id("u").unwrap()), Kind::Vector);
    assert_eq!(c.kind(c.id("Q").unwrap()), Kind::Point);
}

#[test]
fn forced_forms_and_indexed_labels() {
    let c =
        load("p = $point(1.5, -2)\nV = $vector(3, 4)\nt_{1} = (5, 6)\nT_{12} = (1, 1)\n").unwrap();
    assert_eq!(
        c.value(c.id("p").unwrap()),
        Value::Point { x: 1.5, y: -2.0 }
    );
    assert_eq!(
        c.value(c.id("V").unwrap()),
        Value::Vector { x: 3.0, y: 4.0 }
    );
    assert_eq!(c.kind(c.id("t_{1}").unwrap()), Kind::Vector);
    assert_eq!(c.kind(c.id("T_{12}").unwrap()), Kind::Point);
    let c = load("v_{max} = (1, 2)\nP_{ab'} = (1, 1)\n").unwrap();
    assert!(c.id("v_{max}").is_some() && c.id("P_{ab'}").is_some());
    let c = load("{u_{a}, w_{b}} = Tangent(P, k)\n");
    assert!(c.is_err()); // P and k do not exist here
    let c = load(&format!(
        "{BASE}{{u_{{a}}, w_{{b}}}} = Tangent(P, k)\nV_{{max}} = Midpoint(A, B)\n"
    ))
    .unwrap();
    assert!(c.id("u_{a}").is_some() && c.id("V_{max}").is_some());
    // a lower-case point is usable in constructions
    let c =
        load("p = $point(0, 0)\nq = $point(4, 0)\nM = Midpoint(p, q)\nl = Line(p, q)\n").unwrap();
    assert_eq!(c.value(c.id("M").unwrap()), Value::Point { x: 2.0, y: 0.0 });
    for bad in [
        "t_{ = (1, 1)",
        "t_{} = (1, 1)",
        "t_{a,b} = (1, 1)",
        "t_{a b} = (1, 1)",
        "_{1} = (1, 1)",
        "t_{1}x = (1, 1)",
    ] {
        let mut c = Construction::new();
        assert!(exec(&mut c, bad).is_err(), "{bad}");
        assert!(c.is_empty(), "{bad}");
    }
}

/// Damaged lines of the new forms: an error, no panic, nothing created.
#[test]
fn damaged_lines_fail_cleanly() {
    let pieces = [
        "{", "}", "{{", "}}", ",", ", ,", "t_{1}", "t_{2}", "u", "k", "=", "==", "Tangent",
        "(P, k)", "(", ")", "$point", "$vector", "(1, 2)", "1", "x", " ", "_{", "#", "'", "\u{b7}",
        "A",
    ];
    let mut rng = Rng::new(0x5eed);
    let mut c = load(BASE).unwrap();
    let mut created = 0;
    for _ in 0..20_000 {
        let n = 1 + rng.below(9);
        let line: String = (0..n).map(|_| *rng.pick(&pieces)).collect();
        let before = labels(&c);
        let result = catch_unwind(AssertUnwindSafe(|| exec(&mut c, &line)))
            .unwrap_or_else(|_| panic!("panic on {line:?}"));
        match result {
            Ok(Some(_)) => created += 1,
            Ok(None) => {}
            Err(_) => assert_eq!(labels(&c), before, "{line:?} changed the construction"),
        }
        if c.len() > 400 {
            c = load(BASE).unwrap();
        }
    }
    println!("{created} of 20000 damaged lines created objects");
}

#[test]
fn an_evaluated_operand_keeps_the_source_of_every_output() {
    let c = load(&format!("{BASE}t = Tangent(C + P, k)\n")).unwrap();
    for label in ["t_{1}", "t_{2}"] {
        let id = c.id(label).unwrap();
        assert_eq!(
            c.construction_source(id),
            Some("Tangent(C + P, k)"),
            "{label}"
        );
    }
}

#[test]
fn the_error_of_a_nested_command_is_the_error_of_the_line() {
    for line in [
        "M = Midpoint(Midpoint(x(A), A), A)",
        "{M} = Segment(A, Midpoint(x(A), A))",
    ] {
        let mut c = load(BASE).unwrap();
        let before = c.len();
        let error = geo_kernel::script::exec(&mut c, line).unwrap_err();
        assert!(error.starts_with("nested `Midpoint`: "), "{line}: {error}");
        assert_eq!(c.len(), before, "{line}");
    }
}

#[test]
fn a_polygon_takes_the_stated_labels_of_its_sides() {
    let mut c = Construction::new();
    for line in ["A = (0, 0)", "B = (4, 0)", "C = (0, 3)"] {
        exec(&mut c, line).unwrap();
    }
    let before = c.len();
    let made = exec(&mut c, "{p, mine, x_{3}, c} = Polygon(A, B, C)").unwrap();
    let labels: Vec<&str> = (before..c.len())
        .map(|i| c.label(c.ids().nth(i).unwrap()))
        .collect();
    assert_eq!(labels, ["p", "mine", "x_{3}", "c"]);
    assert_eq!(made, c.id("p"));
    // A label that is taken, stated twice or missing leaves nothing behind.
    for line in [
        "{q, mine, u, v} = Polygon(A, B, C)",
        "{q, u, u, v} = Polygon(A, B, C)",
        "{q, u, v} = Polygon(A, B, C)",
        "{q, u, v, 7} = Polygon(A, B, C)",
    ] {
        let len = c.len();
        assert!(exec(&mut c, line).is_err(), "{line}");
        assert_eq!(c.len(), len, "{line}");
        assert!(c.id("q").is_none(), "{line}");
    }
    // The labels that were given up are free again.
    exec(&mut c, "a = 2").unwrap();
}
