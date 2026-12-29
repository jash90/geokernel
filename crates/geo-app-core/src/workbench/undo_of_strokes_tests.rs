//! Pen strokes and the eraser at undo and redo. The reference keeps a stroke
//! of the pen as a drag is kept: the object alone, before and after. A drag of
//! the eraser that takes whole strokes keeps the document and the strokes: its
//! undo loads the last whole document before it and draws them again. The
//! expected documents are the ones recorded from the reference.

use super::undo_after_drag_tests::{check, find, opened, pen_line, play, Step, Z};
use super::Workbench;
use crate::defaults;
use crate::properties::Field;
use crate::views::ViewId;
use geo_kernel::algo::stroke::StrokeData;
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::DrawingStyle;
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

/// The look of a stroke and the views it is in.
fn look(wb: &Workbench, label: &str) -> (Appearance, DrawingStyle, u8) {
    let (c, id) = (wb.construction(), find(wb, label));
    let views = wb.log.views.get(label);
    (c.appearance(id).clone(), c.drawing_style(id), views)
}

/// Recorded: the step of the pen holds the look of its stroke, which is that
/// of the pen and not of the default lines (thickness 6, opaque, no tooltip).
/// The step of the eraser holds the command of the stroke alone, and the
/// document of the step before it does not have the stroke: its undo makes a
/// new object, with the default look, in the active view.
#[test]
fn a_stroke_drawn_again_by_the_pen_keeps_its_look_and_by_the_eraser_does_not() {
    let mut wb = opened(A, &[]);
    wb.set_perspective("GD").unwrap();
    assert!(wb.set_active_view(ViewId::Second));
    wb.set_default(defaults::LINE, Field::Color, "#ff0000")
        .unwrap();
    wb.set_default(defaults::LINE, Field::LineOpacity, "40")
        .unwrap();
    play(&mut wb, &Pen, 1, false);
    let drawn = look(&wb, "stroke1");
    assert_eq!(drawn.0.line_opacity, Some(255));
    assert_eq!(drawn.0.tooltip, Some(2));
    assert_eq!(drawn.1.line_thickness, 6);
    assert_eq!(drawn.1.color, Some([28, 28, 31]));
    wb.restore_defaults();
    assert!(wb.set_active_view(ViewId::First));
    for (index, step) in [Undo, Redo, More, Undo].iter().enumerate() {
        play(&mut wb, step, 1, false);
        if index > 0 {
            assert!(look(&wb, "stroke1") == drawn, "after step {}", index + 1);
        }
    }
    play(&mut wb, &Rub(&["stroke1"]), 1, false);
    play(&mut wb, &Undo, 1, false);
    let again = look(&wb, "stroke1");
    play(&mut wb, &Line("new = PenStroke((0, 0), (1, 1))"), 1, false);
    assert!(again == look(&wb, "new") && again != drawn);
    // the journal knows it too
    play(&mut wb, &Line("Delete(A)"), 1, false);
    assert!(look(&wb, "stroke1") == again);
}

/// Recorded: a document that has the stroke gives it back with its look, and
/// the undo of the eraser sets its lines alone.
#[test]
fn the_undo_of_the_eraser_leaves_the_look_of_a_stroke_of_the_document() {
    let mut wb = opened(A, &[]);
    play(&mut wb, &Pen, 1, false);
    play(&mut wb, &Line("SetColor(stroke1, \"Red\")"), 1, false);
    let red = look(&wb, "stroke1");
    assert_eq!(red.1.line_thickness, 6);
    play(&mut wb, &Rub(&["stroke1"]), 1, false);
    play(&mut wb, &Undo, 1, false);
    assert!(look(&wb, "stroke1") == red);
}

// The eraser that takes a part of a stroke (`ModeDeleteLocus`,
// `GeoLocusStroke.deletePart`). The reference keeps the stroke as it was
// before the drag (`UpdateActionStore.addIfNotPresent`) and stores it alone,
// as a stroke of the pen, unless the drag deleted an object too: then it
// keeps the document as well (`storeUndoAfterDrag`).

use super::undo_after_drag_tests::shown;
use super::Rubbed;

/// The stroke of the recording of the reference, and the square of its
/// eraser: 20 px at 50 px a unit around (-2, 2), as `deletePartOfPenStroke`
/// hands it to `deletePart`.
const LINE: &str = "A = (0, 0)\nstroke1 = PenStroke((-3, 2), (-1, 2))";
const SQUARE: [f64; 4] = [-2.2, 1.8, 0.4, 0.4];

/// The frozen points of `stroke1`, printed: its breaks equal nothing.
fn points(wb: &Workbench) -> String {
    format!(
        "{:?}",
        wb.construction().stroke(find(wb, "stroke1")).unwrap()
    )
}

