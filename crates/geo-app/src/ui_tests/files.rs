//! The File menu: its rows, its questions and the files it writes.

use super::*;
use egui::Key;
use egui_kittest::kittest::NodeT as _;
use geo_app_core::files::{Next, Request};
use std::path::{Path, PathBuf};

const SCRIPT: &str = "A = (1, 1)\n";

pub(super) struct Folder(PathBuf);

impl Folder {
    pub(super) fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("geokernel-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir.canonicalize().unwrap())
    }

    pub(super) fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn press_button(h: &mut Harness<'_, App>, caption: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, caption)
        .click_accesskit();
    h.run();
    h.run();
}

/// Clicks a row of the File menu.
pub(super) fn file_row(h: &mut Harness<'_, App>, caption: &str) {
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label_contains("Plik").click();
    h.run();
    // The button's label ends in the keys of the row.
    let row = h
        .get_all_by_role(egui::accesskit::Role::Button)
        .find(|node| {
            let label = node.accesskit_node().label().unwrap_or_default();
            label == caption || label.starts_with(&format!("{caption} "))
        });
    row.unwrap().click();
    h.run();
    h.run();
}

fn changed(h: &mut Harness<'_, App>) {
    h.state_mut().wb.run_line("B = (2, 2)").unwrap();
    h.run();
    assert!(!h.state().is_saved());
}

fn press(h: &mut Harness<'_, App>, modifiers: Modifiers, key: Key) {
    for pressed in [true, false] {
        h.input_mut().events.push(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
        h.run();
    }
    h.run();
}

fn drop_files(h: &mut Harness<'_, App>, files: &[&Path]) {
    #[derive(Debug)]
    struct Dropped(PathBuf);
    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|error| error.to_string())
        }
    }
    for file in files {
        let file = std::sync::Arc::new(Dropped(file.to_path_buf()));
        h.input_mut().dropped_files.push(file);
    }
    h.step();
    h.input_mut().dropped_files.clear();
    h.run();
}

#[test]
fn new_asks_and_clears_the_document() {
    let mut h = harness(SCRIPT);
    file_row(&mut h, "Nowy");
    assert!(labels(&h).is_empty(), "nothing was changed");
    h.state_mut().wb.load_script(SCRIPT).unwrap();
    h.run();
    changed(&mut h);
    file_row(&mut h, "Nowy");
    press_button(&mut h, "Anuluj");
    assert_eq!(labels(&h), ["A", "B"]);
    h.state_mut().set_input_draft("1+".into());
    file_row(&mut h, "Nowy");
    press_button(&mut h, "Nie zapisuj");
    assert!(labels(&h).is_empty());
    let app = h.state();
    assert!(app.is_saved() && !app.wb.can_undo());
    assert_eq!((app.input.as_str(), &app.source_path), ("", &None));
}

