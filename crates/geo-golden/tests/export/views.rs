//! A document with two graphics views in the reference and here.

use super::{archive, Scratch};
use geo_app_core::views::ViewId;
use geo_app_core::workbench::Workbench;
use geo_golden::compare::numbers_agree;
use geo_golden::repo_root;
use geo_kernel::Value as Kernel;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const FILE: &str = include_str!("two_views.xml");

/// What is run in the file, here and in the reference.
const LINES: [&str; 34] = [
    "A = (1, 1)",
    "SetActiveView(2)",
    "B = (2, 1)",
    "SetVisibleInView(Q, 2, true)",
    "SetVisibleInView(B, 1, true)",
    "SetVisibleInView(B, 2, false)",
    "SetVisibleInView(R, 1, false)",
    "c_{21} = Corner(2, 1)",
    "c_{23} = Corner(2, 3)",
    "c_{25} = Corner(2, 5)",
    "c_{26} = Corner(2, 6)",
    "c_{11} = Corner(1, 1)",
    "c_{3} = Corner(3)",
    "k = x(Corner(2, 3))",
    "d = AxisStepX()",
    "ZoomIn(-3, -2, 5, 4)",
    "C = Midpoint(P, Q)",
    "d_{3} = AxisStepY()",
    "SetActiveView(1)",
    "CenterView((1, 2))",
    "D = (3, 3)",
    "ZoomIn(2)",
    "d_{2} = AxisStepX()",
    "ShowAxes(2, false)",
    "ShowGrid(2, true)",
    "E = (4, 4)",
    "F = (4, 5)",
    "SetVisibleInView(E, 2, true)",
    "SetVisibleInView(F, 2, false)",
    "G = AttachCopyToView(A, 2)",
    "H = AttachCopyToView(A, 1)",
    "SetActiveView(2)",
    "I = AttachCopyToView(A, 1)",
    "ZoomIn(2)",
];

/// Tells the kernel the windows of the views, as a window of the
/// application does.
fn show(wb: &mut Workbench) {
    let active = wb.active_view();
    for view in ViewId::ALL {
        wb.turn_to(view);
        wb.set_view_size(800.0, 600.0);
        let camera = wb.current_view();
        let t = camera.transform(800.0, 600.0);
        match view {
            ViewId::First => wb.set_view(t),
            ViewId::Second => wb.publish_views(Some(t)),
        }
    }
    wb.turn_to(active);
}

fn opened() -> Workbench {
    let mut wb = Workbench::default();
    wb.load_for_export(&archive(FILE.as_bytes(), None), "two")
        .unwrap();
    wb.set_scripts_allowed(true);
    show(&mut wb);
    wb
}

fn edited() -> Workbench {
    let mut wb = opened();
    for line in LINES {
        let done = match line.contains(" = ") {
            true => wb.run_line(line),
            false => wb.run_command(line),
        };
        done.unwrap_or_else(|e| panic!("{line}: {e}"));
        show(&mut wb);
    }
    wb
}

/// The objects as the snapshot of the reference has them.
fn objects(wb: &Workbench) -> BTreeMap<String, (Vec<f64>, [bool; 2])> {
    let c = wb.construction();
    c.ids()
        .filter(|&id| !c.label(id).starts_with('\0'))
        .map(|id| {
            let numbers = match c.value(id) {
                Kernel::Point { x, y } => vec![x, y],
                Kernel::Number(n) => vec![n],
                _ => vec![],
            };
            let views = ViewId::ALL.map(|view| wb.in_view(id, view));
            (c.label(id).to_owned(), (numbers, views))
        })
        .collect()
}

fn reference(files: &[(&str, Vec<u8>, Option<String>)]) -> Vec<Value> {
    let scratch = Scratch::new("two-views");
    for (name, bytes, lines) in files {
        fs::write(scratch.0.join(format!("{name}.ggb")), bytes).unwrap();
        if let Some(lines) = lines {
            fs::write(scratch.0.join(format!("{name}.txt")), lines).unwrap();
        }
    }
    let root = repo_root();
    let (script, path) = if std::env::var_os("GEOKERNEL_EXPORT_CONTAINER").is_some() {
        (
            "linux-x86_64.sh",
            PathBuf::from("/geokernel").join(scratch.0.strip_prefix(&root).unwrap()),
        )
    } else {
        ("harness.sh", scratch.0.clone())
    };
    let result = Command::new(root.join("tools/ggb-harness").join(script))
        .arg("two-views")
        .arg(path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    files
        .iter()
        .map(|(name, ..)| {
            let path = scratch.0.join(format!("{name}.ggb.snapshot"));
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
        })
        .collect()
}

fn numbers(value: &Value) -> Vec<f64> {
    let list = value.as_array().unwrap();
    list.iter()
        .map(|n| n.as_f64().unwrap_or(f64::NAN))
        .collect()
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&a, &b)| numbers_agree(a, b))
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn density_plot_members_follow_the_view_that_draws_them() {
    let lines = [
        "SetActiveView(2)",
        "m = 1.15",
        "dots = DotPlot({1, m}, true)",
        "D_1 = Element(dots, 2)",
        "ZoomIn(4)",
        "D_2 = Element(dots, 2)",
        "SetValue(m, 1.05)",
        "D_3 = Element(dots, 2)",
        "SetVisibleInView(dots, 1, true)",
        "SetActiveView(1)",
        "ZoomIn(4)",
        "D_4 = Element(dots, 2)",
    ];
    let mut wb = opened();
    for line in lines {
        let result = if line.contains(" = ") {
            wb.run_line(line)
        } else {
            wb.run_command(line)
        };
        result.unwrap_or_else(|e| panic!("{line}: {e}"));
        show(&mut wb);
    }
    let snapshots = reference(&[(
        "density",
        archive(FILE.as_bytes(), None),
        Some(lines.join("\n")),
    )]);
    let current = objects(&wb);
    for label in ["D_1", "D_2", "D_3", "D_4"] {
        let expected = numbers(&snapshots[0]["objects"][label]["numbers"]);
        let (actual, _) = &current[label];
        assert!(
            same(actual, &expected),
            "{label}: {actual:?}, expected {expected:?}"
        );
    }
}

