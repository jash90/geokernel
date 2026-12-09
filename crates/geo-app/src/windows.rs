// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/app/GeoGebraFrame.java (instances, createNewWindow, setVisible)
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/GuiManagerD.java (exitAll)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The windows of the program. Every window has a document, a state and
//! egui data of its own; they share the copied objects and the list of
//! recent files. The first one is the root viewport of eframe, the others
//! are deferred viewports, each drawn on its own.

use crate::app::{self, App};
use eframe::egui::util::IdTypeMap;
use eframe::egui::{self, Vec2, ViewportBuilder, ViewportCommand, ViewportId};
use geo_app_core::files::{same_file, ChooseFiles, Next, Request};
use geo_app_core::metrics::Metrics;
use geo_app_core::preferences::Store;
use geo_app_core::recent::Recent;
use geo_app_core::workbench::clipboard::Clipboard;
use geo_app_core::workbench::Workbench;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const TITLE: &str = "geokernel";
pub const SIZE: Vec2 = Vec2::new(1400.0, 900.0);

/// How far a new window is from the one it was opened in.
const STEP: f32 = 20.0;

/// One window.
struct Document {
    viewport: ViewportId,
    app: App,
    /// What the widgets of the window keep in egui.
    data: IdTypeMap,
    /// How the window was opened; without a place until it is shown.
    builder: Option<ViewportBuilder>,
    /// The title the window shows.
    title: String,
}

/// What the windows share.
struct Shared {
    /// The first one is in the root viewport.
    documents: Vec<Document>,
    opened: u64,
    clipboard: Option<Clipboard>,
    recent: Recent,
    preferences: Option<Store>,
    metrics: Metrics,
    /// The file chooser every window asks with.
    choose_files: Option<ChooseFiles>,
    /// The last window was closed.
    exiting: bool,
    /// The program was asked to quit (macOS: the Quit item of the
    /// application menu); served as Close All.
    quit: Arc<AtomicBool>,
}

/// The windows, as eframe runs them.
#[derive(Clone)]
pub(crate) struct Windows(Arc<Mutex<Shared>>);

impl Windows {
    pub fn new(app: App, metrics: Metrics) -> Windows {
        let choose_files = app.files.choose_files;
        Windows(Arc::new(Mutex::new(Shared {
            documents: vec![Document {
                viewport: ViewportId::ROOT,
                app,
                data: IdTypeMap::default(),
                builder: None,
                title: TITLE.to_owned(),
            }],
            opened: 0,
            clipboard: None,
            recent: Recent::default(),
            preferences: None,
            metrics,
            choose_files,
            exiting: false,
            quit: Arc::default(),
        })))
    }

    /// Set to ask the windows to quit: they close as Close All does. Only
    /// the macOS application menu sends such requests.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn quit_requests(&self) -> Arc<AtomicBool> {
        self.lock().quit.clone()
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The document of the first window, before it is drawn. It holds what
    /// the windows share meanwhile, so a file it opens joins the recent list.
    pub fn with_first<R>(&self, change: impl FnOnce(&mut App) -> R) -> R {
        let mut shared = self.lock();
        shared.lend(0);
        let result = change(&mut shared.documents[0].app);
        shared.take_back(0);
        result
    }

    /// Where the preferences and the list of recent files are kept.
    pub fn set_preferences(&self, store: Option<Store>) {
        let mut shared = self.lock();
        if let Some(store) = &store {
            shared.recent = Recent::load(store);
        }
        shared.preferences.clone_from(&store);
        shared.documents[0].app.preferences = store;
    }

    /// Opens another window with a file, at the start of the program.
    pub fn open(&self, file: &Path) {
        self.lock().open(Some(file), None);
    }

