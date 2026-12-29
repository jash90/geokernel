use super::*;

fn none(_: &str) -> bool {
    false
}

fn obj(label: &str, kind: Kind) -> Option<(&str, Kind)> {
    Some((label, kind))
}

fn place(line: &str, then: Outcome) -> Outcome {
    Outcome::Place {
        line: line.into(),
        at: None,
        style: None,
        then: Box::new(then),
    }
}

/// The points an outcome places first, and what comes after them.
fn unwrap_places(mut outcome: Outcome) -> (Vec<String>, Outcome) {
    let mut placed = Vec::new();
    while let Outcome::Place { line, then, .. } = outcome {
        placed.push(line);
        outcome = *then;
    }
    (placed, outcome)
}

/// All the lines an outcome runs, placed points first.
fn all_lines(outcome: Outcome) -> Vec<String> {
    let (mut lines, rest) = unwrap_places(outcome);
    if let Outcome::Run(more) = rest {
        lines.extend(more);
    }
    lines
}

#[test]
fn point_tool_creates_a_labelled_free_point() {
    let mut s = ToolState::new(Tool::Point);
    let taken = |l: &str| l == "A";
    assert_eq!(
        s.click(None, (1.234, -0.001), &taken),
        place("B = (1.234, -0.001)", Outcome::Pending)
    );
    // Clicking an existing point selects it and never creates a second one.
    assert_eq!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &taken),
        Outcome::Select("A".into())
    );
}

#[test]
fn line_tool_over_two_new_points_runs_three_lines() {
    let mut s = ToolState::new(Tool::Line);
    // Each new point is a change of its own, made at once.
    assert_eq!(
        s.click(None, (0.0, 0.0), &none),
        place("A = (0, 0)", Outcome::Pending)
    );
    assert_eq!(s.hint(), "Kliknij drugi punkt prostej");
    let out = s.click(None, (3.0, 4.0), &none);
    assert_eq!(
        out,
        place("B = (3, 4)", Outcome::Run(vec!["f = Line(A, B)".into()]))
    );
    assert!(s.picks().is_empty());
    assert_eq!(s.hint(), "Kliknij pierwszy punkt prostej");
}

#[test]
fn a_second_click_on_a_segment_endpoint_deselects_it() {
    let mut s = ToolState::new(Tool::Segment);
    assert_eq!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &|l| l == "A"),
        Outcome::Pending
    );
    assert!(s.accepts_object("A", Kind::Point));
    assert!(s.accepts_object("B", Kind::Point));
    assert_eq!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &|l| l == "A"),
        Outcome::SelectionChanged
    );
    assert!(s.picks().is_empty());
    assert_eq!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &|l| l == "A"),
        Outcome::Pending
    );
    let out = s.click(obj("B", Kind::Point), (1.0, 1.0), &|l| l == "A" || l == "B");
    assert_eq!(out, Outcome::Run(vec!["f = Segment(A, B)".into()]));
}

#[test]
fn circle_tool_uses_a_circle_label() {
    let mut s = ToolState::new(Tool::Circle);
    s.click(obj("A", Kind::Point), (0.0, 0.0), &|l| l == "A");
    let out = s.click(None, (2.0, 0.0), &|l| l == "A");
    assert_eq!(all_lines(out), ["B = (2, 0)", "c = Circle(A, B)"]);
}

#[test]
fn perpendicular_takes_point_and_line_in_either_order() {
    let mut s = ToolState::new(Tool::Perpendicular);
    assert!(s.accepts_object("f", Kind::Line));
    assert!(s.accepts_object("A", Kind::Point));
    assert!(!s.accepts_object("c", Kind::Circle));
    assert_eq!(
        s.click(obj("f", Kind::Line), (0.0, 0.0), &|l| l == "f" || l == "A"),
        Outcome::Pending
    );
    assert_eq!(s.hint(), "Kliknij punkt");
    assert!(!s.accepts_object("g", Kind::Line), "needs a point now");
    let out = s.click(obj("A", Kind::Point), (0.0, 0.0), &|l| l == "f" || l == "A");
    assert_eq!(out, Outcome::Run(vec!["g = Perpendicular(A, f)".into()]));
}

