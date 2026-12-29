//! A drag with the mouse and the steps around it at undo and redo. The
//! reference keeps the whole document after every other step, but only the
//! former and the later place of what a drag moved. Undoing a step loads the
//! last whole document before it, undoing a drag puts back its places. The
//! expected documents are the ones recorded from the reference.

use super::Workbench;
use geo_kernel::algo::stroke::{Segment, StrokePoint};
use geo_kernel::Value;

pub(super) enum Step {
    /// Drags a point to a place.
    Point(&'static str, f64, f64),
    /// Drags an object by its body.
    Body(&'static str, f64, f64),
    /// Drags selected points together.
    Points(&'static [&'static str], f64, f64),
    /// Drags the knob of a slider to a value.
    Number(&'static str, f64),
    /// Drags the label of an object to an offset.
    Label(&'static str, f64, f64),
    /// Turns the second object about the first by a quarter with the tool.
    Turn(&'static str, &'static str),
    /// Presses and releases a point within the threshold of a drag.
    Short(&'static str),
    /// Draws a stroke with the pen.
    Pen,
    /// Draws another one at once, which the pen adds to the first.
    More,
    /// Rubs objects out in one drag of the eraser.
    Rub(&'static [&'static str]),
    Line(&'static str),
    /// One frame of the animations.
    Frame,
    Undo,
    Redo,
}
use Step::{Body, Frame, Label, Line, More, Number, Pen, Point, Redo, Rub, Short, Turn, Undo};

/// The lines typed between the drags of the recordings.
pub(super) const Z: Step = Line("Z = (-4, 3)");
const W: Step = Line("W = (-4, 0)");

pub(super) const POINTS: &str = "A = (0, 0)\nB = (2, 0)";
const COUNTED: &str = "k = 0\nA = (0, 0)";
const SLIDER: &str = "a = Slider(-5, 5, 0.1)";
const COUNTED_SLIDER: &str = "k = 0\na = Slider(-5, 5, 0.1)";
/// Counts the runs of a script.
pub(super) const COUNT: &str = "SetValue(k, k + 1)";

pub(super) fn find(wb: &Workbench, label: &str) -> geo_kernel::Id {
    wb.construction().id(label).unwrap()
}

/// What a short gesture of the pen adds to its stroke: a line, or a dot
/// (`GeoLocusStroke.addSegment`).
pub(super) fn pen_line(from: (f64, f64), to: (f64, f64)) -> [StrokePoint; 2] {
    let at = |(x, y), segment| StrokePoint { x, y, segment };
    [at(from, Segment::Move), at(to, Segment::Line)]
}

pub(super) fn place(wb: &Workbench, label: &str) -> (f64, f64) {
    match wb.construction().value(find(wb, label)) {
        Value::Point { x, y } => (x, y),
        value => panic!("{label} is no point: {value:?}"),
    }
}

/// The labelled objects: points, vectors and numbers with their values, pen
/// strokes with the number of their lines, and the offset of a label that was
/// moved.
pub(super) fn shown(wb: &Workbench) -> String {
    let c = wb.construction();
    let short = |value: f64| (value * 1e9).round() / 1e9 + 0.0;
    let object = |id| {
        let label = c.label(id);
        let value = match c.value(id) {
            Value::Point { x, y } => format!("{label}({}, {})", short(x), short(y)),
            Value::Vector { x, y } => format!("{label}<{}, {}>", short(x), short(y)),
            Value::Number(value) => format!("{label}={}", short(value)),
            _ => match c.stroke(id) {
                Some(stroke) => format!("{label}:{}", stroke.runs(1).len()),
                None => label.to_owned(),
            },
        };
        match wb.label_offset(id) {
            Some((x, y)) => format!("{value}[{x}, {y}]"),
            None => value,
        }
    };
    let named = c
        .ids()
        .filter(|&id| !c.label(id).is_empty() && !c.label(id).starts_with('\0'));
    named.map(object).collect::<Vec<_>>().join(" ")
}

/// What one frame of the window does: the scripts of its changes run after it.
fn frame(wb: &mut Workbench, window: bool, change: impl FnOnce(&mut Workbench)) {
    if window {
        wb.defer_scripts();
    }
    change(wb);
    if window {
        wb.run_deferred_scripts();
    }
}

/// A drag in `moves` equal moves; the button goes up in the frame of the last.
fn drag(
    wb: &mut Workbench,
    label: &str,
    moves: u32,
    window: bool,
    to: impl Fn(&mut Workbench, f64),
) {
    wb.begin_drag(wb.construction().id(label));
    for move_ in 1..=moves {
        let rebuilds = wb.rebuilds();
        frame(wb, window, |wb| {
            if wb.construction().id(label).is_some() {
                to(wb, f64::from(move_) / f64::from(moves));
            }
            if move_ == moves {
                wb.end_drag(wb.construction().id(label), true);
            }
        });
        // the window lets go of the object when a script rebuilt the document
        if window && move_ < moves && wb.rebuilds() != rebuilds {
            wb.end_gesture();
            return;
        }
    }
}

pub(super) fn play(wb: &mut Workbench, step: &Step, moves: u32, window: bool) {
    match *step {
        Point(label, x, y) => {
            let (x0, y0) = place(wb, label);
            drag(wb, label, moves, window, |wb, part| {
                let id = find(wb, label);
                wb.drag_point(id, x0 + (x - x0) * part, y0 + (y - y0) * part);
            });
        }
        Body(label, dx, dy) => {
            let step = (dx / f64::from(moves), dy / f64::from(moves));
            drag(wb, label, moves, window, |wb, _| {
                let points = crate::interact::free_input_points(wb.construction(), find(wb, label));
                wb.translate(&points, step);
            });
        }
        Step::Points(labels, dx, dy) => {
            let step = (dx / f64::from(moves), dy / f64::from(moves));
            drag(wb, labels[0], moves, window, |wb, _| {
                let points: Vec<_> = labels.iter().map(|label| find(wb, label)).collect();
                wb.translate(&points, step);
            });
        }
        Number(label, value) => {
            let Value::Number(from) = wb.construction().value(find(wb, label)) else {
                panic!("{label} is no number");
            };
            drag(wb, label, moves, window, |wb, part| {
                let id = find(wb, label);
                wb.set_number(id, from + (value - from) * part);
            });
        }
        Label(label, x, y) => {
            let id = find(wb, label);
            wb.begin_drag(Some(id));
            wb.set_label_offset(id, (x, y));
            wb.end_drag(None, true);
        }
        Turn(center, label) => {
            let center = place(wb, center);
            let id = find(wb, label);
            wb.begin_drag(Some(id));
            wb.rotate(id, center, std::f64::consts::FRAC_PI_2);
            wb.end_drag(None, false);
        }
        Short(label) => frame(wb, window, |wb| {
            let id = wb.construction().id(label);
            wb.begin_drag(id);
            wb.end_drag(id, false);
        }),
        Pen => {
            let c = wb.construction();
            let new = crate::labels::next_label(geo_kernel::Kind::PenStroke, |label| {
                c.id(label).is_some()
            });
            let line = format!("{new} = PenStroke((-2.1, 2), (-2, 2), (-1.9, 2))");
            wb.run_tool_lines(&[line]).unwrap();
            wb.end_tool_use();
            wb.store_new_stroke(find(wb, &new));
        }
        More => {
            let id = find(wb, "stroke1");
            assert!(wb.extend_pen_path(id, &pen_line((-2.1, 1.6), (-1.9, 1.6))));
        }
        Rub(labels) => frame(wb, window, |wb| {
            wb.begin_rub();
            for label in labels {
                assert!(wb.delete_or_set_undefined(find(wb, label)));
            }
            wb.end_gesture();
        }),
        Line(line) => frame(wb, window, |wb| wb.run_line(line).unwrap()),
        // five frames a second: one step of the slider
        Frame => frame(wb, window, |wb| _ = wb.animate(5.0)),
        Undo => frame(wb, window, |wb| _ = wb.undo()),
        Redo => frame(wb, window, |wb| _ = wb.redo()),
    }
}

pub(super) fn opened(script: &str, attached: &[(&str, &str, &str)]) -> Workbench {
    let mut wb = Workbench::from_script(script).unwrap();
    wb.set_scripts_allowed(true);
    for (label, event, text) in attached {
        wb.attach_script(label, event, text).unwrap();
    }
    wb
}

/// Plays the steps and compares the document after each of them, once with
/// scripts that run at once and once with the frames of the window.
pub(super) fn check(
    script: &str,
    attached: &[(&str, &str, &str)],
    moves: u32,
    steps: &[(Step, &str)],
) {
    for window in [false, true] {
        let mut wb = opened(script, attached);
        for (index, (step, expected)) in steps.iter().enumerate() {
            play(&mut wb, step, moves, window);
            assert_eq!(
                shown(&wb),
                *expected,
                "after step {} (window: {window})",
                index + 1
            );
        }
    }
}

#[test]
fn one_undo_takes_back_a_typed_line_and_the_drag_before_it() {
    let steps = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Z, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0) Z(-4, 3)"),
    ];
    check(POINTS, &[], 1, &steps);
}

#[test]
fn one_undo_takes_back_every_drag_since_the_last_stored_step() {
    let steps = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Point("B", 3.0, 1.0), "A(1, 1) B(3, 1)"),
        (Z, "A(1, 1) B(3, 1) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Redo, "A(1, 1) B(3, 1)"),
        (Redo, "A(1, 1) B(3, 1) Z(-4, 3)"),
    ];
    check(POINTS, &[], 1, &steps);
}

#[test]
fn a_redo_brings_back_the_drag_that_the_last_undo_took() {
    let steps = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Point("B", 3.0, 1.0), "A(1, 1) B(3, 1)"),
        (Z, "A(1, 1) B(3, 1) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(3, 1)"),
    ];
    check(POINTS, &[], 1, &steps);
}

