use super::*;
use crate::options::Opt;
use crate::preferences::Store;
use crate::workbench::Workbench;

fn app(script: &str) -> App {
    let mut app = App::new(Workbench::from_script(script).unwrap(), None);
    app.document_loaded(None);
    app.track_changes();
    app
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("geokernel-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir.canonicalize().unwrap())
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, "").unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn only_a_save_or_a_new_document_has_no_unsaved_changes() {
    let mut app = app("A = (1, 1)\n");
    assert!(app.is_saved(), "just loaded");
    app.wb.run_line("B = (2, 2)").unwrap();
    app.track_changes();
    assert!(!app.is_saved());
    assert!(app.undo());
    app.track_changes();
    assert!(!app.is_saved(), "undo does not save");
    let folder = Folder::new("saved");
    let file = folder.file("a.ggb");
    app.document_saved(&file);
    assert!(app.is_saved());
    assert!(app.redo());
    app.track_changes();
    assert!(!app.is_saved(), "a step back or forth after a save counts");
    app.document_loaded(Some(&file));
    app.track_changes();
    assert!(app.is_saved());
    app.wb.set_option(Opt::Labeling, "3").unwrap();
    app.track_changes();
    assert!(!app.is_saved(), "an option without an undo step");
    app.document_saved(&file);
    app.decor.grid = !app.decor.grid;
    app.track_changes();
    assert!(!app.is_saved(), "what the view shows");
}

#[test]
fn a_document_without_objects_needs_no_question() {
    let mut app = app("");
    app.wb.set_option(Opt::Labeling, "3").unwrap();
    app.track_changes();
    assert!(app.is_saved());
    app.ask_to_save(Next::Close);
    assert_eq!(app.files.due, Some(Next::Close));
}

#[test]
fn the_three_answers() {
    let changed = || {
        let mut app = app("A = (1, 1)\n");
        app.wb.run_line("B = (2, 2)").unwrap();
        app.ask_to_save(Next::New);
        assert_eq!(app.files.question(), Some(&Next::New));
        assert_eq!(app.files.due, None);
        app
    };
    let mut app = changed();
    assert_eq!(app.answer(Answer::Cancel), None);
    assert_eq!((app.files.question(), &app.files.due), (None, &None));

    let mut app = changed();
    assert_eq!(app.answer(Answer::DontSave), None);
    assert_eq!(app.files.due, Some(Next::New));
    assert!(!app.is_saved(), "nothing was saved");

    let mut app = changed();
    assert_eq!(app.answer(Answer::Save), Some(Saving::Asks));
    assert_eq!(app.save_path.as_deref(), Some("construction.ggb"));
    assert_eq!(app.files.due, None, "it waits for the dialog");
    app.cancel_save();
    let folder = Folder::new("answers");
    let file = folder.file("a.ggb");
    app.document_saved(&file);
    assert_eq!(app.files.due, None, "and is off without a file");

    let mut app = changed();
    app.document_saved(&file);
    app.wb.run_line("C = (2, 3)").unwrap();
    app.ask_to_save(Next::Close);
    assert_eq!(app.answer(Answer::Save), Some(Saving::To(file.clone())));
    app.document_saved(&file);
    assert_eq!(app.files.due, Some(Next::Close));
}

#[test]
fn a_file_of_another_program_is_not_replaced_without_a_question() {
    let folder = Folder::new("own");
    let file = folder.file("a.ggb");
    let mut app = app("A = (1, 1)\n");
    app.document_loaded(Some(&file));
    assert_eq!(app.save(), Saving::Asks);
    assert_eq!(app.save_path.as_deref(), file.to_str());
    app.document_saved(&file);
    assert_eq!(app.save(), Saving::To(file.clone()));
    let mut permissions = std::fs::metadata(&file).unwrap().permissions();
    let writable = permissions.clone();
    permissions.set_readonly(true);
    std::fs::set_permissions(&file, permissions).unwrap();
    assert_eq!(app.save(), Saving::Asks, "it is read-only");
    std::fs::set_permissions(&file, writable).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(app.save(), Saving::Asks, "it is gone");
    app.document_loaded(Some(&folder.file("b.v2.geo")));
    app.save();
    assert!(app.save_path.as_deref().unwrap().ends_with("b.v2.ggb"));
}

#[test]
fn names_of_saved_files() {
    let saved = |path: &str| save_path(Path::new(path));
    assert_eq!(saved("my.v2"), Path::new("my.v2.ggb"));
    assert_eq!(saved("my.GGB"), Path::new("my.GGB"));
    assert_eq!(saved("dir/what*?"), Path::new("dir/what__.ggb"));
    assert_eq!(file_name("a<b>|\"c\":£"), "a_b___c___");
}

#[test]
fn the_first_document_opens_here_and_the_others_in_new_windows() {
    let folder = Folder::new("openings");
    let [a, b, c] = ["a.ggb", "b.ggb", "c.geo"].map(|name| folder.file(name));
    let tools = folder.file("t.ggt");
    let table = folder.file("t.csv");
    let gone = folder.0.join("gone.ggb");
    let dotted = folder.file("my.v2.ggb");
    let mut app = app("");
    assert_eq!(
        app.openings(&[folder.0.join("my.v2")]),
        [Opening::Here(dotted)]
    );
    let asked = [folder.0.join("a"), tools.clone(), b.clone(), c.clone()];
    assert_eq!(
        app.openings(&asked),
        [
            Opening::Here(a.clone()),
            Opening::Into(tools.clone()),
            Opening::Elsewhere(b.clone()),
            Opening::Elsewhere(c.clone()),
        ]
    );
    assert_eq!(
        app.openings(&[table.clone(), gone.clone(), folder.0.join("t.ggb")]),
        [
            Opening::Into(table),
            Opening::Missing(gone),
            Opening::Into(tools)
        ]
    );
    app.files.open_files = vec![b.clone()];
    assert_eq!(
        app.openings(&[b.clone(), a.clone()]),
        [Opening::Show(b.clone()), Opening::Here(a.clone())]
    );
    assert_eq!(
        app.openings(&[a.clone(), b.clone()]),
        [Opening::Here(a)],
        "a window is shown only before anything opens"
    );
}

#[test]
fn recent_files() {
    let folder = Folder::new("recent-app");
    let [a, b] = ["a.ggb", "b.ggb"].map(|name| folder.file(name));
    let mut app = app("A = (1, 1)\n");
    app.document_loaded(Some(&a));
    assert!(!folder.0.join("preferences").exists(), "no place is given");
    app.preferences = Some(Store::new(folder.0.join("preferences")));
    app.document_saved(&b);
    assert_eq!(app.files.recent.files(), [b.clone(), a.clone()]);
    let store = app.preferences.clone().unwrap();
    assert_eq!(Recent::load(&store), app.files.recent);

    app.track_changes();
    app.wb.run_line("B = (2, 2)").unwrap();
    app.files.open_files = vec![b.clone()];
    app.open_recent(&b);
    assert_eq!(app.files.requests, [Request::Show(b)]);
    assert!(app.files.question().is_none());
    app.open_recent(&a);
    assert_eq!(app.files.question(), Some(&Next::Open(vec![a.clone()])));
    app.answer(Answer::Cancel);
    std::fs::remove_file(&a).unwrap();
    app.open_recent(&a);
    assert!(app.files.question().is_none(), "the file is gone");
}

#[test]
fn dropped_tools_and_tables_leave_the_document() {
    let folder = Folder::new("dropped");
    let [a, tools, table] = ["a.ggb", "t.ggt", "t.csv"].map(|name| folder.file(name));
    let mut app = app("A = (1, 1)\n");
    app.wb.run_line("B = (2, 2)").unwrap();
    for file in [&tools, &table] {
        app.open_dropped(vec![file.clone()]);
        assert!(app.files.question().is_none());
        assert_eq!(app.files.due.take(), Some(Next::Open(vec![file.clone()])));
    }
    app.open_dropped(vec![table, tools.clone(), a.clone()]);
    let next = Next::Open(vec![a, tools]);
    assert_eq!(app.files.question(), Some(&next));
}

#[test]
fn the_next_file_of_the_folder() {
    let folder = Folder::new("next");
    let [c, a, _] = ["c.ggb", "a.ggb", "b.txt"].map(|name| folder.file(name));
    let mut app = app("");
    assert_eq!(app.next_in_folder(), None, "no folder yet");
    app.document_loaded(Some(&a));
    assert_eq!(app.next_in_folder(), Some(c.clone()));
    app.document_loaded(Some(&c));
    assert_eq!(app.next_in_folder(), Some(a.clone()));
    app.document_loaded(None);
    assert_eq!(app.next_in_folder(), Some(a));
}

#[test]
fn titles() {
    let mut app = app("A = (1, 1)\n");
    assert_eq!(app.title(), "geokernel");
    app.files.other_windows = 1;
    app.files.number = 2;
    assert_eq!(app.title(), "geokernel (2)");
    app.wb.run_line("B = (2, 2)").unwrap();
    app.track_changes();
    assert_eq!(app.title(), "*geokernel (2)");
    app.document_loaded(Some(Path::new("folder/a.ggb")));
    assert_eq!(app.title(), "a.ggb");
}

const IMAGE: &[u8] = include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");

#[test]
fn images_are_placed_at_the_lower_quarters_of_the_view_as_one_step() {
    use geo_kernel::kernel::Value;
    let mut app = app("A = (1, 1)\n");
    assert!(app.insert_images(vec![IMAGE.to_vec()]).is_err(), "no view");
    let corner = crate::geom::Point::new(800.0, 400.0);
    let rect = crate::geom::Rect::from_min_max(crate::geom::Point::new(0.0, 0.0), corner);
    let view = geo_kernel::svg::View {
        xmin: -8.0,
        xmax: 8.0,
        ymin: -4.0,
        ymax: 4.0,
    };
    let transform = crate::interact::ViewTransform::new(view, 800.0, 400.0);
    app.view = Some((rect, transform));
    app.insert_images(vec![IMAGE.to_vec(), IMAGE.to_vec()])
        .unwrap();
    let c = app.wb.construction();
    let labels: Vec<_> = app.wb.object_ids().map(|id| c.label(id)).collect();
    assert_eq!(labels, ["A", "B", "C", "pic1", "D", "E", "pic2"]);
    for (label, x) in [("B", -4.0), ("C", 4.0), ("D", -4.0), ("E", 4.0)] {
        let id = c.id(label).unwrap();
        assert_eq!(c.value(id), Value::Point { x, y: -2.0 }, "{label}");
        assert!(!c.drawing_style(id).show_label);
    }
    assert_eq!(app.selected_labels(), ["pic2"]);
    assert_eq!(app.wb.undo_depth(), (1, 0));
    assert!(app.undo());
    assert_eq!(app.wb.object_ids().count(), 1);
    assert!(app.redo());
    let id = app.wb.construction().id("B").unwrap();
    assert!(!app.wb.construction().drawing_style(id).show_label);

    let result = app.insert_images(vec![b"no image".to_vec(), IMAGE.to_vec()]);
    assert!(result.is_err());
    assert!(
        app.wb.construction().id("pic3").is_some(),
        "the others stay"
    );
    assert_eq!(app.wb.undo_depth(), (2, 0));
    assert!(app.insert_images(vec![b"no image".to_vec()]).is_err());
    assert_eq!(app.wb.undo_depth(), (2, 0), "no image, no step");
    assert!(app.wb.export_ggb(None).is_ok());
}

#[test]
fn dropped_images_go_before_documents() {
    let mut app = app("A = (1, 1)\n");
    app.wb.run_line("B = (2, 2)").unwrap();
    let [image, document] = ["a.PNG", "b.ggb"].map(PathBuf::from);
    app.open_dropped(vec![document, image.clone()]);
    assert_eq!(app.files.images, [image]);
    assert!(app.files.question().is_none() && app.files.due.is_none());
}
