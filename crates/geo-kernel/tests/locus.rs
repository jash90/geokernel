//! `Locus(Q, P)` and `Locus(Q, slider)`: what holds for any sampling. The
//! points themselves are compared with GeoGebra's in `golden/locus`.

use geo_kernel::{script, Construction, Id, Kind, Value};

fn build(lines: &[&str]) -> Construction {
    let mut c = Construction::new();
    for line in lines {
        script::exec(&mut c, line).unwrap_or_else(|e| panic!("`{line}`: {e}"));
    }
    c
}

fn id(c: &Construction, label: &str) -> Id {
    c.id(label).unwrap_or_else(|| panic!("no object `{label}`"))
}

fn points(c: &Construction, label: &str) -> Vec<(f64, f64, bool)> {
    let l = c.locus(id(c, label)).expect("a locus");
    assert!(l.defined, "`{label}` is undefined");
    l.points.iter().map(|p| (p.x, p.y, p.line_to)).collect()
}

const CIRCLE: [&str; 7] = [
    "A = (1, 1)",
    "r = 2",
    "c = Circle(A, r)",
    "P = Point(c)",
    "B = (5, 0)",
    "Q = Midpoint(P, B)",
    "L = Locus(Q, P)",
];

#[test]
fn the_midpoints_of_a_circle_and_a_point_lie_on_a_circle() {
    let c = build(&CIRCLE);
    let pts = points(&c, "L");
    assert!(pts.len() > 100, "{} points", pts.len());
    // starts and ends at Q, without a line to the start
    let q = c.value(id(&c, "Q"));
    let Value::Point { x, y } = q else {
        panic!("{q:?}")
    };
    assert_eq!((pts[0].0, pts[0].1, pts[0].2), (x, y, false));
    assert_eq!((pts[pts.len() - 1].0, pts[pts.len() - 1].1), (x, y));
    // the circle of radius 1 around the midpoint of A and B
    for &(px, py, _) in &pts {
        assert!(
            ((px - 3.0).hypot(py - 0.5) - 1.0).abs() < 1e-9,
            "({px}, {py})"
        );
    }
    assert_eq!(
        c.value(id(&c, "L")),
        Value::Locus {
            len: pts.len() as u32
        }
    );
}

#[test]
fn sampling_leaves_every_other_object_as_it_was() {
    let without = build(&CIRCLE[..6]);
    let with = build(&CIRCLE);
    for i in without.ids() {
        assert_eq!(
            format!("{:?}", without.value(i)),
            format!("{:?}", with.value(i)),
            "`{}` changed",
            without.label(i)
        );
    }
}

#[test]
fn moving_the_point_on_the_path_keeps_the_locus() {
    let mut c = build(&CIRCLE);
    let before = points(&c, "L");
    c.move_point(id(&c, "P"), 3.0, 1.0).unwrap();
    assert_eq!(points(&c, "L"), before);
    // the start moves with P when an input of the path changes
    c.move_point(id(&c, "B"), -1.0, 0.0).unwrap();
    let after = points(&c, "L");
    assert_ne!(after, before);
    let Value::Point { x, y } = c.value(id(&c, "Q")) else {
        panic!()
    };
    assert_eq!((after[0].0, after[0].1), (x, y));
}

