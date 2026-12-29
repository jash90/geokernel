//! Compares a new definition of an object that others read with what
//! `harness.sh redefinitions` recorded from the reference's input bar and
//! redefine dialog (tools/ggb-harness/cases/redefinitions).

use geo_app_core::app::App;
use geo_app_core::options::Opt;
use geo_app_core::workbench::Workbench;
use geo_golden::compare::compare_construction_object;
use geo_golden::model::expected_from_json_in;
use serde::Deserialize;
use serde_json::Value as Json;

/// The cases that still differ, by what differs (DIFFERENCES.md, "Repeated
/// assignments").
const OPEN: &[(&str, &[&str])] = &[
    (
        "a pair with an object that is no number",
        &[
            "number-pointcopy-rA1-late",
            "number-functiond-rA1-early",
            "number-text-rA1-late",
            "number-implicit-rA1-late",
            "numberd-midpoint-rA1-early",
            "numberd-linec-rA1-late",
            "numberd-function-rA1-late",
            "numberd-parametricconic-rA1-early",
            "angle-point-rA1-late",
            "angle-pathpoint-rA1-late",
        ],
    ),
    (
        "a point, a vector or a list as a factor in a function or an equation",
        &[
            "number-point-ryAxplus1-late",
            "number-pointsum-ryAxplus1-early",
            "numberd-pointcopy-rxAx-early",
            "numberd-vector-rxAx-late",
            "numberd-functiond-ryAxplus1-late",
            "slider-midpoint-ryAxplus1-late",
            "angle-pointsum-rxAx-late",
            "angle-crossing-ryAxplus1-early",
            "angle-list-rxAx-late",
            "function-list-rxAxplus1-late",
            "functiond-pointcopy-rxAxplus1-late",
        ],
    ),
    (
        "a text as a factor in an equation",
        &["slider-textd-ryAxplus1-early"],
    ),
    (
        "commands that take an object of another kind, or do not take it",
        &[
            "pointd-functiond-rxA-late",
            "segment-copy-rIntersectAh-late",
            "circle-chain-rIntersectAh-early",
            "conic-angle-rIntersectAh-late",
            "function-number-rIntersectAh-late",
            "function-sum-rIntersectAh-early",
            "function-boolean-rRootA-late",
            "function-linec-rIntegralA01-late",
            "functiond-compare-rRootA-late",
            "list-pointsum-rReverseA-late",
            "listd-vector-rReverseA-early",
            "implicit-number-rIntersectAh-late",
            "parametric-copy-rIntersectAh-early",
            "parametric-circle-rReflectRA-late",
        ],
    ),
    (
        "`Point` on an implicit curve",
        &[
            "circlec-implicit-rPointA-early",
            "implicit-copy-rPointA-late",
            "implicit-pathpoint-rPointA-late",
            "implicit-line-rPointA-early",
            "implicit-functiond-rPointA-late",
        ],
    ),
    (
        "a curve that one point expression gives",
        &[
            "boolean-parametricconic-rtplusA-late",
            "pointd-parametricconic-rtplusA-early",
            "circle-parametricconic-rtplusA-late",
            "text-parametricconic-rAplusz-early",
            "textd-parametricconic-rtplusA-late",
            "list-parametricconic-rtplusA-early",
        ],
    ),
    (
        "the rows of undefined outputs",
        &[
            "conic-circlec-rTangentRA-late",
            "other-tangents-named",
            "other-root-list",
            "other-root-kind",
            "other-extremum",
        ],
    ),
    (
        "`Vector` of a vector",
        &["pathpoint-vector-rVectorA-late", "other-vector-of-vector"],
    ),
    (
        "a free Boolean has no redefine dialog",
        &[
            "itself-boolean-01-alone-edit",
            "itself-boolean-01-read-edit",
            "itself-boolean-02-alone-edit",
            "itself-boolean-02-read-edit",
            "itself-boolean-03-alone-edit",
            "itself-boolean-03-read-edit",
            "itself-boolean-04-alone-edit",
            "itself-boolean-04-read-edit",
        ],
    ),
    (
        "a point that takes its own coordinate",
        &[
            "itself-point-10-alone-edit",
            "itself-point-10-read",
            "itself-point-10-read-edit",
        ],
    ),
    (
        "the other outputs of a root command that grew",
        &[
            "other-roots-extremum",
            "other-roots-extremum-fewer",
            "other-grown-root-second",
            "other-grown-root-first",
            "other-grown-root-fewer",
        ],
    ),
    (
        "the order of two intersection points after a new kind",
        &["other-circles-circle", "other-near", "other-near2"],
    ),
    (
        "a refused definition of a side or a vertex of a polygon",
        &[
            "other-side-again",
            "other-regular-side",
            "other-regular-side-line",
            "other-regular-vertex",
            "other-regular-vertex-alone",
        ],
    ),
    (
        "the outputs of a command with an inline argument after reopening",
        &[
            "other-inline-parabola",
            "other-inline-later-read",
            "other-inline-later-alone",
        ],
    ),
    (
        "cases of their own",
        &[
            "other-number-regular-childless",
            "other-pair-cubic",
            "other-cell-range",
            "other-condition",
            "other-sum",
        ],
    ),
];

