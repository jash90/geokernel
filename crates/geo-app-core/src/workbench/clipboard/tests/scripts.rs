//! The scripts of inserted objects. `crates/geo-golden/tests/clipboard.rs`
//! compares their texts with the reference; here the scripts run.

use super::*;
use crate::spreadsheet::Selection;
use crate::workbench::Consent;
use geo_kernel::kernel::control::encode_text;
use geo_kernel::spreadsheet::Address;

/// The file of `script` with GGB scripts, as Insert File opens it.
fn file(script: &str, scripts: &[(&str, &str, &str)]) -> Workbench {
    let mut w = wb(script);
    for (label, event, text) in scripts {
        w.attach_script(label, event, text).unwrap();
    }
    reopened(&w)
}

fn insert(w: &mut Workbench, source: &Workbench, overwrite: bool) {
    let mut copy = source.copy_for_insert().unwrap().unwrap();
    w.insert_objects(&mut copy, overwrite).unwrap();
}

fn number(w: &Workbench, label: &str) -> f64 {
    let c = w.construction();
    match c.value(c.id(label).unwrap_or_else(|| panic!("no {label}"))) {
        geo_kernel::Value::Number(value) => value,
        value => panic!("{label} is {value:?}"),
    }
}

fn text<'a>(w: &'a Workbench, label: &str, event: &str) -> &'a str {
    let script = w.construction().ggbscript(label, event);
    script.map_or("", |script| &script.text)
}

fn update(w: &mut Workbench, label: &str) {
    w.run_command(&format!("RunUpdateScript({label})")).unwrap();
}

/// `check` on the document, after undo and redo of the last step, on its
/// snapshot and on its file.
fn on_every_copy(w: &mut Workbench, check: impl Fn(&mut Workbench, &str)) {
    let snapshot = Workbench::from_script(&w.snapshot_text()).unwrap();
    for (mut copy, name) in [(snapshot, "snapshot"), (reopened(w), "file")] {
        copy.set_scripts_allowed(true);
        check(&mut copy, name);
    }
    assert!(w.undo());
    assert!(w.redo());
    w.set_scripts_allowed(true);
    check(w, "document");
}

/// A file keeps the scripts of a button, a checkbox and an input box in the
/// line that defines them, those of other objects beside it.
const SOURCE: &str =
    "a = 1\nA = (0, 0)\nb = Button(\"go\")\ni = $inputBox(a, _)\nk = true\nt = \"x\"";
const SCRIPTS: [(&str, &str, &str); 6] = [
    ("b", "click", "SetValue(a, 2)"),
    ("i", "click", "SetValue(a, 3)"),
    ("k", "update", "SetValue(a, 4)"),
    ("A", "click", "SetValue(a, 5)"),
    ("A", "update", "SetValue(a, 6)"),
    ("t", "update", "SetValue(a, 7)"),
];

#[test]
fn inserted_scripts_change_the_inserted_objects() {
    let source = file(SOURCE, &SCRIPTS);
    let lines = source.snapshot_text();
    for (form, scripts) in [("$button(", 1), ("$inputBox(", 1), ("$checkBox(", 1)] {
        let line = lines.lines().find(|line| line.contains(form)).unwrap();
        let script = encode_text("SetValue(a, ");
        assert_eq!(line.matches(&script[1..]).count(), scripts, "{line}");
    }
    let mut w = wb("a = 1\nA = (9, 9)");
    insert(&mut w, &source, false);
    on_every_copy(&mut w, |w, name| {
        for (label, event, value) in [
            ("b", "click", 2.0),
            ("i", "click", 3.0),
            ("k", "update", 4.0),
            ("A_{1}", "click", 5.0),
            ("A_{1}", "update", 6.0),
            ("t", "update", 7.0),
        ] {
            assert_eq!(text(w, label, event), format!("SetValue(a_{{1}}, {value})"));
            if event == "click" {
                w.click(label, None).unwrap();
            } else {
                update(w, label);
            }
            let values = ["a", "a_{1}"].map(|label| number(w, label));
            assert_eq!(values, [1.0, value], "{label} {event} in the {name}");
        }
        assert_eq!(text(w, "A", "click"), "");
    });
    // One undo step for the click and one for the insert.
    let mut w = wb("a = 1");
    insert(&mut w, &source, false);
    w.set_scripts_allowed(true);
    w.click("b", None).unwrap();
    assert!(w.undo());
    assert_eq!(number(&w, "a_{1}"), 1.0);
    assert!(w.undo());
    assert!(w.construction().id("b").is_none());
    assert_eq!(number(&w, "a"), 1.0);
    assert!(w.redo() && w.redo());
    assert_eq!([number(&w, "a"), number(&w, "a_{1}")], [1.0, 2.0]);
}

