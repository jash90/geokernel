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

const FUNCTION_ANCHORS: &str = "a = 2\nf(x) = x^2 + a\ng(x) = 2x + 2\nm = {f, g}\nP = Intersect(f,g,1)\nQ = Intersect(f,g,2)\nv = (2,1)\nw = (1,2)";
const NAMED: &str = "Intersect(f,g,2)";
const LISTED: &str = "Intersect(Element(m,1),g,2)";

fn expect_near(actual: Option<(f64, f64)>, expected: (f64, f64)) {
    let (x, y) = actual.expect("defined anchor");
    assert!(
        (x - expected.0).abs() < 1e-9 && (y - expected.1).abs() < 1e-9,
        "({x}, {y}) != {expected:?}"
    );
}

#[test]
fn named_and_listed_functions_keep_the_second_root_after_a_parent_change() {
    let mut c = script::load(FUNCTION_ANCHORS).unwrap();
    let anchors = [(c.id("v").unwrap(), NAMED), (c.id("w").unwrap(), LISTED)];
    for (vector, expr) in anchors {
        let mut style = c.appearance(vector).clone();
        style
            .file_tags
            .insert("startPoint".into(), vec![("exp".into(), expr.into())]);
        c.set_appearance(vector, style).unwrap();
    }
    let count = c.len();

    expect_same(&c, "Intersect(f,g,1)", "P");
    for (vector, expr) in anchors {
        expect_same(&c, expr, "Q");
        expect_near(c.vector_anchor(vector).unwrap(), (2., 6.));
    }

    c.set_number(c.id("a").unwrap(), 1.).unwrap();
    let root = 2_f64.sqrt();
    expect_same(&c, "Intersect(f,g,1)", "P");
    match arithmetic_point_value(&c, "Intersect(f,g,1)") {
        Some(Value::Point { x, y }) => expect_near(Some((x, y)), (1. - root, 4. - 2. * root)),
        _ => panic!("the first root must be a point"),
    }
    for (vector, expr) in anchors {
        expect_same(&c, expr, "Q");
        expect_near(
            c.vector_anchor(vector).unwrap(),
            (1. + root, 4. + 2. * root),
        );
    }
    assert_eq!(c.len(), count);
}

#[test]
fn function_anchor_validation_respects_a_tiny_work_budget() {
    let c = script::load(FUNCTION_ANCHORS).unwrap();
    let (f, g, m) = (c.id("f").unwrap(), c.id("g").unwrap(), c.id("m").unwrap());
    let count = c.len();
    for (expr, inputs) in [(NAMED, vec![f, g]), (LISTED, vec![m, g])] {
        // Three arguments already need more than one unit of work.
        assert_eq!(
            with_evaluation_budget(1, || arithmetic_point_inputs(&c, expr)),
            None,
            "{expr}"
        );
        assert_eq!(
            with_evaluation_budget(1, || arithmetic_point_value(&c, expr)),
            None,
            "{expr}"
        );
        // An exhausted budget must not affect a later check.
        assert_eq!(arithmetic_point_inputs(&c, expr), Some(inputs), "{expr}");
        expect_same(&c, expr, "Q");
    }
    assert_eq!(c.len(), count);
}

#[test]
fn a_curve_operand_matches_replay_after_an_edit() {
    let source = |n| format!("n={n}\nq=Curve(t+n,t^2,t,0,2)\nP=Point(q)");
    let mut c = script::load(&source(1)).unwrap();
    let expr = "Point(q)";
    let count = c.len();
    assert_eq!(
        arithmetic_point_inputs(&c, expr),
        Some(vec![c.id("q").unwrap()])
    );
    expect_same(&c, expr, "P");
    c.set_number(c.id("n").unwrap(), 4.).unwrap();
    let replay = script::load(&source(4)).unwrap();
    expect_same(&replay, expr, "P");
    assert_eq!(
        arithmetic_point_value(&c, expr),
        arithmetic_point_value(&replay, expr)
    );
    assert_eq!(c.len(), count);
}

#[test]
fn a_point_list_operand_matches_replay_after_an_edit() {
    let source =
        |a| format!("A={a}\nB=(5,6)\npoints={{A,B}}\nE=Element(points,1)\nM=Midpoint(E,B)");
    let mut c = script::load(&source("(1,2)")).unwrap();
    let expr = "Midpoint(Element(points,1),B)";
    let count = c.len();
    let inputs = vec![c.id("points").unwrap(), c.id("B").unwrap()];
    assert_eq!(arithmetic_point_inputs(&c, expr), Some(inputs));
    expect_same(&c, expr, "M");
    c.move_point(c.id("A").unwrap(), 3., 4.).unwrap();
    let replay = script::load(&source("(3,4)")).unwrap();
    for d in [&c, &replay] {
        expect_same(d, expr, "M");
        assert_eq!(
            arithmetic_point_value(d, expr),
            Some(Value::Point { x: 4., y: 5. })
        );
    }
    assert_eq!(
        with_evaluation_budget(1, || arithmetic_point_value(&c, expr)),
        None
    );
    assert_eq!(c.len(), count);
}

