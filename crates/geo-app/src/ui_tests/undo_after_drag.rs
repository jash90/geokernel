//! A drag with the mouse and the steps around it, with the real pointer. The
//! chains of steps and the documents they end in are recorded from the
//! reference; `undo_after_drag_tests` of the workbench has more of them.

use super::ggbscript::{allow_scripts, numbers};
use super::*;
use geo_kernel::kernel::control::{encode_text, DRAG_END, GGBSCRIPT, UPDATE};

type Step = fn(&mut Harness<'_, App>);
/// A label with the coordinates of its point.
type Place = (&'static str, f64, f64);

/// Counts in `k` the runs of the script that the end of a drag of B starts.
fn counted(script: &str) -> Harness<'static, App> {
    let fields = ["B", GGBSCRIPT, DRAG_END, "SetValue(k, k + 1)"]
        .map(encode_text)
        .join(", ");
    let mut h = harness(&format!("k = 0\n{script}\n$objectScripts({fields})"));
    allow_scripts(&mut h);
    h
}

/// Types a line into the input row under `rows` free objects and leaves it.
fn typed(h: &mut Harness<'_, App>, rows: f32, line: &str) {
    type_command(h, rows * ROW, line);
    h.key_press(egui::Key::Escape);
    h.run();
}

#[test]
fn the_undo_of_a_typed_line_takes_the_drag_before_it_back_too() {
    let mut h = harness("A = (0, 0)\nB = (2, 0)");
    drag(&mut h, world(0.0, 0.0), world(1.0, 1.0));
    typed(&mut h, 2.0, "Z = (-4, 3)");
    assert_eq!(h.state().wb.undo_depth(), (2, 0));
    let steps: [(Step, _, usize); 4] = [
        (undo, (0.0, 0.0), 2),
        (undo, (0.0, 0.0), 2),
        (redo, (1.0, 1.0), 2),
        (redo, (1.0, 1.0), 3),
    ];
    for (n, (step, a, objects)) in steps.into_iter().enumerate() {
        step(&mut h);
        assert_eq!((point(&h, "A"), labels(&h).len()), (a, objects), "{n}");
    }
}

/// A drag of the knob by a few pixels, and a click beside the knob of a slider
/// that is fixed in its place, which takes it one step on.
#[test]
fn a_short_drag_and_a_click_of_a_slider_are_steps() {
    fn on_slider(x: f32) -> Pos2 {
        at(ALGEBRA_WIDTH + SPLITTER + x, TOOLBAR_HEIGHT + 58.0)
    }
    let short: Step = |h| drag(h, on_slider(138.0), on_slider(142.0));
    let up: Step = |h| click(h, on_slider(188.0));
    let down: Step = |h| click(h, on_slider(88.0));
    let before_a_step = |change: Step, a: f64| -> [(Step, f64, bool); 6] {
        [
            (change, a, false),
            (type_z, a, true),
            (undo, 0.0, false),
            (undo, 0.0, false),
            (redo, a, false),
            (redo, a, true),
        ]
    };
    let one_by_one: [(Step, f64, bool); 6] = [
        (up, 0.1, false),
        (down, 0.0, false),
        (undo, 0.1, false),
        (undo, 0.0, false),
        (redo, 0.1, false),
        (redo, 0.0, false),
    ];
    for (fixed, steps) in [
        (false, before_a_step(short, 0.2)),
        (true, before_a_step(up, 0.1)),
        (true, one_by_one),
    ] {
        let style = format!("$sliderStyle(_61, true, 38, 58, 200, true, {fixed}, _, _)");
        let mut h = harness(&format!("a = Slider(-5, 5, 0.1)\n{style}"));
        for (n, (step, a, typed)) in steps.into_iter().enumerate() {
            step(&mut h);
            let z = h.state().wb.construction().id("Z").is_some();
            assert_eq!((numbers(&h, ["a"]), z), ([a], typed), "{fixed}: {n}");
        }
    }
}

/// Such a gesture gives its step up at its end, and only a stored step marks
/// the document as changed (`saved_turn`, `saved_short_drag` and
/// `saved_point_click_with_movement` of the recorded steps).
#[test]
fn a_gesture_that_is_no_step_does_not_ask_for_saving() {
    let turn: Step = |h| {
        h.state_mut().select_tool(Tool::MoveRotate);
        click(h, world(0.0, 0.0));
        drag(h, world(2.0, 0.0), world(0.0, 2.0));
    };
    let short: Step = |h| drag(h, world(3.3, 1.3), world(3.3, 1.3) + egui::vec2(6.0, 0.0));
    let shaky: Step = |h| use_point_tool(h, world(-3.0, 1.0), egui::vec2(4.0, -2.0));
    let deleted: Step = |h| drag(h, world(2.0, 0.0), world(3.0, 1.0));
    for (n, gesture) in [turn, short, shaky, deleted].into_iter().enumerate() {
        let fields = ["B", GGBSCRIPT, DRAG_END, "Delete(B)"].map(encode_text);
        let script = format!("$objectScripts({})", fields.join(", "));
        let mut h = harness(&format!("A = (0, 0)\nB = (2, 0)\nC = (3.3, 1.3)\n{script}"));
        allow_scripts(&mut h);
        assert!(h.state().is_saved());
        gesture(&mut h);
        assert_eq!(h.state().wb.undo_depth(), (0, 0), "{n}");
        assert!(h.state().is_saved(), "{n}");
    }
}

#[test]
fn only_a_drag_runs_the_drag_end_script_and_a_turn_does_not() {
    let mut h = counted("A = (0, 0)\nB = (2, 0)");
    h.state_mut().select_tool(Tool::MoveRotate);
    click(&mut h, world(0.0, 0.0));
    drag(&mut h, world(2.0, 0.0), world(0.0, 2.0));
    let (x, y) = point(&h, "B");
    assert!(x.abs() < 1e-9 && (y - 2.0).abs() < 1e-9, "B turned");
    assert_eq!(numbers(&h, ["k"]), [0.0]);
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
    h.state_mut().select_tool(Tool::Move);
    drag(&mut h, world(0.0, 2.0), world(1.0, 2.0));
    assert_eq!(numbers(&h, ["k"]), [1.0]);
}

#[test]
fn a_dragged_label_goes_back_with_the_undo_of_the_next_step() {
    let mut h = harness("A = (1, 1)");
    let on_label = world(1.0, 1.0) + egui::vec2(10.0, -16.0);
    drag(&mut h, on_label, on_label + egui::vec2(40.0, 30.0));
    let offset = |h: &Harness<'_, App>| {
        let wb = &h.state().wb;
        wb.label_offset(wb.construction().id("A").unwrap())
    };
    assert_eq!(offset(&h), Some((40.0, 30.0)));
    typed(&mut h, 1.0, "Z = (-4, 3)");
    undo(&mut h);
    assert_eq!((offset(&h), labels(&h).len()), (None, 1));
    redo(&mut h);
    assert_eq!((offset(&h), labels(&h).len()), (Some((40.0, 30.0)), 2));
}

