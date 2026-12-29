//! What an input box does to the object it is linked to: its place, its
//! slider, its kind and what reads it.

use super::super::template_tests::reopened;
use super::*;
use geo_kernel::Value;

fn value(w: &Workbench, label: &str) -> Value {
    let c = w.construction();
    c.value(c.id(label).unwrap())
}

fn enter(w: &mut Workbench, text: &str) -> Result<(), String> {
    let id = w.construction().id("p").unwrap();
    w.submit_input_box(id, text)
}

fn restored(w: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    again.restore_text(&w.snapshot_text()).unwrap();
    again
}

fn shown(w: &Workbench) -> String {
    let c = w.construction();
    c.input_box_edit_text(c.id("p").unwrap()).into_owned()
}

/// The document `lines` with the plain and the symbolic box `p` of `link`.
fn both(lines: &str, link: &str) -> [(bool, Workbench); 2] {
    [false, true].map(|symbolic| {
        let mut script = format!("{lines}\np = $inputBox({link}, _)");
        if symbolic {
            script.push_str("\n$symbolic(p, true)");
        }
        (symbolic, Workbench::from_script(&script).unwrap())
    })
}

#[test]
fn a_command_with_unnamed_inputs_takes_the_text_of_its_box() {
    for (lines, link, text) in [
        ("a = Distance((0, 0), (b, 1))", "a", "7"),
        ("a = Line((0, 0), (b, 1))", "a", "y = x + 1"),
        ("a = Circle((0, 0), b + 1)", "a", "x^2 + y^2 = 7"),
        ("P = Midpoint((0, 0), (b, 1))", "P", "(3, 4)"),
    ] {
        for (symbolic, mut w) in both(&format!("b = 2\n{lines}"), link) {
            enter(&mut w, text).unwrap_or_else(|e| panic!("{lines} {symbolic}: {e}"));
            assert!(value(&w, link).is_defined(), "{lines} {symbolic}");
            assert!(reopened(&w).construction().id("p").is_some());
            assert!(w.undo() && value(&w, link).is_defined());
        }
    }
}

#[test]
fn a_slider_stays_one_when_its_box_takes_a_text() {
    let bounds = |w: &Workbench| {
        let c = w.construction();
        c.slider_interval(c.id("a").unwrap())
    };
    let at = |w: &Workbench| value(w, "a");
    for (symbolic, mut w) in both("a = Slider(-5, 5, 0.5)", "a") {
        w.run_line("t = p + \"\"").unwrap();
        enter(&mut w, "1/3").unwrap();
        let c = w.construction();
        assert_eq!(c.text(c.id("t").unwrap()), Some(&*shown(&w)));
        assert_eq!(at(&w), Value::Number(1.0 / 3.0));
        for w in [&w, &reopened(&w)] {
            assert_eq!(bounds(w), Some((-5.0, 5.0)), "{symbolic}");
            let c = w.construction();
            let text = c.input_box_value_text(c.id("p").unwrap()).into_owned();
            assert_eq!(text == "1 / 3", symbolic, "{text}");
        }
        // `extendMinMax`, but the plain editor keeps to the interval
        enter(&mut w, "7").unwrap();
        let (value, interval) = if symbolic {
            (7.0, (-5.0, 10.0))
        } else {
            (5.0, (-5.0, 5.0))
        };
        assert_eq!((at(&w), bounds(&w)), (Value::Number(value), Some(interval)));
        assert!(enter(&mut w, "sin(").is_err());
        enter(&mut w, "4").unwrap();
        assert_eq!((at(&w), bounds(&w)), (Value::Number(4.0), Some(interval)));
        assert!(w.undo() && w.undo() && w.undo());
        assert_eq!(at(&w), Value::Number(1.0 / 3.0));
        assert_eq!(bounds(&w), Some((-5.0, 5.0)));
    }
}

