//! Compares the clipboard and the selection commands with what
//! `harness.sh clipboard` recorded from the reference's `CopyPasteD` and
//! `SelectionManager` (tools/ggb-harness/cases/clipboard).

use geo_app_core::app::{App, Decor};
use geo_app_core::options::Opt;
use geo_app_core::properties::Field;
use geo_app_core::toolbar::{item, Item, TOOLS};
use geo_app_core::view::Camera;
use geo_app_core::workbench::{Workbench, SCRIPT_EVENTS};
use geo_kernel::Value;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Recording {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    script: Vec<String>,
    #[serde(default)]
    other: Vec<String>,
    #[serde(default)]
    plane: Plane,
    steps: Vec<Vec<serde_json::Value>>,
    states: Vec<State>,
}

/// The options that lock the ratio of the axes, from before the first undo
/// point: the kind of the grid and the ratio itself.
#[derive(Default, Deserialize)]
struct Plane {
    grid: Option<u8>,
    ratio: Option<f64>,
}

#[derive(Deserialize)]
struct State {
    objects: Vec<Object>,
    selected: Vec<String>,
    /// The number of the active tool.
    mode: i32,
    /// The pixel column of the origin and whether the axis is shown, where a
    /// step changes the view.
    x_zero: Option<f64>,
    axes: Option<bool>,
    /// Whether closing asks nothing, from the step `opened` on.
    saved: Option<bool>,
    /// What a typed line changes apart from the objects, in the cases with
    /// `look`: the construction step, whether undo and redo are possible,
    /// the origin and the scales, and the two axes and the grid.
    step: Option<i32>,
    undo: Option<bool>,
    redo: Option<bool>,
    view: Option<[f64; 4]>,
    shown: Option<[bool; 3]>,
}

#[derive(Deserialize)]
struct Object {
    label: String,
    #[serde(rename = "type")]
    kind: String,
    visible: bool,
    label_visible: bool,
    /// The effective visibility if a condition is attached.
    conditional: Option<bool>,
    dynamic: Option<[u8; 3]>,
    vertical: Option<serde_json::Value>,
    layer: u8,
    x: Option<f64>,
    y: Option<f64>,
    value: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    /// Event, language and text.
    #[serde(default)]
    scripts: Vec<[String; 3]>,
}

/// The document of `script`, with the labels shown that the headless
/// reference shows (its labelling style) and the objects it hides.
fn open(script: &[String], start: &State) -> App {
    open_on(&Plane::default(), script, start)
}

