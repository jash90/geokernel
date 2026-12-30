//! What a construction tool shows of its picks and of a result that is
//! undefined.

use super::gestures::{drawn_at, touch_harness};
use super::*;
use eframe::egui::{accesskit::Live, Shape};
use egui_kittest::kittest::NodeT as _;
use geo_app_core::text::{label, Label};

const NOTICE: &str = label(Label::ToolResultUndefined);

/// A window with the profile of the desktop, or with that of touch.
fn window(script: &str, touch: bool) -> Harness<'static, App> {
    if touch {
        touch_harness(script, SIZE)
    } else {
        harness(script)
    }
}

/// A tap at the world point `at`: the pointer is gone after it, so nothing
/// shows as hovered.
fn tap(h: &mut Harness<'_, App>, at: (f64, f64)) {
    let pos = drawn_at(h, at.0, at.1);
    click(h, pos);
    h.input_mut().events.push(Event::PointerGone);
    h.run();
    assert_eq!(h.state().hovered, None);
}

fn select_tool(h: &mut Harness<'_, App>, tool: Tool) {
    h.state_mut().select_tool(tool);
    h.run();
}

/// How many shapes the last frame painted as the glow of a selected
/// object: the disc of a point, the frame of an image or a text, or the broad strokes
/// under any other object (one for each piece of a curve).
fn glows(h: &Harness<'_, App>) -> usize {
    fn count(shape: &Shape) -> usize {
        let broad = |width: f32| usize::from(width == 8.0);
        match shape {
            Shape::Vec(shapes) => shapes.iter().map(count).sum(),
            // the frame of a selected text
            Shape::Rect(r) => usize::from(r.stroke.width == 1.5),
            Shape::Circle(c) => usize::from(
                c.radius == crate::draw::FREE_POINT_RADIUS + 5.0 && c.stroke.width == 1.0
                    || c.stroke.width == 8.0,
            ),
            Shape::Ellipse(e) => broad(e.stroke.width),
            Shape::LineSegment { stroke, .. } => broad(stroke.width),
            Shape::Path(path) if path.closed && path.stroke.width == 3.0 => 1,
            Shape::Path(path) => broad(path.stroke.width),
            _ => 0,
        }
    }
    h.output().shapes.iter().map(|s| count(&s.shape)).sum()
}

/// An image from (1, 2) to (4, 4).
const IMAGE: &str =
    "$imageAsset(_66697273742e706e67, _89504e470d0a1a0a0000000d494844520000000c00000008\
     0802000000428689a60000001149444154789c63102c9f4910318c2a0200794a6c61e52114330000000049454e\
     44ae426082)\npic = $image(_66697273742e706e67, 1, false, true, _, \
     world(false, false, xy(1, 2), xy(4, 2), _))\n";

/// The two lines of the frame of an image run around it, 3 and 1.5 px outside
/// (`DrawImage.drawRealWorldCoordHighlightRectangle`).
#[test]
fn the_frame_of_an_image_runs_around_it() {
    let mut h = harness(IMAGE);
    let id = h.state().wb.construction().id("pic");
    h.state_mut().select_only(id);
    h.run();
    let image = egui::Rect::from_two_pos(drawn_at(&h, 1.0, 4.0), drawn_at(&h, 4.0, 2.0));
    for (width, offset) in [(3.0, 3.0), (2.0, 1.5)] {
        let around = |shape: &Shape| match shape {
            Shape::Path(path) => {
                let bounds = egui::Rect::from_points(&path.points);
                let off = |a: Pos2, b: Pos2| (a - b).length() < 0.01;
                let want = image.expand(offset);
                path.closed
                    && path.stroke.width == width
                    && off(bounds.min, want.min)
                    && off(bounds.max, want.max)
            }
            _ => false,
        };
        let count = h.output().shapes.iter().filter(|s| around(&s.shape));
        assert_eq!(count.count(), 1, "{width} px");
    }
}