#[test]
fn a_number_typed_for_an_angle_is_in_degrees() {
    // `1/2°` is 1 / (2°)
    let half = (1.0 / 2f64.to_radians()).to_degrees();
    for (text, plain, symbolic) in [
        ("30", 30.0, 30.0),
        ("4.5", 4.5, 4.5),
        ("1/2", half, half),
        ("2+3", 2f64.to_degrees() + 3.0, 2f64.to_degrees() + 3.0),
        ("-30", -30f64.to_degrees(), -30.0),
        ("pi/2", 90.0, 90.0),
    ] {
        for (formula, mut w) in both("a = 45°", "a") {
            enter(&mut w, text).unwrap();
            let Value::Number(angle) = value(&w, "a") else {
                panic!("{text}");
            };
            let degrees = if formula { symbolic } else { plain };
            assert!(
                (angle.to_degrees() - degrees).abs() < 1e-9,
                "{text} {angle}"
            );
        }
    }
}

#[test]
fn a_boolean_function_and_a_point_come_back_after_a_wrong_text() {
    for (_, mut w) in both("k(x) = x > 2", "k") {
        for text in ["2 +", "?"] {
            let _ = enter(&mut w, text);
            assert_eq!(value(&w, "k"), Value::Undefined);
            let mut again = reopened(&w);
            for w in [&mut w, &mut again] {
                enter(w, "x > 3").unwrap();
                let c = w.construction();
                let k = c.id("k").unwrap();
                assert_eq!(
                    [3.0, 4.0].map(|x| c.function_value(k, x)),
                    [Some(0.0), Some(1.0)]
                );
            }
        }
    }
    for (_, mut w) in both("P = (1, 2)\nR = P + (1, 1)", "P") {
        for text in ["2 +", "x"] {
            assert!(enter(&mut w, text).is_err());
            assert_eq!([value(&w, "P"), value(&w, "R")], [Value::Undefined; 2]);
            let mut again = reopened(&w);
            for w in [&mut w, &mut again] {
                let point = w.construction().id("P").unwrap();
                assert!(w.move_point(point, 4.0, 5.0));
                assert_eq!(value(w, "R"), Value::Point { x: 5.0, y: 6.0 });
            }
        }
        assert!(enter(&mut w, "2 +").is_err());
        w.run_line("SetValue(P, (8, 9))").unwrap();
        assert_eq!(value(&w, "R"), Value::Point { x: 9.0, y: 10.0 });
        assert!(enter(&mut w, "2 +").is_err());
        enter(&mut w, "(0, 0)").unwrap();
        assert_eq!(value(&w, "R"), Value::Point { x: 1.0, y: 1.0 });
    }
}

#[test]
fn an_equation_stays_undefined_until_it_gets_a_new_one() {
    for (start, same, other) in [
        ("g: y = x", "y = x", "x = 3"),
        ("g: x^2 + y^2 = 4", "x^2 + y^2 = 4", "x^2 + y^2 = 9"),
        ("g: x^3 + y^3 = 1", "x^3 + y^3 = 1", "x^3 + y^3 = 8"),
    ] {
        // `AlgoIntersectImplicitpolyParametric` keeps its last points
        let keeps = start.contains("^3");
        for (_, w) in both(&format!("{start}\nr = Intersect(g, xAxis)"), "g") {
            let defined = |w: &Workbench| {
                let c = w.construction();
                let reader = c.id("r").or(c.id("r_{1}")).unwrap();
                [c.id("g").unwrap(), reader].map(|id| c.value(id).is_defined())
            };
            let wrong = |text| {
                let mut w = restored(&w);
                let _ = enter(&mut w, text);
                assert_eq!(defined(&w), [false, keeps], "{start} {text}");
                w
            };
            for text in ["2 +", "", "0 = 1"] {
                let mut w = wrong(text);
                assert_eq!(shown(&w), text);
                let mut again = restored(&w);
                assert_eq!(defined(&again), [false, keeps], "{start} {text}");
                enter(&mut again, same).unwrap();
                assert_eq!(defined(&again), [true; 2], "{start} {same}");
                w.run_line("Delete(p)").unwrap();
                assert_eq!(defined(&w), [false, keeps], "{start} {text}");
                assert!(w.undo());
                w.run_line(&format!("g: {other}")).unwrap();
                assert_eq!(defined(&w), [true; 2], "{start} {other}");
                assert!(!shown(&w).is_empty());
            }
        }
    }
}

