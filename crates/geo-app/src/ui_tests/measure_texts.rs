//! The texts and labels of the measuring tools (`TextDispatcher`) that the
//! pointer recording cannot see: the label mode of a measured segment and
//! of a new slope, and the names a distance text shows.

use super::*;
use geo_kernel::kernel::text::TextPosition;
use geo_kernel::kernel::{DrawingStyle, Kind};
use geo_kernel::script::saved::Property;

/// A line of the script that hides the label of `label`.
fn hidden(label: &str) -> String {
    Property::DrawingStyle {
        label: label.into(),
        style: DrawingStyle {
            show_label: false,
            label_edited: true,
            ..DrawingStyle::default()
        },
    }
    .to_string()
}

fn label_of(h: &Harness<'_, App>, label: &str) -> (bool, Option<i32>) {
    let c = h.state().wb.construction();
    let id = c.id(label).unwrap();
    (
        c.drawing_style(id).show_label,
        c.appearance(id).label_mode(),
    )
}

#[test]
fn the_distance_tool_shows_the_value_of_a_segment() {
    // A shown label gets the name and the value; a hidden one gets the
    // value only and is shown (`distance`), which is a step of its own. The
    // segment stays in the tool as a line: a point clicked next gives their
    // distance.
    for (hide, expected) in [(false, (true, Some(1))), (true, (true, Some(2)))] {
        let mut script = "A = (1, 1)\nB = (5, 1)\ns = Segment(A, B)\n".to_owned();
        if hide {
            script += &hidden("s");
        }
        let mut h = harness(&script);
        let before = labels(&h);
        let shown = label_of(&h, "s").0;
        assert_eq!(shown, !hide);
        h.state_mut().select_tool(Tool::Distance);
        click(&mut h, world(3.0, 1.0));
        assert_eq!(label_of(&h, "s"), expected, "hidden: {hide}");
        assert_eq!(labels(&h), before, "no new object");
        assert_eq!(h.state().wb.undo_depth(), (1, 0));
        click(&mut h, world(1.0, 1.0));
        assert!(h.state().wb.construction().id("TextAs").is_some());
        assert_eq!(h.state().wb.undo_depth(), (2, 0));
        assert!(h.state_mut().undo());
        assert_eq!(label_of(&h, "s"), expected, "hidden: {hide}");
        assert!(h.state().wb.construction().id("TextAs").is_none());
        assert!(h.state_mut().undo());
        assert_eq!(label_of(&h, "s").0, shown);
    }
}

#[test]
fn a_new_slope_shows_its_name_and_value() {
    let mut h = harness("a: y = 0.5x + 1");
    h.state_mut().select_tool(Tool::Slope);
    click(&mut h, world(2.0, 2.0));
    let wb = &h.state().wb;
    assert_eq!(wb.definition("m"), Some("Slope(a)"));
    assert_eq!(label_of(&h, "m").1, Some(1));
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    // the canvas draws its triangle (`DrawSlope`): from where the line meets
    // the y-axis, one unit to the right and the slope up
    h.run();
    let corners = [world(0.0, 1.0), world(1.0, 1.0), world(1.0, 1.5)];
    let drawn = h
        .output()
        .shapes
        .iter()
        .any(|clipped| match &clipped.shape {
            egui::Shape::Path(path) => {
                path.closed
                    && path.points.len() == 3
                    && path
                        .points
                        .iter()
                        .zip(&corners)
                        .all(|(p, q)| p.distance(*q) < 1.0)
            }
            _ => false,
        });
    assert!(drawn, "no slope triangle at {corners:?}");
}

#[test]
fn the_distance_text_of_two_points_shows_their_names() {
    let script = format!("A = (1, 1)\nB = (4, 5)\n{}\n{}", hidden("A"), hidden("B"));
    let mut h = harness(&script);
    h.state_mut().select_tool(Tool::Distance);
    click(&mut h, world(1.0, 1.0));
    click(&mut h, world(4.0, 5.0));
    let wb = &h.state().wb;
    let c = wb.construction();
    assert_eq!(wb.definition("distanceAB"), Some("Distance(A, B)"));
    let text = c.id("TextAB").unwrap();
    assert_eq!(c.kind(text), Kind::Text);
    assert_eq!(c.text(text), Some("AB = 5"));
    // The text starts at the midpoint of the points.
    assert!(
        matches!(
            c.text_position(text),
            Some(TextPosition::World { x, y }) if (x - 2.5).abs() < 1e-9 && (y - 3.0).abs() < 1e-9
        ),
        "{:?}",
        c.text_position(text)
    );
    assert!(label_of(&h, "A").0 && label_of(&h, "B").0);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    assert!(h.state_mut().undo());
    assert!(!label_of(&h, "A").0 && !label_of(&h, "B").0);
    assert!(h.state().wb.construction().id("TextAB").is_none());
}

#[test]
fn the_distance_text_of_a_point_and_a_line_starts_halfway_to_the_foot() {
    let mut h = harness("A = (1, 3)\na: y = -2");
    h.state_mut().select_tool(Tool::Distance);
    click(&mut h, world(1.0, 3.0));
    click(&mut h, world(6.0, -2.0));
    let c = h.state().wb.construction();
    let text = c.id("TextAa").unwrap();
    assert_eq!(c.text(text), Some("Aa = 5"));
    assert!(
        matches!(
            c.text_position(text),
            Some(TextPosition::World { x, y }) if (x - 1.0).abs() < 1e-9 && (y - 0.5).abs() < 1e-9
        ),
        "{:?}",
        c.text_position(text)
    );
}

#[test]
fn the_arc_length_text_names_the_number_and_sits_on_the_arc() {
    let mut h = harness("d = CircularArc((0, 0), (2, 0), (0, 2))");
    h.state_mut().select_tool(Tool::Distance);
    click(&mut h, world(1.42, 1.41));
    let wb = &h.state().wb;
    let c = wb.construction();
    assert_eq!(wb.definition("a"), Some("Length(d)"));
    assert_eq!(c.text(c.id("Textd").unwrap()), Some("Długość łuku d = π"));
    let point = c.id("Pointd").unwrap();
    assert!(!wb.is_visible(point));
    assert_eq!(wb.undo_depth(), (1, 0));
}
