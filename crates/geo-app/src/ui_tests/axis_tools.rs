//! Real clicks and taps of the tools on the coordinate axes. What each tool
//! does there is recorded in `geo-app-core/src/toolpress/axis_recordings.txt`
//! and `axis_point_recordings.txt`; the clicks and drags of the move, create
//! list and zoom tools below were recorded with the same view.

use super::*;
use geo_app_core::options::Plane;

/// A tap that wobbles as a finger does, with the pointer events that the
/// platform sends beside the touches.
fn finger(h: &mut Harness<'_, App>, pos: Pos2) {
    let touch = |phase, pos| Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(0),
        phase,
        pos,
        force: None,
    };
    h.input_mut()
        .events
        .push(touch(egui::TouchPhase::Start, pos));
    moved(h, pos);
    button(h, pos, true);
    let end = pos + egui::vec2(3.0, 2.0);
    h.input_mut()
        .events
        .push(touch(egui::TouchPhase::Move, end));
    moved(h, end);
    h.input_mut().events.push(touch(egui::TouchPhase::End, end));
    button(h, end, false);
    h.input_mut().events.push(Event::PointerGone);
    h.run();
}

fn tap(h: &mut Harness<'_, App>, at: Pos2, touch: bool) {
    if touch {
        finger(h, at);
    } else {
        click(h, at);
    }
}

/// `(x, y)` of the plane, moved by whole pixels.
fn off(x: f64, y: f64, dx: f32, dy: f32) -> Pos2 {
    world(x, y) + egui::vec2(dx, dy)
}

fn definition(h: &Harness<'_, App>, label: &str) -> Option<String> {
    h.state().wb.definition(label).map(str::to_owned)
}

#[test]
fn a_mouse_and_a_finger_draw_a_parallel_to_an_axis() {
    let point = world(2.0, 3.0);
    for (axis, near, far) in [
        ("xAxis", off(6.0, 0.0, 0.0, 2.0), off(6.0, 0.0, 0.0, -20.0)),
        ("yAxis", off(0.0, 5.0, 2.0, 0.0), off(0.0, 5.0, 20.0, 0.0)),
    ] {
        for axis_first in [false, true] {
            for touch in [false, true] {
                let mut h = harness("A = (2, 3)");
                h.state_mut().select_tool(Tool::Parallel);
                let on_axis = if touch { far } else { near };
                let mut places = [point, on_axis];
                if axis_first {
                    places.reverse();
                }
                for place in places {
                    tap(&mut h, place, touch);
                }
                let case = format!("{axis}, first {axis_first}, touch {touch}");
                assert_eq!(labels(&h), ["A", "f"], "{case}");
                let made = definition(&h, "f").unwrap();
                assert_eq!(made, format!("Parallel(A, {axis})"), "{case}");
                assert_eq!(h.state().wb.undo_depth(), (1, 0), "{case}");
                assert!(h.state_mut().undo());
                h.run();
                assert_eq!(labels(&h), ["A"], "{case}: undo");
                assert!(h.state_mut().redo());
                h.run();
                assert_eq!(definition(&h, "f"), Some(made), "{case}: redo");
            }
        }
    }
}

#[test]
fn a_tap_on_a_crossing_with_an_axis_makes_the_point() {
    let mut h = harness("g: y = x - 2\nc = Circle((3, 0), 2)\nf(x) = x^2 - 16");
    h.state_mut().select_tool(Tool::Intersect);
    for (label, place, made) in [
        ("A", world(0.0, -2.0), "Intersect(g, yAxis)"),
        ("B", world(1.0, 0.0), "Intersect(xAxis, c, 1)"),
        ("C", world(-4.0, 0.0), "Intersect(f, xAxis, 1)"),
        ("D", world(0.0, 0.0), "Intersect(xAxis, yAxis)"),
    ] {
        finger(&mut h, place);
        assert_eq!(definition(&h, label).as_deref(), Some(made));
    }
}

