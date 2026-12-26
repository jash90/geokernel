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
        enter(&mut w, "1/3").unwrap();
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
            assert!((angle.to_degrees() - degrees).abs() < 1e-9, "{text} {angle}");
        }
    }
}
