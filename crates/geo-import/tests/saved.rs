//! Files saved after edits. `golden/ggb/saved/<id>.xml` or `<id>.ggb`
//! is the file GeoGebra writes for the state the harness reached after the
//! moves, `<id>.snapshot` what GeoGebra computed in that same state (see
//! `tools/ggb-harness/harness.sh saved`). Every object the importer gives
//! must agree with the snapshot, and none may disagree with the file's own
//! saved values: this shows, for the states listed here only, that the n-th output
//! slot of a saved command is the n-th object the kernel makes (a line or a
//! circle dragged until the two intersection points swap, tangents, angles
//! under both angle units).

use geo_golden::compare::{
    compare_conic, compare_construction_object, compare_list, compare_locus, compare_object,
    compare_sampled,
};
use geo_golden::model::{set_snapshot_schema, Expected, ExpectedData};
use geo_golden::repo_root;
use geo_import::import;
use geo_kernel::expr::{work_done, MAX_EVALUATION_WORK};
use geo_kernel::kernel::text::TextPosition;
use geo_kernel::{script, Construction, Kind, Value};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;

#[derive(Deserialize)]
struct Snapshot {
    schema: u32,
    id: String,
    objects: BTreeMap<String, Expected>,
}

const EXPRESSION_FIXTURES: [&str; 3] = [
    "saved-expressions-001",
    "saved-expressions-002",
    "saved-expressions-003",
];
const REVIEW_FIXTURES: [&str; 4] = [
    "saved-paths-001",
    "saved-paths-002",
    "saved-review-001",
    "saved-coordinates-001",
];
const TEXT_FIXTURES: [&str; 2] = ["saved-texts-001", "saved-texts-002"];
const TEXT_EQUATION_FIXTURES: [&str; 2] = ["saved-text-equations-001", "saved-text-equations-002"];
const TEXT_CONIC_STYLE_FIXTURE: &str = "saved-text-conic-styles-001";
const TEXT_TEMPLATE_FIXTURES: [&str; 2] = ["saved-text-template-001", "saved-text-template-002"];
const TEXT_ROUNDING_FIXTURES: [&str; 2] = ["saved-text-rounding-001", "saved-text-rounding-002"];
const TEXT_DOC_ROUNDING_FIXTURES: [&str; 4] = [
    "saved-text-docrounding-001",
    "saved-text-docrounding-002",
    "saved-text-docrounding-003",
    "saved-text-docrounding-004",
];

const INLINE_FIXTURES: [&str; 2] = ["saved-inline-001", "saved-inline-002"];
const STYLE_FIXTURES: &str = "saved-styles-";

fn fixture(name: &str) -> (Snapshot, geo_import::Imported) {
    let dir = repo_root().join("golden/ggb/saved");
    let xml = fs::read(dir.join(format!("{name}.xml"))).unwrap();
    let mut snap: Snapshot =
        serde_json::from_slice(&fs::read(dir.join(format!("{name}.snapshot"))).unwrap()).unwrap();
    set_snapshot_schema(snap.schema, &mut snap.objects).unwrap();
    (snap, within_budget(|| import(&xml)).unwrap())
}

fn check_review_values(snap: &Snapshot, c: &Construction, skipped: &[&str]) {
    let labelled = c.ids().filter(|&id| !c.label(id).starts_with('\0')).count();
    assert_eq!(labelled, snap.objects.len() - skipped.len(), "{}", snap.id);
    for (label, expected) in &snap.objects {
        let id = c.id(label);
        if skipped.contains(&label.as_str()) {
            assert!(id.is_none(), "{}: {label}", snap.id);
            continue;
        }
        let id = id.unwrap_or_else(|| panic!("{}: missing {label}", snap.id));
        let kind = c.kind(id);
        let value = c.value(id);
        let result = match kind {
            Kind::List => compare_list(c, expected, kind, c.elements(id)),
            Kind::Conic => compare_conic(expected, kind, &value, c.conic(id).as_ref()).0,
            Kind::Locus => compare_locus(expected, kind, &value, c.locus(id)),
            Kind::Text => {
                assert_eq!(kind, expected.kind);
                match &expected.data {
                    Some(ExpectedData::Text(text)) => {
                        assert_eq!(c.text(id), Some(text.as_str()), "{}: {label}", snap.id)
                    }
                    None => assert_eq!(value, Value::Undefined),
                    other => panic!("{}: {label}: unexpected text snapshot {other:?}", snap.id),
                }
                continue;
            }
            _ => {
                let vertices: Vec<_> = c.vertices(id).collect();
                let sample = |x| within_budget(|| c.function_value(id, x));
                compare_sampled(expected, kind, &value, &vertices, Some(&sample))
            }
        };
        result.unwrap_or_else(|why| panic!("{}: {label}: {why}", snap.id));
    }
}

#[test]
fn saved_regular_polygon_keeps_undefined_generated_vertices() {
    use geo_import::export::{ggb, Definition, Presentation};

    let (snap, imported) = fixture("saved-keptvertices-001");
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let replayed = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snap, &replayed, &[]);

    let definitions = [
        ("n = 0", "n"),
        ("U = (0, 0)", "U"),
        ("A = If(n > 0, U)", "A"),
        ("B = (2, 0)", "B"),
        ("nv = 5", "nv"),
        ("p = $regularPolygon(A, B, nv)", "p C D E f g h i j"),
    ]
    .map(|(line, labels)| {
        (
            line,
            labels
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
    });
    let file = ggb(
        &replayed,
        definitions
            .iter()
            .map(|(line, outputs)| Definition { line, outputs }),
        &Presentation::default(),
    )
    .unwrap();
    let reimported = import(&file).unwrap();
    assert!(reimported.skipped.is_empty(), "{:?}", reimported.skipped);
    check_review_values(
        &snap,
        &script::load(&reimported.script.join("\n")).unwrap(),
        &[],
    );
}