#[test]
fn perpendicular_with_a_new_point_after_the_line() {
    let mut s = ToolState::new(Tool::Perpendicular);
    s.click(obj("f", Kind::Line), (0.0, 0.0), &|l| l == "f");
    let out = s.click(None, (1.0, 2.0), &|l| l == "f");
    assert_eq!(all_lines(out), ["A = (1, 2)", "g = Perpendicular(A, f)"]);
}

#[test]
fn perpendicular_and_parallel_reject_rays_and_intersect_takes_every_path_kind() {
    let s = ToolState::new(Tool::Perpendicular);
    assert!(!s.accepts_object("r", Kind::Ray));
    let i = ToolState::new(Tool::Intersect);
    assert!(i.accepts_object("c", Kind::Circle) && i.accepts_object("f", Kind::Line));
    // `addSelectedLine` takes segments and rays (`tool_intersect_segment_circle`).
    assert!(i.accepts_object("s", Kind::Segment) && i.accepts_object("r", Kind::Ray));
    for kind in [
        Kind::Function,
        Kind::Polygon,
        Kind::PolyLine,
        Kind::Curve,
        Kind::ImplicitCurve,
    ] {
        assert!(i.accepts_object("o", kind), "{kind:?}");
    }
    assert!(!i.accepts_object("u", Kind::Vector) && !i.accepts_object("A", Kind::Point));
    let s = ToolState::new(Tool::Parallel);
    assert!(s.accepts_object("f", Kind::Segment));
    assert!(!s.accepts_object("r", Kind::Ray));
}

#[test]
fn intersect_needs_two_distinct_objects_and_makes_a_point() {
    let mut s = ToolState::new(Tool::Intersect);
    assert!(!s.accepts_new_point());
    assert_eq!(s.click(None, (0.0, 0.0), &none), Outcome::Ignored);
    assert_eq!(
        s.click(obj("h", Kind::Line), (0.0, 0.0), &none),
        Outcome::Pending
    );
    assert_eq!(
        s.click(obj("h", Kind::Line), (0.0, 0.0), &none),
        Outcome::SelectionChanged
    );
    assert!(s.picks().is_empty());
    assert!(!s.accepts_object("A", Kind::Point));
    assert_eq!(
        s.click(obj("h", Kind::Line), (0.0, 0.0), &none),
        Outcome::Pending
    );
    let out = s.click(obj("i", Kind::Line), (0.0, 0.0), &|l| l == "h" || l == "i");
    assert_eq!(out, Outcome::Run(vec!["A = Intersect(h, i)".into()]));
}

#[test]
fn clicking_a_line_with_the_line_tool_places_a_new_point() {
    let mut s = ToolState::new(Tool::Line);
    let out = s.click(obj("f", Kind::Line), (2.0, 1.0), &none);
    assert_eq!(out, place("A = (2, 1)", Outcome::Pending));
    assert_eq!(s.picks()[0].label(), "A");
}

#[test]
fn delete_and_move_tools() {
    let mut s = ToolState::new(Tool::Delete);
    assert_eq!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &none),
        Outcome::Delete("A".into())
    );
    assert_eq!(s.click(None, (0.0, 0.0), &none), Outcome::Ignored);
    // `ModeDeleteLocus.process`: a click deletes no picture
    let picture = s.click(obj("pic1", Kind::Image), (0.0, 0.0), &none);
    assert_eq!(picture, Outcome::Ignored);
    let mut m = ToolState::new(Tool::Move);
    assert_eq!(m.click(None, (0.0, 0.0), &none), Outcome::Ignored);
}

#[test]
fn switching_tool_drops_picks() {
    let mut s = ToolState::new(Tool::Line);
    s.click(None, (0.0, 0.0), &none);
    assert_eq!(s.picks().len(), 1);
    s.set_tool(Tool::Circle);
    assert!(s.picks().is_empty());
}

#[test]
fn labels_allocated_inside_one_run_do_not_collide() {
    let mut s = ToolState::new(Tool::Bisector);
    s.click(None, (0.0, 0.0), &|l| l == "A");
    let out = s.click(None, (1.0, 0.0), &|l| l == "A");
    assert_eq!(
        all_lines(out),
        ["C = (1, 0)", "f = PerpendicularBisector(B, C)"]
    );
}

