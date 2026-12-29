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

/// The drag of `draw` is the input measured in the reference at 112919f: a
/// press at (-3, 2), ten evenly spaced drags to (-1, 2) and the release
/// there, at 50 px a unit. `EuclidianPen.addPointPenMode` keeps five of the
/// eleven positions and `GeoLocusStroke.appendPointArray` makes one cubic
/// piece and three lines of them, not a line for every sample.
#[test]
fn a_stroke_of_the_pen_has_the_points_the_reference_makes_of_its_drag() {
    use geo_kernel::algo::stroke::Segment::{Control, Curve, Line, Move};
    let mut h = harness("A = (0, 0)");
    draw(&mut h, 2.0);
    let c = h.state().wb.construction();
    let points = &c.stroke(c.id("stroke1").expect("stroke1")).unwrap().points;
    let expected = [
        (Move, -3.0),
        (Control, -2.866_666_666_666_666_7),
        (Control, -2.664_583_333_333_333_3),
        (Curve, -2.393_75),
        (Line, -1.668_750_000_000_000_2),
        (Line, -1.175),
        (Line, -1.0),
    ];
    assert_eq!(points.len(), expected.len() + 1, "{points:?}");
    for (n, (point, (segment, x))) in points.iter().zip(expected).enumerate() {
        assert!(
            point.segment == segment
                && (point.x - x).abs() <= 1e-9
                && (point.y - 2.0).abs() <= 1e-9,
            "point {n}: {point:?}, expected {segment:?} at {x}"
        );
    }
    assert!(!points[expected.len()].is_defined(), "{points:?}");
    // the stroke is one line on the screen, and one step
    assert_eq!(drawing(&h).1, [1]);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
}

/// The name of the only pen stroke and the lines it draws, with their points.
fn stroke(h: &Harness<'_, App>) -> (String, Vec<Vec<(f64, f64)>>) {
    let c = h.state().wb.construction();
    // the unnamed stroke that a pinned one reads is not drawn
    let named = |id: &geo_kernel::Id| !c.label(*id).starts_with('\0');
    let mut strokes = c.ids().filter(|&id| c.stroke(id).is_some()).filter(named);
    let id = strokes.next().expect("a pen stroke");
    assert!(strokes.next().is_none(), "more than one pen stroke");
    (c.label(id).to_owned(), c.stroke(id).unwrap().runs(8))
}

/// `stroke` once the reference read it again, as every undo and redo does:
/// with the five digits and the breaks of a file.
fn read_stroke(h: &Harness<'_, App>) -> (String, Vec<Vec<(f64, f64)>>) {
    let (name, lines) = stroke(h);
    let c = h.state().wb.construction();
    let read = c.stroke(c.id(&name).unwrap()).unwrap().read_again();
    (name, read.map_or(lines, |read| read.runs(8)))
}

/// Draws a stroke at the height 2 and drags A with the move tool, then clicks
/// on nothing, which leaves nothing selected. The reference deletes what is
/// selected when the move tool gives way to the delete tool, so the eraser of
/// these tests must start without a selection to show only what its drag
/// takes.
fn stroke_and_drag_without_selection(h: &mut Harness<'_, App>) {
    draw(h, 2.0);
    h.state_mut().select_tool(Tool::Move);
    drag(h, world(0.0, 0.0), world(1.0, 1.0));
    let a = h.state().wb.construction().id("A");
    assert_eq!(h.state().wb.selected, a, "the drag selects A");
    click(h, world(3.0, 1.0));
    assert_eq!(h.state().wb.selected, None, "the click on nothing");
    assert!(h.state().selected_ids().is_empty(), "the click on nothing");
}

/// Half the side of the square of the eraser in the units of the drawing.
/// The view of these tests is the one `world` assumes: 50 px a unit on both
/// axes, with (-2, 2) where `world` puts it.
fn eraser_reach(h: &Harness<'_, App>) -> f64 {
    let (rect, t) = h.state().view.unwrap();
    assert!((t.xscale() - 50.0).abs() < 1e-9, "{}", t.xscale());
    assert!((t.yscale() - 50.0).abs() < 1e-9, "{}", t.yscale());
    let (sx, sy) = t.world_to_screen(-2.0, 2.0);
    let shown = crate::geom::ToEgui::egui(rect.min) + egui::vec2(sx as f32, sy as f32);
    let assumed = world(-2.0, 2.0);
    assert!((shown - assumed).length() < 1e-3, "{shown:?} {assumed:?}");
    h.state().wb.eraser_size() / 2.0 / t.xscale()
}

