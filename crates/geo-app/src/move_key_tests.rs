//! Keys on the selected objects and the play buttons, in the window.

use crate::headless::{key, press, Headless, Profile};
use crate::workbench::Workbench;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use geo_kernel::Value;

const DT: f64 = 1.0 / 30.0;

fn window(script: &str, selected: &str) -> Headless {
    let wb = Workbench::from_script(script).unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    h.frame(DT, vec![]);
    let id = h.app.wb.construction().id(selected);
    h.app.select_only(id);
    h
}

fn value(h: &Headless, label: &str) -> Value {
    let c = h.app.wb.construction();
    c.value(c.id(label).unwrap())
}

fn click(h: &mut Headless, at: Pos2) {
    let button = PointerButton::Primary;
    h.frame(DT, vec![Event::PointerMoved(at), press(at, button, true)]);
    h.frame(DT, vec![press(at, button, false)]);
}

#[test]
fn a_held_arrow_moves_the_selected_point_in_one_step() {
    let mut h = window("A = (1, 2)", "A");
    let before = h.app.wb.undo_depth().0;
    for _ in 0..4 {
        h.frame(DT, vec![key(Key::ArrowRight, true, Modifiers::NONE)]);
    }
    h.frame(DT, vec![key(Key::ArrowRight, false, Modifiers::NONE)]);
    assert_eq!(value(&h, "A"), Value::Point { x: 1.4, y: 2.0 });
    assert_eq!(h.app.wb.undo_depth().0, before + 1);
    h.frame(DT, vec![key(Key::ArrowUp, true, Modifiers::SHIFT)]);
    assert_eq!(value(&h, "A"), Value::Point { x: 1.4, y: 2.01 });
    assert_eq!(h.app.wb.undo_depth().0, before + 2);
}

#[test]
fn keys_go_to_a_text_field_that_has_the_focus() {
    let mut h = window("A = (1, 2)", "A");
    h.app.focus_input = true;
    for _ in 0..3 {
        h.frame(DT, vec![]);
    }
    h.frame(DT, vec![key(Key::ArrowRight, true, Modifiers::NONE)]);
    h.frame(DT, vec![key(Key::Space, true, Modifiers::NONE)]);
    assert_eq!(value(&h, "A"), Value::Point { x: 1.0, y: 2.0 });
}

#[test]
fn ctrl_plus_zooms_and_steps_no_slider() {
    let mut h = window("a = Slider(0, 5, 1)", "a");
    let before = value(&h, "a");
    h.frame(DT, vec![key(Key::Plus, true, Modifiers::COMMAND)]);
    assert_eq!(value(&h, "a"), before);
    h.frame(DT, vec![key(Key::Plus, true, Modifiers::NONE)]);
    assert_ne!(value(&h, "a"), before);
}

#[test]
fn the_space_bar_plays_the_selected_slider() {
    let mut h = window("a = Slider(0, 5, 1)", "a");
    h.frame(DT, vec![key(Key::Space, true, Modifiers::NONE)]);
    h.frame(DT, vec![key(Key::Space, false, Modifiers::NONE)]);
    assert!(h.app.wb.is_animating());
    h.frame(DT, vec![key(Key::Space, true, Modifiers::NONE)]);
    assert!(!h.app.wb.is_animating());
}

/// The reference hits its button within 27 pixels of the lower left corner.
#[test]
fn the_play_button_sits_in_the_corner_of_the_drawing() {
    let mut h = window("a = Slider(0, 5, 1)", "a");
    let a = h.app.wb.construction().id("a").unwrap();
    h.app.wb.toggle_animation(a).unwrap();
    h.frame(DT, vec![]);
    let view = h.graphics();
    let corner = view.left_bottom();
    for (dx, dy, hits) in [(1.0, -1.0, true), (26.0, -26.0, true), (29.0, -29.0, false)] {
        let running = h.app.wb.is_animating();
        click(&mut h, corner + eframe::egui::vec2(dx, dy));
        assert_eq!(h.app.wb.is_animating() != running, hits, "{dx} {dy}");
    }
}

#[test]
fn a_row_has_a_play_button_for_what_can_animate() {
    let mut h = window("a = Slider(0, 5, 1)\nA = (1, 1)", "A");
    let button = |h: &Headless, label: &str| {
        let name = format!("Animacja: {label}");
        h.widgets().into_iter().find(|w| w.label == name)
    };
    assert!(button(&h, "A").is_none());
    let at = button(&h, "a").expect("the row has a button").rect.center();
    click(&mut h, at);
    assert!(h.app.wb.is_animating());
    click(&mut h, at);
    assert!(!h.app.wb.is_animating());
}
