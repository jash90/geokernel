use crate::app::App;
use crate::chooser::{choose, Chooser, Chosen};
use eframe::egui;
use geo_app_core::files::ConstructionAction;
use geo_app_core::text::{self, Label};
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
        let (_, path) = app
            .files
            .construction_path
            .as_mut()
            .expect("pending chooser");
        let file = match chosen {
            Chosen::Files(files) => Some(files.into_iter().next()),
            Chosen::Cancelled => Some(None),
            Chosen::NotAsked => path_dialog(ctx, action, path),
        };
        if let Some(file) = file {
            app.files.construction_path = None;
            if let Some(path) = file {
                if let Err(error) = open(app, action, &path) {
                    app.load_error = Some(format!("{}: {error}", path.display()));
                }
            }
        }
    }
    if app.files.insert_clipboard.is_some() {
        conflict_dialog(app, ctx);
    }
}

fn path_dialog(
    ctx: &egui::Context,
    action: ConstructionAction,
    path: &mut String,
) -> Option<Option<PathBuf>> {
    let modal = egui::Modal::new(egui::Id::unique("construction-file")).show(ctx, |ui| {
        ui.heading(caption(action));
        let label = ui.label("Ścieżka do konstrukcji GeoGebry");
        let field = ui
            .add(
                egui::TextEdit::singleline(path)
                    .desired_width(360.0)
                    .char_limit(4096),
            )
            .labelled_by(label.id);
        let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if !enter && !ui.memory(|memory| memory.focused().is_some()) {
            field.request_focus();
        }
        let ready = !path.trim().is_empty();
        ui.horizontal(|ui| {
            let open = ui.add_enabled(ready, egui::Button::new("Otwórz")).clicked();
            if ready && (open || enter) {
                Some(Some(PathBuf::from(path.trim())))
            } else {
                ui.button(text::label(Label::Cancel))
                    .clicked()
                    .then_some(None)
            }
        })
        .inner
    });
    let closed = modal.should_close();
    modal.inner.or(closed.then_some(None))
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
            let notice = source.notice.take();
            if let Some(clipboard) = source.copy_for_insert()? {
                if conflicts(app, &clipboard).next().is_some() {
                    app.files.insert_clipboard = Some((clipboard, notice));
                } else {
                    insert(app, clipboard, false, notice)?;
                }
            } else if let Some(notice) = notice {
                app.wb.notice = Some(notice);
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
    let Some((clipboard, _)) = app.files.insert_clipboard.as_ref() else {
        return;
    };
    let modal = egui::Modal::new(egui::Id::unique("insert-file-conflicts")).show(ctx, |ui| {
        ui.heading("Powtarzające się nazwy obiektów");
        let mut labels = conflicts(app, clipboard);
        let mut preview = labels.by_ref().take(12).collect::<Vec<_>>().join(", ");
        if labels.next().is_some() {
            preview.push_str(", …");
        }
        ui.label(preview);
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
        let (clipboard, notice) = app.files.insert_clipboard.take().expect("pending insert");
        if let Some(overwrite) = choice {
            if let Err(error) = insert(app, clipboard, overwrite, notice) {
                app.load_error = Some(error);
            }
        }
    }
}

fn insert(
    app: &mut App,
    mut clipboard: Clipboard,
    overwrite: bool,
    notice: Option<String>,
) -> Result<(), String> {
    let labels = app.wb.insert_objects(&mut clipboard, overwrite)?;
    app.select_only(
        labels
            .last()
            .and_then(|label| app.wb.construction().id(label)),
    );
    app.property_selection = labels.into_iter().collect();
    if notice.is_some() {
        app.wb.notice = notice;
    }
    Ok(())
}
