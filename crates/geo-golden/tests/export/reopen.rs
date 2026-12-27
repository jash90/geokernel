//! Every golden script, saved and opened again.

use super::*;
use geo_golden::model::expected_from_json_in;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// The objects that are lost, one sorted line per script: `<case>: <labels>`.
const LOSSES: &str = include_str!("reopen_losses.txt");

/// Why the scripts of a group still lose objects.
const REASONS: [(&str, &str); 4] = [
    (
        "geomextras-rigidpolygon-",
        "the file has the points and the sides of a copied polygon, the kernel makes one object",
    ),
    (
        "geomforms-rigidpolygon-",
        "the same copy of a polygon",
    ),
    (
        "georestclip-longpath-001",
        "a path of 100,000 points is over the limit of the import",
    ),
    (
        "keptvalues-pointgrowth-002",
        "`ConstructionStep` counts one more after opening, in the reference too, where a second point \
         then takes the name `A` again; here it is `B`",
    ),
];

/// What the document of `script` loses when it is saved and opened again, and
/// the first reason. `None` for a script that the port does not run.
fn losses(
    name: &str,
    script: &str,
    read: Option<&BTreeMap<&str, &Expected>>,
) -> Option<(String, String)> {
    let wb = Workbench::from_script(script).ok()?;
    let bytes = match wb.export_ggb(None) {
        Ok(bytes) => bytes,
        Err(why) => return Some(("(not saved)".into(), why.to_string())),
    };
    let mut again = Workbench::default();
    if again.load_bytes(&bytes, name).is_err() {
        let why = geo_import::import(&bytes).err().map(|e| e.to_string());
        return Some(("(not opened)".into(), why.unwrap_or_default()));
    }
    let (before, after) = (wb.construction(), again.construction());
    let (mut old, new) = (labelled(before), labelled(after));
    // The reference shows a relation in a dialog; its file has none.
    old.retain(|_, id| before.relation_reports(*id).is_none());
    let mut lost: Vec<String> = Vec::new();
    for (label, &id) in &old {
        match new.get(label).map(|&id| after.kind(id)) {
            None => lost.push((*label).into()),
            Some(kind) if kind != before.kind(id) => {
                lost.push(format!("{label} ({} -> {kind})", before.kind(id)))
            }
            Some(_) => {}
        }
    }
    // A reference reload can name a previously hidden contact.
    // Still require every original label, and check any new ones in
    // both directions against the reference for this exact script.
    for (&label, &id) in new.iter().filter(|(label, _)| !old.contains_key(**label)) {
        if !read.is_some_and(|snap| {
            snap.get(label)
                .is_some_and(|obj| compare_construction_object(obj, after, id).is_ok())
        }) {
            lost.push(format!("+{label}"));
        }
    }
    if let Some(read) = read {
        for label in read.keys() {
            if old.contains_key(*label) || !new.contains_key(*label) {
                lost.push(format!("-{label}"));
            }
        }
    }
    let skipped = geo_import::import(&bytes).ok()?.skipped;
    let why = skipped
        .first()
        .map(|s| format!("{}: {}", s.label, s.reason));
    Some((lost.join(" "), why.unwrap_or_default()))
}