#[test]
fn a_jump_or_an_undefined_stretch_starts_a_new_piece() {
    let c = build(&[
        "A = (-3, 0)",
        "B = (3, 0)",
        "s = Segment(A, B)",
        "P = Point(s)",
        "Q = (x(P), 1 / x(P))",
        "L = Locus(Q, P)",
    ]);
    let pts = points(&c, "L");
    assert!(pts[1..].iter().any(|p| !p.2), "no new piece");
    assert!(pts.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
}

#[test]
fn a_point_on_a_path_between_the_two_points_makes_the_locus_undefined() {
    let c = build(&[
        "A = (1, 1)",
        "r = 2",
        "c = Circle(A, r)",
        "P = Point(c)",
        "B = (5, 0)",
        "k = Line(P, B)",
        "R = Point(k)",
        "Q = Midpoint(R, B)",
        "L = Locus(Q, P)",
    ]);
    assert_eq!(c.value(id(&c, "L")), Value::Undefined);
    assert!(!c.locus(id(&c, "L")).unwrap().defined);
}

#[test]
fn a_locus_needs_a_moving_object_and_a_point_that_depends_on_it() {
    let mut c = build(&CIRCLE[..6]);
    for line in [
        // the point does not depend on P
        "L = Locus(B, P)",
        // neither point is on a path
        "L = Locus(Q, B)",
        // a number that is not a slider
        "a = 2",
        "L = Locus(Q, a)",
    ] {
        let r = script::exec(&mut c, line);
        if line.starts_with("a =") {
            r.unwrap();
        } else {
            assert!(r.is_err(), "`{line}` was accepted");
        }
    }
    // a point on a path does not trace a locus
    let mut c = build(&[
        "A = (0, 0)",
        "B = (4, 0)",
        "s = Segment(A, B)",
        "P = Point(s)",
    ]);
    script::exec(&mut c, "t = Segment(P, B)").unwrap();
    script::exec(&mut c, "Q = Point(t)").unwrap();
    assert!(script::exec(&mut c, "L = Locus(Q, P)").is_err());
}

#[test]
fn sliders_start_at_zero_in_their_interval_and_stay_in_it() {
    let mut c = build(&[
        "a = Slider(1, 4)",
        "b = Slider(-5, -1)",
        "d = Slider(-2, 2, 0.5)",
    ]);
    let v = |c: &Construction, l: &str| c.value(id(c, l));
    assert_eq!(v(&c, "a"), Value::Number(1.0));
    assert_eq!(v(&c, "b"), Value::Number(-1.0));
    assert_eq!(v(&c, "d"), Value::Number(0.0));
    assert_eq!(c.slider_interval(id(&c, "a")), Some((1.0, 4.0)));
    c.set_number(id(&c, "a"), 10.0).unwrap();
    assert_eq!(v(&c, "a"), Value::Number(4.0));
    c.set_number(id(&c, "a"), -3.0).unwrap();
    assert_eq!(v(&c, "a"), Value::Number(1.0));
    assert!(script::exec(&mut c, "e = Slider(1)").is_err());
}

#[test]
fn a_reversed_slider_starts_undefined_and_cannot_drive_a_locus() {
    let mut c = build(&["a = Slider(2, 1)", "Q = (a, 1)", "b = Slider(0, -1)"]);
    let a = id(&c, "a");
    assert_eq!(c.kind(a), Kind::Number);
    assert_eq!(c.value(a), Value::Undefined);
    assert!(script::exec(&mut c, "L = Locus(Q, a)").is_err());
    c.set_number(a, 2.0).unwrap();
    assert_eq!(c.value(a), Value::Number(1.0));
    assert_eq!(c.value(id(&c, "Q")), Value::Point { x: 1.0, y: 1.0 });
    assert!(script::exec(&mut c, "L = Locus(Q, a)").is_err());
    let b = id(&c, "b");
    c.set_number(b, -1.0).unwrap();
    assert_eq!(c.value(b), Value::Number(0.0));
}

#[test]
fn a_slider_locus_runs_through_the_interval_and_follows_free_points() {
    let mut c = build(&[
        "a = Slider(1, 4)",
        "A = (1, 1)",
        "B = (2, 0)",
        "Q = Dilate(B, a, A)",
        "L = Locus(Q, a)",
    ]);
    let pts = points(&c, "L");
    // Q = A + a (B - A) runs from (2, 0) at a = 1 to (5, -3) at a = 4
    assert_eq!((pts[0].0, pts[0].1), (2.0, 0.0));
    for &(x, y, _) in &pts {
        assert!((x - 1.0 + (y - 1.0)).abs() < 1e-9, "({x}, {y})");
        assert!((2.0 - 1e-9..=5.0 + 1e-9).contains(&x), "({x}, {y})");
    }
    // the run stops just before the end of the interval, as upstream's
    // does: a step that would reach it passes the start again
    assert!(pts.iter().any(|p| p.0 > 4.99));
    // setting the slider gives the same points, as it always starts at min
    c.set_number(id(&c, "a"), 3.0).unwrap();
    assert_eq!(points(&c, "L"), pts);
    c.move_point(id(&c, "A"), 0.0, 0.0).unwrap();
    assert_ne!(points(&c, "L"), pts);
}

#[test]
fn a_slider_locus_ignores_a_moved_point_on_a_path() {
    // `Q` reads a point on a path that does not depend on the slider: the
    // locus is recomputed from free objects only
    let mut c = build(&[
        "a = Slider(-2, 2)",
        "A = (2, 0)",
        "r = 2",
        "c = Circle(A, r)",
        "P = Point(c)",
        "Q = (x(P) + a, y(P))",
        "L = Locus(Q, a)",
    ]);
    let before = points(&c, "L");
    c.move_point(id(&c, "P"), 2.0, 2.0).unwrap();
    assert_eq!(points(&c, "L"), before);
    c.set_number(id(&c, "r"), 1.0).unwrap();
    assert_ne!(points(&c, "L"), before);
}

#[test]
fn rolling_back_forgets_loci_and_sliders() {
    let mut c = build(&CIRCLE[..6]);
    let at = c.checkpoint();
    script::exec(&mut c, "L = Locus(Q, P)").unwrap();
    script::exec(&mut c, "a = Slider(1, 4)").unwrap();
    c.rollback(at).unwrap();
    script::exec(&mut c, "a = 7").unwrap();
    let a = id(&c, "a");
    assert_eq!(c.slider_interval(a), None);
    c.set_number(a, 10.0).unwrap();
    assert_eq!(c.value(a), Value::Number(10.0));
    script::exec(&mut c, "L = Locus(Q, P)").unwrap();
    assert!(c.locus(id(&c, "L")).unwrap().defined);
}

#[test]
fn rolling_back_the_first_locus_releases_its_lines_start() {
    let input = [
        "A = (0, 0)",
        "B = (4, 2)",
        "l = Line(A, B)",
        "C = (1, 1)",
        "D = (3, 0)",
        "u = Vector(C, D)",
        "m = Translate(l, u)",
        "P = Point(m)",
        "E = (1, 3)",
        "Q = Midpoint(P, E)",
    ];
    let mut frozen = build(&input);
    script::exec(&mut frozen, "L = Locus(Q, P)").unwrap();
    let mut rolled_back = build(&input);
    let at = rolled_back.checkpoint();
    script::exec(&mut rolled_back, "L = Locus(Q, P)").unwrap();
    rolled_back.rollback(at).unwrap();
    let mut fresh = build(&input);
    for c in [&mut frozen, &mut rolled_back, &mut fresh] {
        c.move_point(id(c, "A"), 1.0, 1.0).unwrap();
    }
    let Value::Point { x, y } = frozen.value(id(&frozen, "P")) else {
        panic!("missing point on the transformed line");
    };
    assert!((x - 0.8).abs() < 1e-9 && (y + 1.6).abs() < 1e-9, "{x}, {y}");
    assert_eq!(
        rolled_back.value(id(&rolled_back, "P")),
        fresh.value(id(&fresh, "P"))
    );
}

const HULL: [&str; 7] = [
    "A = (0, 0)",
    "B = (4, 0)",
    "C = (4, 3)",
    "D = (0, 3)",
    "E = (2, 1)",
    "l = {A, E, B, A, C, D}",
    "h = Hull(l, 1)",
];

#[test]
fn hull_skips_interior_and_duplicate_points_and_closes() {
    let c = build(&HULL);
    // the number argument is only decoration: GeoGebra's `CmdHull` runs
    // `AlgoConvexHull` on the list alone
    let pts = points(&c, "h");
    assert_eq!(
        pts,
        vec![
            (0.0, 0.0, false),
            (0.0, 3.0, true),
            (4.0, 3.0, true),
            (4.0, 0.0, true),
            (0.0, 0.0, true),
        ]
    );
    // the interior point and the duplicate did not reach the hull
    assert_eq!(pts.len(), 5);
}

#[test]
fn hull_charges_for_reading_and_sorting_the_list() {
    let mut c = build(&["l = Sequence((k, 0), k, 1, 13000)"]);
    let before = geo_kernel::expr::work_done();
    script::exec(&mut c, "h = ConvexHull(l)").unwrap();
    assert_eq!(
        points(&c, "h"),
        vec![(1.0, 0.0, false), (13000.0, 0.0, true), (1.0, 0.0, true)]
    );
    let work = geo_kernel::expr::work_done() - before;
    assert!((100_000..1_000_000).contains(&work), "{work} work units");
}

#[test]
fn hull_follows_a_moved_point() {
    let mut c = build(&HULL);
    c.move_point(id(&c, "E"), -1.0, -1.0).unwrap();
    // E left the square, so the hull runs around it; A became interior
    assert_eq!(
        points(&c, "h"),
        vec![
            (-1.0, -1.0, false),
            (0.0, 3.0, true),
            (4.0, 3.0, true),
            (4.0, 0.0, true),
            (-1.0, -1.0, true),
        ]
    );
}

#[test]
fn hull_of_one_point_is_a_run_of_two() {
    let c = build(&["A = (2, 3)", "l = {A}", "h = Hull(l, 0)"]);
    assert_eq!(points(&c, "h"), vec![(2.0, 3.0, false), (2.0, 3.0, true)]);
}

#[test]
fn hull_of_no_points_and_of_other_objects_is_undefined() {
    let empty = build(&["l = {}", "h = Hull(l, 1)"]);
    assert!(!empty.locus(id(&empty, "h")).unwrap().defined);
    let numbers = build(&["l = {1, 2}", "h = Hull(l, 1)"]);
    assert!(!numbers.locus(id(&numbers, "h")).unwrap().defined);
    let undefined = build(&["a = 1/0", "A = (2, 3)", "l = {A, (a, 0)}", "h = Hull(l, 1)"]);
    // the undefined point is skipped, the hull is the single point
    assert_eq!(
        points(&undefined, "h"),
        vec![(2.0, 3.0, false), (2.0, 3.0, true)]
    );
}

#[test]
fn hull_refuses_wrong_arguments() {
    let mut c = build(&["A = (0, 0)", "l = {A}"]);
    assert!(script::exec(&mut c, "h = Hull(l)")
        .unwrap_err()
        .contains("does not take 1"));
    // the argument resolver reports the wrong kind itself since the
    // calculus merge; both messages refuse the point as the number
    let err = script::exec(&mut c, "h = Hull(l, A)").unwrap_err();
    assert!(
        err.contains("needs a number") || err.contains("expected a number"),
        "{err}"
    );
    let err = script::exec(&mut c, "h = Hull(A, 1)").unwrap_err();
    assert!(
        err.contains("needs a list") || err.contains("expected a list"),
        "{err}"
    );
}

#[test]
fn convex_hull_of_one_list_argument() {
    let c = build(&[
        "l = {(1, 1), (2, 2), (3, 3), (4, 0.25), (5, 0.2)}",
        "h = ConvexHull(l)",
    ]);
    // the collinear run (1,1)..(3,3) keeps only its ends, and (4, 0.25)
    // stays a vertex: it lies below the line from (5, 0.2) back to (1, 1)
    assert_eq!(
        points(&c, "h"),
        vec![
            (1.0, 1.0, false),
            (3.0, 3.0, true),
            (5.0, 0.2, true),
            (4.0, 0.25, true),
            (1.0, 1.0, true),
        ]
    );
}

#[test]
fn a_locus_over_a_walk_samples_it_as_a_literal_list_would() {
    // The walk of `Sequence` is a hidden chain of the locus sampling: M and
    // the locus must come out as with the same circles written as a list.
    let walk = build(&[
        "c = Circle((0, 0), 3)",
        "A = Point(c)",
        "L = Sequence(Circle(A, k), k, 1, 2)",
        "M = Midpoint(Center(Element(L, 2)), (5, 0))",
        "Lo = Locus(M, A)",
    ]);
    let literal = build(&[
        "c = Circle((0, 0), 3)",
        "A = Point(c)",
        "L = {Circle(A, 1), Circle(A, 2)}",
        "M = Midpoint(Center(Element(L, 2)), (5, 0))",
        "Lo = Locus(M, A)",
    ]);
    let sampled = points(&walk, "Lo");
    let expected = points(&literal, "Lo");
    assert!(expected.len() > 100, "{} points", expected.len());
    assert_eq!(sampled.len(), expected.len());
    assert_eq!(sampled, expected);
}

// Counts, breaks and branch witnesses from the pinned Linux GeoGebra run.
// The second crossing can change sides at the turn even when both traces
// have the same number of samples.
fn trace_with_history(src: &str, continuous: bool) -> Vec<(f64, f64, bool)> {
    let mut c = Construction::new();
    c.set_conic_intersections_continuous(continuous);
    for line in src.split(';') {
        script::exec(&mut c, line).unwrap();
    }
    let before: Vec<_> = c
        .ids()
        .map(|i| (i, c.value(i), c.intersection_state(i)))
        .collect();
    script::exec(&mut c, "l=Locus(Q,P)").unwrap();
    for (i, value, history) in before {
        assert_eq!(c.value(i), value, "{}", c.label(i));
        if let Some(history) = history {
            assert!(
                history.same_branch(c.intersection_state(i).unwrap()),
                "{}",
                c.label(i)
            );
        }
    }
    points(&c, "l")
}

#[test]
fn continuous_locus_tracks_both_intersections_across_the_turn() {
    for selector in ["1", "a"] {
        let src = format!("A=(1,0);O=(0,0);k=Circle(O,1);P=Point(k,0.25);g=Line(A,P);m=Circle(O,2);T=Intersect(g,m,1);n=Circle(T,2);a=1;Q=Intersect(m,n,{selector})");
        for continuous in [false, true] {
            let trace = trace_with_history(&src, continuous);
            let breaks: Vec<_> = trace
                .iter()
                .enumerate()
                .filter_map(|(i, p)| (!p.2).then_some(i))
                .collect();
            let (x, y, _) = trace[159];
            if continuous {
                assert_eq!(trace.len(), 319);
                assert_eq!(breaks, [0, 1, 159, 160, 318]);
                assert!((x + 1.9900944533973268).hypot(y + 0.19880660591940724) < 1e-9);
            } else {
                assert_eq!(trace.len(), 189);
                assert_eq!(breaks, [0, 1, 94, 188]);
                assert!((x - 1.407188692893386).hypot(y - 1.42120370904139) < 1e-9);
            }
        }
    }
}

#[test]
fn tangent_contacts_follow_the_sampled_branch_without_moving_the_live_pair() {
    for index in [1, 2] {
        let src=format!("O=(0,0);k=Circle(O,2);P=Point(k,0.25);m=Circle(O,1);g=Tangent(P,m);Q=Intersect(g_{index},m,1)");
        for continuous in [false, true] {
            let trace = trace_with_history(&src, continuous);
            assert_eq!(trace.len(), 160);
            let (x, y, _) = trace[60];
            if continuous == (index == 1) {
                assert!((x + 0.6939509667483326).hypot(y + 0.7200222605927227) < 1e-9);
            } else {
                assert!((x - 0.9705330523377631).hypot(y + 0.24096803588846494) < 1e-9);
            }
        }
    }
}

fn breaks(trace: &[(f64, f64, bool)]) -> usize {
    trace.iter().filter(|p| !p.2).count()
}

#[test]
fn a_tangent_locus_leaves_a_hyperbola_through_infinity_without_moving_the_live_tangent() {
    // Far out the quadratic test cannot tell that P is on the hyperbola, and
    // then the polar overflows. The samples of the default mode are those of
    // `tangentlocus-hyperbola-001` and `-003`. Those of the continuous mode
    // come from the same pinned GeoGebra with a harness patched by hand to
    // switch that mode on; no committed recording has them.
    let src =
        "F=(-1,0);G=(3,2);h=Hyperbola(F,G,1);P=Point(h);g=Tangent(P,h);A=(1,3);Q=Reflect(A,g)";
    for continuous in [false, true] {
        let trace = trace_with_history(src, continuous);
        assert_eq!((trace.len(), breaks(&trace)), (235, 25));
        assert_eq!(trace.iter().filter(|p| p.0.is_infinite()).count(), 22);
        // P itself is so far out that the live tangent needs its path too
        let far = trace_with_history(&src.replace("Point(h)", "Point(h,0.01)"), continuous);
        assert_eq!((far.len(), breaks(&far)), (183, 1));
    }
}

/// `l` follows `traced` over the slider `a`, which moves `P` along a chord
/// line: both tangents of the circle become undefined and come back.
fn slider_tangent(circle: &str, point: &str, traced: &str, continuous: bool) -> Construction {
    let mut c = Construction::new();
    c.set_conic_intersections_continuous(continuous);
    let src = format!(
        "n=1;a=Slider(-5,5,0.1);O=(0,0);k={circle};P={point};g=Tangent(P,k);A=(2,1);\
         Q=Reflect(A,g_1);T={traced};l=Locus(T,a)"
    );
    for line in src.split(';') {
        script::exec(&mut c, line).unwrap();
    }
    c
}

#[test]
fn a_tangent_locus_does_not_depend_on_earlier_updates() {
    // each edit ends at the construction it started from
    type Edit = fn(&mut Construction);
    let edits: [(&str, Edit); 3] = [
        ("the reflected point", |c| {
            for (x, y) in [(1.0, 2.0), (3.0, 2.0), (2.0, 1.0)] {
                c.move_point(id(c, "A"), x, y).unwrap();
            }
        }),
        ("the circle", |c| {
            for (x, y) in [(0.0, 1.0), (0.0, 0.0)] {
                c.move_point(id(c, "O"), x, y).unwrap();
            }
        }),
        ("the traced point alone is undefined", |c| {
            for n in [-1.0, 1.0] {
                c.set_number(id(c, "n"), n).unwrap();
            }
        }),
    ];
    let traced = "(x(Q),sqrt(n)*y(Q))";
    let mut changed = Vec::new();
    for continuous in [false, true] {
        for (name, edit) in edits {
            let mut c = slider_tangent("Circle(O,1)", "(a+2,0.5)", traced, continuous);
            let (tangent, before) = (c.value(id(&c, "g_{1}")), points(&c, "l"));
            edit(&mut c);
            assert_eq!(c.value(id(&c, "g_{1}")), tangent);
            if points(&c, "l") != before {
                changed.push((name, continuous));
            }
        }
    }
    assert_eq!(changed, []);
}

#[test]
fn a_tangent_locus_is_undefined_with_its_circle_and_point() {
    for continuous in [false, true] {
        let mut c = slider_tangent("Circle(O,sqrt(n))", "(a+2*sqrt(n),0.5)", "Q", continuous);
        let before = points(&c, "l");
        c.set_number(id(&c, "n"), -1.0).unwrap();
        assert!(!c.locus(id(&c, "l")).unwrap().defined);
        c.set_number(id(&c, "n"), 1.0).unwrap();
        assert_eq!(points(&c, "l"), before);
    }
}

/// Both tangents are the polar while P is on the circle. The second one is
/// hidden only if the algorithm was made there, and the samples follow the live
/// pair in that. `tangentlocus-incident-001` and `-004` show it for the default
/// mode; the continuous mode was recorded with a harness patched by hand.
#[test]
fn a_locus_keeps_the_second_tangent_of_a_point_that_reaches_the_circle() {
    for continuous in [false, true] {
        let second = "Reflect(A,g_2)";
        let turning = "((n+1)*cos(a),(n+1)*sin(a))";
        let mut c = slider_tangent("Circle(O,1)", turning, second, continuous);
        script::exec(&mut c, "m=Locus(Q,a)").unwrap();
        let before = points(&c, "l");
        c.set_number(id(&c, "n"), 0.0).unwrap();
        assert!(c.locus(id(&c, "l")).unwrap().defined);
        assert_eq!(points(&c, "l"), points(&c, "m"));
        c.set_number(id(&c, "n"), 1.0).unwrap();
        assert_eq!(points(&c, "l"), before);

        // only the first sample is on the circle
        let mut c = slider_tangent("Circle(O,1)", "(a+4,0)", second, continuous);
        let before = points(&c, "l");
        c.set_number(id(&c, "a"), -5.0).unwrap();
        assert_eq!(points(&c, "l"), before);
    }
}

/// Without two tangent points at the live position the samples keep the order
/// of the pair that was there before. The continuous mode was recorded with a
/// harness patched by hand.
#[test]
fn a_tangent_locus_keeps_its_branch_while_the_point_is_inside_the_circle() {
    for continuous in [false, true] {
        for traced in ["Q", "Reflect(A,g_2)"] {
            let mut c = slider_tangent("Circle(O,1)", "(a+2,0.6)", traced, continuous);
            let before = points(&c, "l");
            // P is on the circle at -1.2 and -2.8, just outside it at
            // -2.800001, and inside at -2
            for a in [-1.2, -2.0, -2.8, -2.800001, -4.0, 0.0] {
                c.set_number(id(&c, "a"), a).unwrap();
                assert_eq!(points(&c, "l"), before, "{traced} at {a}, {continuous}");
            }
        }
    }
}

/// A pair that changed places loses its order when the circle vanishes. The
/// pinned GeoGebra has these samples from the second update without the circle
/// on.
#[test]
fn a_tangent_locus_starts_in_the_natural_order_without_its_circle() {
    for (traced, count, x, y) in [
        ("Q", 230, -2.102, -3.677),
        ("Reflect(A,g_2)", 200, 1.271, 0.419),
    ] {
        // the pair changes places in the continuous mode
        let mut c = slider_tangent("Circle(O,If(a<2,1))", "(a+2,0.5)", traced, true);
        c.set_number(id(&c, "a"), -4.0).unwrap();
        c.set_conic_intersections_continuous(false);
        c.set_number(id(&c, "a"), 3.0).unwrap();
        c.move_point(id(&c, "A"), 1.0, 2.0).unwrap();
        let samples = points(&c, "l");
        assert_eq!(samples.len(), count, "{traced}");
        assert!((samples[0].0 - x).abs() < 1e-3 && (samples[0].1 - y).abs() < 1e-3);
    }
}

/// Only one tangent point is on the arc at the live position. The pinned
/// GeoGebra has these samples after each move of A. The recordings are not in
/// the corpus, because it samples a new locus in another way until its first
/// update (DIFFERENCES.md).
#[test]
fn a_tangent_point_alone_on_an_arc_stays_with_its_tangent_in_a_locus() {
    let arc = "k=CircularArc(O,(0.1736,-0.985),(-0.5,0.866))";
    let oval = format!("{arc};n: x=0;e=Stretch(k,n,1.5)");
    for (bounds, conic, name, there, back) in [
        ("-2,8", arc, "k", (226, 1.179, 0.231), (198, 1.959, 1.411)),
        ("0,10", &oval, "e", (216, 1.272, 0.476), (177, 1.864, 1.760)),
    ] {
        let mut c = Construction::new();
        let src = format!(
            "a=Slider({bounds},0.1);O=(0,0);{conic};P=(a-3,0.5);g=Tangent(P,{name});A=(2,1);\
             Q=Reflect(A,g);l=Locus(Q,a)"
        );
        for line in src.split(';') {
            script::exec(&mut c, line).unwrap();
        }
        for ((x, y), (count, first_x, first_y)) in [((1.0, 2.0), there), ((2.0, 1.0), back)] {
            c.move_point(id(&c, "A"), x, y).unwrap();
            let samples = points(&c, "l");
            assert_eq!(samples.len(), count, "{name}");
            assert!((samples[0].0 - first_x).abs() < 1e-3 && (samples[0].1 - first_y).abs() < 1e-3);
        }
    }
}

/// Loci over tangents that changed places when P jumped across the circle in
/// the continuous mode. The same pinned GeoGebra with a harness patched by
/// hand agrees with both tests; no committed recording has these cases.
#[test]
fn a_new_tangent_locus_starts_in_the_order_of_the_live_pair() {
    let mut c = slider_tangent("Circle(O,1)", "(a+2,0.5)", "Q", true);
    let before = points(&c, "l");
    c.set_number(id(&c, "a"), -4.0).unwrap();
    script::exec(&mut c, "m=Locus(T,a)").unwrap();
    assert_eq!(points(&c, "m"), before);
}

#[test]
fn a_tangent_locus_fixes_the_live_order_before_it_samples() {
    // Back in the default mode the order at the live position holds for all
    // samples. The locus then starts where that of the other tangent does if
    // the pair never changed places.
    let start = |continuous, traced| {
        let mut c = slider_tangent("Circle(O,1)", "(a-2,0.5)", traced, continuous);
        c.set_number(id(&c, "a"), 4.0).unwrap();
        c.set_conic_intersections_continuous(false);
        script::exec(&mut c, "m=Locus(T,a)").unwrap();
        points(&c, "m")[0]
    };
    let [first, second] = ["Q", "Reflect(A,g_2)"];
    assert_eq!(start(true, first), start(false, second));
    assert_ne!(start(false, first), start(false, second));
}

#[test]
fn slider_intersection_keeps_history_across_repeated_parameters() {
    let src =
        "P=Slider(-3,3,0.1);A=(0,0);B=(P,1);g=Line(A,B);O=(1,0);k=Circle(O,1);Q=Intersect(g,k,1)";
    let fixed = trace_with_history(src, false);
    assert_eq!(fixed.len(), 152);
    assert_eq!(fixed.last(), fixed.first());
    let continuous = trace_with_history(src, true);
    assert_eq!(continuous.len(), 1351);
    assert_eq!(continuous.last(), Some(&(0., 0., true)));
}

#[test]
fn literal_and_live_circle_indices_start_on_the_same_side_before_the_first_sample() {
    for continuous in [false, true] {
        for outputs in [
            "A=Intersect(m,n,1);a=1;B=Intersect(m,n,a)",
            "a=1;B=Intersect(m,n,a);A=Intersect(m,n,1)",
        ] {
            let mut c = Construction::new();
            c.set_conic_intersections_continuous(continuous);
            script::exec(&mut c, "P=Slider(-1,1,0.1)").unwrap();
            c.set_number(id(&c, "P"), 1.0).unwrap();
            for line in format!("O=(0,0);C=(P,0);m=Circle(O,2);n=Circle(C,2);{outputs};Q=(P,y(A)-y(B));l=Locus(Q,P);R=(P,y(A));r=Locus(R,P)").split(';') {
                script::exec(&mut c, line).unwrap();
            }
            let diff = points(&c, "l");
            assert!(diff.iter().all(|p| p.1.abs() < 1e-9));
            assert_eq!(diff.len(), 159);
            assert_eq!(diff.iter().filter(|p| !p.2).count(), 2);
            let trace = points(&c, "r");
            assert_eq!(trace.len(), if continuous { 150 } else { 159 });
            let expected = 15_f64.sqrt() / 2.0;
            assert!((trace[0].1 - if continuous { expected } else { -expected }).abs() < 1e-9);
            assert_eq!(c.value(id(&c, "P")), geo_kernel::Value::Number(1.0));
        }
    }
}

#[test]
fn literal_circle_indices_keep_the_live_branch_across_coincident_centres() {
    // Pinned GeoGebra: dragging C across O keeps the sign of A and B
    // only in continuous mode, including a move through coincident circles.
    for continuous in [false, true] {
        for enable_late in [false, true] {
            let mut c = Construction::new();
            c.set_conic_intersections_continuous(continuous && !enable_late);
            for line in "O=(0,0);C=(1,0);m=Circle(O,2);n=Circle(C,2);A=Intersect(m,n,1);D=Intersect(n,m,2);a=1;B=Intersect(m,n,a)".split(';') {
                script::exec(&mut c, line).unwrap();
            }
            c.set_conic_intersections_continuous(continuous);
            for x in [1., -1., 1., 0., -1.] {
                c.move_point(id(&c, "C"), x, 0.).unwrap();
                for (label, sign) in [("A", 1.), ("B", 1.), ("D", -1.)] {
                    let p = c.point(id(&c, label));
                    if x == 0. {
                        assert_eq!(p, None);
                    } else {
                        let y = sign * 15_f64.sqrt() / 2. * if continuous { 1. } else { x };
                        let (u, v) = p.unwrap();
                        assert!(
                            (u - x / 2.).hypot(v - y) < 1e-9,
                            "{label}: {p:?}, x={x}, continuous={continuous}, enable_late={enable_late}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_locus_inherits_the_live_literal_circle_branch_after_a_move() {
    for (first, later) in [
        ("A=Intersect(m,n,1)", "B=Intersect(m,n,a)"),
        ("B=Intersect(m,n,a)", "A=Intersect(m,n,1)"),
    ] {
        let mut c = Construction::new();
        c.set_conic_intersections_continuous(true);
        script::exec(&mut c, "P=Slider(-1,1,0.1)").unwrap();
        c.set_number(id(&c, "P"), 1.).unwrap();
        for line in "O=(0,0);C=(P,0);m=Circle(O,2);n=Circle(C,2);a=1".split(';') {
            script::exec(&mut c, line).unwrap();
        }
        script::exec(&mut c, first).unwrap();
        c.set_number(id(&c, "P"), -1.).unwrap();
        script::exec(&mut c, later).unwrap();
        script::exec(&mut c, "Q=(P,y(A))").unwrap();
        script::exec(&mut c, "l=Locus(Q,P)").unwrap();
        let trace = points(&c, "l");
        assert!(
            !trace.is_empty() && trace.iter().all(|p| p.1 > 0.),
            "{first}"
        );
        for label in ["A", "B"] {
            assert!(c.point(id(&c, label)).unwrap().1 > 0., "{first}: {label}");
        }
    }
}

#[test]
fn rollback_forgets_only_removed_literal_circle_branches() {
    for keep_first in [true, false] {
        let mut c = build(&["O=(0,0)", "C=(1,0)", "m=Circle(O,2)", "n=Circle(C,2)"]);
        c.set_conic_intersections_continuous(true);
        let before = c.checkpoint();
        let a = script::exec(&mut c, "A=Intersect(m,n,1)").unwrap().unwrap();
        c.move_point(id(&c, "C"), -1., 0.).unwrap();
        let after = c.checkpoint();
        script::exec(&mut c, "D=Intersect(n,m,2)").unwrap();
        if keep_first {
            c.rollback(after).unwrap();
            c.move_point(id(&c, "C"), -1.5, 0.).unwrap();
            assert!(c.point(a).unwrap().1 > 0.);
        } else {
            c.rollback(before).unwrap();
            let b = script::exec(&mut c, "B=Intersect(m,n,1)").unwrap().unwrap();
            assert_eq!(a, b);
            assert!(c.point(b).unwrap().1 < 0.);
        }
    }
}

#[test]
fn numeric_circle_indices_inherit_restored_literal_order_after_redefinition() {
    let mut c = Construction::new();
    c.set_conic_intersections_continuous(true);
    for line in [
        "t=0",
        "O=(0,0)",
        "C=(1,0)",
        "m=Circle(O,2)",
        "n=Circle(C,2)",
        "A=Intersect(m,n,1)",
    ] {
        script::exec(&mut c, line).unwrap();
    }
    c.move_point(id(&c, "C"), -1., 0.).unwrap();
    for line in [
        "C=(-1,t)",
        "a=1",
        "B=Intersect(m,n,a)",
        "D=Intersect(m,n,2)",
    ] {
        script::exec(&mut c, line).unwrap();
    }
    for (t, y) in [
        (0., 1.9364916731037083),
        (1., 1.8228756555322954),
        (-1., -1.8228756555322954),
    ] {
        c.set_number(id(&c, "t"), t).unwrap();
        for (label, expected) in [("A", y), ("B", y), ("D", t - y)] {
            let actual = c.point(id(&c, label)).unwrap().1;
            assert!(
                (actual - expected).abs() < 1e-9,
                "{label}: {actual} expected {expected} for t={t}"
            );
        }
    }
}

#[test]
fn numeric_circle_indices_follow_swapped_literals_without_continuity() {
    let mut c = Construction::new();
    for line in [
        "t=0",
        "O=(0,0)",
        "C=(1,0)",
        "m=Circle(O,2)",
        "n=Circle(C,2)",
        "A=Intersect(m,n,1)",
        "C=(-1,t)",
        "a=1",
        "B=Intersect(m,n,a)",
    ] {
        script::exec(&mut c, line).unwrap();
    }
    for t in [0., 1., -1.] {
        c.set_number(id(&c, "t"), t).unwrap();
        let (a, b) = (c.point(id(&c, "A")).unwrap(), c.point(id(&c, "B")).unwrap());
        assert!(
            (a.0 - b.0).hypot(a.1 - b.1) < 1e-9,
            "t={t}: {a:?} and {b:?}"
        );
    }
}
