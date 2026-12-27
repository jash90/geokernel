//! GGBScript in the window: the consent to the scripts of a file, a button
//! that runs its click script, a slider whose update script follows and an
//! input box whose submitted text reaches its script.

use super::{
    at, click, drag, harness, labels, redo, undo, ALGEBRA_WIDTH, SPLITTER, TOOLBAR_HEIGHT,
};
use crate::geom::ToEgui;
use eframe::egui;
use egui_kittest::kittest::Queryable;
use geo_app_core::text::{self, Label};
use geo_app_core::workbench::Consent;
use geo_kernel::kernel::control::{encode_text, CLICK, GGBSCRIPT, UPDATE};
use geo_kernel::Value;

/// `$button(caption, language, event, text)`.
fn button(label: &str, caption: &str, script: &str) -> String {
    let fields = [caption, GGBSCRIPT, CLICK, script]
        .map(encode_text)
        .join(", ");
    format!("{label} = $button({fields})")
}

/// `$objectScripts(label, language, event, text)`.
fn object_script(label: &str, script: &str) -> String {
    let fields = [label, GGBSCRIPT, UPDATE, script]
        .map(encode_text)
        .join(", ");
    format!("$objectScripts({fields})")
}

pub(super) fn numbers<const N: usize>(
    h: &egui_kittest::Harness<'_, crate::app::App>,
    labels: [&str; N],
) -> [f64; N] {
    let c = h.state().wb.construction();
    labels.map(|label| match c.value(c.id(label).expect("the object")) {
        Value::Number(v) => v,
        other => panic!("`{label}` is {other:?}"),
    })
}

pub(super) fn allow_scripts(h: &mut egui_kittest::Harness<'_, crate::app::App>) {
    h.get_by_label(text::label(Label::ScriptsRun)).click();
    h.run();
}

#[test]
fn the_scripts_of_a_file_wait_for_the_consent_of_the_user() {
    let script = format!(
        "a = 1\nb = 0\n{}",
        button("btn", "Run", "SetValue(a, a + 1)\nSetValue(b, 2 a)")
    );
    let mut h = harness(&script);
    assert!(h.state().wb.has_scripts());
    assert_eq!(h.state().wb.script_consent(), Consent::Undecided);
    let origin = h.state().view.unwrap().0.min.egui();
    let on_button = origin + egui::vec2(18.0, 14.0);
    // Before the consent the button is inert.
    click(&mut h, on_button);
    assert_eq!(numbers(&h, ["a", "b"]), [1.0, 0.0]);
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
    allow_scripts(&mut h);
    assert_eq!(h.state().wb.script_consent(), Consent::Allowed);
    click(&mut h, on_button);
    assert_eq!(numbers(&h, ["a", "b"]), [2.0, 4.0]);
    // The click and what its script changed are one undo step.
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    undo(&mut h);
    assert_eq!(numbers(&h, ["a", "b"]), [1.0, 0.0]);
    redo(&mut h);
    assert_eq!(numbers(&h, ["a", "b"]), [2.0, 4.0]);
}

#[test]
fn graphics_views_alone_ask_about_the_scripts() {
    let script = format!("a = 1\n{}", button("btn", "Run", "SetValue(a, 2)"));
    let mut h = harness(&script);
    h.state_mut().show_panel(geo_app_core::dock::ALGEBRA, false);
    h.run();
    assert_eq!(h.state().wb.script_consent(), Consent::Undecided);
    allow_scripts(&mut h);
    assert_eq!(h.state().wb.script_consent(), Consent::Allowed);
    assert!(h.query_by_label(text::label(Label::ScriptsRun)).is_none());
}

