use super::*;
use crate::expr::Element;
use crate::kernel::{Construction, Def, Id};
use crate::script::{exec, load};

const TRIANGLE: &str = "A = (1, 2)\nB = (3, 5)\nC = (-1, 1)\n";

fn id(c: &Construction, label: &str) -> Id {
    c.id(label).unwrap()
}

fn elements<'a>(c: &'a Construction, label: &str) -> Vec<Element<'a>> {
    c.elements(id(c, label)).unwrap().iter().collect()
}

/// The point or vector at `k`, or `None` for an undefined one.
fn coords(c: &Construction, label: &str, k: usize) -> Option<(f64, f64)> {
    match elements(c, label)[k] {
        Element::Value(_, Value::Point { x, y } | Value::Vector { x, y }) => Some((x, y)),
        _ => None,
    }
}

fn kinds(c: &Construction, label: &str) -> Vec<Kind> {
    elements(c, label)
        .iter()
        .map(|e| match *e {
            Element::Value(kind, _) => kind,
            Element::Text(_) => Kind::Text,
            Element::List(_) => Kind::List,
        })
        .collect()
}

fn close(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-12
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    let error = |x: f64, y: f64| (x - y).abs() <= 1e-12 * x.abs().max(y.abs()).max(1.0);
    error(a.0, b.0) && error(a.1, b.1)
}

fn close_values(a: &[Value], b: &[Value]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| match (*x, *y) {
            (
                Value::Point { x: p, y: q } | Value::Vector { x: p, y: q },
                Value::Point { x: r, y: s } | Value::Vector { x: r, y: s },
            ) => near((p, q), (r, s)),
            _ => x == y,
        })
}

/// A rotation by `phi` about `q`, as the reference computes a point's.
fn rotated((x, y): (f64, f64), phi: f64, (qx, qy): (f64, f64)) -> (f64, f64) {
    let (cos, sin) = (phi.cos(), phi.sin());
    (
        (x - qx) * cos + (qy - y) * sin + qx,
        (x - qx) * sin + (y - qy) * cos + qy,
    )
}

#[test]
fn transforms_a_list_and_leaves_one_object_to_the_script_parser() {
    let mut c = load(&format!(
        "{TRIANGLE}Q = (0, 1)\na = 0.5\nu = (2, 1)\nw = 1\ng = Line(A, B)\nk = Circle(Q, 2)\n\
         l = {{A, B, g, k}}\nt = Translate(l, u)\nr = Rotate(l, a)\nq = Rotate(l, a, Q)\n\
         m = Mirror(l, g)\nn = Reflect(l, k)\ns = Shear(l, g, w)\nxs = Stretch(l, g, w)\n\
         ys = Stretch(l, u)\nT = Translate(A, u)\nR = Rotate(g, a, Q)\nM = Mirror(k, g)\n"
    ))
    .unwrap();
    for label in ["t", "r", "q", "m", "n", "s", "xs", "ys"] {
        assert!(matches!(c.def(id(&c, label)), Def::Expr(_)), "{label}");
    }
    // of one object the script parser computes the transformation
    assert!(!matches!(c.def(id(&c, "T")), Def::Expr(_)));
    assert_eq!(c.value(id(&c, "T")), Value::Point { x: 3.0, y: 3.0 });
    assert!(!matches!(c.def(id(&c, "R")), Def::Expr(_)));
    assert_eq!(c.kind(id(&c, "R")), Kind::Line);
    assert!(!matches!(c.def(id(&c, "M")), Def::Expr(_)));
    assert_eq!(c.kind(id(&c, "M")), Kind::Circle);

    let len = c.len();
    for (line, message) in [
        (
            "zz = Translate(l, g)",
            "`Translate` needs a list and a vector",
        ),
        ("zz = Translate(l)", "`Translate` needs a list and a vector"),
        (
            "zz = Rotate(l, Q)",
            "`Rotate` needs a list and an angle, with an optional point",
        ),
        (
            "zz = Rotate(l, a, g)",
            "`Rotate` needs a list and an angle, with an optional point",
        ),
        (
            "zz = Mirror(l, w)",
            "`Mirror` needs a list and a point, a line or a circle",
        ),
        (
            "zz = Mirror(l, g, Q)",
            "`Mirror` needs a list and a point, a line or a circle",
        ),
        (
            "zz = Shear(l, k, w)",
            "`Shear` needs a list, a line or a vector, and a number",
        ),
        (
            "zz = Shear(l, g)",
            "`Shear` needs a list, a line or a vector, and a number",
        ),
        (
            "zz = Stretch(l, u, w)",
            "`Stretch` needs a list, a line and a number, or a list and a vector",
        ),
        (
            "zz = Stretch(l, g)",
            "`Stretch` needs a list, a line and a number, or a list and a vector",
        ),
    ] {
        assert_eq!(exec(&mut c, line).unwrap_err(), message, "{line}");
    }
    assert_eq!(c.len(), len);
}

