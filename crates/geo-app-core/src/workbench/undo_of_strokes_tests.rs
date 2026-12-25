//! Pen strokes and the eraser at undo and redo. The reference keeps a stroke
//! of the pen as a drag is kept: the object alone, before and after. A drag of
//! the eraser that takes whole strokes keeps the document and the strokes: its
//! undo loads the last whole document before it and draws them again. The
//! expected documents are the ones recorded from the reference.

use super::undo_after_drag_tests::{check, find, opened, play, Step, Z};
use super::Workbench;
use crate::defaults;
use crate::properties::Field;
use crate::views::ViewId;
use Step::{Line, More, Pen, Point, Redo, Rub, Undo};

const A: &str = "A = (0, 0)";
const DRAG: Step = Point("A", 1.0, 1.0);
/// The strokes of the recordings that the eraser takes.
const DRAWN: &str = "A = (0, 0)\nstroke1 = PenStroke((-2.1, 2), (-2, 2), (-1.9, 2))";

#[test]
fn every_stroke_of_the_pen_is_undone_by_itself() {
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (More, "A(0, 0) stroke1:2"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0) stroke1:2"),
    ];
    check(A, &[], 1, &steps);
}

#[test]
fn one_undo_takes_back_a_typed_line_and_the_stroke_before_it() {
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (Z, "A(0, 0) stroke1:1 Z(-4, 3)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0) stroke1:1 Z(-4, 3)"),
    ];
    check(A, &[], 1, &steps);
    // the undo of the second stroke draws the first one again
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (More, "A(0, 0) stroke1:2"),
        (Z, "A(0, 0) stroke1:2 Z(-4, 3)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0) stroke1:2"),
        (Redo, "A(0, 0) stroke1:2 Z(-4, 3)"),
    ];
    check(A, &[], 1, &steps);
    // and does not when they are two objects
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (Pen, "A(0, 0) stroke1:1 stroke2:1"),
        (Z, "A(0, 0) stroke1:1 stroke2:1 Z(-4, 3)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0) stroke1:1 stroke2:1"),
        (Redo, "A(0, 0) stroke1:1 stroke2:1 Z(-4, 3)"),
    ];
    check(A, &[], 1, &steps);
}

#[test]
fn one_undo_takes_back_the_deletion_of_a_stroke_and_the_stroke() {
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (Line("Delete(stroke1)"), "A(0, 0)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0)"),
    ];
    check(A, &[], 1, &steps);
}

#[test]
fn a_drag_and_a_stroke_of_the_pen_are_undone_one_by_one() {
    let steps = [
        (DRAG, "A(1, 1)"),
        (Pen, "A(1, 1) stroke1:1"),
        (Undo, "A(1, 1)"),
        (Undo, "A(0, 0)"),
        (Redo, "A(1, 1)"),
        (Redo, "A(1, 1) stroke1:1"),
    ];
    check(A, &[], 1, &steps);
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (DRAG, "A(1, 1) stroke1:1"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(1, 1) stroke1:1"),
    ];
    check(A, &[], 1, &steps);
}

#[test]
fn undo_draws_a_stroke_again_that_the_eraser_took() {
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (Rub(&["stroke1"]), "A(0, 0)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0)"),
    ];
    check(A, &[], 1, &steps);
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (Z, "A(0, 0) stroke1:1 Z(-4, 3)"),
        (Rub(&["stroke1"]), "A(0, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) stroke1:1 Z(-4, 3)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0) stroke1:1 Z(-4, 3)"),
        (Redo, "A(0, 0) Z(-4, 3)"),
    ];
    check(A, &[], 1, &steps);
    let steps = [
        (Rub(&["stroke1"]), "A(0, 0)"),
        (Z, "A(0, 0) Z(-4, 3)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0)"),
        (Redo, "A(0, 0) Z(-4, 3)"),
    ];
    check(DRAWN, &[], 1, &steps);
}

