//! `ToComplex`, `ToPolar`, `ToPoint`, `DynamicCoordinates`, `Name` and
//! `Object`: the values GeoGebra keeps and the styles the display layer
//! reads.

use geo_kernel::{script, Construction, Value};

fn build(lines: &[&str]) -> Construction {
    let mut c = Construction::new();
    for line in lines {
        script::exec(&mut c, line).unwrap_or_else(|e| panic!("`{line}`: {e}"));
    }
    c
}

fn point(c: &Construction, label: &str) -> (f64, f64) {
    match c.value(c.id(label).unwrap()) {
        Value::Point { x, y } => (x, y),
        v => panic!("{label} is {v:?}"),
    }
}

#[test]
fn conversions_keep_the_value_and_set_the_printing_style() {
    let c = build(&[
        "A = (1, 2)",
        "c1 = ToComplex(A)",
        "p = ToPolar(A)",
        "q = ToPoint(c1)",
        "n = 3",
        "w = ToComplex(n)",
        "l = {5, 2}",
        "u = ToPolar(l)",
    ]);
    // a number becomes (x, 0), a list the point of its first two elements
    assert_eq!(point(&c, "c1"), (1.0, 2.0));
    assert_eq!(point(&c, "p"), (1.0, 2.0));
    assert_eq!(point(&c, "q"), (1.0, 2.0));
    assert_eq!(point(&c, "w"), (3.0, 0.0));
    assert_eq!(point(&c, "u"), (5.0, 2.0));
    use geo_kernel::algo::point::CoordMode;
    assert_eq!(
        c.coordinate_mode(c.id("c1").unwrap()),
        Some(CoordMode::Complex)
    );
    assert_eq!(
        c.coordinate_mode(c.id("p").unwrap()),
        Some(CoordMode::Polar)
    );
    assert_eq!(
        c.coordinate_mode(c.id("q").unwrap()),
        Some(CoordMode::Cartesian)
    );
    // a plain point has no style
    assert_eq!(c.coordinate_mode(c.id("A").unwrap()), None);
}

#[test]
fn a_conversion_follows_its_source() {
    let mut c = build(&["A = (1, 2)", "c1 = ToComplex(A)"]);
    let a = c.id("A").unwrap();
    c.move_point(a, 4.0, -3.0).unwrap();
    assert_eq!(point(&c, "c1"), (4.0, -3.0));
}

#[test]
fn dynamic_coordinates_follow_the_point_through_expressions() {
    let mut c = build(&[
        "P = (1, 1)",
        "M = DynamicCoordinates(P, x(P) + 2, y(P) * 3)",
    ]);
    assert_eq!(point(&c, "M"), (3.0, 3.0));
    let p = c.id("P").unwrap();
    c.move_point(p, 5.0, 2.0).unwrap();
    assert_eq!(point(&c, "M"), (7.0, 6.0));
}

#[test]
fn dynamic_coordinates_refuses_what_it_cannot_move() {
    let mut c = build(&["A = (1, 2)", "C = (3, 4)", "B = Midpoint(A, C)"]);
    let error = script::exec(&mut c, "M = DynamicCoordinates(B, 1, 1)").unwrap_err();
    assert!(
        error.contains("point") || error.contains("number"),
        "{error}"
    );
}

#[test]
fn name_gives_the_label_as_text() {
    let c = build(&[
        "txt = \"GeoGebra\"",
        "a = 5",
        "n = Name(txt)",
        "m = Name(a)",
    ]);
    for (label, expected) in [("n", "txt"), ("m", "a")] {
        assert_eq!(c.text(c.id(label).unwrap()), Some(expected));
    }
}

#[test]
fn object_resolves_the_name_at_parse() {
    let c = build(&["a = 5", "b = Object(\"a\")"]);
    assert_eq!(c.value(c.id("b").unwrap()), Value::Number(5.0));
    let mut d = Construction::new();
    script::exec(&mut d, "a = 5").unwrap();
    let b = script::exec(&mut d, "b = Object(\"c\")").unwrap().unwrap();
    assert_eq!(d.value(b), Value::Undefined);
}

