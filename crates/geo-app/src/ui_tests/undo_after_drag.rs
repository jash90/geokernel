//! A drag with the mouse and the steps around it, with the real pointer. The
//! chains of steps and the documents they end in are recorded from the
//! reference; `undo_after_drag_tests` of the workbench has more of them.

use super::ggbscript::{allow_scripts, numbers};
use super::*;
use geo_kernel::kernel::control::{encode_text, DRAG_END, GGBSCRIPT};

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
    let steps: [(fn(&mut Harness<'_, App>), _, usize); 4] = [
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

#[test]
fn a_short_drag_of_a_slider_is_a_step() {
    let mut h = harness("a = Slider(0, 8, 0.5)");
    let knob = at(ALGEBRA_WIDTH + SPLITTER + 38.0, TOOLBAR_HEIGHT + 58.0);
    drag(&mut h, knob, knob + egui::vec2(8.0, 0.0));
    let a = numbers(&h, ["a"]);
    assert_ne!(a, [0.0], "the drag moved the knob");
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    undo(&mut h);
    assert_eq!(numbers(&h, ["a"]), [0.0]);
    redo(&mut h);
    assert_eq!(numbers(&h, ["a"]), a);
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
    let steps: [(fn(&mut Harness<'_, App>), _, Vec<usize>); 4] = [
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
    let steps: [(fn(&mut Harness<'_, App>), _, Vec<usize>); 6] = [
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