#[test]
fn undo_of_the_eraser_takes_the_drag_before_it_back_too() {
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (DRAG, "A(1, 1) stroke1:1"),
        (Rub(&["stroke1"]), "A(1, 1)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(1, 1) stroke1:1"),
        (Redo, "A(1, 1)"),
    ];
    check(A, &[], 1, &steps);
    let steps = [
        (DRAG, "A(1, 1) stroke1:1"),
        (Rub(&["stroke1"]), "A(1, 1)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0) stroke1:1"),
        (Redo, "A(1, 1) stroke1:1"),
        (Redo, "A(1, 1)"),
    ];
    check(DRAWN, &[], 1, &steps);
    // a drag after the eraser stays a step of its own
    let steps = [
        (Rub(&["stroke1"]), "A(0, 0)"),
        (DRAG, "A(1, 1)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0)"),
        (Redo, "A(1, 1)"),
    ];
    check(DRAWN, &[], 1, &steps);
}

#[test]
fn one_drag_of_the_eraser_is_one_step() {
    let two = format!("{DRAWN}\nstroke2 = PenStroke((-2.1, 1.6), (-2, 1.6), (-1.9, 1.6))");
    let steps = [
        (DRAG, "A(1, 1) stroke1:1 stroke2:1"),
        (Rub(&["stroke1", "stroke2"]), "A(1, 1)"),
        (Undo, "A(0, 0) stroke1:1 stroke2:1"),
        (Undo, "A(0, 0) stroke1:1 stroke2:1"),
        (Redo, "A(1, 1) stroke1:1 stroke2:1"),
        (Redo, "A(1, 1)"),
    ];
    check(&two, &[], 1, &steps);
    // only what the eraser took is drawn again, not the other strokes that
    // the pen made after the last whole document
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (Pen, "A(0, 0) stroke1:1 stroke2:1"),
        (Rub(&["stroke1"]), "A(0, 0) stroke2:1"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0) stroke1:1 stroke2:1"),
        (Redo, "A(0, 0) stroke2:1"),
    ];
    check(A, &[], 1, &steps);
    // other objects are in the document alone
    let steps = [
        (DRAG, "A(1, 1) C(-2, 2.2) E(-2, 1.6)"),
        (Rub(&["C", "E"]), "A(1, 1)"),
        (Undo, "A(0, 0) C(-2, 2.2) E(-2, 1.6)"),
        (Undo, "A(0, 0) C(-2, 2.2) E(-2, 1.6)"),
        (Redo, "A(1, 1) C(-2, 2.2) E(-2, 1.6)"),
        (Redo, "A(1, 1)"),
    ];
    let points = "A = (0, 0)\nC = (-2, 2.2)\nE = (-2, 1.6)";
    check(points, &[], 1, &steps);
}

#[test]
fn the_eraser_stays_undoable_forth_and_back() {
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (Rub(&["stroke1"]), "A(0, 0)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0)"),
    ];
    check(A, &[], 1, &steps);
}

/// The stroke that is drawn again is the one that was there: neither the
/// default style nor the view of a new object counts.
#[test]
fn a_stroke_drawn_again_keeps_its_look_and_its_view() {
    let look = |wb: &Workbench| {
        let (c, id) = (wb.construction(), find(wb, "stroke1"));
        let views = wb.log.views.get("stroke1");
        (c.appearance(id).clone(), c.drawing_style(id), views)
    };
    let mut wb = opened(A, &[]);
    wb.set_perspective("GD").unwrap();
    assert!(wb.set_active_view(ViewId::Second));
    wb.set_default(defaults::LINE, Field::Color, "#ff0000")
        .unwrap();
    wb.set_default(defaults::LINE, Field::LineOpacity, "40")
        .unwrap();
    play(&mut wb, &Pen, 1, false);
    let drawn = look(&wb);
    wb.restore_defaults();
    assert!(wb.set_active_view(ViewId::First));
    let steps = [Undo, Redo, More, Undo, Rub(&["stroke1"]), Undo];
    for (index, step) in steps.iter().enumerate() {
        play(&mut wb, step, 1, false);
        if index > 0 && index != 4 {
            assert!(look(&wb) == drawn, "after step {}", index + 1);
        }
    }
    // the journal knows it too
    play(&mut wb, &Line("Delete(A)"), 1, false);
    assert!(look(&wb) == drawn);
}