/// A drag of the eraser across a stroke takes only what is under its square
/// (`ModeDeleteLocus.handleMouseDraggedForDelete` hands the square of 20 px
/// to `GeoLocusStroke.deletePart` and deletes the stroke only when nothing
/// visible is left). The recorded drag from (-2, 1) to (-2, 3) leaves two
/// lines of the same stroke, which end and begin half a square beside -2.
///
/// Nothing was deleted, so the reference stores the stroke alone, before and
/// after (`storeUndoAfterDrag`: `setStitching(hasDeletedElements())`): the
/// undo draws the stroke whole again and leaves the drag of A before it,
/// which is undone by itself.
#[test]
fn the_eraser_takes_a_part_of_a_stroke_and_its_undo_leaves_the_drag_before_it() {
    let mut h = harness("A = (0, 0)");
    stroke_and_drag_without_selection(&mut h);
    let reach = eraser_reach(&h);
    let (name, whole) = read_stroke(&h);
    assert_eq!(whole.len(), 1);
    let (begin, end) = (whole[0][0], *whole[0].last().unwrap());
    let near = |(x, y): (f64, f64), (wanted_x, wanted_y): (f64, f64)| {
        (x - wanted_x).abs() < 1e-9 && (y - wanted_y).abs() < 1e-9
    };
    assert!(
        near(begin, (-3.0, 2.0)) && near(end, (-1.0, 2.0)),
        "{whole:?}"
    );
    h.state_mut().select_tool(Tool::Delete);
    drag(&mut h, world(-2.0, 1.0), world(-2.0, 3.0));
    // 20 px at 50 px a unit: the lines end at -2.2 and begin at -1.8
    let cuts = [(-2.0 - reach, 2.0), (-2.0 + reach, 2.0)];
    assert!(near(cuts[0], (-2.2, 2.0)) && near(cuts[1], (-1.8, 2.0)));
    let parted = |h: &Harness<'_, App>, when: &str| {
        let (label, lines) = stroke(h);
        assert_eq!(label, name, "{when}: the stroke is the object it was");
        assert_eq!(lines.len(), 2, "{when}: {lines:?}");
        let ends = [lines[0][0], *lines[0].last().unwrap()];
        let begins = [lines[1][0], *lines[1].last().unwrap()];
        assert!(near(ends[0], begin), "{when}: {lines:?}");
        assert!(near(ends[1], cuts[0]), "{when}: {lines:?}");
        assert!(near(begins[0], cuts[1]), "{when}: {lines:?}");
        assert!(near(begins[1], end), "{when}: {lines:?}");
        // both cuts are at the height of the stroke
        assert!((ends[1].1 - begins[0].1).abs() < 1e-9, "{when}: {lines:?}");
    };
    let (from, to) = ((0.0, 0.0), (1.0, 1.0));
    assert_eq!(drawing(&h), (to, vec![2]));
    parted(&h, "after the drag");
    assert_eq!(h.state().wb.undo_depth(), (3, 0));
    let steps: [(Step, _, Vec<usize>); 6] = [
        (undo, to, vec![1]),
        (undo, from, vec![1]),
        (undo, from, vec![]),
        (redo, from, vec![1]),
        (redo, to, vec![1]),
        (redo, to, vec![2]),
    ];
    for (n, (step, a, lines)) in steps.into_iter().enumerate() {
        step(&mut h);
        assert_eq!(drawing(&h), (a, lines.clone()), "{n}");
        if lines == [1] {
            // the stroke of the pen, not a line that was put together
            assert_eq!(stroke(&h), (name.clone(), whole.clone()), "{n}");
        }
    }
    parted(&h, "after the last redo");
    assert_eq!(h.state().wb.undo_depth(), (3, 0));
}