#[test]
fn undo_goes_back_to_the_typed_line_between_two_drags() {
    let steps = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Z, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Point("B", 3.0, 1.0), "A(1, 1) B(3, 1) Z(-4, 3)"),
        (W, "A(1, 1) B(3, 1) Z(-4, 3) W(-4, 0)"),
        (Undo, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Redo, "A(1, 1) B(3, 1) Z(-4, 3)"),
        (Redo, "A(1, 1) B(3, 1) Z(-4, 3) W(-4, 0)"),
    ];
    check(POINTS, &[], 1, &steps);
}

#[test]
fn a_new_step_after_the_undo_loses_the_drag() {
    let steps = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Z, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (W, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
    ];
    check(POINTS, &[], 1, &steps);
}

#[test]
fn two_drags_of_one_point_are_undone_one_by_one() {
    let steps = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Point("A", 2.0, 1.0), "A(2, 1) B(2, 0)"),
        (Undo, "A(1, 1) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Redo, "A(2, 1) B(2, 0)"),
        (Z, "A(2, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(1, 1) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Redo, "A(2, 1) B(2, 0)"),
        (Redo, "A(2, 1) B(2, 0) Z(-4, 3)"),
    ];
    check(POINTS, &[], 1, &steps);
}

#[test]
fn the_knob_of_a_slider_goes_back_like_a_point() {
    let twice = [
        (Number("a", 2.0), "a=2"),
        (Number("a", 3.0), "a=3"),
        (Undo, "a=2"),
        (Undo, "a=0"),
        (Redo, "a=2"),
        (Redo, "a=3"),
        (Z, "a=3 Z(-4, 3)"),
        (Undo, "a=0"),
        (Undo, "a=2"),
        (Undo, "a=0"),
        (Redo, "a=2"),
        (Redo, "a=3"),
        (Redo, "a=3 Z(-4, 3)"),
    ];
    check(SLIDER, &[], 1, &twice);
    let between = [
        (Number("a", 2.0), "a=2"),
        (Z, "a=2 Z(-4, 3)"),
        (Number("a", 3.0), "a=3 Z(-4, 3)"),
        (Undo, "a=2 Z(-4, 3)"),
        (Undo, "a=0"),
        (Undo, "a=0"),
        (Redo, "a=2"),
        (Redo, "a=2 Z(-4, 3)"),
        (Redo, "a=3 Z(-4, 3)"),
    ];
    check(SLIDER, &[], 1, &between);
}

