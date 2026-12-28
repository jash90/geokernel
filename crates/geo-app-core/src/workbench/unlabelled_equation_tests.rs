//! Equations and comparisons typed without a name.
//!
//! The labels are those GeoGebra gives: `golden/t-pairs/unlabelledequations.jsonl`,
//! recorded with `tools/ggb-harness/cases/make_unlabelledequations.py`.

use super::bare_group_tests::RUNS;
use super::Workbench;
use geo_kernel::Kind;
use serde_json::Value as Json;
use std::collections::BTreeMap;

const RECORDED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../golden/t-pairs/unlabelledequations.jsonl"
);

/// Inputs GeoGebra takes and the kernel refuses: a plane (`z = 3`, phase 2)
/// and forms of "Expression syntax that is not supported" in DIFFERENCES.md.
const REFUSED: [&str; 11] = [
    "z = 3",
    "x = 2 y = 3",
    "{1, 2} = x",
    "x = {y, 2}",
    "y = (y, 2)",
    "y = x + {1, 2}",
    "y = {1, 2} x",
    "euler_gamma = 1",
    "deg = 3",
    "ℯ = 3",
    "= x",
];

/// The recorded steps of every test, in order.
fn recorded() -> BTreeMap<String, Vec<Json>> {
    let mut tests: BTreeMap<String, Vec<Json>> = BTreeMap::new();
    for line in std::fs::read_to_string(RECORDED).unwrap().lines().skip(1) {
        let step: Json = serde_json::from_str(line).unwrap();
        let test = step["test"].as_str().unwrap().to_owned();
        tests.entry(test).or_default().push(step);
    }
    tests
}

fn labels(w: &Workbench) -> Vec<String> {
    let c = w.construction();
    c.ids()
        .map(|id| c.label(id).to_owned())
        .filter(|label| !label.starts_with('\0'))
        .collect()
}

fn is_class(kind: Kind, class: &str) -> bool {
    match class {
        "GeoLine" => kind == Kind::Line,
        "GeoConic" => matches!(kind, Kind::Conic | Kind::Circle),
        "GeoImplicitCurve" => kind == Kind::ImplicitCurve,
        "GeoFunction" => matches!(kind, Kind::Function | Kind::FunctionNVar),
        "GeoFunctionNVar" => kind == Kind::FunctionNVar,
        "GeoNumeric" => kind == Kind::Number,
        "GeoBoolean" => kind == Kind::Boolean,
        "GeoPoint" => kind == Kind::Point,
        "GeoVector" => kind == Kind::Vector,
        "GeoSegment" => kind == Kind::Segment,
        "GeoList" => kind == Kind::List,
        "GeoText" => kind == Kind::Text,
        other => panic!("no kind for {other}"),
    }
}

#[test]
fn an_equation_without_a_label_takes_the_one_geogebra_gives() {
    let mut wrong = Vec::new();
    let mut checked = 0;
    for run in RUNS {
        for (test, steps) in recorded() {
            let mut w = Workbench::default();
            for step in steps {
                let input = step["input"].as_str().unwrap();
                let before = labels(&w);
                let result = run(&mut w, input);
                let made = step["outputs"].as_array().unwrap();
                if made.is_empty() || REFUSED.contains(&input) {
                    if result.is_ok() {
                        wrong.push(format!("{test}: `{input}` was taken: {:?}", labels(&w)));
                    } else if labels(&w) != before {
                        wrong.push(format!("{test}: `{input}` left {:?}", labels(&w)));
                    }
                    continue;
                }
                if let Err(error) = result {
                    wrong.push(format!("{test}: `{input}`: {error}"));
                    continue;
                }
                for output in made {
                    // an undefined intersection has no label
                    let Some(label) = output["label"].as_str() else {
                        continue;
                    };
                    let class = output["class"].as_str().unwrap();
                    let c = w.construction();
                    match c.id(label).map(|id| c.kind(id)) {
                        Some(kind) if is_class(kind, class) => checked += 1,
                        other => wrong.push(format!(
                            "{test}: `{input}`: `{label}` is {other:?}, not a {class}: {:?}",
                            labels(&w)
                        )),
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(checked > 200, "{checked}");
}

#[test]
fn an_unlabelled_equation_is_one_undo_step_and_survives_reload() {
    for (input, label, kind) in [
        ("y=x^2", "f", Kind::Conic),
        ("y = sin(x)", "f", Kind::Function),
        ("x^2+y^2=9", "eq1", Kind::Conic),
        ("x = 5", "eq1", Kind::Line),
        ("x == 5", "a", Kind::Function),
        ("y <= x^2", "a", Kind::FunctionNVar),
        ("x = (1, 2)", "u", Kind::Vector),
        ("y = {1, 2}", "l1", Kind::List),
    ] {
        let mut w = Workbench::default();
        w.run_input_line(input).unwrap();
        assert_eq!(labels(&w), [label], "{input}");
        let c = w.construction();
        assert_eq!(c.kind(c.id(label).unwrap()), kind, "{input}");
        assert_eq!(w.undo_depth(), (1, 0), "{input}");
        w.undo();
        assert!(labels(&w).is_empty(), "{input}");
        w.redo();
        assert_eq!(labels(&w), [label], "{input}");

        let mut restored = Workbench::default();
        let skipped = restored.restore_text(&w.snapshot_text()).unwrap();
        assert!(skipped.is_empty(), "{input}: {skipped:?}");
        assert_eq!(labels(&restored), [label], "{input}");
        assert_eq!(restored.rows()[0].head, w.rows()[0].head, "{input}");
        assert_eq!(restored.rows()[0].value, w.rows()[0].value, "{input}");
    }
}

#[test]
fn a_named_definition_is_no_unlabelled_equation() {
    let mut w = Workbench::default();
    for line in [
        "a = 2",
        "b := 3",
        "a = 4",
        "g(x) = x^2",
        "h: y = a x",
        "c: x^2 + y^2 = a",
        "d: x <= 3",
        "k = x <= 3",
        "A1 = 7",
        "t = \"x = y\"",
        "\"x = y\"",
    ] {
        w.run_line(line).unwrap_or_else(|e| panic!("`{line}`: {e}"));
    }
    assert_eq!(
        labels(&w),
        ["a", "b", "g", "h", "c", "d", "k", "A1", "t", "text1"]
    );
    let c = w.construction();
    assert_eq!(c.kind(c.id("h").unwrap()), Kind::Line);
    assert_eq!(c.kind(c.id("c").unwrap()), Kind::Conic);
}