/// A drag of the eraser along the whole stroke, from (-4, 2) to (0, 2),
/// leaves nothing visible of it, and then the reference deletes the stroke
/// (`deletePartOfPenStroke` returns false and the stroke stays in the hits
/// that `handleMouseDraggedForDelete` deletes). A deletion makes the step of
/// the drag keep the document (`DefaultDeletionExecutor.storeUndoAction`),
/// so its undo goes back to the last whole document, before the drag of A.
#[test]
fn the_undo_of_the_eraser_draws_the_stroke_again_and_takes_a_drag_back() {
    let mut h = harness("A = (0, 0)");
    stroke_and_drag_without_selection(&mut h);
    eraser_reach(&h);
    h.state_mut().select_tool(Tool::Delete);
    drag(&mut h, world(-4.0, 2.0), world(0.0, 2.0));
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

/// Every move of the eraser that meets a stroke runs its update script
/// (`GeoLocusStroke.deletePart` ends with `updateCascade`), and the undo and
/// the redo of the drag run it once each. The recorded counts for the places
/// of single events are in `eraser_events_tests` of the workbench.
#[test]
fn the_eraser_runs_the_update_script_of_a_stroke() {
    let fields = ["stroke1", GGBSCRIPT, UPDATE, "SetValue(k, k + 1)"];
    let script = fields.map(encode_text).join(", ");
    let mut h = harness(&format!(
        "k = 0\nstroke1 = PenStroke((-3, 2), (-1, 2))\n$objectScripts({script})"
    ));
    allow_scripts(&mut h);
    eraser_reach(&h);
    h.state_mut().select_tool(Tool::Delete);
    drag(&mut h, world(-2.0, 1.0), world(-2.0, 3.0));
    assert_cut_at_minus_two(&h, "stroke1", "after the drag");
    let [hits] = numbers(&h, ["k"]);
    assert!(hits >= 1.0, "{hits}");
    for (step, runs) in [(undo as Step, 1.0), (redo, 2.0), (undo, 3.0)] {
        step(&mut h);
        assert_eq!(numbers(&h, ["k"]), [hits + runs]);
    }
}

/// A window that loses its focus gives the drag of the eraser up: also the
/// copy of a stroke, whose cut is in no journal, is whole again.
#[test]
fn the_eraser_that_the_window_stops_leaves_a_pinned_stroke_whole() {
    let source = "stroke1 = AttachCopyToView(PenStroke((-3, 2), (-1, 2)), 1)";
    // a document of a pinned stroke alone opens in another view
    let mut h = harness("A = (0, 0)");
    eraser_reach(&h);
    h.state_mut().wb.run_line(source).unwrap();
    h.run();
    let (whole, depth) = (stroke(&h), h.state().wb.undo_depth());
    h.state_mut().select_tool(Tool::Delete);
    let (from, to) = (world(-2.0, 1.0), world(-2.0, 2.0));
    moved(&mut h, from);
    button(&mut h, from, true);
    for part in 1..=10 {
        moved(&mut h, from + (to - from) * (part as f32 / 10.0));
    }
    assert_eq!(stroke(&h).1.len(), 2, "the drag cuts the copy");
    h.input_mut().events.push(Event::WindowFocused(false));
    h.run();
    assert_eq!(stroke(&h), whole);
    assert_eq!(h.state().wb.undo_depth(), depth);
    button(&mut h, to, false);
    assert_eq!(stroke(&h), whole);
}

/// Asserts that the only stroke is `name`, cut where a square of the eraser
/// around `x = -2` leaves it: two lines at the height 2 that end at -2.2 and
/// begin at -1.8 (20 px at 50 px a unit).
fn assert_cut_at_minus_two(h: &Harness<'_, App>, name: &str, when: &str) {
    let (label, lines) = stroke(h);
    assert_eq!(label, name, "{when}: the stroke is the object it was");
    assert_eq!(lines.len(), 2, "{when}: {lines:?}");
    let near =
        |(x, y): (f64, f64), wanted: f64| (x - wanted).abs() < 1e-9 && (y - 2.0).abs() < 1e-9;
    assert!(near(lines[0][0], -3.0), "{when}: {lines:?}");
    assert!(near(*lines[0].last().unwrap(), -2.2), "{when}: {lines:?}");
    assert!(near(lines[1][0], -1.8), "{when}: {lines:?}");
    assert!(near(*lines[1].last().unwrap(), -1.0), "{when}: {lines:?}");
}

/// A press of the secondary button at `from`, one move to `to` if it is
/// another place, and the release there.
fn secondary_gesture(h: &mut Harness<'_, App>, from: Pos2, to: Pos2) {
    moved(h, from);
    press(h, from, true, PointerButton::Secondary);
    // a frame with no event: the move is none of the press's frame
    h.step();
    if to != from {
        moved(h, to);
    }
    press(h, to, false, PointerButton::Secondary);
    h.run();
}

/// The pen's drag with the secondary button erases pen strokes only:
/// `EuclidianPen.handleMouseDraggedForPenMode` calls
/// `handleMouseDraggedForDelete(e, true)`, whose `onlyStrokes` removes every
/// other hit, also when the drag meets such an object before a stroke. Here
/// the drag from (-2, 0) to (-2, 3) goes over the point A at (-2, 0.6) and
/// then across the stroke: A stays, the stroke is cut, the view does not pan
/// and the drag is one step that holds the stroke alone. The same way with
/// the delete tool (`forceOnlyStrokes` false) meets A first and deletes it.
#[test]
fn the_secondary_drag_of_the_pen_cuts_strokes_and_leaves_other_objects() {
    const SOURCE: &str = "A = (-2, 0.6)";
    let (from, to) = (world(-2.0, 0.0), world(-2.0, 3.0));
    let a = (-2.0, 0.6);
    let mut h = harness(SOURCE);
    draw(&mut h, 2.0);
    eraser_reach(&h);
    let (name, whole) = read_stroke(&h);
    assert_eq!(whole.len(), 1);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    let camera = h.state().camera;
    drag_button(&mut h, from, to, PointerButton::Secondary);
    assert_eq!(labels(&h), ["A", name.as_str()], "A is not a stroke");
    assert_eq!(drawing(&h), (a, vec![2]));
    assert_cut_at_minus_two(&h, &name, "after the drag");
    assert_eq!(h.state().camera, camera, "the drag panned");
    assert!(!h.state().erasing);
    assert_eq!(h.state().tool.tool(), Tool::PenStroke);
    assert_eq!(h.state().wb.undo_depth(), (2, 0), "one step for the drag");
    undo(&mut h);
    assert_eq!(drawing(&h), (a, vec![1]));
    assert_eq!(stroke(&h), (name.clone(), whole));
    redo(&mut h);
    assert_eq!(drawing(&h), (a, vec![2]));
    assert_cut_at_minus_two(&h, &name, "after the redo");

    // the delete tool's eraser on the same way takes the point it met first
    let mut h = harness(SOURCE);
    draw(&mut h, 2.0);
    h.state_mut().select_tool(Tool::Delete);
    drag(&mut h, from, to);
    assert!(!labels(&h).iter().any(|label| label == "A"), "A stayed");
}

/// The pen's eraser starts with the first drag event: `wrapMouseDragged`
/// hands the event to the pen and returns before any look at
/// `draggingBeyondThreshold`, which gates only the delete tool's drag, and
/// the release stores the step (`storeUndoAfterDrag` runs for a set deletion
/// rectangle). So a press on the stroke, a move of 2 px and the release cut
/// the stroke, as one step. A press and a release with no move between them
/// are no drag event: nothing is erased and nothing stored. Neither pans.
#[test]
fn the_secondary_drag_of_the_pen_erases_from_its_first_move() {
    let mut h = harness("A = (0, 0)");
    draw(&mut h, 2.0);
    eraser_reach(&h);
    let (name, drawn) = stroke(&h);
    let (_, whole) = read_stroke(&h);
    assert_eq!(whole.len(), 1);
    let camera = h.state().camera;
    let on = world(-2.0, 2.0);

    secondary_gesture(&mut h, on, on);
    assert_eq!(stroke(&h), (name.clone(), drawn), "no move");
    assert_eq!(drawing(&h), ((0.0, 0.0), vec![1]));
    assert_eq!(h.state().wb.undo_depth(), (1, 0), "no move is no step");
    assert!(!h.state().erasing);

    // 2 px down: within the click threshold, and the stroke is still under
    // the square, whose sides are where they were
    secondary_gesture(&mut h, on, on + egui::vec2(0.0, 2.0));
    assert_cut_at_minus_two(&h, &name, "after the short drag");
    assert_eq!(drawing(&h), ((0.0, 0.0), vec![2]));
    assert_eq!(h.state().camera, camera, "the short drag panned");
    assert!(!h.state().erasing);
    assert_eq!(h.state().tool.tool(), Tool::PenStroke);
    assert_eq!(
        h.state().wb.undo_depth(),
        (2, 0),
        "the short drag is a step"
    );
    undo(&mut h);
    assert_eq!(stroke(&h), (name.clone(), whole));
    assert_eq!(h.state().wb.undo_depth(), (1, 1));
    redo(&mut h);
    assert_cut_at_minus_two(&h, &name, "after the redo");
}

/// The document of the measurement below, saved and opened again: the point
/// A and a straight stroke at the height 2 whose thickness is 12, in the
/// standard view of 50 px a unit.
fn reopened_thick_stroke() -> Harness<'static, App> {
    let source = "A = (0, 0)\nstroke1 = PenStroke((-3, 2), (-1, 2))";
    let mut wb = Workbench::from_script(source).unwrap();
    wb.run_line("SetLineThickness(stroke1, 12)").unwrap();
    let [_, file] = super::property_window::reopened(&wb);
    let mut app = without_sidebar(App::new(file, None));
    app.camera = Some(geo_app_core::view::Camera::STANDARD);
    let mut h = Harness::builder()
        .with_size(egui::vec2(SIZE.0 + 2.0 * MARGIN, SIZE.1 + 2.0 * MARGIN))
        .with_pixels_per_point(1.0)
        .with_context_setup(|ctx| ctx.set_fonts(crate::theme::fonts()))
        .build_ui_state(|ui, app: &mut App| crate::app::show(app, ui), app);
    h.run();
    let c = h.state().wb.construction();
    let id = c.id("stroke1").expect("stroke1");
    assert_eq!(c.drawing_style(id).line_thickness, 12, "the file's look");
    h
}

