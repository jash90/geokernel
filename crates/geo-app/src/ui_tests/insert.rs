//! File, Insert File and Apply Template: the chosen files, the question about
//! repeated names, the message after a file, and what the window asks before
//! inserted scripts run.

use super::files::{file_row, press_button, Folder};
use super::*;
use crate::geom::ToEgui;
use egui::accesskit::Role;
use geo_app_core::defaults::POINT_FREE;
use geo_app_core::properties::Field;
use geo_app_core::text::{self, Label};
use geo_app_core::workbench::Consent;
use std::path::{Path, PathBuf};

const INSERT: &str = "Wstaw plik…";
const TEMPLATE: &str = "Zastosuj szablon…";
const RENAME: &str = "Zmień nazwy wstawianych";
const REPLACE: &str = "Zastąp istniejące";

/// A file with a free point for every label.
fn points(folder: &Folder, name: &str, labels: &[&str]) -> PathBuf {
    let point = |label: &&str| {
        format!(r#"<element type="point" label="{label}"><coords x="3" y="4" z="1"/></element>"#)
    };
    let elements: String = labels.iter().map(point).collect();
    let text = format!("<geogebra><construction>{elements}</construction></geogebra>");
    folder.file(name, &text)
}

/// Chooses files in the dialog that a row of the File menu opens.
fn choose_files(h: &mut Harness<'_, App>, row: &str, paths: &[&Path]) {
    file_row(h, row);
    let lines: Vec<_> = paths.iter().map(|path| path.to_string_lossy()).collect();
    h.state_mut().files.construction_path.as_mut().unwrap().1 = lines.join("\n");
    h.run();
    press_button(h, "Otwórz");
}

fn numbers(h: &Harness<'_, App>) -> [f64; 2] {
    let c = h.state().wb.construction();
    ["a", "a_{1}"].map(|label| match c.value(c.id(label).unwrap()) {
        geo_kernel::Value::Number(value) => value,
        value => panic!("{label} is {value:?}"),
    })
}

#[test]
fn an_inserted_button_changes_the_inserted_number_once_scripts_are_allowed() {
    let folder = Folder::new("insert-script");
    let path = folder.file(
        "button.ggb",
        r#"<geogebra><construction>
        <element type="numeric" label="a"><value val="1"/></element>
        <element type="button" label="b"><show object="true" label="true"/>
        <ggbscript val="SetValue(a, 5)"/><caption val="Run"/></element>
        </construction></geogebra>"#,
    );
    let mut h = harness("a = 1");
    h.state_mut().wb.set_scripts_allowed(true);
    choose_files(&mut h, INSERT, &[&path]);
    press_button(&mut h, RENAME);
    press_button(&mut h, "OK");
    assert_eq!(h.state().load_error, None);
    assert_eq!(h.state().wb.script_consent(), Consent::Undecided);
    let on_button = h.state().view.unwrap().0.min.egui() + egui::vec2(18.0, 14.0);
    click(&mut h, on_button);
    assert_eq!(numbers(&h), [1.0, 1.0]);
    h.get_by_label(text::label(Label::ScriptsRun)).click();
    h.run();
    let on_button = h.state().view.unwrap().0.min.egui() + egui::vec2(18.0, 14.0);
    click(&mut h, on_button);
    assert_eq!(numbers(&h), [1.0, 5.0]);
}

#[test]
fn an_inserted_file_leaves_the_move_tool_and_nothing_selected() {
    let folder = Folder::new("insert-tool");
    let path = points(&folder, "b.ggb", &["B"]);
    let mut h = harness("A = (0, 0)");
    h.state_mut().select_tool(Tool::Point);
    choose_files(&mut h, INSERT, &[&path]);
    press_button(&mut h, "OK");
    assert_eq!(labels(&h), ["A", "B"]);
    assert_eq!(h.state().tool.tool(), Tool::Move);
    assert!(h.state().selected_ids().is_empty());
}

/// Read in the source: `GuiManagerD.openFile` sets the Move tool before it
/// reads the files, and a change from another tool clears the selection
/// (`EuclidianController.setMode`).
#[test]
fn a_cancelled_insert_leaves_the_move_tool() {
    let folder = Folder::new("insert-cancel");
    let path = points(&folder, "a.ggb", &["A"]);
    for (tool, kept) in [(Tool::Point, 0), (Tool::Move, 1)] {
        let mut h = harness("A = (0, 0)");
        h.state_mut().select_tool(tool);
        let a = h.state().wb.construction().id("A");
        h.state_mut().select_only(a);
        choose_files(&mut h, INSERT, &[&path]);
        press_button(&mut h, "Anuluj");
        assert_eq!(labels(&h), ["A"]);
        assert_eq!(h.state().tool.tool(), Tool::Move);
        assert_eq!(h.state().selected_ids().len(), kept, "{tool:?}");
        assert!(!h.state().files.asking());
    }
}

#[test]
fn the_question_and_the_message_name_every_repeated_object() {
    let names: Vec<String> = (1..=300).map(|i| format!("P{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let all = names.join(", ");
    let folder = Folder::new("insert-many");
    let path = points(&folder, "points.ggb", &names);
    let script: String = names
        .iter()
        .map(|name| format!("{name} = (0, 0)\n"))
        .collect();
    let mut h = harness(&script);
    choose_files(&mut h, INSERT, &[&path]);
    h.get_by_label(&all);
    assert_buttons_in_window(&h, &[RENAME, REPLACE, "Anuluj"]);
    press_button(&mut h, RENAME);
    h.get_by_label_contains(&all);
    assert_buttons_in_window(&h, &["OK"]);
}

fn assert_buttons_in_window(h: &Harness<'_, App>, captions: &[&str]) {
    for caption in captions {
        let rect = h.get_by_role_and_label(Role::Button, caption).rect();
        assert!(
            h.ctx.content_rect().contains_rect(rect),
            "{caption}: {rect:?}"
        );
    }
}

#[test]
fn a_message_tells_what_became_of_the_repeated_names() {
    let folder = Folder::new("insert-message");
    let path = points(&folder, "points.ggb", &["A", "B", "C"]);
    for (script, choice, message) in [
        ("D = (0, 0)", None, "Nie zmieniono żadnej nazwy."),
        (
            "A = (0, 0)\nB = (1, 1)",
            Some(RENAME),
            "Zmieniono nazwy obiektów: A, B",
        ),
        (
            "A = (0, 0)\nB = (1, 1)",
            Some(REPLACE),
            "Zastąpiono obiekty: A, B",
        ),
    ] {
        let mut h = harness(script);
        choose_files(&mut h, INSERT, &[&path]);
        if let Some(choice) = choice {
            press_button(&mut h, choice);
        }
        h.get_by_label("Wstawiono plik");
        h.get_by_label(message);
        assert!(h.state().files.asking(), "{message}");
        press_button(&mut h, "OK");
        assert!(h.query_by_label("Wstawiono plik").is_none());
        assert!(!h.state().files.asking(), "{message}");
    }
}

/// Read in the source: the message follows every insert, also of a file
/// without objects (`AppD.insertFile`).
#[test]
fn a_file_without_objects_gives_the_message_too() {
    let folder = Folder::new("insert-empty");
    let path = points(&folder, "empty.ggb", &[]);
    let mut h = harness("A = (0, 0)");
    choose_files(&mut h, INSERT, &[&path]);
    h.get_by_label("Nie zmieniono żadnej nazwy.");
    assert_eq!(labels(&h), ["A"]);
}

#[test]
fn chosen_files_are_inserted_in_turn() {
    let folder = Folder::new("insert-several");
    let first = points(&folder, "first.ggb", &["A", "B"]);
    let second = points(&folder, "second.ggb", &["A", "C"]);
    let mut h = harness("A = (0, 0)");
    choose_files(&mut h, INSERT, &[&first, &second]);
    press_button(&mut h, RENAME);
    assert_eq!(labels(&h), ["A", "A_{1}", "B"]);
    press_button(&mut h, "OK");
    press_button(&mut h, RENAME);
    press_button(&mut h, "OK");
    assert_eq!(labels(&h), ["A", "A_{1}", "B", "A_{2}", "C"]);
    assert!(!h.state().files.asking());

    // Cancel ends only its own file
    let mut h = harness("A = (0, 0)");
    choose_files(&mut h, INSERT, &[&first, &second]);
    press_button(&mut h, "Anuluj");
    assert_eq!(labels(&h), ["A"]);
    press_button(&mut h, RENAME);
    assert_eq!(labels(&h), ["A", "A_{1}", "C"]);
}

#[test]
fn a_file_that_cannot_be_read_does_not_stop_the_others() {
    let folder = Folder::new("insert-broken");
    let missing = folder.file("missing.ggb", "");
    std::fs::remove_file(&missing).unwrap();
    let good = points(&folder, "good.ggb", &["B"]);
    let broken = folder.file("broken.ggb", "no construction");
    let mut h = harness("A = (0, 0)");
    choose_files(&mut h, INSERT, &[&missing, &good, &broken]);
    press_button(&mut h, "OK");
    assert_eq!(labels(&h), ["A", "B"]);
    let error = h.state().load_error.clone().unwrap();
    assert!(
        error.contains("missing.ggb") && error.contains("broken.ggb"),
        "{error}"
    );
    // the next choice starts with no old error
    choose_files(&mut h, INSERT, &[&good]);
    assert_eq!(h.state().load_error, None);
}

#[test]
fn a_chosen_name_without_its_extension_finds_the_file() {
    let folder = Folder::new("insert-extension");
    let path = points(&folder, "b.ggb", &["B"]);
    let mut h = harness("A = (0, 0)");
    choose_files(&mut h, INSERT, &[&path.with_extension("")]);
    assert_eq!(h.state().load_error, None);
    assert_eq!(labels(&h), ["A", "B"]);
}

/// A file whose free points have `color` by default.
fn template(folder: &Folder, name: &str, color: &str) -> PathBuf {
    let mut source = Workbench::default();
    source.set_default(POINT_FREE, Field::Color, color).unwrap();
    let path = folder.file(name, "");
    std::fs::write(&path, source.export_ggb(None).unwrap()).unwrap();
    path
}

fn shown_color(h: &Harness<'_, App>, label: &str) -> [u8; 3] {
    let wb = &h.state().wb;
    let shown = wb.palette().color(wb.construction().id(label).unwrap());
    [shown.r, shown.g, shown.b]
}

#[test]
fn chosen_templates_are_applied_in_turn() {
    let folder = Folder::new("templates");
    let first = template(&folder, "first.ggb", "#123456");
    let second = template(&folder, "second.ggb", "#654321");
    for (paths, color) in [
        (&[first.as_path(), &second][..], [0x65, 0x43, 0x21]),
        (&[&second, &first], [0x12, 0x34, 0x56]),
    ] {
        let mut h = harness("A = (0, 0)");
        choose_files(&mut h, TEMPLATE, paths);
        assert_eq!(h.state().load_error, None);
        assert!(!h.state().files.asking());
        assert_eq!(shown_color(&h, "A"), color);
    }
}

/// Read in the source: `GuiManagerD.openFile` sets the Move tool before it
/// applies the template, so a selection from another tool does not count.
#[test]
fn a_template_is_for_what_the_move_tool_selected_or_for_all() {
    let folder = Folder::new("template-tool");
    let path = template(&folder, "a.ggb", "#123456");
    for (tool, all) in [(Tool::Move, false), (Tool::Point, true)] {
        let mut h = harness("A = (0, 0)\nB = (1, 1)");
        h.state_mut().select_tool(tool);
        let a = h.state().wb.construction().id("A");
        h.state_mut().select_only(a);
        choose_files(&mut h, TEMPLATE, &[&path]);
        assert_eq!(h.state().tool.tool(), Tool::Move);
        assert_eq!(shown_color(&h, "A"), [0x12, 0x34, 0x56]);
        assert_eq!(shown_color(&h, "B") == [0x12, 0x34, 0x56], all, "{tool:?}");
    }
}

#[test]
fn the_skipped_objects_of_every_file_are_told() {
    let folder = Folder::new("insert-skipped");
    let text = r#"<geogebra><construction><element type="audio" label="sound"/>
        <element type="point" label="P"><coords x="3" y="4" z="1"/></element>
        </construction></geogebra>"#;
    let files = ["first.ggb", "second.ggb"].map(|name| folder.file(name, text));
    let mut h = harness("A = (0, 0)");
    choose_files(&mut h, INSERT, &[&files[0], &files[1]]);
    press_button(&mut h, "OK");
    press_button(&mut h, RENAME);
    let notice = h.state().wb.notice.clone().unwrap();
    for file in files {
        let told = format!("{}: Pominięte obiekty: 1", file.display());
        assert!(notice.contains(&told), "{notice}");
    }
}