#[test]
fn a_moved_label_belongs_to_the_next_stored_step() {
    let alone = [
        (W, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Label("A", 20.0, -18.0), "A(0, 0)[20, -18] B(2, 0) W(-4, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(2, 0) W(-4, 0)"),
    ];
    check(POINTS, &[], 1, &alone);
    let before_a_step = [
        (W, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Label("A", 20.0, -18.0), "A(0, 0)[20, -18] B(2, 0) W(-4, 0)"),
        (Point("B", 3.0, 0.0), "A(0, 0)[20, -18] B(3, 0) W(-4, 0)"),
        (Z, "A(0, 0)[20, -18] B(3, 0) W(-4, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Undo, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Redo, "A(0, 0) B(3, 0) W(-4, 0)"),
        (Redo, "A(0, 0)[20, -18] B(3, 0) W(-4, 0) Z(-4, 3)"),
    ];
    check(POINTS, &[], 1, &before_a_step);
}

#[test]
fn undoing_a_drag_leaves_a_moved_label_where_it_is() {
    let after_the_drag = [
        (Point("B", 3.0, 0.0), "A(0, 0) B(3, 0)"),
        (Label("A", 20.0, -18.0), "A(0, 0)[20, -18] B(3, 0)"),
        (Undo, "A(0, 0)[20, -18] B(2, 0)"),
        (Redo, "A(0, 0)[20, -18] B(3, 0)"),
    ];
    check(POINTS, &[], 1, &after_the_drag);
    let before_the_drag = [
        (W, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Label("A", 20.0, -18.0), "A(0, 0)[20, -18] B(2, 0) W(-4, 0)"),
        (Point("B", 3.0, 0.0), "A(0, 0)[20, -18] B(3, 0) W(-4, 0)"),
        (Undo, "A(0, 0)[20, -18] B(2, 0) W(-4, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Redo, "A(0, 0) B(3, 0) W(-4, 0)"),
    ];
    check(POINTS, &[], 1, &before_the_drag);
}

#[test]
fn a_turn_keeps_no_step_of_its_own() {
    let after_a_step = [
        (W, "A(0, 0) B(2, 0) W(-4, 0)"),
        (Turn("A", "B"), "A(0, 0) B(0, 2) W(-4, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(2, 0) W(-4, 0)"),
    ];
    check(POINTS, &[], 1, &after_a_step);
    let before_a_step = [
        (Turn("A", "B"), "A(0, 0) B(0, 2)"),
        (Z, "A(0, 0) B(0, 2) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(0, 2) Z(-4, 3)"),
    ];
    check(POINTS, &[], 1, &before_a_step);
    let after_a_drag = [
        (Point("B", 3.0, 0.0), "A(0, 0) B(3, 0)"),
        (Turn("A", "B"), "A(0, 0) B(0, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(3, 0)"),
    ];
    check(POINTS, &[], 1, &after_a_drag);
}

#[test]
fn undoing_a_drag_runs_the_update_script_of_the_point_once() {
    let update = [("A", "update", COUNT)];
    let alone = [
        (Point("A", 1.0, 1.0), "k=5 A(1, 1)"),
        (Point("A", 2.0, 1.0), "k=10 A(2, 1)"),
        (Undo, "k=11 A(1, 1)"),
        (Undo, "k=12 A(0, 0)"),
        (Redo, "k=13 A(1, 1)"),
        (Redo, "k=14 A(2, 1)"),
    ];
    check(COUNTED, &update, 5, &alone);
    let before_a_step = [
        (Point("A", 1.0, 1.0), "k=5 A(1, 1)"),
        (Point("A", 2.0, 1.0), "k=10 A(2, 1)"),
        (Z, "k=10 A(2, 1) Z(-4, 3)"),
        (Undo, "k=0 A(0, 0)"),
        (Undo, "k=1 A(1, 1)"),
        (Undo, "k=2 A(0, 0)"),
        (Redo, "k=3 A(1, 1)"),
        (Redo, "k=4 A(2, 1)"),
        (Redo, "k=10 A(2, 1) Z(-4, 3)"),
    ];
    check(COUNTED, &update, 5, &before_a_step);
    let at_its_place = [
        (Point("A", 1.0, 1.0), "k=5 A(1, 1)"),
        (Z, "k=5 A(1, 1) Z(-4, 3)"),
        (Undo, "k=0 A(0, 0)"),
        (Undo, "k=1 A(0, 0)"),
        (Redo, "k=2 A(1, 1)"),
        (Redo, "k=5 A(1, 1) Z(-4, 3)"),
    ];
    check(COUNTED, &update, 5, &at_its_place);
}

#[test]
fn undoing_a_drag_keeps_what_its_update_script_moved() {
    let steps = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(3, 5)"),
        (Z, "A(1, 1) B(3, 5) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 5)"),
        (Redo, "A(1, 1) B(3, 5)"),
        (Redo, "A(1, 1) B(3, 5) Z(-4, 3)"),
    ];
    check(
        POINTS,
        &[("A", "update", "SetCoords(B, x(A) + 2, 5)")],
        5,
        &steps,
    );
}

#[test]
fn undoing_a_slider_runs_its_own_update_script_three_times() {
    let update = [("a", "update", COUNT)];
    let alone = [
        (Number("a", 2.0), "k=2 a=2"),
        (Number("a", 3.0), "k=4 a=3"),
        (Undo, "k=7 a=2"),
        (Undo, "k=10 a=0"),
        (Redo, "k=13 a=2"),
        (Redo, "k=16 a=3"),
    ];
    check(COUNTED_SLIDER, &update, 2, &alone);
    let at_its_place = [
        (Number("a", 2.0), "k=2 a=2"),
        (Z, "k=2 a=2 Z(-4, 3)"),
        (Undo, "k=0 a=0"),
        (Undo, "k=3 a=0"),
        (Redo, "k=6 a=2"),
        (Redo, "k=2 a=2 Z(-4, 3)"),
    ];
    check(COUNTED_SLIDER, &update, 2, &at_its_place);
    let of_a_reader = [
        (Number("a", 2.0), "k=2 a=2 P(2, 1)"),
        (Undo, "k=3 a=0 P(0, 1)"),
        (Redo, "k=4 a=2 P(2, 1)"),
    ];
    let script = "k = 0\na = Slider(-5, 5, 0.1)\nP = (a, 1)";
    check(script, &[("P", "update", COUNT)], 2, &of_a_reader);
}

/// What the script at the end of a drag changes elsewhere is in no step.
#[test]
fn the_script_at_the_end_of_a_drag_is_in_no_step() {
    let end = [("A", "dragEnd", COUNT)];
    let alone = [
        (Point("A", 1.0, 1.0), "k=1 A(1, 1)"),
        (Point("A", 2.0, 1.0), "k=2 A(2, 1)"),
        (Undo, "k=2 A(1, 1)"),
        (Undo, "k=2 A(0, 0)"),
        (Redo, "k=2 A(1, 1)"),
        (Redo, "k=2 A(2, 1)"),
    ];
    check(COUNTED, &end, 1, &alone);
    let before_a_step = [
        (Point("A", 1.0, 1.0), "k=1 A(1, 1)"),
        (Point("A", 2.0, 1.0), "k=2 A(2, 1)"),
        (Z, "k=2 A(2, 1) Z(-4, 3)"),
        (Undo, "k=0 A(0, 0)"),
        (Undo, "k=0 A(1, 1)"),
        (Undo, "k=0 A(0, 0)"),
        (Redo, "k=0 A(1, 1)"),
        (Redo, "k=0 A(2, 1)"),
        (Redo, "k=2 A(2, 1) Z(-4, 3)"),
    ];
    check(COUNTED, &end, 1, &before_a_step);
    let of_a_slider = [
        (Number("a", 2.0), "k=1 a=2"),
        (Undo, "k=1 a=0"),
        (Redo, "k=1 a=2"),
    ];
    check(COUNTED_SLIDER, &[("a", "dragEnd", COUNT)], 1, &of_a_slider);
    let of_another_object = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(3, 5)"),
        (Undo, "A(0, 0) B(3, 5)"),
        (Redo, "A(1, 1) B(3, 5)"),
        (Z, "A(1, 1) B(3, 5) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Redo, "A(1, 1) B(3, 5) Z(-4, 3)"),
    ];
    check(
        POINTS,
        &[("A", "dragEnd", "SetCoords(B, x(A) + 2, 5)")],
        1,
        &of_another_object,
    );
}

/// The later place of a drag is read after the script at its end.
#[test]
fn redo_brings_a_point_back_to_where_the_script_at_the_end_put_it() {
    let steps = [
        (Point("A", 1.2, 0.9), "A(1, 1) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Z, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0) Z(-4, 3)"),
    ];
    check(
        POINTS,
        &[("A", "dragEnd", "SetCoords(A, round(x(A)), round(y(A)))")],
        1,
        &steps,
    );
}

#[test]
fn the_end_script_of_a_drag_within_the_threshold_is_in_no_step() {
    let end = [("A", "dragEnd", COUNT)];
    let before_a_step = [
        (Short("A"), "k=1 A(0, 0)"),
        (Z, "k=1 A(0, 0) Z(-4, 3)"),
        (Undo, "k=0 A(0, 0)"),
        (Redo, "k=1 A(0, 0) Z(-4, 3)"),
    ];
    check(COUNTED, &end, 1, &before_a_step);
    let after_a_step = [
        (Z, "k=0 A(0, 0) Z(-4, 3)"),
        (Short("A"), "k=1 A(0, 0) Z(-4, 3)"),
        (Undo, "k=0 A(0, 0)"),
        (Redo, "k=0 A(0, 0) Z(-4, 3)"),
    ];
    check(COUNTED, &end, 1, &after_a_step);
}

/// Only the labelled points of a vector go back: the reference puts back `A`,
/// and the vector goes on by the same way.
#[test]
fn undoing_a_vector_puts_back_its_labelled_points_only() {
    let steps = [
        (Body("v", 1.0, 1.0), "A(1, 1) v<2, 1>"),
        (Undo, "A(0, 0) v<3, 2>"),
        (Redo, "A(1, 1) v<2, 1>"),
        (Z, "A(1, 1) v<2, 1> Z(-4, 3)"),
        (Undo, "A(0, 0) v<2, 1>"),
    ];
    check("A = (0, 0)\nv = Vector(A, (2, 1))", &[], 1, &steps);
}

#[test]
fn undoing_a_dragged_segment_runs_its_own_update_script_twice_more() {
    let script = "k = 0\nm = 0\nn = 0\nA = (0, 0)\nB = (2, 0)\ns = Segment(A, B)";
    let attached = [
        ("A", "update", COUNT),
        ("B", "update", "SetValue(m, m + 1)"),
        ("s", "update", "SetValue(n, n + 1)"),
    ];
    let steps = [
        (Body("s", 1.0, 1.0), "k=2 m=2 n=2 A(1, 1) B(3, 1) s"),
        (Undo, "k=3 m=3 n=6 A(0, 0) B(2, 0) s"),
        (Redo, "k=4 m=4 n=10 A(1, 1) B(3, 1) s"),
    ];
    check(script, &attached, 2, &steps);
}

/// The digits, the typed form and the kind of coordinates of a dragged object
/// come back.
#[test]
fn undo_brings_back_the_definition_of_a_dragged_object() {
    let mut wb = opened(
        "A = (1/2, 3)\nB = (sqrt(2), 1)\nC = (1, 1)\nP = (2; 45°)\na = 1/2\nb = Slider(-5, 5, 0.1)",
        &[],
    );
    wb.run_line("SetCoords(C, sqrt(2), pi)").unwrap();
    wb.run_line("b = 0.123456789012345").unwrap();
    let definition = |wb: &Workbench, label: &str| {
        let c = wb.construction();
        c.construction_source(find(wb, label))
            .unwrap_or_default()
            .to_owned()
    };
    let exact = |wb: &Workbench, label: &str| wb.construction().value(find(wb, label));
    for label in ["A", "B", "C", "P"] {
        let (typed, before) = (definition(&wb, label), exact(&wb, label));
        play(&mut wb, &Point(label, 2.5, 1.99), 1, false);
        play(&mut wb, &Undo, 1, false);
        assert_eq!(
            (definition(&wb, label), exact(&wb, label)),
            (typed, before),
            "{label}"
        );
        play(&mut wb, &Redo, 1, false);
        let later = if label == "P" {
            (2.5000000000000004, 1.9900000000000002)
        } else {
            (2.5, 1.99)
        };
        assert_eq!(place(&wb, label), later, "{label}");
    }
    let polar = geo_kernel::algo::point::CoordMode::Polar;
    assert_eq!(
        wb.construction().coordinate_mode(find(&wb, "P")),
        Some(polar)
    );
    for label in ["a", "b"] {
        let (typed, before) = (definition(&wb, label), exact(&wb, label));
        play(&mut wb, &Number(label, 2.0), 1, false);
        play(&mut wb, &Undo, 1, false);
        assert_eq!(
            (definition(&wb, label), exact(&wb, label)),
            (typed, before),
            "{label}"
        );
        play(&mut wb, &Redo, 1, false);
        assert_eq!(exact(&wb, label), Value::Number(2.0), "{label}");
    }
}

#[test]
fn a_point_on_a_path_goes_back_on_its_path() {
    let script = "k = 0\nc = Circle((0, 0), 2)\nP = Point(c)";
    let mut wb = opened(script, &[("P", "update", COUNT)]);
    play(&mut wb, &Point("P", 0.0, 2.0), 4, false);
    let from = shown(&wb);
    let steps = [
        (Point("P", 2.0, 0.0), "k=8 c P(2, 0)"),
        (Undo, "k=9 c P(0, 2)"),
        (Redo, "k=10 c P(2, 0)"),
        (Z, "k=10 c P(2, 0) Z(-4, 3)"),
        (Undo, "k=0 c P(2, 0)"),
    ];
    assert_eq!(from, "k=4 c P(0, 2)");
    for (index, (step, expected)) in steps.iter().enumerate() {
        play(&mut wb, step, 4, false);
        assert_eq!(shown(&wb), *expected, "after step {}", index + 1);
    }
}

/// What a script of a drag deletes or renames elsewhere stays so at the undo
/// of the drag, and comes back with the undo of the next step.
#[test]
fn undoing_a_drag_leaves_deleted_and_renamed_what_its_script_did() {
    let script = "A = (0, 0)\nB = (2, 0)\nq = 5";
    for event in ["update", "dragEnd"] {
        let delete = [("A", event, "Delete(q)")];
        let alone = [
            (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
            (Undo, "A(0, 0) B(2, 0)"),
            (Redo, "A(1, 1) B(2, 0)"),
        ];
        check(script, &delete, 1, &alone);
    }
    let of_moves = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Z, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0) q=5"),
        // the script runs again
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0) Z(-4, 3)"),
    ];
    check(script, &[("A", "update", "Delete(q)")], 1, &of_moves);
    let at_the_end = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Z, "A(1, 1) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0) q=5"),
        (Undo, "A(0, 0) B(2, 0) q=5"),
        (Redo, "A(1, 1) B(2, 0) q=5"),
        (Redo, "A(1, 1) B(2, 0) Z(-4, 3)"),
    ];
    check(script, &[("A", "dragEnd", "Delete(q)")], 1, &at_the_end);
    let renamed = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0) longer=5"),
        (Undo, "A(0, 0) B(2, 0) longer=5"),
        (Redo, "A(1, 1) B(2, 0) longer=5"),
    ];
    let rename = [("A", "update", "Rename(q, \"longer\")")];
    check(script, &rename, 1, &renamed);
}

