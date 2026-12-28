//! The animation of sliders and points in the drawing: the play button, the
//! pacing of the frames, a drag while a point plays and undo after frames.

use crate::headless::{press, Headless, Profile};
use crate::workbench::Workbench;
use eframe::egui::{Event, PointerButton, Pos2};
use geo_app_core::properties::Field;
use geo_app_core::text::{self, Label};
use geo_kernel::{Id, Value};
use std::time::Duration;

const DT: f64 = 1.0 / 30.0;

fn slider_value(h: &Headless) -> f64 {
    number(h, "a")
}

fn number(h: &Headless, label: &str) -> f64 {
    let c = h.app.wb.construction();
    match c.value(c.id(label).unwrap()) {
        geo_kernel::Value::Number(v) => v,
        v => panic!("{v:?}"),
    }
}

fn point(h: &Headless, label: &str) -> (f64, f64) {
    let c = h.app.wb.construction();
    match c.value(c.id(label).unwrap()) {
        Value::Point { x, y } => (x, y),
        v => panic!("{v:?}"),
    }
}

/// The window position of the world point `(x, y)`.
fn screen(h: &Headless, x: f64, y: f64) -> Pos2 {
    let (rect, transform) = h.app.view.expect("a frame ran");
    let (sx, sy) = transform.world_to_screen(x, y);
    Pos2::new(rect.min.x + sx as f32, rect.min.y + sy as f32)
}

fn drag(h: &mut Headless, from: Pos2, to: Pos2) {
    h.frame(
        DT,
        vec![
            Event::PointerMoved(from),
            press(from, PointerButton::Primary, true),
        ],
    );
    for i in 1..=10 {
        let at = from + (to - from) * (i as f32 / 10.0);
        h.frame(DT, vec![Event::PointerMoved(at)]);
    }
    h.frame(DT, vec![press(to, PointerButton::Primary, false)]);
}

fn click_button(h: &mut Headless, label: &str) {
    let button = h
        .widgets()
        .into_iter()
        .find(|w| w.label == label)
        .unwrap_or_else(|| panic!("no `{label}` button"));
    let at = button.rect.center();
    h.frame(
        DT,
        vec![
            Event::PointerMoved(at),
            press(at, PointerButton::Primary, true),
        ],
    );
    h.frame(DT, vec![press(at, PointerButton::Primary, false)]);
}

/// The properties dialog's Animation On checkbox: a journaled edit, so undo
/// reverts it.
fn animate(wb: &mut Workbench, label: &str) -> Id {
    let id = wb.construction().id(label).unwrap();
    wb.edit_property(&[label.to_owned()], Field::Animating, "true", None)
        .unwrap();
    id
}

#[test]
fn the_play_button_pauses_and_plays_the_animation() {
    let wb = Workbench::from_script("f(x) = x\ng = SlowPlot(f)").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    for _ in 0..10 {
        h.frame(DT, vec![]);
    }
    assert!(h.app.wb.is_animating());
    assert!(slider_value(&h) > 0.0);
    click_button(&mut h, text::label(Label::PauseAnimation));
    assert!(!h.app.wb.is_animating());
    let paused = slider_value(&h);
    for _ in 0..10 {
        h.frame(DT, vec![]);
    }
    assert_eq!(slider_value(&h), paused);
    click_button(&mut h, text::label(Label::PlayAnimation));
    assert!(h.app.wb.is_animating());
    for _ in 0..10 {
        h.frame(DT, vec![]);
    }
    assert!(slider_value(&h) > paused);
}

#[test]
fn no_play_button_shows_without_an_animation() {
    let wb = Workbench::from_script("f(x) = x").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    h.frame(DT, vec![]);
    let names = [Label::PlayAnimation, Label::PauseAnimation].map(text::label);
    assert!(!h
        .widgets()
        .iter()
        .any(|w| names.contains(&w.label.as_str())));
}

#[test]
fn a_point_on_a_path_plays_and_pauses_with_the_button() {
    let script = "M = (1, 0)\nA = (2, 0)\nc = Circle(M, A)\nP = Point(c)\nq = PathParameter(P)";
    let wb = Workbench::from_script(script).unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    h.frame(DT, vec![]);
    animate(&mut h.app.wb, "P");
    assert!(h.app.wb.is_animating() && h.app.wb.has_animation());
    for _ in 0..75 {
        h.frame(DT, vec![]);
    }
    // a quarter of the way round the circle, from the point (0, 0)
    let (x, y) = point(&h, "P");
    assert!((x - 1.0).abs() < 1e-9 && (y + 1.0).abs() < 1e-9, "{x} {y}");
    click_button(&mut h, text::label(Label::PauseAnimation));
    assert!(!h.app.wb.is_animating());
    let paused = point(&h, "P");
    for _ in 0..10 {
        h.frame(DT, vec![]);
    }
    assert_eq!(point(&h, "P"), paused);
    click_button(&mut h, text::label(Label::PlayAnimation));
    assert!(h.app.wb.is_animating());
    for _ in 0..10 {
        h.frame(DT, vec![]);
    }
    assert_ne!(point(&h, "P"), paused);
}

