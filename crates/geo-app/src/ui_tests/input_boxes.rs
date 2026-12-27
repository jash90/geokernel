//! What an input box shows and says after a wrong text.

use super::*;

const PLACE: &str = "\nfield = $inputBox(a, _)\n$inputBoxStyle(_6669656c64, 124, 88, 12)";

fn open(symbolic: bool) -> Harness<'static, App> {
    harness(&format!("a = 5{PLACE}\n$symbolic(field, {symbolic})"))
}

fn enter(h: &mut Harness<'_, App>, text: &str) {
    click_canvas_input_box(h, "field");
    h.input_mut().events.push(Event::Text(text.into()));
    h.step();
    h.key_press(egui::Key::Enter);
    h.run();
}

#[test]
fn a_wrong_text_leaves_the_box_when_its_object_has_a_value_again() {
    for symbolic in [false, true] {
        let mut h = open(symbolic);
        enter(&mut h, "2 +");
        assert_eq!(h.state().wb.notice, None, "GeoGebra shows no message");
        click_canvas_input_box(&mut h, "field");
        assert_eq!(h.state().input_box_edit.as_ref().unwrap().text, "2 +");
        h.key_press(egui::Key::Enter);
        h.run();
        h.state_mut().wb.run_line("a = 4").unwrap();
        h.run();
        let c = h.state().wb.construction();
        let field = c.id("field").unwrap();
        let saved = h.state().wb.saved_style("field");
        assert_eq!(geo_app_core::widget::input_box_draft(c, saved, field), None);
        click_canvas_input_box(&mut h, "field");
        assert_eq!(h.state().input_box_edit.as_ref().unwrap().text, "4");
    }
}

/// `DrawInputBox.updateModel`
#[test]
fn a_wrong_text_runs_the_click_script_only_in_the_plain_editor() {
    use super::ggbscript::{allow_scripts, numbers};
    use geo_kernel::kernel::control::{encode_text, CLICK, GGBSCRIPT};
    let fields = ["", GGBSCRIPT, CLICK, "SetValue(n, n + 1)"].map(encode_text);
    let fields = fields.join(", ");
    for symbolic in [false, true] {
        let mut h = harness(&format!(
            "a = 5\nn = 0\nfield = $inputBox(a, {fields})\n$symbolic(field, {symbolic})"
        ));
        allow_scripts(&mut h);
        enter(&mut h, "2 +");
        // Even a bad entry reaches textSubmitted in a plain field.
        // SymbolicEditor applies the edit without that click event
        // (scriptevents-submit-003).
        assert_eq!(numbers(&h, ["n"]), [if symbolic { 0.0 } else { 1.0 }]);
        let c = h.state().wb.construction();
        assert!(!c.value(c.id("a").unwrap()).is_defined());
    }
}

#[test]
fn a_text_is_edited_in_the_middle_of_a_higher_box() {
    let mut h = harness(&format!("a = 1/2 + 1/3{PLACE}\n$symbolic(field, true)"));
    click_canvas_input_box(&mut h, "field");
    h.input_mut().events.push(Event::Text("7+8".into()));
    h.run();
    let (_, field) = h.state().input_box_rects[0];
    assert!(
        field.max.y - field.min.y > 30.0,
        "a fraction makes it higher"
    );
    let middle = |shape: &egui::Shape| match shape {
        egui::Shape::Text(text) if text.galley.text() == "7+8" => {
            Some(text.pos.y + text.galley.rect.center().y)
        }
        _ => None,
    };
    let shapes = &h.output().shapes;
    let y = shapes.iter().find_map(|clipped| middle(&clipped.shape));
    let distance = y.unwrap() - (field.min.y + field.max.y) / 2.0;
    assert!(distance.abs() < 2.0, "{distance}");
}