#[test]
fn an_object_that_overwrites_another_brings_its_script() {
    let source = file(SOURCE, &SCRIPTS);
    let mut w = wb("a = 1\nA = (9, 9)\nb = Button(\"old\")\nc = 1");
    w.attach_script("b", "click", "SetValue(c, 5)").unwrap();
    w.attach_script("A", "dragEnd", "SetValue(c, 6)").unwrap();
    insert(&mut w, &source, true);
    on_every_copy(&mut w, |w, name| {
        assert_eq!(text(w, "A", "dragEnd"), "", "{name}");
        w.click("b", None).unwrap();
        assert_eq!([number(w, "a"), number(w, "c")], [2.0, 1.0], "{name}");
        update(w, "A");
        assert_eq!([number(w, "a"), number(w, "c")], [6.0, 1.0], "{name}");
    });
}

/// The file on disk stays as it is, so it can be inserted again.
#[test]
fn a_file_inserted_twice_makes_two_independent_buttons() {
    let source = file(SOURCE, &SCRIPTS);
    let mut w = wb("a = 1");
    insert(&mut w, &source, false);
    insert(&mut w, &source, false);
    assert_eq!(text(&source, "b", "click"), "SetValue(a, 2)");
    on_every_copy(&mut w, |w, name| {
        w.click("b_{1}", None).unwrap();
        let values = ["a", "a_{1}", "a_{2}"].map(|label| number(w, label));
        assert_eq!(values, [1.0, 1.0, 2.0], "{name}");
    });
}

#[test]
fn an_insert_with_scripts_asks_again_and_runs_none() {
    let source = file(SOURCE, &SCRIPTS);
    for (before, after) in [
        (Some(true), Consent::Undecided),
        (Some(false), Consent::Refused),
        (None, Consent::Undecided),
    ] {
        let mut w = wb("a = 1");
        if let Some(allowed) = before {
            w.set_scripts_allowed(allowed);
        }
        insert(&mut w, &source, false);
        assert_eq!(w.script_consent(), after);
        assert_eq!([number(&w, "a"), number(&w, "a_{1}")], [1.0, 1.0]);
        w.click("b", None).unwrap();
        assert_eq!([number(&w, "a"), number(&w, "a_{1}")], [1.0, 1.0]);
    }
}

#[test]
fn a_redo_that_brings_inserted_scripts_back_asks_again() {
    let source = file(SOURCE, &SCRIPTS);
    let mut w = wb("a = 1\nc = Button(\"own\")");
    w.attach_script("c", "click", "SetValue(a, 9)").unwrap();
    insert(&mut w, &source, false);
    assert!(w.undo());
    // the answer for the script the document has
    w.set_scripts_allowed(true);
    assert!(w.redo());
    assert_eq!(w.script_consent(), Consent::Undecided);
    w.click("b", None).unwrap();
    assert_eq!(number(&w, "a_{1}"), 1.0);
    // the answer for the inserted ones too
    w.set_scripts_allowed(true);
    assert!(w.undo());
    assert_eq!(w.script_consent(), Consent::Allowed);
    assert!(w.redo());
    assert_eq!(w.script_consent(), Consent::Allowed);
    assert!(w.undo());
    // the same scripts once more
    insert(&mut w, &source, false);
    assert_eq!(w.script_consent(), Consent::Allowed);
}

/// The windows share one clipboard, and the copy of a boolean or a text keeps
/// its scripts.
#[test]
fn a_script_pasted_from_another_document_asks_again() {
    for object in ["true", "a > 0", "\"x\"", "\"x\" + a"] {
        let mut made = wb(&format!("a = 1\nk = {object}"));
        made.attach_script("k", "update", "SetValue(a, 4)").unwrap();
        for mut source in [reopened(&made), made] {
            for (allowed, after) in [(false, Consent::Undecided), (true, Consent::Allowed)] {
                source.set_scripts_allowed(allowed);
                let mut copied = copy(&source, &["k"]);
                let mut w = wb("a = 1");
                w.set_scripts_allowed(true);
                w.paste_objects(&mut copied).unwrap();
                assert_eq!(text(&w, "k", "update"), "SetValue(a, 4)", "{object}");
                assert_eq!(w.script_consent(), after, "{object}");
            }
        }
    }
}