/// Runs every sequence of up to three picks the tools offer among the
/// objects of `script` (and new points), and returns the failures of the
/// kernel and how many sequences of each tool finished.
fn run_offered_combinations(
    script: &str,
    tools: &[Tool],
) -> (Vec<String>, std::collections::HashMap<Tool, usize>) {
    use crate::workbench::Workbench;
    let objects: Vec<(String, Kind)> = {
        let w = Workbench::from_script(script).unwrap();
        let c = w.construction();
        // Unnamed inner objects (`\0arg..`) cannot be clicked.
        c.ids()
            .filter(|&id| !c.label(id).starts_with('\0'))
            .map(|id| (c.label(id).to_owned(), c.kind(id)))
            .collect()
    };
    let mut candidates: Vec<Option<(String, Kind)>> = vec![None];
    candidates.extend(objects.iter().cloned().map(Some));
    let mut failures = Vec::new();
    let mut ran = std::collections::HashMap::new();
    const LOCUS_SCRIPT: &str =
        "A = (0, 0)\nB = (2, 0)\nk = Circle(A, B)\nP = Point(k)\nQ = Midpoint(A, P)";
    let locus_candidates = [
        None,
        Some(("P".to_owned(), Kind::Point)),
        Some(("Q".to_owned(), Kind::Point)),
    ];
    for &tool in tools {
        let (script, candidates) = if tool == Tool::Locus {
            (LOCUS_SCRIPT, locus_candidates.as_slice())
        } else {
            (script, candidates.as_slice())
        };
        let n = candidates.len();
        for code in 0..n * n * n {
            let picks = [
                &candidates[code % n],
                &candidates[code / n % n],
                &candidates[code / n / n],
            ];
            let mut state = ToolState::new(tool);
            let w = Workbench::from_script(script).unwrap();
            let is_taken = |l: &str| w.construction().id(l).is_some();
            let mut outcome = Outcome::Ignored;
            let mut placed = Vec::new();
            let mut used = 0;
            for pick in picks {
                let point_done = matches!(
                    tool,
                    Tool::Point | Tool::PointOnObject | Tool::ComplexNumber
                ) && !placed.is_empty();
                if point_done || !matches!(outcome, Outcome::Ignored | Outcome::Pending) {
                    break;
                }
                let hit = pick.as_ref().map(|(l, k)| (l.as_str(), *k));
                let allowed = match &hit {
                    Some((l, k)) => {
                        state.accepts_object(l, *k)
                            && (tool != Tool::Locus
                                || locus_pick_is_valid(
                                    w.construction(),
                                    state.picks().first(),
                                    w.construction().id(l).unwrap(),
                                ))
                    }
                    None => state.accepts_new_point(),
                };
                if !allowed {
                    break;
                }
                used += 1;
                let (more, rest) = unwrap_places(state.click(hit, (1.5, -2.5), &is_taken));
                placed.extend(more);
                outcome = rest;
            }
            // Count each distinct sequence once: the unused tail varies.
            if code % n.pow(used) != code {
                continue;
            }
            if let Outcome::AskNumber(request) = outcome {
                outcome = state.finish_number(request.default, &is_taken);
            }
            let more = match outcome {
                Outcome::Run(more) => more,
                // The point tool is done once its point is placed.
                Outcome::Pending
                    if matches!(
                        tool,
                        Tool::Point | Tool::PointOnObject | Tool::ComplexNumber
                    ) && !placed.is_empty() =>
                {
                    Vec::new()
                }
                _ => continue,
            };
            let mut lines = placed;
            lines.extend(more);
            let mut w = w;
            *ran.entry(tool).or_insert(0) += 1;
            if let Err(e) = w.run_lines(&lines) {
                failures.push(format!("{tool:?} {picks:?}: {lines:?}: {e}"));
            }
        }
    }
    (failures, ran)
}