/// Where A is, and the number of lines of every pen stroke.
fn drawing(h: &Harness<'_, App>) -> ((f64, f64), Vec<usize>) {
    let c = h.state().wb.construction();
    let strokes = c.ids().filter_map(|id| c.stroke(id));
    let lines = strokes.map(|stroke| stroke.runs(8).len()).collect();
    (point(h, "A"), lines)
}

/// Draws a stroke of the pen at the height `y`.
fn draw(h: &mut Harness<'_, App>, y: f64) {
    h.state_mut().select_tool(Tool::PenStroke);
    drag(h, world(-3.0, y), world(-1.0, y));
}

#[test]
fn a_drag_and_a_stroke_of_the_pen_are_undone_one_by_one() {
    let mut h = harness("A = (0, 0)");
    drag(&mut h, world(0.0, 0.0), world(1.0, 1.0));
    draw(&mut h, 2.0);
    let (from, to) = ((0.0, 0.0), (1.0, 1.0));
    assert_eq!(drawing(&h), (to, vec![1]));
    let steps: [(Step, _, Vec<usize>); 4] = [
        (undo, to, vec![]),
        (undo, from, vec![]),
        (redo, to, vec![]),
        (redo, to, vec![1]),
    ];
    for (n, (step, a, lines)) in steps.into_iter().enumerate() {
        step(&mut h);
        assert_eq!(drawing(&h), (a, lines), "{n}");
    }
}

