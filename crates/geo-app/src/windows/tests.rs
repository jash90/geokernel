use super::*;
use eframe::egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, ViewportEvent, ViewportInfo};
use std::path::PathBuf;

/// The windows with the viewports of egui driven as eframe drives them.
struct Desktop {
    ctx: egui::Context,
    windows: Windows,
    time: f64,
    commands: Vec<(ViewportId, ViewportCommand)>,
    viewports: Vec<(ViewportId, Option<Callback>)>,
}

type Callback = Arc<dyn Fn(&mut egui::Ui) + Send + Sync>;

impl Desktop {
    fn new(script: &str) -> Desktop {
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        let app = App::new(Workbench::from_script(script).unwrap(), None);
        let mut desktop = Desktop {
            ctx,
            windows: Windows::new(app, Metrics::desktop(), true),
            time: 0.0,
            commands: Vec::new(),
            viewports: vec![(ViewportId::ROOT, None)],
        };
        desktop.settle();
        desktop
    }

    /// One frame of the window `at`.
    fn frame(&mut self, at: usize, events: Vec<Event>, close: bool) {
        self.time += 0.1;
        let viewport = self.windows.lock().documents[at].viewport;
        self.frame_viewport(viewport, events, close);
    }

    fn frame_viewport(&mut self, viewport: ViewportId, events: Vec<Event>, close: bool) {
        let (_, callback) = self
            .viewports
            .iter()
            .find(|(id, _)| *id == viewport)
            .cloned()
            .expect("viewport exists");
        let mut input = RawInput {
            viewport_id: viewport,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        for (id, _) in &self.viewports {
            let place = Pos2::new(100.0, 50.0);
            input.viewports.insert(
                *id,
                ViewportInfo {
                    outer_rect: Some(Rect::from_min_size(place, SIZE)),
                    inner_rect: Some(Rect::from_min_size(place, SIZE)),
                    events: match close && *id == viewport {
                        true => vec![ViewportEvent::Close],
                        false => Vec::new(),
                    },
                    ..Default::default()
                },
            );
        }
        let windows = self.windows.clone();
        let mut output = self.ctx.run_ui(input, |ui| match &callback {
            Some(callback) => callback(ui),
            None => {
                windows.logic(ui.ctx());
                windows.show(ui);
            }
        });
        output.textures_delta.clear();
        self.viewports = output
            .viewport_output
            .iter()
            .map(|(id, output)| (*id, output.viewport_ui_cb.clone()))
            .collect();
        for (id, output) in output.viewport_output {
            self.commands
                .extend(output.commands.into_iter().map(|command| (id, command)));
        }
        // The root is first, the others in the order they were opened.
        let documents = &self.windows.lock().documents;
        self.viewports
            .sort_by_key(|(id, _)| documents.iter().position(|d| d.viewport == *id));
    }

    /// Two rounds over all the windows.
    fn settle(&mut self) {
        for _ in 0..2 {
            self.frame_viewport(ViewportId::ROOT, Vec::new(), false);
            let children: Vec<_> = self
                .viewports
                .iter()
                .map(|(id, _)| *id)
                .filter(|&id| id != ViewportId::ROOT)
                .collect();
            for id in children {
                self.frame_viewport(id, Vec::new(), false);
            }
        }
    }

    fn press(&mut self, at: usize, modifiers: Modifiers, key: Key) {
        for pressed in [true, false] {
            let event = Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            if at < self.count() {
                self.frame(at, vec![event], false);
            }
        }
        self.settle();
    }

    fn close(&mut self, at: usize) {
        self.commands.clear();
        self.frame(at, Vec::new(), true);
        self.settle();
    }

    fn app<R>(&self, at: usize, look: impl FnOnce(&mut App) -> R) -> R {
        look(&mut self.windows.lock().documents[at].app)
    }

    fn labels(&self, at: usize) -> Vec<String> {
        self.app(at, |app| {
            let c = app.wb.construction();
            let labels = app.wb.object_ids().map(|id| c.label(id).to_owned());
            labels.collect()
        })
    }

    fn count(&self) -> usize {
        self.windows.lock().documents.len()
    }

    /// Whether the root viewport was told to close, which ends the program.
    fn ended(&self) -> bool {
        self.commands
            .contains(&(ViewportId::ROOT, ViewportCommand::Close))
    }

    fn titles(&self) -> Vec<String> {
        let shared = self.windows.lock();
        shared.documents.iter().map(|d| d.title.clone()).collect()
    }
}

const TWO_POINTS: &str = "A = (1, 1)\nB = (3, 1)\n";

#[test]
fn startup_and_secondary_windows_show_table_files_without_a_save_target() {
    let dir = std::env::temp_dir().join(format!("geokernel-start-tables-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("first.csv");
    let dat = dir.join("second.dat");
    std::fs::write(&csv, "1,2\n3,4\n").unwrap();
    std::fs::write(&dat, "5,6\n7,8\n").unwrap();
    let d = Desktop::new("");
    let table = crate::cli::opens_as_table(&csv);
    let window = crate::Window(d.windows)
        .with_initial_file(Some(csv), table)
        .with_windows(&[dat]);
    let state = window.0.lock();
    assert_eq!(state.documents.len(), 2);
    for (document, expected) in state.documents.iter().zip([4.0, 8.0]) {
        let app = &document.app;
        assert!(app.show_spreadsheet && app.source_path.is_none());
        let c = app.wb.construction();
        assert_eq!(
            c.value(c.id("B2").unwrap()),
            geo_kernel::Value::Number(expected)
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn every_window_has_its_own_document_and_history() {
    let mut d = Desktop::new(TWO_POINTS);
    d.press(0, Modifiers::COMMAND, Key::N);
    assert_eq!((d.count(), d.viewports.len()), (2, 2));
    assert!(d.labels(1).is_empty(), "a new window is empty");
    assert_eq!(d.titles(), ["geokernel (1)", "geokernel (2)"]);
    d.app(1, |app| app.wb.run_line("P = (0, 0)").unwrap());
    d.press(0, Modifiers::COMMAND, Key::A);
    d.settle();
    assert_eq!(d.app(0, |app| app.selected_ids().len()), 2);
    assert_eq!(d.app(1, |app| app.selected_ids().len()), 0);
    assert_eq!(d.titles(), ["geokernel (1)", "geokernel (2)"]);
    assert!(!d.app(1, |app| app.is_saved()));
    d.press(1, Modifiers::COMMAND, Key::Z);
    assert!(d.labels(1).is_empty());
    assert_eq!(d.labels(0), ["A", "B"]);
    assert!(!d.app(0, |app| app.wb.can_undo()));
}

#[test]
fn next_file_shortcut_leaves_multiple_windows_alone() {
    let mut d = Desktop::new(TWO_POINTS);
    d.press(0, Modifiers::COMMAND, Key::N);
    d.press(1, Modifiers::COMMAND, Key::N);
    d.app(0, |app| app.wb.run_line("P = (0, 0)").unwrap());

    for from in 0..3 {
        d.commands.clear();
        d.press(from, Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
        assert!(!d
            .commands
            .iter()
            .any(|(_, command)| matches!(command, ViewportCommand::Focus)));
        assert!(d.app(from, |app| app.files.question().is_none()));
        assert_eq!(d.count(), 3);
        assert_eq!(d.labels(0), ["A", "B", "P"]);
        assert!(d.labels(1).is_empty() && d.labels(2).is_empty());
    }
    d.close(2);
    d.close(1);
    assert_eq!(d.count(), 1);
    d.press(0, Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
    assert!(d.app(0, |app| app.files.question() == Some(&Next::NextInFolder)));
}

#[test]
fn a_new_window_is_a_little_off_the_old_one() {
    let mut d = Desktop::new(TWO_POINTS);
    d.press(0, Modifiers::COMMAND, Key::N);
    d.windows.open(Path::new("missing.geo"));
    d.settle();
    let shared = d.windows.lock();
    let builders: Vec<_> = shared.documents[1..]
        .iter()
        .map(|document| document.builder.clone().unwrap())
        .collect();
    let places = [Pos2::new(120.0, 70.0), Pos2::new(140.0, 90.0)];
    for (builder, place) in builders.iter().zip(places) {
        assert_eq!(builder.position, Some(place));
        assert_eq!(builder.inner_size, Some(SIZE));
    }
}

#[test]
fn documents_and_preferences_restore_their_saved_window_size() {
    let dir = std::env::temp_dir().join(format!("geokernel-window-size-{}", std::process::id()));
    let store = Store::new(&dir);
    let mut wb = Workbench::from_script(TWO_POINTS).unwrap();
    wb.set_window_size([950, 650]);
    let mut settings = wb.preferences();
    geo_app_core::preferences::set_window_size(&mut settings, 880, 660);
    store.save(&settings).unwrap();
    let file = dir.join("sized.ggb");
    std::fs::write(&file, wb.export_ggb(None).unwrap()).unwrap();

    let mut desktop = Desktop::new(TWO_POINTS);
    desktop.windows.set_preferences(Some(store));
    desktop.app(0, |app| app.files.due = Some(Next::Open(vec![file])));
    desktop.settle();
    assert!(desktop.commands.contains(&(
        ViewportId::ROOT,
        ViewportCommand::InnerSize(Vec2::new(950.0, 650.0)),
    )));

    desktop.press(0, Modifiers::COMMAND, Key::N);
    desktop.settle();
    assert_eq!(
        desktop.windows.lock().documents[1]
            .builder
            .as_ref()
            .unwrap()
            .inner_size,
        Some(Vec2::new(880.0, 660.0))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_is_copied_in_one_window_is_pasted_in_another() {
    let mut d = Desktop::new(TWO_POINTS);
    d.app(0, |app| app.wb.run_line("s = Segment(A, B)").unwrap());
    d.press(0, Modifiers::COMMAND, Key::N);
    d.app(1, |app| app.wb.run_line("A = (5, 5)").unwrap());
    d.app(0, |app| {
        let id = app.wb.construction().id("s");
        app.select_only(id);
    });
    d.frame(0, vec![Event::Copy], false);
    d.settle();
    d.frame(1, vec![Event::Paste("s".into())], false);
    d.settle();
    let pasted = d.labels(1);
    assert_eq!(pasted.len(), 4, "{pasted:?}");
    assert!(pasted.contains(&"A_{1}".to_owned()), "{pasted:?}");
    assert_eq!(d.labels(0).len(), 3);
    d.close(1);
    d.frame(0, vec![Event::Paste("s".into())], false);
    assert_eq!(d.labels(0).len(), 6, "the copy outlives the windows");
}

#[test]
fn the_windows_keep_their_widgets_apart() {
    let mut d = Desktop::new("f(x) = x^2\n");
    let before = d.ctx.data(|data| data.len());
    d.press(0, Modifiers::COMMAND, Key::N);
    d.app(1, |app| app.wb.run_line("f(x) = sin(x)").unwrap());
    d.settle();
    assert_eq!(d.ctx.data(|data| data.len()), before);
    let shared = d.windows.lock();
    assert!(shared
        .documents
        .iter()
        .all(|document| !document.data.is_empty()));
}

#[test]
fn closing_a_window_leaves_the_others_and_the_last_one_ends_the_program() {
    let mut d = Desktop::new(TWO_POINTS);
    d.press(0, Modifiers::COMMAND, Key::N);
    d.press(0, Modifiers::COMMAND, Key::N);
    for (at, line) in [(1, "P = (0, 0)"), (2, "Q = (0, 0)")] {
        d.app(at, |app| app.wb.run_line(line).unwrap());
    }
    d.settle();
    let survivor = d.windows.lock().documents[1].viewport;
    d.close(0);
    assert!(d
        .commands
        .contains(&(ViewportId::ROOT, ViewportCommand::CancelClose)));
    assert!(!d.ended());
    assert!(d
        .commands
        .contains(&(ViewportId::ROOT, ViewportCommand::Visible(false))));
    assert_eq!((d.count(), d.viewports.len()), (2, 3));
    assert_eq!(d.labels(0), ["P"]);
    assert_eq!(d.windows.lock().documents[0].viewport, survivor);
    assert!(!d.commands.iter().any(|(id, command)| {
        *id == survivor
            && matches!(
                command,
                ViewportCommand::InnerSize(_) | ViewportCommand::OuterPosition(_)
            )
    }));
    assert_eq!(d.titles(), ["geokernel (1)", "geokernel (2)"]);

    d.close(1);
    assert_eq!(d.count(), 2, "unsaved changes");
    assert_eq!(
        d.app(1, |app| app.files.question().cloned()),
        Some(Next::Close)
    );
    d.app(1, |app| app.answer(geo_app_core::files::Answer::Cancel));
    d.settle();
    assert_eq!(d.count(), 2);
    d.close(1);
    d.app(1, |app| app.answer(geo_app_core::files::Answer::DontSave));
    d.settle();
    assert_eq!((d.count(), d.viewports.len()), (1, 2));
    assert_eq!(d.titles(), ["geokernel"]);

    d.close(0);
    assert!(!d.ended(), "it asks first");
    d.app(0, |app| app.answer(geo_app_core::files::Answer::DontSave));
    d.settle();
    assert!(d.ended());
    d.commands.clear();
    d.frame_viewport(ViewportId::ROOT, Vec::new(), true);
    assert!(
        d.commands.is_empty(),
        "nothing holds it back: {:?}",
        d.commands
    );
}

#[test]
fn a_surviving_window_can_open_another_after_the_first_window_closes() {
    let mut d = Desktop::new(TWO_POINTS);
    d.press(0, Modifiers::COMMAND, Key::N);
    d.app(1, |app| app.wb.run_line("P = (0, 0)").unwrap());

    d.close(0);
    d.press(0, Modifiers::COMMAND, Key::N);
    assert_eq!((d.count(), d.viewports.len()), (2, 3));
    assert_eq!(d.labels(0), ["P"]);
    assert!(d.labels(1).is_empty());
}

#[test]
fn a_backend_that_cannot_hide_its_root_keeps_the_surviving_document() {
    let mut d = Desktop::new(TWO_POINTS);
    d.windows.lock().root_can_hide = false;
    d.press(0, Modifiers::COMMAND, Key::N);
    d.app(1, |app| app.wb.run_line("P = (0, 0)").unwrap());
    d.close(0);
    assert_eq!((d.count(), d.viewports.len()), (1, 1));
    assert_eq!(d.labels(0), ["P"]);
    assert_eq!(d.windows.lock().documents[0].viewport, ViewportId::ROOT);
    assert!(!d.ended());
    assert_eq!(d.titles(), ["geokernel"]);
}

#[test]
fn close_all_asks_in_the_windows_with_changes() {
    let mut d = Desktop::new(TWO_POINTS);
    for _ in 0..2 {
        d.press(0, Modifiers::COMMAND, Key::N);
    }
    d.app(1, |app| app.wb.run_line("P = (0, 0)").unwrap());
    d.settle();
    d.press(2, Modifiers::COMMAND, Key::W);
    // `exitAll` goes through the windows in order: the second one asks and
    // the third waits for the answer.
    assert_eq!(d.count(), 2);
    assert_eq!(d.labels(0), ["P"]);
    assert_eq!(
        d.app(0, |app| app.files.question().cloned()),
        Some(Next::Close)
    );
    assert_eq!(d.app(1, |app| app.files.question().cloned()), None);
    d.app(0, |app| app.answer(geo_app_core::files::Answer::DontSave));
    d.settle();
    assert!(d.ended());
}

#[test]
fn close_all_asks_one_window_after_another_and_cancel_keeps_one() {
    let mut d = Desktop::new(TWO_POINTS);
    for _ in 0..2 {
        d.press(0, Modifiers::COMMAND, Key::N);
    }
    d.app(0, |app| app.wb.run_line("P = (0, 0)").unwrap());
    d.app(2, |app| app.wb.run_line("Q = (0, 0)").unwrap());
    d.settle();
    d.app(1, |app| app.files.requests.push(Request::CloseAll));
    d.settle();
    let question = |d: &Desktop, at| d.app(at, |app| app.files.question().cloned());
    assert_eq!(d.count(), 3);
    assert_eq!(question(&d, 0), Some(Next::Close));
    assert_eq!(question(&d, 2), None, "it waits for the first answer");
    d.app(0, |app| app.answer(geo_app_core::files::Answer::Cancel));
    d.settle();
    // The first stays, the second closes, the third asks.
    assert_eq!(d.count(), 2);
    assert_eq!(d.labels(1), ["Q"]);
    assert_eq!(question(&d, 0), None);
    assert_eq!(question(&d, 1), Some(Next::Close));
    d.app(1, |app| app.answer(geo_app_core::files::Answer::DontSave));
    d.settle();
    assert_eq!(d.count(), 1);
    assert_eq!(d.labels(0), ["A", "B", "P"]);
    assert!(!d.ended());
}

#[test]
fn a_quit_request_closes_as_close_all_does() {
    let mut d = Desktop::new(TWO_POINTS);
    d.press(0, Modifiers::COMMAND, Key::N);
    d.app(1, |app| app.wb.run_line("P = (0, 0)").unwrap());
    d.settle();
    d.commands.clear();
    d.windows.quit_requests().store(true, Ordering::Relaxed);
    d.settle();
    // The window without changes closes, the other one asks and stays.
    assert_eq!(d.count(), 1);
    assert_eq!(d.labels(0), ["P"]);
    assert!(!d.ended());
    assert_eq!(
        d.app(0, |app| app.files.question().cloned()),
        Some(Next::Close)
    );
    // Asked again while the question is open, nothing more happens.
    d.windows.quit_requests().store(true, Ordering::Relaxed);
    d.settle();
    assert_eq!(d.count(), 1);
    assert!(!d.ended());
    d.app(0, |app| app.answer(geo_app_core::files::Answer::DontSave));
    d.settle();
    assert!(d.ended());
}

#[test]
fn a_quit_request_without_changes_ends_the_program() {
    let mut d = Desktop::new(TWO_POINTS);
    d.commands.clear();
    d.windows.quit_requests().store(true, Ordering::Relaxed);
    d.settle();
    assert!(d.ended());
}

#[test]
fn files_open_in_windows_of_their_own_and_once() {
    let dir = std::env::temp_dir().join(format!("geokernel-windows-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = |name: &str, text: &str| -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    };
    let [a, b, c] = [
        file("a.geo", "P = (0, 0)\n"),
        file("b.geo", "Q = (0, 0)\n"),
        file("c.geo", "this is no script\n"),
    ];
    let store = Store::new(dir.join("preferences"));
    let mut d = Desktop::new(TWO_POINTS);
    d.windows.set_preferences(Some(store.clone()));
    d.app(0, |app| {
        app.files.due = Some(Next::Open(vec![a.clone(), b.clone(), c]))
    });
    d.settle();
    assert_eq!(d.count(), 3);
    assert_eq!(d.labels(0), ["P"]);
    assert_eq!(d.labels(1), ["Q"]);
    assert!(d.app(2, |app| app.load_error.is_some()
        && app.source_path.is_none()));
    assert_eq!(d.titles(), ["a.geo", "b.geo", "geokernel (3)"]);
    let recent = [b.canonicalize().unwrap(), a.canonicalize().unwrap()];
    // The list is written when a window closes (`saveFileList`).
    assert!(Recent::load(&store).files().is_empty());
    assert_eq!(d.windows.lock().recent.files(), recent);

    d.commands.clear();
    d.app(2, |app| app.open_recent(&a));
    d.settle();
    assert!(d
        .commands
        .contains(&(ViewportId::ROOT, ViewportCommand::Focus)));
    assert_eq!(d.labels(0), ["P"]);
    // The recent list is the same in every window.
    d.app(0, |app| app.files.requests.push(Request::CloseAll));
    d.settle();
    assert!(d.ended());
    assert_eq!(Recent::load(&store).files(), recent);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_of_the_command_line_joins_the_saved_recent_list() {
    let dir = std::env::temp_dir().join(format!("geokernel-recent-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = |name: &str| -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, "P = (0, 0)\n").unwrap();
        path.canonicalize().unwrap()
    };
    let [a, b, c] = [file("a.geo"), file("b.geo"), file("c.geo")];
    let store = Store::new(dir.join("preferences"));
    let mut saved = Recent::default();
    saved.add(&a);
    saved.add(&b);
    saved.save(&store).unwrap();
    let d = Desktop::new(TWO_POINTS);
    d.windows.set_preferences(Some(store.clone()));
    d.windows.with_first(|app| app.document_loaded(Some(&c)));
    // the list the windows share, which the first window draws next; it is
    // written when a window closes
    assert_eq!(
        d.windows.lock().recent.files(),
        [c.clone(), b.clone(), a.clone()]
    );
    assert_eq!(Recent::load(&store).files(), [b.clone(), a.clone()]);
    let _ = std::fs::remove_dir_all(&dir);
}