/// Where the view that is shown draws the place `(x, y)` of the drawing.
fn shown_at(h: &Harness<'_, App>, x: f64, y: f64) -> Pos2 {
    let (rect, t) = h.state().view.unwrap();
    assert!((t.xscale() - 50.0).abs() < 1e-9, "{}", t.xscale());
    assert!((t.yscale() - 50.0).abs() < 1e-9, "{}", t.yscale());
    let (sx, sy) = t.world_to_screen(x, y);
    crate::geom::ToEgui::egui(rect.min) + egui::vec2(sx as f32, sy as f32)
}

/// Measured in the reference at 112919f, pen mode, the secondary button
/// pressed at (-2, y) and dragged to (-1.6, y) over a stroke 12 thick, which
/// is drawn 6 px wide. For y = 2.22 and 2.24 the square of 20 px meets the
/// drawn stroke, 11 and 12 px above its line, and holds none of its points:
/// the stroke is exactly as it was, and yet the drag is a step, as the first
/// undo leaves the point P made before it and the second takes P.
/// `ModeDeleteLocus.handleMouseDraggedForDelete` keeps every stroke among
/// its hits (`dragUpdateStore.addIfNotPresent`) before
/// `deletePartOfPenStroke`, and `storeUndoAfterDrag` stores what was kept
/// whether its points changed or not. For y = 2.28 and 2.32 the square
/// misses the stroke: no step, and the first undo takes P. A press and
/// release with no move on the stroke, and a drag over nothing, are no step
/// either.
#[test]
fn the_pens_eraser_on_the_edge_of_a_thick_stroke_is_a_step_that_changes_nothing() {
    let points = |h: &Harness<'_, App>| {
        let c = h.state().wb.construction();
        format!("{:?}", c.stroke(c.id("stroke1").expect("stroke1")))
    };
    let has_p = |h: &Harness<'_, App>| labels(h).iter().any(|label| label == "P");
    for (y, hit) in [(2.22, true), (2.24, true), (2.28, false), (2.32, false)] {
        let mut h = reopened_thick_stroke();
        h.state_mut().wb.run_line("P = (2, 2)").unwrap();
        h.run();
        h.state_mut().select_tool(Tool::PenStroke);
        h.run();
        let (depth, _) = h.state().wb.undo_depth();
        assert!(depth >= 1, "{y}: P is a step");
        let (whole, lines, codes) = (points(&h), stroke(&h), pen_codes(&h.state().wb));
        let camera = h.state().camera;

        // no drag event, on the stroke; and a drag over nothing
        let on = shown_at(&h, -2.0, 2.0);
        secondary_gesture(&mut h, on, on);
        let (from, to) = (shown_at(&h, 3.0, -2.0), shown_at(&h, 3.4, -2.0));
        secondary_gesture(&mut h, from, to);
        assert_eq!(h.state().wb.undo_depth(), (depth, 0), "{y}: no step yet");
        assert_eq!(points(&h), whole, "{y}");

        let (from, to) = (shown_at(&h, -2.0, y), shown_at(&h, -1.6, y));
        secondary_gesture(&mut h, from, to);
        assert!(!h.state().erasing, "{y}");
        assert_eq!(h.state().tool.tool(), Tool::PenStroke, "{y}");
        assert_eq!(h.state().camera, camera, "{y}: the drag panned");
        // no physical change: the points, the lines and their codes
        assert_eq!(points(&h), whole, "{y}");
        assert_eq!(stroke(&h), lines, "{y}");
        assert_eq!(pen_codes(&h.state().wb), codes, "{y}");
        assert!(has_p(&h), "{y}");
        let steps = depth + usize::from(hit);
        assert_eq!(
            h.state().wb.undo_depth(),
            (steps, 0),
            "{y}: a hit is a step"
        );

        undo(&mut h);
        assert_eq!(has_p(&h), hit, "{y}: after the first undo");
        assert_eq!(stroke(&h), lines, "{y}: after the first undo");
        assert_eq!(h.state().wb.undo_depth(), (steps - 1, 1), "{y}");
        if hit {
            // the step set the stroke alone: no document was read again
            assert_eq!(points(&h), whole, "{y}: after the first undo");
            undo(&mut h);
            assert!(!has_p(&h), "{y}: the second undo takes P");
            assert_eq!(stroke(&h), lines, "{y}: after the second undo");
            assert_eq!(h.state().wb.undo_depth(), (depth - 1, 2), "{y}");
        }
    }
}

