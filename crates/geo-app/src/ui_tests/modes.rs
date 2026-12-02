//! The kinds and inputs of the modes that the reference takes besides
//! points, lines and circles, driven by real clicks in the graphics view.

use super::*;
use geo_kernel::kernel::Kind;

/// Objects of every kind, each with a place where nothing else lies.
const SCENE: &str = "A = (-8, 6)\nP = (-9, -6)\nQ = (-7, -5)\nu = Vector(P, Q)\n\
                     e: (x - 5)^2 / 4 + (y - 4)^2 = 1\nq(x) = 0.1x^2 - 7\n\
                     p = Polygon((1, 1), (3, 1), (2, 3))\nk = Circle((-4, 2), 1)\n\
                     a: y = -2\nb: y = -3\nK = (-1, 7)\n";

/// The places to click on each object of [`SCENE`].
fn on(label: &str) -> (f64, f64) {
    match label {
        "A" => (-8.0, 6.0),
        "K" => (-1.0, 7.0),
        "u" => (-8.0, -5.5),
        "e" => (7.0, 4.0),
        "q" => (0.0, -7.0),
        "p" => (2.0, 1.6),
        "k" => (-3.0, 2.0),
        "a" => (8.0, -2.0),
        "b" => (8.0, -3.0),
        "empty" => (-6.0, 4.0),
        other => panic!("no place for {other}"),
    }
}

/// Clicks `on` the objects with `tool` in `script` and expects one new
/// object `label` defined as `rhs`, made as one undo step (two when a
/// transformation places a point).
fn makes(script: &str, tool: Tool, clicks: &[&str], label: &str, kind: Kind, rhs: &str) {
    let mut h = harness(script);
    let before = labels(&h);
    h.state_mut().select_tool(tool);
    for name in clicks {
        let (x, y) = on(name);
        click(&mut h, world(x, y));
    }
    if h.state().tool.asking().is_some() {
        h.key_press(egui::Key::Enter);
        h.run();
    }
    let app = h.state();
    let c = app.wb.construction();
    let made = c.id(label).map(|id| (c.kind(id), app.wb.definition(label)));
    let added: Vec<_> = labels(&h)
        .into_iter()
        .filter(|l| !before.contains(l))
        .map(|l| (app.wb.definition(&l).map(str::to_owned), l))
        .collect();
    assert_eq!(
        made,
        Some((kind, Some(rhs))),
        "{tool:?} {clicks:?}: {added:?}"
    );
    assert!(
        app.tool.picks().is_empty(),
        "{tool:?}: {:?}",
        app.tool.picks()
    );
    // A point that a transformation places is an undo step of its own
    // (`tool_reflect_point_new_point`).
    let steps = if tool.is_transform() && clicks.contains(&"empty") {
        2
    } else {
        1
    };
    assert_eq!(app.wb.undo_depth(), (steps, 0), "{tool:?}");
    for _ in 0..steps {
        undo(&mut h);
    }
    assert_eq!(labels(&h), before, "{tool:?}: undo");
}

#[test]
fn parallel_and_perpendicular_lines_take_a_vector() {
    makes(
        SCENE,
        Tool::Parallel,
        &["A", "u"],
        "i",
        Kind::Line,
        "Line(A, u)",
    );
    makes(
        SCENE,
        Tool::Parallel,
        &["u", "A"],
        "i",
        Kind::Line,
        "Line(A, u)",
    );
    makes(
        SCENE,
        Tool::Perpendicular,
        &["u", "A"],
        "i",
        Kind::Line,
        "PerpendicularLine(A, u)",
    );
}

#[test]
fn the_midpoint_tool_takes_a_conic_and_a_polygon() {
    makes(SCENE, Tool::Midpoint, &["e"], "B", Kind::Point, "Center(e)");
    makes(
        SCENE,
        Tool::Midpoint,
        &["p"],
        "B",
        Kind::Point,
        "Centroid(p)",
    );
}

