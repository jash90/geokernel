//! Anonymous start points of vectors and drop-down lists in saved files.

use super::*;
use geo_app_core::properties::Field::StartPoint;
use geo_app_core::start_point;

// One construction exercises all the expressions, so an auxiliary point
// accidentally added by a property edit is visible to the later checks.
const ANCHORS: &[(&str, &str, &str)] = &[
    ("v", "L", "Point[f]"),
    ("u", "M", "Point[f, 0.25]"),
    ("w", "N", "Point[c, 0.25]"),
    ("r", "R", "Intersect[f, g]"),
    ("s", "S", "Intersect[f, g, 1]"),
    ("h", "H", "Intersect[f, g, 2]"),
    ("q", "Q", "Intersect[Element[m, 1], g, 2]"),
    ("zv", "Z", "ClosestPoint[f, A]"),
    ("dv", "D", "ClosestPoint[c, A]"),
    ("ev", "E", "Midpoint[Element[l, 1], B]"),
    ("vaa", "VAA", "Root[d]"),
    ("vab", "VAB", "Root[d,1]"),
    ("vac", "VAC", "Roots[d,-3,3]"),
    ("vad", "VAD", "Extremum[f]"),
    ("vae", "VAE", "Extremum[d,-3,3]"),
    ("vaf", "VAF", "TurningPoint[d]"),
    ("vag", "VAG", "InflectionPoint[d]"),
    ("vah", "VAH", "Midpoint[Root[d],B]"),
    ("vai", "VAI", "Point[k,0.5]"),
    ("vaj", "VAJ", "Point[p,0.25]"),
    ("vak", "VAK", "PointIn[p]"),
    ("val", "VAL", "PointIn[K]"),
    ("vam", "VAM", "Centroid[p]"),
    ("van", "VAN", "Vertex[p,a]"),
    ("vao", "VAO", "Focus[K]"),
    ("vap", "VAP", "Vertex[K]"),
    ("vaq", "VAQ", "Point[{x[A],y[B]}]"),
    ("var", "VAR", "Point[{a,3}]"),
    ("vas", "VAS", "Intersect[f,Circle[A,B],1]"),
    ("vat", "VAT", "Intersect[f,K,1]"),
    ("vau", "VAU", "ClosestPoint[p,A]"),
    ("vav", "VAV", "ClosestPoint[Element[m,2],Midpoint[A,B]]"),
    ("vaw", "VAW", "Point[Curve[t,t^2+a,t,-3,5],0.25]"),
    ("vax", "VAX", "Point[Curve[t,f(t),t,0,2],0.5]"),
    ("vay", "VAY", "Point[Curve[cos(t),sin(t),t,0,π],0.5]"),
    ("vaz", "VAZ", "Point[Function[f,1,3]]"),
    ("vba", "VBA", "Point[Function[g,-8,18],0.25]"),
    ("vbb", "VBB", "Element[Reverse[k],a]"),
    ("vbc", "VBC", "Element[First[k,2],a]"),
    ("vbd", "VBD", "Element[Take[k,1,2],a]"),
    ("vbe", "VBE", "Midpoint[Element[Reverse[k],a],A]"),
    ("vbf", "VBF", "Point[Reverse[l]]"),
    ("vbg", "VBG", "Point[Reverse[m],0.5]"),
    ("vbh", "VBH", "Point[Reverse[l],0.5]"),
    ("vbi", "VBI", "Point[Function[x,x(A),x(B)],0.5]"),
    ("vbj", "VBJ", "ClosestPoint[j1,A]"),
    ("vbk", "VBK", "ClosestPoint[j2,A]"),
    ("vbl", "VBL", "ClosestPoint[j3,A]"),
    ("vbm", "VBM", "ClosestPoint[j4,A]"),
    ("vbn", "VBN", "ClosestPoint[j5,A]"),
    ("vbo", "VBO", "ClosestPoint[j6,A]"),
    ("vbp", "VBP", "ClosestPoint[j7,A]"),
    ("vbq", "VBQ", "ClosestPoint[NDerivative[j1],A]"),
    ("vbr", "VBR", "ClosestPoint[NDerivative[j5],A]"),
    ("vbs", "VBS", "ClosestPoint[NDerivative[j6],A]"),
    ("vbt", "VBT", "ClosestPoint[NDerivative[j7],A]"),
    ("vbu", "VBU", "Extremum[NDerivative[j1]]"),
    ("vbv", "VBV", "Extremum[j5]"),
];