/// The window draws its frames while a tool holds an axis.
#[test]
fn every_tool_that_picks_an_axis_shows_it_picked() {
    for tool in Tool::all() {
        let mut h = harness("A = (2, 3)");
        h.state_mut().select_tool(tool);
        click(&mut h, world(6.0, 0.0));
        let holds_axis = |h: &Harness<'_, App>| {
            let picks = h.state().tool.picks();
            picks.iter().any(|pick| pick.label() == "xAxis")
        };
        let takes = matches!(
            tool,
            Tool::Parallel
                | Tool::Perpendicular
                | Tool::Intersect
                | Tool::AngleBisector
                | Tool::Tangents
                | Tool::Polar
                | Tool::Parabola
                | Tool::Angle
                | Tool::Distance
                | Tool::Relation
                | Tool::ReflectLine
                | Tool::ReflectPoint
                | Tool::ReflectCircle
                | Tool::Rotate
                | Tool::Dilate
                | Tool::Translate
                | Tool::AttachDetach
        );
        assert_eq!(holds_axis(&h), takes, "{tool:?}");
        moved(&mut h, world(3.0, 1.0));
        moved(&mut h, world(2.0, 3.0));
        h.run();
        assert_eq!(holds_axis(&h), takes, "{tool:?}");
    }
}

/// The relation tool names an axis in its answer.
#[test]
fn the_relation_with_an_axis_is_shown() {
    let mut h = harness("g: y = 2");
    h.state_mut().select_tool(Tool::Relation);
    click(&mut h, world(6.0, 0.0));
    click(&mut h, world(6.0, 2.0));
    assert_eq!(h.state().relation_labels, ["xAxis", "g"]);
    h.run();
}

/// A click on an axis deletes nothing: not the line that a finger could
/// still reach, nor the polygon under the axis. A line on it goes.
#[test]
fn an_axis_keeps_what_lies_farther_from_the_delete_tool() {
    let script = "g: y = 0.56\nh: y = -5\nP = (4, -1)\nQ = (8, -1)\nR = (8, 1)\nS = (4, 1)\n\
                  q = Polygon(P, Q, R, S)\nk: x = 0.02";
    let mut h = harness(script);
    let before = labels(&h);
    h.state_mut().select_tool(Tool::Delete);
    finger(&mut h, off(-3.0, 0.0, 0.0, -8.0));
    click(&mut h, world(6.0, 0.0));
    assert_eq!(labels(&h), before);
    finger(&mut h, off(-3.0, 0.0, 0.0, -20.0));
    assert!(!labels(&h).contains(&"g".to_owned()));
    click(&mut h, world(0.0, 5.0));
    assert!(!labels(&h).contains(&"k".to_owned()));
    click(&mut h, world(6.0, 0.4));
    assert!(!labels(&h).contains(&"q".to_owned()));
}

/// The show/hide tool hides the axis that a finger is nearer to than to any
/// object (`showHideObject`).
#[test]
fn a_finger_hides_the_axis_and_not_the_line_beside_it() {
    let mut h = harness("g: y = 0.56");
    h.state_mut().select_tool(Tool::ShowHide);
    finger(&mut h, off(6.0, 0.0, 0.0, -8.0));
    let shown = Plane::of(h.state().wb.options()).shown_axes();
    assert_eq!(shown, [false, true]);
    h.state_mut().select_tool(Tool::Move);
    h.run();
    let app = h.state();
    assert!(app.wb.is_drawn(app.wb.construction().id("g").unwrap()));
}

/// The show/hide tool hides the axis that is hit alone, at the origin none;
/// a finger looks farther when it is near nothing (recorded with the same
/// clicks).
#[test]
fn the_show_hide_tool_hides_an_axis_that_is_hit_alone() {
    use geo_app_core::options::Opt;
    let polygon = "P = (4, -1)\nQ = (8, -1)\nR = (6, 3)\nq = Polygon(P, Q, R)";
    let (x, origin) = (world(6.0, 0.0), world(0.0, 0.0));
    let both = [true, true];
    for (script, option, at, touch, left) in [
        ("", None, x, false, [false, true]),
        ("", None, origin, false, both),
        ("", None, off(0.0, 0.0, 1.0, -2.0), false, both),
        ("", None, off(6.0, 0.0, 0.0, -20.0), true, [false, true]),
        ("", None, off(6.0, 0.0, 0.0, -30.0), true, both),
        ("", None, off(0.0, 0.0, 4.0, 18.0), true, [true, false]),
        ("", Some(Opt::XSelectable), x, false, both),
        ("", Some(Opt::XShow), origin, false, [false, false]),
        (polygon, None, x, false, [false, true]),
        ("g: y = 0", None, x, false, both),
        ("g: y = 0.56", None, off(6.0, 0.0, 0.0, -20.0), true, both),
    ] {
        let mut h = harness(script);
        if let Some(option) = option {
            h.state_mut().wb.set_option(option, "false").unwrap();
        }
        h.state_mut().select_tool(Tool::ShowHide);
        tap(&mut h, at, touch);
        let app = h.state();
        let shown = Plane::of(app.wb.options()).shown_axes();
        let shown = shown.map(|shown| shown && app.decor.axes);
        assert_eq!(shown, left, "{script} {option:?} {at:?} {touch}");
    }
}

