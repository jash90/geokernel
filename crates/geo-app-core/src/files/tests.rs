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
    // `UndoManager.notifyUnsaved` comes with a stored step only
    assert!(app.redo());
    app.track_changes();
    assert!(app.is_saved(), "redo stores no step");
    assert!(app.undo());
    app.track_changes();
    assert!(app.is_saved(), "undo stores no step");
    app.wb.run_line("C = (3, 3)").unwrap();
    app.track_changes();
    assert!(!app.is_saved());
    app.document_saved(&file);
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
fn the_changes_that_call_set_unsaved_and_no_others() {
    let mut app = app("A = (1, 1)\nB = (2, 2)\nC = (3, 3)\n");
    let folder = Folder::new("marks");
    let file = folder.file("a.ggb");
    app.track_changes();
    let saved = |app: &mut App| {
        app.track_changes();
        let saved = app.is_saved();
        app.document_saved(&file);
        saved
    };
    // Showing, hiding and moving panels mark nothing.
    app.show_panel(crate::dock::SPREADSHEET, true);
    app.show_panel(crate::dock::ALGEBRA, false);
    assert!(saved(&mut app), "the panels");
    // `Kernel.setConstructionStep`
    assert!(app.wb.set_construction_step(1));
    assert!(!saved(&mut app), "the construction step");
    assert!(!app.wb.set_construction_step(1));
    assert!(saved(&mut app), "the same step");
    // F9 and Ctrl+R mark even when no value changes.
    app.wb.recompute_construction();
    assert!(!saved(&mut app), "a recomputation");
    // `PropertiesViewD.closeDialog` stores undo info on every close.
    app.options = Some(crate::options::Dialog::default());
    assert!(saved(&mut app), "opening the options");
    // These rows of the options call no `setUnsaved`.
    app.wb.set_option(Opt::TooltipTimeout, "3").unwrap();
    app.wb.set_option(Opt::LocalizedLabels, "false").unwrap();
    assert!(saved(&mut app), "the tooltips and the labels");
    app.wb.set_option(Opt::AngleUnit, "1").unwrap();
    assert!(!saved(&mut app), "the angle unit");
    app.options = None;
    assert!(!saved(&mut app), "closing the options");
    // `App.toggleShowConstructionProtocolNavigation` calls `setUnsaved`.
    app.show_navigation_bar(true);
    assert!(!saved(&mut app), "the navigation bar");
    app.show_navigation_bar(true);
    assert!(saved(&mut app), "the same navigation bar again");
    // `ZoomIn` and `ZoomOut` call `setUnsaved`, one after another too.
    app.wb.run_line("ZoomIn(2)").unwrap();
    assert!(!saved(&mut app), "a zoom");
    app.wb.run_line("ZoomIn(2)").unwrap();
    assert!(!saved(&mut app), "another zoom");
}

#[test]
fn the_coordinates_and_the_tooltips_of_a_document_mark_it_on_closing_only() {
    // `OptionsAdvancedD.actionPerformed`: the coordinates, the tooltip
    // timeout and the tooltip language call no `setUnsaved`.
    let file = "<geogebra><gui><tooltipSettings language=\"de\" timeout=\"5\"/></gui>\
        <kernel><coordStyle val=\"1\"/></kernel>\
        <construction><element type=\"point\" label=\"A\">\
        <coords x=\"1\" y=\"1\" z=\"1\"/></element></construction></geogebra>";
    let mut wb = Workbench::default();
    wb.load_bytes(file.as_bytes(), "a.xml").unwrap();
    let mut app = App::new(wb, None);
    app.document_loaded(None);
    app.track_changes();
    assert_eq!(app.wb.option_value(Opt::Coordinates), "1");
    assert_eq!(
        app.wb.option_value(Opt::TooltipTimeout),
        "2",
        "five seconds"
    );
    app.options = Some(crate::options::Dialog::default());
    app.track_changes();
    app.wb.set_option(Opt::Coordinates, "2").unwrap();
    app.track_changes();
    assert!(app.is_saved(), "the coordinates");
    app.wb.set_option(Opt::TooltipTimeout, "4").unwrap();
    app.track_changes();
    assert!(app.is_saved(), "the tooltips");
    assert_eq!(app.wb.option_value(Opt::Coordinates), "2");
    let language = app
        .wb
        .options()
        .get(Section::Gui, "tooltipSettings", None, "language");
    assert_eq!(language, Some("de"), "the language of the document is kept");
    app.options = None;
    app.track_changes();
    assert!(!app.is_saved(), "closing the options");
}