#[test]
fn saved_curve_intersections_keep_their_output_slots() {
    for name in [
        "saved-curve-intersections-001",
        "saved-curve-intersections-002",
    ] {
        let (snap, imported) = fixture(name);
        assert!(
            imported.skipped.is_empty(),
            "{name}: {:?}",
            imported.skipped
        );
        assert!(
            imported.mismatched.is_empty(),
            "{name}: {:?}",
            imported.mismatched
        );
        check_review_values(
            &snap,
            &script::load(&imported.script.join("\n")).unwrap(),
            &[],
        );
    }
}

#[test]
fn inline_command_inputs_are_live_and_create_only_saved_labels() {
    let (before, initial) = fixture(INLINE_FIXTURES[0]);
    let (after, edited) = fixture(INLINE_FIXTURES[1]);
    for (snap, imported) in [(&before, &initial), (&after, &edited)] {
        assert!(
            imported.skipped.is_empty(),
            "{}: {:?}",
            snap.id,
            imported.skipped
        );
        assert!(
            imported.mismatched.is_empty(),
            "{}: {:?}",
            snap.id,
            imported.mismatched
        );
        check_review_values(
            snap,
            &script::load(&imported.script.join("\n")).unwrap(),
            &[],
        );
    }
    let mut live = script::load(&initial.script.join("\n")).unwrap();
    live.move_point(live.id("A").unwrap(), 4.0, 1.0).unwrap();
    live.set_number(live.id("a").unwrap(), 2.0).unwrap();
    check_review_values(&after, &live, &[]);
}

#[test]
fn an_imported_intersection_reuses_its_anonymous_seed_after_updates() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="8"/></element>
        <expression label="f" exp="f(x) = x (a - x)"/>
        <element type="function" label="f"/>
        <command name="Segment"><input a0="(0, 0)" a1="(12, 0)"/><output a0="s"/></command>
        <element type="segment" label="s"/>
        <command name="Intersect"><input a0="f" a1="s" a2="(7, 0)"/><output a0="A"/></command>
        <element type="point" label="A"><coords x="8" y="0" z="1"/></element>
    </construction></geogebra>"#;
    let imported = import(xml.as_bytes()).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let mut c = script::load(&imported.script.join("\n")).unwrap();
    let a = c.id("a").unwrap();
    let point = c.id("A").unwrap();
    // The same root transitions as valueupdates-seed-001.
    for (parameter, root) in [(8.0, 8.0), (3.0, 3.0), (-2.0, 0.0), (8.0, 0.0)] {
        c.set_number(a, parameter).unwrap();
        let (x, y) = c.point(point).unwrap();
        assert!((x - root).abs() < 1e-8 && y.abs() < 1e-8);
    }
}

#[test]
fn saved_style_fixtures_import_every_object_with_a_style() {
    let dir = repo_root().join("golden/ggb/saved");
    let mut fixtures = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with(STYLE_FIXTURES) || name.ends_with(".snapshot") {
            continue;
        }
        fixtures += 1;
        let imported = within_budget(|| import(&fs::read(&path).unwrap())).unwrap();
        assert!(
            imported.skipped.is_empty(),
            "{name}: {:?}",
            imported.skipped
        );
        assert!(
            imported.mismatched.is_empty(),
            "{name}: {:?}",
            imported.mismatched
        );
        // No saved expression of a dynamic colour or an animation was dropped.
        assert!(
            !imported
                .notes
                .iter()
                .any(|note| note.contains("dynamic colour") || note.contains("animation")),
            "{name}: {:?}",
            imported.notes
        );
        let snapshot: serde_json::Value =
            serde_json::from_slice(&fs::read(path.with_extension("snapshot")).unwrap()).unwrap();
        for label in snapshot["objects"].as_object().unwrap().keys() {
            assert!(
                imported.object_styles.contains_key(label),
                "{name}: no style for {label}"
            );
        }
        // The helpers of every fixture are there, and something is styled.
        for helper in ["r", "g", "b", "show", "note"] {
            assert!(imported.object_styles.contains_key(helper), "{name}");
        }
        assert!(
            imported
                .object_styles
                .values()
                .any(|style| style.color.is_some() && style.layer.is_some()),
            "{name}"
        );
    }
    assert_eq!(fixtures, 13);
}

/// A file of pen strokes holds every number in five significant digits
/// (`GeoLocusStroke.appendBezierCoords`): the importer restores exactly
/// those numbers, which are the values GeoGebra computed when saving,
/// rounded so, with the same segment codes and breaks.
#[test]
fn saved_strokes_restore_the_rounded_points_of_the_file() {
    let (snap, imported) = fixture("saved-strokes-001");
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let c = script::load(&imported.script.join("\n")).unwrap();
    let rounded = |v: f64| -> f64 {
        geo_kernel::algo::stroke::reference_number(v)
            .parse()
            .unwrap()
    };
    let mut strokes = 0;
    for (label, expected) in &snap.objects {
        let id = c.id(label).unwrap();
        assert_eq!(c.kind(id), Kind::PenStroke, "{label}");
        let stroke = c.stroke(id).unwrap();
        match &expected.data {
            Some(ExpectedData::Stroke(points)) if !points.is_empty() => {
                assert!(stroke.defined, "{label}");
                assert_eq!(points.len(), stroke.points.len(), "{label}");
                for (i, (&(x, y, code), p)) in points.iter().zip(stroke.points.iter()).enumerate() {
                    match x {
                        Some(x) => {
                            assert_eq!(p.x, rounded(x), "{label} point {i}");
                            assert_eq!(p.y, rounded(y.unwrap()), "{label} point {i}");
                            assert_eq!(p.segment.code(), code, "{label} point {i}");
                        }
                        None => assert!(!p.is_defined(), "{label} point {i}"),
                    }
                }
                strokes += 1;
            }
            // The file has an empty value for a stroke without points, and
            // the reader leaves an empty value unapplied: undefined, as
            // `PenStroke()` itself.
            _ => assert!(!c.value(id).is_defined(), "{label}"),
        }
    }
    assert_eq!(strokes, 4);
}