#[derive(Deserialize)]
struct Case {
    id: String,
    script: Vec<String>,
    steps: Vec<Vec<Json>>,
    states: Vec<State>,
}

#[derive(Deserialize)]
struct State {
    /// The message of a refusal.
    message: Option<String>,
    /// The state before that is the same.
    same: Option<usize>,
    #[serde(default)]
    objects: Vec<Object>,
    /// The labels in the algebra view, in its construction order.
    #[serde(default)]
    rows: Vec<String>,
    #[serde(default)]
    undo: bool,
    #[serde(default)]
    redo: bool,
}

#[derive(Deserialize)]
struct Object {
    label: String,
    index: usize,
    free: bool,
    value: Json,
}

fn plain(label: &str) -> String {
    label.replace(['{', '}'], "")
}

/// Runs one step and returns the message of a refusal.
fn run(app: &mut App, step: &[Json]) -> Result<(), String> {
    let text = |at: usize| step[at].as_str().unwrap();
    let id = |app: &App, label: &str| {
        let c = app.wb.construction();
        c.resolve_label(label).expect("a live object")
    };
    match text(0) {
        "type" => app.wb.run_input_line(text(1))?,
        "edit" => {
            let object = id(app, text(1));
            app.open_redefine(object);
            let Some(dialog) = app.redefine.as_mut() else {
                return Err("the dialog does not open".into());
            };
            dialog.text = text(2).to_owned();
            app.submit_redefine();
            if let Some(dialog) = app.redefine.take() {
                return Err(dialog.error.unwrap_or_default());
            }
        }
        "number" => drop(
            app.wb
                .set_number(id(app, text(1)), step[2].as_f64().unwrap()),
        ),
        "point" => drop(app.wb.move_point(
            id(app, text(1)),
            step[2].as_f64().unwrap(),
            step[3].as_f64().unwrap(),
        )),
        "undo" => assert!(app.wb.undo(), "nothing to undo"),
        "redo" => assert!(app.wb.redo(), "nothing to redo"),
        "reopen" => {
            let file = app.wb.export_ggb(None).map_err(|e| format!("{e:?}"))?;
            let mut wb = Workbench::default();
            wb.load_bytes(&file, "a.ggb")?;
            wb.set_option(Opt::Auxiliary, "true").unwrap();
            app.wb = wb;
        }
        other => panic!("{other}"),
    }
    Ok(())
}