#[test]
fn a_docked_view_shows_the_question_while_the_active_one_has_its_own_window() {
    use geo_app_core::dock::{ALGEBRA, GRAPHICS, GRAPHICS_2};
    let script = format!("a = 1\n{}", button("btn", "Run", "SetValue(a, 2)"));
    let mut h = harness(&script);
    let app = h.state_mut();
    app.show_panel(GRAPHICS_2, true);
    app.show_panel(ALGEBRA, false);
    app.set_panel_in_frame(GRAPHICS, true);
    h.run();
    assert_eq!(
        h.state().wb.active_view(),
        geo_app_core::views::ViewId::First
    );
    let question = h.get_by_label(text::label(Label::ScriptsRun)).rect();
    assert!(
        question.top() > TOOLBAR_HEIGHT,
        "{question:?} is over the toolbar"
    );
}

#[test]
fn refusing_the_scripts_keeps_them_as_data() {
    let script = format!("a = 1\n{}", button("btn", "Run", "SetValue(a, 5)"));
    let mut h = harness(&script);
    let origin = h.state().view.unwrap().0.min.egui();
    h.get_by_label(text::label(Label::ScriptsDontRun)).click();
    h.run();
    assert_eq!(h.state().wb.script_consent(), Consent::Refused);
    click(&mut h, origin + egui::vec2(18.0, 14.0));
    assert_eq!(numbers(&h, ["a"]), [1.0]);
    // The question is not asked again for this document.
    assert!(h.query_by_label(text::label(Label::ScriptsRun)).is_none());
    // The script is still with the document, saved with the file.
    let c = h.state().wb.construction();
    assert_eq!(
        c.ggbscript("btn", CLICK).map(|script| script.text.as_str()),
        Some("SetValue(a, 5)")
    );
    assert!(h.state().wb.snapshot_text().contains("$button("));
}

#[test]
fn a_changed_slider_runs_its_update_script_within_the_step_of_the_drag() {
    let script = format!(
        "a = Slider(0, 8, 0.5)\nb = 2 a\nc = 0\n{}",
        object_script("a", "SetValue(c, 10 a)")
    );
    let mut h = harness(&script);
    allow_scripts(&mut h);
    let from = at(ALGEBRA_WIDTH + SPLITTER + 38.0, TOOLBAR_HEIGHT + 58.0);
    drag(&mut h, from, from + egui::vec2(94.0, 0.0));
    assert_eq!(numbers(&h, ["a", "b", "c"]), [4.0, 8.0, 40.0]);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    undo(&mut h);
    assert_eq!(numbers(&h, ["a", "b", "c"]), [0.0, 0.0, 0.0]);
    redo(&mut h);
    assert_eq!(numbers(&h, ["a", "b", "c"]), [4.0, 8.0, 40.0]);
    // The journal holds what the script changed.
    assert!(h.state().wb.snapshot_text().contains("SetValue(c, 40)"));
}

#[test]
fn a_failing_update_script_is_reported_once() {
    let script = format!(
        "a = Slider(0, 8, 0.5)\n{}",
        object_script("a", "SetValue(nope, 1)")
    );
    let mut h = harness(&script);
    allow_scripts(&mut h);
    let from = at(ALGEBRA_WIDTH + SPLITTER + 38.0, TOOLBAR_HEIGHT + 58.0);
    drag(&mut h, from, from + egui::vec2(47.0, 0.0));
    assert!(
        h.state()
            .wb
            .notice
            .as_deref()
            .is_some_and(|notice| notice.contains("Nieznana zmienna `nope`")),
        "{:?}",
        h.state().wb.notice
    );
    // The drag is still one step.
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
}