/// Recorded: the pen goes on with its last stroke within a second and a half,
/// also when its secondary button erased another one meanwhile, whole or in
/// part, or cut that stroke itself. A new stroke starts when the last one was
/// erased (`EuclidianPen.remove`).
#[test]
fn the_pen_goes_on_with_its_stroke_after_it_erased() {
    // the pen draws a dot at (-3, 3), and a line at 2 as another stroke
    let drawn = || {
        let mut h = harness("A = (0, 0)");
        h.state_mut().select_tool(Tool::PenStroke);
        pen_gesture(&mut h, vec![(-3.0, 3.0), (-3.0, 3.0)]);
        h.state_mut().pen_group = None;
        pen_gesture(&mut h, vec![(-3.0, 2.0), (-1.0, 2.0)]);
        h.run();
        assert_eq!(drawing(&h).1, [1, 1]);
        h
    };
    let after = |from: Pos2, to: Pos2| {
        let mut h = drawn();
        secondary_gesture(&mut h, from, to);
        pen_gesture(&mut h, vec![(-3.0, 0.0), (-1.0, 0.0)]);
        h
    };
    // the dot is gone, and stroke2 goes on
    let h = after(world(-3.0, 3.1), world(-3.0, 3.0));
    assert_eq!(labels(&h), ["A", "stroke2"]);
    assert_eq!(drawing(&h).1, [2]);
    // stroke2 is cut, and goes on
    let h = after(world(-2.0, 2.1), world(-2.0, 2.0));
    assert_eq!(labels(&h), ["A", "stroke1", "stroke2"]);
    assert_eq!(drawing(&h).1, [1, 3]);
    // stroke2 is gone: the next gesture is a new one
    let mut h = drawn();
    let (from, to) = (world(-3.5, 2.0), world(-0.5, 2.0));
    drag_button(&mut h, from, to, PointerButton::Secondary);
    assert_eq!(labels(&h), ["A", "stroke1"]);
    pen_gesture(&mut h, vec![(-3.0, 0.0), (-1.0, 0.0)]);
    assert_eq!(drawing(&h).1, [1, 1]);
}