/// No selection rectangle starts on an axis (`wrapMouseDraggedND`: the hits
/// are not empty), so the points it would enclose make no line.
#[test]
fn a_drag_from_an_axis_encloses_nothing() {
    for (from, encloses) in [((6.0, 0.0), false), ((6.0, 0.5), true)] {
        for (tool, made) in [(Tool::FitLine, "f"), (Tool::CreateList, "l1")] {
            let mut h = harness("A = (7, 1)\nB = (7.5, 1.5)");
            h.state_mut().select_tool(tool);
            drag(&mut h, world(from.0, from.1), world(8.0, 2.0));
            assert_eq!(
                definition(&h, made).is_some(),
                encloses,
                "{tool:?} {from:?}"
            );
        }
        let mut h = harness("");
        h.state_mut().select_tool(Tool::ZoomIn);
        let before = h.state().wb.camera();
        drag(&mut h, world(from.0, from.1), world(8.0, 2.0));
        assert_eq!(h.state().wb.camera() != before, encloses, "zoom {from:?}");
    }
}

fn selected(h: &Harness<'_, App>) -> Option<String> {
    let c = h.state().wb.construction();
    h.state().wb.selected.map(|id| c.label(id).to_owned())
}

/// A click of the move tool on an axis selects it, when nothing else is hit
/// there but a polygon does not count at the press (`handleSelectClick`).
#[test]
fn the_move_tool_selects_an_axis() {
    let polygon = "P = (4, -1)\nQ = (8, -1)\nR = (6, 3)\nq = Polygon(P, Q, R)";
    let around = "P = (-1, -1)\nQ = (1, -1)\nR = (0, 3)\nq = Polygon(P, Q, R)";
    let (x, y, origin) = (world(6.0, 0.0), world(0.0, 5.0), world(0.0, 0.0));
    for (script, at, touch, taken) in [
        ("A = (2, 3)", x, false, Some("xAxis")),
        ("A = (2, 3)", y, false, Some("yAxis")),
        ("A = (2, 3)", origin, false, None),
        ("A = (2, 3)", off(6.0, 0.0, 0.0, -20.0), true, Some("xAxis")),
        ("g: y = 0.56", off(6.0, 0.0, 0.0, -8.0), true, Some("xAxis")),
        ("g: y = 0.56", off(6.0, 0.0, 0.0, -20.0), true, Some("g")),
        ("g: y = 0", x, false, Some("g")),
        ("g: x = 6", x, false, Some("g")),
        ("A = (6, 0)", x, false, Some("A")),
        (polygon, x, false, Some("q")),
        (around, origin, false, None),
        ("l = {(6, 0), (1, 1)}", x, false, Some("xAxis")),
    ] {
        let mut h = harness(script);
        tap(&mut h, at, touch);
        assert_eq!(selected(&h).as_deref(), taken, "{script} {at:?} {touch}");
        // the wobble of the finger moves the view a little
        let steps = (usize::from(touch && taken != Some("g")), 0);
        assert_eq!(h.state().wb.undo_depth(), steps, "{script} {at:?} {touch}");
        h.run();
    }
    let mut h = harness("A = (2, 3)");
    h.state_mut()
        .wb
        .set_option(geo_app_core::options::Opt::XShow, "false")
        .unwrap();
    click(&mut h, x);
    assert_eq!(selected(&h), None, "a hidden axis is not hit");
}

/// A click at the origin, which hits both axes, leaves the selection as it
/// is; one on empty space ends it.
#[test]
fn a_click_of_the_move_tool_at_the_origin_keeps_the_selection() {
    let (point, x) = (world(3.0, 3.0), world(5.0, 0.0));
    let (origin, empty) = (world(0.0, 0.0), world(-3.0, -3.0));
    let (beside, near) = (off(0.0, 0.0, -1.0, 1.0), off(0.0, 0.0, 18.0, 17.0));
    let around = "A = (3, 3)\nP = (-1, -1)\nQ = (1, -1)\nR = (0, 3)\nq = Polygon(P, Q, R)";
    for (script, first, then, touch, kept) in [
        ("A = (3, 3)", point, origin, false, Some("A")),
        ("A = (3, 3)", point, beside, false, Some("A")),
        ("A = (3, 3)", point, near, true, Some("A")),
        ("A = (3, 3)", x, origin, false, Some("xAxis")),
        ("A = (3, 3)", point, empty, false, None),
        ("A = (3, 3)", x, empty, false, None),
        (around, point, origin, false, None),
    ] {
        let mut h = harness(script);
        click(&mut h, first);
        assert!(selected(&h).is_some());
        tap(&mut h, then, touch);
        assert_eq!(selected(&h).as_deref(), kept, "{script} {first:?} {then:?}");
    }
}