#[test]
fn saved_elements_rebuild_their_geometry() {
    let (snap, imported) = fixture("saved-elements-001");
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let c = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snap, &c, &[]);
}

#[test]
fn a_corner_tracks_an_anchor_from_saved_text_placement() {
    let xml = r#"<geogebra><construction>
      <expression label="t" exp="&quot;abc&quot;" type="text"/>
      <element type="text" label="t"><startPoint exp="A"/></element>
      <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
      <command name="Corner"><input a0="t" a1="3"/><output a0="Q"/></command>
      <element type="point" label="Q"><coords x="0.42" y="0.3" z="1"/></element>
    </construction></geogebra>"#;
    let imported = import(xml.as_bytes()).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let mut c = script::load(&imported.script.join("\n")).unwrap();
    let q = c.id("Q").unwrap();
    let position = |c: &Construction, x: f64, y: f64| {
        let Value::Point {
            x: actual_x,
            y: actual_y,
        } = c.value(q)
        else {
            panic!("expected a text corner");
        };
        assert!((actual_x - x).abs() < 1e-9 && (actual_y - y).abs() < 1e-9);
    };
    position(&c, 0.42, 0.3);
    c.move_point(c.id("A").unwrap(), 1.0, 1.0).unwrap();
    position(&c, 1.42, 1.3);
}

#[test]
fn saved_text_objects_match_before_and_after_edits() {
    let dir = repo_root().join("golden/ggb/saved");
    let load = |name: &str| {
        let bytes = fs::read(dir.join(format!("{name}.ggb"))).unwrap();
        let imported = import(&bytes).unwrap();
        let mut snap: Snapshot =
            serde_json::from_slice(&fs::read(dir.join(format!("{name}.snapshot"))).unwrap())
                .unwrap();
        set_snapshot_schema(snap.schema, &mut snap.objects).unwrap();
        assert!(
            imported.skipped.is_empty(),
            "{name}: {:?}",
            imported.skipped
        );
        assert!(
            imported.mismatched.is_empty(),
            "{name}: {:?}",
            imported.mismatched
        );
        assert!(imported.hidden.iter().any(|name| name == "hiddenText"));
        let c = script::load(&imported.script.join("\n")).unwrap();
        check_review_values(&snap, &c, &[]);
        let style = |label| c.text_presentation(c.id(label).unwrap()).unwrap();
        assert_eq!(
            style("caption").position,
            TextPosition::Screen { x: 51.0, y: 73.0 }
        );
        assert_eq!(
            style("note").position,
            TextPosition::World { x: -3.0, y: 2.0 }
        );
        assert_eq!(
            style("marker").position,
            TextPosition::Point(c.id("P").unwrap())
        );
        assert_eq!(
            style("atPoint").position,
            TextPosition::Point(c.id("P").unwrap())
        );
        assert_eq!(style("atPoint").horizontal, Some(0));
        assert_eq!(style("atPoint").vertical, Some(1));
        let formula = style("formula");
        assert!(formula.latex && formula.serif && formula.bold && formula.italic);
        assert_eq!(formula.size, 1.4);
        (snap, c)
    };
    let (_, mut live) = load(TEXT_FIXTURES[0]);
    let (after, _) = load(TEXT_FIXTURES[1]);
    let ExpectedData::Point { x, y } = after.objects["P"].data.as_ref().unwrap() else {
        panic!("expected a point");
    };
    let ExpectedData::Number(n) = after.objects["a"].data.as_ref().unwrap() else {
        panic!("expected a number");
    };
    live.move_point(live.id("P").unwrap(), *x, *y).unwrap();
    live.set_number(live.id("a").unwrap(), *n).unwrap();
    check_review_values(&after, &live, &[]);
}

#[test]
fn saved_styles_are_used_to_recompute_texts() {
    for pair in [TEXT_EQUATION_FIXTURES, TEXT_TEMPLATE_FIXTURES] {
        check_saved_text_recompute(pair);
    }
}

#[test]
fn a_dependent_text_prints_its_numbers_with_its_own_rounding() {
    let [before, after] = TEXT_ROUNDING_FIXTURES.map(fixture);
    let load = |(snapshot, imported): &(Snapshot, geo_import::Imported)| {
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
        assert!(
            !imported.notes.iter().any(|note| note.contains("rounding")),
            "{:?}",
            imported.notes
        );
        let c = script::load(&imported.script.join("\n")).unwrap();
        check_review_values(snapshot, &c, &[]);
        c
    };
    let mut live = load(&before);
    load(&after);
    // the saved rounding stays with the text through a number edit
    for label in ["a", "b"] {
        let Some(ExpectedData::Number(value)) = after.0.objects[label].data else {
            panic!("expected a number");
        };
        live.set_number(live.id(label).unwrap(), value).unwrap();
    }
    check_review_values(&after.0, &live, &[]);
    // a text without a rounding of its own keeps the kernel's
    let plain = live.id("plain").unwrap();
    assert_eq!(live.text_rounding(plain), None);
}

/// Options > Rounding: a text without a rounding of its own prints its
/// numbers, `TableText` cells included, with the document's (0 and 4
/// places, 5 and 3 figures), and prints again when it changes.
#[test]
fn a_text_without_its_own_rounding_prints_with_the_document_rounding() {
    let load = |name: &str| {
        let (snapshot, imported) = fixture(name);
        assert!(
            imported.skipped.is_empty(),
            "{name}: {:?}",
            imported.skipped
        );
        assert!(
            imported.mismatched.is_empty(),
            "{name}: {:?}",
            imported.mismatched
        );
        let c = script::load(&imported.script.join("\n")).unwrap();
        check_review_values(&snapshot, &c, &[]);
        (snapshot, c)
    };
    let [places0, places4, ..] = TEXT_DOC_ROUNDING_FIXTURES.map(load);
    // 4 places switched to none prints what the file of none holds
    let mut c = places4.1;
    c.set_number_rounding(geo_kernel::kernel::control::NumberRounding::Decimals(0));
    check_review_values(&places0.0, &c, &[]);
    // the default rounding of two places is the kernel's own again
    c.set_number_rounding(geo_kernel::kernel::control::NumberRounding::Decimals(2));
    assert_eq!(c.text(c.id("command").unwrap()), Some("3.14"));
}