/// Recorded: a stroke has the look of the pen and not that of new lines
/// (`EuclidianPen.addPointsToPolyLine`): thickness 6, opaque and no tooltip.
#[test]
fn a_stroke_of_the_pen_has_the_look_of_the_pen() {
    let mut h = harness("A = (0, 0)");
    draw(&mut h, 2.0);
    let check = |wb: &Workbench| {
        let c = wb.construction();
        let id = c.id("stroke1").unwrap();
        let drawing = c.drawing_style(id);
        assert_eq!(
            (drawing.line_thickness, drawing.color),
            (6, Some([28, 28, 31]))
        );
        let look = c.appearance(id);
        assert_eq!((look.line_opacity, look.tooltip), (Some(255), Some(2)));
    };
    check(&h.state().wb);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    undo(&mut h);
    redo(&mut h);
    check(&h.state().wb);
}

/// `EuclidianStyleBarD`: with the delete tool the style bar has the three
/// sizes of the eraser and not the buttons of the view. The square follows
/// the pointer while the drag erases (`EuclidianView.setDeletionRectangle`).
#[test]
fn the_style_bar_of_the_delete_tool_sets_the_size_of_the_eraser() {
    let mut h = harness("A = (0, 0)");
    draw(&mut h, 2.0);
    h.state_mut().style_bar = true;
    h.run();
    let grid = geo_app_core::text::label(geo_app_core::text::Label::Grid);
    assert_eq!(h.query_all_by_label("Średnia").count(), 0);
    assert_eq!(h.query_all_by_label(grid).count(), 1);
    h.state_mut().select_tool(Tool::Delete);
    h.run();
    assert_eq!(h.query_all_by_label(grid).count(), 0);
    let sizes: Vec<f64> = crate::canvas::ERASER_SIZE_NAMES
        .into_iter()
        .map(|name| {
            h.get_by_label(name).click();
            h.run();
            h.state().wb.eraser_size()
        })
        .collect();
    assert_eq!(sizes, [20.0, 40.0, 80.0]);
    h.get_by_label("Średnia").click();
    h.run();
    h.state_mut().style_bar = false;
    h.run();

    let (from, to) = (world(-2.0, 1.0), world(-2.0, 3.0));
    moved(&mut h, from);
    press(&mut h, from, true, PointerButton::Primary);
    for part in 1..=10u8 {
        moved(&mut h, from + (to - from) * (f32::from(part) / 10.0));
    }
    assert!(h.state().erasing);
    let square = h.state().eraser_square.expect("the square");
    let (rect, _) = h.state().view.unwrap();
    let corner = crate::geom::ToEgui::egui(rect.min) + egui::vec2(square.0 as f32, square.1 as f32);
    assert!(
        (corner + egui::vec2(20.0, 20.0) - to).length() < 1.0,
        "{corner:?}"
    );
    press(&mut h, to, false, PointerButton::Primary);
    h.run();
    assert_eq!(h.state().eraser_square, None);
    let (_, lines) = stroke(&h);
    assert_eq!(lines.len(), 2, "{lines:?}");
    let near = |(x, _): (f64, f64), wanted: f64| (x - wanted).abs() < 1e-9;
    assert!(
        near(*lines[0].last().unwrap(), -2.4) && near(lines[1][0], -1.6),
        "{lines:?}"
    );
}

