//! The File menu of the window: its rows, its dialogs, and reading and
//! writing the files (`geo_app_core::files` decides what happens).

use crate::app::App;
use crate::chooser::{choose, Chooser, Chosen};
use eframe::egui;
use geo_app_core::files::{Answer, ConstructionAction, Next, Opening, Request, Saving};

mod construction;
use geo_app_core::shortcuts::{Action, Chord, Key};
use geo_app_core::text::{self, Label};
use std::io::Write;
use std::path::{Path, PathBuf};

/// A bigger text is no list of paths.
const MAX_PATHS_CHARS: usize = 64 * 1024;

/// The rows of the File menu (`FileMenuD`).
pub fn menu(app: &mut App, ui: &mut egui::Ui) {
    let mac = ui.ctx().os().is_mac();
    let row = |ui: &mut egui::Ui, caption: &str, keys: Option<Chord>| {
        let keys = keys.map(|keys| keys.text(mac)).unwrap_or_default();
        let clicked = ui
            .add(egui::Button::new(caption).shortcut_text(keys))
            .clicked();
        if clicked {
            ui.close();
        }
        clicked
    };
    if row(ui, "Nowe okno", Some(Chord::ctrl('N'))) {
        app.run_action(Action::NewWindow);
    }
    if row(ui, "Nowy", None) {
        app.ask_to_save(Next::New);
    }
    if row(ui, "Otwórz…", Some(Chord::ctrl('O'))) {
        app.run_action(Action::OpenFile);
    }
    for action in [ConstructionAction::Insert, ConstructionAction::Template] {
        if row(ui, construction::caption(action), None) {
            app.files.construction_path = Some((action, String::new()));
        }
    }
    ui.add_enabled_ui(!app.files.recent.files().is_empty(), |ui| {
        ui.menu_button("Ostatnio używane", |ui| {
            let files = app.files.recent.files().to_vec();
            for file in files {
                let name = file.file_name().unwrap_or(file.as_os_str());
                let button = ui.button(name.to_string_lossy());
                if button.on_hover_text(file.to_string_lossy()).clicked() {
                    app.open_recent(&file);
                    ui.close();
                }
            }
        });
    });
    ui.separator();
    if row(ui, text::label(Label::SaveFile), Some(Chord::ctrl('S'))) {
        save(app);
    }
    if row(ui, text::label(Label::SaveAsGgb), None) {
        app.files.as_script = false;
        app.save_path = Some(crate::app::default_save_path(app.source_path.as_deref()));
    }
    if row(ui, text::label(Label::SaveAsScript), None) {
        app.files.as_script = true;
        app.save_path = Some(crate::app::default_script_path(app.source_path.as_deref()));
    }
    ui.separator();
    if row(ui, "Eksportuj animowany GIF…", None) {
        crate::gif_export::open(app);
    }
    ui.separator();
    let keys = match mac {
        true => Chord::ctrl('W'),
        false => Chord::plain(Key::F(4)).alt(),
    };
    if row(ui, text::label(Label::Close), Some(keys)) {
        app.run_action(Action::CloseWindow);
    }
    if app.files.other_windows > 0 && row(ui, "Zamknij wszystko", None) {
        app.run_action(Action::CloseAll);
    }
}

/// The rows "Insert Image from" of the Edit menu.
pub fn image_rows(app: &mut App, ui: &mut egui::Ui) {
    // `EditMenuD.menuSelected`: the clipboard row is enabled while the
    // system clipboard holds an image, checked when the submenu opens.
    let checked = egui::Id::unique("clipboard_image_checked");
    let open = ui.menu_button("Wstaw Obrazek z", |ui| {
        if ui.button(text::label(Label::File)).clicked() {
            app.files.image_path = Some(String::new());
            ui.close();
        }
        let has_image = ui
            .data_mut(|d| *d.get_temp_mut_or_insert_with(checked, || clipboard_image().is_some()));
        if ui
            .add_enabled(has_image, egui::Button::new("Schowek"))
            .clicked()
        {
            match clipboard_image() {
                Some(image) => paste_image(app, &image),
                None => app.load_error = Some("W schowku nie ma obrazu.".into()),
            }
            ui.close();
        }
    });
    if open.inner.is_none() {
        ui.data_mut(|d| d.remove::<bool>(checked));
    }
}