fn click(w: &mut Workbench, label: &str) -> f64 {
    w.set_scripts_allowed(true);
    w.click(label, None).unwrap();
    number(w, "a")
}

/// The line of a button or an input box from a file holds its scripts.
#[test]
fn a_copied_button_or_input_box_leaves_its_scripts_behind() {
    let mut w = file(SOURCE, &SCRIPTS);
    // a script edited since the file was opened is beside the line
    w.edit_script("i", "click", "SetValue(a, 9)").unwrap();
    let mut copied = copy(&w, &["b", "i"]);
    assert_eq!(paste(&mut w, &mut copied), ["b_{1}", "i_{1}"]);
    on_every_copy(&mut w, |w, name| {
        for label in ["b_{1}", "i_{1}"] {
            assert!(w.construction().object_scripts(label).is_empty(), "{name}");
            assert_eq!(click(w, label), 1.0, "{name}");
        }
        let c = w.construction();
        assert_eq!(c.button_caption(c.id("b_{1}").unwrap()), "go");
        assert_eq!(click(w, "b"), 2.0, "{name}");
        assert_eq!(click(w, "i"), 9.0, "{name}");
        w.run_line("a = 1").unwrap();
    });
}

/// A full file has dynamic channels and a visibility condition. The
/// internal clipboard for the same object has neither, including when
/// both of the named inputs are selected.
#[test]
fn copied_style_keeps_the_base_color_while_an_insert_keeps_the_expressions() {
    let mut source = wb("a = 1\nk = true\nA = (2, 3)");
    for line in [
        "SetColor(A, 0, 1, 0)",
        "SetDynamicColor(A, a, 0, 1 - a)",
        "SetConditionToShowObject(A, k)",
    ] {
        source.run_line(line).unwrap();
    }
    let source = reopened(&source);
    for direct in [true, false] {
        let mut w = wb("D = (4, 5)");
        if direct {
            let mut copied = copy(&source, &["a", "k", "A"]);
            paste(&mut w, &mut copied);
        } else {
            insert(&mut w, &source, false);
        }
        on_every_copy(&mut w, |w, name| {
            assert_eq!(w.visibility_condition("A").is_some(), !direct, "{name}");
            let color = |w: &Workbench| {
                let c = w.construction();
                let id = c.id("A").unwrap();
                c.dynamic_color(id, [0; 3])
            };
            assert_eq!(color(w), (!direct).then_some([255, 0, 0]), "{name}");
            w.run_line("SetValue(a,0)").unwrap();
            w.run_line("SetValue(k,false)").unwrap();
            assert_eq!(color(w), (!direct).then_some([0, 0, 255]), "{name}");
            assert_eq!(
                w.is_visible(w.construction().id("A").unwrap()),
                direct,
                "{name}"
            );
            let point = w.construction().id("A").unwrap();
            let rgb = w.palette().color(point);
            assert_eq!(
                [rgb.r, rgb.g, rgb.b],
                if direct { [0, 255, 0] } else { [0, 0, 255] },
                "{name}"
            );
            let bytes = w.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&bytes).unwrap();
            let element = xml
                .split("label=\"A\"")
                .nth(1)
                .unwrap()
                .split("</element>")
                .next()
                .unwrap();
            assert_eq!(element.contains("dynamicr="), !direct, "{name}: {element}");
            assert_eq!(
                element.contains("<condition "),
                !direct,
                "{name}: {element}"
            );
            assert!(
                element.contains("r=\"0\" g=\"255\" b=\"0\""),
                "{name}: {element}"
            );
        });
    }
}

#[test]
fn inserted_file_styles_use_the_renamed_inputs_after_another_save() {
    let mut source = wb("a = 1\nk = true\nA = (2, 3)");
    source.run_line("SetDynamicColor(A, a, 0, 1 - a)").unwrap();
    source.run_line("SetConditionToShowObject(A, k)").unwrap();
    let mut w = wb("a = 0\nk = false\nD = (4, 5)");
    insert(&mut w, &reopened(&source), false);
    on_every_copy(&mut w, |w, name| {
        let color = |w: &Workbench| {
            let c = w.construction();
            let id = c.id("A").unwrap();
            (c.dynamic_color(id, [0; 3]), w.is_visible(id))
        };
        assert_eq!(color(w), (Some([255, 0, 0]), true), "{name}");
        w.run_line("SetValue(a_{1}, 0)").unwrap();
        w.run_line("SetValue(k_{1}, false)").unwrap();
        w.run_line("SetValue(a, 1)").unwrap();
        w.run_line("SetValue(k, true)").unwrap();
        assert_eq!(color(w), (Some([0, 0, 255]), false), "{name}");
        assert_eq!(color(&reopened(w)), (Some([0, 0, 255]), false), "{name}");
    });
}

