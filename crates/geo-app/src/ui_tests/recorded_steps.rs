//! Keys on the selected objects, what asks for saving, the lock row of the
//! menu and a drag that leaves the drawing: the `keys_`, `saved_`, `lock_` and
//! `leave_` scenarios of `golden parity-scenarios`, replayed in the window.

use super::controls::{lock, mode, pixel, recorded_view, CAPTURE, TOOLS};
use super::*;
use crate::geom::ToEgui;
use geo_app_core::context_menu::{lock_field, MenuItem};
use geo_app_core::properties::Field;
use geo_kernel::kernel::control::{CLICK, DRAG_END, UPDATE};
use geo_kernel::kernel::text::TextPosition;
use serde_json::Value as Json;

const KEYS: [(&str, egui::Key); 10] = [
    ("UP", egui::Key::ArrowUp),
    ("DOWN", egui::Key::ArrowDown),
    ("LEFT", egui::Key::ArrowLeft),
    ("RIGHT", egui::Key::ArrowRight),
    ("PLUS", egui::Key::Plus),
    ("HOME", egui::Key::Home),
    ("END", egui::Key::End),
    ("SPACE", egui::Key::Space),
    ("ENTER", egui::Key::Enter),
    ("ESCAPE", egui::Key::Escape),
];

fn root(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// The window with the objects of a scenario, saved.
pub(super) fn window(case: &Json) -> Harness<'static, App> {
    let mut h = harness("");
    if let Some(path) = case["document"].as_str() {
        let bytes = std::fs::read(root(path)).unwrap();
        h.state_mut().wb.load_bytes(&bytes, path).unwrap();
    }
    let mut events = case["events"].as_array().unwrap().iter();
    if let Some(xml) = events.find_map(|event| event["xml"].as_str()) {
        let xml = format!("<geogebra format=\"5.0\"><construction>{xml}</construction></geogebra>");
        let wb = &mut h.state_mut().wb;
        wb.load_bytes(xml.as_bytes(), "list.xml").unwrap();
    }
    let run = |h: &mut Harness<'_, App>, line: &str| {
        h.state_mut().wb.run_input_line(line).unwrap();
    };
    for line in case["initial_script"].as_array().unwrap() {
        run(&mut h, line.as_str().unwrap());
    }
    // a new check box is locked in the reference
    for label in ["b", "c"] {
        if case["initial"][label]["locked"] == true {
            lock(&mut h, label, Field::CheckboxFixed, "true");
        }
    }
    h.run();
    // the drawing of the recording, which some drags leave
    let area = h.state().view.unwrap().0;
    let missing = egui::vec2(892.0 - area.width(), 747.0 - area.height());
    let size = h.ctx.content_rect().size() + missing;
    h.set_size(size);
    h.run();
    recorded_view(&mut h);
    let recorded = &case["tool_mode"];
    let tool = TOOLS.into_iter().find(|&tool| *recorded == mode(tool));
    h.state_mut().select_tool(tool.unwrap());
    h.run();
    saved(&mut h);
    h
}

fn saved(h: &mut Harness<'_, App>) {
    h.state_mut().document_loaded(None);
    h.run();
}

