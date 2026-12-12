//! The geokernel window as a library: the desktop binary (`main.rs`) and a
//! later Android shell both create a [`Window`] and hand it to eframe.
//!
//! Logic lives in the `geo-app-core` crate (`view`, `interact`, `hit`,
//! `tools`, `workbench`, `scriptlog`, `undo`, `ticks`, `labels`, `describe`,
//! ...); the modules here (`app`, `canvas`, `algebra`, `toolbar`, `keyboard`,
//! `grid`, `draw`, `icons`) only turn it into egui calls.

mod algebra;
mod app;
mod canvas;
mod cas;
pub mod chooser;
pub mod cli;
mod completion;
mod context_menu;
mod curves;
mod custom_icons;
mod draw;
mod drop_down;
mod files;
mod floating;
mod geom;
mod gif;
pub mod gif_export;
mod grid;
mod icons;
mod input_help;
mod keyboard;
mod latex;
pub mod local_time;
#[cfg(target_os = "macos")]
mod mac_quit;
mod move_keys;
#[cfg(any(windows, test))]
mod office_equations;
mod options;
mod picture_export;
mod play_button;
mod properties;
mod protocol;
mod raster;
mod script_editor;
mod shortcuts;
mod spreadsheet;
mod theme;
mod thumbnail;
mod tips;
mod tool_dialog;
mod tool_icons;
mod toolbar;
mod trace;
mod vector_picture;
mod views;
mod window;
mod windows;

#[cfg(test)]
mod animation_tests;
#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod cull_tests;
#[cfg(test)]
mod curve_cache_tests;
#[cfg(test)]
mod curve_tests;
#[cfg(test)]
mod fill_tests;
#[cfg(test)]
mod frame_counts;
#[cfg(test)]
mod list_tests;
// The window driven without a window, shared by the window tests, the frame
// benchmark and the `geokernel-mcp` server. Compiled for tests and with the
// `headless` feature. Cargo unifies features over one build invocation, so a
// workspace build that includes `geo-mcp` compiles it into this crate too;
// `cargo build -p geo-app` alone does not. Either way the desktop window
// never calls it: it does no work at run time.
#[cfg(any(test, feature = "headless"))]
pub mod headless;
#[cfg(test)]
mod move_key_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod save_bytes_tests;
#[cfg(test)]
mod trace_tests;
#[cfg(test)]
mod ui_bench;
#[cfg(test)]
mod ui_tests;

pub use app::App;
use eframe::egui;
pub use geo_app_core::metrics::Metrics;
pub use geo_app_core::workbench::Workbench;
use geo_app_core::{
    arc, describe, gesture, highlight, hit, interact, labelpos, layout, shape, style, ticks, tools,
    view, workbench,
};
pub use windows::{SIZE, TITLE};

/// The windows around the application states (the state type lives in the
/// core crate, so the eframe trait needs a local type).
pub struct Window(windows::Windows);

impl Window {
    /// The window for `wb` with the input profile `metrics`, set up in the
    /// egui context of `cc`: the theme, and egui's own click rules (buttons,
    /// rows) following the profile (the desktop profile holds egui's
    /// defaults). `load_error` is shown until dismissed.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        wb: Workbench,
        load_error: Option<String>,
        metrics: Metrics,
    ) -> Window {
        configure(&cc.egui_ctx, &metrics);
        let mut app = App::new(wb, load_error);
        app.wb.set_tool_picture_renderer(tool_icons::picture, false);
        app.set_metrics(metrics);
        #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
        {
            // Without a chooser of the system the dialog of paths asks.
            if chooser::available() {
                app.files.choose_files = Some(chooser::choose_files);
            }
        }
        let windows = windows::Windows::new(app, metrics, root_can_hide(cc));
        #[cfg(target_os = "macos")]
        mac_quit::install(&cc.egui_ctx, windows.quit_requests());
        Window(windows)
    }

    /// Sets where the preferences are kept.
    pub fn with_preferences(self, store: Option<geo_app_core::preferences::Store>) -> Self {
        self.0.set_preferences(store);
        self
    }

    /// Sets the file of the document, which seeds the Save As dialog.
    pub fn with_source_path(self, path: Option<std::path::PathBuf>) -> Self {
        self.0
            .with_first(|app| app.document_loaded(path.as_deref()));
        self
    }

    /// Import the startup table without making it a save destination.
    pub fn with_initial_file(self, path: Option<std::path::PathBuf>, table: bool) -> Self {
        if let Some(file) = path.as_deref().filter(|_| table) {
            self.0.with_first(|app| app.import_spreadsheet_file(file));
            self
        } else {
            self.with_source_path(path)
        }
    }

    /// Opens more windows, one for each file.
    pub fn with_windows(self, files: &[std::path::PathBuf]) -> Self {
        for file in files {
            self.0.open(file);
        }
        self
    }
}

fn root_can_hide(_cc: &eframe::CreationContext<'_>) -> bool {
    #[cfg(target_os = "linux")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if _cc
            .window_handle()
            .is_ok_and(|handle| matches!(handle.as_raw(), RawWindowHandle::Wayland(_)))
        {
            return false;
        }
    }
    true
}

/// Sets up the egui context of a window with the input profile `metrics`:
/// the theme, and egui's own click rules (buttons, rows) following the
/// profile (the desktop profile holds egui's defaults).
fn configure(ctx: &egui::Context, metrics: &Metrics) {
    theme::apply(ctx);
    ctx.options_mut(|o| {
        o.input_options.max_click_dist = metrics.widget_click_dist;
        o.input_options.max_click_duration = metrics.widget_click_time;
    });
}

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.0.logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.show(ui);
    }
}
