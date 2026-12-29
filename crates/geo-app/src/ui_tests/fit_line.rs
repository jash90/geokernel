//! The fit line tool in the window: its selection rectangle, its undo
//! step, and what cancels it (`FitLineToolTest` of the reference, and the
//! window's own rules for a drag).

use super::*;
use crate::ui_bench::alloc;
use geo_app_core::rectangle::Rectangle;

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Moves the pointer from `from` towards `to` in `steps` frames, each a
/// move, ending at `to`.
fn move_to(h: &mut Harness<'_, App>, from: Pos2, to: Pos2, steps: usize) {
    for i in 1..=steps {
        moved(h, from + (to - from) * (i as f32 / steps as f32));
    }
}

/// Whether the last frame painted a rectangle from `min` to `max`.
fn painted(h: &Harness<'_, App>, min: Pos2, max: Pos2) -> bool {
    h.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(rect) if (rect.rect.min - min).length() < 1e-3 && (rect.rect.max - max).length() < 1e-3)
    })
}

/// Whether the drag in progress pulls a selection rectangle that exists.
fn rectangle(h: &Harness<'_, App>) -> bool {
    matches!(h.state().rectangle, Some(Rectangle::Selection(s)) if s.started())
}

fn line_label(h: &Harness<'_, App>) -> Option<String> {
    let c = h.state().wb.construction();
    c.ids()
        .find(|&id| c.kind(id) == geo_kernel::Kind::Line)
        .map(|id| c.label(id).to_owned())
}

const POINTS: &str = "A = (1, -1)\nB = (2, -3)\nC = (3, -5)\n";

/// Two clicks make the line `FitLine({A, B})` as one undo step, and the
/// tool stays for the next one.
#[test]
fn fit_line_clicks_make_one_line_that_undoes_and_redoes() {
    let mut h = harness(POINTS);
    h.state_mut().select_tool(Tool::FitLine);
    click(&mut h, world(1.0, -1.0));
    assert_eq!(labels(&h), ["A", "B", "C"]);
    assert_eq!(h.state().tool.picks().len(), 1);
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
    click(&mut h, world(2.0, -3.0));
    assert_eq!(labels(&h), ["A", "B", "C", "f"]);
    assert_eq!(h.state().wb.definition("f"), Some("FitLine({A, B})"));
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    undo(&mut h);
    assert_eq!(labels(&h), ["A", "B", "C"]);
    redo(&mut h);
    assert_eq!(labels(&h), ["A", "B", "C", "f"]);
    assert_eq!(h.state().tool.tool(), Tool::FitLine);
    // A click on a list of points that is shown is the line of the list.
    let mut h = harness("l = {(1, -1), (2, -3), (3, -5)}\nSetVisibleInView(l, 1, true)\n");
    h.state_mut().select_tool(Tool::FitLine);
    click(&mut h, world(2.0, -3.0));
    assert_eq!(labels(&h), ["l", "f"]);
    assert_eq!(h.state().wb.definition("f"), Some("FitLine(l)"));
}

/// The drag from empty space draws the rectangle from the press to the
/// pointer (`updateSelectionRectangle`), and the release makes the line of
/// the points inside it as one undo step, which undo and redo carry whole.
#[test]
fn fit_line_rectangle_is_drawn_until_the_release_and_makes_one_undo_step() {
    let mut h = harness(POINTS);
    h.state_mut().select_tool(Tool::FitLine);
    let from = world(0.5, -0.5);
    let to = world(3.5, -5.5);
    moved(&mut h, from);
    button(&mut h, from, true);
    assert!(h.state().rectangle.is_none(), "no drag yet");
    // The drag starts with the first move; the rectangle is drawn once the
    // pointer is about 14 px out (`SELECTION_RECT_THRESHOLD_SQR`).
    let near = from + egui::vec2(8.0, 8.0);
    moved(&mut h, near);
    assert!(h.state().rectangle.is_some(), "the drag started");
    assert!(!rectangle(&h));
    assert!(!painted(&h, from, near));
    let out = from + egui::vec2(30.0, 30.0);
    moved(&mut h, out);
    assert!(rectangle(&h));
    assert!(painted(&h, from, out));
    move_to(&mut h, out, to, 6);
    assert!(painted(&h, from, to));
    assert_eq!(labels(&h), ["A", "B", "C"], "nothing before the release");
    button(&mut h, to, false);
    h.run();
    assert_eq!(labels(&h), ["A", "B", "C", "f"]);
    assert_eq!(h.state().wb.definition("f"), Some("FitLine({A, B, C})"));
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    assert!(h.state().rectangle.is_none());
    assert!(!painted(&h, from, to));
    undo(&mut h);
    assert_eq!(labels(&h), ["A", "B", "C"]);
    redo(&mut h);
    assert_eq!(labels(&h), ["A", "B", "C", "f"]);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
}