fn anchored() -> Workbench {
    let mut script =
        "a=2\nA=(1,3)\nB=(4,5)\nf(x)=x^2+a\ng(x)=2x+2\nc=Curve(t,t^2+a,t,-3,5)\nl={A,B}\nm={f,g}\nd(x)=x^3-a x\nK=Circle(A,B)\nk={A,B,(0,0)}\n"
            .to_owned();
    for (v, list, _) in ANCHORS {
        writeln!(script, "{v}=(2,3)\n{list}={{1,2}}").unwrap();
    }
    script.push_str(
        "p=Polygon(A,B,(0,0))\nj1(x)=cos(x)\nj2(x)=exp(x)\nj3(x)=tan(x)\n\
        j4(x)=cos(x)+a\nj5(x)=x^2+sin(x)\nj6(x)=1/x\nj7(x)=sqrt(x)\n",
    );
    let mut wb = Workbench::from_script(&script).unwrap();
    let count = wb.construction().len();
    for &(vector, list, expression) in ANCHORS {
        wb.edit_property(&[vector.into(), list.into()], StartPoint, expression, None)
            .unwrap_or_else(|err| panic!("{expression}: {err:?}"));
        assert_eq!(wb.construction().len(), count);
    }
    wb
}

fn coordinates(wb: &Workbench, vector: &str, list: &str) -> ((f64, f64), (f64, f64)) {
    let c = wb.construction();
    let point = c
        .vector_anchor(c.id(vector).unwrap())
        .flatten()
        .unwrap_or_else(|| panic!("no anchor for {vector}"));
    let pixels = start_point::drop_down(c, c.id(list).unwrap())
        .unwrap_or_else(|| panic!("no anchor for {list}"));
    assert_eq!(pixels, (point.0.trunc(), point.1.trunc()), "{list}");
    (point, pixels)
}

fn same_anchor(
    ((x, y), pixels): ((f64, f64), (f64, f64)),
    ((u, v), expected): ((f64, f64), (f64, f64)),
    expression: &str,
) {
    assert!(
        numbers_agree(x, u) && numbers_agree(y, v),
        "{expression}: ({x}, {y}) vs ({u}, {v})"
    );
    assert_eq!(pixels, expected, "{expression}");
}