#[test]
fn tangents_to_conics_functions_and_from_a_line() {
    makes(
        SCENE,
        Tool::Tangents,
        &["K", "e"],
        "i",
        Kind::Line,
        "Tangent(K, e)",
    );
    makes(
        SCENE,
        Tool::Tangents,
        &["e", "a"],
        "i",
        Kind::Line,
        "Tangent(a, e)",
    );
    makes(
        SCENE,
        Tool::Tangents,
        &["k", "e"],
        "i",
        Kind::Line,
        "Tangent(k, e)",
    );
    makes(
        SCENE,
        Tool::Tangents,
        &["q", "A"],
        "i",
        Kind::Line,
        "Tangent(A, q)",
    );
}

#[test]
fn polar_and_diameter_lines_of_a_conic() {
    makes(
        SCENE,
        Tool::Polar,
        &["K", "e"],
        "i",
        Kind::Line,
        "Polar(K, e)",
    );
    makes(
        SCENE,
        Tool::Polar,
        &["e", "b"],
        "i",
        Kind::Line,
        "Diameter(b, e)",
    );
    makes(
        SCENE,
        Tool::Polar,
        &["u", "k"],
        "i",
        Kind::Line,
        "Diameter(u, k)",
    );
}

#[test]
fn inversion_takes_lines_and_conics() {
    makes(
        SCENE,
        Tool::ReflectCircle,
        &["a", "k"],
        "a'",
        Kind::Conic,
        "Reflect(a, k)",
    );
    makes(
        SCENE,
        Tool::ReflectCircle,
        &["e", "k"],
        "e'",
        Kind::Conic,
        "Reflect(e, k)",
    );
}

#[test]
fn distance_of_two_lines_and_perimeter_of_a_polygon() {
    makes(
        SCENE,
        Tool::Distance,
        &["a", "b"],
        "c",
        Kind::Number,
        "Distance(a, b)",
    );
    makes(
        SCENE,
        Tool::Distance,
        &["p"],
        "c",
        Kind::Number,
        "Perimeter(p)",
    );
}

#[test]
fn reflections_take_polygons_and_new_points_on_empty_space() {
    makes(
        SCENE,
        Tool::ReflectPoint,
        &["empty", "K"],
        "B'",
        Kind::Point,
        "Reflect(B, K)",
    );
    makes(
        SCENE,
        Tool::ReflectPoint,
        &["p", "K"],
        "p'",
        Kind::Polygon,
        "Reflect(p, K)",
    );
    makes(
        SCENE,
        Tool::ReflectLine,
        &["empty", "a"],
        "B'",
        Kind::Point,
        "Reflect(B, a)",
    );
    makes(
        SCENE,
        Tool::ReflectCircle,
        &["empty", "k"],
        "B'",
        Kind::Point,
        "Reflect(B, k)",
    );
}

#[test]
fn a_line_picked_first_is_the_mirror() {
    makes(
        SCENE,
        Tool::ReflectLine,
        &["a", "A"],
        "A'",
        Kind::Point,
        "Reflect(A, a)",
    );
    makes(
        SCENE,
        Tool::ReflectLine,
        &["b", "e"],
        "e'",
        Kind::Conic,
        "Reflect(e, b)",
    );
}

#[test]
fn a_point_picked_first_is_the_center_of_the_rotation() {
    makes(
        SCENE,
        Tool::Rotate,
        &["K", "p"],
        "p'",
        Kind::Polygon,
        "Rotate(p, α, K)",
    );
}

#[test]
fn translation_by_a_vector_or_by_two_points() {
    makes(
        SCENE,
        Tool::Translate,
        &["k", "u"],
        "k'",
        Kind::Circle,
        "Translate(k, u)",
    );
    makes(
        SCENE,
        Tool::Translate,
        &["p", "A", "K"],
        "p'",
        Kind::Polygon,
        "Translate(p, v)",
    );
    makes(
        SCENE,
        Tool::Translate,
        &["e", "A", "empty"],
        "e'",
        Kind::Conic,
        "Translate(e, v)",
    );
}