/// The saved script keeps the line of a rectangle, and reopening it gives
/// the same line, live again.
#[test]
fn fit_line_of_a_rectangle_survives_a_save_and_reopen() {
    let mut h = harness("A = (2, -2)\nB = (3, -5)\nC = (4, -8)\n");
    h.state_mut().select_tool(Tool::FitLine);
    drag(&mut h, world(0.5, -0.5), world(4.5, -8.4));
    assert_eq!(h.state().wb.definition("f"), Some("FitLine({A, B, C})"));
    let script = h.state().wb.snapshot_text();
    let mut again = Workbench::default();
    assert!(again.restore_text(&script).unwrap().is_empty());
    let c = again.construction();
    // The points, their unnamed list and the line.
    assert_eq!(c.ids().count(), 5);
    assert_eq!(
        c.ids()
            .map(|id| c.label(id).to_owned())
            .filter(|label| !label.starts_with('\0'))
            .collect::<Vec<_>>(),
        ["A", "B", "C", "f"]
    );
    let f = c.id("f").unwrap();
    assert_eq!(c.kind(f), geo_kernel::Kind::Line);
    assert!(c.value(f).is_defined());
    // `a x + b y + k = 0` with a unit normal: `y` at `x`.
    let slope = |c: &geo_kernel::Construction, x: f64| match c.value(f).unit_line() {
        Some((a, b, k)) => (-k - a * x) / b,
        None => f64::NAN,
    };
    assert!((slope(c, 0.0) - 4.0).abs() < 1e-9, "y = -3x + 4");
    assert!((slope(c, 2.0) - -2.0).abs() < 1e-9);
    // The reopened line follows its points.
    assert!(again.move_point(c.id("C").unwrap(), 4.0, -7.0));
    let c = again.construction();
    assert!(
        (slope(c, 0.0) - 17.0 / 6.0).abs() < 1e-9,
        "y = -2.5x + 17/6"
    );
}

/// Escape abandons the rectangle (`GlobalKeyDispatcher`: Escape sets the
/// move mode): the release afterwards makes nothing, and there is no undo
/// step.
#[test]
fn escape_cancels_a_fit_line_rectangle() {
    let mut h = harness(POINTS);
    h.state_mut().select_tool(Tool::FitLine);
    let from = world(0.5, -0.5);
    let to = world(3.5, -5.5);
    moved(&mut h, from);
    button(&mut h, from, true);
    move_to(&mut h, from, from + egui::vec2(60.0, 60.0), 3);
    assert!(rectangle(&h));
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().rectangle.is_none());
    assert_eq!(h.state().tool.tool(), Tool::Move, "Escape leaves the tool");
    move_to(&mut h, from + egui::vec2(60.0, 60.0), to, 3);
    button(&mut h, to, false);
    h.run();
    assert_eq!(labels(&h), ["A", "B", "C"]);
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
    assert!(line_label(&h).is_none());
}