fn dynamic_file() -> Workbench {
    let mut w = wb("a = 1\nA = (2, 3)");
    w.run_line("SetDynamicColor(A, a, 0, 1 - a)").unwrap();
    reopened(&w)
}

fn saved_dynamic(w: &Workbench) -> Option<[u8; 3]> {
    let w = reopened(w);
    let c = w.construction();
    c.dynamic_color(c.id("A").unwrap(), [0; 3])
}

fn check_channel_edit(w: &mut Workbench, input: &str) {
    use crate::properties::Field::{DynamicBlue, DynamicGreen, DynamicRed};
    let color = |w: &Workbench| {
        let c = w.construction();
        c.dynamic_color(c.id("A").unwrap(), [0; 3])
    };
    let check = |w: &Workbench| {
        let a = w.construction().id("A").unwrap();
        assert_eq!(w.property_value(a, DynamicRed), input);
        assert!(w.property_value(a, DynamicBlue).contains(input));
    };
    check(w);
    assert_eq!(color(w), Some([255, 0, 0]));
    w.edit_property(&["A".to_owned()], DynamicGreen, "0.5", None)
        .unwrap();
    check(w);
    assert_eq!(color(w), Some([255, 127, 0]));
    assert_eq!(saved_dynamic(w), Some([255, 127, 0]));
    assert!(w.undo());
    check(w);
    assert_eq!(color(w), Some([255, 0, 0]));
    assert!(w.redo());
    check(w);
    assert_eq!(color(w), Some([255, 127, 0]));
    w.run_line(&format!("SetValue({input}, 0)")).unwrap();
    w.run_line("SetValue(a, 1)").unwrap();
    assert_eq!(color(w), Some([0, 127, 255]));
    assert_eq!(saved_dynamic(w), Some([0, 127, 255]));
}

#[test]
fn setting_new_channels_keeps_the_space_after_a_snapshot() {
    use crate::properties::Field::DynamicSpace;
    // ColorFunctionModel.applyChanges followed by a save, read and
    // SetDynamicColor. The same three components mean different colours.
    for (space, expected) in [("0", [0, 255, 127]), ("1", [128, 0, 0]), ("2", [255, 0, 0])] {
        let mut source = wb("A = (2, 3)");
        source.run_line("SetDynamicColor(A, 0, 1, 1)").unwrap();
        source
            .edit_property(&["A".to_owned()], DynamicSpace, space, None)
            .unwrap();
        let mut w = wb("B = (0, 0)");
        insert(&mut w, &reopened(&source), false);
        on_every_copy(&mut w, |w, name| {
            let id = w.construction().id("A").unwrap();
            assert_eq!(w.property_value(id, DynamicSpace), space, "{name}");
            w.run_line("SetDynamicColor(A, 0, 1, 0.5)").unwrap();
            assert_eq!(w.property_value(id, DynamicSpace), space, "{name}");
            assert_eq!(
                w.construction().dynamic_color(id, [0; 3]),
                Some(expected),
                "{name}"
            );
            assert_eq!(saved_dynamic(w), Some(expected), "{name}");
        });
    }
}

#[test]
fn channel_edits_after_insert_follow_the_inserted_input() {
    let mut w = wb("a = 0");
    insert(&mut w, &dynamic_file(), false);
    on_every_copy(&mut w, |w, _| check_channel_edit(w, "a_{1}"));
}

#[test]
fn channel_edits_after_rename_follow_the_renamed_input() {
    let mut w = dynamic_file();
    w.set_scripts_allowed(true);
    w.run_command("Rename(a, \"b\")").unwrap();
    w.run_line("a = 0").unwrap();
    on_every_copy(&mut w, |w, _| check_channel_edit(w, "b"));
}

#[test]
fn pasting_under_a_freed_name_does_not_restore_the_old_channels() {
    let mut w = dynamic_file();
    let mut copied = copy(&w, &["A"]);
    assert!(w.delete_objects(&["A".to_owned()], false));
    paste(&mut w, &mut copied);
    assert_eq!(saved_dynamic(&w), None);
    assert!(w.undo() && w.undo());
    assert_eq!(saved_dynamic(&w), Some([255, 0, 0]));
    assert!(w.redo() && w.redo());
    assert_eq!(saved_dynamic(&w), None);
}

