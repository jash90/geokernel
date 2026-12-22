//! Saved vector and list anchors read current carrier geometry without
//! inserting auxiliary objects into the document.

use geo_kernel::expr::{arithmetic_point_inputs, arithmetic_point_value, with_evaluation_budget};
use geo_kernel::{script, Construction, Value};

fn expect_same(c: &Construction, expression: &str, point: &str) {
    assert_eq!(
        arithmetic_point_value(c, expression),
        Some(c.value(c.id(point).unwrap())),
        "{expression}"
    );
}

#[test]
fn a_named_line_follows_its_points_through_degeneracy() {
    let mut c = script::load(
        "A = (1, 2)\nB = (3, 4)\ng = Line(A, B)\nh: x = 5\nQ = Intersect(g,h)\nv = (2,1)",
    )
    .unwrap();
    let (b, g, h, v) = (
        c.id("B").unwrap(),
        c.id("g").unwrap(),
        c.id("h").unwrap(),
        c.id("v").unwrap(),
    );
    let mut style = c.appearance(v).clone();
    style.file_tags.insert(
        "startPoint".into(),
        vec![("exp".into(), "Intersect(g,h)".into())],
    );
    c.set_appearance(v, style).unwrap();
    let nested = "Intersect(g,Line((5,0),(5,1)))";
    assert_eq!(arithmetic_point_inputs(&c, nested), Some(vec![g]));
    expect_same(&c, nested, "Q");
    let count = c.len();
    assert_eq!(
        arithmetic_point_inputs(&c, "Intersect(g,h)"),
        Some(vec![g, h])
    );
    assert_eq!(c.vector_anchor(v), Some(Some((5., 6.))));
    c.move_point(b, 1., 2.).unwrap();
    assert_eq!(c.vector_anchor(v), Some(None));
    assert_eq!(
        arithmetic_point_inputs(&c, "Intersect(g,h)"),
        Some(vec![g, h])
    );
    c.move_point(b, 3., 2.).unwrap();
    assert_eq!(c.vector_anchor(v), Some(Some((5., 2.))));
    expect_same(&c, "Intersect(g,h)", "Q");
    expect_same(&c, nested, "Q");
    assert_eq!(c.len(), count);
}

#[test]
fn named_circles_and_conics_keep_their_records_in_nested_commands() {
    let mut c = script::load(
        "A = (1, 2)\nk = Circle(A, 3)\nn = 4\ne: (x - n)^2 + 4y^2 = 16\nP = Center(k)\nQ = Center(e)\nR = Midpoint(P,Q)",
    ).unwrap();
    let k = c.id("k").unwrap();
    let e = c.id("e").unwrap();
    let count = c.len();
    let expr = "Midpoint(Center(k),Center(e))";
    assert_eq!(arithmetic_point_inputs(&c, expr), Some(vec![k, e]));
    expect_same(&c, expr, "R");
    assert_eq!(
        arithmetic_point_value(&c, expr),
        Some(Value::Point { x: 2.5, y: 1. })
    );
    c.move_point(c.id("A").unwrap(), -2., 6.).unwrap();
    c.set_number(c.id("n").unwrap(), 8.).unwrap();
    expect_same(&c, expr, "R");
    assert_eq!(
        arithmetic_point_value(&c, expr),
        Some(Value::Point { x: 3., y: 3. })
    );
    assert_eq!(c.len(), count);
    assert_eq!(
        with_evaluation_budget(1, || arithmetic_point_value(&c, expr)),
        None
    );
    assert_eq!(arithmetic_point_inputs(&c, "Center(missing)"), None);
    assert_eq!(arithmetic_point_inputs(&c, "Execute(k)"), None);
}

#[test]
fn a_named_ellipse_intersects_an_inline_line_after_edits() {
    let mut c = script::load(
        "n=4\nq: (x - n)^2 + 4y^2 = 16\nA=(0,0)\nB=(1,0)\ng=Line(A,B)\nP=Intersect(q,g,1)",
    )
    .unwrap();
    let expr = "Intersect(q,Line((0,0),(1,0)),1)";
    assert_eq!(
        arithmetic_point_inputs(&c, expr),
        Some(vec![c.id("q").unwrap()])
    );
    expect_same(&c, expr, "P");
    c.set_number(c.id("n").unwrap(), 8.).unwrap();
    expect_same(&c, expr, "P");
    assert_eq!(
        arithmetic_point_value(&c, expr),
        Some(Value::Point { x: 4., y: 0. })
    );
}

#[test]
fn shared_points_determine_the_intersection_order_for_nested_lines_and_circles() {
    let mut c = script::load(
        "O=(0,0)\nA=(5,0)\nk=Circle(O,A)\ng=Line(O,A)\nP=Intersect(g,k,1)\nQ=Intersect(g,k,2)",
    )
    .unwrap();
    for (x, y) in [(5., 0.), (0., 5.), (-5., 0.)] {
        c.move_point(c.id("A").unwrap(), x, y).unwrap();
        for (index, label) in [(1, "P"), (2, "Q")] {
            for pair in ["Line(O,A),k", "g,Circle(O,A)", "Line(O,A),Circle(O,A)"] {
                expect_same(&c, &format!("Intersect({pair},{index})"), label);
            }
        }
    }
}

#[test]
fn an_anchor_uses_the_same_command_dispatch_as_a_construction() {
    let c = script::load("A=(0,0)\nB=(5,0)\ns=Segment(A,B)\nP=Vertex(s,2)").unwrap();
    let expr = "Vertex(s,2)";
    let inputs = arithmetic_point_inputs(&c, expr).unwrap();
    assert!(inputs.contains(&c.id("s").unwrap()));
    expect_same(&c, expr, "P");
}
