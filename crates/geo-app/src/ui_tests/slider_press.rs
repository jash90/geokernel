//! The undo step of a press on a slider that is fixed in its place, when what
//! the press held goes before the button is up.

use super::ggbscript::{allow_scripts, numbers};
use super::*;
use crate::geom::ToEgui;
use geo_kernel::kernel::control::{encode_text, GGBSCRIPT, UPDATE};

/// A slider fixed in its place, and a place beside its knob.
const FIXED_SLIDER: &str = "a = Slider(0, 10, 0.1)\n\
    $sliderStyle(_61, true, 80, 100, 200, true, true, _, _)\nn = 3\nB = (-3, -2)\n";

fn beside_the_knob(h: &Harness<'_, App>) -> Pos2 {
    h.state().view.unwrap().0.egui().min + egui::vec2(240.0, 100.0)
}

/// Two changes of n after a press of the slider that set it to `a`, and the
/// undo of all three. The undo of the first change takes the press back too.
fn undo_a_press_and_two_changes(h: &mut Harness<'_, App>, a: f64) {
    assert_eq!(numbers(h, ["a"]), [a]);
    assert!(!h.state().wb.gesture_open(), "the press never ends");
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    let n = h.state().wb.construction().id("n").unwrap();
    for value in [4.0, 5.0] {
        assert!(h.state_mut().wb.set_number(n, value));
    }
    assert_eq!(h.state().wb.undo_depth(), (3, 0));
    for want in [[a, 4.0], [0.0, 3.0], [0.0, 3.0]] {
        undo(h);
        assert_eq!(numbers(h, ["a", "n"]), want);
    }
}

/// The press leaves the tool, which takes its first point back; the rest is
/// as with the move tool.
#[test]
fn a_press_on_a_slider_that_leaves_a_started_tool_is_one_step() {
    for (started, dragged) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut h = harness(FIXED_SLIDER);
        if started {
            h.state_mut().select_tool(Tool::Segment);
            click(&mut h, world(1.0, 1.0));
            assert_eq!(labels(&h), ["a", "n", "B", "A"]);
        }
        let at = beside_the_knob(&h);
        if dragged {
            drag(&mut h, at, at - egui::vec2(60.0, 0.0));
        } else {
            click(&mut h, at);
        }
        assert_eq!(labels(&h), ["a", "n", "B"]);
        undo_a_press_and_two_changes(&mut h, if dragged { 5.0 } else { 0.1 });
    }
}

/// A deletion rebuilds the construction while the button is down, and an empty
/// selection lets go of the slider.
#[test]
fn a_press_on_a_slider_whose_script_lets_go_of_it_ends() {
    for (line, left) in [("Delete(B)", 2), ("SelectObjects()", 3)] {
        let fields = ["a", GGBSCRIPT, UPDATE, line].map(encode_text);
        let script = format!("{FIXED_SLIDER}$objectScripts({})", fields.join(", "));
        let mut h = harness(&script);
        allow_scripts(&mut h);
        let at = beside_the_knob(&h);
        click(&mut h, at);
        assert_eq!(labels(&h).len(), left, "{line}");
        undo_a_press_and_two_changes(&mut h, 0.1);
    }
}