#[test]
fn a_saved_dynamic_colour_follows_its_renamed_input() {
    let mut w = dynamic_file();
    w.set_scripts_allowed(true);
    w.run_command("Rename(a, \"b\")").unwrap();
    w.run_line("SetValue(b, 0)").unwrap();
    w.run_line("a = 1").unwrap();
    let c = w.construction();
    assert_eq!(
        c.dynamic_color(c.id("A").unwrap(), [0; 3]),
        Some([0, 0, 255])
    );
    assert_eq!(saved_dynamic(&w), Some([0, 0, 255]));
}

/// `GeoBoolean.getStyleXML` writes the scripts into every copy.
#[test]
fn a_copied_checkbox_keeps_the_script_it_has_now() {
    let mut w = file(SOURCE, &SCRIPTS);
    let mut copied = copy(&w, &["k"]);
    paste(&mut w, &mut copied);
    assert_eq!(text(&w, "k_{1}", "update"), "SetValue(a, 4)");
    w.edit_script("k", "update", "SetValue(a, 8)").unwrap();
    let mut copied = copy(&w, &["k"]);
    paste(&mut w, &mut copied);
    w.edit_script("k", "update", "").unwrap();
    let mut copied = copy(&w, &["k"]);
    paste(&mut w, &mut copied);
    on_every_copy(&mut w, |w, name| {
        let scripts = ["k", "k_{1}", "k_{2}", "k_{3}"].map(|label| text(w, label, "update"));
        assert_eq!(
            scripts,
            ["", "SetValue(a, 4)", "SetValue(a, 8)", ""],
            "{name}"
        );
        update(w, "k_{2}");
        assert_eq!(number(w, "a"), 8.0, "{name}");
        w.run_line("a = 1").unwrap();
    });
}

#[test]
fn a_copy_that_leaves_its_scripts_behind_does_not_ask() {
    let source = file(SOURCE, &SCRIPTS);
    let mut w = wb("a = 1");
    w.set_scripts_allowed(true);
    let mut copied = copy(&source, &["b", "i", "A"]);
    w.paste_objects(&mut copied).unwrap();
    assert!(!w.has_scripts());
    assert_eq!(w.script_consent(), Consent::Allowed);
    // the copy of a checkbox keeps its script
    let mut copied = copy(&source, &["b", "i", "A", "k"]);
    w.paste_objects(&mut copied).unwrap();
    assert_eq!(w.script_consent(), Consent::Undecided);
}

#[test]
fn a_copied_checkbox_whose_script_was_deleted_does_not_ask() {
    let mut source = file(SOURCE, &SCRIPTS);
    source.edit_script("k", "update", "").unwrap();
    let mut copied = copy(&source, &["k"]);
    let mut w = wb("a = 1");
    w.set_scripts_allowed(true);
    w.paste_objects(&mut copied).unwrap();
    assert_eq!(text(&w, "k", "update"), "");
    assert_eq!(w.script_consent(), Consent::Allowed);
}

/// A document with a script of its own that the user allowed.
fn allowed_document() -> Workbench {
    let mut w = wb("a = 1\nc = Button(\"own\")");
    w.attach_script("c", "click", "SetValue(a, 9)").unwrap();
    w.set_scripts_allowed(true);
    w
}

#[test]
fn a_script_that_is_allowed_already_does_not_ask_again() {
    // copied before the answer, pasted after it
    let mut w = file(SOURCE, &SCRIPTS);
    let mut copied = copy(&w, &["k"]);
    w.set_scripts_allowed(true);
    w.paste_objects(&mut copied).unwrap();
    assert_eq!(w.script_consent(), Consent::Allowed);
    // the second paste of one copy
    let mut copied = copy(&file(SOURCE, &SCRIPTS), &["k"]);
    let mut w = allowed_document();
    w.paste_objects(&mut copied).unwrap();
    assert_eq!(w.script_consent(), Consent::Undecided);
    w.set_scripts_allowed(true);
    w.paste_objects(&mut copied).unwrap();
    assert_eq!(w.script_consent(), Consent::Allowed);
    // a redo of the paste of a copy the document has the script of
    let mut w = file(SOURCE, &SCRIPTS);
    let mut copied = copy(&w, &["k"]);
    w.paste_objects(&mut copied).unwrap();
    assert!(w.undo());
    w.set_scripts_allowed(true);
    assert!(w.redo());
    assert_eq!(w.script_consent(), Consent::Allowed);
}