/// The frozen points of `stroke1` as an undo or a redo reads them, printed.
fn read_points(wb: &Workbench) -> String {
    let stroke = wb.construction().stroke(find(wb, "stroke1")).unwrap();
    let read = stroke.read_again();
    format!("{:?}", read.as_ref().unwrap_or(stroke))
}

/// The lines `stroke1` draws.
fn lines(wb: &Workbench) -> Vec<Vec<(f64, f64)>> {
    let stroke = wb.construction().stroke(find(wb, "stroke1")).unwrap();
    stroke.runs(1)
}

/// Whether `stroke1` draws the two lines that the recording has, and what
/// else it draws.
fn two_lines_and(wb: &Workbench, others: &[Vec<(f64, f64)>]) -> bool {
    let runs = lines(wb);
    let ends = [(-3.0, -2.2), (-1.7999999999999998, -1.0)];
    let near =
        |(x, y): (f64, f64), wanted: f64| (x - wanted).abs() < 1e-9 && (y - 2.0).abs() < 1e-9;
    runs.len() == 2 + others.len()
        && runs
            .iter()
            .zip(ends)
            .all(|(run, (from, to))| run.len() == 2 && near(run[0], from) && near(run[1], to))
        && runs[2..] == *others
}

/// One drag of the eraser: its squares each take a part of `stroke1`, and
/// then it deletes the objects.
fn rub_parts(wb: &mut Workbench, squares: &[[f64; 4]], objects: &[&str]) {
    wb.begin_rub();
    for &square in squares {
        assert_eq!(wb.rub_stroke(find(wb, "stroke1"), square), Rubbed::Part);
    }
    for label in objects {
        assert!(wb.delete_or_set_undefined(find(wb, label)));
    }
    wb.end_gesture();
}

/// The recorded drag: two lines are left, which end at -2.2 and begin at
/// -1.7999999999999998. The stroke is the object it was, with its name, its
/// look and its views, and its other points are the frozen ones.
#[test]
fn the_eraser_leaves_two_lines_of_a_stroke_that_it_crosses() {
    let look = |wb: &Workbench| {
        let (c, id) = (wb.construction(), find(wb, "stroke1"));
        let views = wb.log.views.get("stroke1");
        (c.appearance(id).clone(), c.drawing_style(id), views)
    };
    let mut wb = opened(LINE, &[]);
    let (drawn, whole) = (look(&wb), lines(&wb));
    rub_parts(&mut wb, &[SQUARE], &[]);
    assert_eq!(shown(&wb), "A(0, 0) stroke1:2");
    assert!(two_lines_and(&wb, &[]), "{:?}", lines(&wb));
    let left = lines(&wb);
    assert_eq!((left[0][0], left[1][1]), (whole[0][0], whole[0][1]));
    assert!(look(&wb) == drawn);
    assert_eq!(wb.undo_depth(), (1, 0));
}

#[test]
fn a_part_that_the_eraser_took_is_undone_like_a_stroke_of_the_pen() {
    let mut wb = opened(LINE, &[]);
    let whole = points(&wb);
    let stored = wb.stored_steps();
    rub_parts(&mut wb, &[SQUARE, [-2.8, 1.8, 0.4, 0.4]], &[]);
    let parted = read_points(&wb);
    assert_eq!(shown(&wb), "A(0, 0) stroke1:3");
    // one step for all moves of the drag
    assert_eq!(wb.undo_depth(), (1, 0));
    assert_eq!(wb.stored_steps(), stored + 1);
    for _ in 0..2 {
        assert!(wb.undo());
        assert_eq!(points(&wb), whole);
        assert_eq!(wb.undo_depth(), (0, 1));
        assert!(wb.redo());
        assert_eq!(points(&wb), parted);
        assert_eq!(wb.undo_depth(), (1, 0));
    }
    // the undo of a later step goes back to the last whole document, which
    // is the one before the drag
    let steps = [
        (Z, "A(0, 0) stroke1:3 Z(-4, 3)"),
        (Undo, "A(0, 0) stroke1:1"),
        (Undo, "A(0, 0) stroke1:1"),
        (Redo, "A(0, 0) stroke1:3"),
        (Redo, "A(0, 0) stroke1:3 Z(-4, 3)"),
    ];
    for (index, (step, expected)) in steps.iter().enumerate() {
        play(&mut wb, step, 1, false);
        assert_eq!(shown(&wb), *expected, "after step {}", index + 1);
    }
}