#[test]
fn the_undo_of_the_eraser_draws_the_stroke_again_and_takes_a_drag_back() {
    let mut h = harness("A = (0, 0)");
    draw(&mut h, 2.0);
    h.state_mut().select_tool(Tool::Move);
    drag(&mut h, world(0.0, 0.0), world(1.0, 1.0));
    h.state_mut().select_tool(Tool::Delete);
    drag(&mut h, world(-2.0, 1.0), world(-2.0, 3.0));
    let (from, to) = ((0.0, 0.0), (1.0, 1.0));
    assert_eq!(drawing(&h), (to, vec![]));
    assert_eq!(h.state().wb.undo_depth(), (3, 0));
    let steps: [(Step, _, Vec<usize>); 6] = [
        (undo, from, vec![1]),
        (undo, from, vec![1]),
        (undo, from, vec![]),
        (redo, from, vec![1]),
        (redo, to, vec![1]),
        (redo, to, vec![]),
    ];
    for (n, (step, a, lines)) in steps.into_iter().enumerate() {
        step(&mut h);
        assert_eq!(drawing(&h), (a, lines), "{n}");
    }
}

/// The pen adds a stroke that follows at once to the one before it, also when
/// an undo between them took a line off that stroke. An undo that took the
/// whole stroke ends that.
#[test]
fn a_stroke_at_once_after_an_undo_goes_on_with_the_stroke_that_is_left() {
    let mut h = harness("A = (0, 0)");
    let next = |h: &mut Harness<'_, App>, released: f64| {
        let line = vec![(-3.0, 1.0), (-1.0, 1.0)];
        crate::canvas::finish_pen_stroke(h.state_mut(), line, released + 0.5, released + 0.6);
    };
    draw(&mut h, 2.0);
    let (.., released) = h.state().pen_group.unwrap();
    undo(&mut h);
    assert!(drawing(&h).1.is_empty());
    next(&mut h, released);
    assert_eq!(drawing(&h).1, [1], "a new stroke");
    next(&mut h, released + 0.6);
    assert_eq!(drawing(&h).1, [2]);
    undo(&mut h);
    assert_eq!(drawing(&h).1, [1]);
    next(&mut h, released + 1.2);
    assert_eq!(drawing(&h).1, [2], "added to the stroke that is left");
    undo(&mut h);
    assert_eq!(drawing(&h).1, [1]);
    redo(&mut h);
    assert_eq!(drawing(&h).1, [2]);
}

const A: Place = ("A", 0.0, 0.0);
const DRAGGED: Place = ("A", 1.0, 1.0);
const Z: Place = ("Z", -4.0, 3.0);

fn drag_a(h: &mut Harness<'_, App>) {
    drag(h, world(0.0, 0.0), world(1.0, 1.0));
}

fn type_z(h: &mut Harness<'_, App>) {
    h.state_mut().wb.run_line("Z = (-4, 3)").unwrap();
}

/// Presses the point tool at `from`, drags by `by` pixels and takes the move
/// tool again.
fn use_point_tool(h: &mut Harness<'_, App>, from: Pos2, by: egui::Vec2) {
    h.state_mut().select_tool(Tool::Point);
    drag(h, from, from + by);
    h.state_mut().select_tool(Tool::Move);
}

/// Plays the steps on the point A and compares the points after each one.
fn check(steps: &[(Step, &[Place])]) {
    let mut h = harness("A = (0, 0)");
    for (n, (step, expected)) in steps.iter().enumerate() {
        step(&mut h);
        let shown = labels(&h);
        let places = shown.iter().map(|label| (label.as_str(), point(&h, label)));
        let shown: Vec<_> = places.map(|(label, (x, y))| (label, x, y)).collect();
        assert_eq!(shown, *expected, "after step {}", n + 1);
    }
}