#[test]
fn scalars_follow_the_reference() {
    let c = load(&format!(
        "{TRIANGLE}Q = (1, 1)\nu = (2, 1)\na = 0.5\ng = Line(A, B)\n\
         t = Translate({{A, 3, true, \"ab\", B}}, u)\nr = Rotate({{A, 3, B}}, a)\n\
         q = Rotate({{A, 3, B}}, a, Q)\nm = Mirror({{A, 3, B}}, g)\n"
    ))
    .unwrap();
    // the translation runs on the retained output again, once per scalar
    assert_eq!(coords(&c, "t", 0), Some((9.0, 6.0)));
    assert!(matches!(
        elements(&c, "t")[1],
        Element::Value(Kind::Number, Value::Number(3.0))
    ));
    assert_eq!(coords(&c, "t", 4), Some((5.0, 6.0)));
    // `AlgoRotate` has no retained output: the scalar is copied and
    // nothing else happens
    assert!(close(
        coords(&c, "r", 0).unwrap(),
        rotated((1.0, 2.0), 0.5, (0.0, 0.0))
    ));
    assert!(matches!(
        elements(&c, "r")[1],
        Element::Value(Kind::Number, Value::Number(3.0))
    ));
    // `AlgoRotatePoint` turns the retained output once more
    let once = rotated((1.0, 2.0), 0.5, (1.0, 1.0));
    assert!(close(
        coords(&c, "q", 0).unwrap(),
        rotated(once, 0.5, (1.0, 1.0))
    ));
    // mirroring twice is the identity
    assert!(close(coords(&c, "m", 0).unwrap(), (1.0, 2.0)));
}

#[test]
fn a_leading_scalar_has_no_output_to_map_again() {
    let mut c = load(&format!(
        "{TRIANGLE}Q = (1, 1)\nu = (2, 1)\na = 0.5\nw = 1\ng = Line(A, B)\nn = Translate({{3, A}}, u)\n"
    ))
    .unwrap();
    // `AlgoTranslate` leaves it undefined until the list updates once
    assert_eq!(coords(&c, "n", 0), None);
    assert_eq!(coords(&c, "n", 1), Some((3.0, 3.0)));
    c.move_point(id(&c, "A"), 2.0, 1.0).unwrap();
    assert!(matches!(
        elements(&c, "n")[0],
        Element::Value(Kind::Number, Value::Number(3.0))
    ));
    // the others find no output: the command is refused and leaves nothing
    let len = c.len();
    for line in [
        "r = Rotate({3, A}, a, Q)",
        "m = Mirror({3, A}, g)",
        "s = Shear({3, A}, g, 1)",
        "t = Stretch({3, A}, u)",
        "x3 = Shear(l, g, 1)",
    ] {
        assert!(exec(&mut c, line).is_err(), "{line}");
    }
    assert_eq!(c.len(), len);
    assert!(exec(&mut c, "l = {3, A}").is_ok());
    for line in [
        "v = Rotate(l, a, Q)",
        "w = Mirror(l, g)",
        "x2 = Shear(l, g, w)",
        "x3 = Stretch(l, u)",
    ] {
        assert_eq!(
            exec(&mut c, line).unwrap_err(),
            "the list transform has no reusable geometry for its first element",
            "{line}"
        );
    }
    assert_eq!(c.len(), len + 1);
    // a rotation about the origin copies the scalar
    let c = load(&format!("{TRIANGLE}a = 0.5\nr = Rotate({{3, A}}, a)\n")).unwrap();
    assert!(matches!(
        elements(&c, "r")[0],
        Element::Value(Kind::Number, Value::Number(3.0))
    ));
    assert!(close(
        coords(&c, "r", 1).unwrap(),
        rotated((1.0, 2.0), 0.5, (0.0, 0.0))
    ));
}