/// A drag that deletes an object too keeps the document: its undo loads the
/// last whole one and draws the stroke as it was.
#[test]
fn a_drag_of_the_eraser_that_deletes_too_keeps_the_document_and_the_stroke() {
    let script = "A = (0, 0)\nC = (-2, 2.6)\nstroke1 = PenStroke((-3, 2), (-1, 2))";
    let mut wb = opened(script, &[]);
    let whole = lines(&wb);
    rub_parts(&mut wb, &[SQUARE], &["C"]);
    let parted = read_points(&wb);
    assert_eq!(shown(&wb), "A(0, 0) stroke1:2");
    assert_eq!(wb.undo_depth(), (1, 0));
    for _ in 0..2 {
        assert!(wb.undo());
        assert_eq!(shown(&wb), "A(0, 0) C(-2, 2.6) stroke1:1");
        assert_eq!(lines(&wb), whole);
        assert!(wb.redo());
        assert_eq!(shown(&wb), "A(0, 0) stroke1:2");
        assert_eq!(points(&wb), parted);
    }
}

/// A stroke that a drag takes part by part until nothing is left comes back
/// as it was before the drag, in one step.
#[test]
fn a_stroke_that_the_eraser_takes_part_by_part_comes_back_whole() {
    let mut wb = opened(LINE, &[]);
    let whole = points(&wb);
    wb.begin_rub();
    let id = find(&wb, "stroke1");
    assert_eq!(wb.rub_stroke(id, SQUARE), Rubbed::Part);
    // what is left may still touch the square of the same place: it is no
    // reason to delete the stroke
    assert_ne!(wb.rub_stroke(id, SQUARE), Rubbed::All);
    assert!(two_lines_and(&wb, &[]), "{:?}", lines(&wb));
    // nothing visible is left under a square over all of it, which the
    // caller deletes
    assert_eq!(wb.rub_stroke(id, [-4.0, 1.0, 4.0, 2.0]), Rubbed::All);
    assert!(two_lines_and(&wb, &[]), "{:?}", lines(&wb));
    assert!(wb.delete_or_set_undefined(id));
    wb.end_gesture();
    assert_eq!(shown(&wb), "A(0, 0)");
    assert_eq!(wb.undo_depth(), (1, 0));
    assert!(wb.undo());
    assert_eq!(shown(&wb), "A(0, 0) stroke1:1");
    assert_eq!(points(&wb), whole);
    assert!(wb.redo());
    assert_eq!(shown(&wb), "A(0, 0)");
}

/// A drag of the eraser that is given up leaves the stroke, the steps and
/// the steps to do again as they were.
#[test]
fn a_cancelled_drag_of_the_eraser_gives_the_part_back() {
    let mut wb = opened(LINE, &[]);
    play(&mut wb, &Z, 1, false);
    assert!(wb.undo());
    let (whole, depth) = (points(&wb), wb.undo_depth());
    wb.begin_rub();
    assert_eq!(wb.rub_stroke(find(&wb, "stroke1"), SQUARE), Rubbed::Part);
    assert_eq!(shown(&wb), "A(0, 0) stroke1:2");
    wb.cancel_gesture();
    assert_eq!(points(&wb), whole);
    assert_eq!(wb.undo_depth(), depth);
    assert!(wb.redo());
    assert_eq!(shown(&wb), "A(0, 0) stroke1:1 Z(-4, 3)");
}

/// The same for the copy of a stroke, whose cuts are in no journal: the cut of
/// the drag goes, and one from before it stays.
#[test]
fn a_cancelled_drag_of_the_eraser_gives_the_part_of_a_copy_back() {
    for script in [
        "A = (0, 0)\nstroke1 = AttachCopyToView(PenStroke((-3, 2), (-1, 2)), 1)",
        "A = (0, 0)\ns = PenStroke((-3, 2), (-1, 2))\nstroke1 = AttachCopyToView(s, 1)",
    ] {
        let mut wb = opened(script, &[]);
        let cancelled = |wb: &mut Workbench, square| {
            let (before, depth) = (points(wb), wb.undo_depth());
            wb.begin_rub();
            assert_eq!(wb.rub_stroke(find(wb, "stroke1"), square), Rubbed::Part);
            assert_ne!(points(wb), before);
            wb.cancel_gesture();
            assert_eq!(points(wb), before);
            assert_eq!(wb.undo_depth(), depth);
        };
        cancelled(&mut wb, SQUARE);
        assert_eq!(lines(&wb).len(), 1);
        rub_parts(&mut wb, &[SQUARE], &[]);
        assert_eq!(lines(&wb).len(), 2);
        cancelled(&mut wb, [-2.8, 1.8, 0.4, 0.4]);
        assert_eq!(lines(&wb).len(), 2);
    }
}

/// A square that is none and an object that is no stroke change nothing and
/// make no step.
#[test]
fn a_square_that_is_none_is_no_step() {
    let mut wb = opened(LINE, &[]);
    let whole = points(&wb);
    wb.begin_rub();
    let id = find(&wb, "stroke1");
    assert_eq!(
        wb.rub_stroke(id, [f64::NAN, 1.8, 0.4, 0.4]),
        Rubbed::Nothing
    );
    assert_eq!(wb.rub_stroke(find(&wb, "A"), SQUARE), Rubbed::Nothing);
    wb.end_gesture();
    assert_eq!(points(&wb), whole);
    assert!(!wb.can_undo());
}