/// The image on the system clipboard, also when a text comes with it
/// (`GuiManagerD.getImageFromTransferable`).
fn clipboard_image() -> Option<egui::ColorImage> {
    #[cfg(test)]
    return test_clipboard::image();
    #[cfg(all(
        not(test),
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    {
        let image = arboard::Clipboard::new().ok()?.get_image().ok()?;
        Some(egui::ColorImage::from_rgba_unmultiplied(
            [image.width, image.height],
            &image.bytes,
        ))
    }
    #[cfg(all(
        not(test),
        not(any(target_os = "linux", target_os = "macos", target_os = "windows"))
    ))]
    None
}

/// Places an image of the system clipboard.
pub fn paste_image(app: &mut App, image: &egui::ColorImage) {
    let result = png(image).and_then(|bytes| app.insert_images(vec![bytes]));
    image_result(app, result);
}

fn image_result(app: &mut App, result: Result<(), String>) {
    if let Err(error) = result {
        app.load_error = Some(format!("Nie można wstawić obrazu: {error}"));
    }
}

/// The image as a PNG file.
fn png(image: &egui::ColorImage) -> Result<Vec<u8>, String> {
    use geo_kernel::kernel::image::{MAX_ASSET_BYTES, MAX_DIMENSION};
    let [width, height] = image
        .size
        .map(|size| u32::try_from(size).unwrap_or(u32::MAX));
    if width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err("image dimensions exceed the limit".into());
    }
    let mut pixels = Vec::with_capacity(image.pixels.len() * 4);
    for pixel in &image.pixels {
        pixels.extend(pixel.to_srgba_unmultiplied());
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(&pixels)?;
            writer.finish()
        })
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_ASSET_BYTES {
        return Err("image asset is too large".into());
    }
    Ok(bytes)
}

/// Places the images of files; what cannot be read is told.
fn insert_image_files(app: &mut App, files: &[PathBuf]) {
    let mut images = Vec::new();
    let mut error = None;
    for file in files {
        match crate::app::read_image(file) {
            Ok(bytes) => images.push(bytes),
            Err(why) => error = error.or(Some(why)),
        }
    }
    let placed = app.insert_images(images);
    image_result(app, error.map_or(Ok(()), Err).and(placed));
}

/// Files that were dropped on the window in this frame.
pub fn take_dropped(app: &mut App, ctx: &egui::Context) {
    let files: Vec<PathBuf> = ctx.input(|i| {
        let files = i.raw.dropped_files.iter();
        files.map(|file| file.path().to_owned()).collect()
    });
    // A question waits for its answer first.
    if !files.is_empty() && !app.files.asking() && app.save_path.is_none() {
        app.open_dropped(files);
    }
}

/// Does what no question holds back any more.
pub fn run(app: &mut App, ctx: &egui::Context) {
    if !app.files.images.is_empty() && app.view_borders().is_some() {
        let images = std::mem::take(&mut app.files.images);
        insert_image_files(app, &images);
    }
    while let Some(next) = app.files.due.take() {
        match next {
            Next::New => new_document(app, ctx),
            Next::AskForFiles => match app.files.choose_files {
                Some(choose) => {
                    let current = app.source_path.clone();
                    if let Some(files) = choose(app.files.folder(), current.as_deref()) {
                        app.files.due = Some(Next::Open(files));
                    }
                }
                None => app.files.open_paths = Some(String::new()),
            },
            Next::Open(files) => open_files(app, ctx, &files),
            Next::NextInFolder => {
                if let Some(file) = app.next_in_folder() {
                    crate::app::open(app, ctx, &file);
                }
            }
            Next::Close => app.files.requests.push(Request::Close),
        }
    }
}

/// An empty document in this window (`fileNew`).
fn new_document(app: &mut App, ctx: &egui::Context) {
    if let Some(store) = &app.preferences {
        app.wb.set_preferences(store.load());
    }
    if let Err(error) = app.wb.new_document() {
        app.load_error = Some(error);
        return;
    }
    crate::app::show_document(app, ctx);
    app.decor = geo_app_core::app::Decor::for_document(&app.wb);
    app.set_input_draft(String::new());
    app.input_error = None;
    app.select_tool(crate::tools::Tool::Move);
    app.document_loaded(None);
}