pub(super) fn perform(h: &mut Harness<'_, App>, event: &Json) {
    let origin = h.state().view.unwrap().0.min.egui();
    let at = || origin + pixel(&event["pos"]);
    let button = match event["right_click"] == true {
        true => PointerButton::Secondary,
        false => PointerButton::Primary,
    };
    let modifiers = match event["control"] == true {
        true => Modifiers::COMMAND,
        false => Modifiers::NONE,
    };
    match event["type"].as_str().unwrap() {
        "save" => return saved(h),
        "redo" => drop(h.state_mut().redo()),
        "command" => {
            let line = event["input"].as_str().unwrap();
            h.state_mut().wb.run_input_line(line).unwrap();
        }
        "select" => {
            let c = h.state().wb.construction();
            let labels = event["labels"].as_array().unwrap().iter();
            let ids: Vec<_> = labels
                .map(|label| c.id(label.as_str().unwrap()).unwrap())
                .collect();
            h.state_mut().select_objects(&ids);
        }
        "start_point" => {
            let [label, source] = ["label", "input"].map(|key| event[key].as_str().unwrap());
            let field = Field::StartPoint;
            let wb = &mut h.state_mut().wb;
            wb.edit_property(&[label.to_owned()], field, source, None)
                .unwrap();
        }
        "canvas_key" => {
            let name = event["key"].as_str().unwrap();
            let (_, key) = KEYS.into_iter().find(|(key, _)| *key == name).unwrap();
            h.key_press(key);
        }
        "lock" => {
            let label = event["label"].as_str().unwrap();
            let c = h.state().wb.construction();
            let id = c.id(label).unwrap();
            let also = event["also"].as_str().and_then(|label| c.id(label));
            let ids: Vec<_> = [id].into_iter().chain(also).collect();
            h.state_mut().select_objects(&ids);
            h.state_mut().open_context_menu_at(Some(id), (0.0, 0.0));
            let rows = h.state().context_menu_items();
            let mut rows = rows.into_iter().map(|(item, _)| item);
            let row = rows.find(|row| matches!(row, MenuItem::Fixed | MenuItem::CheckboxFixed));
            h.state_mut().run_context_item(row.unwrap());
        }
        "set_script" => {
            let [label, script] = ["label", "script"].map(|key| event[key].as_str().unwrap());
            let on = match event["on"].as_str() {
                None => UPDATE,
                Some("CLICK") => CLICK,
                Some("DRAG_END") => DRAG_END,
                Some(other) => panic!("{other}"),
            };
            let wb = &mut h.state_mut().wb;
            wb.edit_script(label, on, script).unwrap();
            wb.set_scripts_allowed(true);
        }
        // the next place is outside the drawing
        "mouse_exit" => return,
        "mouse_move" => return moved(h, at()),
        "mouse_down" => {
            moved(h, at());
            return press_with(h, at(), true, button, modifiers);
        }
        "mouse_up" => return press_with(h, at(), false, button, modifiers),
        "element" | "state" | "algebra_visibility" => {}
        other => panic!("{other}"),
    }
    h.run();
}

/// What the objects of the window are where a snapshot tells it.
pub(super) fn compare(h: &Harness<'_, App>, objects: &Json, when: &str, found: &mut Vec<String>) {
    let app = h.state();
    let c = app.wb.construction();
    let mut near = |what: String, ours: f64, recorded: &Json| {
        let recorded = recorded.as_f64().unwrap_or(f64::NAN);
        let gap = (ours - recorded).abs();
        if gap.is_nan() || gap > 1e-9 {
            found.push(format!("{when}: {what} is {ours}, recorded {recorded}"));
        }
    };
    for (label, object) in objects.as_object().unwrap() {
        let Some(id) = c.id(label) else {
            near(format!("{label} there"), 0.0, &1.into());
            continue;
        };
        if object["type"] == "vector" {
            let ours = i32::from(c.value(id).is_defined());
            let recorded = i32::from(object["defined"] == true);
            near(format!("{label} defined"), ours.into(), &recorded.into());
        }
        match c.value(id) {
            Value::Point { x, y } => {
                near(format!("x({label})"), x, &object["x"]);
                near(format!("y({label})"), y, &object["y"]);
            }
            Value::Vector { x, y } => {
                near(format!("x({label})"), x, &object["x"]);
                near(format!("y({label})"), y, &object["y"]);
            }
            Value::Number(value) => near(label.clone(), value, &object["value"]),
            Value::Bool(value) => near(
                label.clone(),
                value.into(),
                &i32::from(object["value"] == true).into(),
            ),
            _ => {}
        }
        if object["type"] == "button" {
            let [x, y, ..] = c.button_rect(id);
            near(format!("button {label} left"), x, &object["place"][0]);
            near(format!("button {label} top"), y, &object["place"][1]);
        }
        if let Some(place) = object["world_position"].as_array() {
            let position = c.text_presentation(id).unwrap().position;
            let (x, y) = match position {
                TextPosition::World { x, y } => (x, y),
                TextPosition::Point(point) => match c.value(point) {
                    Value::Point { x, y } => (x, y),
                    _ => (f64::NAN, f64::NAN),
                },
                _ => (f64::NAN, f64::NAN),
            };
            near(format!("the place of {label}"), x, &place[0]);
            near(format!("the height of {label}"), y, &place[1]);
        }
        if let Some(field) = lock_field(c, id) {
            let locked = app.wb.property_value(id, field) == "true";
            let recorded = i32::from(object["locked"] == true);
            near(
                format!("the lock of {label}"),
                i32::from(locked).into(),
                &recorded.into(),
            );
        }
        if object["open"].is_boolean() {
            let open = i32::from(app.open_drop_down == Some(id));
            let recorded = i32::from(object["open"] == true);
            near(format!("{label} open"), open.into(), &recorded.into());
            let chosen = c.appearance(id).selected_index.unwrap_or(0);
            near(
                format!("the item of {label}"),
                chosen as f64,
                &object["chosen"],
            );
        }
    }
}