#[test]
fn text_matches_saved_conic_equation_styles() {
    let (snapshot, imported) = fixture(TEXT_CONIC_STYLE_FIXTURE);
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let c = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snapshot, &c, &[]);
}

fn check_saved_text_recompute(pair: [&str; 2]) {
    let [before, after] = pair.map(fixture);
    let load = |(snapshot, imported): &(Snapshot, geo_import::Imported)| {
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
        let c = script::load(&imported.script.join("\n")).unwrap();
        check_review_values(snapshot, &c, &[]);
        c
    };
    let mut live = load(&before);
    load(&after);
    let Some(ExpectedData::Number(a)) = after.0.objects["a"].data else {
        panic!("expected a number");
    };
    live.set_number(live.id("a").unwrap(), a).unwrap();
    check_review_values(&after.0, &live, &[]);
}

#[test]
fn saved_dragged_path_points_restore_their_positions_and_follow_edits() {
    let (start, first) = fixture(REVIEW_FIXTURES[0]);
    let (after, second) = fixture(REVIEW_FIXTURES[1]);
    for (snap, imported) in [(&start, &first), (&after, &second)] {
        assert!(
            imported.skipped.is_empty(),
            "{}: {:?}",
            snap.id,
            imported.skipped
        );
        assert!(
            imported.mismatched.is_empty(),
            "{}: {:?}",
            snap.id,
            imported.mismatched
        );
        let c = within_budget(|| script::load(&imported.script.join("\n"))).unwrap();
        check_review_values(snap, &c, &[]);
    }
    let mut live = script::load(&first.script.join("\n")).unwrap();
    for (label, x, y) in [("B", 7.0, 3.0), ("A", -1.0, 1.0), ("F", -2.5, 2.0)] {
        live.move_point(live.id(label).unwrap(), x, y).unwrap();
    }
    check_review_values(&after, &live, &[]);
}

#[test]
fn saved_inline_path_list_restores_the_selected_segment() {
    use geo_import::export::{ggb, Definition, Presentation};

    let (snap, imported) = fixture("saved-inline-path-list-001");
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let mut live = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snap, &live, &[]);

    let definitions = [
        ("A = (0, 0)", "A"),
        ("B = (4, 0)", "B"),
        ("C = (0, 4)", "C"),
        ("D = (4, 4)", "D"),
        ("s = Segment(A, B)", "s"),
        ("t = Segment(C, D)", "t"),
        ("P = Point({s, t})", "P"),
        ("N = Point({3, 5})", "N"),
        ("k = PathParameter(P)", "k"),
    ]
    .map(|(line, label)| (line, [label.to_owned()]));
    let file = ggb(
        &live,
        definitions
            .iter()
            .map(|(line, outputs)| Definition { line, outputs }),
        &Presentation::default(),
    )
    .unwrap();
    let reimported = import(&file).unwrap();
    assert!(reimported.skipped.is_empty(), "{:?}", reimported.skipped);
    let reopened = script::load(&reimported.script.join("\n")).unwrap();
    check_review_values(&snap, &reopened, &[]);

    live.move_point(live.id("D").unwrap(), 8.0, 4.0).unwrap();
    assert_eq!(live.point(live.id("P").unwrap()), Some((4.0, 4.0)));
}

#[test]
fn saved_angles_and_if_keep_their_semantics() {
    let (snap, imported) = fixture(REVIEW_FIXTURES[2]);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let c = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snap, &c, &["e", "lost"]);
}

#[test]
fn skipped_labels_shadow_constants() {
    let (_, imported) = fixture(REVIEW_FIXTURES[2]);
    assert!(
        imported
            .skipped
            .iter()
            .any(|s| s.label == "lost" && s.reason == "depends on the skipped object `e`"),
        "{:?}",
        imported.skipped
    );
}

#[test]
fn independent_expressions_keep_saved_values_and_definitions() {
    let (_, imported) = fixture(REVIEW_FIXTURES[2]);
    let mut c = script::load(&imported.script.join("\n")).unwrap();
    let a = c.id("a").unwrap();
    let p = c.id("A").unwrap();
    let Value::Number(n) = c.value(a) else {
        panic!("expected number")
    };
    let Value::Point { x, .. } = c.value(p) else {
        panic!("expected point")
    };
    assert_eq!(n.to_bits(), std::f64::consts::TAU.to_bits());
    assert_eq!(x.to_bits(), std::f64::consts::SQRT_2.to_bits());
    for part in ["sqrt(2)", "2 * pi", "1 / 3"] {
        assert!(
            imported.script.iter().any(|line| line.contains(part)),
            "{part}"
        );
    }
    c.set_number(a, 2.0).unwrap();
    c.move_point(p, 2.0, 1.0).unwrap();
    assert_eq!(
        c.value(c.id("chosen").unwrap()),
        Value::Point { x: 2.0, y: 1.0 }
    );
}

#[test]
fn forced_coordinates_match_harness_values_and_reject_three_coordinates() {
    let (snap, imported) = fixture(REVIEW_FIXTURES[3]);
    for (label, expected) in &snap.objects {
        assert!(imported.skipped.is_empty());
        assert!(imported.mismatched.is_empty());
        assert_eq!(
            expected.kind,
            if ["P", "Q"].contains(&label.as_str()) {
                Kind::Point
            } else if ["v", "w"].contains(&label.as_str()) {
                Kind::Vector
            } else {
                Kind::Number
            }
        );
    }
    let c = script::load("a = 2\nb = 3\nP = $point(a, b)\nQ = $point(1/2, 3)\nv = $vector(a, b)\nw = $vector(1/2, 3)").unwrap();
    check_review_values(&snap, &c, &[]);
    let c = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snap, &c, &[]);
    assert_eq!(
        script::load("v = $vector(1,2,3)").err().unwrap().message,
        "`$vector` needs two coordinates"
    );
}

