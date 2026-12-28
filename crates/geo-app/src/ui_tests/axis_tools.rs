//! Real clicks and taps of the tools on the coordinate axes. What each tool
//! does there is recorded in `geo-app-core/src/toolpress/axis_recordings.txt`.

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
                    if touch {
                        finger(&mut h, place);
                    } else {
                        click(&mut h, place);
                    }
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

/// No selection rectangle starts on an axis (`wrapMouseDraggedND`: the hits
/// are not empty), so the points it would enclose make no line.
#[test]
fn a_drag_from_an_axis_encloses_nothing() {
    for (from, encloses) in [((6.0, 0.0), false), ((6.0, 0.5), true)] {
        let mut h = harness("A = (7, 1)\nB = (7.5, 1.5)");
        h.state_mut().select_tool(Tool::FitLine);
        drag(&mut h, world(from.0, from.1), world(8.0, 2.0));
        assert_eq!(definition(&h, "f").is_some(), encloses, "{from:?}");
    }
}