/// A change of tool in the middle of the drag abandons the rectangle the
/// same way.
#[test]
fn a_tool_change_cancels_a_fit_line_rectangle() {
    let mut h = harness(POINTS);
    h.state_mut().select_tool(Tool::FitLine);
    let from = world(0.5, -0.5);
    let to = world(3.5, -5.5);
    moved(&mut h, from);
    button(&mut h, from, true);
    move_to(&mut h, from, from + egui::vec2(60.0, 60.0), 3);
    assert!(rectangle(&h));
    h.state_mut().select_tool(Tool::Move);
    assert!(h.state().rectangle.is_none());
    move_to(&mut h, from + egui::vec2(60.0, 60.0), to, 3);
    assert!(h.state().rectangle.is_none());
    assert!(!painted(&h, from, to));
    button(&mut h, to, false);
    h.run();
    assert_eq!(labels(&h), ["A", "B", "C"]);
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
}

/// The rectangle starts from empty space only: a drag that begins on a
/// point picks the point once and drags nothing, neither a rectangle nor
/// the view (`wrapMouseDraggedND`: the rectangle needs `view.getHits()
/// .isEmpty()`); so does a drag that begins on an object the tool cannot
/// use.
#[test]
fn fit_line_drags_from_an_object_draw_no_rectangle_and_pan_not() {
    let mut h = harness(POINTS);
    h.state_mut().select_tool(Tool::FitLine);
    let before = h.state().camera.unwrap();
    let from = world(1.0, -1.0);
    let to = from + egui::vec2(120.0, -80.0);
    moved(&mut h, from);
    button(&mut h, from, true);
    move_to(&mut h, from, to, 6);
    assert!(h.state().rectangle.is_none());
    assert_eq!(h.state().camera.unwrap(), before, "the drag panned");
    button(&mut h, to, false);
    h.run();
    assert_eq!(labels(&h), ["A", "B", "C"]);
    assert_eq!(
        h.state()
            .tool
            .picks()
            .iter()
            .map(|p| p.label())
            .collect::<Vec<_>>(),
        ["A"]
    );
    assert_eq!(h.state().camera.unwrap(), before);

    let mut h = harness("g: y = -1\n");
    h.state_mut().select_tool(Tool::FitLine);
    let before = h.state().camera.unwrap();
    drag(&mut h, world(1.0, -1.0), world(3.0, -3.0));
    assert!(h.state().rectangle.is_none());
    assert_eq!(h.state().camera.unwrap(), before, "the drag panned");
    assert_eq!(labels(&h), ["g"]);
    assert!(h.state().tool.picks().is_empty());
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
}

/// A drag that stays within the rectangle's threshold draws nothing and
/// makes nothing.
#[test]
fn fit_line_rectangle_is_not_drawn_within_its_threshold() {
    let mut h = harness(POINTS);
    h.state_mut().select_tool(Tool::FitLine);
    let from = world(0.5, -0.5);
    // 10 x 10 px: 200 squared is the threshold, not beyond it.
    let to = from + egui::vec2(10.0, 10.0);
    moved(&mut h, from);
    button(&mut h, from, true);
    move_to(&mut h, from, to, 4);
    assert!(h.state().rectangle.is_some(), "the drag is on");
    assert!(!rectangle(&h));
    assert!(!painted(&h, from, to));
    button(&mut h, to, false);
    h.run();
    assert_eq!(labels(&h), ["A", "B", "C"]);
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
}