#[test]
fn function_anchors_track_their_inputs_in_archives_and_snapshots() {
    let wb = anchored();
    let archive = review_workbench(&wb.export_ggb(None).unwrap());
    let mut snapshot = Workbench::default();
    assert!(snapshot
        .restore_text(&wb.snapshot_text())
        .unwrap()
        .is_empty());
    let initial: Vec<_> = ANCHORS
        .iter()
        .map(|&(v, l, _)| coordinates(&wb, v, l))
        .collect();
    for mut doc in [wb, archive, snapshot] {
        let check = |doc: &Workbench| {
            for ((v, l, expr), expected) in ANCHORS.iter().zip(&initial) {
                same_anchor(coordinates(doc, v, l), *expected, expr);
            }
        };
        check(&doc);
        assert!(doc.set_number(doc.construction().id("a").unwrap(), 1.));
        let edited = review_workbench(&doc.export_ggb(None).unwrap());
        for &(v, l, expr) in ANCHORS {
            same_anchor(coordinates(&doc, v, l), coordinates(&edited, v, l), expr);
        }
        let (second, pixels) = coordinates(&doc, "q", "Q");
        assert!(numbers_agree(second.0, 1. + 2_f64.sqrt()));
        assert_eq!(pixels, (2., 6.));
        assert!(doc.undo());
        check(&doc);
        assert!(doc.redo());
        same_anchor(coordinates(&doc, "q", "Q"), (second, pixels), "redo");
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_graph_anchors_before_and_after_a_parent_edit() {
    let mut wb = anchored();
    let before = wb.export_ggb(None).unwrap();
    assert!(wb.set_number(wb.construction().id("a").unwrap(), 1.));
    let after = wb.export_ggb(None).unwrap();
    let (a, b) = review_oracle(&before, &after);
    for (snapshot, bytes) in [(&a, before), (&b, after)] {
        let doc = review_workbench(&bytes);
        for &(vector, list, expr) in ANCHORS {
            let ((x, y), (px, py)) = coordinates(&doc, vector, list);
            assert_json(&snapshot["vectorAnchors"][vector], &json!([x, y]), expr);
            assert_json(&snapshot["listAnchors"][list], &json!([px, py]), expr);
        }
    }
}

#[test]
fn an_anonymous_point_retains_its_parameter_until_the_file_is_opened_again() {
    // Desktop puts an unparameterised point on the path close to (0,0).
    // Edits subsequently follow that parameter. Only the expression is saved.
    let mut wb=Workbench::from_script("a=2\nA=(1,3)\nB=(4,5)\nf(x)=x^2+a\ng(x)=2x+2\nm={f,g}\nl={A,B}\nv=(2,3)\nu=(1,3)\nw=(1,5)\nL={1,2}\nM={2,3}\nN={3,4}").unwrap();
    for (vector, list, expr) in [
        ("v", "L", "Point[l]"),
        ("u", "M", "Point[Element[m,a]]"),
        ("w", "N", "Point[Line[A,B]]"),
    ] {
        wb.edit_property(&[vector.into(), list.into()], StartPoint, expr, None)
            .unwrap();
    }
    let initial = wb.export_ggb(None).unwrap();
    for mut doc in [wb, review_workbench(&initial)] {
        assert!(doc.set_number(doc.construction().id("a").unwrap(), 1.));
        assert!(doc.move_point(doc.construction().id("A").unwrap(), 2., 7.));
        same_anchor(
            coordinates(&doc, "v", "L"),
            ((2., 7.), (2., 7.)),
            "follow list",
        );
        same_anchor(
            coordinates(&doc, "u", "M"),
            ((-0.8, 1.64), (0., 1.)),
            "follow graph",
        );
        same_anchor(
            coordinates(&doc, "w", "N"),
            ((8. / 13., 109. / 13.), (0., 8.)),
            "follow line",
        );
        let reopened = review_workbench(&doc.export_ggb(None).unwrap());
        same_anchor(
            coordinates(&reopened, "v", "L"),
            ((4., 5.), (4., 5.)),
            "load list",
        );
        same_anchor(
            coordinates(&reopened, "u", "M"),
            ((0., 1.), (0., 1.)),
            "load graph",
        );
        same_anchor(
            coordinates(&reopened, "w", "N"),
            ((4.5, 4.5), (4., 4.)),
            "load line",
        );
    }
}

#[test]
fn equal_point_expressions_keep_placement_per_owner_and_forget_it_on_replacement() {
    let mut doc =
        Workbench::from_script("A=(1,3)\nB=(4,5)\nl={A,B}\nv=(2,3)\nu=(1,3)\nL={1,2}\nM={2,3}")
            .unwrap();

    doc.edit_property(&["v".into(), "L".into()], StartPoint, "Point[l]", None)
        .unwrap();
    same_anchor(
        coordinates(&doc, "v", "L"),
        ((1., 3.), (1., 3.)),
        "initially nearest A",
    );

    // B is now nearest to the origin, but existing owners still follow A.
    assert!(doc.move_point(doc.construction().id("A").unwrap(), 2., 7.));
    doc.edit_property(&["u".into(), "M".into()], StartPoint, "Point[l]", None)
        .unwrap();
    same_anchor(
        coordinates(&doc, "v", "L"),
        ((2., 7.), (2., 7.)),
        "early owners retain A",
    );
    same_anchor(
        coordinates(&doc, "u", "M"),
        ((4., 5.), (4., 5.)),
        "late owners choose B",
    );

    // Restoring the source after a replacement must capture a new placement.
    for expr in ["B", "Point[l]"] {
        doc.edit_property(&["v".into(), "L".into()], StartPoint, expr, None)
            .unwrap();
        same_anchor(coordinates(&doc, "v", "L"), ((4., 5.), (4., 5.)), expr);
    }

    // A is nearest again, but all live owners retain B.
    assert!(doc.move_point(doc.construction().id("B").unwrap(), 3., 9.));
    let reopened = review_workbench(&doc.export_ggb(None).unwrap());
    for (vector, list) in [("v", "L"), ("u", "M")] {
        same_anchor(
            coordinates(&doc, vector, list),
            ((3., 9.), (3., 9.)),
            "live owners retain B",
        );
        same_anchor(
            coordinates(&reopened, vector, list),
            ((2., 7.), (2., 7.)),
            "reopening chooses A",
        );
    }
}

#[test]
fn an_initially_reversed_curve_keeps_its_parameter_while_undefined() {
    // Measured via GeoPoint.getPathParameter() in Desktop. The anonymous
    // curve can have an initial parameter even while its point is undefined.
    for (bounds, live, reopened) in [
        ("a,1.5", 1.5_f64, 1_f64),
        ("a,4-1.5a", 2., 1.),
        ("a-2,-0.5", -0.5, -0.5),
        ("-3,3-4 a", -3., -1.),
        ("2 a,3", 3., 2.),
    ] {
        let mut wb = Workbench::from_script("a=2\nv=(2,3)\nL={1,2}").unwrap();
        let expression = format!("Point[Curve[t,t^2,t,{bounds}]]");
        wb.edit_property(&["v".into(), "L".into()], StartPoint, &expression, None)
            .unwrap();
        let bytes = wb.export_ggb(None).unwrap();
        for mut doc in [wb, review_workbench(&bytes)] {
            let c = doc.construction();
            assert_eq!(
                c.vector_anchor(c.id("v").unwrap()).flatten(),
                None,
                "{expression}"
            );
            assert!(doc.set_number(c.id("a").unwrap(), 1.));
            let expected = |x: f64| ((x, x * x), (x.trunc(), (x * x).trunc()));
            same_anchor(coordinates(&doc, "v", "L"), expected(live), &expression);
            let fresh = review_workbench(&doc.export_ggb(None).unwrap());
            same_anchor(
                coordinates(&fresh, "v", "L"),
                expected(reopened),
                &expression,
            );
        }
    }
}

#[test]
fn the_next_edit_uses_the_most_recent_parameter_even_without_a_paint() {
    for (expression, followed, on_disk) in [
        ("Point[Curve[t,t^2,t,a,6]]", (3., 9.), (1., 1.)),
        ("Point[Curve[t,t^2,t,a-2,2]]", (1., 1.), (0., 0.)),
        ("Point[Function[f,a,6]]", (3., 10.), (1., 2.)),
        ("Point[Function[g,a,6]]", (3., 8.), (1., 4.)),
        ("Point[Curve[t,t^2,t,a,6],0.5]", (3.5, 12.25), (3.5, 12.25)),
    ] {
        let mut wb =
            Workbench::from_script("a=2\nf(x)=x^2+a\ng(x)=2x+2\nv=(2,3)\nL={1,2}").unwrap();
        wb.edit_property(&["v".into(), "L".into()], StartPoint, expression, None)
            .unwrap();
        let a = wb.construction().id("a").unwrap();
        assert!(wb.set_number(a, 3.));
        assert!(wb.set_number(a, 1.));
        let check = |doc: &Workbench, (x, y): (f64, f64)| {
            same_anchor(
                coordinates(doc, "v", "L"),
                ((x, y), (x.trunc(), y.trunc())),
                expression,
            );
        };
        check(&wb, followed);
        check(&review_workbench(&wb.export_ggb(None).unwrap()), on_disk);
    }
}

#[test]
fn an_invalid_graph_with_a_parameter_recovers_on_a_second_edit_or_reload() {
    let mut wb = Workbench::from_script("a=2\nv=(2,3)\nL={1,2}").unwrap();
    let expr = "Point[Function[x^2,a,1.5],0.25]";
    wb.edit_property(&["v".into(), "L".into()], StartPoint, expr, None)
        .unwrap();
    assert!(wb.set_number(wb.construction().id("a").unwrap(), 1.));
    let c = wb.construction();
    assert_eq!(c.vector_anchor(c.id("v").unwrap()), Some(None));
    assert_eq!(
        start_point::drop_down(c, c.id("L").unwrap()),
        Some((0., 0.))
    );
    let reopened = review_workbench(&wb.export_ggb(None).unwrap());
    same_anchor(
        coordinates(&reopened, "v", "L"),
        ((1.125, 1.265625), (1., 1.)),
        expr,
    );
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 1.1));
    same_anchor(coordinates(&wb, "v", "L"), ((1.2, 1.44), (1., 1.)), expr);
}