/// F3, F4 and F5 put the definition, the value and the name of a selected
/// axis in the input row (`GeoAxis.getDefinitionForInputBar`).
#[test]
fn the_input_row_takes_a_selected_axis() {
    for (at, key, input) in [
        (world(6.0, 0.0), egui::Key::F3, "xAxis: y = 0"),
        (world(0.0, 5.0), egui::Key::F3, "yAxis: x = 0"),
        (world(6.0, 0.0), egui::Key::F4, "2 y = 0 "),
        (world(0.0, 5.0), egui::Key::F4, "2 x = 0 "),
        (world(6.0, 0.0), egui::Key::F5, "2 xAxis "),
        (world(6.0, 2.0), egui::Key::F3, "2"),
    ] {
        let mut h = harness("A = (2, 3)");
        h.state_mut().set_input_draft("2".to_owned());
        h.state_mut().input_cursor = 1;
        click(&mut h, at);
        h.key_press(key);
        h.run();
        assert_eq!(h.state().input, input, "{at:?} {key:?}");
    }
}

/// The selected axis stands for nothing that the keys could move or delete;
/// Delete ends its selection (`deleteSelectedObjects`).
#[test]
fn a_selected_axis_is_neither_moved_nor_deleted() {
    let mut h = harness("A = (2, 3)");
    click(&mut h, world(2.0, 3.0));
    assert_eq!(selected(&h).as_deref(), Some("A"));
    click(&mut h, world(6.0, 0.0));
    let text = h.state().wb.snapshot_text();
    let camera = h.state().wb.camera();
    for key in [egui::Key::ArrowRight, egui::Key::ArrowUp] {
        h.key_press(key);
        h.run();
    }
    assert_eq!(selected(&h).as_deref(), Some("xAxis"));
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(selected(&h), None);
    assert_eq!(h.state().wb.snapshot_text(), text);
    assert_eq!(h.state().wb.camera(), camera);
    // the tools that act on the selection leave the axis alone too
    for tool in Tool::all() {
        h.state_mut().select_tool(Tool::Move);
        click(&mut h, world(6.0, 0.0));
        assert_eq!(selected(&h).as_deref(), Some("xAxis"));
        h.state_mut().select_tool(tool);
        h.run();
        assert_eq!(h.state().wb.snapshot_text(), text, "{tool:?}");
    }
}

/// A drag of the move tool from an axis moves the view, also when a finger
/// could reach a line behind it; over a polygon it moves nothing.
#[test]
fn a_drag_of_the_move_tool_from_an_axis_moves_no_object() {
    let polygon = "P = (4, -1)\nQ = (8, -1)\nR = (6, 3)\nq = Polygon(P, Q, R)";
    for (script, from, pans, taken) in [
        ("A = (2, 3)", (6.0, 0.0), true, None),
        ("A = (2, 3)", (0.0, 0.0), true, None),
        (polygon, (6.0, 0.0), false, Some("xAxis")),
        (polygon, (6.0, 1.0), false, Some("q")),
    ] {
        let mut h = harness(script);
        let text = h.state().wb.snapshot_text();
        let camera = h.state().wb.camera();
        drag(&mut h, world(from.0, from.1), world(from.0 + 1.0, 1.0));
        assert_eq!(h.state().wb.camera() != camera, pans, "{script} {from:?}");
        assert_eq!(selected(&h).as_deref(), taken, "{script} {from:?}");
        let moved = h.state().wb.snapshot_text() != text;
        assert_eq!(moved, taken == Some("q"), "{script} {from:?}");
    }
}