/// Every pick a tool offers must give lines the kernel accepts.
#[test]
fn every_offered_tool_combination_runs_in_the_kernel() {
    const SCRIPT: &str = "A = (0, 0)\nB = (4, 1)\nC = (1, 3)\nf = Line(A, B)\n\
                          s = Segment(B, C)\nr = Ray(A, C)\nc = Circle(A, B)\nd = Circle(C, B)\n\
                          u = Vector(A, C)\n";
    let tools: Vec<Tool> = Tool::all().filter(|t| !t.is_direct()).collect();
    let (failures, ran) = run_offered_combinations(SCRIPT, &tools);
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
    // Longer point sequences have their own click tests.
    for tool in Tool::all().filter(|t| {
        !t.is_direct()
            && !matches!(
                t,
                Tool::Polygon
                    | Tool::Polyline
                    | Tool::VectorPolygon
                    | Tool::RigidPolygon
                    | Tool::Conic5
            )
    }) {
        assert!(
            ran.get(&tool).copied().unwrap_or(0) > 0,
            "{tool:?} never finished"
        );
    }
}

/// The kinds the reference takes besides lines and circles: conics,
/// functions, curves, implicit curves and polygons.
#[test]
fn the_wider_kinds_of_the_tools_run_in_the_kernel() {
    const SCRIPT: &str = "A = (5, 5)\nB = (0, 2)\nC = (1, 0)\nf = Line(B, C)\n\
                          e: x^2 / 9 + y^2 / 4 = 1\nc = Circle((0, 0), 1)\nu = Vector((1, 1))\n\
                          q(x) = x^2 + 1\nk = Curve(cos(t), sin(t) + 3, t, 0, 6)\n\
                          m: x^3 + y^3 = 2\np = Polygon((6, 0), (8, 0), (7, 2))\n\
                          w: y = 7\nl1 = {(1, 1), (2, 3)}\n";
    let tools = [
        Tool::Midpoint,
        Tool::Parallel,
        Tool::Perpendicular,
        Tool::Tangents,
        Tool::Polar,
        Tool::ReflectCircle,
        Tool::Distance,
        Tool::ReflectPoint,
        Tool::ReflectLine,
        Tool::Rotate,
        Tool::Dilate,
        Tool::Translate,
    ];
    let (failures, ran) = run_offered_combinations(SCRIPT, &tools);
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
    for tool in tools {
        assert!(
            ran.get(&tool).copied().unwrap_or(0) > 0,
            "{tool:?} never finished"
        );
    }
}