/// A move of the rectangle costs what a move of the pointer costs, however
/// many points lie under it: the rectangle keeps two corners, and nothing
/// is collected before the release. The pointer goes the same way twice,
/// once with no button and once pulling the rectangle; a frame of the
/// second way allocates no more than its twin of the first, give or take
/// the two shapes of the rectangle.
#[test]
fn a_fit_line_rectangle_move_costs_what_a_pointer_move_costs() {
    let mut script = String::from("A = (-4, -3)\nB = (4, 3)\n");
    for k in 0..3000 {
        let x = -8.0 + (k % 100) as f64 * 0.16;
        let y = -7.0 + (k / 100) as f64 * 0.47;
        script.push_str(&format!("P_{{{k}}} = ({x}, {y})\n"));
    }
    let mut h = harness(&script);
    h.state_mut().select_tool(Tool::FitLine);
    // One frame with the pointer at `pos`: the allocations it makes.
    let frame = |h: &mut Harness<'_, App>, pos: Pos2| {
        h.input_mut().events.push(Event::PointerMoved(pos));
        alloc::start();
        h.step();
        alloc::stop().0
    };
    // From empty space at the top left, down across the points.
    let from = world(-9.0, 6.0);
    let way = |i: i32| from + egui::vec2(7.0, 8.0) * i as f32;
    let places = (1..=40).map(way).collect::<Vec<_>>();
    // The way without a button.
    moved(&mut h, from);
    let plain: Vec<u64> = places.iter().map(|&at| frame(&mut h, at)).collect();
    moved(&mut h, from);
    button(&mut h, from, true);
    let pulled: Vec<u64> = places.iter().map(|&at| frame(&mut h, at)).collect();
    assert!(rectangle(&h));
    let most = |v: &[u64]| v.iter().copied().max().unwrap();
    let over = pulled
        .iter()
        .zip(&plain)
        .map(|(a, b)| a.saturating_sub(*b))
        .max()
        .unwrap();
    println!(
        "pointer moves {}..{}, rectangle moves {}..{} (+{over} at most)",
        plain.iter().min().unwrap(),
        most(&plain),
        pulled.iter().min().unwrap(),
        most(&pulled)
    );
    assert!(
        over <= 8 && most(&pulled) <= most(&plain) + 8,
        "a rectangle move costs more than a pointer move"
    );
    // The release collects the points once and makes the line; a frame
    // after it is a pointer move again.
    h.input_mut().events.push(press(way(40), false));
    alloc::start();
    h.step();
    let release = alloc::stop().0;
    h.run();
    assert!(line_label(&h).is_some(), "the release made the line");
    let after: Vec<u64> = (41..=43).map(|i| frame(&mut h, way(i))).collect();
    println!("release {release}, after {}", most(&after));
    assert!(release > most(&pulled), "the release collects the points");
    assert!(
        most(&after) < release,
        "the frames after it move the pointer"
    );
}

/// The relation tool drags the same rectangle from empty space; the release
/// reports on the points inside it, up to four, and changes nothing
/// (`processSelectionRectangle`, `MODE_RELATION`).
#[test]
fn relation_rectangle_reports_on_the_points_inside() {
    let mut h = harness(&format!("{POINTS}D = (6, 2)\n"));
    h.state_mut().select_tool(Tool::Relation);
    let from = world(0.5, -0.5);
    let to = world(3.5, -5.5);
    moved(&mut h, from);
    button(&mut h, from, true);
    move_to(&mut h, from, to, 6);
    assert!(
        rectangle(&h),
        "the relation tool pulls a selection rectangle"
    );
    button(&mut h, to, false);
    h.run();
    let c = h.state().wb.construction();
    let ids: Vec<_> = ["A", "B", "C"].iter().map(|l| c.id(l).unwrap()).collect();
    let report = h.state().relation_report.clone().expect("a report");
    assert_eq!(Some(report), c.compare_many(&ids));
    assert_eq!(labels(&h), ["A", "B", "C", "D"]);
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
}