#[test]
fn an_undefined_vector_leaves_every_element_undefined() {
    let mut c = load(&format!(
        "{TRIANGLE}i = 1\nw = (sqrt(i - 1), 1)\nl = {{A, 3, {{B, w}}, {{}}}}\nt = Translate(l, w)\n"
    ))
    .unwrap();
    assert_eq!(
        kinds(&c, "t"),
        [Kind::Point, Kind::Number, Kind::List, Kind::List]
    );
    assert_eq!(coords(&c, "t", 0), Some((1.0, 4.0)));
    c.set_number(id(&c, "i"), 0.0).unwrap();
    assert_eq!(coords(&c, "t", 0), None);
    assert!(matches!(
        elements(&c, "t")[1],
        Element::Value(Kind::Number, Value::Undefined)
    ));
    let Element::List(inner) = elements(&c, "t")[2] else {
        panic!("a nested list");
    };
    assert_eq!(inner.len(), 2);
    assert!(matches!(
        inner.get(0),
        Some(Element::Value(Kind::Point, Value::Undefined))
    ));
    // the list and its nested lists stay defined
    assert!(matches!(c.value(id(&c, "t")), Value::List { len: 4 }));
    c.set_number(id(&c, "i"), 1.0).unwrap();
    assert_eq!(coords(&c, "t", 0), Some((1.0, 4.0)));
}

#[test]
fn an_undefined_mirror_leaves_the_list_undefined_for_good() {
    let mut c = load(&format!(
        "{TRIANGLE}i = 1\nQ = (sqrt(i - 1), 1)\nh = Line(A, Q)\nl = {{A, B}}\nm = Mirror(l, h)\n"
    ))
    .unwrap();
    // A lies on its own mirror line
    assert!(close(coords(&c, "m", 0).unwrap(), (1.0, 2.0)));
    c.set_number(id(&c, "i"), 0.0).unwrap();
    assert_eq!(c.value(id(&c, "m")), Value::Undefined);
    // the mirror is defined again, and the list is not: nothing in
    // `AlgoMirror` sets it defined again
    c.set_number(id(&c, "i"), 1.0).unwrap();
    assert_eq!(
        c.value(id(&c, "h")),
        Value::Line {
            a: 1.0,
            b: -1.0,
            c: 1.0
        }
    );
    assert_eq!(c.value(id(&c, "m")), Value::Undefined);
    c.move_point(id(&c, "A"), 2.0, 1.0).unwrap();
    assert_eq!(c.value(id(&c, "m")), Value::Undefined);
}

#[test]
fn arcs_and_conics_are_mapped_in_place() {
    let mut c = load(&format!(
        "{TRIANGLE}Q = (0, 1)\nw = 1\ng = Line(Q, C)\nk = Circle(Q, 2)\narc = CircularArc(Q, B, C)\n\
         sc = CircularSector(Q, B, A)\nr = Rotate({{k, arc, sc}}, 30°, Q)\nt = Translate({{k, arc}}, (2, 1))\n\
         s = Stretch({{k, arc}}, g, w)\n"
    ))
    .unwrap();
    assert_eq!(kinds(&c, "r"), [Kind::Circle, Kind::Arc, Kind::Sector]);
    // a rotation about the arc's centre keeps its circle and its parameters
    let source = c.arc(id(&c, "arc")).unwrap();
    let image = c.elements(id(&c, "r")).unwrap().part_at(&c, 1).unwrap();
    assert!(near(
        image.conic.midpoint.into(),
        source.conic.midpoint.into()
    ));
    assert!(near(
        image.conic.half_axes.into(),
        source.conic.half_axes.into()
    ));
    assert!(near((image.start, image.end), (source.start, source.end)));
    assert_eq!(image.positive, source.positive);
    // the translated arc lies on the translated circle
    let moved = c.elements(id(&c, "t")).unwrap().part_at(&c, 1).unwrap();
    assert_eq!(
        moved.conic.midpoint,
        [
            source.conic.midpoint[0] + 2.0,
            source.conic.midpoint[1] + 1.0
        ]
    );
    assert!(near((moved.start, moved.end), (source.start, source.end)));
    // a stretch makes a general conic of the circle, and a circle again
    // at a ratio of one
    assert_eq!(kinds(&c, "s"), [Kind::Circle, Kind::Arc]);
    c.set_number(id(&c, "w"), 2.0).unwrap();
    assert_eq!(kinds(&c, "s"), [Kind::Conic, Kind::Arc]);
    c.set_number(id(&c, "w"), 1.0).unwrap();
    assert_eq!(kinds(&c, "s"), [Kind::Circle, Kind::Arc]);
}

