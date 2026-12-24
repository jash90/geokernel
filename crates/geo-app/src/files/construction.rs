use crate::app::App;
use crate::chooser::{choose, Chooser, Chosen};
use eframe::egui;
use geo_app_core::files::ConstructionAction;
use geo_app_core::text::{self, Label};
use geo_app_core::tools::Tool;
use geo_app_core::workbench::{clipboard::Clipboard, Workbench};
use std::path::{Path, PathBuf};

pub(super) fn caption(action: ConstructionAction) -> &'static str {
    match action {
        ConstructionAction::Insert => "Wstaw plik…",
        ConstructionAction::Template => "Zastosuj szablon…",
    }
}

pub(super) fn dialogs(app: &mut App, ctx: &egui::Context) {
    if let Some((action, _)) = app.files.construction_path.as_ref() {
        let action = *action;
        let chosen = choose(Chooser::Construction(app.files.folder(), caption(action)));
        let (_, paths) = app
            .files
            .construction_path
            .as_mut()
            .expect("pending chooser");
        let files = match chosen {
            Chosen::Files(files) => Some(files),
            Chosen::Cancelled => Some(Vec::new()),
            Chosen::NotAsked => {
                super::paths_dialog(ctx, "construction-files", caption(action), paths)
            }
        };
        if let Some(files) = files {
            app.files.construction_path = None;
            take_files(app, action, files);
        }
    }
    conflict_dialog(app, ctx);
    result_dialog(app, ctx);
    open_waiting(app, ctx);
}

/// Takes the chosen files. For Insert the Move tool comes first; a change
/// from another tool clears the selection (`GuiManagerD.openFile`,
/// `EuclidianController.setMode`).
fn take_files(app: &mut App, action: ConstructionAction, files: Vec<PathBuf>) {
    if files.is_empty() {
        return;
    }
    app.load_error = None;
    app.wb.notice = None;
    if matches!(action, ConstructionAction::Insert) && app.tool.tool() != Tool::Move {
        app.select_tool(Tool::Move);
        app.select_only(None);
    }
    app.files.constructions = files.into_iter().map(|file| (action, file)).collect();
}

/// Opens the files that wait, up to one with a question or a message, which
/// the next frame shows.
fn open_waiting(app: &mut App, ctx: &egui::Context) {
    while !app.files.asking() {
        let Some((action, path)) = app.files.constructions.pop_front() else {
            return;
        };
        if let Err(error) = open(app, action, &path) {
            failed(app, &path, &error);
        }
        ctx.request_repaint();
    }
}

fn failed(app: &mut App, path: &Path, error: &str) {
    app.load_error = lines([app.load_error.take(), Some(named(path, error))]);
}

fn named(path: &Path, text: &str) -> String {
    format!("{}: {text}", path.display())
}

fn lines<const N: usize>(texts: [Option<String>; N]) -> Option<String> {
    let lines: Vec<_> = texts.into_iter().flatten().collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn open(app: &mut App, action: ConstructionAction, path: &Path) -> Result<(), String> {
    let mut source = Workbench::default();
    let bytes = geo_app_core::files::read_construction(path)?;
    match action {
        ConstructionAction::Template => {
            source.load_bytes(&bytes, "Szablon")?;
            app.wb.apply_template(&source, &app.selected_labels());
        }
        ConstructionAction::Insert => {
            source.load_bytes(&bytes, "Konstrukcja")?;
            let notice = source.notice.take().map(|notice| named(path, &notice));
            if let Some(clipboard) = source.copy_for_insert()? {
                if conflicts(app, &clipboard).next().is_some() {
                    app.files.insert_clipboard = Some((clipboard, notice, path.to_path_buf()));
                } else {
                    insert(app, clipboard, false, notice)?;
                }
            } else {
                app.wb.notice = lines([app.wb.notice.take(), notice]);
                app.files.insert_result = Some(result("", false));
            }
        }
    }
    Ok(())
}

fn conflicts<'a>(app: &'a App, clipboard: &'a Clipboard) -> impl Iterator<Item = &'a str> {
    let c = app.wb.construction();
    clipboard
        .labels()
        .iter()
        .map(String::as_str)
        .filter(|label| c.id(label).is_some_and(|id| !c.is_blank_cell(id)))
}

fn conflict_dialog(app: &mut App, ctx: &egui::Context) {
    let Some((clipboard, ..)) = app.files.insert_clipboard.as_ref() else {
        return;
    };
    let modal = egui::Modal::new(egui::Id::unique("insert-file-conflicts")).show(ctx, |ui| {
        ui.heading("Powtarzające się nazwy obiektów");
        long_text(ui, conflicts(app, clipboard).collect::<Vec<_>>().join(", "));
        ui.horizontal(|ui| {
            if ui.button("Zmień nazwy wstawianych").clicked() {
                Some(Some(false))
            } else if ui.button("Zastąp istniejące").clicked() {
                Some(Some(true))
            } else {
                ui.button(text::label(Label::Cancel))
                    .clicked()
                    .then_some(None)
            }
        })
        .inner
    });
    if let Some(choice) = modal.inner.or_else(|| modal.should_close().then_some(None)) {
        let (clipboard, notice, path) = app.files.insert_clipboard.take().expect("pending insert");
        if let Some(overwrite) = choice {
            if let Err(error) = insert(app, clipboard, overwrite, notice) {
                failed(app, &path, &error);
            }
        }
    }
}

/// The message after every insert (`App.showRenamedObjectsDialog`).
fn result_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(result) = app.files.insert_result.as_deref() else {
        return;
    };
    let modal = egui::Modal::new(egui::Id::unique("insert-file-result")).show(ctx, |ui| {
        ui.heading("Wstawiono plik");
        long_text(ui, result);
        ui.button("OK").clicked()
    });
    if modal.inner || modal.should_close() {
        app.files.insert_result = None;
    }
}

fn long_text(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.set_max_width(440.0);
    egui::ScrollArea::vertical()
        .max_height(240.0)
        .show(ui, |ui| ui.label(text));
}

/// The names are the ones the objects had before.
fn result(repeated: &str, overwrite: bool) -> String {
    match (repeated, overwrite) {
        ("", _) => "Nie zmieniono żadnej nazwy.".into(),
        (_, false) => format!("Zmieniono nazwy obiektów: {repeated}"),
        (_, true) => format!("Zastąpiono obiekty: {repeated}"),
    }
}

fn insert(
    app: &mut App,
    mut clipboard: Clipboard,
    overwrite: bool,
    notice: Option<String>,
) -> Result<(), String> {
    let repeated = conflicts(app, &clipboard).collect::<Vec<_>>().join(", ");
    // the insert clears what an earlier file left to tell
    let earlier = app.wb.notice.take();
    let inserted = app.insert_copy(&mut clipboard, overwrite);
    let notice = notice.filter(|_| inserted.is_ok());
    app.wb.notice = lines([earlier, app.wb.notice.take(), notice]);
    inserted?;
    app.files.insert_result = Some(result(&repeated, overwrite));
    Ok(())
}