#[test]
fn the_list_pixel_at_a_pole_saturates_but_the_vector_is_not_drawn() {
    for expr in ["Point[Curve[t,1/t,t,1-a,1]]", "Point[Function[1/x,1-a,1]]"] {
        let mut wb = Workbench::from_script("a=2\nv=(2,3)\nL={1,2}").unwrap();
        wb.edit_property(&["v".into(), "L".into()], StartPoint, expr, None)
            .unwrap();
        assert!(wb.set_number(wb.construction().id("a").unwrap(), 1.));
        let c = wb.construction();
        let vector = c.id("v").unwrap();
        let tags = geo_app_core::properties::file_tags(c, None, vector);
        assert_eq!(c.vector_anchor(vector), Some(None));
        assert_eq!(
            start_point::drop_down(c, c.id("L").unwrap()),
            Some((0., f64::from(i32::MAX))),
            "{expr}"
        );
        assert_eq!(
            c.resolve_object_start_point(vector, |key| tags.attr("startPoint", key)),
            Some(Some([0., f64::INFINITY, 1.])),
            "{expr}"
        );
    }
}

#[test]
fn reassigning_the_same_expression_starts_a_new_placement() {
    let expression = "Point[Curve[t,2t,t,a,7]]";
    let mut wb = Workbench::from_script("a=2\nv=(2,3)\nL={1,2}").unwrap();
    wb.edit_property(&["v".into(), "L".into()], StartPoint, expression, None)
        .unwrap();

    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 3.));
    assert!(wb.set_number(a, 1.));
    // The live point follows the clamp to t=3 and stays there.
    same_anchor(coordinates(&wb, "v", "L"), ((3., 6.), (3., 6.)), expression);

    // An unrelated appearance edit preserves placement.
    wb.edit_property(
        &["v".into()],
        geo_app_core::properties::Field::Layer,
        "3",
        None,
    )
    .unwrap();
    same_anchor(coordinates(&wb, "v", "L"), ((3., 6.), (3., 6.)), expression);

    // StartPointModel.applyChanges creates a fresh unnamed point even
    // when the new expression is identical to the existing one.
    wb.edit_property(&["v".into(), "L".into()], StartPoint, expression, None)
        .unwrap();
    same_anchor(coordinates(&wb, "v", "L"), ((1., 2.), (1., 2.)), expression);
    let mut snapshot = Workbench::default();
    assert!(snapshot
        .restore_text(&wb.snapshot_text())
        .unwrap()
        .is_empty());
    same_anchor(
        coordinates(&snapshot, "v", "L"),
        ((1., 2.), (1., 2.)),
        expression,
    );
}