/// The panes, the bars and the panels of a layout that are shown, without the sizes
/// measured when it is saved.
fn layout(snapshot: &Value) -> Vec<String> {
    snapshot["layout"]
        .as_str()
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|line| {
            ["<pane ", "<toolbar ", "<input ", "<dockBar "]
                .iter()
                .any(|start| line.starts_with(start))
                || line.contains("visible=\"true\"")
        })
        .map(|line| match line.split_once(" size=\"") {
            Some((start, rest)) => format!("{start}{}", &rest[rest.find('"').unwrap() + 1..]),
            None => line.to_owned(),
        })
        .collect()
}

/// The reference opens what we save as it has the file itself, and both
/// programs make the same of the same commands.
#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn two_views_are_the_same_in_the_reference() {
    let (opened, edited) = (opened(), edited());
    let source = archive(FILE.as_bytes(), None);
    let lines = Some(LINES.join("\n"));
    let snapshots = reference(&[
        ("source", source.clone(), None),
        ("saved", opened.export_ggb(None).unwrap(), None),
        ("source-edited", source, lines),
        ("saved-edited", edited.export_ggb(None).unwrap(), None),
    ]);
    for (here, there) in [(&opened, &snapshots[0]), (&edited, &snapshots[2])] {
        let expected = there["objects"].as_object().unwrap();
        let objects = objects(here);
        assert_eq!(
            objects.keys().collect::<Vec<_>>(),
            expected
                .keys()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        );
        for (label, (values, views)) in objects {
            let expected = &expected[&label];
            assert!(
                same(&values, &numbers(&expected["numbers"])),
                "{label}: {values:?}, {}",
                expected["numbers"]
            );
            assert_eq!(json!(views), expected["views"], "{label}");
        }
    }
    for (source, saved) in [(0, 1), (2, 3)] {
        let (source, saved) = (&snapshots[source], &snapshots[saved]);
        for (label, object) in source["objects"].as_object().unwrap() {
            let again = &saved["objects"][label];
            assert!(
                same(&numbers(&object["numbers"]), &numbers(&again["numbers"])),
                "{label}: {object} {again}"
            );
            assert_eq!(object["views"], again["views"], "{label}");
        }
        for (view, again) in source["views"]
            .as_array()
            .unwrap()
            .iter()
            .zip(saved["views"].as_array().unwrap())
        {
            assert!(
                same(&numbers(&view["window"]), &numbers(&again["window"])),
                "{view} {again}"
            );
            assert_eq!(view["axes"], again["axes"], "{view} {again}");
            assert_eq!(view["grid"], again["grid"], "{view} {again}");
        }
        assert_eq!(layout(source), layout(saved));
    }
}

/// A document of one view has no second one when it is saved.
#[test]
fn one_view_stays_one_view() {
    let mut wb = Workbench::from_script("A = (1, 1)").unwrap();
    wb.run_line("B = (2, 2)").unwrap();
    let saved = wb.export_ggb(None).unwrap();
    let imported = geo_import::import(&saved).unwrap();
    assert!(imported.second_view.is_none());
    assert!(!wb.shows_view(ViewId::Second));
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn stacked_dot_coordinates_match_the_reference_in_both_views() {
    let cases = [1, 2].map(|view| {
        let lines = format!(
            "SetActiveView({view})\ndots = DotPlot({{1, 1.15}}, true)\nD = Element(dots, 2)"
        );
        let mut wb = opened();
        for (i, line) in lines.lines().enumerate() {
            if i == 0 {
                wb.run_command(line).unwrap();
            } else {
                wb.run_line(line).unwrap();
            }
            show(&mut wb);
        }
        let (values, views) = objects(&wb).remove("D").unwrap();
        (lines, values, views)
    });
    let files = ["first-dots", "second-dots"].map(|name| {
        let index = usize::from(name == "second-dots");
        (
            name,
            archive(FILE.as_bytes(), None),
            Some(cases[index].0.clone()),
        )
    });
    for ((_, actual, views), expected) in cases.into_iter().zip(reference(&files)) {
        let expected = &expected["objects"]["D"];
        assert!(
            same(&actual, &numbers(&expected["numbers"])),
            "{actual:?}, {expected}"
        );
        assert_eq!(json!(views), expected["views"]);
    }
}