fn open_on(plane: &Plane, script: &[String], start: &State) -> App {
    // Probe.app() starts with an empty document and calls storeUndoInfo
    // once after running the setup. A paste does not make an undo point
    // of its own. Undoing this first step must reach the empty document.
    let mut wb = Workbench::default();
    let options = [
        (Opt::GridType, plane.grid.map(|grid| grid.to_string())),
        (Opt::AxesRatio, plane.ratio.map(|ratio| ratio.to_string())),
    ];
    if options.iter().any(|(_, value)| value.is_some()) {
        for (option, value) in options {
            if let Some(value) = value {
                wb.set_option(option, &value).unwrap();
            }
        }
        // a file has the options and no undo step
        let file = wb.export_ggb(None).unwrap();
        wb = Workbench::default();
        wb.load_bytes(&file, "a.ggb").unwrap();
    }
    if let Some([axes, _, grid]) = start.shown {
        wb.set_decor(Decor { axes, grid });
    }
    wb.run_grouped(|wb| {
        for line in script {
            wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        wb.set_option(Opt::Labeling, "3").unwrap();
        for object in &start.objects {
            let labels = [spelled(wb, &object.label)];
            let id = wb.construction().id(&labels[0]).unwrap();
            if wb.construction().drawing_style(id).show_label != object.label_visible {
                wb.toggle_all_labels(&labels);
            }
            if object.kind != "numeric" && wb.show_flag(id) != object.visible {
                wb.toggle_visible(id);
            }
        }
    });
    let mut app = shown(wb);
    if start.shown.is_some() {
        app.decor = app.wb.decor();
    }
    if let Some([x_zero, y_zero, xscale, yscale]) = start.view {
        app.wb.set_camera(Camera {
            cx: (400.0 - x_zero) / xscale,
            cy: (y_zero - 300.0) / yscale,
            xscale,
            yscale,
        });
    }
    app
}

/// The window's app of `wb`, whose camera the window reports in every frame.
fn shown(wb: Workbench) -> App {
    let mut app = App::new(wb, None);
    app.wb.set_camera(Camera::STANDARD);
    app
}

/// The window takes over the view of an undo or redo step, and what a typed
/// line set of it: the camera, the axes and the selection of a
/// `SelectObjects`. The window does this once per frame.
fn take_view(app: &mut App) {
    if let Some(mut camera) = app.take_script_view() {
        if let Some(ratio) = geo_app_core::options::Plane::of(app.wb.options()).ratio {
            camera.lock_ratio(ratio, app.rules.scale_limits);
        }
        app.wb.set_camera(camera);
    }
}

/// `label` as the document spells it.
fn spelled(wb: &Workbench, label: &str) -> String {
    wb.object_ids()
        .map(|id| wb.construction().label(id).to_owned())
        .find(|own| plain(own) == plain(label))
        .unwrap_or_else(|| label.to_owned())
}

fn labels(step: &[serde_json::Value]) -> Vec<String> {
    let label = |value: &serde_json::Value| value.as_str().unwrap().to_owned();
    step[1..].iter().map(label).collect()
}

fn select(app: &mut App, labels: &[String]) {
    let c = app.wb.construction();
    let id = |label: &String| c.id(&spelled(&app.wb, label)).expect(label);
    let ids: Vec<_> = labels.iter().map(id).collect();
    app.select_objects(&ids);
}

/// Inserts the file of `source` with the recorded answer about the labels
/// both documents have.
fn insert(app: &mut App, source: &Workbench, choice: &str) {
    let mut file = Workbench::default();
    file.load_bytes(&source.export_ggb(None).unwrap(), "a.ggb")
        .unwrap();
    let mut copy = file.copy_for_insert().unwrap().unwrap();
    app.insert_copy(&mut copy, choice == "overwrite").unwrap();
    app.wb.set_scripts_allowed(true);
}

/// Runs one step of a recorded case.
fn run(app: &mut App, step: &[serde_json::Value]) {
    match step[0].as_str().unwrap() {
        "select" => select(app, &labels(step)),
        "run" => {
            app.wb.run_line(step[1].as_str().unwrap()).unwrap();
            take_view(app);
        }
        "hide" => {
            for label in labels(step) {
                let id = app.wb.construction().id(&label).unwrap();
                if app.wb.show_flag(id) {
                    app.wb.toggle_visible(id);
                }
            }
        }
        "vertical" => {
            let label = step[1].as_str().unwrap().to_owned();
            let expr = step[2].as_str().unwrap();
            app.wb
                .edit_property(&[label], Field::VerticalIncrement, expr, None)
                .unwrap();
        }
        "layer" => {
            let layer = step[2].as_u64().unwrap().to_string();
            let label = step[1].as_str().unwrap().to_owned();
            app.wb
                .edit_property(&[label], Field::Layer, &layer, None)
                .unwrap();
        }
        "copy" => drop(app.copy_selection()),
        "cut" => drop(app.cut_selection()),
        "paste" => drop(app.paste()),
        "duplicate" => drop(app.duplicate_selection()),
        "delete" => drop(app.delete_selection()),
        "scripts" => {
            for script in &step[1..] {
                let [label, event, language, text]: [String; 4] =
                    serde_json::from_value(script.clone()).unwrap();
                let javascript = language == "JAVASCRIPT";
                app.wb
                    .edit_script_as(&label, &event, &text, javascript)
                    .unwrap();
            }
        }
        "click" => {
            app.wb.click(step[1].as_str().unwrap(), None).unwrap();
        }
        "store" => app.wb.store_undo_point(),
        "undo" => {
            app.undo();
            take_view(app);
        }
        "redo" => {
            app.redo();
            take_view(app);
        }
        "mode" => {
            let mode = step[1].as_i64().unwrap() as i32;
            let Some(Item::Tool(tool)) = item(mode, &Default::default()) else {
                panic!("no tool {mode}");
            };
            app.select_tool(tool);
        }
        "tool-click" => {
            let id = app.wb.construction().id(step[1].as_str().unwrap()).unwrap();
            let view = app.wb.camera().unwrap().transform(800.0, 600.0);
            if !app.editor_click(Some(id), &view, (0.0, 0.0)) {
                let c = app.wb.construction();
                let hit = (c.label(id).to_owned(), c.kind(id));
                let outcome = app.tool.click(Some((&hit.0, hit.1)), (0.0, 0.0), &|_| true);
                app.apply_outcome(outcome);
            }
        }
        "opened" => {
            let mut file = Workbench::default();
            file.load_bytes(&app.wb.export_ggb(None).unwrap(), "a.ggb")
                .unwrap();
            *app = shown(file);
        }
        "pan" => {
            let before = app.wb.camera().unwrap();
            app.wb.set_camera(Camera {
                cx: before.cx - 50.0 / before.xscale,
                ..before
            });
            app.wb.record_view_step(before);
        }
        "axes" => app.set_decor_as_step(Decor {
            axes: false,
            ..app.decor
        }),
        "all" => app.select_all(None),
        "layer-of-selection" => app.select_current_layer(),
        "invert" => app.invert_selection(),
        "ancestors" => app.select_ancestors(),
        "descendants" => app.select_descendants(),
        "show-hide" => app.toggle_selection_visible(),
        "show-hide-labels" => app.toggle_selection_labels(),
        step => panic!("{step}"),
    }
}

/// The braces of an index say nothing: `A_1` and `A_{1}` are one label.
fn plain(label: &str) -> String {
    label.replace(['{', '}'], "")
}

fn order(state: &State) -> Vec<String> {
    state.objects.iter().map(|o| plain(&o.label)).collect()
}

fn describe(state: &State, ordered: bool) -> Vec<String> {
    let mut lines: Vec<String> = state
        .objects
        .iter()
        .map(|object| {
            // The headless document does not show a new number.
            let ignored = object.kind == "numeric";
            let visible = ignored || object.visible;
            // A locus shows no label.
            let label_visible = object.kind != "locus" && object.label_visible;
            let label = plain(&object.label);
            let place = match (object.x, object.y, object.value) {
                (Some(x), Some(y), _) => format!("({x:.6}, {y:.6})"),
                (_, _, Some(value)) => format!("{value:.6}"),
                _ => String::new(),
            };
            let scripts = match &object.scripts[..] {
                [] => String::new(),
                scripts => format!(" {scripts:?}"),
            };
            format!(
                "{label} visible={visible} label={label_visible} layer={} conditional={:?} dynamic={:?} vertical={:?} {place}{scripts}",
                object.layer, object.conditional, object.dynamic, object.vertical
            )
        })
        .collect();
    let mut selected: Vec<String> = state.selected.iter().map(|l| plain(l)).collect();
    selected.sort();
    if !ordered {
        lines.sort();
    }
    lines.push(format!("selected {}", selected.join(" ")));
    lines.push(format!("mode {}", state.mode));
    lines.push(format!("view {:?} axes {:?}", state.x_zero, state.axes));
    lines.push(format!("saved {:?}", state.saved));
    lines.push(format!(
        "step {:?} undo {:?} redo {:?} shown {:?}",
        state.step, state.undo, state.redo, state.shown
    ));
    lines
}

/// The document as it is, with the view if `recorded` has it: the camera
/// counts from the column of the origin in the state `start`.
fn current(app: &App, recorded: &State, start: &State) -> State {
    let c = app.wb.construction();
    let tool = app.tool.tool();
    let moved = app.wb.camera().map(|camera| camera.cx * camera.xscale);
    let kinds: BTreeMap<String, &str> = recorded
        .objects
        .iter()
        .map(|object| (plain(&object.label), object.kind.as_str()))
        .collect();
    let objects = app
        .wb
        .object_ids()
        .map(|id| {
            let (mut x, mut y, mut value) = (None, None, None);
            match c.value(id) {
                Value::Point { x: px, y: py } => (x, y) = (Some(px + 0.0), Some(py + 0.0)),
                Value::Number(n) => value = Some(n + 0.0),
                _ => {}
            }
            let [min, max] = if c.is_free_scalar(id) {
                c.slider_bounds(id)
            } else {
                [None; 2]
            };
            let style = c.drawing_style(id);
            Object {
                label: c.label(id).to_owned(),
                kind: kinds
                    .get(&plain(c.label(id)))
                    .copied()
                    .unwrap_or_default()
                    .to_owned(),
                visible: app.wb.show_flag(id),
                label_visible: style.show_label,
                conditional: app
                    .wb
                    .visibility_condition(c.label(id))
                    .map(|_| app.wb.is_euclidian_visible(id)),
                dynamic: c.dynamic_color(id, [0; 3]),
                vertical: app.wb.file_tag(id, "incrementY", "val").map(|source| {
                    match geo_kernel::expr::point_increment_value(c, source) {
                        Some(n) if n.is_finite() => serde_json::Value::from(n + 0.),
                        Some(_) => serde_json::Value::from("?"),
                        None => serde_json::Value::from("invalid step"),
                    }
                }),
                layer: style.layer,
                x,
                y,
                value,
                min,
                max,
                scripts: SCRIPT_EVENTS
                    .iter()
                    .flat_map(|event| {
                        let scripts = c.object_scripts(c.label(id)).iter();
                        scripts.filter(move |script| script.event == *event)
                    })
                    .map(|script| [&script.event, &script.language, &script.text].map(Clone::clone))
                    .collect(),
            }
        })
        .collect();
    State {
        objects,
        selected: app.selected_labels(),
        mode: TOOLS.iter().find(|(_, own)| *own == tool).unwrap().0,
        x_zero: recorded
            .x_zero
            .and(start.x_zero)
            .zip(moved)
            .map(|(from, by)| from - by),
        axes: recorded.axes.and(Some(app.decor.axes)),
        saved: recorded.saved.and(Some(app.is_saved())),
        step: recorded.step.and(Some(app.wb.construction_step())),
        undo: recorded.undo.and(Some(app.wb.undo_depth().0 > 0)),
        redo: recorded.redo.and(Some(app.wb.undo_depth().1 > 0)),
        view: recorded.view.and(app.wb.camera()).map(|camera| {
            [
                400.0 - camera.cx * camera.xscale,
                300.0 + camera.cy * camera.yscale,
                camera.xscale,
                camera.yscale,
            ]
        }),
        shown: recorded
            .shown
            .and(Some([app.decor.axes, app.decor.axes, app.decor.grid])),
    }
}

// Do not round a slider and its ends for comparison. An endpoint can
// change its value (or disappear) without moving the knob.
fn check_numbers(expected: &State, actual: &State, case: &str, step: usize) {
    let objects: BTreeMap<_, _> = actual
        .objects
        .iter()
        .map(|o| (plain(&o.label), o))
        .collect();
    for object in &expected.objects {
        let label = plain(&object.label);
        let Some(other) = objects.get(&label) else {
            continue;
        }; // reported by describe
        for (name, reference, port) in [
            ("min", object.min, other.min),
            ("max", object.max, other.max),
            ("value", object.value, other.value),
        ] {
            let same = match (reference, port) {
                (None, None) => true,
                (Some(a), Some(b)) => geo_golden::compare::numbers_agree(a, b),
                _ => false,
            };
            assert!(
                same,
                "{case} after step {step}: {label} {name} expected {reference:?}, got {port:?}"
            );
        }
    }
    if let Some(view) = expected.view {
        let same = |port: [f64; 4]| {
            let mut numbers = view.into_iter().zip(port);
            numbers.all(|(a, b)| geo_golden::compare::numbers_agree(a, b))
        };
        assert!(
            actual.view.is_some_and(same),
            "{case} after step {step}: view expected {view:?}, got {:?}",
            actual.view
        );
    }
}

#[test]
fn the_clipboard_and_the_selection_agree_with_the_recording() {
    let text = include_str!("fixtures/clipboard.json");
    let recording: Recording = serde_json::from_str(text).unwrap();
    assert_eq!(recording.cases.len(), 517);
    let mut report = String::new();
    for case in &recording.cases {
        let mut app = open_on(&case.plane, &case.script, &case.states[0]);
        let mut elsewhere = None;
        // A few lines order their own outputs differently.
        let start = &case.states[0];
        let ordered = order(start) == order(&current(&app, start, start));
        for (index, state) in case.states.iter().enumerate() {
            if index > 0 {
                let step = &case.steps[index - 1];
                match step[0].as_str().unwrap() {
                    "other" | "back" => {
                        let mut next = elsewhere.take().unwrap_or_else(|| open(&case.other, state));
                        std::mem::swap(&mut app, &mut next);
                        app.clipboard = next.clipboard.take();
                        elsewhere = Some(next);
                    }
                    "insert" => insert(
                        &mut app,
                        &elsewhere.as_ref().unwrap().wb,
                        step[1].as_str().unwrap(),
                    ),
                    _ => run(&mut app, step),
                }
                app.track_changes();
            }
            let expected = describe(state, ordered);
            let port = current(&app, state, start);
            check_numbers(state, &port, &case.id, index);
            let actual = describe(&port, ordered);
            if expected != actual {
                report += &format!("{} after step {index}\n", case.id);
                for line in expected.iter().filter(|line| !actual.contains(line)) {
                    report += &format!("  reference {line}\n");
                }
                for line in actual.iter().filter(|line| !expected.contains(line)) {
                    report += &format!("  port      {line}\n");
                }
                break;
            }
        }
    }
    assert!(report.is_empty(), "{report}");
}

#[test]
fn subscript_spellings_remain_distinct_after_paste_and_reopen() {
    let text = include_str!("fixtures/clipboard.json");
    let recording: Recording = serde_json::from_str(text).unwrap();
    let case = recording
        .cases
        .iter()
        .find(|case| case.id == "clipboard-into-intersection")
        .unwrap();
    let mut source = open(&case.script, &case.states[0]);
    run(&mut source, &case.steps[0]);
    run(&mut source, &case.steps[1]);
    let mut destination = open(&case.other, &case.states[3]);
    destination.clipboard = source.clipboard.take();
    run(&mut destination, &case.steps[3]);
    run(&mut destination, &case.steps[4]);

    let bytes = destination.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "pasted.ggb").unwrap();
    let restored = Workbench::from_script(&destination.wb.snapshot_text()).unwrap();
    for wb in [&destination.wb, &reopened, &restored] {
        let c = wb.construction();
        let unbraced = c.id("S_1").unwrap();
        let braced = c.id("S_{1}").unwrap();
        assert_ne!(unbraced, braced);
        assert_eq!(c.value(unbraced), Value::Point { x: 1.0, y: 0.0 });
        assert!(matches!(c.value(braced), Value::Point { x, .. } if x < 0.0));
    }
}