/// A drag whose own object a script deleted stores nothing: the next undo
/// takes back the step before it, which is here the one of the script.
#[test]
fn a_drag_that_loses_its_object_is_no_step() {
    let alone = [
        (Point("A", 1.0, 1.0), "B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(2, 0)"),
    ];
    for event in ["update", "dragEnd"] {
        for moves in [1, 3] {
            check(POINTS, &[("A", event, "Delete(A)")], moves, &alone);
        }
    }
    let before_a_step = [
        (Point("A", 1.0, 1.0), "B(2, 0)"),
        (Z, "B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(2, 0)"),
        (Redo, "B(2, 0) Z(-4, 3)"),
    ];
    check(POINTS, &[("A", "dragEnd", "Delete(A)")], 1, &before_a_step);
    // the drag before it is a step, and its undo brings nothing back
    let after_a_drag = [
        (Point("B", 3.0, 1.0), "A(0, 0) B(3, 1)"),
        (Point("A", 1.0, 1.0), "B(3, 1)"),
        (Undo, "B(2, 0)"),
        (Redo, "B(3, 1)"),
    ];
    for moves in [1, 3] {
        check(
            POINTS,
            &[("A", "update", "Delete(A)")],
            moves,
            &after_a_drag,
        );
    }
    let after_a_drag = [
        (Point("B", 3.0, 1.0), "A(0, 0) B(3, 1)"),
        (Point("A", 1.0, 1.0), "B(3, 1)"),
        (Undo, "B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0) B(3, 1)"),
    ];
    check(POINTS, &[("A", "dragEnd", "Delete(A)")], 1, &after_a_drag);
    // what was undone before it can still be done again
    let undone_drag = [
        (Point("B", 3.0, 1.0), "A(0, 0) B(3, 1)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Point("A", 1.0, 1.0), "B(2, 0)"),
        (Redo, "B(3, 1)"),
        (Undo, "B(2, 0)"),
    ];
    let undone_line = [
        (Z, "A(0, 0) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Point("A", 1.0, 1.0), "B(2, 0)"),
        (Redo, "A(0, 0) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
    ];
    for moves in [1, 3] {
        for event in ["update", "dragEnd"] {
            let delete = [("A", event, "Delete(A)")];
            check(POINTS, &delete, moves, &undone_drag);
            check(POINTS, &delete, moves, &undone_line);
        }
    }
    // the circle is what the pointer holds, whatever became of its point
    let circle = "A = (0, 0)\nc = Circle(A, 2)\nq = 5";
    for (label, event, line, left) in [
        ("c", "update", "Delete(c)", "A(1, 1) q=5"),
        ("c", "dragEnd", "Delete(c)", "A(1, 1) q=5"),
        ("A", "update", "Delete(A)", "q=5"),
    ] {
        let steps = [
            (Body("c", 1.0, 1.0), left),
            (Undo, "A(0, 0) c q=5"),
            (Redo, "A(0, 0) c q=5"),
        ];
        check(circle, &[(label, event, line)], 1, &steps);
    }
}

/// Undo and redo of a drag type the line of its object again: under a name
/// that no object has any more, it makes a new one.
#[test]
fn undoing_a_drag_makes_an_object_that_is_gone_again() {
    let deleted = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Point("B", 3.0, 1.0), "B(3, 1)"),
        (Undo, "B(2, 0)"),
        (Undo, "B(2, 0) A(0, 0)"),
        (Redo, "B(2, 0) A(1, 1)"),
        (Redo, "B(3, 1)"),
    ];
    check(POINTS, &[("B", "update", "Delete(A)")], 1, &deleted);
    let slider = [
        (Number("a", 2.0), "a=2 B(2, 0)"),
        (Point("B", 3.0, 1.0), "B(3, 1)"),
        (Undo, "B(2, 0)"),
        (Undo, "B(2, 0) a=0"),
        (Redo, "B(2, 0) a=2"),
        (Redo, "B(3, 1)"),
    ];
    let script = "a = Slider(-5, 5, 0.1)\nB = (2, 0)";
    check(script, &[("B", "update", "Delete(a)")], 1, &slider);
    let circle = [
        (Body("c", 1.0, 1.0), "A(1, -3) c B(2, 0)"),
        (Point("B", 3.0, 1.0), "A(1, -3) B(3, 1)"),
        (Undo, "A(1, -3) B(2, 0)"),
        (Undo, "A(0, -4) B(2, 0) c"),
        (Redo, "A(1, -3) B(2, 0) c"),
        (Redo, "A(1, -3) B(3, 1)"),
    ];
    let script = "A = (0, -4)\nc = Circle(A, 2)\nB = (2, 0)";
    check(script, &[("B", "update", "Delete(c)")], 1, &circle);
    // only its value is set, which needs a point on the path
    let on_a_path = [
        (Point("P", 2.0, -4.0), "c P(2, -4) B(2, 0)"),
        (Point("B", 3.0, 1.0), "c B(3, 1)"),
        (Undo, "c B(2, 0)"),
        (Undo, "c B(2, 0)"),
        (Redo, "c B(2, 0)"),
        (Redo, "c B(3, 1)"),
    ];
    let script = "c = Circle((0, -4), 2)\nP = Point(c)\nB = (2, 0)";
    check(script, &[("B", "update", "Delete(P)")], 1, &on_a_path);
}

/// A drag keeps the name its object had at the start for undo and the one it
/// had at the end for redo.
#[test]
fn undo_and_redo_of_a_drag_know_the_names_of_its_own_time() {
    for event in ["update", "dragEnd"] {
        let rename = [("A", event, "Rename(A, \"Q\")")];
        let alone = [
            (Point("A", 1.0, 1.0), "Q(1, 1) B(2, 0)"),
            (Undo, "Q(1, 1) B(2, 0) A(0, 0)"),
            (Redo, "Q(1, 1) B(2, 0) A(0, 0)"),
        ];
        check(POINTS, &rename, 1, &alone);
        let before_a_step = [
            (Point("A", 1.0, 1.0), "Q(1, 1) B(2, 0)"),
            (Z, "Q(1, 1) B(2, 0) Z(-4, 3)"),
            (Undo, "A(0, 0) B(2, 0)"),
            (Undo, "A(0, 0) B(2, 0)"),
            (Redo, "A(0, 0) B(2, 0) Q(1, 1)"),
            (Redo, "Q(1, 1) B(2, 0) Z(-4, 3)"),
        ];
        // the script of an update runs at the undo too
        if event == "dragEnd" {
            check(POINTS, &rename, 1, &before_a_step);
        }
    }
    let by_a_later_drag = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Point("B", 3.0, 1.0), "Q(1, 1) B(3, 1)"),
        (Undo, "Q(1, 1) B(2, 0)"),
        (Undo, "Q(1, 1) B(2, 0) A(0, 0)"),
        (Redo, "Q(1, 1) B(2, 0) A(1, 1)"),
        (Redo, "Q(1, 1) B(3, 1) A(1, 1)"),
    ];
    check(
        POINTS,
        &[("B", "update", "Rename(A, \"Q\")")],
        1,
        &by_a_later_drag,
    );
}