/// A stroke that the hit test of the eraser found and whose points the
/// square leaves is kept for the step of the drag all the same
/// (`ModeDeleteLocus.handleMouseDraggedForDelete`: `addIfNotPresent` before
/// `deletePartOfPenStroke`; `storeUndoAfterDrag` stores it unchanged). The
/// stroke, the journal and the version stay; the step holds the stroke
/// alone, so its undo leaves the step before it. Outside a drag of the
/// eraser, and for what `rub_stroke` refuses, nothing is stored.
#[test]
fn a_hit_stroke_that_the_square_leaves_is_a_step_that_changes_nothing() {
    // above the line: none of its points is in the square
    const BESIDE: [f64; 4] = [-1.8, 2.04, 0.4, 0.4];
    let mut wb = opened(LINE, &[]);
    play(&mut wb, &Z, 1, false);
    let (whole, depth) = (points(&wb), wb.undo_depth());
    let (journal, version) = (wb.snapshot_text(), wb.version);
    let id = find(&wb, "stroke1");

    // no drag of the eraser is open
    assert_eq!(wb.rub_stroke(id, BESIDE), Rubbed::Nothing);
    assert_eq!(wb.undo_depth(), depth);

    // refused squares and other objects make no step in a drag either
    wb.begin_rub();
    assert_eq!(
        wb.rub_stroke(id, [f64::NAN, 2.04, 0.4, 0.4]),
        Rubbed::Nothing
    );
    assert_eq!(wb.rub_stroke(find(&wb, "A"), BESIDE), Rubbed::Nothing);
    wb.end_gesture();
    assert_eq!(wb.undo_depth(), depth);

    // the hit of a drag: one step for all its moves
    wb.begin_rub();
    for _ in 0..2 {
        assert_eq!(wb.rub_stroke(id, BESIDE), Rubbed::Nothing);
    }
    wb.end_gesture();
    assert_eq!(points(&wb), whole);
    assert_eq!(wb.snapshot_text(), journal);
    assert_eq!(wb.version, version);
    assert_eq!(wb.undo_depth(), (depth.0 + 1, 0));
    assert_eq!(shown(&wb), "A(0, 0) stroke1:1 Z(-4, 3)");
    // the first undo keeps Z, the second takes it
    assert!(wb.undo());
    assert_eq!(shown(&wb), "A(0, 0) stroke1:1 Z(-4, 3)");
    assert_eq!(points(&wb), whole);
    assert_eq!(wb.undo_depth(), (depth.0, 1));
    assert!(wb.undo());
    assert_eq!(shown(&wb), "A(0, 0) stroke1:1");
    assert_eq!(points(&wb), whole);

    // a drag that is given up leaves the steps as they were
    let mut wb = opened(LINE, &[]);
    wb.begin_rub();
    assert_eq!(wb.rub_stroke(find(&wb, "stroke1"), BESIDE), Rubbed::Nothing);
    wb.cancel_gesture();
    assert_eq!(points(&wb), whole);
    assert!(!wb.can_undo());
}

/// Recorded: the undo and the redo of such a step type the definition that the
/// stroke has (`Construction.replace`), so it keeps its exact points. The undo
/// of a cut leaves the five digits of the command.
#[test]
fn the_undo_of_a_hit_that_took_nothing_keeps_the_exact_points() {
    const EXACT: f64 = 2.123456;
    let line = |y| [Some((-3.0, y, 1)), Some((-1.0, y, 0)), None];
    let script = "A = (0, 0)\nstroke1 = PenStroke((-3, 2.123456), (-1, 2.123456))";
    let mut wb = opened(script, &[]);
    wb.run_line("SetLineThickness(stroke1, 12)").unwrap();
    let journal = wb.snapshot_text();
    wb.begin_rub();
    let id = find(&wb, "stroke1");
    assert_eq!(wb.rub_stroke(id, square_at(303.0, 182.0)), Rubbed::Nothing);
    wb.end_gesture();
    assert_recorded(&wb, "stroke1", &line(EXACT), "hit");
    for _ in 0..2 {
        assert!(wb.undo());
        assert_recorded(&wb, "stroke1", &line(EXACT), "undo of the hit");
        assert!(wb.redo());
        assert_recorded(&wb, "stroke1", &line(EXACT), "redo of the hit");
    }
    assert_eq!(wb.snapshot_text(), journal);
    assert!(wb.undo());
    rub_parts(&mut wb, &[square_at(303.0, 194.0)], &[]);
    let cut = [
        Some((-3.0, EXACT, 1)),
        Some((-2.14, EXACT, 0)),
        None,
        Some((-1.74, EXACT, 1)),
        Some((-1.0, EXACT, 0)),
        None,
    ];
    assert_recorded(&wb, "stroke1", &cut, "cut");
    assert!(wb.undo());
    assert_recorded(&wb, "stroke1", &line(2.1235), "undo of the cut");
}

