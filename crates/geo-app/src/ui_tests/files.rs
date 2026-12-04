//! The File menu: its rows, its questions and the files it writes.

use super::*;
use egui::Key;
use egui_kittest::kittest::NodeT as _;
use geo_app_core::files::{Next, Request};
use std::path::{Path, PathBuf};

const SCRIPT: &str = "A = (1, 1)\n";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("geokernel-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir.canonicalize().unwrap())
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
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

fn press_button(h: &mut Harness<'_, App>, caption: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, caption)
        .click_accesskit();
    h.run();
    h.run();
}

/// Clicks a row of the File menu.
fn file_row(h: &mut Harness<'_, App>, caption: &str) {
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
fn an_opened_file_is_confirmed_before_it_is_replaced() {
    let folder = Folder::new("opened");
    let path = folder.0.join("a.ggb");
    let mut h = harness(SCRIPT);
    crate::app::save_to(h.state(), &path).unwrap();
    drop_files(&mut h, &[&path]);
    assert_eq!(h.state().source_path.as_ref(), Some(&path));
    file_row(&mut h, "Zapisz");
    assert_eq!(h.state().save_path.as_deref(), path.to_str());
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
        h.state().wb.construction().id("B1").is_some(),
        "no question"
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
    crate::app::save_to(h.state(), &a).unwrap();
    changed(&mut h);
    crate::app::save_to(h.state(), &b).unwrap();
    file_row(&mut h, "Nowy");
    press_button(&mut h, "Nie zapisuj");
    drop_files(&mut h, &[&a]);
    assert_eq!(labels(&h), ["A"]);
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
    assert_eq!(labels(&h), ["A", "B"]);
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
    assert_eq!(labels(&h), ["A"]);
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
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    image_row(&mut h, "Plik");
    h.run();
    h.state_mut().files.image_path = Some("missing.png".into());
    h.run();
    press_button(&mut h, "Wstaw");
    assert!(h.state().load_error.is_some());
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
}

#[test]
fn an_image_is_inserted_from_the_clipboard() {
    let mut h = harness(SCRIPT);
    image_row(&mut h, "Schowek");
    let asked = h.output().viewport_output[&egui::ViewportId::ROOT]
        .commands
        .contains(&egui::ViewportCommand::RequestPaste);
    assert!(asked);
    send(&mut h, pasted_image());
    assert_eq!(labels(&h), ["A", "B", "C", "pic1"]);
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    assert!(h.state().load_error.is_none());
    // A text there is no image and is not pasted.
    let id = h.state().wb.construction().id("A");
    h.state_mut().select_only(id);
    send(&mut h, Event::Copy);
    image_row(&mut h, "Schowek");
    send(&mut h, Event::Paste("A = (1, 1)".into()));
    assert_eq!(labels(&h).len(), 4);
    assert!(h.state_mut().load_error.take().is_some());
    // Nothing is there.
    image_row(&mut h, "Schowek");
    h.run();
    assert!(h.state().load_error.is_some());
    assert_eq!(h.state().files.clipboard_image, None);
}

#[test]
fn ctrl_v_pastes_an_image_where_no_objects_are_on_the_clipboard() {
    let mut h = harness(SCRIPT);
    send(&mut h, pasted_image());
    assert_eq!(labels(&h), ["A", "B", "C", "pic1"]);
    let id = h.state().wb.construction().id("A");
    h.state_mut().select_only(id);
    send(&mut h, Event::Copy);
    send(&mut h, Event::Paste("A = (1, 1)".into()));
    assert_eq!(labels(&h).last().unwrap(), "A_{1}");
    // The image was copied after the objects: their text is gone.
    send(&mut h, pasted_image());
    assert_eq!(labels(&h).last().unwrap(), "pic2");
    // A bigger one is refused.
    let image = egui::ColorImage::filled([5000, 1], egui::Color32::RED);
    let count = labels(&h).len();
    send(&mut h, Event::PasteImage(std::sync::Arc::new(image)));
    assert!(h.state().load_error.is_some());
    assert_eq!(labels(&h).len(), count);
    // The spreadsheet has its own clipboard.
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
    assert_eq!(h.state().wb.undo_depth(), (2, 0), "one step for both");
    let broken = folder.file("broken.png", "text");
    drop_files(&mut h, &[&broken]);
    assert!(h.state().load_error.is_some());
    assert_eq!(labels(&h), placed);
}