#[test]
fn symbolic_editor_keys_run_change_before_the_input_is_submitted() {
    let fields = [
        "Value",
        GGBSCRIPT,
        "change",
        "SetValue(n, n + 1)\nSetValue(t, \"%0:%1:%2\")",
        GGBSCRIPT,
        CLICK,
        "SetValue(n, n + 100)",
    ]
    .map(encode_text)
    .join(", ");
    let mut h = harness(&format!(
        "a = 1\nn = 0\nt = \"\"\nfield = $inputBox(a, {fields})\n$symbolic(field, true)"
    ));
    allow_scripts(&mut h);
    let c = h.state().wb.construction();
    let [x, y, ..] = c.input_box_rect(c.id("field").unwrap());
    click(
        &mut h,
        at(
            ALGEBRA_WIDTH + SPLITTER + x as f32 + 10.0,
            TOOLBAR_HEIGHT + y as f32 + 13.0,
        ),
    );
    for (count, (key, expected)) in [
        ("5", "field:5:true"),
        ("+", "field:5+:false"),
        ("2", "field:5+2:true"),
    ]
    .into_iter()
    .enumerate()
    {
        h.input_mut().events.push(egui::Event::Text(key.into()));
        h.step();
        h.run();
        assert_eq!(numbers(&h, ["a", "n"]), [1.0, count as f64 + 1.0]);
        let c = h.state().wb.construction();
        assert_eq!(c.text(c.id("t").unwrap()), Some(expected));
    }
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(numbers(&h, ["a", "n"]), [7.0, 3.0]);
    undo(&mut h);
    assert_eq!(numbers(&h, ["a", "n"]), [1.0, 0.0]);
}

fn editing_with_script(
    initial: &str,
    change: &str,
) -> egui_kittest::Harness<'static, crate::app::App> {
    let fields = ["Value", GGBSCRIPT, "change", change]
        .map(encode_text)
        .join(", ");
    let mut h = harness(&format!(
        "{initial}\nfield = $inputBox(a, {fields})\n$symbolic(field, true)"
    ));
    allow_scripts(&mut h);
    let c = h.state().wb.construction();
    let [x, y, ..] = c.input_box_rect(c.id("field").unwrap());
    click(
        &mut h,
        at(
            ALGEBRA_WIDTH + SPLITTER + x as f32 + 10.0,
            TOOLBAR_HEIGHT + y as f32 + 13.0,
        ),
    );
    h
}

#[test]
fn the_window_delivers_the_keys_of_the_reference_math_field() {
    // Each expected snapshot comes from pressing keys on MathFieldInternal.
    // The test drives the physical keys, never the recorded draft.
    let recording: serde_json::Value =
        serde_json::from_str(include_str!("../../../../golden/scriptevents/typing.json")).unwrap();
    let cases = recording["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let initial = case["script"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        let steps = case["steps"].as_array().unwrap();
        let change = steps[2]["text"].as_str().unwrap();
        let mut h = editing_with_script(&initial, change);
        for (index, step) in steps.iter().enumerate().skip(3) {
            let press = step["key"]
                .as_str()
                .unwrap_or_else(|| step["action"].as_str().unwrap());
            match press {
                "undo" => undo(&mut h),
                "redo" => redo(&mut h),
                "editor_submit" => h.key_press(egui::Key::Enter),
                "Backspace" => h.key_press(egui::Key::Backspace),
                "Delete" => h.key_press(egui::Key::Delete),
                "Left" => h.key_press(egui::Key::ArrowLeft),
                "Right" => h.key_press(egui::Key::ArrowRight),
                input => {
                    h.input_mut().events.push(egui::Event::Text(input.into()));
                    h.step();
                }
            }
            h.run();
            let expected = &case["snapshots"][index];
            let message = format!("{} {index} {press}", case["id"]);
            assert_eq!(
                numbers(&h, ["n"])[0],
                expected["n"]["value"].as_f64().unwrap(),
                "{message}"
            );
            let c = h.state().wb.construction();
            let a = c.id("a").unwrap();
            assert_eq!(
                c.kind(a).to_string(),
                expected["a"]["type"].as_str().unwrap(),
                "{message}"
            );
            let Value::Number(value) = c.value(a) else {
                panic!("{message}: {:?}", c.value(a))
            };
            assert!(
                (value - expected["a"]["value"].as_f64().unwrap()).abs() < 1e-9,
                "{message}: {value}"
            );
            assert_eq!(
                c.text(c.id("T").unwrap()),
                expected["T"]["text"].as_str(),
                "{message}"
            );
            assert_eq!(
                c.value(c.id("ok").unwrap()),
                Value::Bool(expected["ok"]["value"].as_bool().unwrap()),
                "{message}"
            );
        }
    }
}