/// The reference types `p: (1 / 2, 0)` again, which makes a vector of the
/// point; here the point only goes back.
#[test]
fn a_point_with_a_lower_case_name_stays_a_point_at_the_undo_of_its_drag() {
    let file = r#"<geogebra format="5.0"><construction>
<expression label="p" exp="(1 / 2, 0)" type="point"/>
<element type="point" label="p"><coords x="0.5" y="0" z="1"/></element>
</construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(file.as_bytes(), "point.xml").unwrap();
    let steps = [
        (Point("p", 1.0, 1.0), "p(1, 1)"),
        (Undo, "p(0.5, 0)"),
        (Redo, "p(1, 1)"),
        (Z, "p(1, 1) Z(-4, 3)"),
        (Undo, "p(0.5, 0)"),
        (Undo, "p(0.5, 0)"),
        (Redo, "p(1, 1)"),
        (Redo, "p(1, 1) Z(-4, 3)"),
    ];
    let source = |wb: &Workbench| {
        let c = wb.construction();
        c.construction_source(find(wb, "p")).map(str::to_owned)
    };
    let typed = source(&wb);
    for (index, (step, expected)) in steps.iter().enumerate() {
        play(&mut wb, step, 1, false);
        assert_eq!(shown(&wb), *expected, "after step {}", index + 1);
        if matches!(step, Undo) {
            assert_eq!(source(&wb), typed, "after step {}", index + 1);
        }
    }
    assert!(typed.is_some());
}