fn open_files(app: &mut App, ctx: &egui::Context, files: &[PathBuf]) {
    for opening in app.openings(files) {
        match opening {
            Opening::Here(file) | Opening::Into(file) | Opening::Page(file) => {
                crate::app::open(app, ctx, &file);
            }
            Opening::Elsewhere(file) => {
                app.files.requests.push(Request::OpenInNewWindow(file));
            }
            Opening::Show(file) => app.files.requests.push(Request::Show(file)),
            Opening::Missing(file) => {
                let message = format!("Plik nie został znaleziony: {}", file.display());
                app.load_error = Some(message);
            }
        }
    }
}

/// Saves the document to its file, or asks for one.
pub fn save(app: &mut App) {
    if let Saving::To(path) = app.save() {
        replace(app, &path);
    }
}

/// The path of the Save As dialog was confirmed.
pub fn save_as(app: &mut App, path: PathBuf) {
    if path.exists() {
        app.files.overwrite = Some(path);
        return;
    }
    let result = crate::app::save_to(app, &path);
    saved(app, &path, result);
}

/// A native overwrite confirmation applies only to the exact chosen name.
/// If sanitizing or appending the extension changes it, ask about that file.
pub(crate) fn save_chosen(app: &mut App, chosen: &Path) {
    let path = app.destination(chosen);
    if path == chosen && path.is_file() {
        replace(app, &path);
        return;
    }
    save_as(app, path);
}

fn replace(app: &mut App, path: &Path) {
    let result = crate::app::saved_file_bytes(app, path)
        .and_then(|bytes| replace_file(path, &bytes).map_err(|error| error.to_string()));
    saved(app, path, result);
}

fn saved(app: &mut App, path: &Path, result: Result<(), String>) {
    app.save_error = None;
    app.save_path = None;
    match result {
        Ok(()) if geo_app_core::files::is_script(path) => script_saved(app, path),
        Ok(()) => app.document_saved(path),
        Err(error) => {
            app.cancel_save();
            app.save_error = Some(format!(
                "{} ({})\n{error}",
                text::label(Label::SaveFailed),
                path.display()
            ));
        }
    }
}

/// A script does not hold everything. When objects are missing in it, the
/// document keeps its file and its unsaved changes. When only the view and
/// the settings are, the first save says so and nothing that waited for it
/// goes on: the notice would be gone with the document.
fn script_saved(app: &mut App, path: &Path) {
    let missing = script_losses(app);
    if missing.is_empty() && app.files.wrote(path) {
        app.document_saved(path);
        return;
    }
    app.cancel_save();
    app.wb.notice = Some(if missing.is_empty() {
        app.document_saved(path);
        SCRIPT_LIMITS.to_owned()
    } else {
        format!(
            "Skrypt zapisano bez części dokumentu: {}. Cały dokument zapisz jako plik .ggb.",
            missing.join(", ")
        )
    });
}

pub(crate) const SCRIPT_LIMITS: &str = "Skrypt zawiera obiekty, ich wartości i wygląd. Widok, ustawienia dokumentu, ślad w arkuszu i tabelę CAS zapisuje tylko plik .ggb.";

/// What the script that was just written lacks of the objects.
fn script_losses(app: &App) -> Vec<String> {
    let mut missing = Vec::new();
    if !app.wb.cas_rows().is_empty() {
        missing.push("tabela CAS".to_owned());
    }
    if app.wb.file_import_losses() != (0, 0) {
        missing.push("obiekty, których nie odczytano z pliku".to_owned());
    }
    if app.wb.traces().next().is_some() {
        missing.push("ślad w arkuszu".to_owned());
    }
    let changed = app.script_changes.as_slice();
    if let Some(first) = changed.first() {
        let more = match changed.len() {
            1 => String::new(),
            n => format!(" i {} innych", n - 1),
        };
        missing.push(format!("wierny stan obiektu {first}{more}"));
    }
    missing
}