#[test]
fn what_reads_an_undefined_conic_is_undefined() {
    let lines = "c: x^2 + y^2 = 4\nI = Intersect(c, xAxis)\nP = Point(c)\nt = Tangent((5, 5), c)\n\
        w = Mirror(c, (1, 1))\nd = Distance((9, 9), c)\nR = Radius(c)\nM = Center(c)";
    for (_, mut w) in both(lines, "c") {
        let defined = |w: &Workbench| -> Vec<String> {
            let c = w.construction();
            let read = |id: &Id| c.reads(*id).iter().any(|&from| c.label(from) == "c");
            c.ids()
                .filter(|id| c.label(*id) != "p" && read(id) && c.value(*id).is_defined())
                .map(|id| c.label(id).to_owned())
                .collect()
        };
        let all = defined(&w);
        assert!(all.len() >= 9, "{all:?}");
        assert!(enter(&mut w, "x^2 +").is_err());
        // recorded: also the radius, `setUndefined` leaves the conic no type
        assert_eq!(defined(&w), Vec::<String>::new());
        enter(&mut w, "x^2 + y^2 = 4").unwrap();
        assert_eq!(defined(&w), all);
    }
}

#[test]
fn an_equation_without_objects_is_taken_in_place() {
    for (start, moved, last) in [
        ("g: y = 3", "\"y = \" + x(A) + \"x\"", "y = b x"),
        (
            "g: x^3 + y^3 = 1",
            "\"x^3 + y^3 = \" + x(A)",
            "x^3 + y^3 = b",
        ),
    ] {
        for (_, mut w) in both(&format!("b = 2\nA = (1, 1)\n{start}"), "g") {
            let id = w.construction().id("A").unwrap();
            w.attach_script("A", "update", &format!("SetValue(p, {moved})"))
                .unwrap();
            w.set_scripts_allowed(true);
            w.begin_drag(Some(id));
            for step in 1..=10 {
                let x = 1.0 + f64::from(step) / 5.0;
                assert!(w.drag_point(id, x, x), "{start} {step}");
            }
            w.end_drag(Some(id), true);
            assert_eq!(value(&w, "A"), Value::Point { x: 3.0, y: 3.0 });
            // the place of the first definition is still free for another
            enter(&mut w, last).unwrap();
            let c = w.construction();
            assert_eq!(c.reads(c.id("g").unwrap()), [c.id("b").unwrap()]);
        }
    }
}