/// Every member that a list draws itself glows with it (`DrawList.draw`);
/// one with a name of its own does not.
#[test]
fn a_selected_list_glows_in_all_its_members() {
    for (list, glowing) in [
        ("{(3, 2), (1, 1), (4, 4)}", 3),
        ("{Vector((3, 2)), A}", 1),
        ("{\"one\", \"two\"}", 2),
        ("Sequence(Circle((i, 2), 1), i, 1, 3)", 3),
        ("Sequence(Segment((0, i), (4, i)), i, 1, 3)", 3),
        ("Sequence(Line((0, i), (4, i)), i, 1, 3)", 3),
        ("Sequence(Ellipse((i, 0), (i, 2), (i + 2, 1)), i, 1, 2)", 2),
        ("Sequence(Semicircle((i, 0), (i, 2)), i, 1, 2)", 2),
        ("Sequence(Polygon((i, 0), (i + 1, 0), (i, 2)), i, 1, 2)", 2),
        ("Sequence(i x + 1, i, 1, 2)", 2),
    ] {
        let show = "SetVisibleInView(L, 1, true)";
        let mut h = harness(&format!("A = (-2, -2)\nL = {list}\n{show}\n"));
        assert_eq!(glows(&h), 0, "{list}");
        let id = h.state().wb.construction().id("L");
        h.state_mut().select_only(id);
        h.run();
        assert_eq!(glows(&h), glowing, "{list}");
    }
}

/// Every kind of object a tool can pick shows its pick with both profiles,
/// with no pointer over it, until a second tap takes it back.
#[test]
fn a_pick_of_any_kind_glows_without_the_pointer() {
    let scenes = [
        ("a point", "A = (3, 2)", (3.0, 2.0)),
        ("a line", "g: y = 2", (3.0, 2.0)),
        ("a segment", "s = Segment((1, 2), (5, 2))", (3.0, 2.0)),
        ("a ray", "r = Ray((1, 2), (2, 2))", (3.0, 2.0)),
        ("a vector", "v = Vector((1, 2), (5, 2))", (3.0, 2.0)),
        ("a circle", "c = Circle((1, 2), 2)", (3.0, 2.0)),
        ("a conic", "c: x^2 + 4y^2 = 16", (4.0, 0.0)),
        ("a constant function", "f(x) = 0x + 2", (3.0, 2.0)),
        ("a function", "f(x) = x^2 - 7", (3.0, 2.0)),
        (
            "a polyline",
            "p = PolyLine((1, 2), (5, 2), (5, 4))",
            (3.0, 2.0),
        ),
        ("an image", IMAGE, (3.0, 3.0)),
        (
            "a list",
            "L = {(3, 2), (1, 1)}\nSetVisibleInView(L, 1, true)",
            (3.0, 2.0),
        ),
    ];
    for touch in [false, true] {
        for (what, script, at) in scenes {
            let mut h = window(script, touch);
            select_tool(&mut h, Tool::Relation);
            assert_eq!(glows(&h), 0, "{what}, touch: {touch}");
            tap(&mut h, at);
            assert_eq!(h.state().tool.picks().len(), 1, "{what}, touch: {touch}");
            assert_ne!(glows(&h), 0, "{what}, touch: {touch}");
            tap(&mut h, at);
            assert!(h.state().tool.picks().is_empty(), "{what}, touch: {touch}");
            assert_eq!(glows(&h), 0, "{what}, touch: {touch}");
        }
    }
}