/// What each widened tool makes from the new kinds.
#[test]
fn the_wider_kinds_make_the_reference_commands() {
    let run = |tool: Tool, picks: &[(&str, Kind)]| -> Vec<String> {
        let mut s = ToolState::new(tool);
        let mut last = Outcome::Ignored;
        for &(label, kind) in picks {
            assert!(s.accepts_object(label, kind), "{tool:?} refuses {label}");
            last = s.click(obj(label, kind), (0.0, 0.0), &none);
        }
        all_lines(last)
    };
    use Kind::*;
    /// A tool, its picks and the line it makes.
    type Case<'a> = (Tool, &'a [(&'a str, Kind)], &'a str);
    let cases: &[Case] = &[
        (
            Tool::Parallel,
            &[("A", Point), ("u", Vector)],
            "f = Line(A, u)",
        ),
        (
            Tool::Parallel,
            &[("u", Vector), ("A", Point)],
            "f = Line(A, u)",
        ),
        (
            Tool::Perpendicular,
            &[("A", Point), ("u", Vector)],
            "f = PerpendicularLine(A, u)",
        ),
        (Tool::Midpoint, &[("e", Conic)], "A = Center(e)"),
        (Tool::Midpoint, &[("t1", Polygon)], "A = Centroid(t1)"),
        (
            Tool::Tangents,
            &[("A", Point), ("e", Conic)],
            "f = Tangent(A, e)",
        ),
        (
            Tool::Tangents,
            &[("e", Conic), ("g", Line)],
            "f = Tangent(g, e)",
        ),
        (
            Tool::Tangents,
            &[("c", Circle), ("e", Conic)],
            "f = Tangent(c, e)",
        ),
        (
            Tool::Tangents,
            &[("q", Function), ("A", Point)],
            "f = Tangent(A, q)",
        ),
        (
            Tool::Tangents,
            &[("A", Point), ("k", Curve)],
            "f = Tangent(A, k)",
        ),
        (
            Tool::Tangents,
            &[("m", ImplicitCurve), ("A", Point)],
            "f = Tangent(A, m)",
        ),
        (
            Tool::Polar,
            &[("A", Point), ("e", Conic)],
            "f = Polar(A, e)",
        ),
        (
            Tool::Polar,
            &[("e", Conic), ("g", Line)],
            "f = Diameter(g, e)",
        ),
        (
            Tool::Polar,
            &[("u", Vector), ("c", Circle)],
            "f = Diameter(u, c)",
        ),
        (
            Tool::ReflectCircle,
            &[("g", Line), ("c", Circle)],
            "g' = Reflect(g, c)",
        ),
        (
            Tool::ReflectCircle,
            &[("e", Conic), ("c", Circle)],
            "e' = Reflect(e, c)",
        ),
        (
            Tool::Distance,
            &[("g", Line), ("h", Line)],
            "a = Distance(g, h)",
        ),
        (Tool::Distance, &[("t1", Polygon)], "a = Perimeter(t1)"),
        (
            Tool::ReflectLine,
            &[("g", Line), ("e", Conic)],
            "e' = Reflect(e, g)",
        ),
        (
            Tool::ReflectPoint,
            &[("t1", Polygon), ("A", Point)],
            "t1' = Reflect(t1, A)",
        ),
        (
            Tool::Translate,
            &[("e", Conic), ("u", Vector)],
            "e' = Translate(e, u)",
        ),
        (
            Tool::Translate,
            &[("u", Vector), ("v", Vector)],
            "u' = Translate(u, v)",
        ),
        // a function's image takes the indexed label even as a curve
        // (`Transform.transformedGeoLabel`)
        (
            Tool::ReflectLine,
            &[("q", Function), ("g", Line)],
            "q_1 = Reflect(q, g)",
        ),
        (
            Tool::Translate,
            &[("q", Function), ("u", Vector)],
            "q_1 = Translate(q, u)",
        ),
        (
            Tool::ReflectPoint,
            &[("k", Curve), ("A", Point)],
            "k' = Reflect(k, A)",
        ),
        (
            Tool::ReflectCircle,
            &[("t1", Polygon), ("c", Circle)],
            "t1' = Reflect(t1, c)",
        ),
        (
            Tool::ReflectLine,
            &[("pic", Image), ("g", Line)],
            "pic' = Reflect(pic, g)",
        ),
        (
            Tool::Translate,
            &[("pic", Image), ("u", Vector)],
            "pic' = Translate(pic, u)",
        ),
        (
            Tool::ReflectPoint,
            &[("m", ImplicitCurve), ("A", Point)],
            "m' = Reflect(m, A)",
        ),
    ];
    for (tool, picks, want) in cases {
        assert_eq!(run(*tool, picks), [*want], "{tool:?} {picks:?}");
    }
    // The vector of two points is named first (`vectorND(null, ..)`).
    assert_eq!(
        run(Tool::Translate, &[("l1", List), ("A", Point), ("B", Point)]),
        ["u = Vector(A, B)", "l1' = Translate(l1, u)"]
    );
    // A function is a direction (`Lineable2D`); a line is held beside a
    // curve and makes nothing with it; still refused: a text in a
    // transformation (not `Transformable`).
    assert!(ToolState::new(Tool::Parallel).accepts_object("q", Function));
    let mut s = ToolState::new(Tool::Tangents);
    s.click(obj("q", Function), (0.0, 0.0), &none);
    let outcome = s.click(obj("g", Line), (0.0, 0.0), &none);
    assert_eq!((outcome, s.picks().len()), (Outcome::Pending, 2));
    for tool in [
        Tool::ReflectPoint,
        Tool::ReflectLine,
        Tool::ReflectCircle,
        Tool::Rotate,
        Tool::Dilate,
        Tool::Translate,
    ] {
        assert!(
            !ToolState::new(tool).accepts_object("text1", Text),
            "{tool:?}"
        );
    }
    // An image is transformed but not inverted (`mirrorAtCircle`:
    // `removeImages`).
    assert!(ToolState::new(Tool::Rotate).accepts_object("pic", Image));
    assert!(ToolState::new(Tool::Dilate).accepts_object("pic", Image));
    assert!(!ToolState::new(Tool::ReflectCircle).accepts_object("pic", Image));
    assert!(ToolState::new(Tool::ReflectCircle).accepts_object("u", Vector));
    // An implicit curve is inverted (`GeoImplicitCurve.mirror(GeoConicND)`).
    assert!(ToolState::new(Tool::ReflectCircle).accepts_object("m", ImplicitCurve));
    // On empty space the dilation makes its centre and the translation its
    // object and the ends of its vector (`switchModeForMouseReleased`).
    for (tool, picks) in [(Tool::Dilate, 1), (Tool::Translate, 2)] {
        let mut s = ToolState::new(tool);
        assert!(s.accepts_new_point(), "{tool:?}");
        for pick in [obj("e", Conic), obj("A", Point)].into_iter().take(picks) {
            s.click(pick, (0.0, 0.0), &none);
            assert!(s.accepts_new_point(), "{tool:?}");
        }
    }
}

/// The point picked first is the centre when an object follows it, and the
/// object to rotate when a point follows it (`rotateByAngle`).
#[test]
fn the_rotation_takes_its_centre_first_or_last() {
    let lines = |picks: &[(&str, Kind)]| {
        let mut s = ToolState::new(Tool::Rotate);
        let mut out = Outcome::Ignored;
        for &(label, kind) in picks {
            out = s.click(obj(label, kind), (0.0, 0.0), &none);
        }
        let Outcome::AskNumber(request) = out else {
            panic!("{picks:?}: {out:?}");
        };
        all_lines(s.finish_number(request.default, &none)).join("; ")
    };
    use Kind::*;
    // the angle is unnamed, as the dialog gave it (`DialogManager.rotateObject`)
    assert_eq!(
        lines(&[("A", Point), ("e", Conic)]),
        "e' = Rotate(e, 45°, A)"
    );
    assert_eq!(
        lines(&[("A", Point), ("B", Point)]),
        "A' = Rotate(A, 45°, B)"
    );
    assert_eq!(
        lines(&[("e", Conic), ("A", Point)]),
        "e' = Rotate(e, 45°, A)"
    );
}

/// Was `new_points_keep_the_precision_the_zoom_asks_for` (rounded by zoom):
/// a new point keeps the position it is given at full precision, as the
/// reference app stores it (`EuclidianControllerCompanion.createNewPoint`;
/// the algebra view prints two decimals).
#[test]
fn new_points_keep_full_precision() {
    let mut s = ToolState::new(Tool::Point);
    let out = s.click(None, (1.23456789, -0.000049), &none);
    assert_eq!(all_lines(out), ["A = (1.23456789, -0.000049)"]);
    s.set_tool(Tool::Line);
    let out = s.click(None, (0.1 + 0.2, -0.0), &none);
    assert_eq!(all_lines(out), ["A = (0.30000000000000004, 0)"]);
}

#[test]
fn a_click_that_hits_nothing_always_places_a_point() {
    // No distance guard: what a click lands on is decided by the canvas hit
    // test alone. A click on a point placed a moment ago hits that point
    // (see `ui_tests::pointer`); a click that hits nothing is a new point.
    let mut s = ToolState::new(Tool::Circle);
    assert_eq!(
        s.click(None, (1.0, 1.0), &none),
        place("A = (1, 1)", Outcome::Pending)
    );
    assert_eq!(
        all_lines(s.click(None, (1.004, 1.0), &none)),
        ["B = (1.004, 1)", "c = Circle(A, B)"]
    );
}

#[test]
fn a_polygon_closes_on_its_first_vertex_and_runs_in_the_kernel() {
    use crate::workbench::Workbench;
    let mut w = Workbench::from_script("A = (0, 0)\nB = (4, 0)\n").unwrap();
    let names = ["A", "B"];
    let t = |l: &str| names.contains(&l);
    let mut s = ToolState::new(Tool::Polygon);
    assert!(matches!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &t),
        Outcome::Pending
    ));
    assert!(matches!(
        s.click(obj("B", Kind::Point), (4.0, 0.0), &t),
        Outcome::Pending
    ));
    // The first vertex can be deselected before the polygon can close.
    assert!(s.accepts_object("A", Kind::Point));
    assert!(!s.closes_on("A"));
    assert_eq!(
        s.click(None, (4.0, 3.0), &t),
        place("C = (4, 3)", Outcome::Pending)
    );
    assert_eq!(
        s.click(None, (1.0, 3.0), &t),
        place("D = (1, 3)", Outcome::Pending)
    );
    let t = |l: &str| ["A", "B", "C", "D"].contains(&l);
    assert!(s.accepts_object("A", Kind::Point));
    assert!(s.accepts_object("B", Kind::Point));
    assert!(!s.closes_on("B"), "only the first vertex closes");
    let Outcome::Run(lines) = s.click(obj("A", Kind::Point), (0.0, 0.0), &t) else {
        panic!("clicking A again closes the polygon");
    };
    assert_eq!(lines, ["q1 = Polygon(A, B, C, D)"]);
    w.run_lines(&["C = (4, 3)".into(), "D = (1, 3)".into()])
        .unwrap();
    w.run_lines(&lines).unwrap();
    let c = w.construction();
    assert!(matches!(
        c.value(c.id("q1").unwrap()),
        geo_kernel::kernel::Value::Polygon { .. }
    ));
    // Its four sides came with it.
    assert_eq!(c.len(), 4 + 1 + 4);

    // Placed points are objects: the first of them closes the polygon.
    let mut s = ToolState::new(Tool::Polygon);
    for p in [(0.0, 0.0), (2.0, 0.0), (1.0, 2.0)] {
        assert!(matches!(s.click(None, p, &none), Outcome::Place { .. }));
    }
    let Outcome::Run(lines) = s.click(obj("A", Kind::Point), (0.0, 0.0), &none) else {
        panic!("a click on the first placed point closes the polygon");
    };
    assert_eq!(lines, ["t1 = Polygon(A, B, C)"]);
}