/// A loss that is not listed fails, and so does a listed one that is cured.
#[test]
fn golden_scripts_keep_their_objects_when_saved_and_opened_again() {
    let cases = load_all(&repo_root()).unwrap();
    let contacts: BTreeMap<_, _> = cases
        .iter()
        .filter(|c| {
            c.steps.get(1) == Some(&Step::ReloadGgb)
                && c.script.iter().any(|line| line.contains("= Tangent("))
        })
        .map(|c| {
            let added = c.snapshots[1]
                .iter()
                .filter(|(label, _)| !c.snapshots[0].contains_key(*label))
                .map(|(label, object)| (label.as_str(), object))
                .collect::<BTreeMap<_, _>>();
            (&c.script, added)
        })
        .collect();
    let next = AtomicUsize::new(0);
    let found = Mutex::new(BTreeMap::new());
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(6));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(case) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let run = || {
                        losses(
                            &case.id,
                            &case.script.join("\n"),
                            contacts.get(&case.script),
                        )
                    };
                    let lost = if case.id.contains("-nocas-") {
                        geo_kernel::expr::without_cas(run)
                    } else {
                        run()
                    };
                    if let Some((lost, why)) = lost.filter(|(lost, _)| !lost.is_empty()) {
                        let line = format!("{}: {lost}", case.id);
                        found.lock().unwrap().insert(line, why);
                    }
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    let listed: BTreeSet<&str> = LOSSES.lines().collect();
    let mut difference: Vec<String> = found
        .iter()
        .filter(|(line, _)| !listed.contains(line.as_str()))
        .map(|(line, why)| format!("+ {line}\n  {}", why.escape_debug()))
        .collect();
    let cured = listed.iter().filter(|line| !found.contains_key(**line));
    difference.extend(cured.map(|line| format!("- {line}")));
    assert!(difference.is_empty(), "{}", difference.join("\n"));
    assert!(LOSSES.lines().is_sorted());
    let explains = |line: &str, (group, _): &(&str, &str)| line.starts_with(group);
    for line in LOSSES.lines() {
        assert!(
            REASONS.iter().any(|reason| explains(line, reason)),
            "{line}"
        );
    }
    for reason in &REASONS {
        let (group, why) = reason;
        assert!(
            LOSSES.lines().any(|line| explains(line, reason)),
            "{group}: {why}"
        );
    }
}

/// The document of a case of `saved.json`: its lines and steps on the port.
pub(super) fn saved_case(case: &Value) -> Workbench {
    let name = case["id"].as_str().unwrap();
    let mut wb = Workbench::default();
    let line = |wb: &mut Workbench, line: &Value| {
        // A line of a script holds a break as an escape.
        let line = line.as_str().unwrap().replace('\n', r"\u{a}");
        wb.run_line(&line)
            .unwrap_or_else(|e| panic!("{name}: `{line}`: {e}"));
    };
    for input in case["script"].as_array().unwrap() {
        line(&mut wb, input);
    }
    for step in case["steps"].as_array().unwrap() {
        let label = step["label"].as_str().unwrap_or_default();
        let id = wb.construction().id(label);
        let number = |key: &str| step[key].as_f64().unwrap();
        match step["action"].as_str().unwrap() {
            "reopen" => wb = reopened(name, &wb),
            "run" => line(&mut wb, &step["input"]),
            "rename" => wb
                .rename_object(label, step["name"].as_str().unwrap())
                .unwrap(),
            "move" => {
                wb.move_point(id.unwrap(), number("x"), number("y"));
            }
            "set_number" => assert!(wb.set_number(id.unwrap(), number("value"))),
            other => panic!("{name}: unexpected step {other}"),
        }
    }
    wb
}

pub(super) fn reopened(name: &str, wb: &Workbench) -> Workbench {
    reopened_in(name, wb, None)
}

/// The document saved with a graphics view and opened again.
pub(super) fn reopened_in(name: &str, wb: &Workbench, view: Option<FileView>) -> Workbench {
    let bytes = wb.export_ggb(view).unwrap();
    let read = geo_import::import(&bytes).unwrap();
    assert!(read.skipped.is_empty(), "{name}: {:?}", read.skipped);
    // GeoGebra too loses the slow plot of a line without a name in its file.
    assert!(
        read.mismatched.is_empty() || name == "saved-reopen-013",
        "{name}: {:?}",
        read.mismatched
    );
    let mut again = Workbench::default();
    again.load_bytes(&bytes, name).unwrap();
    again
}

/// Cases in which GeoGebra names the second point of an intersection or the
/// second part of a clipped line when it appears later.
const LATE_NAMES: [(&str, &str); 10] = [
    ("saved-openfiles-011", "C"),
    ("saved-openfiles-012", "C"),
    ("saved-reopen-010", "C"),
    ("saved-reopen-010", "E"),
    ("saved-reopen-024", "t_{2}"),
    ("saved-reopen-024", "u_{2}"),
    ("saved-reopen-025", "t_{2}"),
    ("saved-reopen-025", "u_{2}"),
    ("saved-reopen-026", "t_{2}"),
    ("saved-reopen-026", "u_{2}"),
];

/// Whether the port reaches the state of the case by the same steps: it drags
/// no conic that an equation defines, undefines only points by a script and
/// reads two typed backslashes as one.
fn runs_on_the_port(case: &Value) -> bool {
    let mut lines = case["script"].as_array().unwrap().iter();
    lines.all(|line| !line.as_str().unwrap().contains(r"\\"))
        && case["steps"].as_array().unwrap().iter().all(|step| {
            step["action"] != "translate"
                && !step["input"]
                    .as_str()
                    .is_some_and(|line| line.starts_with("SetValue(") && line.ends_with(", ?)"))
        })
}

