//! The drag of a vector with the Move tool: the `vector_` scenarios of
//! `golden parity-scenarios`, replayed in the window.

use super::controls::{mode, CAPTURE};
use super::recorded_steps::{compare, perform, window};
use super::*;
use geo_app_core::views::ViewId;
use geo_kernel::algo::vector::{self, VectorDef};
use geo_kernel::kernel::Def;
use serde_json::Value as Json;

fn scenarios() -> Vec<Json> {
    let capture: Json = serde_json::from_str(CAPTURE).unwrap();
    let cases = capture["scenarios"].as_array().unwrap().iter();
    let ours = |case: &&Json| case["name"].as_str().unwrap().starts_with("vector_");
    cases.filter(ours).cloned().collect()
}

/// The start point of the vector `label`, as a saved file has it: its
/// coordinates or its expression.
fn start(h: &Harness<'_, App>, label: &str) -> Json {
    let wb = &h.state().wb;
    let id = wb.construction().id(label).unwrap();
    let tag = |key| wb.file_tag(id, "startPoint", key);
    match tag("exp") {
        Some("(1, 1)") => serde_json::json!([1.0, 1.0, 1.0]),
        Some(source) => source.into(),
        None => match ["x", "y", "z"].map(tag) {
            [None, None, None] => Json::Null,
            xyz => xyz.map(|v| v.unwrap().parse::<f64>().unwrap()).into(),
        },
    }
}

/// What the recording tells of the look of the vector `label`.
fn look(h: &Harness<'_, App>, label: &str) -> Json {
    let wb = &h.state().wb;
    let c = wb.construction();
    let id = c.id(label).unwrap();
    let (drawing, style) = (c.drawing_style(id), c.appearance(id));
    let color = wb.palette().color(id);
    let caption = style.caption.clone().filter(|caption| !caption.is_empty());
    serde_json::json!({
        "color": [color.r, color.g, color.b],
        "line": [drawing.line_thickness, style.line_type.unwrap_or(0)],
        "layer": drawing.layer,
        "label": [drawing.show_label, style.label_mode.unwrap_or(0)],
        "caption": caption,
        "tooltip": style.tooltip.unwrap_or(0),
        "trace": style.trace.unwrap_or(false),
        "view": wb.in_view(id, ViewId::First),
        "condition": wb.visibility_condition(label),
        "dynamic_color": style.dynamic.channels.iter().any(Option::is_some),
        "head": i32::from(style.vector_arrow == Some(true)),
    })
}