#[test]
fn a_regular_polygon_asks_for_the_number_of_vertices() {
    use crate::workbench::Workbench;
    let mut w = Workbench::from_script("A = (0, 0)\nB = (2, 0)\n").unwrap();
    let names = ["A", "B"];
    let t = |l: &str| names.contains(&l);
    let mut s = ToolState::new(Tool::RegularPolygon);
    s.click(obj("A", Kind::Point), (0.0, 0.0), &t);
    let Outcome::AskNumber(request) = s.click(obj("B", Kind::Point), (2.0, 0.0), &t) else {
        panic!("two vertices ask for the count");
    };
    assert_eq!(request.default, 4.0);
    let Outcome::Run(lines) = s.finish_number(6.0, &t) else {
        panic!("the count finishes it");
    };
    // the count is unnamed (`NumberInputHandler` suppresses its label)
    assert_eq!(lines, ["poly1 = Polygon(A, B, 6)"]);
    w.run_lines(&lines).unwrap();
    assert!(w.construction().id("poly1").is_some());
}

#[test]
fn cancelling_keeps_the_placed_points_out_of_the_tool_only() {
    let mut s = ToolState::new(Tool::Segment);
    assert!(matches!(
        s.click(None, (0.0, 0.0), &none),
        Outcome::Place { .. }
    ));
    // The point is already in the construction; the tool just forgets it.
    s.reset();
    assert!(s.picks().is_empty());
    assert_eq!(
        s.hint(),
        crate::text::hint(recipe::hint(Tool::Segment, &[]))
    );
}