/// The port's own documents of the `openfiles` and `reopen` cases, and the files that
/// GeoGebra saved, have the objects that GeoGebra has in the same state, also
/// when they are saved and opened again.
#[test]
fn opened_documents_match_the_recorded_ones() {
    let root = repo_root();
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
    let cases: Value = serde_json::from_str(&read("tools/ggb-harness/saved/saved.json")).unwrap();
    let mut failures = Vec::new();
    let mut compared = 0;
    for case in cases["cases"].as_array().unwrap() {
        let name = case["id"].as_str().unwrap();
        if !name.starts_with("saved-openfiles-") && !name.starts_with("saved-reopen-") {
            continue;
        }
        let snapshot: Value =
            serde_json::from_str(&read(&format!("golden/ggb/saved/{name}.snapshot"))).unwrap();
        let schema = snapshot["schema"].as_u64().unwrap() as u32;
        let recorded = read(&format!("golden/ggb/saved/{name}.xml"));
        let mut file = Workbench::default();
        file.load_bytes(recorded.as_bytes(), name).unwrap();
        let mut states = vec![("file saved again", reopened(name, &file)), ("file", file)];
        if runs_on_the_port(case) {
            let live = saved_case(case);
            states.push(("opened", reopened(name, &live)));
            states.push(("live", live));
        }
        for (state, wb) in &states {
            let c = wb.construction();
            for (label, expected) in snapshot["objects"].as_object().unwrap() {
                let expected = expected_from_json_in(expected, schema).unwrap();
                // The name of an output that appears later is not given yet.
                if c.id(label).is_none() && LATE_NAMES.contains(&(name, label.as_str())) {
                    continue;
                }
                compared += 1;
                let result = match c.id(label) {
                    Some(id) => compare_construction_object(&expected, c, id),
                    None => Err("the object is missing".into()),
                };
                if let Err(why) = result {
                    failures.push(format!("{name} ({state}) {label}: {why}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(compared > 0);
}

/// 48c: a point that the file has without a value stays a free point: a
/// script gives it one, and it can be dragged and undone.
#[test]
fn an_undefined_point_of_a_file_takes_a_value() {
    let root = repo_root();
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
    let file = read("golden/ggb/saved/saved-openfiles-018.xml");
    let snapshot: Value =
        serde_json::from_str(&read("golden/ggb/saved/saved-openfiles-019.snapshot")).unwrap();
    let matches = |wb: &Workbench| {
        let schema = snapshot["schema"].as_u64().unwrap() as u32;
        let c = wb.construction();
        ["A", "M", "t"].iter().all(|label| {
            let expected = expected_from_json_in(&snapshot["objects"][label], schema).unwrap();
            compare_construction_object(&expected, c, c.id(label).unwrap()).is_ok()
        })
    };
    let defined = |wb: &Workbench| {
        let c = wb.construction();
        c.value(c.id("A").unwrap()).is_defined()
    };
    let mut wb = Workbench::default();
    wb.load_bytes(file.as_bytes(), "undefined").unwrap();
    assert!(!defined(&wb) && !defined(&reopened("undefined", &wb)));
    wb.run_line("SetValue(A, (5, 4))").unwrap();
    assert!(defined(&wb));
    let a = wb.construction().id("A").unwrap();
    wb.move_point(a, 7.0, 2.0);
    assert!(matches(&wb) && matches(&reopened("moved", &wb)));
    wb.undo();
    wb.undo();
    assert!(!defined(&wb));
    wb.redo();
    wb.redo();
    assert!(matches(&wb));
    wb.rename_object("A", "Q").unwrap();
    let again = reopened("renamed", &wb);
    let c = again.construction();
    assert!(c.value(c.id("Q").unwrap()).is_defined());
}

/// 48c: a vector and a cell are saved with their definition. They stay
/// undefined and free in each file, until a script gives them a value.
#[test]
fn undefined_vectors_and_cells_of_a_file_take_a_value() {
    let file = r#"<geogebra format="5.0"><construction>
        <element type="vector" label="v"><coords x="NaN" y="NaN" z="NaN"/></element>
        <element type="point" label="A1"><coords x="NaN" y="NaN" z="NaN"/></element>
        <expression label="w" exp="2 * v" type="vector"/><element type="vector" label="w"/>
        <expression label="M" exp="A1 + (1, 1)" type="point"/><element type="point" label="M"/>
        </construction></geogebra>"#;
    let values = |wb: &Workbench| {
        let c = wb.construction();
        ["v", "A1", "w", "M"].map(|label| c.value(c.id(label).unwrap()))
    };
    let mut wb = Workbench::default();
    wb.load_bytes(file.as_bytes(), "undefined").unwrap();
    for _ in 0..2 {
        wb = reopened("undefined", &wb);
        assert!(values(&wb).iter().all(|value| !value.is_defined()));
    }
    wb.run_line("SetValue(v, (3, 1))").unwrap();
    wb.run_line("SetValue(A1, (5, 4))").unwrap();
    let set = values(&wb);
    assert!(set.iter().all(|value| value.is_defined()), "{set:?}");
    assert_eq!(values(&reopened("set", &wb)), set);
    wb.undo();
    wb.undo();
    assert!(values(&wb).iter().all(|value| !value.is_defined()));
    wb.redo();
    wb.redo();
    assert_eq!(values(&wb), set);
}

/// A dragged conic has no definition: it shows the equation of its
/// coefficients (`GeoConicND.toValueString`), also after the next save.
#[test]
fn a_conic_without_an_expression_shows_its_equation() {
    for (name, equation) in [
        ("saved-openfiles-013", "c = x² + 2y² - 2x + 8y = -5"),
        ("saved-openfiles-015", "c = x² + y² - 6x - 2y = -6"),
    ] {
        let file = fs::read(repo_root().join(format!("golden/ggb/saved/{name}.xml"))).unwrap();
        let mut wb = Workbench::default();
        wb.load_bytes(&file, name).unwrap();
        for mut wb in [reopened(name, &wb), wb] {
            let row = wb.rows().iter().find(|row| row.label == "c").unwrap();
            assert_eq!(row.head, equation, "{name}");
        }
    }
}

/// Check the values read by Element as well as the labels. A stale value
/// or a local variable escaping to the construction would spoil the next
/// edit even if the solver's list kept its original kind and length.
fn edit_solver_input(script: &str, expected: [f64; 3]) {
    let mut wb = Workbench::from_script(script).unwrap();
    let shape = |wb: &Workbench| {
        let c = wb.construction();
        labelled(c)
            .into_iter()
            .map(|(label, id)| (label.to_owned(), c.kind(id)))
            .collect::<BTreeMap<_, _>>()
    };
    for (i, want) in expected.into_iter().enumerate() {
        let before = shape(&wb);
        let mut read = Workbench::default();
        read.load_for_export(&wb.export_ggb(None).unwrap(), "solver.ggb")
            .unwrap();
        assert_eq!(shape(&read), before);
        let c = read.construction();
        for local in ["t", "x", "y"] {
            assert!(c.id(local).is_none(), "unexpected {local}");
        }
        assert_eq!(c.value(c.id("n").unwrap()), geo_kernel::Value::Number(want));
        assert_eq!(c.kind(c.id("r").unwrap()), Kind::List);
        match i {
            0 => {
                assert!(read.set_number(c.id("b").unwrap(), 9.0));
            }
            1 => {
                read.rename_object("b", "a").unwrap();
                assert!(read.set_number(read.construction().id("a").unwrap(), 16.0));
            }
            _ => {}
        }
        wb = read;
    }
}

#[test]
fn solver_variables_stay_local_across_reopening_and_renaming_a_coefficient() {
    edit_solver_input(
        "b = 4\nr = Solutions(t^2=b, t)\nn = Element(r, 2)",
        [2., 3., 4.],
    );
    edit_solver_input(
        "b = 4\nr = Solutions({x+y=b,x-y=2}, {x,y})\nn = Element(r,1,1)",
        [3., 5.5, 9.],
    );
}

#[cfg(feature = "giac")]
#[test]
fn numerical_solver_restores_the_starting_value_with_its_variable() {
    if geo_kernel::giac_backend_active() {
        edit_solver_input(
            "b = 4\nr = NSolutions(t^2=b, t=1)\nn = Element(r,1)",
            [2., 3., 4.],
        );
    }
}