#[test]
fn a_new_point_and_its_drag_with_the_point_tool_are_one_step() {
    const B: Place = ("B", -2.0, 2.0);
    let new: Step = |h| use_point_tool(h, world(-3.0, 1.0), egui::vec2(50.0, -50.0));
    check(&[
        (new, &[A, B]),
        (type_z, &[A, B, Z]),
        (undo, &[A, B]),
        (undo, &[A]),
        (redo, &[A, B]),
        (redo, &[A, B, Z]),
    ]);
    check(&[
        (drag_a, &[DRAGGED]),
        (new, &[DRAGGED, B]),
        (undo, &[A]),
        (undo, &[A]),
        (redo, &[DRAGGED]),
        (redo, &[DRAGGED, B]),
    ]);
}

#[test]
fn a_point_that_the_point_tool_finds_is_dragged_as_with_the_move_tool() {
    const FURTHER: Place = ("A", 2.0, 2.0);
    let found: Step = |h| use_point_tool(h, world(1.0, 1.0), egui::vec2(50.0, -50.0));
    check(&[
        (drag_a, &[DRAGGED]),
        (found, &[FURTHER]),
        (undo, &[DRAGGED]),
        (undo, &[A]),
        (redo, &[DRAGGED]),
        (redo, &[FURTHER]),
    ]);
}

/// The reference stores nothing for a click of the point tool whose pointer
/// moves by a pixel or more.
#[test]
fn a_shaky_click_of_the_point_tool_is_no_step() {
    const B: Place = ("B", -3.0, 1.0);
    let shaky: Step = |h| use_point_tool(h, world(-3.0, 1.0), egui::vec2(4.0, -2.0));
    check(&[
        (shaky, &[A, B]),
        (undo, &[A, B]),
        (type_z, &[A, B, Z]),
        (undo, &[A]),
        (undo, &[A]),
        (redo, &[A, B, Z]),
    ]);
    check(&[
        (drag_a, &[DRAGGED]),
        (shaky, &[DRAGGED, B]),
        (undo, &[A, B]),
        (undo, &[A, B]),
        (redo, &[DRAGGED, B]),
    ]);
    check(&[
        (type_z, &[A, Z]),
        (shaky, &[A, Z, B]),
        (undo, &[A]),
        (redo, &[A, Z]),
        (redo, &[A, Z]),
    ]);
}

/// Escape takes the drag back but not the point that the press made.
#[test]
fn escape_in_the_drag_of_a_new_point_leaves_the_point_and_its_step() {
    let mut h = harness("A = (0, 0)");
    h.state_mut().select_tool(Tool::Point);
    let from = world(-3.0, 1.0);
    moved(&mut h, from);
    button(&mut h, from, true);
    for n in 1..=5 {
        moved(&mut h, from + egui::vec2(10.0, -10.0) * n as f32);
    }
    assert_eq!(point(&h, "B"), (-2.0, 2.0));
    h.key_press(egui::Key::Escape);
    h.run();
    button(&mut h, world(-2.0, 2.0), false);
    assert_eq!(point(&h, "B"), (-3.0, 1.0));
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    undo(&mut h);
    assert_eq!(labels(&h), ["A"]);
}

/// The reference stores the drag of a point that ends outside the drawing as
/// any other drag.
#[test]
fn a_drag_that_ends_outside_the_drawing_is_a_step() {
    const EDGE: Place = ("A", -10.0, 0.0);
    let out: Step = |h| {
        let from = world(0.0, 0.0);
        drag(h, from, egui::pos2(ALGEBRA_WIDTH / 2.0, from.y));
    };
    check(&[(out, &[EDGE]), (undo, &[A]), (redo, &[EDGE])]);
    check(&[
        (out, &[EDGE]),
        (type_z, &[EDGE, Z]),
        (undo, &[A]),
        (undo, &[A]),
        (redo, &[EDGE]),
        (redo, &[EDGE, Z]),
    ]);
}