fn same_start(ours: &Json, recorded: &Json) -> bool {
    let near = |(a, b): (&Json, &Json)| (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-9;
    match (ours.as_array(), recorded.as_array()) {
        (Some(ours), Some(recorded)) => ours.iter().zip(recorded).all(near),
        _ => ours == recorded,
    }
}

/// The recorded differences of the vector scenarios, all of them open rows of
/// `DIFFERENCES.md`: the scenario, and what the lines on its differences have.
const OPEN: [(&str, &str); 14] = [
    // `Vector((4, 0))`: the press takes hold of nothing
    ("vector_start_typed_point", ""),
    ("vector_start_typed_point_script", ""),
    ("vector_start_typed_point_selected", ""),
    ("vector_head_typed_point", ""),
    ("vector_head_typed_point_script", ""),
    ("vector_head_typed_point_selected", ""),
    // Escape without an object under the pointer clears the selection
    ("vector_empty_escape_at_press", "are selected"),
    // a selected object keeps its selection with its new definition
    ("vector_redefined_after_click", "are selected"),
    ("vector_redefined_after_drag", "are selected"),
    ("vector_redefined_read", "are selected"),
    ("vector_redefined_point_on_it", "are selected"),
    ("vector_typed_reader_after_drag", "are selected"),
    // the point on `Vector(A, B)` with another start point, read again
    ("vector_between_named_start", "redo: x(P)"),
    ("vector_between_named_start", "redo: y(P)"),
];

/// The typed lines that are refused here, also open rows. The replay ends at
/// them.
fn refused(name: &str, event: usize) -> bool {
    matches!(
        (name, event),
        ("vector_the_same_again", 8) | ("vector_point_on_named_undefined", 4)
    )
}

fn replay(case: &Json) -> Vec<String> {
    let mut found = Vec::new();
    let name = case["name"].as_str().unwrap();
    // The window selects what the secondary button presses, for its menu;
    // the recording has no menu and selects with the first move.
    let menu = name.contains("_right");
    let mut h = window(case);
    let depth = h.state().wb.undo_depth().0;
    let events = case["events"].as_array().unwrap();
    let recorded = case["interaction"].as_array().unwrap();
    for (n, (event, recorded)) in events.iter().zip(recorded).enumerate() {
        if refused(name, n) {
            let line = event["input"].as_str().unwrap();
            let typed = h.state_mut().wb.run_input_line(line);
            assert!(typed.is_err(), "{name}: `{line}` is taken now");
            return found;
        }
        if event["type"] == "undo" {
            // the steps below made the objects: the reference has none there
            if h.state().wb.undo_depth().0 > depth {
                h.state_mut().undo();
                h.run();
            }
        } else {
            perform(&mut h, event);
        }
        let when = format!("{n} {}", event["type"].as_str().unwrap());
        let selected: Vec<_> = {
            let app = h.state();
            let ids = app.selected_ids().into_iter();
            ids.map(|id| app.wb.construction().label(id).to_owned())
                .collect()
        };
        let menu = menu && (h.state().gesture.pressed() || name.ends_with("_click"));
        if !menu && recorded["selection"] != serde_json::json!(selected) {
            found.push(format!("{when}: {selected:?} are selected"));
        }
        if !h.state().gesture.pressed() {
            let steps = h.state().wb.undo_depth().0 - depth;
            if recorded["undo_steps_added"] != steps {
                found.push(format!("{when}: {steps} steps"));
            }
            let tool = mode(h.state().tool.tool());
            if recorded["mode"] != tool {
                found.push(format!("{when}: the tool is {tool}"));
            }
        }
        if recorded["saved"] != h.state().is_saved()
            && (n > 1 || case["initial_script"] != serde_json::json!([]))
        {
            found.push(format!("{when}: saved is {}", h.state().is_saved()));
        }
        if event["type"] != "state" {
            continue;
        }
        let name = event["name"].as_str().unwrap();
        let objects = &case["metadata"][name];
        compare(&h, objects, name, &mut found);
        for (label, object) in objects.as_object().unwrap() {
            let c = h.state().wb.construction();
            let Some(id) = c.id(label).filter(|_| object["type"] == "vector") else {
                continue;
            };
            // `Vector(A, B)` starts at `A` with no tag of its own here
            let recorded = &object["start"];
            let ours = match c.def(id) {
                Def::Vector(VectorDef::Free { .. }) => start(&h, label),
                _ => {
                    let given = geo_app_core::start_point::vector(c, id);
                    let start = given.unwrap_or_else(|| vector::start(c, id));
                    let named = recorded.as_str().map(|source| {
                        let place = c.id(source).map(|point| c.value(point));
                        let expression = || geo_kernel::expr::arithmetic_point_value(c, source);
                        match place.or_else(expression) {
                            Some(Value::Point { x, y }) => Some((x, y)),
                            _ => None,
                        }
                    });
                    match (start, named) {
                        (start, Some(named)) if start == named => recorded.clone(),
                        (Some((x, y)), None) if recorded.is_array() || (x, y) != (0.0, 0.0) => {
                            serde_json::json!([x, y, 1.0])
                        }
                        (start, None) => start.map_or("nowhere".into(), |_| Json::Null),
                        (start, _) => format!("{start:?}").into(),
                    }
                }
            };
            if !same_start(&ours, recorded) {
                found.push(format!(
                    "{name}: {label} starts at {ours}, recorded {recorded}"
                ));
            }
            if !object["look"].is_null() {
                let ours = look(&h, label);
                if ours != object["look"] {
                    let recorded = &object["look"];
                    found.push(format!("{name}: {label} is {ours}, recorded {recorded}"));
                }
            }
        }
    }
    found
}

#[test]
fn vectors_are_dragged_as_recorded() {
    let cases = scenarios();
    let mut found = Vec::new();
    let mut closed = OPEN.to_vec();
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        for line in replay(case) {
            let open = |&(scenario, part): &(&str, &str)| scenario == name && line.contains(part);
            closed.retain(|difference| !open(difference));
            if !OPEN.iter().any(open) {
                found.push(format!("{name}: {line}"));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    assert_eq!(closed, [], "these differences are gone");
    assert_eq!(cases.len(), 156);
}

fn vector(h: &Harness<'_, App>, label: &str) -> Value {
    let c = h.state().wb.construction();
    c.value(c.id(label).unwrap())
}

fn started(h: &Harness<'_, App>, label: &str) -> Option<Option<(f64, f64)>> {
    let c = h.state().wb.construction();
    c.vector_anchor(c.id(label).unwrap())
}

/// The shared controller takes a finger for the mouse with a wider reach.
#[test]
fn a_finger_drags_a_vector_by_its_start_and_by_its_head() {
    use egui::TouchPhase::{End, Move, Start};
    let mut h = harness("u = (4, 0)");
    let touch = |h: &mut Harness<'_, App>, phase, pos| {
        h.input_mut().events.push(Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(0),
            phase,
            pos,
            force: None,
        });
    };
    let mut drag = |from: Pos2, to: Pos2| {
        touch(&mut h, Start, from);
        moved(&mut h, from);
        button(&mut h, from, true);
        for part in [0.25, 0.5, 0.75, 1.0] {
            touch(&mut h, Move, from + (to - from) * part);
            moved(&mut h, from + (to - from) * part);
        }
        touch(&mut h, End, to);
        button(&mut h, to, false);
        h.run();
        (vector(&h, "u"), started(&h, "u"))
    };
    let start = Some(Some((1.0, 2.0)));
    let along = Value::Vector { x: 4.0, y: 0.0 };
    // 20 pixels beside the vector: a mouse misses it there
    let beside = egui::vec2(0.0, 20.0);
    assert_eq!(
        drag(world(0.5, 0.0) + beside, world(1.0, 2.0)),
        (along, start)
    );
    let turned = Value::Vector { x: 2.0, y: 1.0 };
    assert_eq!(drag(world(4.5, 2.0), world(3.0, 3.0)), (turned, start));
}

/// A document that a script or an undo builds again between the press and the
/// first move leaves the press nothing to drag.
#[test]
fn a_press_on_a_vector_does_not_outlive_its_document() {
    let mut h = harness("A = (-3, -3)\nu = (4, 0)");
    let from = world(3.5, 0.0);
    moved(&mut h, from);
    button(&mut h, from, true);
    assert!(h.state().press_vector.is_some());
    h.state_mut()
        .wb
        .load_script("u = (4, 0)\nB = (3, 3)")
        .unwrap();
    h.step();
    assert!(h.state().press_vector.is_none());
    for n in 1..=4 {
        moved(&mut h, from + egui::vec2(0.0, 20.0 * n as f32));
    }
    button(&mut h, from + egui::vec2(0.0, 80.0), false);
    h.run();
    assert_eq!(point(&h, "B"), (3.0, 3.0));
}