/// The reference draws no button while every animated object has a speed
/// that is a number object or an expression.
#[test]
fn no_play_button_shows_while_the_speed_is_a_number_object() {
    let wb = Workbench::from_script("b = Slider(0, 2)\na = Slider(0, 10, 0.1, b)").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    h.frame(DT, vec![]);
    let [a, b] = ["a", "b"].map(|label| h.app.wb.construction().id(label).unwrap());
    animate(&mut h.app.wb, "a");
    assert!(h.app.wb.is_animating());
    assert!(!h.app.wb.has_animation());
    let names = [Label::PlayAnimation, Label::PauseAnimation].map(text::label);
    assert!(!h
        .widgets()
        .iter()
        .any(|w| names.contains(&w.label.as_str())));
    for _ in 0..3 {
        h.frame(DT, vec![]);
    }
    assert_eq!(slider_value(&h), 0.0);
    // the speed is read on every frame
    assert!(h.app.wb.set_number(b, 1.0));
    for _ in 0..3 {
        h.frame(DT, vec![]);
    }
    assert_eq!(slider_value(&h), 0.1);
    assert!(h.app.wb.set_number(b, 2.0));
    for _ in 0..3 {
        h.frame(DT, vec![]);
    }
    assert_eq!(slider_value(&h), 0.3);
    // the edit that started the animation keeps the speed object
    assert_eq!(h.app.wb.construction().animation_speed_object(a), Some(b));
    // a constant speed brings the button back
    h.app
        .wb
        .edit_property(&["a".to_owned()], Field::AnimationSpeed, "3", None)
        .unwrap();
    assert!(h.app.wb.has_animation());
}