#[test]
fn saved_expressions_match_geogebra_before_and_after_edits() {
    let dir = repo_root().join("golden/ggb/saved");
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../../tools/ggb-harness/saved/saved.json")).unwrap();
    let mut live: Option<Construction> = None;
    for (stage, file) in EXPRESSION_FIXTURES.into_iter().enumerate() {
        let expected_skips = BTreeMap::from([
            ("bad", "Limit"),
            ("lost", "depends on the skipped object `bad`"),
        ]);
        let snapshot: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join(format!("{file}.snapshot"))).unwrap())
                .unwrap();
        let imported =
            within_budget(|| import(&fs::read(dir.join(format!("{file}.xml"))).unwrap())).unwrap();
        assert!(
            imported.mismatched.is_empty(),
            "{file}: {:?}",
            imported.mismatched
        );
        assert_eq!(
            imported.skipped.len(),
            expected_skips.len(),
            "{file}: {:?}",
            imported.skipped
        );
        for skipped in &imported.skipped {
            assert!(
                skipped
                    .reason
                    .contains(expected_skips[skipped.label.as_str()]),
                "{file}: {skipped:?}"
            );
        }
        for hidden in ["C", "s", "v_{0x}", "valid"] {
            assert!(
                imported.hidden.iter().any(|label| label == hidden),
                "{file}: {hidden}"
            );
        }
        assert!(!imported.hidden.iter().any(|label| label == "Q"));

        let replay = within_budget(|| script::load(&imported.script.join("\n"))).unwrap();
        if let Some(live) = &mut live {
            let case = cases["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["id"] == file)
                .unwrap();
            let step = &case["steps"][stage - 1];
            let id = live.id(step["label"].as_str().unwrap()).unwrap();
            within_budget(|| match step["action"].as_str().unwrap() {
                "move" => {
                    live.move_point(id, step["x"].as_f64().unwrap(), step["y"].as_f64().unwrap())
                }
                "set_number" => live.set_number(id, step["value"].as_f64().unwrap()),
                action => panic!("unexpected step: {action}"),
            })
            .unwrap();
        }
        let mut expectations = BTreeMap::new();
        for (label, value) in snapshot["objects"].as_object().unwrap() {
            if ["button", "field"].contains(&label.as_str()) {
                assert!(replay.id(label).is_some(), "{file}: {label}");
                continue;
            }
            if expected_skips.contains_key(label.as_str()) {
                assert!(replay.id(label).is_none(), "{file}: {label}");
            } else {
                expectations.insert(
                    label.clone(),
                    serde_json::from_value(value.clone()).unwrap(),
                );
            }
        }
        set_snapshot_schema(
            snapshot["schema"].as_u64().unwrap() as u32,
            &mut expectations,
        )
        .unwrap();
        for c in std::iter::once(&replay).chain(live.as_ref()) {
            assert_eq!(c.len(), expectations.len() + 2, "{file}");
            for (label, expected) in &expectations {
                let id = c
                    .id(label)
                    .unwrap_or_else(|| panic!("{file}: missing {label}"));
                let multivariate = label == "multi";
                if multivariate {
                    assert_eq!(c.kind(id), Kind::FunctionNVar);
                }
                let sample = |x| {
                    within_budget(|| {
                        if multivariate {
                            c.function_value_xy(id, x, 0.0)
                        } else {
                            c.function_value(id, x)
                        }
                    })
                };
                let (kind, value) = if multivariate {
                    (Kind::Function, Value::Function)
                } else {
                    (c.kind(id), c.value(id))
                };
                compare_sampled(expected, kind, &value, &[], Some(&sample))
                    .unwrap_or_else(|why| panic!("{file}: {label}: {why}"));
            }
        }
        if live.is_none() {
            live = Some(replay);
        }
    }
}

fn within_budget<T>(run: impl FnOnce() -> T) -> T {
    let before = work_done();
    let result = run();
    assert!(work_done() - before <= MAX_EVALUATION_WORK);
    result
}