/// The reference stores nothing for the frames of an animation.
#[test]
fn what_an_animation_changes_after_a_drag_is_in_no_step() {
    let script = "A = (0, 0)\nk = 0\na = Slider(0, 5, 0.1)";
    let after_a_drag = [
        (Line("StartAnimation(a)"), "A(0, 0) k=0 a=0"),
        (Point("A", 1.0, 1.0), "A(1, 1) k=0 a=0"),
        (Frame, "A(1, 1) k=1 a=0.1"),
        (Undo, "A(0, 0) k=1 a=0.1"),
        (Redo, "A(1, 1) k=1 a=0.1"),
    ];
    check(script, &[("a", "update", COUNT)], 1, &after_a_drag);
    let before_a_step = [
        (Line("StartAnimation(a)"), "A(0, 0) k=0 a=0"),
        (Point("A", 1.0, 1.0), "A(1, 1) k=0 a=0"),
        (Frame, "A(1, 1) k=1 a=0.1"),
        (Z, "A(1, 1) k=1 a=0.1 Z(-4, 3)"),
        // Undoing Z loads the previous construction, including the
        // playing slider. The drag itself only updates A in that state.
        (Undo, "A(0, 0) k=0 a=0"),
        (Undo, "A(0, 0) k=0 a=0"),
        (Redo, "A(1, 1) k=0 a=0"),
        (Redo, "A(1, 1) k=1 a=0.1 Z(-4, 3)"),
    ];
    check(script, &[("a", "update", COUNT)], 1, &before_a_step);
}

/// A drag that is given up leaves the document and its steps as they were.
#[test]
fn a_cancelled_drag_keeps_the_redo_steps() {
    let mut wb = Workbench::from_script("A = (0, 0)").unwrap();
    wb.run_line("B = (1, 1)").unwrap();
    assert!(wb.undo());
    let before = shown(&wb);
    let a = find(&wb, "A");
    wb.begin_drag(Some(a));
    wb.drag_point(a, 3.0, 4.0);
    assert_ne!(shown(&wb), before);
    wb.cancel_gesture();
    assert_eq!(shown(&wb), before);
    assert!(!wb.can_undo());
    assert!(wb.redo());
    assert!(wb.construction().id("B").is_some());
}