/// Recorded in a view with 500 px a unit: the stroke that the command of a
/// copy holds is smoothed once, in the view it was typed in, and its
/// definition and its file have these points. A journal that is played again,
/// at 50 px a unit, leaves it as it is.
#[test]
fn the_stroke_that_a_copy_holds_is_smoothed_once() {
    const CODES: [u8; 23] = [
        1, 0, 0, 4, 4, 3, 4, 4, 3, 4, 4, 3, 4, 4, 3, 4, 4, 3, 4, 4, 3, 0, 0,
    ];
    const FILE: &str = "0.0000E0,0.0000E0,1,6.0000E-2,1.4800E-1,0,1.2000E-1,2.8400E-1,0,\
        1.4000E-1,3.2600E-1,4,1.6000E-1,3.6400E-1,4,1.8000E-1,3.9600E-1,3,\
        2.0000E-1,4.2800E-1,4,2.2000E-1,4.5400E-1,4,2.4000E-1,4.7200E-1,3,\
        2.6000E-1,4.9000E-1,4,2.8000E-1,5.0000E-1,4,3.0000E-1,5.0000E-1,3,\
        3.2000E-1,5.0000E-1,4,3.4000E-1,4.9000E-1,4,3.6000E-1,4.7200E-1,3,\
        3.8000E-1,4.5400E-1,4,4.0000E-1,4.2800E-1,4,4.2000E-1,3.9600E-1,3,\
        4.4000E-1,3.6400E-1,4,4.6000E-1,3.2600E-1,4,4.8000E-1,2.8400E-1,3,\
        5.4000E-1,1.4800E-1,0,6.0000E-1,0.0000E0,0,NaN,NaN,0";
    let mut wb = opened("A = (1, 1)", &[]);
    wb.construction.set_view(-0.8, 0.8, -0.6, 0.6, 500.0, 500.0);
    wb.run_line("s = AttachCopyToView(PenStroke((0, 0), (0.3, 0.5), (0.6, 0)), 1)")
        .unwrap();
    let xml = |wb: &Workbench| {
        let archive = std::io::Cursor::new(wb.export_ggb(None).unwrap());
        let mut zip = zip::ZipArchive::new(archive).unwrap();
        let mut xml = String::new();
        let mut file = zip.by_name("geogebra.xml").unwrap();
        std::io::Read::read_to_string(&mut file, &mut xml).unwrap();
        xml
    };
    let check = |wb: &Workbench, when: &str| {
        let stroke = wb.construction().stroke(find(wb, "s")).unwrap();
        let points = points_of(stroke);
        let codes: Vec<_> = points.iter().flatten().map(|p| p.2).collect();
        assert_eq!(codes, CODES, "{when}");
        assert_eq!(
            geo_kernel::algo::stroke::saved_coords(stroke),
            FILE,
            "{when}"
        );
        let corners = "(-0.8, -0.6), (0.8, 0.6), (0, 600), (800, 0)";
        let held = format!("PenStrokeBezier[{FILE}], 1, {corners}");
        assert_eq!(
            wb.shown_definition("s").unwrap(),
            format!("AttachCopyToView({held})"),
            "{when}"
        );
        let input = format!("a0=\"PenStrokeBezier[{FILE}]\" a1=\"1\"");
        assert!(xml(wb).contains(&input), "{when}");
    };
    check(&wb, "typed");
    wb.run_line("B = (0, 0.1)").unwrap();
    wb.run_line("Delete(A)").unwrap();
    check(&wb, "after a deletion");
    assert!(wb.undo());
    check(&wb, "undo");
    assert!(wb.redo());
    check(&wb, "redo");

    // the definition can be typed as it is shown
    let definition = wb.shown_definition("s").unwrap();
    wb.run_line(&format!("t = {definition}")).unwrap();
    let c = wb.construction();
    let [s, t] = ["s", "t"].map(|label| c.stroke(find(&wb, label)).unwrap());
    assert!(s.has_lines_of(t, |x, y| (x - y).abs() <= 1e-9));
}

/// What is left is what a file holds and gives back, and a dot of the pen
/// away from the square stays where it was stamped.
#[test]
fn what_the_eraser_left_of_a_stroke_is_saved_and_read_again() {
    let mut wb = opened(LINE, &[]);
    let dot = pen_line((0.5, 0.5), (0.5, 0.5));
    assert!(wb.extend_pen_path(find(&wb, "stroke1"), &dot));
    let dot = [vec![(0.5, 0.5)]];
    assert_eq!(lines(&wb)[1..], dot);
    rub_parts(&mut wb, &[SQUARE], &[]);
    assert!(two_lines_and(&wb, &dot), "{:?}", lines(&wb));
    let saved = wb.export_ggb(None).unwrap();
    let mut read = Workbench::default();
    read.load_bytes(&saved, "rubbed.ggb").unwrap();
    assert!(two_lines_and(&read, &dot), "{:?}", lines(&read));
    // the reader makes of the same points the stroke that is there
    let saved_again = read.export_ggb(None).unwrap();
    wb.load_bytes(&saved_again, "rubbed-again.ggb").unwrap();
    assert_eq!(lines(&wb), lines(&read));
}