#[test]
fn files_saved_after_moves_agree_with_what_geogebra_computed_when_saving() {
    let dir = repo_root().join("golden/ggb/saved");
    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "snapshot"))
        // The export oracle compares the style fixtures, including the
        // controls and raster assets outside the generic snapshot schema.
        .filter(|p| {
            let name = p.file_stem().unwrap().to_string_lossy();
            ![
                STYLE_FIXTURES,
                // the same documents after Apply Template
                "saved-template-",
                "saved-element-properties-",
                "saved-element-raster-properties-",
            ]
            .iter()
            .any(|&prefix| name.starts_with(prefix))
        })
        .filter(|p| {
            !EXPRESSION_FIXTURES
                .iter()
                .chain(&REVIEW_FIXTURES)
                .chain(&INLINE_FIXTURES)
                .chain(&[
                    "saved-controls-001",
                    "saved-controls-002",
                    "saved-button-look-001",
                    "saved-button-look-002",
                    // A button and an input box are outside the generic
                    // snapshot schema; the export oracle checks their style.
                    "saved-class-defaults-001",
                    // The style oracle checks the ray and conic defaults.
                    // This snapshot describes a ray by its carrier line.
                    "saved-class-defaults-003",
                    // They hold a ray, a button and an input box too; geo-app-core's
                    // `saved_tag_tests` compares the saved style of each object.
                    "saved-new-look-001",
                    "saved-new-look-002",
                    // Rays, an input box and a list that commands inside it
                    // make are outside this comparison; geo-app's property
                    // window tests compare these fixtures.
                    "saved-property-window-001",
                    "saved-property-window-002",
                    "saved-property-window-003",
                    "saved-property-window-004",
                    // `ChartPixels` recorded their boxes; geo-app compares them.
                    "saved-box-pixels-001",
                    "saved-box-pixels-003",
                    "saved-box-pixels-004",
                    // The export oracle checks linked objects, widget style and rounding.
                    "saved-input-box-001",
                    "saved-input-rounding-001",
                    // The export oracle checks list angle presentation and chart style.
                    "saved-property-review-001",
                    // The widget archive uses control types outside this snapshot schema.
                    "saved-property-review-003",
                    "saved-fill-image-001",
                    "saved-elements-001",
                    // images.rs checks the archive assets and quad snapshots.
                    "saved-images-001",
                    "saved-images-002",
                    "saved-vertex-image-001",
                    "saved-vertex-image-002",
                    "saved-vertex-image-003",
                    // Its values are deliberately stale. The replay test checks the clamped values.
                    "saved-slider-bounds-001",
                    // The loaded self-intersection differs from its live
                    // snapshot; its file-load behaviour is tested separately.
                    "saved-keptvalues-002",
                    "saved-keptvalues-003",
                    // Its numbers are rounded in the file; checked above.
                    "saved-strokes-001",
                    // The arrow presentation witness compares the full
                    // slope field between two reference reloads in export.rs.
                    // The two applications have different sampling grids.
                    "saved-slope-arrows-001",
                ])
                .chain(&TEXT_FIXTURES)
                .chain(&TEXT_EQUATION_FIXTURES)
                .chain(&TEXT_TEMPLATE_FIXTURES)
                .chain(&TEXT_ROUNDING_FIXTURES)
                .chain(&TEXT_DOC_ROUNDING_FIXTURES)
                .chain(std::iter::once(&TEXT_CONIC_STYLE_FIXTURE))
                .any(|id| p.file_stem().unwrap() == *id)
        })
        .collect();
    names.sort();
    assert!(names.len() >= 116, "only {} saved cases", names.len());
    let (mut compared, mut failures) = (0, Vec::new());
    let mut first_moves = 0;
    let mut double_tangents = 0;
    for path in &names {
        let mut snap: Snapshot = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        set_snapshot_schema(snap.schema, &mut snap.objects).unwrap();
        let xml = path.with_extension("xml");
        let input = if xml.is_file() {
            xml
        } else {
            path.with_extension("ggb")
        };
        let bytes = fs::read(&input).unwrap_or_else(|error| panic!("{}: {error}", input.display()));
        let imported = import(&bytes).unwrap();
        if snap.id.starts_with("saved-firstmove-") {
            first_moves += 1;
        }
        if snap.id.starts_with("saved-doubletangent-") {
            // `avoidDoubleTangentPoint` keeps the labelled second output at
            // the tangent point, equal to the first.
            double_tangents += 1;
            let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
            let point = |label| c.value(c.id(label).unwrap());
            assert!(point("P_{2}").is_defined(), "{}", snap.id);
            assert_eq!(point("P_{1}"), point("P_{2}"), "{}", snap.id);
        }
        if !imported.skipped.is_empty() || !imported.mismatched.is_empty() {
            failures.push(format!(
                "{}: skipped {:?}, mismatched {:?}",
                snap.id, imported.skipped, imported.mismatched
            ));
        }
        let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
        for (label, expected) in &snap.objects {
            // The harness records the region `h(x, y) = x + y < 2` as a
            // function of x (`Session.schemaType`); `draw/painting_tests.rs`
            // checks the region the file paints.
            if snap.id == "saved-painting-004" && label == "h" {
                continue;
            }
            let Some(id) = c.id(label) else {
                // An object that is undefined when saved has no label in the file.
                if expected.data.is_some() {
                    failures.push(format!("{}: `{label}` was not imported", snap.id));
                }
                continue;
            };
            let kind = c.kind(id);
            let vertices = if matches!(kind, Kind::Polygon | Kind::PolyLine) {
                c.vertices(id).collect()
            } else {
                Vec::new()
            };
            let agrees = match kind {
                Kind::ImplicitCurve
                | Kind::Conic
                | Kind::Locus
                | Kind::Arc
                | Kind::Sector
                | Kind::Function
                | Kind::FunctionNVar
                | Kind::Text
                | Kind::InputBox
                | Kind::PieChart => compare_construction_object(expected, &c, id),
                Kind::List => compare_list(&c, expected, kind, c.elements(id)),
                _ => compare_object(expected, kind, &c.value(id), &vertices),
            };
            match agrees {
                Ok(_) => compared += 1,
                Err(why) => failures.push(format!(
                    "{}: `{label}` disagrees: {why}; expected {expected:?}, got {:?}",
                    snap.id,
                    c.value(id)
                )),
            }
        }
    }
    assert_eq!(double_tangents, 12);
    assert_eq!(first_moves, 24);
    println!("saved files: {}, objects compared: {compared}", names.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(compared >= 300, "only {compared} objects compared");
}

#[test]
fn older_stroke_vertices_use_the_initial_reader_view() {
    let xml = br#"<geogebra format="5.0">
<euclidianView><coordSystem xZero="215" yZero="315" scale="10" yscale="10"/></euclidianView>
<construction>
<expression label="t" exp="PenStroke[]"/>
<element type="penstroke" label="t"><strokeCoords val="0,0,0.1,0.1,0.2,0.3,1,1"/></element>
<expression label="s" exp="PenStroke[]"/>
<element type="penstroke" label="s"><strokeCoords val="0,0,1,1"/></element>
</construction></geogebra>"#;
    let imported = import(xml).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let c = script::load(&imported.script.join("\n")).unwrap();
    let t = c.stroke(c.id("t").unwrap()).unwrap();
    assert_eq!(t.points.len(), 17);
    let s = c.stroke(c.id("s").unwrap()).unwrap();
    assert_eq!(s.points.len(), 3);
    assert_eq!(
        geo_kernel::algo::stroke::MAX_SAVED_COORDS_BYTES,
        geo_import::xml::MAX_ATTRIBUTE_BYTES
    );
}