#[test]
fn angle_tool_builds_line_vector_and_polygon_angles() {
    for (first, second, expected) in [
        (Kind::Line, Some(Kind::Line), "α = Angle(f, g)"),
        (Kind::Vector, Some(Kind::Vector), "α = Angle(f, g)"),
        (Kind::Polygon, None, "α = InteriorAngles(f)"),
    ] {
        let mut s = ToolState::new(Tool::Angle);
        let mut output = s.click(obj("f", first), (0.0, 0.0), &none);
        if let Some(second) = second {
            assert!(all_lines(output).is_empty());
            output = s.click(obj("g", second), (0.0, 0.0), &none);
        }
        assert_eq!(all_lines(output), [expected]);
    }
}

#[test]
fn vector_polygon_accepts_up_to_a_thousand_vertices() {
    let mut state = ToolState::new(Tool::VectorPolygon);
    for i in 0..1000 {
        let p = format!("P_{i}");
        assert_eq!(
            state.click(Some((&p, Kind::Point)), (0.0, 0.0), &|_| false),
            Outcome::Pending,
            "{p}"
        );
    }
    assert_eq!(state.picks().len(), 1000);
    assert_eq!(
        state.click(Some(("Extra", Kind::Point)), (0.0, 0.0), &|_| false),
        Outcome::Ignored
    );
    assert!(!state.accepts_new_point());
    assert!(state.accepts_object("P_0", Kind::Point));
}

