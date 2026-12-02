//! `Sequence` and `Zip` of an expression that makes a geometric object by a
//! command (see `geo_kernel::algo::walk`).

use geo_kernel::expr::Element;
use geo_kernel::{script, Construction, Kind, Value};

fn elements(c: &Construction, label: &str) -> Vec<(Kind, Value)> {
    let list = c.elements(c.id(label).unwrap()).unwrap();
    (0..list.len())
        .map(|k| match list.get(k).unwrap() {
            Element::Value(kind, value) => (kind, value),
            _ => panic!("a nested element"),
        })
        .collect()
}

fn circle(cx: f64, cy: f64, r: f64) -> (Kind, Value) {
    (Kind::Circle, Value::Circle { cx, cy, r })
}

#[test]
fn a_sequence_of_circles_follows_its_inputs() {
    let mut c =
        script::load("A = (1, 2)\nn = 2\nl = Sequence(Circle(A, k), k, 1, n, 0.5)\nq = Length(l)")
            .unwrap();
    assert_eq!(
        elements(&c, "l"),
        [
            circle(1.0, 2.0, 1.0),
            circle(1.0, 2.0, 1.5),
            circle(1.0, 2.0, 2.0)
        ]
    );
    assert_eq!(c.value(c.id("q").unwrap()), Value::Number(3.0));
    c.move_point(c.id("A").unwrap(), -1.0, 0.0).unwrap();
    assert_eq!(elements(&c, "l")[2], circle(-1.0, 0.0, 2.0));
    c.set_number(c.id("n").unwrap(), 3.0).unwrap();
    assert_eq!(elements(&c, "l").len(), 5);
    assert_eq!(c.value(c.id("q").unwrap()), Value::Number(5.0));
    // no value: an empty list
    c.set_number(c.id("n").unwrap(), 0.0).unwrap();
    assert_eq!(c.value(c.id("l").unwrap()), Value::List { len: 0 });
    // the hidden objects are back where they were
    c.set_number(c.id("n").unwrap(), 1.0).unwrap();
    assert_eq!(elements(&c, "l"), [circle(-1.0, 0.0, 1.0)]);
}

#[test]
fn segments_lines_and_points_are_walked() {
    let c = script::load(
        "A = (1, 2)\nm = Sequence(Segment(A, (k, 0)), k, 1, 2)\n\
         p = Sequence(Midpoint(A, (k, 0)), k, 1, 2)\n\
         s = Sum(Sequence(Distance(A, (k, 2)), k, 1, 3))",
    )
    .unwrap();
    assert_eq!(
        elements(&c, "m"),
        [
            (
                Kind::Segment,
                Value::Segment {
                    x1: 1.0,
                    y1: 2.0,
                    x2: 1.0,
                    y2: 0.0
                }
            ),
            (
                Kind::Segment,
                Value::Segment {
                    x1: 1.0,
                    y1: 2.0,
                    x2: 2.0,
                    y2: 0.0
                }
            ),
        ]
    );
    assert_eq!(
        elements(&c, "p")[1],
        (Kind::Point, Value::Point { x: 1.5, y: 1.0 })
    );
    assert_eq!(c.value(c.id("s").unwrap()), Value::Number(3.0));
}

#[test]
fn a_zip_stops_at_the_shortest_list() {
    let mut c =
        script::load("A = (1, 2)\nB = (3, 0)\nu = Zip(Circle(P, r), P, {A, B}, r, {1, 2, 3})")
            .unwrap();
    assert_eq!(
        elements(&c, "u"),
        [circle(1.0, 2.0, 1.0), circle(3.0, 0.0, 2.0)]
    );
    c.move_point(c.id("B").unwrap(), -1.0, 1.0).unwrap();
    assert_eq!(elements(&c, "u")[1], circle(-1.0, 1.0, 2.0));
}

#[test]
fn walks_are_bounded_and_kinds_without_copies_are_refused() {
    let c = script::load("A = (1, 2)\nl = Sequence(Circle(A, k), k, 1, 1E9)").unwrap();
    assert_eq!(c.value(c.id("l").unwrap()), Value::Undefined);
    let before = geo_kernel::expr::work_done();
    let c = script::load("A = (1, 2)\nl = Sequence(Circle(A, k / 1000), k, 1, 900000)").unwrap();
    assert!(geo_kernel::expr::work_done() - before <= 2 * geo_kernel::expr::MAX_EVALUATION_WORK);
    assert!(c.id("l").is_some());
    // a polygon has no copy a list element can hold yet
    assert!(script::load("A = (1, 2)\nl = Sequence(Polygon(A, (k, 0), (0, k)), k, 1, 2)").is_err());
}

#[test]
fn elements_of_lists_of_geometric_objects_are_copies() {
    let mut c = script::load(
        "A = (1, 2)\nc = Circle(A, 1)\nd = Circle(A, 2)\nl = {c, d}\ne = Element(l, 2)\nr = l(1)\n\
         m = {Segment(A, (4, 0)), Line(A, (0, 0))}\nf = Element(m, 1)\ng = m(2)\n\
         n = 2\nw = Sequence(Circle(A, k), k, 1, n)\nq = Element(w, 2)",
    )
    .unwrap();
    let value = |c: &Construction, label: &str| c.value(c.id(label).unwrap());
    assert_eq!(
        value(&c, "e"),
        Value::Circle {
            cx: 1.0,
            cy: 2.0,
            r: 2.0
        }
    );
    assert_eq!(
        value(&c, "r"),
        Value::Circle {
            cx: 1.0,
            cy: 2.0,
            r: 1.0
        }
    );
    assert_eq!(
        value(&c, "f"),
        Value::Segment {
            x1: 1.0,
            y1: 2.0,
            x2: 4.0,
            y2: 0.0
        }
    );
    assert_eq!(c.kind(c.id("g").unwrap()), Kind::Line);
    assert_eq!(
        value(&c, "q"),
        Value::Circle {
            cx: 1.0,
            cy: 2.0,
            r: 2.0
        }
    );
    c.move_point(c.id("A").unwrap(), -1.0, 0.0).unwrap();
    assert_eq!(
        value(&c, "e"),
        Value::Circle {
            cx: -1.0,
            cy: 0.0,
            r: 2.0
        }
    );
    assert_eq!(
        value(&c, "q"),
        Value::Circle {
            cx: -1.0,
            cy: 0.0,
            r: 2.0
        }
    );
    // an element past the end leaves the copy undefined
    c.set_number(c.id("n").unwrap(), 1.0).unwrap();
    assert_eq!(value(&c, "q"), Value::Undefined);
    c.set_number(c.id("n").unwrap(), 2.0).unwrap();
    assert_eq!(
        value(&c, "q"),
        Value::Circle {
            cx: -1.0,
            cy: 0.0,
            r: 2.0
        }
    );
}
