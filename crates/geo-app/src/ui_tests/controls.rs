//! Buttons, check boxes, input boxes and sliders under the real pointer. The
//! `control_` scenarios of `golden parity-scenarios` record what the reference
//! does with a press or a drag on each of them.

use super::ggbscript::{allow_scripts, numbers};
use super::*;
use crate::geom::ToEgui;
use geo_app_core::properties::Field;
use geo_kernel::kernel::control::{encode_text, CLICK, GGBSCRIPT};
use serde_json::Value as Json;

pub(super) const CAPTURE: &str =
    include_str!("../../../geo-mcp/tests/fixtures/parity_scenario_capture.json");
/// The origin of the recorded view, in its pixels.
const ORIGIN: (f64, f64) = (446.0, 373.5);

fn button_line(label: &str, caption: &str, script: &str) -> String {
    let fields = [caption, GGBSCRIPT, CLICK, script]
        .map(encode_text)
        .join(", ");
    format!("{label} = $button({fields})")
}

pub(super) fn mode(tool: Tool) -> i64 {
    match tool {
        Tool::Move => 0,
        Tool::Point => 1,
        Tool::Delete => 6,
        Tool::Segment => 15,
        Tool::Text => 17,
        Tool::Slider => 25,
        Tool::MoveRotate => 39,
        Tool::MoveView => 40,
        Tool::Locus => 47,
        Tool::Checkbox => 52,
        Tool::Button => 60,
        Tool::InputBox => 61,
        Tool::PenStroke => 62,
        other => panic!("{other:?}"),
    }
}

pub(super) const TOOLS: [Tool; 13] = [
    Tool::Move,
    Tool::Point,
    Tool::Delete,
    Tool::Segment,
    Tool::Text,
    Tool::Slider,
    Tool::MoveRotate,
    Tool::MoveView,
    Tool::Locus,
    Tool::Checkbox,
    Tool::Button,
    Tool::InputBox,
    Tool::PenStroke,
];

/// The canvas position of a recorded world position, on its pixel.
pub(super) fn pixel(pos: &Json) -> egui::Vec2 {
    let world = [0, 1].map(|n| pos[n].as_f64().unwrap());
    egui::vec2(
        (ORIGIN.0 + 50.0 * world[0]).round() as f32,
        (ORIGIN.1 - 50.0 * world[1]).round() as f32,
    )
}

pub(super) fn lock(h: &mut Harness<'_, App>, label: &str, field: Field, locked: &str) {
    let wb = &mut h.state_mut().wb;
    wb.edit_property(&[label.to_owned()], field, locked, None)
        .unwrap();
}

/// Gives the drawing the view of the recordings.
pub(super) fn recorded_view(h: &mut Harness<'_, App>) {
    let area = h.state().view.unwrap().0;
    h.state_mut().camera = Some(crate::view::Camera {
        cx: (f64::from(area.width()) / 2.0 - ORIGIN.0) / 50.0,
        cy: (ORIGIN.1 - f64::from(area.height()) / 2.0) / 50.0,
        xscale: 50.0,
        yscale: 50.0,
    });
}