/// Replaces a file in one step: a failure leaves the old one as it was.
fn replace_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // A link stays a link.
    let path = path.canonicalize()?;
    let permissions = std::fs::metadata(&path)?.permissions();
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(".{}.partial", std::process::id()));
    let partial = path.with_file_name(name);
    let mut options = std::fs::OpenOptions::new();
    let mut file = options.write(true).create_new(true).open(&partial)?;
    let written = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| file.set_permissions(permissions))
        .and_then(|()| {
            drop(file);
            std::fs::rename(&partial, &path)
        });
    if written.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    written
}

/// The dialogs of the File menu, but for Save As.
pub fn dialogs(app: &mut App, ctx: &egui::Context) {
    save_question(app, ctx);
    overwrite_question(app, ctx);
    open_dialog(app, ctx);
    construction::dialogs(app, ctx);
    image_dialog(app, ctx);
    data_dialog(app, ctx);
    if app.files.due.is_some() {
        ctx.request_repaint();
    }
}

/// `AppD.saveCurrentFile`.
fn save_question(app: &mut App, ctx: &egui::Context) {
    if app.files.question().is_none() {
        return;
    }
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("save-question")).show(ctx, |ui| {
        ui.heading("Zamknij plik");
        ui.label("Czy chcesz zapisać zmiany?");
        ui.horizontal(|ui| {
            for (caption, choice) in [
                (text::label(Label::SaveFile), Answer::Save),
                ("Nie zapisuj", Answer::DontSave),
                (text::label(Label::Cancel), Answer::Cancel),
            ] {
                if ui.button(caption).clicked() {
                    answer = Some(choice);
                }
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(Answer::Cancel);
    }
    if let Some(Saving::To(path)) = answer.and_then(|answer| app.answer(answer)) {
        replace(app, &path);
    }
}

fn overwrite_question(app: &mut App, ctx: &egui::Context) {
    let Some(path) = app.files.overwrite.clone() else {
        return;
    };
    if let Some(replace_file) = confirm_overwrite(ctx, &path, "overwrite-question") {
        app.files.overwrite = None;
        if replace_file {
            replace(app, &path);
        }
    }
}

pub(crate) fn confirm_overwrite(
    ctx: &egui::Context,
    path: &Path,
    modal_id: &'static str,
) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique(modal_id)).show(ctx, |ui| {
        ui.heading("Pytanie");
        ui.label("Czy chcesz nadpisać ten plik?");
        let name = path.file_name().unwrap_or(path.as_os_str());
        ui.label(name.to_string_lossy());
        ui.horizontal(|ui| {
            for (caption, choice) in [
                ("Zastąp (Nadpisz)", true),
                ("Nie zastępuj (nie nadpisuj)", false),
            ] {
                if ui.button(caption).clicked() {
                    answer = Some(choice);
                }
            }
        });
    });
    answer.or_else(|| modal.should_close().then_some(false))
}

fn open_dialog(app: &mut App, ctx: &egui::Context) {
    if app.files.open_paths.is_none() {
        return;
    }
    let chosen = choose(Chooser::Open(
        app.files.folder(),
        app.source_path.as_deref(),
    ));
    let files = match chosen {
        Chosen::Files(files) => Some(files),
        Chosen::Cancelled => Some(Vec::new()),
        Chosen::NotAsked => {
            let paths = app.files.open_paths.as_mut().expect("pending chooser");
            paths_dialog(ctx, "open-files", "Otwórz", paths)
        }
    };
    if let Some(files) = files {
        app.files.open_paths = None;
        if !files.is_empty() {
            app.files.due = Some(Next::Open(files));
        }
    }
}

/// Asks for paths, each in a line of its own. The answer has no file when
/// the user cancels.
fn paths_dialog(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    paths: &mut String,
) -> Option<Vec<PathBuf>> {
    let modal = egui::Modal::new(egui::Id::unique(id)).show(ctx, |ui| {
        ui.heading(title);
        let caption = ui.label("Ścieżki do plików, każda w osobnym wierszu");
        let field = ui
            .add(
                egui::TextEdit::multiline(paths)
                    .char_limit(MAX_PATHS_CHARS)
                    .desired_rows(3)
                    .desired_width(420.0),
            )
            .labelled_by(caption.id);
        if !ui.memory(|memory| memory.focused().is_some()) {
            field.request_focus();
        }
        ui.horizontal(|ui| {
            let ready = !paths.trim().is_empty();
            let open = ui.add_enabled(ready, egui::Button::new("Otwórz")).clicked();
            (open, ui.button(text::label(Label::Cancel)).clicked())
        })
        .inner
    });
    let (open, cancel) = modal.inner;
    if open {
        let lines = paths.lines().map(str::trim).filter(|line| !line.is_empty());
        Some(lines.map(PathBuf::from).collect())
    } else {
        (cancel || modal.should_close()).then(Vec::new)
    }
}

fn image_dialog(app: &mut App, ctx: &egui::Context) {
    if app.files.image_path.is_some() {
        match choose(Chooser::Image(None)) {
            Chosen::NotAsked => {}
            Chosen::Cancelled => app.files.image_path = None,
            Chosen::Files(files) => {
                app.files.image_path = None;
                insert_image_files(app, &files);
            }
        }
    }
    let Some(path) = &mut app.files.image_path else {
        return;
    };
    let modal = egui::Modal::new(egui::Id::unique("insert-image")).show(ctx, |ui| {
        ui.heading("Wstaw obrazek");
        let caption = ui.label("Ścieżka do obrazu PNG, JPEG lub GIF");
        let field = ui
            .add(egui::TextEdit::singleline(path).desired_width(320.0))
            .labelled_by(caption.id);
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !enter && !ui.memory(|memory| memory.focused().is_some()) {
            field.request_focus();
        }
        ui.horizontal(|ui| {
            let ready = !path.trim().is_empty();
            let open = ui.add_enabled(ready, egui::Button::new("Wstaw")).clicked();
            let cancel = ui.button(text::label(Label::Cancel)).clicked();
            (ready && (open || enter), cancel)
        })
        .inner
    });
    let (open, cancel) = modal.inner;
    if open {
        let file = PathBuf::from(path.trim());
        app.files.image_path = None;
        insert_image_files(app, &[file]);
    } else if cancel || modal.should_close() {
        app.files.image_path = None;
    }
}

/// The dialog that asks for a table of the spreadsheet (`getDataFile`,
/// `SpreadsheetContextMenuD.cmdImportDataFile`).
fn data_dialog(app: &mut App, ctx: &egui::Context) {
    if app.files.data_path.is_some() {
        match choose(Chooser::Data(app.files.folder())) {
            Chosen::NotAsked => {}
            Chosen::Cancelled => app.files.data_path = None,
            Chosen::Files(files) => {
                app.files.data_path = None;
                if let Some(file) = files.first() {
                    app.import_spreadsheet_file(file);
                }
            }
        }
    }
    let Some(path) = &mut app.files.data_path else {
        return;
    };
    let modal = egui::Modal::new(egui::Id::unique("import-data")).show(ctx, |ui| {
        ui.heading("Importuj plik danych");
        let caption = ui.label("Ścieżka do pliku TXT, CSV lub DAT");
        let field = ui
            .add(egui::TextEdit::singleline(path).desired_width(320.0))
            .labelled_by(caption.id);
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !enter && !ui.memory(|memory| memory.focused().is_some()) {
            field.request_focus();
        }
        ui.horizontal(|ui| {
            let ready = !path.trim().is_empty();
            let open = ui.add_enabled(ready, egui::Button::new("Otwórz")).clicked();
            let cancel = ui.button(text::label(Label::Cancel)).clicked();
            (ready && (open || enter), cancel)
        })
        .inner
    });
    let (open, cancel) = modal.inner;
    if open {
        let file = PathBuf::from(path.trim());
        app.files.data_path = None;
        app.import_spreadsheet_file(&file);
    } else if cancel || modal.should_close() {
        app.files.data_path = None;
    }
}

/// The system clipboard of the tests.
#[cfg(test)]
pub(crate) mod test_clipboard {
    use eframe::egui::ColorImage;
    use std::cell::RefCell;

    thread_local! {
        static IMAGE: RefCell<Option<ColorImage>> = const { RefCell::new(None) };
    }

    pub(crate) fn set(image: Option<ColorImage>) {
        IMAGE.with(|i| *i.borrow_mut() = image);
    }

    pub(super) fn image() -> Option<ColorImage> {
        IMAGE.with(|i| i.borrow().clone())
    }
}