fn projection() -> Workbench {
    let mut wb=Workbench::from_script(
        "A = (1, 3)\nw = Curve(cos(t),sin(t),t,0,2 π)\nX = ClosestPoint(w, A)\np = PathParameter(X)\nB = X + (1, 0)"
    ).unwrap();
    assert!(wb.move_point(wb.construction().id("A").unwrap(), 2., 7.));
    wb
}

fn projected(wb: &Workbench, expected: (f64, f64)) {
    let c = wb.construction();
    let point = |label| c.point(c.id(label).unwrap()).unwrap();
    let (x, y) = point("X");
    let (bx, by) = point("B");
    assert!(
        numbers_agree(x, expected.0) && numbers_agree(y, expected.1),
        "{x} {y} vs {expected:?}"
    );
    assert!(numbers_agree(bx, x + 1.) && numbers_agree(by, y));
    let geo_kernel::Value::Number(t) = c.value(c.id("p").unwrap()) else {
        panic!("parameter")
    };
    assert!(numbers_agree(t, y.atan2(x) / std::f64::consts::TAU));
}

fn read_all(bytes: &[u8]) -> Result<Workbench, String> {
    let mut wb = Workbench::default();
    wb.load_for_export(bytes, "projection.ggb")?;
    Ok(wb)
}