/// The points of a stroke with their codes, and `None` for a break.
type Points = Vec<Option<(f64, f64, u8)>>;

fn points_of(stroke: &StrokeData) -> Points {
    let point = |p: &geo_kernel::algo::stroke::StrokePoint| {
        p.is_defined().then(|| (p.x, p.y, p.segment.code()))
    };
    stroke.points.iter().map(point).collect()
}

fn assert_recorded(wb: &Workbench, label: &str, expected: &[Option<(f64, f64, u8)>], when: &str) {
    let points = points_of(wb.construction().stroke(find(wb, label)).unwrap());
    let near = points.len() == expected.len()
        && points.iter().zip(expected).all(|pair| match pair {
            (Some(p), Some(q)) => {
                (p.0 - q.0).abs() <= 1e-9 && (p.1 - q.1).abs() <= 1e-9 && p.2 == q.2
            }
            (p, q) => p.is_none() && q.is_none(),
        });
    assert!(near, "{when}: {points:?}, recorded {expected:?}");
}

/// The square of the eraser around the pixel `(x, y)` of a view with 50 px a
/// unit and the origin at (400, 300).
fn square_at(x: f64, y: f64) -> [f64; 4] {
    [
        (x - 10.0 - 400.0) * 0.02,
        (300.0 - (y + 10.0)) * 0.02,
        0.4,
        0.4,
    ]
}

/// Recorded from the reference with the file checkpoints of the desktop
/// (`UndoManagerD`): the delete tool cuts a curved stroke in one drag down at
/// 303 px, and then at 270 px. The undo and the redo type the command of the
/// stroke again, which has five digits of every number (`UndoItem
/// .getDefinition`), so the second cut finds the rounded curve.
#[test]
fn the_undo_of_a_cut_leaves_the_five_digits_of_a_file() {
    const WHOLE: [Option<(f64, f64, u8)>; 16] = [
        Some((-3.0, 2.0, 1)),
        Some((-2.7357, 2.1746, 4)),
        Some((-2.4714, 2.3491, 4)),
        Some((-2.33, 2.41, 3)),
        Some((-2.1886, 2.4709, 4)),
        Some((-2.17, 2.4181, 4)),
        Some((-2.1115, 2.387, 3)),
        Some((-2.053, 2.356, 4)),
        Some((-1.9545, 2.3466, 4)),
        Some((-1.8614, 2.3247, 3)),
        Some((-1.7682, 2.3029, 4)),
        Some((-1.6804, 2.2685, 4)),
        Some((-1.5874, 2.2329, 3)),
        Some((-1.2977, 2.1214, 0)),
        Some((-1.0, 2.0, 0)),
        None,
    ];
    const CUT: [Option<(f64, f64, u8)>; 11] = [
        Some((-3.0, 2.0, 1)),
        Some((-2.7357, 2.1746, 4)),
        Some((-2.4714, 2.3491, 4)),
        Some((-2.33, 2.41, 3)),
        Some((-2.14, 2.405, 0)),
        None,
        Some((-1.74, 2.2894, 1)),
        Some((-1.5874, 2.2329, 0)),
        Some((-1.2977, 2.1214, 0)),
        Some((-1.0, 2.0, 0)),
        None,
    ];
    let down = |x| [150.0, 170.0, 185.0, 200.0, 230.0].map(|y| square_at(x, y));
    let rub = |wb: &mut Workbench, x| {
        wb.begin_rub();
        for square in down(x) {
            wb.rub_stroke(find(wb, "stroke1"), square);
        }
        wb.end_gesture();
    };
    let script = "A = (0, 0)\nstroke1 = PenStroke((-3, 2), (-2.33, 2.41), (-1, 2))";
    let mut wb = opened(script, &[]);
    rub(&mut wb, 303.0);
    let mut live = CUT;
    live[1] = Some((-2.73570905982906, 2.1745548717948715, 4));
    live[2] = Some((-2.4714181196581193, 2.3491097435897434, 4));
    live[4] = Some((-2.14, 2.405012542784265, 0));
    live[6] = Some((-1.7400000000000002, 2.2893546018108095, 1));
    live[7] = Some((-1.5874400000000002, 2.23288, 0));
    live[8] = Some((-1.2976800000000002, 2.12136, 0));
    assert_recorded(&wb, "stroke1", &live, "cut");
    for _ in 0..2 {
        assert!(wb.undo());
        assert_recorded(&wb, "stroke1", &WHOLE, "undo");
        assert!(wb.redo());
        assert_recorded(&wb, "stroke1", &CUT, "redo");
    }
    rub(&mut wb, 270.0);
    let twice = [
        Some((-3.0, 2.0, 1)),
        Some((-2.8000000000000003, 2.1315685974002823, 0)),
        None,
        Some((-2.4000000000000004, 2.3761047507681607, 1)),
        Some((-2.33, 2.41, 0)),
        Some((-2.14, 2.405, 0)),
        None,
        Some((-1.74, 2.2894, 1)),
        Some((-1.5874, 2.2329, 0)),
        Some((-1.2977, 2.1214, 0)),
        Some((-1.0, 2.0, 0)),
        None,
    ];
    assert_recorded(&wb, "stroke1", &twice, "second cut");
    assert!(wb.undo());
    assert_recorded(&wb, "stroke1", &CUT, "undo of the second cut");
    assert!(wb.undo());
    assert_recorded(&wb, "stroke1", &WHOLE, "undo of the first cut");
}