#[test]
fn function_and_curve_parameters_are_read_without_adding_points() {
    let mut c = script::load("a=2\nA=(1,3)\nf(x)=x^2+a\nc=Curve(t,t^2+a,t,-3,5)\nP=Point(f)\nQ=Point(f,0.25)\nR=Point(c,0.25)\nS=ClosestPoint(f,A)\nT=ClosestPoint(c,A)").unwrap();
    let size = c.len();
    for a in [2., 1.] {
        c.set_number(c.id("a").unwrap(), a).unwrap();
        for (expr, name) in [
            ("Point(f)", "P"),
            ("Point(f,0.25)", "Q"),
            ("Point(c,0.25)", "R"),
            ("ClosestPoint(f,A)", "S"),
            ("ClosestPoint(c,A)", "T"),
        ] {
            expect_same(&c, expr, name);
        }
    }
    assert_eq!(c.len(), size);
}

fn validation_cost(c: &Construction, expr: &str) -> u64 {
    (1..=128)
        .find(|&n| with_evaluation_budget(n, || arithmetic_point_inputs(c, expr)).is_some())
        .unwrap()
}

#[test]
fn rejected_nested_projections_are_not_retried() {
    let c = script::load("A=(1,3)\nf(x)=x^2").unwrap();
    let nest = |leaf: &str| (0..12).fold(leaf.to_owned(), |s, _| format!("ClosestPoint({s},f)"));
    let invalid = nest("Missing(A)");
    let probe = with_evaluation_budget(4 * validation_cost(&c, &nest("A")), || {
        assert_eq!(arithmetic_point_inputs(&c, &invalid), None);
        arithmetic_point_inputs(&c, &nest("A"))
    });
    assert!(probe.is_some(), "retries drained the shared budget");
}

#[test]
fn validation_ignores_function_bodies_and_shares_its_budget() {
    let load = |f: &str| script::load(&format!("A=(1,3)\nB=(3,1)\nf(x)={f}")).unwrap();
    let expr = "ClosestPoint(Midpoint(A,B),f)";
    let c = load("x");
    let n = validation_cost(&c, expr);
    assert_eq!(validation_cost(&load("x^9-7*x^5+sin(x)"), expr), n);
    let second = with_evaluation_budget(n, || {
        assert!(arithmetic_point_inputs(&c, expr).is_some());
        arithmetic_point_inputs(&c, expr)
    });
    assert_eq!(second, None);
}

#[test]
fn nested_inputs_are_unique_and_follow_the_selected_path() {
    let mut c = script::load("A=(1,3)\nB=(3,1)\nk=1\nf(x)=x^2\ng(x)=x+4\nm={f,g}\nM=Midpoint(A,B)\nU=ClosestPoint(f,M)\nV=ClosestPoint(g,M)").unwrap();
    let listed = "ClosestPoint(Element(m,k),Midpoint(A,B))";
    for (expr, names) in [
        (
            "ClosestPoint(f,ClosestPoint(f,Midpoint(A,B)))",
            vec!["f", "A", "B"],
        ),
        ("ClosestPoint(Midpoint(A,A),f)", vec!["f", "A"]),
        (listed, vec!["m", "k", "A", "B"]),
    ] {
        let got = arithmetic_point_inputs(&c, expr).unwrap();
        assert_eq!(got.len(), names.len(), "{expr}");
        for name in names {
            assert!(got.contains(&c.id(name).unwrap()), "{expr}: {name}");
        }
    }
    for (k, name) in [(1., "U"), (2., "V")] {
        c.set_number(c.id("k").unwrap(), k).unwrap();
        expect_same(&c, listed, name);
    }
}

#[test]
fn function_elements_use_the_java_index_and_recover_from_an_undefined_selection() {
    let mut c =
        script::load("n=1\nf(x)=x^2+2\ng(x)=2x+2\nm={f,g}\nP=Point(f)\nQ=Point(g)").unwrap();
    let expr = "Point[Element[m,n]]";
    let n = c.id("n").unwrap();
    let m = c.id("m").unwrap();
    for (index, expected) in [
        (0.5, Some("P")),
        (1.5, Some("Q")),
        (2.5, None),
        (2147483648., None),
        (4294967297., Some("P")),
        (0.0, None),
        (2., Some("Q")),
    ] {
        c.set_number(n, index).unwrap();
        assert_eq!(arithmetic_point_inputs(&c, expr), Some(vec![m, n]));
        if let Some(name) = expected {
            expect_same(&c, expr, name);
        } else {
            assert_eq!(arithmetic_point_value(&c, expr), Some(Value::Undefined));
        }
    }
    assert_eq!(
        arithmetic_point_value(&c, "Point[Element[m,0/0]]"),
        Some(Value::Undefined)
    );
}

