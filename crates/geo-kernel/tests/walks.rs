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
}

#[test]
fn walks_of_polygons_polylines_and_sectors_hold_copies() {
    let mut c = script::load(
        "A = (0, 0)\nn = 2\nl = Sequence(Polygon(A, (k, 0), (0, k)), k, 1, n)\n\
         a = Area(Element(l, 2))\np = Sequence(PolyLine(A, (k, 0), (k, k)), k, 1, n)\n\
         s = Sequence(CircularSector(A, (k, 0), (0, k)), k, 1, n)\nb = Area(Element(s, 2))",
    )
    .unwrap();
    let number = |c: &Construction, label: &str| match c.value(c.id(label).unwrap()) {
        Value::Number(v) => v,
        other => panic!("{label}: {other:?}"),
    };
    assert_eq!(number(&c, "a"), 2.0);
    assert!((number(&c, "b") - std::f64::consts::PI).abs() < 1e-12);
    let kinds = |c: &Construction, label: &str| -> Vec<Kind> {
        elements(c, label)
            .into_iter()
            .map(|(kind, _)| kind)
            .collect()
    };
    assert_eq!(kinds(&c, "l"), [Kind::Polygon, Kind::Polygon]);
    assert_eq!(kinds(&c, "p"), [Kind::PolyLine, Kind::PolyLine]);
    assert_eq!(kinds(&c, "s"), [Kind::Sector, Kind::Sector]);
    // The copies follow the moved vertex.
    c.move_point(c.id("A").unwrap(), 1.0, 1.0).unwrap();
    assert_eq!(number(&c, "a"), 0.0);
    c.set_number(c.id("n").unwrap(), 3.0).unwrap();
    assert_eq!(kinds(&c, "l").len(), 3);
}

#[test]
fn selected_list_elements_follow_their_geometric_sources() {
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
    let indexed = c.id("r").unwrap();
    assert_eq!(c.kind(indexed), Kind::Conic);
    let record = c.conic(indexed).unwrap();
    assert_eq!(record.ty, geo_kernel::ConicType::Circle);
    assert_eq!(record.midpoint, [1.0, 2.0]);
    assert_eq!(record.half_axes, [1.0, 1.0]);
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
    assert_eq!(c.conic(indexed).unwrap().midpoint, [-1.0, 0.0]);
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

#[test]
fn a_walk_of_texts_made_by_a_command_keeps_each_text() {
    let mut c = script::load(
        "n = 3\nl = Sequence(Text(k^2), k, 1, n)\nt = Element(l, 3)\nw = Zip(Text(a + 1), a, {1, 2})\nu = Element(w, 2)",
    )
    .unwrap();
    assert_eq!(c.text(c.id("t").unwrap()), Some("9"));
    assert_eq!(c.text(c.id("u").unwrap()), Some("3"));
    c.set_number(c.id("n").unwrap(), 4.0).unwrap();
    script::exec(&mut c, "v = Element(l, 4)").unwrap();
    assert_eq!(c.text(c.id("v").unwrap()), Some("16"));
}

#[test]
fn walks_of_functions_made_by_a_command_hold_copies() {
    let mut c = script::load(
        "n = 3\nl = Sequence(Derivative(x^k), k, 1, n)\n\
         q = Zip(Integral(a x), a, {2, 4})\nm = Sequence(Polynomial((0, k), (1, 2k)), k, 1, 2)",
    )
    .unwrap();
    let sample = |c: &Construction, label: &str, k: usize, x: f64| {
        c.elements(c.id(label).unwrap())
            .unwrap()
            .function_sample_at(c, k, x)
    };
    let kinds: Vec<Kind> = elements(&c, "l")
        .into_iter()
        .map(|(kind, _)| kind)
        .collect();
    assert_eq!(kinds, [Kind::Function; 3]);
    // 1, 2x, 3x²
    assert_eq!(sample(&c, "l", 0, 5.0), Some(1.0));
    assert_eq!(sample(&c, "l", 1, 5.0), Some(10.0));
    assert_eq!(sample(&c, "l", 2, 2.0), Some(12.0));
    // a x² / 2 for each a
    assert_eq!(sample(&c, "q", 0, 3.0), Some(9.0));
    assert_eq!(sample(&c, "q", 1, 3.0), Some(18.0));
    // the line through (0, k) and (1, 2k)
    assert_eq!(sample(&c, "m", 1, 1.0), Some(4.0));
    c.set_number(c.id("n").unwrap(), 4.0).unwrap();
    assert_eq!(sample(&c, "l", 3, 2.0), Some(32.0));
}
