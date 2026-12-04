//! The File menu of the window: its rows, its dialogs, and reading and
//! writing the files (`geo_app_core::files` decides what happens).

use crate::app::App;
use eframe::egui;
use geo_app_core::files::{Answer, Next, Opening, Request, Saving};
use geo_app_core::shortcuts::{Action, Chord, Key};
use geo_app_core::text::{self, Label};
use std::io::Write;
use std::path::{Path, PathBuf};

/// How many frames the answer of the clipboard may take.
const CLIPBOARD_FRAMES: u8 = 3;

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
        app.save_path = Some(crate::app::default_save_path(app.source_path.as_deref()));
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
    ui.menu_button("Wstaw Obrazek z", |ui| {
        if ui.button(text::label(Label::File)).clicked() {
            app.files.image_path = Some(String::new());
            ui.close();
        }
        if ui.button("Schowek").clicked() {
            app.files.clipboard_image = Some(CLIPBOARD_FRAMES);
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ui.ctx().request_repaint();
            ui.close();
        }
    });
}

/// The system clipboard answers a request with an event of a next frame.
fn take_clipboard_image(app: &mut App, ctx: &egui::Context) {
    let Some(frames) = app.files.clipboard_image else {
        return;
    };
    let mut answer = None;
    ctx.input_mut(|input| {
        input.events.retain(|event| match event {
            egui::Event::PasteImage(image) => {
                answer = Some(Some(image.clone()));
                false
            }
            egui::Event::Paste(_) => {
                answer.get_or_insert(None);
                false
            }
            _ => true,
        });
    });
    match answer {
        Some(Some(image)) => paste_image(app, &image),
        None if frames > 0 => {
            app.files.clipboard_image = Some(frames - 1);
            ctx.request_repaint();
            return;
        }
        Some(None) | None => app.load_error = Some("W schowku nie ma obrazu.".into()),
    }
    app.files.clipboard_image = None;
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
    take_clipboard_image(app, ctx);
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
    if let Err(error) = app.wb.load_script("") {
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
            Opening::Here(file) | Opening::Into(file) => crate::app::open(app, ctx, &file),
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

fn replace(app: &mut App, path: &Path) {
    let result = crate::app::file_bytes(app)
        .and_then(|bytes| replace_file(path, &bytes).map_err(|error| error.to_string()));
    saved(app, path, result);
}

fn saved(app: &mut App, path: &Path, result: Result<(), String>) {
    app.save_error = None;
    app.save_path = None;
    match result {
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
    image_dialog(app, ctx);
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
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("overwrite-question")).show(ctx, |ui| {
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
    match answer {
        Some(true) => {
            app.files.overwrite = None;
            replace(app, &path);
        }
        // The Save As dialog is there again.
        Some(false) => app.files.overwrite = None,
        None if modal.should_close() => app.files.overwrite = None,
        None => {}
    }
}

fn open_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(paths) = &mut app.files.open_paths else {
        return;
    };
    let modal = egui::Modal::new(egui::Id::unique("open-files")).show(ctx, |ui| {
        ui.heading("Otwórz");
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
        let files = lines.map(PathBuf::from).collect();
        app.files.open_paths = None;
        app.files.due = Some(Next::Open(files));
    } else if cancel || modal.should_close() {
        app.files.open_paths = None;
    }
}

fn image_dialog(app: &mut App, ctx: &egui::Context) {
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