#[test]
fn several_keys_in_one_frame_deliver_the_intermediate_drafts() {
    let mut h = editing_with_script(
        "a = 5\nn = 0\nT = \"\"",
        "SetValue(T, T + \"[%1]\")\nSetValue(n, n + 1)",
    );
    // The selection is replaced with the very same value on the first key.
    for key in ["5", "+", "2"] {
        h.input_mut().events.push(egui::Event::Text(key.into()));
    }
    h.step();
    h.run();
    assert_eq!(numbers(&h, ["a", "n"]), [5.0, 3.0]);
    let c = h.state().wb.construction();
    assert_eq!(c.text(c.id("T").unwrap()), Some("[5][5+][5+2]"));
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(numbers(&h, ["a", "n"]), [7.0, 3.0]);
}

#[test]
fn a_change_script_can_delete_or_rename_its_editor() {
    for script in ["Delete(field)", "Rename(field, \"other\")"] {
        let mut h = editing_with_script("a = 1", script);
        h.input_mut().events.push(egui::Event::Text("5".into()));
        h.step();
        h.run();
        assert!(h.state().wb.construction().id("field").is_none());
        let renamed = script.starts_with("Rename");
        assert_eq!(
            h.state()
                .input_box_edit
                .as_ref()
                .map(|edit| edit.label.as_str()),
            renamed.then_some("other")
        );
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(numbers(&h, ["a"]), [if renamed { 5.0 } else { 1.0 }]);
    }
}

#[test]
fn the_submitted_text_of_an_input_box_is_the_argument_of_its_click_script() {
    let fields = ["Value", GGBSCRIPT, CLICK, "SetValue(a, %0 + 1)"]
        .map(encode_text)
        .join(", ");
    let mut h = harness(&format!("a = 1\nfield = $inputBox(a, {fields})"));
    allow_scripts(&mut h);
    let c = h.state().wb.construction();
    let [x, y, ..] = c.input_box_rect(c.id("field").unwrap());
    let pos = at(
        ALGEBRA_WIDTH + SPLITTER + x as f32 + 10.0,
        TOOLBAR_HEIGHT + y as f32 + 13.0,
    );
    click(&mut h, pos);
    h.input_mut().events.push(egui::Event::Text("5".into()));
    h.step();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(numbers(&h, ["a"]), [6.0]);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    undo(&mut h);
    assert_eq!(numbers(&h, ["a"]), [1.0]);
}

#[test]
fn enter_in_an_unchanged_input_box_runs_the_update_scripts_of_its_object() {
    let script = format!(
        "a = 1\nc = 0\nfield = $inputBox(a, _)\n{}",
        object_script("a", "SetValue(c, c + 1)")
    );
    let mut h = harness(&script);
    allow_scripts(&mut h);
    let c = h.state().wb.construction();
    let [x, y, ..] = c.input_box_rect(c.id("field").unwrap());
    let pos = at(
        ALGEBRA_WIDTH + SPLITTER + x as f32 + 10.0,
        TOOLBAR_HEIGHT + y as f32 + 13.0,
    );
    click(&mut h, pos);
    h.key_press(egui::Key::Enter);
    h.run();
    // `keyReleased` hands the same text to `a` (`updateLinkedGeo`).
    assert_eq!(numbers(&h, ["a", "c"]), [1.0, 1.0]);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    undo(&mut h);
    assert_eq!(numbers(&h, ["a", "c"]), [1.0, 0.0]);
}