/// The fit line tool (`fitLine`): a list of points is the line's input as
/// it is; two points finish the line at once, in a list of their own that
/// stays unnamed; a click on empty space or on another object makes
/// nothing, the tool never places a point.
#[test]
fn fit_line_takes_a_list_or_two_points_and_never_makes_a_point() {
    let mut s = ToolState::new(Tool::FitLine);
    let has = |l: &str| matches!(l, "A" | "B" | "l");
    assert_eq!(s.hint(), "Wybierz kilka punktów lub listę punktów");
    assert!(!s.accepts_new_point());
    assert_eq!(s.click(None, (0.0, 0.0), &none), Outcome::Ignored);
    for (label, kind) in [("f", Kind::Line), ("c", Kind::Circle), ("v", Kind::Vector)] {
        assert!(!s.accepts_object(label, kind), "{label}");
        assert_eq!(
            s.click(obj(label, kind), (0.0, 0.0), &none),
            Outcome::Ignored
        );
    }
    // One point waits for the second; clicking it again deselects it.
    assert_eq!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &has),
        Outcome::Pending
    );
    assert_eq!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &has),
        Outcome::SelectionChanged
    );
    assert!(s.picks().is_empty());
    assert_eq!(
        s.click(obj("A", Kind::Point), (0.0, 0.0), &has),
        Outcome::Pending
    );
    // A third kind is still refused, a list is taken.
    assert!(!s.accepts_object("c", Kind::Circle));
    assert_eq!(
        s.click(obj("B", Kind::Point), (0.0, 0.0), &has),
        Outcome::Run(vec!["f = FitLine({A, B})".into()])
    );
    assert!(s.picks().is_empty());
    assert_eq!(
        s.click(obj("l", Kind::List), (0.0, 0.0), &has),
        Outcome::Run(vec!["f = FitLine(l)".into()])
    );
    // A list after a point is the input on its own (`addSelectedList` runs
    // before the points), and the line skips a taken label.
    s.click(obj("A", Kind::Point), (0.0, 0.0), &has);
    assert_eq!(
        s.click(obj("l", Kind::List), (0.0, 0.0), &|l| has(l) || l == "f"),
        Outcome::Run(vec!["g = FitLine(l)".into()])
    );
    assert!(s.picks().is_empty());
}

/// What a selection rectangle hands the fit line tool
/// (`ToolState::finish_rectangle`): its picks replace the ones made by
/// clicks, and the tool finishes from them or not at all.
#[test]
fn fit_line_finishes_from_the_picks_of_a_rectangle_or_drops_them() {
    let pick = |label: &str, kind| Pick::Object {
        label: label.into(),
        kind,
    };
    let mut s = ToolState::new(Tool::FitLine);
    s.click(obj("A", Kind::Point), (0.0, 0.0), &none);
    // One enclosed point is not enough, and the picked one is gone too.
    assert_eq!(
        s.finish_rectangle(vec![pick("B", Kind::Point)], &none),
        Outcome::Ignored
    );
    assert!(s.picks().is_empty());
    assert_eq!(s.finish_rectangle(Vec::new(), &none), Outcome::Ignored);
    assert_eq!(
        s.finish_rectangle(
            vec![
                pick("A", Kind::Point),
                pick("B", Kind::Point),
                pick("C", Kind::Point)
            ],
            &none
        ),
        Outcome::Run(vec!["f = FitLine({A, B, C})".into()])
    );
    assert!(s.picks().is_empty());
    assert_eq!(
        s.finish_rectangle(vec![pick("l", Kind::List)], &none),
        Outcome::Run(vec!["f = FitLine(l)".into()])
    );
    assert!(s.picks().is_empty());
}
