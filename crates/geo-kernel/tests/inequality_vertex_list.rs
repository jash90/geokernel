//! Inequality vertices as anonymous elements of dependent lists.

use geo_kernel::{expr::Element, script, Construction, Kind, Value};

fn points(c: &Construction, label: &str) -> Vec<(f64, f64)> {
    let list = c.elements(c.id(label).unwrap()).unwrap();
    (0..list.len())
        .map(|index| match list.get(index) {
            Some(Element::Value(Kind::Point, Value::Point { x, y })) => (x, y),
            _ => panic!("expected a point in slot {index}"),
        })
        .collect()
}

#[test]
fn unique_collects_the_inequality_vertices_in_border_order() {
    // CommandsTest.cmdVertex, line 4836.
    let c = script::load("L = Unique({Vertex[ x>y && x>0 && x^2+y^2 < 2 && 4x>y^3 && 4y> x^3]})")
        .unwrap();
    let result = points(&c, "L");
    assert_eq!(result.len(), 3, "{result:?}");
    for ((x, y), (a, b)) in result.into_iter().zip([
        (0.0, 0.0),
        (1.0, 1.0),
        (1.3020811020359422, 0.5518920217949044),
    ]) {
        assert!((x - a).abs() < 1e-9 && (y - b).abs() < 1e-9, "{x} {y}");
    }
}

#[test]
fn both_named_and_inline_regions_keep_their_dependencies() {
    let mut c =
        script::load("n = 2\nr = x>n && y>3\nL = {Vertex(r)}\nM = Unique({Vertex(x>n && y>3)})")
            .unwrap();
    for n in [2, 4, 1] {
        script::exec(&mut c, &format!("n = {n}")).unwrap();
        for label in ["L", "M"] {
            assert_eq!(points(&c, label), [(n as f64, 3.0)]);
        }
    }
}

#[test]
fn invalid_nested_vertex_commands_leave_no_helpers() {
    let mut c = script::load("n = 2").unwrap();
    let before = c.len();
    for input in [
        "L = Unique({Vertex(x>n && y>3, 1)})",
        "L = Unique({Vertex(x>n && y>3)}, 1)",
        "L = Unique({Vertex(x>n && y>3), Vertex()})",
    ] {
        assert!(script::exec(&mut c, input).is_err(), "{input}");
        assert_eq!(c.len(), before, "{input}");
    }
}