#[test]
fn the_curve_parameter_and_its_readers_are_saved_live_and_reprojected_on_each_read() {
    // Measured on the same fresh Desktop construction in each alternation.
    let wb = projection();
    let live = (0.27472066973118325, 0.9615240785453322);
    projected(&wb, live);
    let bytes = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains(&format!("x=\"{}\" y=\"{}\"", live.0 + 1., live.1)));
    projected(&wb, live);
    let mut next = read_all(&bytes).unwrap();
    projected(&next, (0.2747215855012505, 0.9615238168967418));
    assert!(next.move_point(next.construction().id("A").unwrap(), 0., 0.));
    projected(&next, (0.26833389960033843, 0.9633259668073292));
    for expected in [
        (0.2617280545672839, 0.9651416608210552),
        (0.2903193465753487, 0.9569298182228739),
    ] {
        next = read_all(&next.export_ggb(None).unwrap()).unwrap();
        projected(&next, expected);
    }
}

fn with_position(xml: &str, label: &str, x: f64, y: f64) -> String {
    let mut copy = xml.to_owned();
    let el = copy
        .find(&format!("<element type=\"point\" label=\"{label}\""))
        .unwrap();
    let pos = el + copy[el..].find("<coords ").unwrap();
    let end = pos + copy[pos..].find("/>").unwrap();
    copy.replace_range(pos..end, &format!("<coords x=\"{x}\" y=\"{y}\" z=\"1\""));
    copy
}

#[test]
fn a_saved_projection_requires_a_curve_minimum_and_matching_dependents() {
    let wb = projection();
    let xml = exported_xml(&wb);
    let (x, y) = (0.27472066973118325_f64, 0.9615240785453322_f64);
    read_all(xml.as_bytes()).unwrap();
    for (delta, radius) in [
        (1e-5, 1.),
        (-1e-5, 1.),
        (1e-3, 1.),
        (0., 1. + 1e-8),
        (f64::NAN, 1.),
    ] {
        let t = y.atan2(x) + delta;
        let changed = with_position(&xml, "X", radius * t.cos(), radius * t.sin());
        let report = geo_import::import(changed.as_bytes()).unwrap();
        assert!(
            report.mismatched.iter().any(|m| m.label == "X"),
            "{delta} {radius}"
        );
        assert!(read_all(changed.as_bytes()).is_err());
    }
    // Same distance to A, the opposite side and off the curve.
    assert!(read_all(with_position(&xml, "X", 4. - x, 14. - y).as_bytes()).is_err());
    assert!(read_all(with_position(&xml, "B", 1. + x + 1e-6, y).as_bytes()).is_err());
    let mut next = read_all(xml.as_bytes()).unwrap();
    assert!(next.move_point(next.construction().id("A").unwrap(), 0., 0.));
    let saved = exported_xml(&next);
    assert!(read_all(with_position(&saved, "B", 2., 0.).as_bytes()).is_err());
    assert!(read_all(with_position(&saved, "X", 0., 1.).as_bytes()).is_err());
}

#[test]
fn a_projection_can_supply_the_source_of_another_projection() {
    let mut wb=Workbench::from_script(
        "A = (1, 3)\nw = Curve(cos(t),sin(t),t,0,2 π)\nX = ClosestPoint(w, A)\nB = 2 X\nY = ClosestPoint(w, B)\nQ = 2 Y"
    ).unwrap();
    assert!(wb.move_point(wb.construction().id("A").unwrap(), 0., 0.));
    for _ in 0..3 {
        wb = read_all(&wb.export_ggb(None).unwrap()).unwrap();
        let c = wb.construction();
        let point = |label| c.point(c.id(label).unwrap()).unwrap();
        let (x, y) = point("X");
        let (a, b) = point("B");
        assert!(numbers_agree(a, 2. * x) && numbers_agree(b, 2. * y));
        let (x, y) = point("Y");
        let (a, b) = point("Q");
        assert!(numbers_agree(a, 2. * x) && numbers_agree(b, 2. * y));
    }
}