/// The move tool with Alt held pulls a selection rectangle over empty space
/// (`allowSelectionRectangle`): what lies inside is selected and listed in
/// the input row. A drag on one of the selected objects then moves them all
/// (`MoveMode.MULTIPLE_OBJECTS`), as one undo step.
#[test]
fn move_tool_alt_rectangle_selects_and_drags_the_selection() {
    let mut h = harness(&format!("{POINTS}s = Segment(A, B)\n"));
    h.state_mut().select_tool(Tool::Move);
    let alt = |h: &mut Harness<'_, App>, pos: Pos2, pressed: bool| {
        h.input_mut().events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::ALT,
        });
        h.step();
    };
    let from = world(0.5, -0.5);
    let to = world(2.5, -3.5);
    moved(&mut h, from);
    alt(&mut h, from, true);
    move_to(&mut h, from, to, 6);
    assert!(rectangle(&h), "Alt pulls a selection rectangle");
    alt(&mut h, to, false);
    h.run();
    let mut selected = h.state().selected_labels();
    selected.sort();
    assert_eq!(selected, ["A", "B", "s"]);
    let input = h.state().input.clone();
    assert!(
        input.trim().starts_with('{') && input.contains("A") && input.contains("s"),
        "{input:?}"
    );
    assert_eq!(h.state().wb.undo_depth(), (0, 0));

    let (a, b) = (world(1.0, -1.0), world(2.0, -1.0));
    moved(&mut h, a);
    button(&mut h, a, true);
    move_to(&mut h, a, b, 6);
    button(&mut h, b, false);
    h.run();
    let point = |h: &Harness<'_, App>, label: &str| {
        let c = h.state().wb.construction();
        match c.value(c.id(label).unwrap()) {
            geo_kernel::Value::Point { x, y } => (x, y),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(point(&h, "A"), (2.0, -1.0));
    assert_eq!(point(&h, "B"), (3.0, -3.0));
    assert_eq!(point(&h, "C"), (3.0, -5.0));
    assert_eq!(h.state().selected_labels().len(), 3);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    h.state_mut().wb.undo();
    assert_eq!(point(&h, "A"), (1.0, -1.0));
    assert_eq!(point(&h, "B"), (2.0, -3.0));
}

/// A tool chosen while the move tool's rectangle is still shown takes what
/// it encloses (`setMode`, `usesSelectionRectangleAsInput`); a press in
/// between ends the rectangle.
#[test]
fn a_transformation_chosen_after_the_alt_rectangle_takes_what_it_encloses() {
    for press_between in [false, true] {
        let mut h = harness(POINTS);
        h.state_mut().select_tool(Tool::Move);
        let alt = |h: &mut Harness<'_, App>, pos: Pos2, pressed: bool| {
            h.input_mut().events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::ALT,
            });
            h.step();
        };
        let from = world(0.5, -0.5);
        let to = world(2.5, -3.5);
        moved(&mut h, from);
        alt(&mut h, from, true);
        move_to(&mut h, from, to, 6);
        alt(&mut h, to, false);
        h.run();
        if press_between {
            click(&mut h, world(6.0, 4.0));
        }
        h.state_mut().select_tool(Tool::ReflectPoint);
        click(&mut h, world(3.0, -5.0));
        let app = h.state();
        let made: Vec<_> = labels(&h)
            .iter()
            .filter_map(|l| app.wb.definition(l).map(str::to_owned))
            .filter(|d| d.starts_with("Reflect("))
            .collect();
        if press_between {
            assert!(made.is_empty(), "{made:?}");
        } else {
            assert_eq!(made, ["Reflect(A, C)", "Reflect(B, C)"]);
            assert_eq!(app.wb.undo_depth(), (1, 0));
        }
    }
}

/// The move tool's rectangle (a right drag) stays drawn after the release,
/// whether it encloses anything or not, as the default branch of
/// `processSelectionRectangle` leaves `view.getSelectionRectangle()`; a press
/// on empty space ends it.
#[test]
fn the_move_rectangle_stays_drawn_after_the_release() {
    for (from, to) in [
        (world(0.5, -0.5), world(2.5, -3.5)),
        (world(6.0, 3.0), world(7.0, 2.0)),
    ] {
        let mut h = harness(POINTS);
        drag_button(&mut h, from, to, PointerButton::Secondary);
        h.run();
        assert!(h.state().rectangle.is_none());
        assert!(h.state().kept_rectangle.is_some());
        let (min, max) = (from.min(to), from.max(to));
        assert!(painted(&h, min, max));
        click(&mut h, world(-6.0, 4.0));
        h.run();
        assert!(h.state().kept_rectangle.is_none());
        assert!(!painted(&h, min, max));
    }
}