/// What differs from the recorded state.
fn differences(app: &mut App, state: &State, first: usize, moved: bool) -> Vec<String> {
    let mut out = Vec::new();
    app.wb.refresh_rows();
    let c = app.wb.construction();
    let order: Vec<_> = app.wb.construction().protocol_elements().collect();
    let live: Vec<String> = app
        .wb
        .object_ids()
        .filter(|&id| !c.label(id).starts_with('\0'))
        .map(|id| plain(c.label(id)))
        .collect();
    let mut names: Vec<_> = state.objects.iter().map(|o| plain(&o.label)).collect();
    let mut sorted = live.clone();
    sorted.sort();
    names.sort();
    if sorted != names {
        out.push(format!("objects {sorted:?} instead of {names:?}"));
        return out;
    }
    for object in &state.objects {
        let id = app
            .wb
            .object_ids()
            .find(|&id| plain(c.label(id)) == plain(&object.label))
            .unwrap();
        if c.protocol_index(id) != Some(object.index) {
            let labels: Vec<_> = order.iter().map(|&id| c.label(id)).collect();
            out.push(format!(
                "{} at {:?} instead of {} ({labels:?})",
                object.label,
                c.protocol_index(id),
                object.index
            ));
        }
        if c.is_independent(id) != object.free {
            out.push(format!("{} free: {}", object.label, !object.free));
        }
        match expected_from_json_in(&object.value, 4) {
            Ok(expected) => {
                if let Err(e) = compare_construction_object(&expected, c, id) {
                    out.push(format!("{}: {e}", object.label));
                }
            }
            Err(e) => out.push(format!("{}: not compared: {e}", object.label)),
        }
    }
    // The outputs of one command stand together, in an order of their own.
    let together = |labels: Vec<String>| {
        let index = |label: &String| state.objects.iter().find(|o| plain(&o.label) == *label);
        let mut rows: Vec<_> = labels
            .into_iter()
            .map(|label| (index(&label).map(|o| o.index), label))
            .collect();
        for run in rows.chunk_by_mut(|a, b| a.0 == b.0) {
            run.sort();
        }
        rows.into_iter().map(|row| row.1).collect::<Vec<_>>()
    };
    let shown = together(app.wb.shown_rows().map(|row| plain(&row.label)).collect());
    let rows = together(state.rows.iter().map(|label| plain(label)).collect());
    if shown != rows {
        out.push(format!("rows {shown:?} instead of {rows:?}"));
    }
    // The first step of the window shows the auxiliary objects. The recorder
    // moves an object without the step that the window stores.
    let steps = app.wb.undo_depth();
    let steps = (steps.0 > first, steps.1 > 0);
    if !moved && steps != (state.undo, state.redo) {
        out.push(format!(
            "undo and redo {steps:?} instead of {:?}",
            (state.undo, state.redo)
        ));
    }
    out
}

fn check(case: &Case) -> Vec<String> {
    let mut wb = Workbench::default();
    wb.set_option(Opt::Auxiliary, "true").unwrap();
    let mut first = wb.undo_depth().0;
    for line in &case.script {
        if let Err(e) = wb.run_input_line(line) {
            return vec![format!("script {line}: {e}")];
        }
        wb.refresh_rows();
    }
    let mut app = App::new(wb, None);
    let mut out: Vec<String> = differences(&mut app, &case.states[0], first, false)
        .into_iter()
        .map(|difference| format!("start: {difference}"))
        .collect();
    if !out.is_empty() {
        return out;
    }
    let mut moved = false;
    for (at, step) in case.steps.iter().enumerate() {
        let recorded = &case.states[at + 1];
        let result = run(&mut app, step);
        let head = format!("{at} {}", Json::from(step.clone()));
        match (&result, &recorded.message) {
            (Ok(()), Some(message)) => out.push(format!("{head}: accepted, not {message:?}")),
            (Err(e), None) => {
                let notice = app.wb.notice.take().unwrap_or_default();
                out.push(format!("{head}: refused: {e} {notice}"));
            }
            _ => {}
        }
        if step[0] == "reopen" {
            first = app.wb.undo_depth().0;
        }
        let state = recorded.same.map_or(recorded, |at| &case.states[at]);
        moved |= matches!(step[0].as_str(), Some("number" | "point"));
        for difference in differences(&mut app, state, first, moved) {
            out.push(format!("{head}: {difference}"));
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

/// The recorded cases that differ, by the step from which on they do.
fn compare(cases: &[Case]) -> Vec<String> {
    let mut wrong = Vec::new();
    for case in cases {
        let checked = std::panic::catch_unwind(|| check(case));
        let found = checked.unwrap_or_else(|_| vec!["panic".into()]);
        if !found.is_empty() {
            wrong.push(format!(
                "{} | {} | {}",
                case.id,
                case.script.join("; "),
                found.join(" || ")
            ));
        }
    }
    wrong
}

fn recording() -> Vec<Case> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/redefinitions.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn a_new_definition_leaves_the_recorded_construction() {
    let cases = recording();
    let wrong = compare(&cases);
    println!("AGREED {} of {}", cases.len() - wrong.len(), cases.len());
    let differs = |id: &str| {
        wrong
            .iter()
            .any(|line| line.split(" | ").next() == Some(id))
    };
    let open: Vec<&str> = OPEN.iter().flat_map(|(_, ids)| *ids).copied().collect();
    let new: Vec<&String> = wrong
        .iter()
        .filter(|line| !open.contains(&line.split(" | ").next().unwrap()))
        .collect();
    let agree: Vec<_> = open.iter().filter(|id| !differs(id)).collect();
    assert!(new.is_empty(), "{new:#?}");
    assert!(agree.is_empty(), "agree now: {agree:?}");
}
