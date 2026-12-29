use super::files::{file_row, press_button, Folder};
use super::*;
use std::path::Path;

/// A file with a command that the import skips; `label` and `inner` belong to its point B.
fn partly_read(label: &str, inner: &str) -> String {
    format!(
        r#"<geogebra format="5.0"><construction>
<element type="point" label="A"><coords x="1" y="2" z="1"/></element>
<element type="point" {label}><coords x="3" y="4" z="1"/>{inner}</element>
<command name="NoSuchCommand"><input a0="A"/><output a0="Native"/></command>
<element type="point" label="Native"><coords x="1" y="1" z="1"/></element>
</construction></geogebra>"#
    )
}

fn open(h: &mut Harness<'_, App>, path: &Path) {
    let ctx = h.ctx.clone();
    crate::app::open(h.state_mut(), &ctx, path);
    h.run();
}

#[test]
fn saving_over_a_partly_read_file_is_refused_with_the_reason() {
    let folder = Folder::new("save-refusal");
    let xml = partly_read(r#"label="B""#, "<caption val=\"a\0b\"/>");
    let path = folder.file("a.ggb", &xml);
    let mut h = harness("");
    open(&mut h, &path);
    file_row(&mut h, "Zapisz");
    assert!(h
        .state()
        .save_path
        .as_deref()
        .unwrap()
        .ends_with("a-kopia.ggb"));
    h.state_mut().save_path = Some(path.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Zapisz");
    press_button(&mut h, "Zastąp (Nadpisz)");
    let error = h.state().save_error.as_deref().unwrap();
    assert!(error.contains("Zapisz kopię pod inną nazwą"), "{error}");
    assert!(error.contains("invalid XML character"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), xml.as_bytes());
}

#[test]
fn a_partly_read_file_that_takes_no_changes_is_saved_as_a_copy() {
    let folder = Folder::new("save-refusal-copy");
    let xml = partly_read(r#"label="B" label="B""#, "");
    let path = folder.file("a.ggb", &xml);
    let mut h = harness("");
    open(&mut h, &path);
    h.state_mut().wb.run_line("C = (7, 8)").unwrap();
    h.run();
    file_row(&mut h, "Zapisz");
    assert_eq!(h.state().save_error, None);
    assert!(h
        .state()
        .save_path
        .as_deref()
        .unwrap()
        .ends_with("a-kopia.ggb"));
    press_button(&mut h, "Zapisz");
    assert_eq!(h.state().save_error, None);
    assert_eq!(std::fs::read(&path).unwrap(), xml.as_bytes());
    open(&mut h, &path.with_file_name("a-kopia.ggb"));
    assert_eq!(labels(&h), ["A", "B", "C"]);
}

/// The script lacks what was not read, so the file stays protected.
#[test]
fn a_script_of_a_partly_read_file_keeps_the_file_protected() {
    let folder = Folder::new("save-refusal-script");
    let xml = partly_read(r#"label="B""#, "<caption val=\"a\0b\"/>");
    let path = folder.file("a.ggb", &xml);
    let mut h = harness("");
    open(&mut h, &path);
    file_row(&mut h, "Zapisz jako skrypt .geo");
    press_button(&mut h, "Zapisz");
    assert!(folder_has(&path, "a.geo"));
    let app = h.state();
    assert_eq!(app.source_path.as_ref(), Some(&path));
    assert_ne!(app.wb.file_import_losses(), (0, 0));
    let notice = app.wb.notice.as_deref().unwrap();
    assert!(notice.contains("nie odczytano z pliku"), "{notice}");
    file_row(&mut h, "Zapisz jako .ggb");
    h.state_mut().save_path = Some(path.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Zapisz");
    press_button(&mut h, "Zastąp (Nadpisz)");
    assert!(h.state().save_error.is_some());
    assert_eq!(std::fs::read(&path).unwrap(), xml.as_bytes());
}

fn folder_has(file: &Path, name: &str) -> bool {
    file.with_file_name(name).is_file()
}