/// Only the pen erases with the secondary button: in another tool the same
/// short gesture on the stroke cuts nothing and deletes nothing (its first
/// move belongs to the temporary move mode of `wrapMouseDraggedND`).
#[test]
fn a_short_secondary_drag_of_another_tool_erases_nothing() {
    let mut h = harness("A = (0, 0)");
    draw(&mut h, 2.0);
    let (name, _) = stroke(&h);
    h.state_mut().select_tool(Tool::Segment);
    let on = world(-2.0, 2.0);
    secondary_gesture(&mut h, on, on + egui::vec2(0.0, 2.0));
    assert_eq!(labels(&h), ["A", name.as_str()]);
    assert_eq!(drawing(&h), ((0.0, 0.0), vec![1]), "the stroke is whole");
    assert!(!h.state().erasing);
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

/// The segment code of every point of `stroke1`, `None` for a break.
fn pen_codes(wb: &Workbench) -> Vec<Option<u8>> {
    let c = wb.construction();
    let stroke = c.stroke(c.id("stroke1").expect("stroke1")).unwrap();
    let code = |p: &geo_kernel::algo::stroke::StrokePoint| p.is_defined().then(|| p.segment.code());
    stroke.points.iter().map(code).collect()
}

type PenDrawing = (Vec<Vec<(f64, f64)>>, Option<[f64; 4]>);

/// The lines `stroke1` draws and its bounds.
fn pen_drawing(wb: &Workbench) -> PenDrawing {
    let c = wb.construction();
    let stroke = c.stroke(c.id("stroke1").expect("stroke1")).unwrap();
    (stroke.runs(8), stroke.bounds())
}

/// A gesture of the pen that follows the last one within the grouping time.
fn pen_gesture(h: &mut Harness<'_, App>, samples: Vec<(f64, f64)>) {
    let released = h.state().pen_group.map_or(10.0, |(.., released)| released);
    crate::canvas::finish_pen_stroke(h.state_mut(), samples, released + 0.5, released + 0.6);
}

const M: Option<u8> = Some(1);
const L: Option<u8> = Some(0);
/// The points of the pen of the drag measured in the reference (see
/// `a_stroke_of_the_pen_has_the_points_the_reference_makes_of_its_drag`): a
/// cubic piece, three lines and the break that ends a long gesture.
const LONG: [(f64, f64); 5] = [
    (-3.0, 2.0),
    (-2.8, 2.0),
    (-1.9875, 2.0),
    (-1.35, 2.0),
    (-1.0, 2.0),
];
const LONG_CODES: [Option<u8>; 8] = [M, Some(4), Some(4), Some(3), L, L, L, None];

/// Measured in the reference at 112919f with the real mouse: a press and a
/// release of the pen save two points, a move and a line to the same place
/// (`GeoLocusStroke.addSegment` adds no break), and a short gesture at once
/// after it two more, with no break between them. The reader of a file adds
/// the breaks (3 and 6 points after a reopen), and so do the undo and the
/// redo of a gesture; the journal does not.
#[test]
fn a_click_and_a_line_of_the_pen_have_no_break_until_a_file_is_read() {
    let mut h = harness("A = (0, 0)");
    h.state_mut().select_tool(Tool::PenStroke);
    // the real pointer: a press and a release in one place
    click(&mut h, world(1.0, 1.0));
    let wb = &h.state().wb;
    assert_eq!(pen_codes(wb), [M, L]);
    let (runs, bounds) = pen_drawing(wb);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].len(), 1, "a dot: {runs:?}");
    let (x, y) = runs[0][0];
    assert!((x - 1.0).abs() < 0.05 && (y - 1.0).abs() < 0.05, "{runs:?}");
    assert_eq!(bounds, Some([x, x, y, y]));
    assert_eq!(wb.undo_depth(), (1, 0));
    let dot = (runs, bounds);

    // a line at once after it goes on with the same stroke
    pen_gesture(&mut h, vec![(-3.0, 2.0), (-1.0, 2.0)]);
    let wb = &h.state().wb;
    assert!(wb.construction().id("stroke2").is_none());
    assert_eq!(pen_codes(wb), [M, L, M, L]);
    let (runs, bounds) = pen_drawing(wb);
    assert_eq!(runs[1..], [vec![(-3.0, 2.0), (-1.0, 2.0)]]);
    assert_eq!(runs[..1], dot.0[..]);
    assert_eq!(bounds, Some([-3.0, x, y, 2.0]));
    assert_eq!(wb.undo_depth(), (2, 0));
    let two = (runs, bounds);

    // the journal gives the raw points back, a file those of its reader
    let [native, archive] = super::property_window::reopened(wb);
    assert_eq!(pen_codes(&native), [M, L, M, L]);
    assert_eq!(pen_drawing(&native), two);
    assert_eq!(pen_codes(&archive), [M, L, None, M, L, None]);
    assert_eq!(pen_drawing(&archive).0.len(), 2);

    // every gesture is a step, whose undo and redo read the stroke with the
    // breaks of a file
    let (one, both) = ([M, L, None], [M, L, None, M, L, None]);
    undo(&mut h);
    assert_eq!(pen_codes(&h.state().wb), one);
    assert_eq!(pen_drawing(&h.state().wb), dot);
    let [native, archive] = super::property_window::reopened(&h.state().wb);
    assert_eq!(pen_codes(&native), one);
    assert_eq!(pen_codes(&archive), one);
    undo(&mut h);
    assert!(h.state().wb.construction().id("stroke1").is_none());
    redo(&mut h);
    assert_eq!(pen_codes(&h.state().wb), one);
    assert_eq!(pen_drawing(&h.state().wb), dot);
    redo(&mut h);
    assert_eq!(pen_codes(&h.state().wb), both);
    assert_eq!(pen_drawing(&h.state().wb), two);
    assert_eq!(h.state().wb.undo_depth(), (2, 0));
}