fn differences(case: &Json) -> Vec<String> {
    let mut h = window(case);
    let mut found = Vec::new();
    let start = h.state().wb.undo_depth().0;
    // the steps below made the objects: the reference has none to take back
    let undo = |h: &mut Harness<'_, App>| {
        if h.state().wb.undo_depth().0 > start {
            h.state_mut().undo();
            h.run();
        }
    };
    for (n, event) in case["events"].as_array().unwrap().iter().enumerate() {
        match event["type"] == "undo" {
            true => undo(&mut h),
            false => perform(&mut h, event),
        }
        let recorded = &case["interaction"][n];
        let steps = h.state().wb.undo_depth().0 - start;
        // a step is stored at the release and here taken back there
        let app = h.state();
        let held = app.wb.gesture_open() || app.tool_press.is_some() || app.gesture.pressed();
        if !held && recorded["undo_steps_added"] != steps {
            let recorded = &recorded["undo_steps_added"];
            found.push(format!("{n}: {steps} steps, recorded {recorded}"));
        }
        // what builds the list of the scenario is no change here
        let is_saved = h.state().is_saved();
        let compared = event["type"] != "element" && !h.state().gesture.pressed();
        if compared && recorded["saved"] != is_saved {
            found.push(format!("{n}: saved is {is_saved}"));
        }
        let tool = mode(h.state().tool.tool());
        if !h.state().gesture.pressed() && recorded["mode"] != tool {
            found.push(format!(
                "{n}: the tool is {tool}, recorded {}",
                recorded["mode"]
            ));
        }
        if event["type"] == "state" {
            let name = event["name"].as_str().unwrap();
            compare(&h, &case["metadata"][name], name, &mut found);
        }
    }
    let view = h.state().camera.unwrap();
    let area = h.state().view.unwrap().0;
    let ours = [
        f64::from(area.width()) / 2.0 - view.cx * view.xscale,
        f64::from(area.height()) / 2.0 + view.cy * view.yscale,
    ];
    let recorded = &case["interaction"].as_array().unwrap().last().unwrap()["view"];
    for (ours, recorded) in ours.into_iter().zip(recorded.as_array().unwrap()) {
        if (ours - recorded.as_f64().unwrap()).abs() > 1e-3 {
            found.push(format!("the origin is at {ours}, recorded {recorded}"));
        }
    }
    compare(&h, &case["settled"], "at the end", &mut found);
    if case["name"].as_str().unwrap().starts_with("press_script_") {
        // PointerApp records the creation dialog and dismisses it.
        // Verify the same request before undoing the document change.
        let dialog = case["dialogs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|dialog| dialog["kind"] == "button");
        let request = h.state().tool.control_request();
        assert_eq!(request.is_some(), dialog.is_some(), "{}", case["name"]);
        if let (Some((x, y)), Some(dialog)) = (request, dialog) {
            assert_eq!(
                dialog["pos"],
                serde_json::json!([x.round() as i32, y.round() as i32])
            );
            h.state_mut().reset_tool();
            h.run();
        }
    }
    undo(&mut h);
    let undone = case["undo"].get(0).unwrap_or(&case["settled"]);
    compare(&h, undone, "after undo", &mut found);
    found
}

