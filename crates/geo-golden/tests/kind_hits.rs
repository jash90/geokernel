//! Pointer hits and texts of object kinds against the recordings of the
//! reference (`tools/ggb-harness/cases/kindhits`, `harness.sh kind-hits`).
//!
//! The reference view is 400 x 400 pixels with the origin at its centre and
//! 50 pixels a unit; every fifth pixel was probed with the mouse threshold.
//! A recorded hit must have a hit of the kernel within one probe step, and
//! the other way round, so the stroke widths of the two need not agree to
//! the pixel. The options of a case (its scales, the style of its object, a
//! window with every pixel probed) are described in `KindHits.java`.

use geo_app_core::describe;
use geo_app_core::hit::{self, Reach};
use geo_app_core::interact::ViewTransform;
use geo_app_core::workbench::Workbench;
use geo_kernel::svg::View;
use serde_json::Value;
use std::collections::BTreeSet;

/// Cases whose value text the kernel does not write yet, with why.
const OPEN_TEXTS: &[(&str, &str)] = &[];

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
    let mut wb =
        Workbench::from_script(&lines.join("\n")).unwrap_or_else(|e| panic!("{}: {e}", case["id"]));
    wb.set_scripts_allowed(true);
    let target = case["target"].as_str().unwrap();
    let line_type = case["line_type"].as_i64().map(|code| {
        let index = [0, 10, 15, 20, 30].iter().position(|&ty| ty == code);
        index.unwrap() as f64
    });
    for (command, value) in [
        ("SetLineThickness", case["thickness"].as_f64()),
        ("SetLineStyle", line_type),
        ("SetFilling", case["opacity"].as_f64()),
    ] {
        if let Some(value) = value {
            wb.run_command(&format!("{command}({target}, {value})"))
                .unwrap_or_else(|e| panic!("{}: {command}: {e}", case["id"]));
        }
    }
    wb
}

/// The probed pixels of a case: `[x, y, width, height]` and their distance.
fn probes(recorded: &Value, case: &Value) -> ([i64; 4], i64) {
    if case["window"].is_null() {
        let size = recorded["size"].as_i64().unwrap();
        ([0, 0, size, size], recorded["step"].as_i64().unwrap())
    } else {
        ([0, 1, 2, 3].map(|i| case["window"][i].as_i64().unwrap()), 1)
    }
}

/// The probed pixels a hit covers, from runs of `[y, first x, last x]`.
fn recorded_pixels(hits: &Value, step: i64) -> BTreeSet<(i64, i64)> {
    let mut pixels = BTreeSet::new();
    for run in hits.as_array().unwrap() {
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

fn kernel_pixels(wb: &Workbench, recorded: &Value, case: &Value) -> BTreeSet<(i64, i64)> {
    let c = wb.construction();
    let id = c.id(case["target"].as_str().unwrap()).unwrap();
    if !wb.is_visible(id) {
        return BTreeSet::new();
    }
    let size = recorded["size"].as_f64().unwrap();
    let [x, y] = [0, 1].map(|axis| size / 2.0 / case["scale"][axis].as_f64().unwrap_or(50.0));
    let view = View {
        xmin: -x,
        ymin: -y,
        xmax: x,
        ymax: y,
    };
    let tr = ViewTransform::new(view, size, size);
    let reach = Reach::square(3.0);
    let mut pixels = BTreeSet::new();
    let ([left, top, width, height], step) = probes(recorded, case);
    for y in (top..=top + height).step_by(step as usize) {
        for x in (left..=left + width).step_by(step as usize) {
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
    assert_eq!(recorded["size"], 400);
    assert_eq!(recorded["step"], 5);
    assert_eq!(recorded["threshold"], 3);
}

#[test]
fn the_recording_covers_every_probe_and_edit() {
    let inputs: Value = serde_json::from_str(include_str!(
        "../../../tools/ggb-harness/cases/kindhits/inputs.json"
    ))
    .unwrap();
    let recorded = recorded();
    let probes = inputs["cases"].as_array().unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    assert_eq!(cases.len(), probes.len());
    assert!(cases.len() >= 214);
    let mut ids = BTreeSet::new();
    for (probe, case) in probes.iter().zip(cases) {
        let id = probe["id"].as_str().unwrap();
        assert!(ids.insert(id), "duplicate probe {id}");
        assert_eq!(case["id"], id);
        assert!(
            case["hits"].is_array() && case["missing"] != true,
            "{id}: missing target"
        );
        let fields = [
            "target",
            "script",
            "window",
            "scale",
            "thickness",
            "opacity",
            "line_type",
        ];
        for key in probe.as_object().unwrap().keys() {
            let key = key.as_str();
            assert!(
                matches!(key, "id" | "topic" | "note" | "then") || fields.contains(&key),
                "{id}: untested field {key}"
            );
        }
        for key in fields {
            assert_eq!(case.get(key), probe.get(key), "{id}: {key}");
        }
        let edits = probe.get("then").map(|lines| lines.as_array().unwrap());
        let states = case.get("then").map(|states| states.as_array().unwrap());
        assert_eq!(edits.map(Vec::len), states.map(Vec::len), "{id}: edits");
        if let (Some(lines), Some(states)) = (edits, states) {
            for (line, state) in lines.iter().zip(states) {
                assert_eq!(&state["line"], line, "{id}: edit");
                assert!(
                    state["hits"].is_array() && state["missing"] != true,
                    "{id}: missing hits after {line}"
                );
            }
        }
    }
    // Both the input and the recording can shrink together on regeneration.
    for (key, minimum) in [
        ("window", 91),
        ("scale", 21),
        ("thickness", 65),
        ("opacity", 37),
        ("line_type", 1),
        ("then", 4),
    ] {
        let count = cases.iter().filter(|case| case.get(key).is_some()).count();
        assert!(count >= minimum, "only {count} probes with {key}");
    }
}

#[test]
fn the_kernel_hits_where_the_reference_hits() {
    let recorded = recorded();
    let mut errors = Vec::new();
    for case in recorded["cases"].as_array().unwrap() {
        let mut wb = build(case);
        let mut compare = |wb: &Workbench, hits: &Value, id: &str| {
            let (_, step) = probes(&recorded, case);
            let expected = recorded_pixels(hits, step);
            let actual = kernel_pixels(wb, &recorded, case);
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
        };
        let id = case["id"].as_str().unwrap();
        compare(&wb, &case["hits"], id);
        for state in case["then"].as_array().into_iter().flatten() {
            let line = state["line"].as_str().unwrap();
            wb.run_line(line)
                .unwrap_or_else(|e| panic!("{id}: {line}: {e}"));
            compare(&wb, &state["hits"], &format!("{id} after {line}"));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn objects_the_reference_does_not_show_are_not_hit() {
    let recorded = recorded();
    for case in recorded["cases"].as_array().unwrap() {
        if case["shown"] == true {
            continue;
        }
        let wb = build(case);
        assert!(
            kernel_pixels(&wb, &recorded, case).is_empty(),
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