#[test]
fn texts_are_read_as_geogebra_reads_them() {
    let near = |a: Value, b: Value| match (a, b) {
        (Value::Point { x, y }, Value::Point { x: u, y: v }) => (x - u).hypot(y - v) < 1e-9,
        (Value::Number(a), Value::Number(b)) => a == b || (a - b).abs() < 1e-9,
        (a, b) => a == b,
    };
    let point = |x, y| Value::Point { x, y };
    let e3 = 3.0 * std::f64::consts::E;
    for (lines, link, text, wanted, plain, symbolic) in [
        ("P = (1, 2)", "P", "7", point(7.0, 0.0), "(7, 0)", "(7, 0)"),
        (
            "P = (1, 2)",
            "P",
            "1/2",
            point(0.5, 0.0),
            "(1 / 2, 0)",
            "(1 / 2, 0)",
        ),
        (
            "P = (1, 2)",
            "P",
            "-3",
            point(-3.0, 0.0),
            "(-3, 0)",
            "(-3, 0)",
        ),
        (
            "P = (1, 2)",
            "P",
            "3, 4",
            point(12.0, 0.0),
            "(3 * 4, 0)",
            "(3 * 4, 0)",
        ),
        (
            "P = (1, 2)",
            "P",
            "(1e3, 0)",
            point(e3, 0.0),
            "(1ℯ * 3, 0)",
            "(1ℯ * 3, 0)",
        ),
        (
            "k: x^2 + y^2 = 4\nP = Point(k)",
            "P",
            "7",
            point(2.0, 0.0),
            "(2,0)",
            "(2,0)",
        ),
        (
            "k: x^2 + y^2 = 4\nP = Point(k)",
            "P",
            "",
            point(2.0, 0.0),
            "(2,0)",
            "(2,0)",
        ),
        ("a = 5", "a", "1e3", Value::Number(e3), "8.15", "1ℯ * 3"),
        (
            "b = 2\na = b + 1",
            "a",
            "1e3",
            Value::Number(e3),
            "8.15",
            "1ℯ * 3",
        ),
        ("a = 5", "a", "3, 4", Value::Number(12.0), "12", "3 * 4"),
        ("a = 5", "a", "∞", Value::Number(f64::INFINITY), "∞", "∞"),
        ("a = Slider(0, 8)", "a", "20", Value::Number(8.0), "8", "20"),
    ] {
        for (formula, mut w) in both(lines, link) {
            enter(&mut w, text).unwrap_or_else(|e| panic!("{lines} {text} {formula}: {e}"));
            let wanted = if formula && text == "20" {
                Value::Number(20.0)
            } else {
                wanted
            };
            assert!(
                near(value(&w, link), wanted),
                "{text} {:?}",
                value(&w, link)
            );
            assert_eq!(
                shown(&w).replace("(2, 0)", "(2,0)"),
                if formula { symbolic } else { plain },
                "{lines} {text}"
            );
        }
    }
}

#[test]
fn a_list_box_takes_the_lists_of_its_kind() {
    let [_, (_, mut m)] = both("M = {{1, 2}, {3, 4}}", "M");
    assert!(enter(&mut m, "{{1+},{2,3}}").is_err());
    assert_eq!(value(&m, "M"), Value::Undefined);
    enter(&mut m, "{{5, 6}, {2, 3}}").unwrap();
    assert_eq!(shown(&m), "{{5, 6}, {2, 3}}");
    enter(&mut m, "{{1,},{2,3}}").unwrap();
    assert_eq!(shown(&m), "{{1, ?}, {2, 3}}");

    let [_, (_, mut k)] = both("b = 2\nk = Sequence(b)", "k");
    enter(&mut k, "{3, 4, 5}").unwrap();
    assert_eq!(
        k.construction()
            .elements(k.construction().id("k").unwrap())
            .unwrap()
            .len(),
        3
    );

    let [_, (_, mut p)] = both("P = (1, 2)", "P");
    enter(&mut p, "(1,)").unwrap();
    assert_eq!(shown(&p), "(1, ?)");
}

#[test]
fn a_complex_number_takes_points() {
    for (_, mut w) in both("A = (1, 1)\no = 1 + 2i\nr = o + 1", "o") {
        for (text, x, y) in [("A", 1.0, 1.0), ("(1, 2)", 1.0, 2.0), ("3 + 4i", 3.0, 4.0)] {
            enter(&mut w, text).unwrap();
            for w in [&w, &reopened(&w)] {
                assert_eq!(value(w, "o"), Value::Point { x, y });
                assert_eq!(value(w, "r"), Value::Point { x: x + 1.0, y });
            }
            let _ = enter(&mut w, "?");
        }
    }
}

#[test]
fn a_point_typed_in_its_box_is_saved_with_its_coordinates() {
    for label in ["P", "g"] {
        for (_, mut w) in both(&format!("A = (0, 1)\n{label} = Midpoint(A, (3, 4))"), label) {
            for text in ["(4, 5)", "(2^2, 5)"] {
                enter(&mut w, text).unwrap();
                let bytes = w.export_ggb(None).unwrap();
                let xml = geo_import::archive::extract_xml(&bytes).unwrap();
                let element = format!("<element type=\"point\" label=\"{label}\">");
                let (_, element) = xml.split_once(&element).unwrap();
                let (element, _) = element.split_once("</element>").unwrap();
                assert!(element.contains("<coords x=\"4\" y=\"5\" z=\"1\"/>"));
                assert!(element.contains("<animation "), "{element}");
            }
        }
    }
}