/// Dragging a point does not stop the animation in the reference: the point
/// goes on from where the drag put it.
#[test]
fn dragging_a_point_moves_where_its_animation_goes_on_from() {
    let script = "M = (1, 0)\nA = (2, 0)\nc = Circle(M, A)\nP = Point(c)\nq = PathParameter(P)";
    let wb = Workbench::from_script(script).unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    h.frame(DT, vec![]);
    animate(&mut h.app.wb, "P");
    for _ in 0..10 {
        h.frame(DT, vec![]);
    }
    click_button(&mut h, text::label(Label::PauseAnimation));
    let (x, y) = point(&h, "P");
    let (from, to) = (screen(&h, x, y), screen(&h, 1.0, 2.0));
    drag(&mut h, from, to);
    let (x, y) = point(&h, "P");
    assert!((x - 1.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9, "{x} {y}");
    assert!((number(&h, "q") - 0.75).abs() < 1e-9);
    click_button(&mut h, text::label(Label::PlayAnimation));
    for _ in 0..10 {
        h.frame(DT, vec![]);
    }
    assert!((number(&h, "q") - 0.7833333333333333).abs() < 1e-9);
}

#[test]
fn undo_after_frames_keeps_the_animation_playing() {
    let mut wb = Workbench::from_script("a = Slider(0, 10)\nb = 2 a").unwrap();
    animate(&mut wb, "a");
    for _ in 0..20 {
        wb.animate(30.0);
    }
    let a = wb.construction().id("a").unwrap();
    assert_eq!(wb.construction().value(a), Value::Number(0.67));
    wb.run_line("c = 3").unwrap();
    // AnimatingModel stored the start of playback. The frames do
    // not add checkpoints. Undo reads the position of that start.
    assert!(wb.undo());
    assert!(wb.is_animating());
    assert_eq!(wb.construction().value(a), Value::Number(0.0));
    assert!(wb.construction().id("c").is_none());
    assert_eq!(wb.undo_depth(), (1, 1));
    for _ in 0..5 {
        wb.animate(30.0);
    }
    assert_eq!(wb.construction().value(a), Value::Number(0.17));
    assert!(wb.redo());
    assert_eq!(wb.construction().value(a), Value::Number(0.67));
    assert!(wb.construction().id("c").is_some());
    assert!(wb.is_animating());
    // undoing the Animation On edit stops the animation
    assert!(wb.undo());
    assert!(wb.undo());
    assert!(!wb.is_animating());
    assert!(!wb.construction().animation_running());
}

/// A condition to show an object follows the slider in every frame in which
/// it changes.
#[test]
fn a_visibility_condition_follows_an_animated_slider() {
    let mut wb = Workbench::from_script("a = Slider(0, 10)\nP = (1, 1)").unwrap();
    let p = wb.construction().id("P").unwrap();
    wb.edit_property(&["P".to_owned()], Field::Condition, "a > 5", None)
        .unwrap();
    animate(&mut wb, "a");
    assert!(!wb.is_visible(p));
    for _ in 0..150 {
        wb.animate(30.0);
    }
    assert!(!wb.is_visible(p));
    for _ in 0..2 {
        wb.animate(30.0);
    }
    assert!(wb.is_visible(p));
}

/// The dynamic colour of an object reads the slider in every frame.
#[test]
fn a_dynamic_color_follows_an_animated_slider() {
    let mut wb = Workbench::from_script("a = Slider(0, 1)\nP = (1, 1)").unwrap();
    let p = wb.construction().id("P").unwrap();
    wb.edit_property(&["P".to_owned()], Field::DynamicRed, "2 a", None)
        .unwrap();
    animate(&mut wb, "a");
    let red = |wb: &Workbench| wb.palette().color(p).r;
    assert_eq!(red(&wb), 0);
    for _ in 0..150 {
        wb.animate(30.0);
    }
    assert_eq!(red(&wb), 255);
}

/// A locus on an animated slider is drawn again in every frame.
#[test]
fn a_locus_on_an_animated_slider_is_drawn_in_every_frame() {
    let wb = Workbench::from_script(
        "a = Slider(0, 3)\nA = (a, 0)\nB = (0, a)\nM = Midpoint(A, B)\nloc = Locus(M, a)",
    )
    .unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    h.frame(DT, vec![]);
    animate(&mut h.app.wb, "a");
    let frames = h.frames();
    let shapes = h.frame_stats().shapes.shapes;
    assert!(shapes > 0);
    for _ in 0..37 {
        h.frame(DT, vec![]);
    }
    assert_eq!(h.frames(), frames + 37);
    assert!(slider_value(&h) > 0.3);
    // the locus is among the shapes of the last frame too
    assert!(h.frame_stats().shapes.shapes >= shapes);
}

#[test]
fn the_frame_rate_follows_the_work_of_the_frames() {
    let wb = Workbench::from_script("f(x) = x\ng = SlowPlot(f)").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    h.frame(DT, vec![]);
    assert_eq!(h.app.animation_frame_rate, Some(30.0));
    // a frame of 100 ms of work allows 8 frames a second
    h.app.animation_work = Some(Duration::from_millis(100));
    h.frame(DT, vec![]);
    assert_eq!(h.app.animation_frame_rate, Some(8.0));
    // the timer waits that long between frames
    let repaint = h.frame(DT, vec![]);
    assert!(matches!(repaint, crate::headless::Repaint::After(ms) if ms > 33.0));
    // a frame of little work brings the rate back to the top
    // (the frames of this test took as long as the machine needed)
    h.app.animation_work = Some(Duration::from_millis(1));
    h.frame(0.2, vec![]);
    assert_eq!(h.app.animation_frame_rate, Some(30.0));
}

/// The end of a drag and the frames of an animation run the scripts of the
/// document, one undo step each.
#[test]
fn a_drag_and_an_animation_run_the_scripts_of_the_document() {
    let script = "A = (1, 1)\nn = 0\nm = 0\na = Slider(0, 5, 0.01)";
    let mut wb = Workbench::from_script(script).unwrap();
    wb.attach_script("A", "dragEnd", "SetValue(n, n + 1)\nB = A + (1, 0)")
        .unwrap();
    wb.attach_script("a", "update", "SetValue(m, m + 1)")
        .unwrap();
    wb.set_scripts_allowed(true);
    let mut h = Headless::new(wb, None, Profile::Desktop, (1200.0, 800.0), 1.0);
    h.frame(DT, vec![]);
    let depth = h.app.wb.undo_depth().0;
    let (from, to) = (screen(&h, 1.0, 1.0), screen(&h, 2.0, 3.0));
    drag(&mut h, from, to);
    assert_eq!(number(&h, "n"), 1.0);
    let (b, a) = (point(&h, "B"), point(&h, "A"));
    assert!((b.0 - a.0 - 1.0).abs() < 1e-9 && b.1 == a.1 && a.1 > 2.5);
    assert_eq!(h.app.wb.undo_depth().0, depth + 1);
    animate(&mut h.app.wb, "a");
    let depth = h.app.wb.undo_depth().0;
    for _ in 0..5 {
        h.frame(DT, vec![]);
    }
    assert!(number(&h, "m") >= 4.0);
    assert_eq!(h.app.wb.undo_depth().0, depth + 1);
}