#[test]
fn a_retained_endpoint_parameter_reads_back() {
    let mut wb = Workbench::from_script(
        "A = (1, 0)\nw = Curve(t, 0, t, 0, 1)\nX = ClosestPoint(w, A)\nB = X + (1, 0)",
    )
    .unwrap();
    let ax = 1. - 8e-6;
    assert!(wb.move_point(wb.construction().id("A").unwrap(), ax, 0.));
    let x = |wb: &Workbench, label: &str| {
        let c = wb.construction();
        c.point(c.id(label).unwrap()).unwrap().0
    };
    assert!(numbers_agree(x(&wb, "X"), 0.9999960129133456));
    let next = read_all(&wb.export_ggb(None).unwrap()).unwrap();
    assert!(numbers_agree(x(&next, "X"), ax));
    assert!(numbers_agree(x(&next, "B"), ax + 1.));
    for (u, v) in [(ax, 1e-8), (ax - 1.1e-5, 0.), (1.0 + 1e-8, 0.)] {
        let xml = with_position(&exported_xml(&wb), "X", u, v);
        let report = geo_import::import(xml.as_bytes()).unwrap();
        assert!(report.mismatched.iter().any(|m| m.label == "X"), "{u} {v}");
    }
}

#[test]
fn damage_beside_a_critical_endpoint_is_rejected() {
    let wb = Workbench::from_script("A = (0, 3)\nw = Curve(t, 0, t, 0, 1)\nX = ClosestPoint(w, A)")
        .unwrap();
    let xml = with_position(&exported_xml(&wb), "X", 6e-6, 0.);
    assert!(read_all(xml.as_bytes()).is_err());
}

#[test]
fn a_native_snapshot_replays_the_live_curve_before_a_ggb_read() {
    let wb = projection();
    let mut next = Workbench::default();
    assert!(next.restore_text(&wb.snapshot_text()).unwrap().is_empty());
    // Native autosave replays moves. GGB reads start a new projection.
    projected(&next, (0.27472066973118325, 0.9615240785453322));
    let ggb = read_all(&next.export_ggb(None).unwrap()).unwrap();
    projected(&ggb, (0.2747215855012505, 0.9615238168967418));
}

#[test]
fn derivative_poles_keep_the_sign_in_the_saved_anchor() {
    for (expr, sign, pixel) in [
        ("Point[f]", 1., i32::MAX),
        ("Point[NDerivative[f]]", -1., i32::MIN),
        ("Extremum[NDerivative[f]]", -1., i32::MIN),
        ("Point[NDerivative[g]]", 1., i32::MAX),
    ] {
        let mut wb = Workbench::from_script("f(x)=1/x\ng(x)=sqrt(x)\nv=(2,3)\nL={1,2}").unwrap();
        wb.edit_property(&["v".into(), "L".into()], StartPoint, expr, None)
            .unwrap();
        for doc in [&wb, &review_workbench(&wb.export_ggb(None).unwrap())] {
            let c = doc.construction();
            let id = c.id("v").unwrap();
            let tags = geo_app_core::properties::file_tags(c, None, id);
            assert_eq!(c.vector_anchor(id), Some(None), "{expr}");
            assert_eq!(
                start_point::drop_down(c, c.id("L").unwrap()),
                Some((0., f64::from(pixel))),
                "{expr}"
            );
            assert_eq!(
                c.resolve_object_start_point(id, |key| tags.attr("startPoint", key)),
                Some(Some([0., sign * f64::INFINITY, 1.])),
                "{expr}"
            );
        }
    }
}

#[test]
fn tangent_projection_keeps_the_desktop_grid_after_moving_the_source() {
    let mut wb = Workbench::from_script("f(x)=tan(x)\nA=(1,3)\nv=(2,3)\nL={1,2}").unwrap();
    wb.edit_property(
        &["v".into(), "L".into()],
        StartPoint,
        "ClosestPoint[f,A]",
        None,
    )
    .unwrap();
    let (a, _) = coordinates(&wb, "v", "L");
    assert!(numbers_agree(a.0, 1.0) && numbers_agree(a.1, 1.5574077246549023));
    assert!(wb.move_point(wb.construction().id("A").unwrap(), 2., 7.));
    let before = geo_kernel::expr::work_done();
    let c = wb.construction();
    let actual = c.vector_anchor(c.id("v").unwrap()).unwrap();
    assert!(geo_kernel::expr::work_done() - before <= 2048);
    let (x, y) = actual.unwrap();
    assert!(numbers_agree(x, 4.5694413091133965) && numbers_agree(y, 6.947852655541505));
}