#[test]
fn an_undefined_regular_polygon_reloads_its_saved_vertices() {
    let file = br#"<geogebra><construction>
      <element type="point" label="A"><coords x="-6" y="1" z="1"/></element>
      <element type="point" label="B"><coords x="-2" y="2" z="1"/></element>
      <element type="point" label="O"><coords x="3" y="0" z="1"/></element>
      <element type="numeric" label="r"><value val="0.5"/></element>
      <command name="Circle"><input a0="O" a1="r"/><output a0="k"/></command>
      <command name="Line"><input a0="A" a1="B"/><output a0="l"/></command>
      <command name="Intersect"><input a0="l" a1="k" a2="1"/><output a0="X"/></command>
      <element type="point" label="C"><coords x="4" y="-4" z="1"/></element>
      <command name="Polygon"><input a0="X" a1="C" a2="4"/>
        <output a0="p" a1="D" a2="E"/></command>
      <element type="point" label="D">
        <coords x="9.543047208620575" y="3.827811165517703" z="1"/>
      </element>
      <element type="point" label="E">
        <coords x="1.7152360431028701" y="9.37085837413828" z="1"/>
      </element>
      <expression label="dx" exp="x(D)" type="numeric"/>
      <element type="numeric" label="dx"><value val="9.543047208620575"/></element>
    </construction></geogebra>"#;
    let imported = import(file).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let mut c = script::load(&imported.script.join("\n")).unwrap();
    let (p, d, dx, r) = (
        c.id("p").unwrap(),
        c.id("D").unwrap(),
        c.id("dx").unwrap(),
        c.id("r").unwrap(),
    );
    assert_eq!(c.value(p), Value::Undefined);
    assert_eq!(c.value(dx), Value::Number(9.543047208620575));
    c.set_number(r, 6.0).unwrap();
    assert!(c.value(p).is_defined());
    let updated = c.value(d);
    let Value::Point { x, .. } = updated else {
        panic!("the generated vertex was not updated");
    };
    assert_ne!(x, 9.543047208620575);
    c.set_number(r, 0.5).unwrap();
    assert_eq!(c.value(p), Value::Undefined);
    assert_eq!(c.value(d), updated);
}

#[test]
fn a_saved_self_intersection_follows_the_reference_load_order() {
    for name in ["saved-keptvalues-002", "saved-keptvalues-003"] {
        let (_, imported) = fixture(name);
        assert!(
            imported.skipped.is_empty(),
            "{name}: {:?}",
            imported.skipped
        );
        assert!(
            imported.mismatched.is_empty(),
            "{name}: {:?}",
            imported.mismatched
        );
        let c = script::load(&imported.script.join("\n")).unwrap();
        let value = |label| c.value(c.id(label).unwrap());
        assert_eq!(value("P"), Value::Undefined, "{name}");
        assert!(value("X").is_defined(), "{name}");
        assert_eq!(value("Q"), value("X"), "{name}");
    }
}

#[test]
fn saved_free_points_keep_homogeneous_coordinates() {
    let (snapshot, imported) = fixture("saved-projective-001");
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let c = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snapshot, &c, &[]);
    for (label, expected) in [
        (
            "P",
            Value::HomogeneousPoint {
                x: 2.0,
                y: 4.0,
                z: 2.0,
            },
        ),
        (
            "T",
            Value::HomogeneousPoint {
                x: 2.0,
                y: 1.0,
                z: 0.0,
            },
        ),
    ] {
        assert_eq!(c.stored_value(c.id(label).unwrap()), expected);
    }
}

#[test]
fn saved_projective_point_keeps_coordinates_when_cartesian_division_overflows() {
    let (snapshot, imported) = fixture("saved-projectiveoverflow-001");
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let c = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snapshot, &c, &[]);
    assert_eq!(
        c.stored_value(c.id("P").unwrap()),
        Value::HomogeneousPoint {
            x: 1e308,
            y: 0.0,
            z: 1e-6
        },
    );
}

#[test]
fn coordinate_read_after_reloading_an_overflowing_point() {
    let (snapshot, imported) = fixture("saved-projectiveoverflow-002");
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    let c = script::load(&imported.script.join("\n")).unwrap();
    check_review_values(&snapshot, &c, &[]);

    let (_, imported) = fixture("saved-projectiveoverflow-001");
    let mut c = script::load(&imported.script.join("\n")).unwrap();
    script::exec(&mut c, "q = y(P)").unwrap();
    assert_eq!(c.value(c.id("q").unwrap()), Value::Number(0.0));
}

#[test]
fn the_symbolic_mode_of_numbers_and_lists_is_saved_and_read_again() {
    use geo_import::export::{ggb, Definition, Presentation};
    use geo_kernel::kernel::text::ValueTemplate;
    use std::io::Read;

    let mut c = Construction::new();
    let lines = [
        ("a = sqrt(8)", "a"),
        ("b = 1/2 + 1/3", "b"),
        ("e = 9/4", "e"),
        ("l = {1/2, 1/3}", "l"),
    ];
    for (line, _) in lines {
        script::exec_symbolic(&mut c, line).unwrap();
    }
    let id = |c: &Construction, label| c.id(label).unwrap();
    assert!(c.symbolic_mode(id(&c, "a")));
    assert!(c.symbolic_mode(id(&c, "b")));
    assert!(!c.symbolic_mode(id(&c, "e")));
    assert!(c.symbolic_mode(id(&c, "l")));

    let definitions = lines.map(|(line, label)| (line, vec![label.to_owned()]));
    let file = ggb(
        &c,
        definitions
            .iter()
            .map(|(line, outputs)| Definition { line, outputs }),
        &Presentation::default(),
    )
    .unwrap();
    let mut xml = String::new();
    zip::ZipArchive::new(std::io::Cursor::new(&file))
        .unwrap()
        .by_name("geogebra.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let element = |label: &str| {
        let start = xml
            .find(&format!("label=\"{label}\""))
            .unwrap_or_else(|| panic!("no element {label}"));
        let end = start + xml[start..].find("</element>").unwrap();
        &xml[start..end]
    };
    // `GeoNumeric.getStyleXML` writes the flag right after the value
    let a = element("a");
    let value_end = a
        .find("<value")
        .map(|at| at + a[at..].find('\n').unwrap() + 1);
    assert!(
        a[value_end.unwrap()..]
            .trim_start()
            .starts_with("<symbolic val=\"true\"/>"),
        "{a}"
    );
    assert!(element("b").contains("<symbolic val=\"true\"/>"));
    assert!(!element("e").contains("<symbolic"));
    assert!(element("l").contains("<symbolic val=\"true\"/>"));

    let reimported = import(&file).unwrap();
    assert!(reimported.skipped.is_empty(), "{:?}", reimported.skipped);
    let reopened = script::load(&reimported.script.join("\n")).unwrap();
    for (label, symbolic) in [("a", true), ("b", true), ("e", false), ("l", true)] {
        assert_eq!(
            reopened.symbolic_mode(id(&reopened, label)),
            symbolic,
            "{label}"
        );
    }
    // a reopened surd has no cached resolution, as in the reference
    assert_eq!(
        reopened.symbolic_value_string(id(&reopened, "a"), ValueTemplate::Algebra),
        None
    );
    assert_eq!(
        reopened
            .symbolic_value_string(id(&reopened, "b"), ValueTemplate::Algebra)
            .as_deref(),
        Some("5 / 6")
    );
}