#[test]
fn slow_plot_draws_up_to_the_left_view_corner() {
    let mut c = build(&["f(x) = sin(x)", "g(x) = SlowPlot(f)"]);
    let (f, g) = (c.id("f").unwrap(), c.id("g").unwrap());
    // the animating number starts at 0: only the part left of the view
    assert_eq!(c.function_value(g, -5.0), c.function_value(f, -5.0));
    // -4.32 is the headless view's left edge: right of it, undefined
    assert!(c.function_value(g, -4.0).is_none_or(f64::is_nan));
    // moving the view moves the drawn stretch with it: the left edge at
    // -3 lets the part left of -3 show
    c.set_view(-3.0, 10.0, -5.0, 5.0, 50.0, 50.0);
    assert_eq!(c.function_value(g, -5.0), c.function_value(f, -5.0));
    assert_eq!(c.function_value(g, -4.0), c.function_value(f, -4.0));
    assert!(c.function_value(g, -2.0).is_none_or(f64::is_nan));
    // the repeat flag changes nothing without an animation
    let d = build(&["f(x) = cos(x)", "h(x) = SlowPlot(f, false)"]);
    let sample = d.function_value(d.id("f").unwrap(), -5.0).unwrap();
    assert_eq!(d.function_value(d.id("h").unwrap(), -5.0), Some(sample));
}

#[test]
fn slow_plot_accepts_an_inline_function() {
    let c = build(&["g(x) = SlowPlot(sin(x))"]);
    assert_eq!(
        c.function_value(c.id("g").unwrap(), -5.0),
        Some((-5.0f64).sin())
    );
    let mut d = Construction::new();
    script::exec(&mut d, "f(x) = x").unwrap();
    let error = script::exec(&mut d, "g(x) = SlowPlot(f, x)").unwrap_err();
    assert!(error.contains("is not a number"), "{error}");
}

#[test]
fn name_of_an_anonymous_polygon_keeps_the_argument_expressions() {
    let c = build(&[
        "t = Name[Polygon[(1,1),(2,1/2),4]]",
        "A = (0,0)",
        "u = Name(Polygon(A,(2,0),(0,1)))",
    ]);
    assert_eq!(
        c.text(c.id("t").unwrap()),
        Some("Polygon((1, 1), (2, 1 / 2), 4)")
    );
    assert_eq!(
        c.text(c.id("u").unwrap()),
        Some("Polygon(A, (2, 0), (0, 1))")
    );
    assert!(c.id("f").is_none());
}

#[test]
fn an_inline_polygon_can_use_an_intersection_as_a_vertex() {
    let c = build(&["{t1,I,J,K,p,q,r} = IntersectPath[Polygon[(1,-2),(3,-2),(3,0)],Polygon[Intersect[x=1,xAxis],(1,-2),(3,-2),(3,0)]]"]);
    assert_eq!(point(&c, "I"), (3.0, 0.0));
    assert_eq!(point(&c, "J"), (1.0, -2.0));
    assert_eq!(point(&c, "K"), (3.0, -2.0));
}

#[test]
fn coordinate_accessors_read_the_first_analysis_point() {
    let c = build(&[
        "u = x(Extremum((x+1)^2))",
        "v = y(Extremum((x+1)^98+1))",
        "w = x(Root(x^2-4))",
    ]);
    assert_eq!(c.value(c.id("u").unwrap()), Value::Number(-1.0));
    assert_eq!(c.value(c.id("v").unwrap()), Value::Undefined);
    assert_eq!(c.value(c.id("w").unwrap()), Value::Number(-2.0));
}

#[test]
fn a_list_collects_the_four_intersections_of_inline_conics() {
    let c = build(&["L = {Intersect(x^2+y^2=25, x y=12)}"]);
    let list = c.elements(c.id("L").unwrap()).unwrap();
    assert_eq!(list.len(), 4);
    for (i, (x, y)) in [(-4., -3.), (-3., -4.), (3., 4.), (4., 3.)]
        .into_iter()
        .enumerate()
    {
        let Some(geo_kernel::expr::Element::Value(_, Value::Point { x: a, y: b })) = list.get(i)
        else {
            panic!("expected point at {i}");
        };
        assert!(
            (a - x).abs() < 1e-9 && (b - y).abs() < 1e-9,
            "{i}: {a}, {b}"
        );
    }
}