/// Replays a recorded scenario and names what is different after it.
fn differences(case: &Json) -> Vec<String> {
    let mut h = harness("");
    for line in case["initial_script"].as_array().unwrap() {
        let line = line.as_str().unwrap();
        h.state_mut().wb.run_input_line(line).unwrap();
    }
    // a new check box is locked in the reference
    if h.state().wb.construction().id("b").is_some() {
        lock(&mut h, "b", Field::CheckboxFixed, "true");
    }
    h.run();
    let origin = h.state().view.unwrap().0;
    recorded_view(&mut h);
    let start = h.state().wb.undo_depth().0;
    let before = labels(&h).len();
    let tool = TOOLS
        .into_iter()
        .find(|&tool| case["tool_mode"] == mode(tool))
        .unwrap();
    h.state_mut().select_tool(tool);
    h.run();
    for event in case["events"].as_array().unwrap() {
        let kind = event["type"].as_str().unwrap();
        if kind == "lock" {
            let label = event["label"].as_str().unwrap();
            let (field, locked) = match label {
                "a" => (Field::SliderFixed, "true"),
                "b" => (Field::CheckboxFixed, "false"),
                _ => (Field::Fixed, "true"),
            };
            lock(&mut h, label, field, locked);
            h.run();
            continue;
        }
        let at = origin.min.egui() + pixel(&event["pos"]);
        let button = match event["right_click"] == true {
            true => PointerButton::Secondary,
            false => PointerButton::Primary,
        };
        match kind {
            "mouse_move" => moved(&mut h, at),
            "mouse_down" => {
                moved(&mut h, at);
                press(&mut h, at, true, button);
            }
            _ => press(&mut h, at, false, button),
        }
    }
    h.run();
    let app = h.state();
    let c = app.wb.construction();
    let last = case["interaction"].as_array().unwrap().last().unwrap();
    let mut found = Vec::new();
    let mut check = |what: String, ours: Json, recorded: &Json| {
        if ours != *recorded {
            found.push(format!("{what} is {ours}, recorded {recorded}"));
        }
    };
    // the window that a click of the Checkbox tool opens keeps the tool here
    if case["tool_mode"] != mode(Tool::Checkbox) {
        check(
            "the tool".into(),
            mode(app.tool.tool()).into(),
            &last["mode"],
        );
    }
    let selected: Vec<_> = app
        .selected_ids()
        .into_iter()
        .map(|id| c.label(id).to_owned())
        .collect();
    // what a click leaves selected where the reference selects nothing, and
    // the slider that the Locus tool waits with, are other questions
    if last["selection"] != serde_json::json!([]) && last["mode"] != mode(Tool::Locus) {
        check("the selection".into(), selected.into(), &last["selection"]);
    }
    let steps = app.wb.undo_depth().0 - start;
    check("steps".into(), steps.into(), &last["undo_steps_added"]);
    let settled = case["settled"].as_object().unwrap();
    let made = labels(&h).len() as i64 - before as i64;
    let recorded = settled.len() as i64 - case["initial"].as_object().unwrap().len() as i64;
    check(
        "the count of new objects".into(),
        made.into(),
        &recorded.into(),
    );
    for (label, object) in settled {
        let Some(id) = c.id(label) else {
            check(label.clone(), "gone".into(), &"there".into());
            continue;
        };
        match c.value(id) {
            Value::Bool(value) => check(label.clone(), value.into(), &object["value"]),
            Value::Number(value) => {
                let recorded = object["value"].as_f64().unwrap();
                if (value - recorded).abs() > 1e-9 {
                    check(label.clone(), value.into(), &object["value"]);
                }
            }
            _ => {}
        }
        if object["place"].is_null() {
            continue;
        }
        let place = if c.kind(id) == geo_kernel::Kind::Number {
            if !geo_app_core::hit::is_slider(c, id) {
                continue;
            }
            let (x, y) = c.slider_position(id, c.slider_style(id));
            [x, y]
        } else if let Some((x, y)) = c.checkbox_position(id) {
            [x, y]
        } else {
            let view = crate::view::Camera::STANDARD.transform(800.0, 600.0);
            geo_app_core::widget::screen_position(c, id, &view)
        };
        for (ours, recorded) in place.into_iter().zip(object["place"].as_array().unwrap()) {
            if (ours - recorded.as_f64().unwrap()).abs() > 1e-6 {
                check(format!("the place of {label}"), ours.into(), recorded);
            }
        }
    }
    found
}