#[test]
fn the_glow_follows_the_picks_of_the_tool() {
    let script = "A = (4, 2)\nB = (-4, 2)\nC = (0, -3)\nf: y = 1\n";
    let (a, b, c, line) = ((4.0, 2.0), (-4.0, 2.0), (0.0, -3.0), (0.0, 1.0));
    for touch in [false, true] {
        // a point, then a line, and the other way round; the made line is
        // selected, as before
        for (first, second) in [(a, line), (line, a)] {
            let mut h = window(script, touch);
            select_tool(&mut h, Tool::Parallel);
            tap(&mut h, first);
            assert_eq!(glows(&h), 1);
            tap(&mut h, second);
            assert_eq!(labels(&h), ["A", "B", "C", "f", "g"]);
            assert_eq!(h.state().selected_labels(), ["g"]);
            assert_eq!(glows(&h), 1);
            // the next use lights its pick alone
            tap(&mut h, b);
            assert_eq!(h.state().tool.picks().len(), 1);
            assert_eq!(glows(&h), 1, "B alone");
            tap(&mut h, line);
            assert_eq!(h.state().selected_labels(), ["h"]);
            assert_eq!(glows(&h), 1);
        }
        // three picks, one of them placed by the tap
        let mut h = window(script, touch);
        select_tool(&mut h, Tool::Circle3);
        tap(&mut h, a);
        tap(&mut h, (1.0, -1.0));
        assert_eq!(glows(&h), 2);
        tap(&mut h, c);
        assert_eq!(h.state().selected_labels(), ["c"]);
        assert_eq!(glows(&h), 1, "the circle alone");
        // undo in the middle, another tool and Escape
        let ends: [fn(&mut Harness<'_, App>); 3] = [
            |h| undo(h),
            |h| select_tool(h, Tool::Line),
            |h| {
                h.key_press(egui::Key::Escape);
                h.run();
            },
        ];
        for end in ends {
            let mut h = window(script, touch);
            select_tool(&mut h, Tool::Circle3);
            tap(&mut h, a);
            tap(&mut h, b);
            assert_eq!(glows(&h), 2);
            end(&mut h);
            assert_eq!(glows(&h), 0);
            assert_eq!(labels(&h), ["A", "B", "C", "f"]);
        }
    }
}

/// The parallel to a constant function is undefined, as in the reference.
/// The touch profile says so, whether the point was there or the tap placed
/// it; the desktop profile and the reference's rules say nothing.
#[test]
fn the_touch_profile_says_that_a_result_is_undefined() {
    for (rules, touch, want) in [
        (OwnerRules::OURS, true, Some(NOTICE)),
        (OwnerRules::REFERENCE, true, None),
        (OwnerRules::OURS, false, None),
        (OwnerRules::REFERENCE, false, None),
    ] {
        for point in [(2.0, 3.0), (-2.0, -3.0)] {
            for point_first in [true, false] {
                let mut h = window("f(x) = 0x + 1\nA = (2, 3)\n", touch);
                h.state_mut().set_rules(rules);
                select_tool(&mut h, Tool::Parallel);
                let mut taps = [point, (4.0, 1.0)];
                if !point_first {
                    taps.reverse();
                }
                tap(&mut h, taps[0]);
                assert_eq!(h.state().wb.notice, None);
                tap(&mut h, taps[1]);
                let what = format!("{rules:?}, touch: {touch}, {taps:?}");
                let c = h.state().wb.construction();
                let made = c.ids().last().unwrap();
                assert_eq!(c.value(made), Value::Undefined, "{what}");
                assert_eq!(h.state().wb.notice.as_deref(), want, "{what}");
                assert_eq!(h.query_by_label(NOTICE).is_some(), want.is_some(), "{what}");
            }
        }
    }
}

/// Takes `taps` with `tool` and gives the notice and which of the objects
/// the last tap made are defined.
fn result(script: &str, tool: Tool, taps: [(f64, f64); 2]) -> (Option<String>, Vec<bool>) {
    let mut h = window(script, true);
    select_tool(&mut h, tool);
    tap(&mut h, taps[0]);
    let before = h.state().wb.construction().len();
    tap(&mut h, taps[1]);
    let c = h.state().wb.construction();
    let defined = c.ids_from(before).map(|id| c.value(id).is_defined());
    let defined = defined.collect();
    (h.state().wb.notice.clone(), defined)
}

#[test]
fn the_notice_needs_every_object_made_to_be_undefined() {
    let notice = Some(NOTICE.to_owned());
    // two circles apart
    let apart = "c = Circle((-4, 0), 2)\nd = Circle((4, 0), 2)\n";
    let (said, defined) = result(apart, Tool::Intersect, [(-4.0, 2.0), (4.0, 2.0)]);
    assert_eq!(defined, [false; 4]);
    assert_eq!(said, notice);
    // the tangents from a point inside, which no list shows
    let inside = "c = Circle((0, 0), 3)\nP = (1, 1)\n";
    let (said, defined) = result(inside, Tool::Tangents, [(1.0, 1.0), (-2.4, -1.8)]);
    assert_eq!(defined, [false, false]);
    assert_eq!(said, notice);
    // a segment that leaves the circle once
    let once = "c = Circle((0, 0), 3)\ns = Segment((1, 1), (6, 1))\n";
    let (said, defined) = result(once, Tool::Intersect, [(-2.4, -1.8), (5.0, 1.0)]);
    assert!(
        defined.contains(&true) && defined.contains(&false),
        "{defined:?}"
    );
    assert_eq!(said, None);
    // both crossings of a line
    let through = "c = Circle((0, 0), 3)\ng: y = 1\n";
    let (said, defined) = result(through, Tool::Intersect, [(-2.4, -1.8), (5.0, 1.0)]);
    assert_eq!(defined, [true, true]);
    assert_eq!(said, None);
}

/// A window with an undefined parallel just made and its notice shown.
fn with_notice() -> Harness<'static, App> {
    let mut h = window("f(x) = 0x + 1\nA = (2, 3)\ng: y = -2\n", true);
    select_tool(&mut h, Tool::Parallel);
    tap(&mut h, (2.0, 3.0));
    tap(&mut h, (4.0, 1.0));
    assert_eq!(h.state().wb.notice.as_deref(), Some(NOTICE));
    h
}

