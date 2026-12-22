//! Pointer hits and texts of object kinds against the recordings of the
//! reference (`tools/ggb-harness/cases/kindhits`, `harness.sh kind-hits`).
//!
//! The reference view is 400 x 400 pixels with the origin at its centre and
//! 50 pixels a unit; every fifth pixel was probed with the mouse threshold.
//! A recorded hit must have a hit of the kernel within one probe step, and
//! the other way round, so the stroke widths of the two need not agree to
//! the pixel.

use geo_app_core::describe;
use geo_app_core::hit::{self, Reach};
use geo_app_core::interact::ViewTransform;
use geo_app_core::workbench::Workbench;
use geo_kernel::svg::View;
use serde_json::Value;
use std::collections::BTreeSet;

/// Cases whose value text the kernel does not write yet, with why.
const OPEN_TEXTS: &[(&str, &str)] = &[];

/// Cases whose value text is not compared, with why.
const UNCOMPARED_TEXTS: &[(&str, &str)] = &[(
    "kindhits-curve-012",
    "a rotation by 90° prints the factor cos(π / 2), of the order 1e-17, as 0; \
     its last bit is the platform's",
)];

fn recorded() -> Value {
    serde_json::from_str(include_str!("fixtures/kind_hits.json")).unwrap()
}

/// Lines of the recording that the kernel's script writes another way.
const SCRIPT_FORMS: &[(&str, &str)] = &[
    ("b = Checkbox()", "b = $checkBox(true, _)"),
    // The image of one curve is the element of the image of its list, as
    // `AlgoTransformation` maps it.
    ("a = Translate(c, u)", "a = Element(Translate({c}, u), 1)"),
    (
        "a = Translate(c, Vector((-1, 2)))",
        "a = Element(Translate({c}, Vector((-1, 2))), 1)",
    ),
    (
        "a = Translate(c, Vector((1, 1)))",
        "a = Element(Translate({c}, Vector((1, 1))), 1)",
    ),
    (
        "a = Reflect(c, (1, -1))",
        "a = Element(Reflect({c}, (1, -1)), 1)",
    ),
    ("a = Rotate(c, 90°)", "a = Element(Rotate({c}, 90°), 1)"),
    // The list form takes no axis; the line through (0, 0) and (1, 0) has
    // the coefficients (0, 1, 0) of the x-axis.
    (
        "a = Reflect(c, xAxis)",
        "m = Line((0, 0), (1, 0))\na = Element(Reflect({c}, m), 1)",
    ),
];

fn build(case: &Value) -> Workbench {
    let lines: Vec<_> = case["script"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            let line = line.as_str().unwrap();
            SCRIPT_FORMS
                .iter()
                .find(|(reference, _)| *reference == line)
                .map_or(line, |(_, kernel)| kernel)
        })
        .collect();
    Workbench::from_script(&lines.join("\n")).unwrap_or_else(|e| panic!("{}: {e}", case["id"]))
}

/// The probed pixels a hit covers, from runs of `[y, first x, last x]`.
fn recorded_pixels(case: &Value, step: i64) -> BTreeSet<(i64, i64)> {
    let mut pixels = BTreeSet::new();
    for run in case["hits"].as_array().unwrap() {
        let run: Vec<i64> = run
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        let mut x = run[1];
        while x <= run[2] {
            pixels.insert((x, run[0]));
            x += step;
        }
    }
    pixels
}

fn kernel_pixels(wb: &Workbench, label: &str, size: i64, step: i64) -> BTreeSet<(i64, i64)> {
    let c = wb.construction();
    let id = c.id(label).unwrap();
    if !wb.is_visible(id) {
        return BTreeSet::new();
    }
    let half = size as f64 / 100.0;
    let view = View {
        xmin: -half,
        ymin: -half,
        xmax: half,
        ymax: half,
    };
    let tr = ViewTransform::new(view, size as f64, size as f64);
    let reach = Reach::square(3.0);
    let mut pixels = BTreeSet::new();
    for y in (0..=size).step_by(step as usize) {
        for x in (0..=size).step_by(step as usize) {
            if hit::hit(c, id, &tr, (x as f64, y as f64), 3.0, &reach).is_some() {
                pixels.insert((x, y));
            }
        }
    }
    pixels
}

/// The pixels of `a` with no pixel of `b` within one step.
fn unmatched(a: &BTreeSet<(i64, i64)>, b: &BTreeSet<(i64, i64)>, step: i64) -> Vec<(i64, i64)> {
    a.iter()
        .copied()
        .filter(|&(x, y)| {
            !(-1..=1).any(|i| (-1..=1).any(|j| b.contains(&(x + i * step, y + j * step))))
        })
        .collect()
}

#[test]
fn the_recording_is_of_the_pinned_reference() {
    let recorded = recorded();
    assert_eq!(
        recorded["geogebra"],
        "112919f2d450ec7430a5cd3b65dba226fdc43b74"
    );
    assert!(recorded["cases"].as_array().unwrap().len() >= 30);
}

#[test]
fn the_kernel_hits_where_the_reference_hits() {
    let recorded = recorded();
    let size = recorded["size"].as_i64().unwrap();
    let step = recorded["step"].as_i64().unwrap();
    let mut errors = Vec::new();
    for case in recorded["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let wb = build(case);
        let label = case["target"].as_str().unwrap();
        let expected = recorded_pixels(case, step);
        let actual = kernel_pixels(&wb, label, size, step);
        let missed = unmatched(&expected, &actual, step);
        let extra = unmatched(&actual, &expected, step);
        if !missed.is_empty() || !extra.is_empty() {
            errors.push(format!(
                "{id}: {} of {} recorded hits missed (first {:?}), {} of {} kernel hits not recorded (first {:?})",
                missed.len(),
                expected.len(),
                missed.first(),
                extra.len(),
                actual.len(),
                extra.first()
            ));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn objects_the_reference_does_not_show_are_not_hit() {
    let recorded = recorded();
    let size = recorded["size"].as_i64().unwrap();
    let step = recorded["step"].as_i64().unwrap();
    for case in recorded["cases"].as_array().unwrap() {
        if case["shown"] == true {
            continue;
        }
        let wb = build(case);
        let label = case["target"].as_str().unwrap();
        assert!(
            kernel_pixels(&wb, label, size, step).is_empty(),
            "{}",
            case["id"]
        );
    }
}

#[test]
fn value_texts_of_curves_and_booleans_are_those_of_the_reference() {
    let recorded = recorded();
    let mut errors = Vec::new();
    for case in recorded["cases"].as_array().unwrap() {
        if !matches!(case["class"].as_str(), Some("CURVE_CARTESIAN" | "BOOLEAN")) {
            continue;
        }
        if UNCOMPARED_TEXTS.iter().any(|(id, _)| case["id"] == *id) {
            continue;
        }
        let wb = build(case);
        let c = wb.construction();
        let id = c.id(case["target"].as_str().unwrap()).unwrap();
        let text = describe::object_text(c, id);
        let open = OPEN_TEXTS.iter().any(|(open, _)| case["id"] == *open);
        if open {
            assert_ne!(
                text,
                case["value"].as_str().unwrap(),
                "{} agrees now",
                case["id"]
            );
        } else if text != case["value"].as_str().unwrap() {
            errors.push(format!(
                "{}: `{text}`, the reference `{}`",
                case["id"].as_str().unwrap(),
                case["value"].as_str().unwrap()
            ));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