/// A script may delete what the pointer holds, or objects before it: the
/// drag and the click end without touching what is gone. What a script does
/// in a drag stays when the drag is undone, and a drag that loses its object
/// is no step (recorded for `Delete` and `Rename`).
#[test]
fn a_script_may_delete_the_object_under_the_pointer() {
    for (script, steps, left) in [
        ("Delete(a)", 1, &["c", "P"][..]),
        ("Delete(P)", 0, &["c", "a"]),
        ("Delete(c)", 1, &["a", "P"]),
        ("Rename(c, \"longer\")", 1, &["longer", "a", "P"]),
    ] {
        // the point and the slider each delete or rename objects in a drag
        let source = format!(
            "c = 0\na = Slider(0, 8, 0.5)\nP = (1, 1)\n{}\n{}",
            object_script("a", script),
            object_script("P", script),
        );
        let mut h = harness(&source);
        allow_scripts(&mut h);
        let (rect, transform) = h.state().view.unwrap();
        let (x, y) = transform.world_to_screen(1.0, 1.0);
        let on_point = rect.min.egui() + egui::vec2(x as f32, y as f32);
        drag(&mut h, on_point, on_point + egui::vec2(60.0, 30.0));
        assert!(!h.state().wb.gesture_open(), "{script}");
        assert_eq!(h.state().wb.undo_depth(), (steps, 0), "{script}");
        let from = at(ALGEBRA_WIDTH + SPLITTER + 38.0, TOOLBAR_HEIGHT + 58.0);
        drag(&mut h, from, from + egui::vec2(94.0, 0.0));
        assert!(!h.state().wb.gesture_open(), "{script}");
        // The second drag can address an object deleted by the first, and so
        // can the scripts that an undo runs. Acknowledge the script error
        // before sending keyboard shortcuts.
        let acknowledge = |h: &mut egui_kittest::Harness<'_, crate::app::App>| {
            if h.state().wb.script_error().is_some() {
                h.get_by_label("OK").click();
                h.run();
            }
        };
        acknowledge(&mut h);
        while h.state().wb.can_undo() {
            let before = h.state().wb.undo_depth().0;
            undo(&mut h);
            acknowledge(&mut h);
            assert!(h.state().wb.undo_depth().0 < before, "{script}");
        }
        assert_eq!(labels(&h), left, "{script}");
    }
    let source = format!(
        "P = (1, 1)\n{}",
        ["P", GGBSCRIPT, CLICK, "Delete(P)"]
            .map(encode_text)
            .join(", ")
    )
    .replacen('\n', "\n$objectScripts(", 1)
        + ")";
    let mut h = harness(&source);
    allow_scripts(&mut h);
    let (rect, transform) = h.state().view.unwrap();
    let (x, y) = transform.world_to_screen(1.0, 1.0);
    let on_point = rect.min.egui() + egui::vec2(x as f32, y as f32);
    click(&mut h, on_point);
    assert!(h.state().wb.construction().id("P").is_none());
    undo(&mut h);
    assert!(h.state().wb.construction().id("P").is_some());
}

/// A checkbox and an input box may delete themselves.
#[test]
fn a_control_may_delete_itself() {
    let mut h = harness(&format!(
        "b = $checkBox(false, _)\nw = 1\n{}",
        object_script("b", "Delete(b)")
    ));
    allow_scripts(&mut h);
    let id = h.state().wb.construction().id("b").unwrap();
    assert!(h.state_mut().wb.set_boolean(id, true));
    h.run();
    assert!(h.state().wb.construction().id("b").is_none());
    let fields = ["Value", GGBSCRIPT, CLICK, "Delete(field)\nDelete(a)"]
        .map(encode_text)
        .join(", ");
    let mut h = harness(&format!("a = 1\nfield = $inputBox(a, {fields})"));
    allow_scripts(&mut h);
    let c = h.state().wb.construction();
    let [x, y, ..] = c.input_box_rect(c.id("field").unwrap());
    let pos = at(
        ALGEBRA_WIDTH + SPLITTER + x as f32 + 10.0,
        TOOLBAR_HEIGHT + y as f32 + 13.0,
    );
    click(&mut h, pos);
    h.input_mut().events.push(egui::Event::Text("5".into()));
    h.step();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(h.state().wb.construction().id("a").is_none());
    undo(&mut h);
    assert_eq!(numbers(&h, ["a"]), [1.0]);
}

fn open_scripts(h: &mut egui_kittest::Harness<'_, crate::app::App>, label: &str) {
    let id = h.state().wb.construction().id(label).unwrap();
    h.state_mut().open_properties(id);
    h.run();
    h.get_by_label("Skrypty").click();
    h.run();
}