/// Files of this program that name no platform list the parts of a clipped
/// line from the last to the first.
#[test]
fn an_older_file_keeps_the_order_of_its_clipped_parts() {
    let body = r#"><construction>
        <command name="Polygon"><input a0="(0, 0)" a1="(6, 0)" a2="(6, 5)" a3="(3, 1)" a4="(0, 5)"/>
        <output a0="q"/></command><element type="polygon" label="q"/>
        <command name="IntersectPath"><input a0="q" a1="y = 2"/><output a0="t_{1}" a1="t_{2}"/></command>
        <element type="segment" label="t_{1}"/><element type="segment" label="t_{2}"/>
        </construction></geogebra>"#;
    for (writer, left) in [("", "t_{2}"), (r#" platform="d""#, "t_{1}")] {
        let xml = format!(r#"<geogebra format="5.0" app="classic"{writer}{body}"#);
        let r = import(xml.as_bytes()).unwrap();
        assert!(r.skipped.is_empty(), "{:?}", r.skipped);
        let c = script::load(&r.script.join("\n")).unwrap();
        for label in ["t_{1}", "t_{2}"] {
            let Value::Segment { x1, x2, .. } = c.value(c.id(label).unwrap()) else {
                panic!("{label} is no segment");
            };
            assert_eq!(x1.min(x2) == 0.0, label == left, "{writer}{label}");
        }
    }
}

/// `MyXMLHandler` reads the ends of a slider with its element: the objects
/// after it already see them, also when the slider is an angle.
#[test]
fn an_angle_slider_has_its_ends_before_its_readers() {
    for ends in [["1", "2"], ["k", "k + 1"]] {
        let xml = format!(
            r#"<geogebra format="5.0"><construction>
            <element type="numeric" label="k"><value val="1"/></element>
            <element type="angle" label="α"><value val="1.5"/>
            <slider min="{}" max="{}" absoluteScreenLocation="false" width="200" x="0" y="0"
            fixed="false" horizontal="true"/></element>
            <command name="Maximize"><input a0="-(α - 1.75)^2" a1="α"/><output a0="m"/></command>
            <element type="numeric" label="m"><value val="1.75"/></element>
            </construction></geogebra>"#,
            ends[0], ends[1]
        );
        let r = import(xml.as_bytes()).unwrap();
        assert!(
            r.skipped.is_empty() && r.notes.is_empty(),
            "{:?} {:?}",
            r.skipped,
            r.notes
        );
        let line = |start: &str| r.script.iter().position(|line| line.starts_with(start));
        let bounds = r.script.iter().position(|line| line.contains("Bounds"));
        assert!(
            bounds.is_some() && bounds < line("m = "),
            "{ends:?} {:#?}",
            r.script
        );
        let c = script::load(&r.script.join("\n")).unwrap();
        let alpha = c.id("α").unwrap();
        assert_eq!(c.slider_interval(alpha), Some((1.0, 2.0)));
    }
}

/// A slope and the heights of a chart keep the variables of the command; a
/// nested command is an object of its own.
#[test]
fn inputs_with_own_variables_hold_nested_commands() {
    let command = |name: &str, inputs: &[&str]| {
        let inputs: String = inputs
            .iter()
            .enumerate()
            .map(|(i, input)| format!(r#" a{i}="{input}""#))
            .collect();
        let xml = format!(
            r#"<geogebra format="5.0" version="5.4.920.0"><construction>
            <expression label="g" exp="g(x) = x^(2)"/><element type="function" label="g"/>
            <command name="{name}"><input{inputs}/><output a0="s"/></command>
            </construction></geogebra>"#
        );
        let read = geo_import::import(xml.as_bytes()).unwrap();
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        geo_kernel::script::load(&read.script.join("\n")).unwrap()
    };
    let last = |slope: &[&str]| {
        let c = command("SolveODE", slope);
        let id = c.id("s").unwrap();
        c.locus(id).unwrap().points.last().unwrap().y
    };
    let rest = ["0", "1", "1", "0.1"];
    let slope = |slope| last(&[&[slope], &rest[..]].concat());
    slope("Element[{x^2, x}, 1]");
    assert!((slope("If[x < 5, x y, 0]") - 0.5f64.exp()).abs() < 1e-3);
    let second = last(&["0", "-y", "x", "0", "1", "1", "2", "0.1"]);
    assert!(second.is_finite());
    for (heights, sum) in [
        ("t^2", 275.0 / 6.0),
        ("Element[{1, 2, 3}, 2]", 10.0),
        ("Derivative[g]", 0.0),
    ] {
        let c = command("BarChart", &["0", "5", heights, "t", "0", "5"]);
        let value = c.value(c.id("s").unwrap());
        assert!(
            matches!(value, geo_kernel::kernel::Value::Number(n) if (n - sum).abs() < 1e-9),
            "{heights}: {value:?}"
        );
    }
}