/// The next tap is the next pick, with nothing to close before it, and the
/// notice goes with it.
#[test]
fn the_notice_goes_and_takes_no_tap() {
    let mut h = with_notice();
    tap(&mut h, (2.0, 3.0));
    assert_eq!(h.state().tool.picks().len(), 1);
    assert_eq!(h.state().wb.notice, None);
    tap(&mut h, (4.0, -2.0));
    let c = h.state().wb.construction();
    assert!(c.value(c.ids().last().unwrap()).is_defined());
    assert_eq!(h.state().wb.notice, None);

    let ends: [fn(&mut Harness<'_, App>); 5] = [
        |h| select_tool(h, Tool::Point),
        |h| {
            h.state_mut().set_input_draft("n = 2".into());
            h.state_mut().submit_input();
            h.run();
        },
        |h| undo(h),
        |h| {
            h.key_press(egui::Key::Escape);
            h.run();
        },
        |h| {
            h.get_by_label("Zamknij komunikat").click();
            h.run();
        },
    ];
    for (i, end) in ends.into_iter().enumerate() {
        let mut h = with_notice();
        end(&mut h);
        assert_eq!(h.state().wb.notice, None, "end {i}");
        assert!(h.query_by_label(NOTICE).is_none(), "end {i}");
    }
}

/// The notice lasts as long as it is true: a slider that brings the result
/// into the drawing ends it, and one that does not leaves it.
#[test]
fn the_notice_goes_when_the_result_is_defined() {
    let apart = || {
        let script = "k = 1\nc = Circle((-4, 0), k)\nd = Circle((4, 0), 2)\n";
        let mut h = window(script, true);
        select_tool(&mut h, Tool::Intersect);
        tap(&mut h, (-4.0, 1.0));
        tap(&mut h, (4.0, 2.0));
        h
    };
    let shown = |h: &Harness<'_, App>| h.query_by_label(NOTICE).is_some();
    // a tap that this tool can use for nothing ends it too
    let mut other = apart();
    assert!(shown(&other));
    let before = labels(&other);
    tap(&mut other, (2.0, 4.0));
    assert!(other.state().tool.picks().is_empty());
    assert_eq!(labels(&other), before);
    assert!(!shown(&other));

    let mut h = apart();
    let k = h.state().wb.construction().id("k").unwrap();
    h.state_mut().wb.set_number(k, 2.0);
    h.run();
    assert!(shown(&h));
    h.state_mut().wb.set_number(k, 7.0);
    h.run();
    assert_eq!(h.state().wb.notice, None);
    assert!(!shown(&h));
}

/// The card leaves the round buttons free however narrow the drawing is, and
/// a screen reader says what it holds.
#[test]
fn the_notice_covers_no_button_and_is_announced() {
    for width in [360.0, 480.0, 700.0] {
        let mut h = touch_harness("f(x) = 0x\nA = (1, 3)\n", (width, 900.0));
        select_tool(&mut h, Tool::Parallel);
        h.state_mut().wb.notice = Some(NOTICE.into());
        h.run();
        let card = h.get_by_label(NOTICE);
        assert_eq!(card.accesskit_node().live(), Live::Polite);
        let card = card.rect();
        for button in [Label::ShowAllObjects, Label::ZoomIn, Label::ZoomOut] {
            let button = h.get_by_label(label(button)).rect();
            assert!(card.right() < button.left(), "{width}: {card:?} {button:?}");
        }
    }
}

#[test]
fn another_message_is_neither_replaced_nor_taken_away() {
    let mut h = window("f(x) = 0x + 1\nA = (2, 3)\n", true);
    h.state_mut().wb.notice = Some("Pominięte obiekty: 1".into());
    select_tool(&mut h, Tool::Parallel);
    tap(&mut h, (2.0, 3.0));
    tap(&mut h, (4.0, 1.0));
    let message = Some("Pominięte obiekty: 1");
    assert_eq!(h.state().wb.notice.as_deref(), message);
    tap(&mut h, (2.0, 3.0));
    assert_eq!(h.state().tool.picks().len(), 1);
    assert_eq!(h.state().wb.notice.as_deref(), message);
}