    /// Draws the root viewport and says which other ones there are.
    pub fn show(&self, ui: &mut egui::Ui) {
        self.draw(ViewportId::ROOT, ui);
        let others: Vec<_> = self.lock().documents[1..]
            .iter_mut()
            .zip(1..)
            .map(|(document, nth)| {
                let builder = document
                    .builder
                    .get_or_insert_with(|| beside(ui.ctx(), nth));
                (document.viewport, builder.clone())
            })
            .collect();
        for (viewport, builder) in others {
            let windows = self.clone();
            ui.ctx()
                .show_viewport_deferred(viewport, builder, move |ui, _| windows.draw(viewport, ui));
        }
    }

    /// Draws one window and does what it asked of the others.
    fn draw(&self, viewport: ViewportId, ui: &mut egui::Ui) {
        let mut shared = self.lock();
        let ctx = ui.ctx().clone();
        let Some(at) = shared.documents.iter().position(|d| d.viewport == viewport) else {
            return;
        };
        shared.lend(at);
        let exiting = shared.exiting;
        let document = &mut shared.documents[at];
        let data = &mut document.data;
        ctx.data_mut(|shown| std::mem::swap(shown, data));
        let app = &mut document.app;
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing && !exiting {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !app.files.asking() && app.save_path.is_none() {
                app.ask_to_save(Next::Close);
            }
        }
        app::show(app, ui);
        crate::files::run(app, &ctx);
        let data = &mut document.data;
        ctx.data_mut(|shown| std::mem::swap(shown, data));
        shared.take_back(at);
        shared.serve(at, &ctx);
        if viewport == ViewportId::ROOT && shared.quit.swap(false, Ordering::Relaxed) {
            shared.close_all(&ctx);
        }
        shared.update_titles(&ctx);
    }
}

impl Shared {
    /// Gives the window what the windows share, while it is drawn.
    fn lend(&mut self, at: usize) {
        let open = || {
            self.documents
                .iter()
                .filter_map(|d| d.app.source_path.as_ref())
        };
        let same = open().eq(&self.documents[at].app.files.open_files);
        let open_files = (!same).then(|| open().cloned().collect());
        let others = self.documents.len() - 1;
        let app = &mut self.documents[at].app;
        if let Some(open_files) = open_files {
            app.files.open_files = open_files;
        }
        app.files.other_windows = others;
        app.files.number = at + 1;
        app.clipboard = self.clipboard.take();
        app.files.recent = std::mem::take(&mut self.recent);
    }

    fn take_back(&mut self, at: usize) {
        let app = &mut self.documents[at].app;
        self.clipboard = app.clipboard.take();
        self.recent = std::mem::take(&mut app.files.recent);
    }

    fn serve(&mut self, at: usize, ctx: &egui::Context) {
        let asking = self.documents[at].viewport;
        for request in std::mem::take(&mut self.documents[at].app.files.requests) {
            match request {
                Request::NewWindow => {
                    self.open(None, Some(beside(ctx, 1)));
                    ctx.request_repaint_of(ViewportId::ROOT);
                }
                Request::OpenInNewWindow(file) => {
                    self.open(Some(&file), Some(beside(ctx, 1)));
                    ctx.request_repaint_of(ViewportId::ROOT);
                }
                Request::Show(file) => self.bring_to_front(&file, ctx),
                Request::Close => self.close(asking, ctx),
                Request::CloseAll => self.close_all(ctx),
            }
        }
    }

    /// Opens a window (`createNewWindow`).
    fn open(&mut self, file: Option<&Path>, builder: Option<ViewportBuilder>) {
        let mut wb = Workbench::default();
        if let Some(store) = &self.preferences {
            wb.set_preferences(store.load());
            wb.take_preferred_options();
        }
        let table = file.is_some_and(geo_app_core::spreadsheet::is_table_file);
        let result = match file {
            Some(file) if !table => crate::cli::load_into(&mut wb, file),
            _ => Ok(()),
        };
        let loaded = result.is_ok();
        let mut app = App::new(wb, result.err());
        app.set_metrics(self.metrics);
        app.files.choose_files = self.choose_files;
        app.preferences.clone_from(&self.preferences);
        app.files.recent = std::mem::take(&mut self.recent);
        match file {
            Some(file) if table => app.import_spreadsheet_file(file),
            Some(file) if loaded => app.document_loaded(Some(file)),
            _ => {}
        }
        self.recent = std::mem::take(&mut app.files.recent);
        self.opened += 1;
        self.documents.push(Document {
            viewport: ViewportId::from_hash_of(("document", self.opened)),
            app,
            data: IdTypeMap::default(),
            builder,
            title: TITLE.to_owned(),
        });
    }