#[test]
fn the_algebra_row_shows_the_definition_typed_in_the_box() {
    for (_, mut w) in both("b = 2\na = 5", "a") {
        for (text, head) in [("b + 1", "a = b + 1"), ("7", "a =")] {
            w.refresh_rows();
            enter(&mut w, text).unwrap();
            w.refresh_rows();
            let row = w.rows().iter().find(|row| row.label == "a").unwrap();
            assert_eq!((&*row.head, row.free), (head, text == "7"));
        }
    }
}

#[test]
fn a_box_takes_the_text_its_editor_opens_with() {
    let mut wrong = Vec::new();
    for lines in [
        "b = 2\na = b + 1",
        "a = 1 / 3",
        "a = Slider(-5, 5, 0.5)",
        "a = 30°",
        "b = 2\na = b > 1",
        "a = true",
        "a = \"x + 1\"",
        "b = 2\nP = (b, b + 1)",
        "P = (1, 2)",
        "k: x^2 + y^2 = 4\nP = Point(k)",
        "P = 1 + 2i",
        "v = (3, 4)",
        "b = 2\nv = (b, b + 1)",
        "v = (3; 45°)",
        "f(x) = x^2 + 1",
        "f(x) = x < 2",
        "f(x, y) = x y + 1",
        "a = {1, 2, 3}",
        "b = 2\na = {b, b + 1}",
        "a = {{1, 2}, {3, 4}}",
        "a = {{1}, {2}}",
        "a = {(1, 2), (3, 4)}",
        "g: y = 2x + 1",
        "g: 2x + 3y = 4",
        "k: x^2 + y^2 = 4",
        "k: x^2 + 2y^2 = 4",
        "k: x^3 + y^3 = 4",
    ] {
        let last = lines.rsplit('\n').next().unwrap();
        let link = &last[..last.find(['(', ' ', ':']).unwrap()];
        for (symbolic, mut w) in both(lines, link) {
            let (text, before) = (shown(&w), value(&w, link));
            let result = enter(&mut w, &text);
            let after = value(&w, link);
            // a plain box shows a rounded number
            let same =
                !symbolic && after.is_defined() || format!("{after:?}") == format!("{before:?}");
            if result.is_err() || !same || shown(&w) != text {
                wrong.push(format!(
                    "{lines} {symbolic} {text}: {result:?} {after:?} {}",
                    shown(&w)
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_vector_takes_the_edited_column_of_its_box() {
    let vector = |x, y| Value::Vector { x, y };
    for (text, wanted, then) in [
        ("{{3}, {5}}", vector(3.0, 5.0), "{{3}, {5}}"),
        ("{{b}, {b + 1}}", vector(2.0, 3.0), "{{b}, {b + 1}}"),
        ("{{2b}, {-1}}", vector(4.0, -1.0), "{{2b}, {-1}}"),
        ("(3, 5)", vector(3.0, 5.0), "{{3}, {5}}"),
    ] {
        for lines in ["b = 2\nv = (3, 4)", "b = 2\nv = (b, 4)"] {
            let [(_, mut plain), (_, mut w)] = both(lines, "v");
            enter(&mut w, text).unwrap_or_else(|e| panic!("{lines} {text}: {e}"));
            assert_eq!((value(&w, "v"), &*shown(&w)), (wanted, then), "{lines}");
            assert_eq!(value(&reopened(&w), "v"), wanted, "{lines} {text}");
            // only the symbolic editor has cells
            assert_eq!(enter(&mut plain, text).is_ok(), text.starts_with('('));
        }
    }
    let [_, (_, mut w)] = both("v = (3, 4)", "v");
    // an empty cell and a third one
    enter(&mut w, "{{3}, {}}").unwrap();
    assert!(!value(&w, "v").is_defined());
    assert!(enter(&mut w, "{{3}, {4}, {5}}").is_err());
    enter(&mut w, "{{3}, {4}}").unwrap();
    assert_eq!(value(&w, "v"), vector(3.0, 4.0));
}