#[test]
fn the_properties_edit_a_script_as_one_undo_step() {
    let mut h = harness("a = 1\nA = (1, 1)");
    open_scripts(&mut h, "A");
    h.get_by_label("Skrypt GeoGebry").focus();
    h.run();
    h.input_mut()
        .events
        .push(egui::Event::Text("SetValue(a, 5)".into()));
    h.run();
    assert!(!h.state().wb.has_scripts());
    h.get_by_label("Zapisz skrypt").click();
    h.run();
    let text = |h: &egui_kittest::Harness<'_, crate::app::App>| {
        let c = h.state().wb.construction();
        c.ggbscript("A", CLICK).map(|script| script.text.clone())
    };
    assert_eq!(text(&h).as_deref(), Some("SetValue(a, 5)"));
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    // A script written here waits for the consent like one of a file.
    assert_eq!(h.state().wb.script_consent(), Consent::Undecided);
    h.get_by_label("Cofnij zmianę").click();
    h.run();
    assert_eq!(text(&h), None);
    h.get_by_label("Ponów zmianę").click();
    h.run();
    assert_eq!(text(&h).as_deref(), Some("SetValue(a, 5)"));
    h.state_mut().wb.set_scripts_allowed(true);
    h.state_mut().wb.click("A", None).unwrap();
    assert_eq!(numbers(&h, ["a"]), [5.0]);
}

#[test]
fn a_javascript_script_is_edited_and_never_run() {
    let fields = ["A", "javascript", CLICK, "alert(1)"]
        .map(encode_text)
        .join(", ");
    let mut h = harness(&format!("a = 1\nA = (1, 1)\n$objectScripts({fields})"));
    open_scripts(&mut h, "A");
    h.get_by_label("Skrypt JavaScript nie jest uruchamiany.");
    h.get_by_label("Skrypt JavaScript");
    // an edit keeps the language of the script
    h.state_mut()
        .wb
        .edit_script("A", CLICK, "SetValue(a, 2)")
        .unwrap();
    assert_eq!(
        h.state().wb.object_script("A", CLICK),
        geo_app_core::workbench::ObjectScript::Other("SetValue(a, 2)")
    );
    h.state_mut().wb.set_scripts_allowed(true);
    assert!(!h.state_mut().wb.click("A", None).unwrap());
    assert_eq!(numbers(&h, ["a"]), [1.0]);
}

/// `DrawButtonWidget`: a saved fixed size, and the size of a caption in a
/// larger saved font.
#[test]
fn a_button_keeps_its_saved_size_and_font() {
    let file = r#"<geogebra format="5.0"><construction>
        <element type="button" label="b"><caption val="Go"/><show object="true" label="true"/>
        <labelOffset x="40" y="60"/><dimensions width="120" height="40"/><fixedSize val="true"/></element>
        <element type="button" label="c"><caption val="Stop"/><show object="true" label="true"/>
        <labelOffset x="40" y="160"/><font serif="false" sizeM="2" style="0"/></element>
        <element type="button" label="d"><caption val="Stop"/><show object="true" label="true"/>
        <labelOffset x="40" y="260"/></element>
        </construction></geogebra>"#;
    let mut h = harness("");
    h.state_mut()
        .wb
        .load_bytes(file.as_bytes(), "buttons")
        .unwrap();
    h.run();
    // the canvas buttons, below one another, right of the algebra view
    let size = |h: &egui_kittest::Harness<'_, crate::app::App>, caption: &str, n: usize| {
        let mut rects: Vec<_> = h
            .get_all_by_label(caption)
            .map(|node| node.rect())
            .filter(|rect| rect.min.x > ALGEBRA_WIDTH)
            .collect();
        rects.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
        rects[n].size()
    };
    assert_eq!(size(&h, "Go", 0), egui::vec2(120.0, 40.0));
    let c = h.state().wb.construction();
    let button = c.id("b").unwrap();
    let view = crate::view::Camera::STANDARD.transform(800.0, 600.0);
    let reach = geo_app_core::hit::Reach::square(4.0);
    assert_eq!(
        geo_app_core::hit::hit(c, button, &view, (155.0, 80.0), 4.0, &reach),
        Some(geo_app_core::hit::HitType::Filling)
    );
    assert_eq!(
        geo_app_core::hit::hit(c, button, &view, (161.0, 80.0), 4.0, &reach),
        None
    );
    let (large, plain) = (size(&h, "Stop", 0), size(&h, "Stop", 1));
    assert!(
        large.x > plain.x && large.y > plain.y,
        "{large:?} {plain:?}"
    );
}