/// Replays the recorded scenarios whose names `chosen` takes.
fn replay(count: usize, chosen: impl Fn(&str) -> bool) {
    let capture: Json = serde_json::from_str(CAPTURE).unwrap();
    let mut replayed = 0;
    let mut found = Vec::new();
    for case in capture["scenarios"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let Some(name) = name.strip_prefix("control_").filter(|name| chosen(name)) else {
            continue;
        };
        replayed += 1;
        let different = differences(case);
        found.extend(different.into_iter().map(|line| format!("{name}: {line}")));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    assert_eq!(replayed, count);
}

/// The canvas position of the button `label`, a few pixels inside it.
fn on_button(h: &Harness<'_, App>, label: &str) -> Pos2 {
    let c = h.state().wb.construction();
    let [x, y, ..] = c.button_rect(c.id(label).unwrap());
    h.state().view.unwrap().0.min.egui() + egui::vec2(x as f32 + 5.0, y as f32 + 5.0)
}

#[test]
fn every_button_of_a_page_with_twenty_is_there_and_runs_its_script() {
    let mut script = "a = 0\nb = 0".to_owned();
    for n in 1..=20 {
        let line = button_line(
            &format!("k{n}"),
            &format!("Go {n}"),
            &format!("SetValue(a, {n})"),
        );
        script.push_str(&format!("\n{line}"));
    }
    // two that lie over the first one
    let over = button_line("over", "Over", "SetValue(b, 1)");
    let top = button_line("top", "Top", "SetValue(b, 2)");
    let mut h = harness(&format!("{script}\n{over}\n{top}"));
    for n in 2..=20 {
        let line = format!("SetCoords(k{n}, {}, {})", 200 * (n % 4), 60 + 60 * (n / 4));
        h.state_mut().wb.run_input_line(&line).unwrap();
    }
    h.run();
    allow_scripts(&mut h);
    for n in [1, 17, 20] {
        let at = on_button(&h, &format!("k{n}"));
        let name = format!("Go {n}");
        // the list of objects has a button of that name too
        let mut nodes = h.query_all_by_role_and_label(egui::accesskit::Role::Button, &name);
        assert!(nodes.any(|node| node.rect().contains(at)), "{n}");
    }
    for n in [17, 20] {
        let at = on_button(&h, &format!("k{n}"));
        click(&mut h, at);
        assert_eq!(numbers(&h, ["a"]), [f64::from(n)]);
    }
    // the button made last is on top
    let at = on_button(&h, "top");
    click(&mut h, at);
    assert_eq!(numbers(&h, ["a", "b"]), [20.0, 2.0]);
}

#[test]
fn a_right_click_leaves_a_locked_check_box_alone() {
    replay(2, |name| name.ends_with("click_locked_check_box"));
}

#[test]
fn a_press_on_a_control_switches_to_the_move_tool() {
    replay(17, |name| !name.contains("click") && !name.contains("drag"));
}

/// The first press on a button runs its script, whatever the tool was.
#[test]
fn a_button_pressed_with_the_point_tool_runs_its_script_once() {
    let line = button_line("k", "Go", "SetValue(a, a + 1)");
    let mut h = harness(&format!("a = 0\n{line}"));
    allow_scripts(&mut h);
    h.state_mut().select_tool(Tool::Point);
    h.run();
    let at = on_button(&h, "k");
    for n in 1..=2 {
        click(&mut h, at);
        assert_eq!(numbers(&h, ["a"]), [f64::from(n)]);
        assert_eq!(h.state().tool.tool(), Tool::Move);
        assert_eq!(labels(&h), ["a", "k"]);
    }
}

#[test]
fn the_right_button_and_the_tool_of_a_control_move_it_when_it_is_locked() {
    replay(15, |name| name.contains("drag"));
}

/// The Text tool drags a text as the Move tool does (`wrapMouseDraggedND`).
#[test]
fn the_text_tool_drags_a_text() {
    let mut h = harness("t = \"hello\"\n$textProperties(t, -, -, -, -, -, screen, 300, 200)");
    h.state_mut().select_tool(Tool::Text);
    h.run();
    let from = h.state().view.unwrap().0.min.egui() + egui::vec2(305.0, 195.0);
    let to = from + egui::vec2(40.0, 24.0);
    moved(&mut h, from);
    press(&mut h, from, true, PointerButton::Primary);
    for step in 1..=6 {
        moved(&mut h, from + (to - from) * step as f32 / 6.0);
    }
    press(&mut h, to, false, PointerButton::Primary);
    h.run();
    let app = h.state();
    let c = app.wb.construction();
    let style = c.text_presentation(c.id("t").unwrap()).unwrap();
    let place = geo_kernel::kernel::text::TextPosition::Screen { x: 340.0, y: 224.0 };
    assert_eq!(style.position, place);
    assert_eq!(app.tool.tool(), Tool::Text);
    assert_eq!(app.selected_ids().len(), 1);
    assert_eq!(labels(&h), ["t"]);
}

/// `CheckboxCreationDialog` stays open with what it has while the drawing is
/// used, also when the press is on a control.
#[test]
fn a_press_on_a_control_keeps_the_open_check_box_dialog() {
    let line = button_line("k", "Go", "SetValue(a, a + 1)");
    let mut h = harness(&format!("a = 0\n{line}"));
    h.state_mut().select_tool(Tool::Checkbox);
    h.run();
    let corner = h.state().view.unwrap().0.min.egui();
    click(&mut h, corner + egui::vec2(100.0, 300.0));
    assert!(h.state().tool.control_request().is_some());
    let at = on_button(&h, "k");
    click(&mut h, at);
    assert_eq!(h.state().tool.tool(), Tool::Checkbox);
    assert!(h.state().tool.control_request().is_some());
    assert_eq!(h.state().checkbox_targets, ["k"]);
}

/// The editor of an input box takes the pointer itself: a drag in it selects
/// text and leaves the box in place.
#[test]
fn a_drag_in_the_open_editor_of_an_input_box_leaves_the_box() {
    let mut h = harness("");
    for line in ["c = 12345678", "n = InputBox(c)", "SetCoords(n, 200, 400)"] {
        h.state_mut().wb.run_input_line(line).unwrap();
    }
    h.run();
    let place = |h: &Harness<'_, App>| {
        let c = h.state().wb.construction();
        c.input_box_rect(c.id("n").unwrap())
    };
    let before = (place(&h), h.state().wb.undo_depth());
    let [x, y, _, height] = before.0;
    let corner = h.state().view.unwrap().0.min.egui();
    let at = corner + egui::vec2(x as f32 + 10.0, (y + height / 2.0) as f32);
    click(&mut h, at);
    assert!(h.state().input_box_edit.is_some());
    // later than a double click
    h.run_steps(60);
    drag(&mut h, at, at + egui::vec2(60.0, 0.0));
    assert!(h.state().input_box_edit.is_some());
    assert_eq!((place(&h), h.state().wb.undo_depth()), before);
}