#[test]
fn paths_accept_point_lists_and_literal_coordinates() {
    let c = script::load("A=(1,3)\nB=(4,5)\nl={A,B}\nN={1,2}\na=2").unwrap();
    for input in ["Point[l,0.25]", "Point[{A,B},0.25]", "Point[{A,B},a/2]"] {
        expect_same(&c, input, "B");
    }
    for (input, x, y) in [("Point[N]", 1., 2.), ("Point[{a,3}]", 2., 3.)] {
        assert_eq!(
            arithmetic_point_value(&c, input),
            Some(Value::Point { x, y })
        );
    }
    assert_eq!(
        arithmetic_point_value(&c, "Point[N,0.5]"),
        Some(Value::Undefined)
    );
}

#[test]
fn an_element_of_a_reordered_list_reads_the_current_point() {
    let mut c =
        script::load("A = (1, 3)\nB = (4, 5)\na = 2\nk = {A, B, (0, 0)}\nO = (0, 0)").unwrap();
    let before = c.len();
    for (list, first, second) in [
        ("Reverse[k]", "O", "B"),
        ("First[k, 2]", "A", "B"),
        ("Last[k, 2]", "B", "O"),
        ("Take[k, 1, 2]", "A", "B"),
        ("Sort[k]", "O", "A"),
        ("Reverse[Reverse[k]]", "A", "B"),
    ] {
        let expression = format!("Element[{list}, a]");
        let k = c.id("k").unwrap();
        let a = c.id("a").unwrap();
        assert_eq!(
            arithmetic_point_inputs(&c, &expression),
            Some(vec![k, a]),
            "{expression}"
        );
        c.set_number(a, 1.).unwrap();
        expect_same(&c, &expression, first);
        c.set_number(a, 2.).unwrap();
        expect_same(&c, &expression, second);
    }
    assert_eq!(c.len(), before);
}

#[test]
fn a_path_or_function_element_can_read_a_slice_of_a_named_list() {
    let mut c = script::load(
        "a=2\nf(x)=x^2+a\ng(x)=2x+2\nm={f,g}\nR={a,3,7}\nA=(1,3)\nB=(4,5)\nN={{A,B},{B,A}}\nU={{a,3},{1,a},{4,5}}",
    )
    .unwrap();
    let count = c.len();
    let a = c.id("a").unwrap();
    for (expression, before, after) in [
        ("Point[First[m,2]]", (0., 2.), (0., 1.)),
        ("Point[Last[m,2]]", (0., 2.), (0., 1.)),
        ("Point[Take[m,1,2]]", (0., 2.), (0., 1.)),
        ("Point[Element[First[m,2],a]]", (-0.8, 0.4), (0., 1.)),
        ("Point[Element[Last[m,2],a]]", (-0.8, 0.4), (0., 1.)),
        ("Point[Element[Take[m,1,2],a]]", (-0.8, 0.4), (0., 1.)),
        ("Point[First[R,2]]", (2., 3.), (1., 3.)),
        ("Point[First[R,a]]", (2., 3.), (1., 0.)),
        ("Point[Reverse[First[R,a]]]", (3., 2.), (1., 0.)),
        ("Point[Take[U,a,2]]", (1., 2.), (1., 3.)),
        ("Point[Reverse[U]]", (4., 5.), (4., 5.)),
        ("Point[Last[R,2]]", (3., 7.), (3., 7.)),
        ("Point[Take[R,1,2]]", (2., 3.), (1., 3.)),
        ("Point[Reverse[First[R,2]]]", (3., 2.), (3., 1.)),
        ("Point[Reverse[N]]", (1., 3.), (1., 3.)),
    ] {
        for (value, expected) in [(2., before), (1., after)] {
            c.set_number(a, value).unwrap();
            let Some(Value::Point { x, y }) = arithmetic_point_value(&c, expression) else {
                panic!("{expression} at {value}");
            };
            expect_near(Some((x, y)), expected);
        }
    }
    for expression in [
        "Point[First[R,0]]",
        "Point[First[m,0]]",
        "Point[First[R,a],0.5]",
    ] {
        assert_eq!(
            arithmetic_point_value(&c, expression),
            Some(Value::Undefined),
            "{expression}"
        );
    }
    assert_eq!(c.len(), count);
}