#[test]
fn a_document_with_only_custom_tools_has_started() {
    let mut wb = Workbench::default();
    for line in ["A = (0, 0)", "B = (1, 1)", "s = Segment(A, B)"] {
        wb.run_line(line).unwrap();
    }
    let owned = |labels: &[&str]| labels.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
    let texts = geo_import::tools::draft::Texts {
        command: "Own".into(),
        name: "Own tool".into(),
        ..Default::default()
    };
    let tool = wb
        .tool_draft()
        .unwrap()
        .create(
            &owned(&["A", "B"]),
            &owned(&["s"]),
            &texts,
            wb.custom_tools(),
        )
        .unwrap();
    let mut app = App::new(Workbench::default(), None);
    app.track_changes();
    app.wb.set_option(Opt::Labeling, "3").unwrap();
    app.track_changes();
    assert!(app.is_saved(), "nothing has started");
    app.wb.add_custom_tool(tool).unwrap();
    app.track_changes();
    assert!(!app.is_saved(), "`getMacroNumber() > 0`");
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
fn save_uses_a_writable_native_file() {
    let folder = Folder::new("own");
    let file = folder.file("a.ggb");
    let mut app = app("A = (1, 1)\n");
    app.document_loaded(Some(&file));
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

/// A script written by hand has comments that a save would drop.
#[test]
fn save_writes_only_a_script_of_this_application_again() {
    let folder = Folder::new("scripts");
    let file = folder.file("a.geo");
    let mut app = app("A = (1, 1)\n");
    app.document_loaded(Some(&file));
    std::fs::write(&file, "# my notes\nA = (1, 1)\n").unwrap();
    assert_eq!(app.save(), Saving::Asks);
    assert!(app.save_path.as_deref().unwrap().ends_with("a.ggb"));
    app.cancel_save();
    let text = app.wb.script_file().unwrap().text;
    for noted in [
        text.replacen("A =", "# my notes\nA =", 1),
        text.replacen("(1, 1)", "(1, 1) # the corner", 1),
        text.replacen("A =", "\nA =", 1),
    ] {
        assert_ne!(noted, text);
        std::fs::write(&file, noted).unwrap();
        assert_eq!(app.save(), Saving::Asks);
        app.cancel_save();
    }
    std::fs::write(&file, text).unwrap();
    assert_eq!(app.save(), Saving::To(file.clone()));
    app.document_saved(&file);
    assert!(app.files.wrote(&file));
}

/// The command that the import cannot read has the lost point as its argument.
#[test]
fn save_asks_for_a_copy_after_a_root_of_a_partly_read_file_was_lost() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="b"><value val="10"/></element>
        <expression label="f" exp="f(x) = sin(x)" type="function"/>
        <element type="function" label="f"/>
        <command name="Roots"><input a0="f" a1="1" a2="b"/>
            <output a0="A" a1="B" a2="C"/></command>
        <element type="point" label="A"/>
        <element type="point" label="B"/>
        <element type="point" label="C"/>
        <command name="NoSuchCommand"><input a0="B"/><output a0="D"/></command>
        <element type="point" label="D"/>
    </construction></geogebra>"#;
    let folder = Folder::new("partly");
    let file = folder.file("a.ggb");
    let mut app = app("");
    app.wb.load_bytes(xml.as_bytes(), "a.ggb").unwrap();
    app.document_loaded(Some(&file));
    for _ in 0..2 {
        // The root is lost and comes back.
        for value in [4.0, 10.0] {
            let b = app.wb.construction().id("b").unwrap();
            assert!(app.wb.set_number(b, value));
            assert_eq!(app.save(), Saving::Asks);
            assert!(app.save_path.as_deref().unwrap().ends_with("a-kopia.ggb"));
        }
        assert!(app.wb.undo() && app.wb.undo());
        assert_eq!(app.save(), Saving::To(file.clone()));
        app.document_saved(&file);
    }
}

#[test]
fn names_of_saved_files() {
    let saved = |path: &str| save_path(Path::new(path));
    assert_eq!(saved("my.v2"), Path::new("my.v2.ggb"));
    assert_eq!(saved("my.GGB"), Path::new("my.GGB"));
    assert_eq!(saved("dir/what*?"), Path::new("dir/what__.ggb"));
    assert_eq!(saved("dir/what?.GEO"), Path::new("dir/what_.GEO"));
    assert_eq!(saved("geo"), Path::new("geo.ggb"));
    let script = |path: &str| script_path(Path::new(path));
    assert_eq!(script("my.v2"), Path::new("my.v2.geo"));
    assert_eq!(script("my.ggb"), Path::new("my.ggb"));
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
    // a table is a document to the loader, which fails on it
    assert_eq!(
        app.openings(&[table.clone(), gone.clone(), folder.0.join("t.ggb")]),
        [
            Opening::Here(table),
            Opening::Missing(gone),
            Opening::Into(tools)
        ]
    );
    // a page counts no window, and `.html` and `.htm` are tried in turn
    let [page, old_page] = ["p.html", "q.HTM"].map(|name| folder.file(name));
    assert_eq!(
        app.openings(&[folder.0.join("p"), b.clone(), old_page.clone(), a.clone()]),
        [
            Opening::Page(page),
            Opening::Here(b.clone()),
            Opening::Page(old_page),
            Opening::Elsewhere(a.clone()),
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
    // The list is written when a window closes (`saveFileList`).
    let store = app.preferences.clone().unwrap();
    assert_eq!(Recent::load(&store), Recent::default());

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
fn a_drop_takes_documents_and_tools_only() {
    let folder = Folder::new("dropped");
    let names = ["a.ggb", "t.ggt", "t.csv", "p.html", "d.dat"];
    let [a, tools, table, page, data] = names.map(|name| folder.file(name));
    let mut app = app("A = (1, 1)\n");
    app.wb.run_line("B = (2, 2)").unwrap();
    // tools alone leave the document without a question
    app.open_dropped(vec![tools.clone()]);
    assert!(app.files.question().is_none());
    assert_eq!(app.files.due.take(), Some(Next::Open(vec![tools.clone()])));
    // `FileDropTargetListener` passes over everything else
    app.open_dropped(vec![table.clone(), page, data]);
    assert!(app.files.question().is_none() && app.files.due.is_none());
    app.open_dropped(vec![table, tools.clone(), a.clone()]);
    let next = Next::Open(vec![tools, a]);
    assert_eq!(app.files.question(), Some(&next));
}

#[test]
fn a_web_page_forgets_the_previous_save_destination() {
    let folder = Folder::new("page");
    let a = folder.file("a.ggb");
    let mut app = app("A = (1, 1)\n");
    app.document_loaded(Some(&a));
    app.track_changes();
    app.wb.run_line("B = (2, 2)").unwrap();
    app.track_changes();
    assert!(!app.is_saved());
    app.document_saved(&a);
    app.web_page_loaded();
    assert!(app.source_path.is_none());
    assert!(app.files.written.is_none());
    assert_eq!(app.save(), Saving::Asks);
    assert_eq!(app.files.recent.files(), [a]);
    app.track_changes();
    assert!(app.is_saved());
}

#[test]
fn the_next_file_of_the_folder() {
    let folder = Folder::new("next");
    let [c, a, _] = ["c.ggb", "a.ggb", "b.txt"].map(|name| folder.file(name));
    let first = std::fs::read_dir(&folder.0)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| has_extension(path, "ggb"));
    let mut app = app("");
    app.files.recent.add(&a);
    assert_eq!(
        app.next_in_folder(),
        first,
        "starts in the recent file's folder"
    );
    app.document_loaded(Some(&a));
    assert_eq!(app.next_in_folder(), Some(c.clone()));
    app.document_loaded(Some(&c));
    assert_eq!(app.next_in_folder(), first);
    app.document_loaded(None);
    assert_eq!(app.next_in_folder(), first);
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
    assert!(!app.is_saved());
    assert_eq!(app.title(), "geokernel (2)");
    app.document_loaded(Some(Path::new("folder/a.ggb")));
    assert_eq!(app.title(), "a.ggb");
}

const IMAGE: &[u8] = include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");

#[test]
fn images_are_placed_at_the_lower_quarters_of_the_view_with_no_step() {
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
    // `GuiManagerD.loadImage` stores no checkpoint: the next step is
    // undone with the images
    assert_eq!(app.wb.undo_depth(), (0, 0));
    assert!(!app.undo());
    app.wb.run_line("F = (0, 0)").unwrap();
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
    assert_eq!(app.wb.undo_depth(), (1, 0));
    assert!(app.insert_images(vec![b"no image".to_vec()]).is_err());
    assert_eq!(app.wb.undo_depth(), (1, 0), "no image, no step");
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

#[test]
fn another_document_drops_the_files_that_wait_to_be_inserted() {
    let mut app = app("A = (1, 1)");
    app.files.construction_path = Some((ConstructionAction::Insert, "a.ggb".into()));
    let copied = app.wb.copy_objects(&["A".into()]).unwrap().unwrap();
    app.files.insert_clipboard = Some((copied, None, "a.ggb".into()));
    let waiting = (ConstructionAction::Insert, "b.ggb".into());
    app.files.constructions.push_back(waiting);
    app.files.insert_result = Some(String::new());
    app.cancel_questions();
    assert!(!app.files.asking());
    assert!(app.files.constructions.is_empty());
}
