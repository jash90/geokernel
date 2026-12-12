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
        "pic" => (-6.0, 4.5),
        "cu" => (-8.0, -4.0),
        "m" => (-5.5, 4.0),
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
        // the radius and the factor dialogs start empty (`InputDialogRadiusD`)
        if h.state().number_text.is_empty() {
            h.state_mut().number_text = "2".to_owned();
        }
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
        // `createPerimeterText` names the number after the polygon
        // (`tool_distance_inline_polygon_text`).
        "perimeterp",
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
        "Rotate(p, 45°, K)",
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

/// Functions and polygons are transformed as the reference does: a
/// function stays a function under a translation and is the curve of its
/// graph under a reflection in a line; the inversion makes a curve of a
/// polygon (`AlgoMirror`).
#[test]
fn transformations_take_functions_and_the_inversion_takes_polygons() {
    makes(
        SCENE,
        Tool::Translate,
        &["q", "u"],
        "q_1",
        Kind::Function,
        "Translate(q, u)",
    );
    makes(
        SCENE,
        Tool::ReflectLine,
        &["q", "a"],
        "q_1",
        Kind::Curve,
        "Reflect(q, a)",
    );
    makes(
        SCENE,
        Tool::ReflectCircle,
        &["p", "k"],
        "p'",
        Kind::Curve,
        "Reflect(p, k)",
    );
}

/// An image is mirrored, rotated, dilated and translated
/// (`GeoImage.mirror`, `translate`), into an image named as a point's
/// image is.
#[test]
fn transformations_take_images() {
    let scene = format!(
        "{SCENE}$imageAsset(_66697273742e706e67, _89504e470d0a1a0a0000000d494844520000000c00000008\
         0802000000428689a60000001149444154789c63102c9f4910318c2a0200794a6c61e52114330000000049454e\
         44ae426082)\npic = $image(_66697273742e706e67, 1, false, true, _, \
         world(false, false, xy(-7.5, 3.5), xy(-4.5, 3.5), _))\n"
    );
    makes(
        &scene,
        Tool::ReflectLine,
        &["pic", "a"],
        "pic'",
        Kind::Image,
        "Reflect(pic, a)",
    );
    makes(
        &scene,
        Tool::Translate,
        &["pic", "u"],
        "pic'",
        Kind::Image,
        "Translate(pic, u)",
    );
    makes(
        &scene,
        Tool::Rotate,
        &["pic", "K"],
        "pic'",
        Kind::Image,
        "Rotate(pic, 45°, K)",
    );
    makes(
        &scene,
        Tool::Dilate,
        &["pic", "K"],
        "pic'",
        Kind::Image,
        "Dilate(pic, 2, K)",
    );
}

/// A curve and an implicit curve are transformed into their own kinds
/// (`GeoCurveCartesian.mirror`, `GeoImplicitCurve.translate`).
#[test]
fn transformations_take_curves_and_implicit_curves() {
    let scene = format!("{SCENE}cu = Curve(t, -4, t, -9, -7)\nm: (x + 6)^3 + (y - 4)^3 = 0.125\n");
    makes(
        &scene,
        Tool::ReflectLine,
        &["cu", "a"],
        "cu'",
        Kind::Curve,
        "Reflect(cu, a)",
    );
    makes(
        &scene,
        Tool::Translate,
        &["m", "u"],
        "m'",
        Kind::ImplicitCurve,
        "Translate(m, u)",
    );
    makes(
        &scene,
        Tool::Rotate,
        &["cu", "K"],
        "cu'",
        Kind::Curve,
        "Rotate(cu, 45°, K)",
    );
    makes(
        &scene,
        Tool::Dilate,
        &["cu", "K"],
        "cu'",
        Kind::Curve,
        "Dilate(cu, 2, K)",
    );
    makes(
        &scene,
        Tool::Rotate,
        &["m", "K"],
        "m'",
        Kind::ImplicitCurve,
        "Rotate(m, 45°, K)",
    );
    makes(
        &scene,
        Tool::Dilate,
        &["m", "K"],
        "m'",
        Kind::ImplicitCurve,
        "Dilate(m, 2, K)",
    );
}

/// `InputDialogRotateD`: the dialog starts with the last angle that ended
/// with a degree sign ("45°" at first), a degree sign follows a field of
/// digits alone, and the text goes into the command as typed, unnamed
/// (`DialogManager.rotateObject`).
#[test]
fn the_rotation_dialog_puts_the_typed_angle_into_the_command() {
    let mut h = harness("A = (1, 0)\nB = (0, 0)\n");
    h.state_mut().tool.set_tool(Tool::Rotate);
    click(&mut h, world(1.0, 0.0));
    click(&mut h, world(0.0, 0.0));
    h.run();
    assert_eq!(h.state().number_text, "45°");
    h.state_mut().number_text = "2*45°".to_owned();
    h.key_press(egui::Key::Enter);
    h.run();
    let definition = h.state().wb.definition("A'").map(str::to_owned);
    assert!(
        definition
            .as_deref()
            .is_some_and(|d| d.replace(' ', "") == "Rotate(A,2*45°,B)"),
        "{definition:?}"
    );
    let (x, y) = point(&h, "A'");
    assert!(x.abs() < 1e-9 && (y - 1.0).abs() < 1e-9, "{x} {y}");
    // the next dialog offers that angle again; digits get a degree sign
    click(&mut h, world(1.0, 0.0));
    click(&mut h, world(0.0, 0.0));
    h.run();
    assert_eq!(h.state().number_text, "2*45°");
    h.state_mut().number_text.clear();
    h.run();
    h.input_mut().events.push(Event::Text("9".to_owned()));
    h.run();
    h.input_mut().events.push(Event::Text("0".to_owned()));
    h.run();
    assert_eq!(h.state().number_text, "90°");
}

/// `InputDialogRegularPolygonD` offers "4", `InputDialogRadiusD` and the
/// dilation dialog nothing; an expression goes in as typed.
#[test]
fn the_number_dialogs_offer_the_reference_texts_and_keep_expressions() {
    let mut h = harness("A = (0, 0)\nB = (1, 0)\n");
    h.state_mut().tool.set_tool(Tool::RegularPolygon);
    click(&mut h, world(0.0, 0.0));
    click(&mut h, world(1.0, 0.0));
    h.run();
    assert_eq!(h.state().number_text, "4");
    h.state_mut().number_text = "2+3".to_owned();
    h.key_press(egui::Key::Enter);
    h.run();
    let polygon = h.state().wb.definition("poly1").map(str::to_owned);
    assert!(
        polygon
            .as_deref()
            .is_some_and(|d| d.replace(' ', "") == "Polygon(A,B,2+3)"),
        "{polygon:?} {:?}",
        labels(&h)
    );
    h.state_mut().tool.set_tool(Tool::CircleRadius);
    click(&mut h, world(0.0, 0.0));
    h.run();
    assert_eq!(h.state().number_text, "");
}
