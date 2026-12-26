//! A text entered in an input box through the journal: undo, rename, the
//! saved file and the place of the linked object.

use super::super::template_tests::reopened;
use super::*;
use geo_kernel::Value;

fn shown(w: &Workbench, label: &str) -> String {
    let c = w.construction();
    c.input_box_edit_text(c.id(label).unwrap()).into_owned()
}

fn value(w: &Workbench, label: &str) -> Value {
    let c = w.construction();
    c.value(c.id(label).unwrap())
}

fn enter(w: &mut Workbench, label: &str, text: &str) -> Result<(), String> {
    let id = w.construction().id(label).unwrap();
    w.submit_input_box(id, text)
}

#[test]
fn a_definition_typed_in_a_plain_box_survives_undo_rename_and_the_file() {
    let mut w = Workbench::from_script("b = 2\na = 5\nr = a + 1\np = $inputBox(a, _)").unwrap();
    enter(&mut w, "p", "b + 1").unwrap();
    assert_eq!(
        (shown(&w, "p").as_str(), value(&w, "r")),
        ("b + 1", Value::Number(4.0))
    );
    assert!(w.rename_object("b", "k").is_ok());
    assert_eq!(shown(&w, "p"), "k + 1");
    let again = reopened(&w);
    assert_eq!(
        (shown(&again, "p").as_str(), value(&again, "r")),
        ("k + 1", Value::Number(4.0))
    );
    assert!(w.undo() && w.undo());
    assert_eq!(
        (shown(&w, "p").as_str(), value(&w, "r")),
        ("5", Value::Number(6.0))
    );
    assert!(w.redo());
    assert_eq!(shown(&w, "p"), "b + 1");
}

#[test]
fn a_wrong_text_stays_in_its_box_until_the_next_edit() {
    let mut w =
        Workbench::from_script("a = 5\nr = a + 1\np = $inputBox(a, _)\nq = $inputBox(a, _)")
            .unwrap();
    assert!(enter(&mut w, "p", "2 +").is_err());
    assert_eq!(value(&w, "r"), Value::Undefined);
    assert_eq!(
        (shown(&w, "p").as_str(), shown(&w, "q").as_str()),
        ("2 +", "")
    );
    let mut again = reopened(&w);
    assert_eq!(shown(&again, "p"), "2 +");
    enter(&mut again, "q", "4").unwrap();
    assert_eq!(
        (shown(&again, "p").as_str(), value(&again, "r")),
        ("4", Value::Number(5.0))
    );
    // one step takes the text and its effect back
    assert!(w.undo());
    assert_eq!(
        (shown(&w, "p").as_str(), value(&w, "r")),
        ("5", Value::Number(6.0))
    );
}

#[test]
fn a_line_takes_the_equation_of_its_box_in_its_place() {
    let mut w = Workbench::from_script(
        "m = 3\nA = (0, 0)\nB = (1, 1)\ng = Line(A, B)\nr = Intersect(g, yAxis)\np = $inputBox(g, _)",
    )
    .unwrap();
    enter(&mut w, "p", "y = 3x - 1").unwrap();
    assert_eq!(value(&w, "r"), Value::Point { x: 0.0, y: -1.0 });
    enter(&mut w, "p", "y = m x + 2").unwrap();
    assert_eq!(value(&w, "r"), Value::Point { x: 0.0, y: 2.0 });
    assert_eq!(value(&reopened(&w), "r"), Value::Point { x: 0.0, y: 2.0 });
    assert!(enter(&mut w, "p", "x^2 = y").is_err());
    assert!(w.undo() && w.undo() && w.undo());
    assert_eq!(value(&w, "r"), Value::Point { x: 0.0, y: 0.0 });
}

#[test]
fn an_implicit_curve_takes_the_equation_of_its_box() {
    let mut w = Workbench::from_script("c: x^3 + y^3 = 1\np = $inputBox(c, _)").unwrap();
    assert_eq!(shown(&w, "p"), "x³ + y³ = 1");
    enter(&mut w, "p", "x^3 = y^2").unwrap();
    assert_eq!(shown(&w, "p"), "x³ = y²");
    assert!(enter(&mut w, "p", "x^3 +").is_err());
    assert!(!value(&w, "c").is_defined());
    let mut again = Workbench::default();
    assert!(again.restore_text(&w.snapshot_text()).unwrap().is_empty());
    assert_eq!(shown(&again, "p"), "x^3 +");
    assert!(w.undo() && w.undo());
    assert_eq!(shown(&w, "p"), "x³ + y³ = 1");
}

#[test]
fn a_new_box_has_the_symbolic_editor_and_an_old_journal_the_plain_one() {
    use crate::properties::Field;

    let symbolic = |w: &Workbench, label: &str| {
        let c = w.construction();
        c.symbolic_mode(c.id(label).unwrap())
    };
    let mut w = Workbench::from_script("a = 5\nold = $inputBox(a, _)").unwrap();
    w.run_line("p = InputBox(a)").unwrap();
    assert!(symbolic(&w, "p") && !symbolic(&w, "old"));
    let xml = |w: &Workbench| {
        let bytes = w.export_ggb(None).unwrap();
        geo_import::archive::extract_xml(&bytes)
            .unwrap()
            .into_owned()
    };
    // the order of `GeoInputBox.getStyleXML`, once for each box that has the mode
    let tags = "<symbolic val=\"true\"/>\n<contentSerif val=\"true\"/>";
    assert_eq!(xml(&w).matches(tags).count(), 1, "{}", xml(&w));
    let id = w.construction().id("p").unwrap();
    assert_eq!(w.property_value(id, Field::TextSerif), "true");
    let mut again = reopened(&w);
    assert!(symbolic(&again, "p") && !symbolic(&again, "old"));
    let label = ["p".to_owned()];
    again
        .edit_property(&label, Field::Symbolic, "false", None)
        .unwrap();
    assert!(!symbolic(&reopened(&again), "p") && !xml(&again).contains("<symbolic"));
    again
        .edit_property(&label, Field::TextSerif, "false", None)
        .unwrap();
    again
        .edit_property(&label, Field::Symbolic, "true", None)
        .unwrap();
    assert!(xml(&reopened(&again)).contains("<contentSerif val=\"false\"/>"));
    assert!(w.undo() && w.redo());
    assert!(symbolic(&w, "p"));
}