#[test]
fn a_function_stays_a_function_under_a_translation_and_a_point_mirror() {
    let c = load(
        "f(x) = x^2\nS = (1, 1)\nu = (2, 1)\na = 0.5\ng: y = 0\nl = {f}\n\
         t = Translate(l, u)\nm = Mirror(l, S)\nr = Rotate(l, a)\nh = Mirror(l, g)\n\
         e = Element(t, 1)\nq = Element(m, 1)\nd = Element(r, 1)\nD = Point(d, 0.5)\nE = Element(h, 1)",
    )
    .unwrap();
    assert_eq!(kinds(&c, "t"), [Kind::Function]);
    assert_eq!(kinds(&c, "m"), [Kind::Function]);
    assert_eq!(c.kind(id(&c, "e")), Kind::Function);
    // g(x) = f(x - 2) + 1 and h(x) = -f(2 - x) + 2
    assert_eq!(c.function_value(id(&c, "e"), 3.0), Some(2.0));
    assert_eq!(c.function_value(id(&c, "q"), 3.0), Some(1.0));
    // the others make the curve of the graph over the view
    for label in ["r", "h"] {
        assert!(
            matches!(elements(&c, label)[0], Element::Value(Kind::Curve, _)),
            "{label}"
        );
    }
    assert_eq!(c.kind(id(&c, "d")), Kind::Curve);
    assert_eq!(c.kind(id(&c, "E")), Kind::Curve);
    assert_eq!(
        c.value(id(&c, "d")),
        crate::algo::curve::function_graph_range(&c, id(&c, "f")).unwrap()
    );
    // the path parameter 0.5 is the middle of the range, t = 3.7
    assert!(near(
        point(&c, "D"),
        rotated((3.7, 3.7 * 3.7), 0.5, (0.0, 0.0))
    ));
}

fn vertices(c: &Construction, label: &str, k: usize) -> Vec<(f64, f64)> {
    c.elements(id(c, label))
        .unwrap()
        .vertices_at(c, k)
        .unwrap()
        .into_iter()
        .map(|v| v.unwrap())
        .collect()
}

fn point(c: &Construction, label: &str) -> (f64, f64) {
    match c.value(id(c, label)) {
        Value::Point { x, y } => (x, y),
        value => panic!("{label}: {value:?}"),
    }
}

fn matrix((x, y): (f64, f64)) -> (f64, f64) {
    (x, 3.0 * y)
}