#[test]
fn the_question_saves_through_the_save_as_dialog() {
    let folder = Folder::new("question");
    let mut h = harness(SCRIPT);
    changed(&mut h);
    file_row(&mut h, "Nowy");
    press_button(&mut h, "Zapisz");
    let path = folder.0.join("a");
    h.state_mut().save_path = Some(path.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Zapisz");
    assert!(folder.0.join("a.ggb").is_file(), "with the extension");
    assert!(labels(&h).is_empty(), "then the document is new");

    h.state_mut().wb.load_script(SCRIPT).unwrap();
    h.run();
    changed(&mut h);
    file_row(&mut h, "Nowy");
    press_button(&mut h, "Zapisz");
    press_button(&mut h, "Anuluj");
    assert_eq!(labels(&h), ["A", "B"], "no file, no new document");
    assert_eq!(h.state().files.due, None);
}

#[test]
fn open_takes_several_paths() {
    let folder = Folder::new("open");
    let a = folder.file("a.geo", "P = (3, 3)\n");
    let b = folder.file("b.geo", "Q = (3, 3)\n");
    let mut h = harness(SCRIPT);
    press(&mut h, Modifiers::COMMAND, Key::O);
    assert!(h.state().files.asking());
    press(&mut h, Modifiers::COMMAND, Key::Z);
    let gone = folder.0.join("gone.ggb");
    let text = format!("{}\n\n {} \n{}", gone.display(), a.display(), b.display());
    h.state_mut().files.open_paths = Some(text);
    h.run();
    press_button(&mut h, "Otwórz");
    assert_eq!(labels(&h), ["P"]);
    let app = h.state();
    assert!(
        app.load_error.is_none(),
        "a document opened after the error"
    );
    assert_eq!(app.source_path.as_ref(), Some(&a));
    assert_eq!(app.files.requests, [Request::OpenInNewWindow(b)]);
    assert_eq!(app.files.recent.files(), [a]);

    changed(&mut h);
    file_row(&mut h, "Otwórz…");
    assert_eq!(h.state().files.question(), Some(&Next::AskForFiles));
    press_button(&mut h, "Nie zapisuj");
    h.state_mut().files.open_paths = Some(gone.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Otwórz");
    let error = h.state().load_error.clone().unwrap();
    assert!(error.contains("gone.ggb"), "{error}");
    assert_eq!(labels(&h), ["P", "B"]);
}

/// The folder and the file the chooser was asked with.
type Asked = (Option<PathBuf>, Option<PathBuf>);

thread_local! {
    /// What the test file chooser answers, and what it was asked with.
    static CHOSEN: std::cell::RefCell<(Option<Vec<PathBuf>>, Vec<Asked>)> = Default::default();
}

fn test_chooser(folder: Option<&Path>, current: Option<&Path>) -> Option<Vec<PathBuf>> {
    CHOSEN.with_borrow_mut(|(answer, asked)| {
        asked.push((
            folder.map(Path::to_path_buf),
            current.map(Path::to_path_buf),
        ));
        answer.clone()
    })
}

#[test]
fn open_asks_the_file_chooser() {
    let folder = Folder::new("chooser");
    let a = folder.file("a.geo", "P = (3, 3)\n");
    let b = folder.file("b.geo", "Q = (3, 3)\n");
    let mut h = harness(SCRIPT);
    h.state_mut().files.choose_files = Some(test_chooser);

    // Cancel: nothing opens and no dialog of paths is left.
    press(&mut h, Modifiers::COMMAND, Key::O);
    assert_eq!(labels(&h), ["A"]);
    assert!(!h.state().files.asking(), "no dialog of paths");
    assert_eq!(h.state().files.open_paths, None);

    // Two files: the first in this window, the second in a new one.
    CHOSEN.with_borrow_mut(|(answer, _)| *answer = Some(vec![a.clone(), b.clone()]));
    press(&mut h, Modifiers::COMMAND, Key::O);
    assert_eq!(labels(&h), ["P"]);
    assert_eq!(h.state().source_path.as_ref(), Some(&a));
    assert_eq!(h.state().files.requests, [Request::OpenInNewWindow(b)]);

    // The next time it starts in the folder of the file, with the file selected.
    CHOSEN.with_borrow_mut(|(answer, _)| *answer = None);
    press(&mut h, Modifiers::COMMAND, Key::O);
    let asked = CHOSEN.with_borrow(|(_, asked)| asked.clone());
    assert_eq!(asked.len(), 3);
    assert_eq!(asked[0], (None, None));
    assert_eq!(asked[2], (Some(folder.0.clone()), Some(a)));
}

#[test]
fn open_reads_the_construction_of_a_web_page() {
    let folder = Folder::new("page");
    let a = folder.file("a.geo", "P = (3, 3)\n");
    let xml = "<geogebra><construction><element type=\"point\" label=\"X\">\
        <coords x=\"1\" y=\"1\" z=\"1\"/></element></construction></geogebra>";
    let encoded = geo_kernel::base64::encode(xml.as_bytes());
    let page = folder.file(
        "w.html",
        &format!("<param name='ggbBase64' value='{encoded}'>"),
    );
    let mut h = harness(SCRIPT);
    h.state_mut().files.open_paths = Some(a.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Otwórz");
    changed(&mut h);
    file_row(&mut h, "Otwórz…");
    press_button(&mut h, "Nie zapisuj");
    // the extensions are tried in turn (`doOpenFiles`)
    let asked = page.with_extension("");
    h.state_mut().files.open_paths = Some(asked.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Otwórz");
    assert_eq!(labels(&h), ["X"]);
    let app = h.state();
    assert_eq!(app.load_error, None);
    // The imported construction cannot overwrite the previous document.
    assert!(app.source_path.is_none());
    assert_eq!(app.files.recent.files(), [a]);
    assert!(app.is_saved());
}

#[test]
fn recent_files_open_from_the_menu() {
    let folder = Folder::new("recent");
    let a = folder.file("a.geo", "P = (3, 3)\n");
    let mut h = harness(SCRIPT);
    h.state_mut().remember_file(&a);
    h.run();
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label_contains("Plik").click();
    h.run();
    h.get_by_label_contains("Ostatnio używane").click();
    h.run();
    press_button(&mut h, "a.geo");
    assert_eq!(labels(&h), ["P"]);
}

#[test]
fn native_save_replaces_only_the_confirmed_name() {
    let folder = Folder::new("native-confirm");
    let path = folder.file("a.ggb", "original");
    let mut h = harness(SCRIPT);
    let app = h.state_mut();
    app.save_path = Some("a".into());
    crate::files::save_chosen(app, &path.with_extension(""));
    assert_eq!(app.files.overwrite.as_ref(), Some(&path));
    assert_eq!(std::fs::read(&path).unwrap(), b"original");
    app.cancel_save();
    crate::files::save_chosen(app, &path);
    assert!(app.save_error.is_none());
    assert!(std::fs::read(&path).unwrap().starts_with(b"PK"));
    assert_eq!(app.source_path.as_ref(), Some(&path));
}

#[test]
fn desktop_open_imports_tables_into_the_sheet() {
    let folder = Folder::new("desktop-table");
    for name in ["table.csv", "table.DAT"] {
        let path = folder.file(name, "1,2\n3,4\n");
        let mut h = harness(SCRIPT);
        let ctx = egui::Context::default();
        crate::app::open(h.state_mut(), &ctx, &path);
        let app = h.state();
        assert!(app.load_error.is_none(), "{:?}", app.load_error);
        assert!(app.show_spreadsheet);
        assert!(app.wb.construction().id("B2").is_some());
        assert!(app.source_path.is_none());
    }
}

#[test]
fn save_as_asks_before_it_replaces_a_file() {
    let folder = Folder::new("overwrite");
    let path = folder.file("a.ggb", "original");
    let mut h = harness(SCRIPT);
    file_row(&mut h, "Zapisz jako .ggb");
    h.state_mut().save_path = Some(path.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Zapisz");
    press_button(&mut h, "Nie zastępuj (nie nadpisuj)");
    assert_eq!(std::fs::read(&path).unwrap(), b"original");
    assert!(h.state().save_path.is_some(), "back in the dialog");
    press_button(&mut h, "Zapisz");
    press_button(&mut h, "Zastąp (Nadpisz)");
    let saved = std::fs::read(&path).unwrap();
    assert!(saved.starts_with(b"PK"));
    assert!(h.state().save_path.is_none() && h.state().save_error.is_none());
    assert_eq!(h.state().source_path.as_ref(), Some(&path));

    changed(&mut h);
    press(&mut h, Modifiers::COMMAND, Key::S);
    assert!(h.state().save_path.is_none(), "this window wrote the file");
    assert!(h.state().is_saved());
    assert_ne!(std::fs::read(&path).unwrap(), saved);
    let names: Vec<_> = std::fs::read_dir(&folder.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["a.ggb"], "no other file is left");
}

#[test]
fn a_document_is_saved_as_a_script_and_opened_again() {
    let folder = Folder::new("script");
    let path = folder.0.join("a.geo");
    let mut h = harness(SCRIPT);
    changed(&mut h);
    file_row(&mut h, "Zapisz jako skrypt .geo");
    assert_eq!(h.state().save_path.as_deref(), Some("construction.geo"));
    h.get_by_label_contains("tabelę CAS zapisuje tylko plik .ggb");
    // without an extension, which the dialog for a script adds
    let typed = path.with_extension("");
    h.state_mut().save_path = Some(typed.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Zapisz");
    let app = h.state();
    assert!(app.save_error.is_none() && app.save_path.is_none());
    assert!(app.is_saved());
    assert_eq!(app.source_path.as_ref(), Some(&path));
    assert!(app
        .wb
        .notice
        .as_deref()
        .unwrap()
        .contains("zapisuje tylko plik .ggb"));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("A = (1, 1)\nB = (2, 2)\n"), "{text}");

    // the same file again, without a question and without the notice
    h.state_mut().wb.notice = None;
    h.state_mut().wb.run_line("C = (3, 3)").unwrap();
    h.run();
    press(&mut h, Modifiers::COMMAND, Key::S);
    assert!(h.state().is_saved() && h.state().save_path.is_none());
    assert_eq!(h.state().wb.notice, None);
    file_row(&mut h, "Nowy");
    drop_files(&mut h, &[&path]);
    assert_eq!(labels(&h), ["A", "B", "C"]);
}

/// The limits of a script are told while the document is still there.
#[test]
fn the_first_save_of_an_opened_script_does_not_close_the_document() {
    let folder = Folder::new("script-waits");
    let mut wb = geo_app_core::workbench::Workbench::from_script(SCRIPT).unwrap();
    wb.run_line("C = (3, 3)").unwrap();
    let path = folder.file("a.geo", &wb.script_file().unwrap().text);
    let mut h = harness("");
    drop_files(&mut h, &[&path]);
    changed(&mut h);
    file_row(&mut h, "Nowy");
    press_button(&mut h, "Zapisz");
    assert_eq!(labels(&h), ["A", "C", "B"], "in the order they were made");
    assert!(h.state().is_saved());
    let notice = h.state().wb.notice.as_deref();
    assert!(notice.unwrap().contains("zapisuje tylko plik .ggb"));
    assert!(std::fs::read_to_string(&path)
        .unwrap()
        .contains("B = (2, 2)"));
    file_row(&mut h, "Nowy");
    assert!(labels(&h).is_empty());
}

/// Rows of the CAS view are lost in a script, so the document stays unsaved
/// and what waited for the save does not happen.
#[test]
fn a_script_without_the_cas_rows_does_not_count_as_a_save() {
    let folder = Folder::new("script-cas");
    let path = folder.0.join("a.geo");
    let mut h = harness(SCRIPT);
    assert!(h.state_mut().wb.submit_cas(0, "1 + 2"));
    changed(&mut h);
    file_row(&mut h, "Nowy");
    press_button(&mut h, "Zapisz");
    h.state_mut().save_path = Some(path.to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Zapisz");
    assert!(path.is_file());
    assert_eq!(labels(&h), ["A", "B"], "the document stays");
    let app = h.state();
    assert!(!app.is_saved() && app.source_path.is_none());
    assert!(app.wb.notice.as_deref().unwrap().contains("tabela CAS"));
}

#[test]
fn save_replaces_a_native_file_opened_without_import_losses() {
    let folder = Folder::new("opened");
    let path = folder.0.join("a.ggb");
    let mut h = harness(SCRIPT);
    crate::app::save_to(h.state_mut(), &path).unwrap();
    drop_files(&mut h, &[&path]);
    assert_eq!(h.state().source_path.as_ref(), Some(&path));
    changed(&mut h);
    file_row(&mut h, "Zapisz");
    assert!(h.state().save_path.is_none() && h.state().save_error.is_none());
    drop_files(&mut h, &[&path]);
    assert_eq!(labels(&h), ["A", "B"]);
}

#[test]
fn save_updates_a_partly_imported_native_file_in_place() {
    let folder = Folder::new("opened-partial");
    let lost = r#"<element type="point3d" label="Q"><coords x="1" y="2" z="3" w="1"/></element>"#;
    let path = folder.file(
        "partial.ggb",
        &format!(
            r#"<geogebra format="5.0"><construction>
            <element type="point" label="A"><coords x="1" y="1" z="1"/></element>
            {lost}
            </construction></geogebra>"#
        ),
    );
    let mut h = harness(SCRIPT);
    drop_files(&mut h, &[&path]);
    assert_eq!(h.state().wb.file_import_losses(), (1, 0));
    changed(&mut h);
    file_row(&mut h, "Zapisz");
    assert!(h.state().save_path.is_none() && h.state().save_error.is_none());
    drop_files(&mut h, &[&path]);
    assert_eq!(labels(&h), ["A", "B"]);
    assert_eq!(h.state().wb.file_import_losses(), (1, 0));

    h.state_mut().wb.run_line("Q = (3, 4)").unwrap();
    h.run();
    file_row(&mut h, "Zapisz");
    assert!(h.state().save_path.is_none() && h.state().save_error.is_none());
    drop_files(&mut h, &[&path]);
    assert_eq!(labels(&h), ["A", "B", "Q"]);
    assert_eq!(h.state().wb.file_import_losses(), (1, 0));
}

#[test]
fn animation_export_asks_before_replacing_a_gif() {
    let folder = Folder::new("gif-overwrite");
    let target = folder.file("a.gif", "old GIF");
    let mut h = harness("a = Slider(0, 1, 1)");
    file_row(&mut h, "Eksportuj animowany GIF…");
    h.state_mut().animation_export.as_mut().unwrap().path = target.display().to_string();
    press_button(&mut h, "Eksportuj");
    press_button(&mut h, "Nie zastępuj (nie nadpisuj)");
    assert_eq!(std::fs::read(&target).unwrap(), b"old GIF");
    press_button(&mut h, "Eksportuj");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Zastąp (Nadpisz)")
        .click_accesskit();
    h.run_steps(10);
    assert!(std::fs::read(&target).unwrap().starts_with(b"GIF89a"));
}

#[test]
fn close_and_new_window_wait_for_the_windows() {
    let mut h = harness(SCRIPT);
    for pressed in [true, true, true, false] {
        h.input_mut().events.push(Event::Key {
            key: Key::N,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        });
        h.run();
    }
    let requests = std::mem::take(&mut h.state_mut().files.requests);
    assert_eq!(requests, [Request::NewWindow], "a held key opens one");
    press(&mut h, Modifiers::COMMAND, Key::W);
    let requests = std::mem::take(&mut h.state_mut().files.requests);
    assert_eq!(requests, [Request::CloseAll]);
    press(&mut h, Modifiers::COMMAND, Key::F4);
    let requests = std::mem::take(&mut h.state_mut().files.requests);
    assert_eq!(requests, [Request::CloseAll]);
    changed(&mut h);
    press(&mut h, Modifiers::ALT, Key::F4);
    assert_eq!(h.state().files.question(), Some(&Next::Close));
    press_button(&mut h, "Anuluj");
    assert!(h.state().files.requests.is_empty());
    file_row(&mut h, "Zamknij");
    press_button(&mut h, "Nie zapisuj");
    let requests = std::mem::take(&mut h.state_mut().files.requests);
    assert_eq!(requests, [Request::Close]);
    h.state_mut().files.other_windows = 1;
    file_row(&mut h, "Zamknij wszystko");
    assert_eq!(h.state().files.requests, [Request::CloseAll]);
    h.state_mut().files.requests.clear();
    file_row(&mut h, "Nowe okno");
    assert_eq!(h.state().files.requests, [Request::NewWindow]);
    file_row(&mut h, "Eksportuj animowany GIF…");
    assert!(h.state().animation_export.is_some());
}

#[test]
fn dropped_documents_ask_about_unsaved_changes() {
    let folder = Folder::new("dropped");
    let a = folder.file("a.geo", "P = (3, 3)\n");
    let b = folder.file("b.geo", "Q = (3, 3)\n");
    let table = folder.file("t.csv", "1,2\n");
    let mut h = harness(SCRIPT);
    changed(&mut h);
    drop_files(&mut h, &[&table]);
    assert!(
        h.state().wb.construction().id("B1").is_none() && h.state().files.question().is_none(),
        "a table is passed over"
    );
    drop_files(&mut h, &[&a, &b]);
    assert!(h.state().files.question().is_some());
    drop_files(&mut h, &[&b]);
    press_button(&mut h, "Nie zapisuj");
    assert_eq!(labels(&h), ["P"]);
    assert_eq!(h.state().files.requests, [Request::OpenInNewWindow(b)]);
}

#[test]
fn a_dropped_tool_file_adds_its_tools() {
    let mut h = harness("A = (-4, 1)\nB = (-2, 1)\nM = Midpoint(A, B)\n");
    let id = h.state().wb.construction().id("M");
    h.state_mut().select_only(id);
    let mut creation = geo_app_core::tool_dialog::Creation::new(h.state()).unwrap();
    creation.texts.name = "Half way".into();
    creation.name_changed();
    creation.finish(h.state_mut());
    let bytes = h.state().wb.save_custom_tools(&["Halfway".into()]).unwrap();

    let folder = Folder::new("dropped-tools");
    let file = folder.0.join("half.ggt");
    std::fs::write(&file, bytes).unwrap();
    let mut h = harness(SCRIPT);
    changed(&mut h);
    drop_files(&mut h, &[&file]);
    assert!(h.state().files.question().is_none());
    assert_eq!(h.state().load_error, None);
    assert_eq!(labels(&h), ["A", "B"]);
    assert_eq!(h.state().wb.custom_tools()[0].command, "Halfway");
    h.state_mut().wb.run_line("M = Halfway(A, B)").unwrap();

    let broken = folder.file("broken.ggt", "<geogebra");
    drop_files(&mut h, &[&broken]);
    assert!(h.state().load_error.is_some());
    assert_eq!(h.state().wb.custom_tools().len(), 1);
}

#[test]
fn the_next_file_of_the_folder() {
    let folder = Folder::new("next");
    let [a, b] = ["a.ggb", "b.ggb"].map(|name| folder.0.join(name));
    let mut h = harness(SCRIPT);
    crate::app::save_to(h.state_mut(), &a).unwrap();
    changed(&mut h);
    crate::app::save_to(h.state_mut(), &b).unwrap();
    file_row(&mut h, "Nowy");
    press_button(&mut h, "Nie zapisuj");
    drop_files(&mut h, &[&a]);
    assert_eq!(labels(&h), ["A"]);
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
    assert_eq!(labels(&h), ["A", "B"]);
    let first = std::fs::read_dir(&folder.0)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
    assert_eq!(h.state().source_path.as_ref(), Some(&first));
}

fn image_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/ggb-harness/cases/editor_tools/fixture.png")
}

fn pasted_image() -> Event {
    let pixel = egui::Color32::from_rgb(200, 30, 30);
    let image = egui::ColorImage::filled([6, 4], pixel);
    Event::PasteImage(std::sync::Arc::new(image))
}

fn send(h: &mut Harness<'_, App>, event: Event) {
    h.input_mut().events.push(event);
    h.run();
}

/// Clicks a row of Edit > Insert Image from.
fn image_row(h: &mut Harness<'_, App>, caption: &str) {
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label_contains("Edycja").click();
    h.run();
    h.get_by_label_contains("Wstaw Obrazek z").click();
    h.run();
    let button = egui::accesskit::Role::Button;
    let row = h.get_all_by_role_and_label(button, caption).last().unwrap();
    row.click();
    h.step();
}

#[test]
fn an_image_is_inserted_from_a_file() {
    let mut h = harness(SCRIPT);
    image_row(&mut h, "Plik");
    h.run();
    assert!(h.state().files.asking());
    h.state_mut().files.image_path = Some(image_file().to_string_lossy().into_owned());
    h.run();
    press_button(&mut h, "Wstaw");
    assert_eq!(labels(&h), ["A", "B", "C", "pic1"]);
    // `loadImage` stores no checkpoint
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
    image_row(&mut h, "Plik");
    h.run();
    h.state_mut().files.image_path = Some("missing.png".into());
    h.run();
    press_button(&mut h, "Wstaw");
    assert!(h.state().load_error.is_some());
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
}

#[test]
fn an_image_is_inserted_from_the_clipboard_while_it_holds_one() {
    let mut h = harness(SCRIPT);
    let pixel = egui::Color32::from_rgb(200, 30, 30);
    let image = egui::ColorImage::filled([6, 4], pixel);
    crate::files::test_clipboard::set(Some(image));
    image_row(&mut h, "Schowek");
    h.run();
    assert_eq!(labels(&h), ["A", "B", "C", "pic1"]);
    assert_eq!(h.state().wb.undo_depth(), (0, 0));
    assert!(h.state().load_error.is_none());
    // A bigger image is refused.
    let image = egui::ColorImage::filled([5000, 1], egui::Color32::RED);
    crate::files::test_clipboard::set(Some(image));
    image_row(&mut h, "Schowek");
    h.run();
    assert!(h.state_mut().load_error.take().is_some());
    assert_eq!(labels(&h), ["A", "B", "C", "pic1"]);
    // `EditMenuD.menuSelected`: without an image the row is disabled.
    crate::files::test_clipboard::set(None);
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label_contains("Edycja").click();
    h.run();
    h.get_by_label_contains("Wstaw Obrazek z").click();
    h.run();
    let button = egui::accesskit::Role::Button;
    let row = h
        .get_all_by_role_and_label(button, "Schowek")
        .last()
        .unwrap();
    assert!(row.accesskit_node().is_disabled());
    crate::files::test_clipboard::set(None);
}

#[test]
fn ctrl_v_pastes_the_copied_objects_whatever_the_system_clipboard_holds() {
    let mut h = harness(SCRIPT);
    // The platform reports Ctrl+V as a paste of what the system clipboard
    // holds, if anything, and then the release of V.
    let ctrl_v = |h: &mut Harness<'_, App>, pasted: Option<Event>| {
        h.input_mut().events.extend(pasted);
        let release = Event::Key {
            key: Key::V,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        send(h, release);
    };
    // `pasteFromXML` with nothing copied does nothing, an image there too.
    ctrl_v(&mut h, Some(pasted_image()));
    assert_eq!(labels(&h), ["A"]);
    let id = h.state().wb.construction().id("A");
    h.state_mut().select_only(id);
    send(&mut h, Event::Copy);
    ctrl_v(&mut h, Some(Event::Paste("text of another program".into())));
    assert_eq!(labels(&h).last().unwrap(), "A_{1}");
    ctrl_v(&mut h, Some(pasted_image()));
    assert_eq!(labels(&h).last().unwrap(), "A_{2}");
    // An empty system clipboard sends no paste.
    ctrl_v(&mut h, None);
    assert_eq!(labels(&h).last().unwrap(), "A_{3}");
    assert_eq!(labels(&h).len(), 4);
    // The spreadsheet has its own clipboard.
    let count = labels(&h).len();
    h.state_mut().show_spreadsheet = true;
    h.run();
    h.state_mut().spreadsheet_focus = true;
    send(&mut h, pasted_image());
    assert!(h.state().spreadsheet_focus);
    assert_eq!(labels(&h).len(), count);
}

#[test]
fn dropped_images_are_placed_without_a_question() {
    let folder = Folder::new("images");
    let document = folder.file("a.geo", "P = (3, 3)\n");
    let mut h = harness(SCRIPT);
    changed(&mut h);
    let image = image_file();
    drop_files(&mut h, &[&document, &image, &image]);
    assert!(h.state().files.question().is_none());
    let placed = ["A", "B", "C", "D", "pic1", "E", "F", "pic2"];
    assert_eq!(labels(&h), placed);
    // the document is one step; the images store none (`loadImage`)
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    let broken = folder.file("broken.png", "text");
    drop_files(&mut h, &[&broken]);
    assert!(h.state().load_error.is_some());
    assert_eq!(labels(&h), placed);
}

/// A dropped BMP file is placed like the other images (`GuiManagerD`
/// takes BMP); the document keeps it as a PNG.
#[test]
fn a_dropped_bmp_image_is_placed() {
    let folder = Folder::new("bmp");
    let mut pixels = image::RgbImage::new(4, 3);
    pixels.put_pixel(1, 1, image::Rgb([0, 128, 0]));
    let path = folder.0.join("picture.bmp");
    pixels
        .save_with_format(&path, image::ImageFormat::Bmp)
        .unwrap();
    let mut h = harness(SCRIPT);
    drop_files(&mut h, &[&path]);
    assert!(h.state().load_error.is_none(), "{:?}", h.state().load_error);
    assert_eq!(labels(&h), ["A", "B", "C", "pic1"]);
    let bytes = crate::app::file_bytes(h.state()).unwrap();
    let mut wb = geo_app_core::workbench::Workbench::default();
    wb.load_bytes(&bytes, "saved.ggb").unwrap();
    assert_eq!(wb.construction().image_asset_count(), 1);
}

#[test]
fn a_dropped_svg_image_keeps_its_vector_asset_on_reopen() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="8"><rect width="12" height="8" fill="blue"/></svg>"#;
    let folder = Folder::new("svg");
    let path = folder.file("drawing.svg", svg);
    let mut h = harness(SCRIPT);
    let undo = h.state().wb.undo_depth();
    drop_files(&mut h, &[&path]);
    assert!(h.state().load_error.is_none(), "{:?}", h.state().load_error);
    assert_eq!(h.state().wb.undo_depth(), undo);

    let bytes = crate::app::file_bytes(h.state()).unwrap();
    let mut wb = geo_app_core::workbench::Workbench::default();
    wb.load_bytes(&bytes, "saved.ggb").unwrap();
    let c = wb.construction();
    let image = c.image(c.id("pic1").unwrap()).unwrap();
    assert!(image.asset.is_svg());
    assert_eq!(image.asset.bytes(), svg.as_bytes());
    assert_eq!(image.asset.size(), [12, 8]);
}

/// A file that cannot be read leaves the document without its file
/// (`AppD.loadXML` sets no current file), so Save asks for a path.
#[test]
fn a_file_that_cannot_be_read_takes_the_file_of_the_window() {
    let folder = Folder::new("unreadable");
    let good = folder.file("a.geo", "P = (3, 3)\n");
    let broken = folder.file("b.ggb", "not a zip");
    let mut h = harness(SCRIPT);
    drop_files(&mut h, &[&good]);
    assert_eq!(h.state().title(), "a.geo");
    drop_files(&mut h, &[&broken]);
    assert!(h.state().load_error.is_some());
    assert_eq!(labels(&h), ["P"], "the document stays");
    assert_eq!(h.state().title(), "geokernel");
    assert!(h.state().source_path.is_none());
}

#[test]
fn insert_file_asks_about_conflicts_without_replacing_the_document() {
    let folder = Folder::new("insert");
    let path = folder.file(
        "addition.ggb",
        r#"<geogebra><construction>
        <element type="point" label="A"><coords x="3" y="4" z="1"/></element>
        <element type="point" label="B"><coords x="5" y="6" z="1"/></element>
        </construction></geogebra>"#,
    );
    let mut h = harness(SCRIPT);
    file_row(&mut h, "Wstaw plik…");
    h.state_mut().files.construction_path.as_mut().unwrap().1 = path.to_string_lossy().into();
    h.run();
    press_button(&mut h, "Otwórz");
    assert_eq!(labels(&h), ["A"]);
    press_button(&mut h, "Zmień nazwy wstawianych");
    assert_eq!(labels(&h), ["A", "A_{1}", "B"]);
    assert!(h.state().source_path.is_none());
}

/// The journals of both documents name their first picture `fill1`.
#[test]
fn insert_file_brings_its_pictures_beside_those_of_the_document() {
    use geo_app_core::fill::{image, FillImage};
    let recorded = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../golden/ggb/saved/saved-fill-image-001.ggb"
    );
    let png = geo_kernel::kernel::image::encode_png(2, 1, &[9; 6]).unwrap();
    let mut h = harness("m = Circle((0, 0), 1)");
    h.state_mut()
        .wb
        .set_fill_image(&["m".to_owned()], 0, png.clone())
        .unwrap();
    file_row(&mut h, "Wstaw plik…");
    h.state_mut().files.construction_path.as_mut().unwrap().1 = recorded.into();
    h.run();
    press_button(&mut h, "Otwórz");
    assert_eq!(h.state().load_error, None);
    let mut source = geo_app_core::workbench::Workbench::default();
    source
        .load_bytes(&std::fs::read(recorded).unwrap(), "recorded.ggb")
        .unwrap();
    let picture = |w: &geo_app_core::workbench::Workbench, label: &str| {
        let c = w.construction();
        match image(c, w.saved_style(label), c.id(label).unwrap()) {
            Some(FillImage::Raster(asset)) => asset.bytes().to_vec(),
            other => panic!("{label}: {other:?}"),
        }
    };
    let wb = &h.state().wb;
    assert_eq!(picture(wb, "m"), png);
    for label in ["tri", "k", "go"] {
        assert_eq!(picture(wb, label), picture(&source, label), "{label}");
    }
}

#[test]
fn insert_file_keeps_supported_objects_and_reports_the_others() {
    let folder = Folder::new("partial-insert");
    let path = folder.file(
        "addition.ggb",
        r#"<geogebra><construction>
        <element type="point" label="A"><coords x="3" y="4" z="1"/></element>
        <element type="audio" label="sound"/>
        </construction></geogebra>"#,
    );
    let mut h = harness("A = (0, 0)");
    file_row(&mut h, "Wstaw plik…");
    h.state_mut().files.construction_path.as_mut().unwrap().1 = path.to_string_lossy().into();
    h.run();
    press_button(&mut h, "Otwórz");
    press_button(&mut h, "Zmień nazwy wstawianych");
    assert_eq!(labels(&h), ["A", "A_{1}"]);
    let state = h.state();
    assert!(state.load_error.is_none());
    assert!(state
        .wb
        .notice
        .as_deref()
        .is_some_and(|text| text.contains("Pominięte obiekty")));
}