#[test]
fn a_typed_set_perspective_opens_the_toolbar_dialog_and_exam_does_nothing() {
    let mut h = harness("a = 1");
    for (line, opens) in [
        ("SetPerspective(\"exam\")", false),
        ("SetPerspective(\"customize:\")", true),
    ] {
        h.state_mut().input = line.into();
        h.state_mut().submit_input();
        h.run();
        assert_eq!(h.state().input_error, None, "{line}");
        assert_eq!(
            matches!(
                h.state().tool_dialog,
                Some(geo_app_core::tool_dialog::Dialog::Toolbar(_))
            ),
            opens,
            "{line}"
        );
    }
}

#[test]
fn each_failing_line_gets_its_own_dialog_and_the_script_continues() {
    let source = "SetValue(missing,1)\n".repeat(6) + "SetValue(a,7)";
    let mut h = harness(&format!("a=1\nb=0\n{}", button("btn", "Run", &source)));
    allow_scripts(&mut h);
    let at = h.state().view.unwrap().0.min.egui() + egui::vec2(18.0, 14.0);
    click(&mut h, at);
    assert_eq!(numbers(&h, ["a", "b"]), [7.0, 0.0]);
    for line in 1..=6 {
        let error = h.state().wb.script_error().unwrap();
        assert!(
            error.contains(&format!("wierszu {line} obiektu `btn`")),
            "{error}"
        );
        h.get_by_label("OK").click();
        h.run();
    }
    assert!(h.state().wb.script_error().is_none());
    assert!(h.state().wb.notice.is_none());
}

#[test]
fn a_picture_only_button_paints_and_clicks_across_the_enlarged_box() {
    let mut h = harness(&format!("a = 1\n{}", button("btn", "", "SetValue(a, 7)")));
    let png = geo_kernel::kernel::image::encode_png(96, 48, &[140; 96 * 48 * 3]).unwrap();
    h.state_mut()
        .wb
        .set_fill_image(&["btn".into()], 0, png)
        .unwrap();
    h.run();
    allow_scripts(&mut h);
    let origin = h.state().view.unwrap().0.min.egui();
    let c = h.state().wb.construction();
    let id = c.id("btn").unwrap();
    let look = geo_app_core::widget::Look::of(c, None, id);
    assert_eq!(look.button_caption(c, id), "");
    assert_eq!(look.button_rect(c, id), [0., 0., 116., 59.]);
    let view = crate::view::Camera::STANDARD.transform(800.0, 600.0);
    let reach = geo_app_core::hit::Reach::square(4.0);
    assert_eq!(
        geo_app_core::hit::hit(c, id, &view, (99., 42.), 4., &reach),
        Some(geo_app_core::hit::HitType::Filling)
    );
    assert_eq!(
        geo_app_core::hit::hit(c, id, &view, (117., 42.), 4., &reach),
        None
    );
    let expected = egui::Rect::from_min_size(origin + egui::vec2(10., 5.), egui::vec2(96., 48.));
    assert!(
        h.output().shapes.iter().any(|s| match &s.shape {
            egui::Shape::Mesh(mesh) => mesh.calc_bounds() == expected,
            _ => false,
        }),
        "expected picture at {expected:?}"
    );
    click(&mut h, origin + egui::vec2(99., 42.));
    assert_eq!(numbers(&h, ["a"]), [7.0]);
}