#[test]
fn chains_with_dilate_and_apply_matrix_follow_the_source() {
    let mut c = load(&format!(
        "{TRIANGLE}Q = (1, 1)\nu = (2, 1)\nn = 3\nm = {{{{1, 0}}, {{0, n}}}}\np = Polygon(A, B, C)\n\
         l = {{p}}\nt = Rotate(Dilate(l, 2), 0.5, Q)\nv = ApplyMatrix(m, t)\n\
         ws = ApplyMatrix(m, l)\nys = Translate(ws, u)\nzs = Mirror(ys, Q)\n\
         d = Element(v, 1)\ne = Element(ys, 1)\nZ = Element(zs, 1)\nar = Area(Z)\n"
    ))
    .unwrap();
    let source = [(1.0, 2.0), (3.0, 5.0), (-1.0, 1.0)];
    let chain = source.map(|p| matrix(rotated((2.0 * p.0, 2.0 * p.1), 0.5, (1.0, 1.0))));
    let points = |vertices: [(f64, f64); 3]| {
        vertices
            .iter()
            .map(|&(x, y)| Value::Point { x, y })
            .collect::<Vec<_>>()
    };
    assert!(close_values(
        &points(chain),
        &points(vertices(&c, "v", 0).try_into().unwrap())
    ));
    let copy: Vec<_> = c.vertices(id(&c, "d")).map(|v| v.unwrap()).collect();
    assert!(close_values(
        &points(chain),
        &points(copy.try_into().unwrap())
    ));
    let translated = source.map(matrix).map(|p| (p.0 + 2.0, p.1 + 1.0));
    assert_eq!(vertices(&c, "ys", 0), translated);
    assert_eq!(
        vertices(&c, "zs", 0),
        translated.map(|p| (2.0 - p.0, 2.0 - p.1))
    );
    // the matrix triples the area; the mirror flips the sign it is stored with
    assert_eq!(c.value(id(&c, "e")), Value::Polygon { area: 6.0 });
    assert_eq!(c.value(id(&c, "Z")), Value::Polygon { area: -6.0 });
    assert_eq!(c.value(id(&c, "ar")), Value::Number(6.0));
    c.move_point(id(&c, "B"), 1.0, 1.0).unwrap();
    let moved = [(1.0, 2.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(matrix)
        .map(|p| (p.0 + 2.0, p.1 + 1.0));
    assert_eq!(vertices(&c, "ys", 0), moved);
    assert_eq!(vertices(&c, "zs", 0), moved.map(|p| (2.0 - p.0, 2.0 - p.1)));
}

#[test]
fn complex_points_keep_their_coordinate_style() {
    let c = load(
        "A = 1 + 2i\nB = 3 - i\nl = {A, B, (1, 2)}\nt = Translate(l, (1, 1))\ntx = Text(t)\n\
         m = Mirror(l, (0, 0))\nmt = Text(m)\nr = Rotate(l, 90°)\nrt = Text(r)\nE = Element(t, 1)\net = Text(E)",
    )
    .unwrap();
    assert_eq!(c.text(id(&c, "tx")), Some("{2 + 3ί, 4 + 0ί, (2, 3)}"));
    assert_eq!(c.text(id(&c, "mt")), Some("{-1 - 2ί, -3 + ί, (-1, -2)}"));
    assert_eq!(c.text(id(&c, "rt")), Some("{-2 + ί, 1 + 3ί, (-2, 1)}"));
    assert_eq!(c.text(id(&c, "et")), Some("2 + 3ί"));
}

#[test]
fn an_inversion_changes_the_classes_of_the_elements() {
    let c = load(&format!(
        "{TRIANGLE}Q = (0, 1)\nk = Circle(Q, 2)\ng = Line(A, B)\ns = Segment(A, B)\nu = (2, 1)\n\
         p = Polygon(A, B, C)\nf(x) = x^2\ncv = Curve(t, t^2, t, 0, 1)\n\
         l = {{A, g, s, k, p, f, cv, u}}\nt = Mirror(l, k)\n\
         d = Element(t, 5)\nP = Point(d, 3)\nR = Point(d, 1.5)\ne = Element(t, 7)\nQ2 = Point(e, 0)"
    ))
    .unwrap();
    assert_eq!(
        kinds(&c, "t"),
        [
            Kind::Point,
            Kind::Circle,
            Kind::Arc,
            Kind::Circle,
            Kind::Curve,
            Kind::Curve,
            Kind::Curve,
            Kind::Vector
        ]
    );
    assert_eq!(coords(&c, "t", 0), Some((2.0, 3.0)));
    assert_eq!(coords(&c, "t", 7), None);
    // the boundary of the triangle, from the image of A round to it
    assert_eq!(
        c.value(id(&c, "d")),
        Value::Curve {
            start: 0.0,
            end: 3.0
        }
    );
    assert_eq!(point(&c, "P"), (2.0, 3.0));
    assert_eq!(point(&c, "R"), (2.0, 3.0));
    // the curve starts at the origin, the image of which is (0, -3)
    assert_eq!(point(&c, "Q2"), (0.0, -3.0));
}

#[test]
fn element_copies_have_the_class_of_the_image() {
    let c = load(&format!(
        "{TRIANGLE}Q = (1, 1)\na = 0.5\nu = (2, 1)\np = Polygon(A, B, C)\ncv = Curve(t, t^2, t, 0, 1)\n\
         f(x) = x^2\nr = Rotate({{p, cv, f}}, a, Q)\nd = Element(r, 1)\ne = Element(r, 2)\ng = Element(r, 3)\n\
         t = Translate({{p, f}}, u)\nh = First(t)\ni = Last(t)\nj = Element(h, 1)\nk = Element(i, 1)\n\
         P = Point(g, 0.5)\nL = Length(e, 0, 1)\nq = k(3)"
    ))
    .unwrap();
    for label in ["d", "j"] {
        assert_eq!(c.kind(id(&c, label)), Kind::Polygon, "{label}");
    }
    for label in ["e", "g"] {
        assert_eq!(c.kind(id(&c, label)), Kind::Curve, "{label}");
    }
    assert_eq!(c.kind(id(&c, "k")), Kind::Function);
    assert!(near(
        point(&c, "P"),
        rotated((3.7, 3.7 * 3.7), 0.5, (1.0, 1.0))
    ));
    assert!(c.value(id(&c, "L")).is_defined());
    // g(x) = f(x - 2) + 1
    assert_eq!(c.value(id(&c, "q")), Value::Number(2.0));
}

/// A chain of transformations longer than `MAX_IMAGE_TRANSFORMS` leaves
/// the image undefined, the lists before the bound follow their source.
#[test]
fn a_chain_of_list_transformations_is_bounded() {
    let mut source = format!("{TRIANGLE}Q = (1, 1)\na = 0.1\np = Polygon(A, B, C)\nl0 = {{p}}\n");
    for k in 1..=70 {
        source.push_str(&format!("l{k} = Rotate(l{}, a, Q)\n", k - 1));
    }
    let c = load(&source).unwrap();
    let defined = |c: &Construction, k: usize| {
        matches!(
            elements(c, &format!("l{k}"))[0],
            Element::Value(Kind::Polygon, Value::Polygon { .. })
        )
    };
    assert!(defined(&c, 1) && defined(&c, 64));
    assert!(!defined(&c, 65) && !defined(&c, 70));
    // a scalar is copied through every link of a rotation about a point
    let mut source = format!("{TRIANGLE}Q = (1, 1)\na = 0.1\nl0 = {{A, 3}}\n");
    for k in 1..=70 {
        source.push_str(&format!("l{k} = Rotate(l{}, a, Q)\n", k - 1));
    }
    let c = load(&source).unwrap();
    assert!(matches!(
        elements(&c, "l70")[1],
        Element::Value(Kind::Number, Value::Number(3.0))
    ));
}

#[test]
fn nested_lists_are_mapped_and_a_vector_stays_under_a_translation() {
    let c = load(&format!(
        "{TRIANGLE}u = (2, 1)\nl = {{A, {{u, B}}, {{}}}}\nt = Translate(l, u)\n\
         LL = {{{{1, 2}}, {{3, 4}}}}\ntt = Translate(LL, (1, 0))\nrr = Rotate(LL, 0.5)\nn = Length(tt)\n"
    ))
    .unwrap();
    assert_eq!(coords(&c, "t", 0), Some((3.0, 3.0)));
    let Element::List(inner) = elements(&c, "t")[1] else {
        panic!("a nested list");
    };
    assert!(matches!(
        inner.get(0),
        Some(Element::Value(
            Kind::Vector,
            Value::Vector { x: 2.0, y: 1.0 }
        ))
    ));
    assert!(matches!(
        inner.get(1),
        Some(Element::Value(Kind::Point, Value::Point { x: 5.0, y: 6.0 }))
    ));
    assert!(matches!(elements(&c, "t")[2], Element::List(inner) if inner.is_empty()));
    // nothing is transformable in a list of numbers: every leaf is undefined
    assert_eq!(kinds(&c, "tt"), [Kind::List, Kind::List]);
    for k in 0..2 {
        let Element::List(inner) = elements(&c, "tt")[k] else {
            panic!("a nested list");
        };
        assert!(inner
            .iter()
            .all(|e| matches!(e, Element::Value(Kind::Number, Value::Undefined))));
    }
    assert_eq!(c.value(id(&c, "n")), Value::Number(2.0));
    // a rotation copies the scalars
    let Element::List(inner) = elements(&c, "rr")[0] else {
        panic!("a nested list");
    };
    assert_eq!(inner.len(), 2);
    assert!(matches!(
        inner.get(0),
        Some(Element::Value(Kind::Number, Value::Number(1.0)))
    ));
    assert!(matches!(
        inner.get(1),
        Some(Element::Value(Kind::Number, Value::Number(2.0)))
    ));
}

#[test]
fn shear_and_stretch_along_a_vector_run_through_its_start_point() {
    let c = load(&format!(
        "{TRIANGLE}u = Vector(A, C)\nw = 1\nl = {{A, B, {{u}}}}\nt = Shear(l, u, w)\ns = Stretch(l, u)\n\
         g = Line(B, C)\nh = Shear(l, g, w)\nk = Stretch(l, g, -1)\n"
    ))
    .unwrap();
    // the axis through A leaves A alone; the ratio is not read
    assert_eq!(coords(&c, "t", 0), Some((1.0, 2.0)));
    assert_eq!(coords(&c, "s", 0), Some((1.0, 2.0)));
    assert_ne!(coords(&c, "t", 1), coords(&c, "s", 1));
    // a line as the axis maps A, like the direct form does; the ratio
    // is read there
    assert_ne!(coords(&c, "h", 0), Some((1.0, 2.0)));
    let c = load(&format!(
        "{TRIANGLE}u = Vector(A, C)\nw = 1\nl = {{A, B}}\nt = Shear(l, u, w)\ns = Stretch(l, u)\n\
         g = Line(B, C)\nh = Shear(l, g, w)\nk = Stretch(l, g, -1)\n\
         T = Shear(A, u, w)\nS = Stretch(A, u)\nH = Shear(A, g, w)\nK = Stretch(A, g, -1)\n\
         T2 = Shear(B, u, w)\nH2 = Shear(B, g, w)"
    ))
    .unwrap();
    for (list, direct) in [("t", "T"), ("s", "S"), ("h", "H"), ("k", "K")] {
        assert_eq!(coords(&c, list, 0), Some(point(&c, direct)), "{list}");
    }
    // the point B, off the axis, moves too
    assert_eq!(coords(&c, "t", 1), Some(point(&c, "T2")));
    assert_eq!(coords(&c, "h", 1), Some(point(&c, "H2")));
}

#[test]
fn arguments_may_be_expressions() {
    let c = load(&format!(
        "{TRIANGLE}l = {{A, B}}\nt = Translate(l, (1, -1))\nr = Rotate(l, 0.5, A + B)\n\
         m = Mirror(l, (0, 0))\ns = Shear(l, xAxis, 1)\nq = Translate(Sequence((k, k), k, 1, 3), (1, 1))\n"
    ))
    .unwrap();
    assert_eq!(coords(&c, "t", 0), Some((2.0, 1.0)));
    // the centre is A + B = (4, 7)
    assert!(close(
        coords(&c, "r", 0).unwrap(),
        rotated((1.0, 2.0), 0.5, (4.0, 7.0))
    ));
    assert_eq!(coords(&c, "m", 0), Some((-1.0, -2.0)));
    assert_ne!(coords(&c, "s", 0), Some((1.0, 2.0)));
    assert_eq!(coords(&c, "q", 2), Some((4.0, 4.0)));
}

#[test]
fn a_list_an_undefined_mirror_left_undefined_keeps_its_elements_for_others() {
    let mut c = load(&format!(
        "{TRIANGLE}i = 1\nQ = (sqrt(i), 1)\nl = {{A, {{B}}, 3}}\nm = Mirror(l, Q)\n\
         t = Translate(m, (2, 1))\nn = Translate(Mirror({{A, B}}, Q), (2, 1))\nd = Dilate(m, 2)\n"
    ))
    .unwrap();
    assert_eq!(coords(&c, "t", 0), Some((3.0, 1.0)));
    c.set_number(id(&c, "i"), -1.0).unwrap();
    assert_eq!(c.value(id(&c, "m")), Value::Undefined);
    for list in ["t", "n", "d"] {
        assert_eq!(coords(&c, list, 0), None, "{list}");
    }
    assert_eq!(kinds(&c, "t")[1], Kind::List);
    // the mirror is defined again: the list is not, its elements are
    c.set_number(id(&c, "i"), 4.0).unwrap();
    assert_eq!(c.value(id(&c, "m")), Value::Undefined);
    assert_eq!(coords(&c, "t", 0), Some((5.0, 1.0)));
    assert_eq!(coords(&c, "n", 1), Some((3.0, -2.0)));
    assert_eq!(coords(&c, "d", 0), Some((6.0, 0.0)));
    c.move_point(id(&c, "A"), 2.0, 1.0).unwrap();
    assert_eq!(coords(&c, "t", 0), Some((4.0, 2.0)));
    c.set_number(id(&c, "i"), -1.0).unwrap();
    assert_eq!(coords(&c, "t", 0), None);
    assert_eq!(coords(&c, "n", 1), None);
}

#[test]
fn arguments_may_be_commands() {
    let mut c = load(&format!(
        "{TRIANGLE}Q = (0, 1)\nl = {{A, B}}\nm = Mirror(l, Line(Q, C))\nk = Mirror(l, Circle(Q, 2))\n\
         h = Stretch(l, Vector(A, C))\ne = Mirror(l, x = 1)\n\
         v = Vector(A, C)\nH = Stretch(B, v)\ncc = Circle(Q, 2)\nK = Mirror(B, cc)\n"
    ))
    .unwrap();
    assert!(close(coords(&c, "m", 0).unwrap(), (1.0, 0.0)));
    assert!(close(coords(&c, "e", 1).unwrap(), (-1.0, 5.0)));
    assert_eq!(coords(&c, "h", 1), Some(point(&c, "H")));
    assert_eq!(coords(&c, "k", 1), Some(point(&c, "K")));
    c.move_point(id(&c, "A"), 2.0, 3.0).unwrap();
    assert!(close(coords(&c, "m", 0).unwrap(), (2.0, -1.0)));
    assert_eq!(coords(&c, "h", 1), Some(point(&c, "H")));
    // a refused command leaves nothing behind
    let len = c.len();
    assert!(exec(&mut c, "z = Mirror(l, Polygon(A, B, C))").is_err());
    assert_eq!(c.len(), len);
}

#[test]
fn a_conic_that_is_not_a_circle_moves_no_point() {
    let mut c = load(&format!(
        "{TRIANGLE}D = (3, 5)\nc = Ellipse(B, D, C)\nQ = (0, 1)\ns = Segment(A, Q)\n\
         k = Circle(Q, 1)\nl = {{Q, s, k}}\nm = Mirror(l, c)\n"
    ))
    .unwrap();
    assert_ne!(coords(&c, "m", 0), Some((0.0, 1.0)));
    c.move_point(id(&c, "D"), 2.0, 5.0).unwrap();
    assert_eq!(coords(&c, "m", 0), Some((0.0, 1.0)));
    assert!(elements(&c, "m")[1..]
        .iter()
        .all(|e| matches!(e, Element::Value(_, Value::Undefined))));
    c.move_point(id(&c, "D"), 3.0, 5.0).unwrap();
    assert!(elements(&c, "m")
        .iter()
        .all(|e| !matches!(e, Element::Value(_, Value::Undefined))));
}

#[test]
fn a_dilation_keeps_the_parts_of_a_transformed_list() {
    let c = load(&format!(
        "{TRIANGLE}Q = (0, 1)\narc = CircularArc(Q, B, C)\nsc = CircularSector(Q, B, A)\n\
         t = Translate({{arc, sc}}, (2, 1))\nd = Dilate(t, 2)\n"
    ))
    .unwrap();
    assert_eq!(kinds(&c, "d"), [Kind::Arc, Kind::Sector]);
    let part = c.elements(id(&c, "d")).unwrap().part_at(&c, 0).unwrap();
    let source = c.arc(id(&c, "arc")).unwrap();
    assert!(near(part.conic.midpoint.into(), (4.0, 4.0)));
    assert!(near(
        part.conic.half_axes.into(),
        source.conic.half_axes.map(|r| 2.0 * r).into()
    ));
    assert!(near((part.start, part.end), (source.start, source.end)));
}

#[test]
fn a_line_meets_a_curve_stretched_or_sheared_from_an_axis_off_the_origin() {
    let c = load(
        "c = Curve(t, t^2, t, -3, 3)\ng = Line((0,1),(1,1))\n\
         s = Stretch({c}, g, 2)\nP = Intersect(Element(s, 1), Line((0,7),(1,7)))\n\
         h = Shear({c}, g, 0)\nQ = Intersect(Element(h, 1), Line((0,4),(1,4)))\n",
    )
    .unwrap();
    for (label, y) in [("P", 7.0), ("Q", 4.0)] {
        for i in 1..=2 {
            let (x, at) = point(&c, &format!("{label}_{{{i}}}"));
            assert!(close((x.abs(), at), (2.0, y)), "{label}_{i}: {x} {at}");
        }
    }
}

#[test]
fn an_undefined_nested_list_moves_no_element_again() {
    let mut c = load(
        "a = 1\nA = (2, 3)\nB = (1, 5)\nm = If(a > 0, {B})\nd = Dilate({A, m}, 2)\n\
         f = Dilate({m, A}, 2)\nt = Translate({A, m}, (1, 1))\n",
    )
    .unwrap();
    c.set_number(id(&c, "a"), -1.0).unwrap();
    assert_eq!(coords(&c, "d", 0), Some((4.0, 6.0)));
    assert_eq!(coords(&c, "f", 1), Some((4.0, 6.0)));
    assert_eq!(coords(&c, "t", 0), Some((3.0, 4.0)));
}