/// A long gesture ends with its break, also in one stroke with a short one:
/// the reference saves 2 + 7 and 7 + 2 points for its measured drag, and the
/// reader of the file one more, the break before the move or at the end.
#[test]
fn a_short_gesture_and_a_long_one_of_the_pen_are_joined_as_they_are() {
    let short = vec![(-3.0, 1.0), (-1.0, 1.0)];
    for short_first in [true, false] {
        let mut h = harness("A = (0, 0)");
        h.state_mut().select_tool(Tool::PenStroke);
        let (first, second) = if short_first {
            (short.clone(), LONG.to_vec())
        } else {
            (LONG.to_vec(), short.clone())
        };
        let (alone, raw, read): (Vec<_>, Vec<_>, Vec<_>) = if short_first {
            (
                vec![M, L],
                [&[M, L][..], &LONG_CODES[..]].concat(),
                [&[M, L, None][..], &LONG_CODES[..]].concat(),
            )
        } else {
            (
                LONG_CODES.to_vec(),
                [&LONG_CODES[..], &[M, L][..]].concat(),
                [&LONG_CODES[..], &[M, L, None][..]].concat(),
            )
        };
        pen_gesture(&mut h, first);
        assert_eq!(pen_codes(&h.state().wb), alone, "{short_first}");
        pen_gesture(&mut h, second);
        let wb = &h.state().wb;
        assert!(wb.construction().id("stroke2").is_none(), "{short_first}");
        assert_eq!(pen_codes(wb), raw, "{short_first}");
        let joined = pen_drawing(wb);
        assert_eq!(joined.0.len(), 2, "{short_first}");
        let bounds = joined.1.expect("bounds");
        assert!(
            bounds
                .iter()
                .zip([-3.0, -1.0, 1.0, 2.0])
                .all(|(got, wanted)| (got - wanted).abs() <= 1e-9),
            "{short_first}: {bounds:?}"
        );
        assert_eq!(wb.undo_depth(), (2, 0));
        let [native, archive] = super::property_window::reopened(wb);
        assert_eq!(pen_codes(&native), raw, "{short_first}");
        assert_eq!(pen_drawing(&native), joined, "{short_first}");
        assert_eq!(pen_codes(&archive), read, "{short_first}");
        assert_eq!(pen_drawing(&archive).0.len(), 2, "{short_first}");
        // the undo and the redo read the stroke as the archive does
        undo(&mut h);
        let left = if short_first {
            &[M, L, None][..]
        } else {
            &LONG_CODES[..]
        };
        assert_eq!(pen_codes(&h.state().wb), left, "{short_first}");
        redo(&mut h);
        assert_eq!(pen_codes(&h.state().wb), read, "{short_first}");
        assert_eq!(
            pen_drawing(&h.state().wb),
            pen_drawing(&archive),
            "{short_first}"
        );
    }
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

/// The drag of the point that the press made goes on after Escape, and the
/// point and its drag are one step (recorded: `escape_with_the_point_tool`,
/// see `recorded_steps`).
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
    assert_eq!(point(&h, "B"), (-2.0, 2.0));
    moved(&mut h, world(-1.0, 2.0));
    button(&mut h, world(-1.0, 2.0), false);
    assert_eq!(point(&h, "B"), (-1.0, 2.0));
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