/// A click of the create list tool takes the axes with what else it hits,
/// last (`createList`); one axis alone makes no list.
#[test]
fn a_click_lists_the_axes_with_what_lies_on_them() {
    let polygon = "P = (4, -1)\nQ = (8, -1)\nR = (6, 3)\nq = Polygon(P, Q, R)";
    let (x, origin) = (world(6.0, 0.0), world(0.0, 0.0));
    for (script, at, made) in [
        ("", x, None),
        ("", origin, Some("{xAxis, yAxis}")),
        ("g: x = 6", x, Some("{g, xAxis}")),
        ("A = (6, 0)", x, Some("{A, xAxis}")),
        ("g: x = 6\nh: y = x - 6", x, Some("{g, h, xAxis}")),
        ("g: y = x", origin, Some("{g, xAxis, yAxis}")),
        ("f(x) = x - 6", x, Some("{f, xAxis}")),
        (polygon, x, None),
    ] {
        let mut h = harness(script);
        h.state_mut().select_tool(Tool::CreateList);
        click(&mut h, at);
        assert_eq!(definition(&h, "l1").as_deref(), made, "{script}");
        assert_eq!(h.state().wb.undo_depth().0, usize::from(made.is_some()));
        if made.is_none() {
            continue;
        }
        let bytes = h.state_mut().wb.export_ggb(None).unwrap();
        let text = h.state().wb.snapshot_text();
        assert!(h.state_mut().undo());
        assert_eq!(definition(&h, "l1"), None);
        assert!(h.state_mut().redo());
        assert_eq!(h.state().wb.snapshot_text(), text);
        h.state_mut().wb.load_bytes(&bytes, "list.ggb").unwrap();
        assert_eq!(definition(&h, "l1").as_deref(), made, "{script}: reopened");
    }
}

/// A point placed on an axis is on it: the drag that places it and a later
/// one move it along the axis, one at the origin stays (`updateNewPoint`).
#[test]
fn a_point_placed_on_an_axis_moves_along_it() {
    let place = |h: &Harness<'_, App>, label: &str| {
        let (x, y) = point(h, label);
        ((x * 100.0).round() / 100.0, (y * 100.0).round() / 100.0)
    };
    let mut h = harness("");
    h.state_mut().select_tool(Tool::Point);
    drag(&mut h, world(2.0, 0.0), world(4.0, 2.0));
    assert_eq!(definition(&h, "A").as_deref(), Some("Point(xAxis)"));
    assert_eq!(place(&h, "A"), (4.0, 0.0));
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    drag(&mut h, world(0.0, 0.0), world(2.0, 2.0));
    assert_eq!(
        definition(&h, "B").as_deref(),
        Some("Intersect(xAxis, yAxis)")
    );
    assert_eq!(place(&h, "B"), (0.0, 0.0));
    finger(&mut h, off(0.0, 3.0, 20.0, 0.0));
    assert_eq!(definition(&h, "C").as_deref(), Some("Point(yAxis)"));
    let (x, y) = place(&h, "C");
    assert!(x == 0.0 && (y - 3.0).abs() < 0.1, "{x} {y}");
    h.state_mut().select_tool(Tool::Move);
    drag(&mut h, world(4.0, 0.0), world(6.0, 3.0));
    assert_eq!(place(&h, "A"), (6.0, 0.0));
    drag(&mut h, world(0.0, 0.0), world(2.0, 2.0));
    assert_eq!(place(&h, "B"), (0.0, 0.0));
    // the segment tool places both ends of a drag
    h.state_mut().select_tool(Tool::Segment);
    drag(&mut h, world(-3.0, 0.0), world(0.0, -2.0));
    assert_eq!(definition(&h, "D").as_deref(), Some("Point(xAxis)"));
    assert_eq!(definition(&h, "E").as_deref(), Some("Point(yAxis)"));
    assert_eq!((place(&h, "D"), place(&h, "E")), ((-3.0, 0.0), (0.0, -2.0)));
}

/// A drag of the attach tool that ends on an axis puts the point on it, and
/// one that leaves the axis frees it (`attachDetach`).
#[test]
fn a_drag_attaches_a_point_to_an_axis_and_frees_it() {
    let on_x = "A = Point(xAxis)\nSetCoords(A, 3, 0)";
    for (script, from, to, path) in [
        ("A = (2, 3)", (2.0, 3.0), (4.0, 0.0), Some("xAxis")),
        (on_x, (3.0, 0.0), (0.0, 2.0), Some("yAxis")),
        (on_x, (3.0, 0.0), (5.0, 2.0), None),
    ] {
        let mut h = harness(script);
        h.state_mut().select_tool(Tool::AttachDetach);
        drag(&mut h, world(from.0, from.1), world(to.0, to.1));
        let (x, y) = point(&h, "A");
        assert!(
            (x - to.0).abs() < 0.01 && (y - to.1).abs() < 0.02,
            "{x} {y}"
        );
        let made = definition(&h, "A").unwrap();
        match path {
            Some(axis) => assert_eq!(made, format!("Point({axis})")),
            None => assert!(!made.contains("Axis"), "{made}"),
        }
    }
}