/// Recorded: a step that holds the document reads every stroke of it from
/// its XML at undo and redo, and so does a new definition of an object that
/// others read, but not one of an object alone.
#[test]
fn a_document_that_is_read_again_has_the_strokes_of_its_file() {
    const FILE: [Option<(f64, f64, u8)>; 3] = [Some((1.0, 1.0, 1)), Some((2.0, 2.1235, 0)), None];
    const TYPED: [Option<(f64, f64, u8)>; 3] =
        [Some((1.0, 1.0, 1)), Some((2.0, 2.123456789, 0)), None];
    const STROKE: &str = "stroke1 = PenStroke((1, 1), (2, 2.123456789))";
    let mut wb = opened("A = (0, 0)\nB = (2, 1)", &[]);
    wb.run_line(STROKE).unwrap();
    play(&mut wb, &Z, 1, false);
    assert_recorded(&wb, "stroke1", &TYPED, "typed");
    play(&mut wb, &Undo, 1, false);
    assert_recorded(&wb, "stroke1", &FILE, "undo");
    play(&mut wb, &Redo, 1, false);
    assert_recorded(&wb, "stroke1", &FILE, "redo");
    // the journal has the same points
    assert!(wb.snapshot_text().contains("2.1235"));
    assert!(!wb
        .snapshot_text()
        .contains("$penStroke(1.0, 1.0, 1.0, 2.0, 2.123456789"));

    for (dependent, read) in [("", false), ("c = Circle(A, B)", true)] {
        let mut wb = opened("A = (0, 0)\nB = (2, 1)", &[]);
        if read {
            wb.run_line(dependent).unwrap();
        }
        wb.run_line(STROKE).unwrap();
        wb.run_line("A = B + (1, 1)").unwrap();
        let expected = if read { FILE } else { TYPED };
        assert_recorded(&wb, "stroke1", &expected, dependent);
    }
}

/// Recorded: a short gesture of the pen has no break in the document, and
/// gets it from the undo and the redo of its step, which read its XML.
#[test]
fn a_short_gesture_of_the_pen_gets_its_break_from_an_undo() {
    let codes = |wb: &Workbench| -> Vec<Option<u8>> {
        let stroke = wb.construction().stroke(find(wb, "stroke1")).unwrap();
        let points = points_of(stroke);
        points.iter().map(|p| p.map(|(.., code)| code)).collect()
    };
    let (dot, line) = (
        pen_line((1.0, 1.0), (1.0, 1.0)),
        pen_line((-3.0, 2.0), (-1.0, 2.0)),
    );
    let mut wb = opened(A, &[]);
    wb.run_tool_lines(&["stroke1 = $penStrokeRaw(1, 1, 1, 1, 1, 0)".to_owned()])
        .unwrap();
    wb.end_tool_use();
    wb.store_new_stroke(find(&wb, "stroke1"));
    assert_eq!(codes(&wb), [Some(1), Some(0)]);
    assert_eq!(dot.len(), 2);
    assert!(wb.extend_pen_path(find(&wb, "stroke1"), &line));
    assert_eq!(codes(&wb), [Some(1), Some(0), Some(1), Some(0)]);
    let one = [Some(1), Some(0), None];
    let two = [Some(1), Some(0), None, Some(1), Some(0), None];
    assert!(wb.undo());
    assert_eq!(codes(&wb), one);
    assert!(wb.undo());
    assert_eq!(shown(&wb), "A(0, 0)");
    assert!(wb.redo());
    assert_eq!(codes(&wb), one);
    assert!(wb.redo());
    assert_eq!(codes(&wb), two);
    // the pen goes on with the stroke that the undo left
    assert!(wb.undo());
    assert!(wb.extend_pen_path(find(&wb, "stroke1"), &line));
    assert_eq!(codes(&wb), [Some(1), Some(0), None, Some(1), Some(0)]);
}