#[test]
fn a_curve_anchor_ignores_a_document_number_named_like_its_variable() {
    let mut c = script::load("a = 7\nt = 100").unwrap();
    let before = c.len();
    let expression = "Point[Curve[t,t^2+a,t,-3,5],0.25]";
    let pinned = Some(Value::Point { x: -1., y: 3. });

    // Evaluate at another value first, so a stale result cannot pass.
    assert_ne!(arithmetic_point_value(&c, expression), pinned);
    let a = c.id("a").unwrap();
    assert_eq!(arithmetic_point_inputs(&c, expression), Some(vec![a]));
    c.set_number(a, 2.).unwrap();
    assert_eq!(arithmetic_point_value(&c, expression), pinned);

    let t = c.id("t").unwrap();
    c.set_number(t, -7.).unwrap();
    assert_eq!(arithmetic_point_value(&c, expression), pinned);
    assert_eq!(c.len(), before);
}

#[test]
fn bounded_path_anchors_recover_after_the_start_exceeds_the_end() {
    for (source, expression, start, reversed, x, y) in [
        (
            "a = 2\ns = -3",
            "Point[Curve[t,t^2+a,t,s,5],0.25]",
            -3.,
            6.,
            -1.,
            3.,
        ),
        (
            "g(x) = 2x + 2\ns = 1",
            "Point[Function[g,s,3],0.25]",
            1.,
            4.,
            1.5,
            5.,
        ),
    ] {
        let mut c = script::load(source).unwrap();
        let before = c.len();
        let s = c.id("s").unwrap();
        let pinned = Some(Value::Point { x, y });
        assert_eq!(
            arithmetic_point_value(&c, expression),
            pinned,
            "{expression}"
        );

        c.set_number(s, reversed).unwrap();
        assert_eq!(
            arithmetic_point_value(&c, expression),
            Some(Value::Undefined)
        );

        c.set_number(s, start).unwrap();
        assert_eq!(
            arithmetic_point_value(&c, expression),
            pinned,
            "{expression}"
        );
        assert_eq!(c.len(), before, "{expression}");
    }
}

#[test]
fn function_parameters_use_the_view_and_curve_parameters_use_the_full_domain() {
    let c = script::load("g(x) = 2x + 2").unwrap();
    for (expression, x, y) in [
        ("Point[Function[g,-8,18],0]", -4.3, -6.6),
        ("Point[Function[g,-8,18],0.5]", 3.7, 9.4),
        ("Point[Function[g,-8,18],1]", 11.7, 25.4),
        ("Point[Curve[t,t^2,t,-8,18],0.25]", -1.5, 2.25),
    ] {
        let Some(Value::Point { x: px, y: py }) = arithmetic_point_value(&c, expression) else {
            panic!("{expression}")
        };
        assert!(
            (px - x).abs() <= 1e-9 && (py - y).abs() <= 1e-9,
            "{expression}: {px}, {py}"
        );
    }
}

#[test]
fn anchors_deferred_by_one_budget_do_not_show_the_old_location() {
    let mut script = String::from("n=2\nM=(3*(n-1),3*(2-n))\nq=Circle(M,1)");
    for i in 1..=48 {
        script.push_str(&format!("\nv{i}=(1,2)"));
    }
    let mut c = geo_kernel::script::load(&script).unwrap();
    let mut vs = Vec::new();
    for i in 1..=48 {
        let id = c.id(&format!("v{i}")).unwrap();
        let mut style = c.appearance(id).clone();
        style
            .file_tags
            .insert("startPoint".into(), vec![("exp".into(), "Point(q)".into())]);
        c.set_appearance(id, style).unwrap();
        let (x, y) = c.vector_anchor(id).unwrap().unwrap();
        assert!((x - 2.).abs() < 1e-9 && y.abs() < 1e-9);
        vs.push(id);
    }
    let n = c.id("n").unwrap();
    geo_kernel::expr::with_evaluation_budget(64, || c.set_number(n, 1.)).unwrap();
    for &id in &vs {
        let (x, y) = c.vector_anchor(id).unwrap().unwrap();
        assert!(
            (x + 1.).abs() < 1e-9 && (y - 3.).abs() < 1e-9,
            "{} {x}, {y}",
            c.label(id)
        );
    }
    c.set_number(n, 3.).unwrap();
    for id in vs {
        let (x, y) = c.vector_anchor(id).unwrap().unwrap();
        assert!(
            (x - 5.).abs() < 1e-9 && (y + 3.).abs() < 1e-9,
            "{} {x}, {y}",
            c.label(id)
        );
    }
}