#[test]
fn an_undo_of_the_paste_gives_the_answer_back() {
    let mut copied = copy(&file(SOURCE, &SCRIPTS), &["k"]);
    let mut w = allowed_document();
    w.paste_objects(&mut copied).unwrap();
    assert_eq!(w.script_consent(), Consent::Undecided);
    assert!(w.undo());
    assert_eq!(w.script_consent(), Consent::Allowed);
    assert_eq!(click(&mut w, "c"), 9.0);
    assert!(w.undo());
    assert!(w.redo());
    assert_eq!(w.script_consent(), Consent::Allowed);
    // a no stays
    w.paste_objects(&mut copied).unwrap();
    w.set_scripts_allowed(false);
    assert!(w.undo());
    assert_eq!(w.script_consent(), Consent::Refused);
}

/// The answer is for the scripts that the document has then.
#[test]
fn an_undo_that_brings_a_deleted_script_back_asks_again() {
    let mut copied = copy(&file(SOURCE, &SCRIPTS), &["t"]);
    let mut w = allowed_document();
    w.paste_objects(&mut copied).unwrap();
    assert!(w.delete_objects(&["t".to_owned()], false));
    w.set_scripts_allowed(true);
    assert!(w.undo());
    assert_eq!(text(&w, "t", "update"), "SetValue(a, 7)");
    assert_eq!(w.script_consent(), Consent::Undecided);
}

/// A step of the view takes along what was pasted without a step.
#[test]
fn a_redo_of_a_step_of_the_view_asks_about_the_pasted_script() {
    let mut copied = copy(&file(SOURCE, &SCRIPTS), &["t"]);
    let mut w = allowed_document();
    w.run_line("D = (5, 5)").unwrap();
    w.paste_without_checkpoint(&mut copied).unwrap();
    let [shown, hidden] = [true, false].map(|grid| crate::app::Decor { grid, axes: true });
    w.record_decor_step(shown, hidden);
    assert!(w.undo());
    assert!(w.construction().id("D").is_some());
    assert!(w.construction().id("t").is_none());
    w.set_scripts_allowed(true);
    assert!(w.redo());
    assert_eq!(text(&w, "t", "update"), "SetValue(a, 7)");
    assert_eq!(w.script_consent(), Consent::Undecided);
}

#[test]
fn scripts_of_an_allowed_document_are_allowed_when_a_step_brings_them() {
    // written there
    let mut w = allowed_document();
    w.edit_script("c", "click", "SetValue(a, 8)").unwrap();
    assert!(w.delete_objects(&["c".to_owned()], false));
    assert!(w.undo());
    assert_eq!(w.script_consent(), Consent::Allowed);
    assert_eq!(click(&mut w, "c"), 8.0);
    // copied there
    let mut source = file(SOURCE, &SCRIPTS);
    source.set_scripts_allowed(true);
    let mut copied = copy(&source, &["t"]);
    let mut w = allowed_document();
    w.paste_objects(&mut copied).unwrap();
    assert!(w.undo() && w.redo());
    assert_eq!(text(&w, "t", "update"), "SetValue(a, 7)");
    assert_eq!(w.script_consent(), Consent::Allowed);
    // typed in the dialog of the Button tool
    let mut w = allowed_document();
    let button = format!("n = $button(_, {})", fields("click", "SetValue(a, 7)"));
    w.run_tool_lines(&[button]).unwrap();
    w.end_tool_use();
    assert!(w.undo() && w.redo());
    assert_eq!(w.script_consent(), Consent::Allowed);
    assert_eq!(click(&mut w, "n"), 7.0);
}

/// The fields of a script in the line of a control.
fn fields(event: &str, script: &str) -> String {
    ["ggbscript", event, script].map(encode_text).join(", ")
}

/// A table from outside can hold the line of a control.
#[test]
fn a_script_in_a_pasted_table_asks_again() {
    let mut w = allowed_document();
    let table = format!(
        "\"=$inputBox(a, _, {})\"",
        fields("update", "SetValue(a, 7)")
    );
    let cell = Address { column: 1, row: 1 };
    w.paste_cells(None, &table, Selection::cells(cell, cell))
        .unwrap();
    assert_eq!(text(&w, "A1", "update"), "SetValue(a, 7)");
    assert_eq!(w.script_consent(), Consent::Undecided);
    assert!(w.undo());
    assert_eq!(w.script_consent(), Consent::Allowed);
}