/// Recorded: the pen goes on with its last stroke, also when another object
/// was made after it, and the stroke keeps its place in the construction.
#[test]
fn the_pen_goes_on_with_a_stroke_that_is_not_the_last_object() {
    let steps = [
        (Pen, "A(0, 0) stroke1:1"),
        (Z, "A(0, 0) stroke1:1 Z(-4, 3)"),
        (More, "A(0, 0) stroke1:2 Z(-4, 3)"),
        (Undo, "A(0, 0) stroke1:1 Z(-4, 3)"),
        (Undo, "A(0, 0)"),
        (Redo, "A(0, 0) stroke1:1 Z(-4, 3)"),
        (Redo, "A(0, 0) stroke1:2 Z(-4, 3)"),
        (Undo, "A(0, 0) stroke1:1 Z(-4, 3)"),
        (Undo, "A(0, 0)"),
        (Undo, "A(0, 0)"),
    ];
    check(A, &[], 1, &steps);
}

/// Recorded: the eraser cuts the copy of a stroke (`AttachCopyToView`), and a
/// pinned stroke is one. The cut is a step, but the copy is whole again as
/// soon as it is computed: after the undo and the redo of the step, which type
/// its command, after a move of the view and in an opened file.
#[test]
fn a_cut_of_a_copy_lasts_until_the_copy_is_computed() {
    const PINNED: &str = "A = (0, 0)\n\
         stroke1 = AttachCopyToView(PenStroke((-3, 2), (-1, 2)), 1)";
    let cut = |wb: &mut Workbench| {
        wb.begin_rub();
        assert_eq!(wb.rub_stroke(find(wb, "stroke1"), SQUARE), Rubbed::Part);
        wb.end_gesture();
        assert_eq!(shown(wb), "A(0, 0) stroke1:2");
        assert_eq!(wb.undo_depth(), (1, 0));
    };
    let mut wb = opened(PINNED, &[]);
    cut(&mut wb);
    let archive = wb.export_ggb(None).unwrap();
    for _ in 0..2 {
        assert!(wb.undo());
        assert_eq!(shown(&wb), "A(0, 0) stroke1:1");
        assert!(wb.redo());
        assert_eq!(shown(&wb), "A(0, 0) stroke1:1");
    }
    assert_eq!(wb.undo_depth(), (1, 0));
    // the file states the cut in the element and the command makes it whole
    let mut opened_again = Workbench::default();
    opened_again.load_bytes(&archive, "cut.ggb").unwrap();
    assert_eq!(shown(&opened_again), "A(0, 0) stroke1:1");

    // a change of other objects computes no copy, a document read again does
    let mut wb = opened(PINNED, &[]);
    cut(&mut wb);
    play(&mut wb, &Z, 1, false);
    assert_eq!(shown(&wb), "A(0, 0) stroke1:2 Z(-4, 3)");
    play(&mut wb, &Line("Delete(Z)"), 1, false);
    assert_eq!(shown(&wb), "A(0, 0) stroke1:2");
    play(&mut wb, &Undo, 1, false);
    assert_eq!(shown(&wb), "A(0, 0) stroke1:1 Z(-4, 3)");

    // a square over all of it deletes the copy
    let mut wb = opened(PINNED, &[]);
    let id = find(&wb, "stroke1");
    wb.begin_rub();
    assert_eq!(wb.rub_stroke(id, [-4.0, 1.0, 4.0, 2.0]), Rubbed::All);
    assert!(wb.delete_or_set_undefined(id));
    wb.end_gesture();
    assert_eq!(shown(&wb), "A(0, 0)");
    assert!(wb.undo());
    assert_eq!(shown(&wb), "A(0, 0) stroke1:1");
}

/// Recorded: a copied stroke comes from its XML, and the original stays.
#[test]
fn a_pasted_stroke_has_the_points_of_its_file() {
    let mut wb = opened(A, &[]);
    wb.run_tool_lines(&["stroke1 = $penStrokeRaw(1, 1, 1, 2, 2.123456789, 0)".to_owned()])
        .unwrap();
    wb.end_tool_use();
    let copied = wb.copy_objects(&["stroke1".to_owned()]).unwrap();
    wb.paste_objects(&mut copied.unwrap()).unwrap();
    let line = |y, last: &[Option<(f64, f64, u8)>]| {
        [&[Some((1.0, 1.0, 1)), Some((2.0, y, 0))], last].concat()
    };
    assert_recorded(&wb, "stroke1", &line(2.123456789, &[]), "original");
    assert_recorded(&wb, "stroke1_{1}", &line(2.1235, &[None]), "copy");
}