/// Undoes the step after a drag of the point A, then the drag, and does both
/// again: `changed` tells whether the step is there.
fn undo_leaves_the_drag(h: &mut Harness<'_, App>, changed: impl Fn(&App) -> bool) {
    let shown = |h: &Harness<'_, App>| (point(h, "A"), changed(h.state()));
    assert_eq!(shown(h), ((1.0, 1.0), true));
    undo(h);
    assert_eq!(shown(h), ((1.0, 1.0), false));
    undo(h);
    assert_eq!(shown(h), ((0.0, 0.0), false));
    redo(h);
    assert_eq!(shown(h), ((1.0, 1.0), false));
    redo(h);
    assert_eq!(shown(h), ((1.0, 1.0), true));
}

/// The desktop of the reference has no number to drag in its list.
#[test]
fn a_drag_of_a_number_in_the_list_is_undone_by_itself() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness("A = (0, 0)\na = 1");
    drag_a(&mut h);
    let field = h.get_by_label("Wartość a").rect().center();
    drag(&mut h, field, field + egui::vec2(60.0, 0.0));
    undo_leaves_the_drag(&mut h, |app| {
        let c = app.wb.construction();
        c.value(c.id("a").unwrap()) != geo_kernel::Value::Number(1.0)
    });
}

/// The reference stores no step for the two fingers.
#[test]
fn a_circle_pulled_with_two_fingers_is_undone_by_itself() {
    use egui::TouchPhase::{End, Move, Start};
    let mut h = harness("A = (0, 0)\nP = (3, 0)\nQ = (5, 0)\nc = Circle(P, Q)");
    drag_a(&mut h);
    let touch = |h: &mut Harness<'_, App>, id, phase, pos| {
        h.input_mut().events.push(egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(id),
            phase,
            pos,
            force: None,
        });
        h.run();
    };
    let [first, second] = [world(3.0, 2.0), world(3.0, -2.0)];
    touch(&mut h, 0, Start, first);
    moved(&mut h, first);
    button(&mut h, first, true);
    touch(&mut h, 1, Start, second);
    for i in 1..=4 {
        touch(&mut h, 1, Move, second + egui::vec2(0.0, 10.0 * i as f32));
    }
    touch(&mut h, 1, End, second + egui::vec2(0.0, 40.0));
    touch(&mut h, 0, End, first);
    button(&mut h, first, false);
    undo_leaves_the_drag(&mut h, |app| {
        let c = app.wb.construction();
        c.value(c.id("Q").unwrap()) != geo_kernel::Value::Point { x: 5.0, y: 0.0 }
    });
}

#[test]
fn every_selected_object_runs_its_script_at_the_undo_of_their_drag() {
    let count = |label: &str, number: &str| {
        let line = format!("SetValue({number}, {number} + 1)");
        let fields = [label, GGBSCRIPT, UPDATE, &line].map(encode_text);
        format!("$objectScripts({})", fields.join(", "))
    };
    let segments = "A = (0, 0)\nB = (2, 0)\nC = (0, -1)\nE = (2, -1)\n\
                    s = Segment(A, B)\nt = Segment(C, E)";
    let scripts = [count("s", "k"), count("t", "l")].join("\n");
    let mut h = harness(&format!("k = 0\nl = 0\n{segments}\n{scripts}"));
    allow_scripts(&mut h);
    let select = h.state_mut().wb.run_line("SelectObjects(s, t)");
    assert_eq!(select, Ok(()));
    h.run();
    drag(&mut h, world(1.0, 0.0), world(2.0, 1.0));
    let dragged = numbers(&h, ["k", "l"]);
    // the two ends move it, then its own line is read again
    for (step, e, runs) in [(undo as Step, (2.0, -1.0), 4.0), (redo, (3.0, 0.0), 8.0)] {
        step(&mut h);
        assert_eq!(point(&h, "E"), e);
        assert_eq!(numbers(&h, ["k", "l"]), dragged.map(|n| n + runs));
    }
}