    fn bring_to_front(&self, file: &Path, ctx: &egui::Context) {
        let has_file = |d: &&Document| {
            let path = d.app.source_path.as_ref();
            path.is_some_and(|path| same_file(path, file))
        };
        if let Some(document) = self.documents.iter().find(has_file) {
            ctx.send_viewport_cmd_to(document.viewport, ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(document.viewport, ViewportCommand::Focus);
        }
    }

    /// Closes the window: the last one ends the program.
    fn close(&mut self, viewport: ViewportId, ctx: &egui::Context) {
        let Some(at) = self.documents.iter().position(|d| d.viewport == viewport) else {
            return;
        };
        if self.documents.len() == 1 {
            self.exiting = true;
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
            return;
        }
        self.documents.remove(at);
        if at == 0 {
            self.move_to_root(ctx);
        }
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    /// eframe ends with its root viewport, so the next window takes its
    /// place when the one there is closed.
    fn move_to_root(&mut self, ctx: &egui::Context) {
        let document = &mut self.documents[0];
        let left = std::mem::replace(&mut document.viewport, ViewportId::ROOT);
        let (place, size) = ctx.input(|i| {
            let info = i.raw.viewports.get(&left);
            let info = info.cloned().unwrap_or_default();
            (
                info.outer_rect.map(|rect| rect.min),
                info.inner_rect.map(|rect| rect.size()),
            )
        });
        let send = |command| ctx.send_viewport_cmd_to(ViewportId::ROOT, command);
        if let Some(size) = size {
            send(ViewportCommand::InnerSize(size));
        }
        if let Some(place) = place {
            send(ViewportCommand::OuterPosition(place));
        }
        send(ViewportCommand::Minimized(false));
        send(ViewportCommand::Focus);
        // The root shows the title of the closed window.
        document.title.clear();
    }

    /// Closes the windows without unsaved changes; the others ask.
    fn close_all(&mut self, ctx: &egui::Context) {
        let mut closed = Vec::new();
        for document in &mut self.documents {
            let files = &document.app.files;
            if files.asking() || document.app.save_path.is_some() {
                continue;
            }
            document.app.ask_to_save(Next::Close);
            if document.app.files.due.take().is_some() {
                closed.push(document.viewport);
            } else {
                ctx.send_viewport_cmd_to(document.viewport, ViewportCommand::Minimized(false));
                ctx.request_repaint_of(document.viewport);
            }
        }
        // The last ones first: a window that moves to the root is not there.
        for viewport in closed.into_iter().rev() {
            self.close(viewport, ctx);
        }
    }

    fn update_titles(&mut self, ctx: &egui::Context) {
        let others = self.documents.len() - 1;
        for (at, document) in self.documents.iter_mut().enumerate() {
            document.app.files.other_windows = others;
            document.app.files.number = at + 1;
            let title = document.app.title();
            if title != document.title {
                document.title.clone_from(&title);
                ctx.send_viewport_cmd_to(document.viewport, ViewportCommand::Title(title));
            }
        }
    }
}

/// A window of the size of the present one, `steps` off it.
fn beside(ctx: &egui::Context, steps: u16) -> ViewportBuilder {
    let (place, size) = ctx.input(|i| {
        let info = i.viewport();
        (
            info.outer_rect.map(|rect| rect.min),
            info.inner_rect.map_or(SIZE, |rect| rect.size()),
        )
    });
    let builder = ViewportBuilder::default()
        .with_title(TITLE)
        .with_inner_size(size);
    match place {
        Some(place) => builder.with_position(place + Vec2::splat(STEP * f32::from(steps))),
        None => builder,
    }
}

#[cfg(test)]
mod tests;