/// Replays the recorded scenarios whose names `chosen` takes.
fn replay(count: usize, chosen: impl Fn(&str) -> bool) {
    let capture: Json = serde_json::from_str(CAPTURE).unwrap();
    let mut replayed = 0;
    let mut found = Vec::new();
    for case in capture["scenarios"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        if !chosen(name) {
            continue;
        }
        replayed += 1;
        let different = differences(case);
        found.extend(different.into_iter().map(|line| format!("{name}: {line}")));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    assert_eq!(replayed, count);
}

#[test]
fn the_keys_of_points_sliders_and_check_boxes_store_no_step() {
    replay(9, |name| {
        [
            "keys_arrows_on_point",
            "keys_arrow_after_a_step",
            "keys_arrow_before_a_step",
            "keys_on_slider",
            "keys_plus_on_path",
            "keys_space_on_check_box",
            "keys_space_on_boolean",
            "keys_space_after_undo",
            "keys_space_on_slider",
        ]
        .contains(&name)
    });
}

/// What stores no step does not ask for saving, not while the button is down
/// either.
#[test]
fn a_drag_without_a_step_does_not_ask_for_saving() {
    replay(6, |name| name.starts_with("saved_"));
}

#[test]
fn the_lock_row_of_the_menu_is_one_step() {
    replay(7, |name| name.starts_with("lock_"));
    replay(1, |name| name == "keys_arrow_on_check_box");
}

#[test]
fn keys_open_a_drop_down_list_and_choose_its_items() {
    replay(3, |name| name.ends_with("_drop_down"));
}

/// `HitDetector`: what may not be selected is not there for the pointer.
#[test]
fn a_press_on_a_control_that_may_not_be_selected_acts_as_beside_it() {
    replay(3, |name| name.contains("unselectable"));
}

#[test]
fn a_press_on_a_drop_down_list_switches_to_the_move_tool() {
    replay(7, |name| name.starts_with("drop_down_"));
}

/// `wrapMouseDraggedND`: only a text that is hit alone.
#[test]
fn the_text_tool_drags_a_text_that_is_alone() {
    replay(3, |name| name.starts_with("text_tool_"));
}

#[test]
fn the_script_of_a_button_runs_once_and_is_one_step() {
    replay(1, |name| name == "script_move_tool");
}

#[test]
fn the_button_script_runs_on_press_before_the_active_tool_handles_it() {
    replay(16, |name| name.starts_with("press_script_"));
}

fn scenario(name: &str) -> Json {
    let capture: Json = serde_json::from_str(CAPTURE).unwrap();
    let mut cases = capture["scenarios"].as_array().unwrap().iter();
    cases.find(|case| case["name"] == name).unwrap().clone()
}

/// The box takes the keyboard with its text selected, and not the space.
/// After Enter the input bar has the keyboard, not the box
/// (`GlobalKeyDispatcherD.handleEnter`); the recording has no such bar.
#[test]
fn the_space_bar_edits_the_selected_input_box() {
    let case = scenario("keys_on_input_box");
    let events = case["events"].as_array().unwrap();
    let mut h = window(&case);
    perform(&mut h, &events[0]);
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(h.state().input_box_edit.is_none());
    h.ctx.memory_mut(|memory| {
        let bar = memory.focused().unwrap();
        memory.surrender_focus(bar);
    });
    h.run();
    h.event(Event::Text(" ".into()));
    perform(&mut h, &events[1]);
    let edit = h.state().input_box_edit.as_ref().unwrap();
    assert_eq!((&*edit.label, &*edit.text), ("n", "1"));
    h.event(Event::Text("7".into()));
    h.key_press(egui::Key::Enter);
    h.run();
    let c = h.state().wb.construction();
    assert_eq!(c.numeric_value("c"), Some(7.0));
}

/// `CmdSelectObjects` gives an input box the keyboard whatever the tool is.
/// A press elsewhere ends the edit and keeps its text.
#[test]
fn a_script_edits_an_input_box_with_any_tool() {
    let case = scenario("focus_with_the_point_tool");
    let mut h = window(&case);
    assert_eq!(h.state().tool.tool(), Tool::Point);
    perform(&mut h, &case["events"][0]);
    let edit = h.state().input_box_edit.as_ref().unwrap();
    assert_eq!((&*edit.label, &*edit.text), ("n", "1"));
    h.event(Event::Text("8".into()));
    h.run();
    let origin = h.state().view.unwrap().0.min.egui();
    click(&mut h, origin + egui::vec2(500.0, 200.0));
    assert!(h.state().input_box_edit.is_none());
    let c = h.state().wb.construction();
    assert_eq!(c.numeric_value("c"), Some(8.0));
}

/// The first move outside is not checked against the threshold, a pan stops
/// at the edge (`wrapMouseExited`, `setMouseLocation`).
#[test]
fn a_drag_goes_on_outside_the_drawing() {
    replay(6, |name| name.starts_with("leave_"));
}

#[test]
fn arrows_leave_texts_and_pictures_in_place() {
    replay(4, |name| {
        [
            "keys_arrow_on_new_text",
            "keys_arrow_on_dependent_text",
            "keys_arrow_on_picture_in_background",
            "keys_arrow_on_picture_on_the_screen",
        ]
        .contains(&name)
    });
}

/// The recording leaves the point where the first move finds it, for every
/// drag with the Point tool. That move aside, Escape changes nothing: the
/// drag goes on to its end and is one step.
#[test]
fn a_drag_with_the_point_tool_goes_on_after_escape() {
    let case = scenario("escape_with_the_point_tool");
    let mut h = window(&case);
    let events = case["events"].as_array().unwrap();
    for event in events {
        perform(&mut h, event);
    }
    let mut found = Vec::new();
    compare(&h, &case["settled"], "at the end", &mut found);
    assert!(found.is_empty(), "{found:?}");
    let last = case["interaction"].as_array().unwrap().last().unwrap();
    let app = h.state();
    assert_eq!(last["undo_steps_added"], app.wb.undo_depth().0);
    assert_eq!(last["mode"], mode(app.tool.tool()));
}