/// The button over the drawing gives a right click on to the menu
/// (`processRightReleased`).
#[test]
fn a_right_click_on_a_button_opens_its_menu_with_the_move_tool() {
    let line = button_line("k", "Go", "SetValue(a, a + 1)");
    let mut h = harness(&format!("a = 0\n{line}"));
    allow_scripts(&mut h);
    let at = on_button(&h, "k");
    moved(&mut h, at);
    press(&mut h, at, true, PointerButton::Secondary);
    press(&mut h, at, false, PointerButton::Secondary);
    h.run();
    assert_eq!(numbers(&h, ["a"]), [0.0]);
    let rows = h.state().context_menu_items();
    let lock = geo_app_core::context_menu::MenuItem::Fixed;
    assert!(rows.contains(&(lock, Some(false))), "{rows:?}");
}

/// `GColor.darker` gives an opaque colour, also for a background that is not.
#[test]
fn a_pressed_button_with_a_transparent_background_is_opaque() {
    let mut h = harness(&button_line("k", "Go", ""));
    let line = "SetBackgroundColor(k, \"#80FF0000\")";
    h.state_mut().wb.run_input_line(line).unwrap();
    h.run();
    let at = on_button(&h, "k");
    let fills = |h: &Harness<'_, App>| -> Vec<egui::Color32> {
        let shapes = h
            .output()
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Path(path)
                    if path.closed && shape.shape.visual_bounding_rect().contains(at) =>
                {
                    Some(path.fill)
                }
                _ => None,
            });
        shapes.collect()
    };
    let dark = egui::Color32::from_rgb(178, 0, 0);
    assert!(!fills(&h).contains(&dark));
    moved(&mut h, at);
    press(&mut h, at, true, PointerButton::Primary);
    h.run();
    assert!(fills(&h).contains(&dark), "{:?}", fills(&h));
}
