//! `geokernel-app`: the desktop shell of the geokernel window. It reads the
//! command line and the file, and opens the window from the `geo_app`
//! library.

use eframe::egui;
use geo_app::{cli, Metrics, Window, Workbench};
use geo_app_core::preferences::Store;

const SCRIPT: &str = include_str!("../../../examples/triangle.geo");

fn print_version() {
    let version = option_env!("GEOKERNEL_RELEASE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
    let variant = if geo_giac::enabled() {
        "GPL-3.0-or-later with Giac"
    } else {
        "EUPL-1.2"
    };
    let library = match geo_giac::backend() {
        geo_giac::Backend::Giac => "loaded",
        geo_giac::Backend::Failed => "failed to load",
        geo_giac::Backend::KernelOnly if geo_giac::enabled() => "missing",
        geo_giac::Backend::KernelOnly => "disabled",
    };
    println!("geokernel {version} | {variant} | Giac {library}");
}

fn main() -> eframe::Result {
    geo_app::local_time::install();
    let command = match cli::parse_args(std::env::args_os().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}\n{}", cli::USAGE);
            std::process::exit(2);
        }
    };
    let (script, more, touch, preferences) = match command {
        cli::Command::Run {
            script,
            more,
            touch,
            preferences,
        } => (script, more, touch, preferences.map(Store::new)),
        cli::Command::ExportAnimation { script, export } => {
            let mut wb = Workbench::default();
            let result = cli::load_into(&mut wb, &script)
                .and_then(|()| geo_app::gif_export::export(wb, &export));
            if let Err(error) = result {
                eprintln!("{error}");
                std::process::exit(1);
            }
            return Ok(());
        }
        cli::Command::Help => {
            println!("{}", cli::USAGE);
            return Ok(());
        }
        cli::Command::Version => {
            print_version();
            return Ok(());
        }
    };
    let (wb, load_error, source_path) = match script {
        // the window imports it
        Some(path) if geo_app_core::spreadsheet::is_table_file(&path) => {
            (Workbench::default(), None, Some(path))
        }
        Some(path) => {
            let mut wb = Workbench::default();
            if let Some(store) = &preferences {
                wb.set_preferences(store.load());
            }
            let result = cli::load_into(&mut wb, &path);
            let source_path = result.is_ok().then_some(path);
            (wb, result.err(), source_path)
        }
        None => match Workbench::from_script(SCRIPT) {
            Ok(mut wb) => {
                if let Some(store) = &preferences {
                    wb.set_preferences(store.load());
                    wb.take_preferred_options();
                }
                (wb, None, None)
            }
            Err(e) => {
                eprintln!("cannot load the built-in script: {e}");
                std::process::exit(1);
            }
        },
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(geo_app::TITLE)
            .with_inner_size(geo_app::SIZE),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "geokernel",
        options,
        Box::new(move |cc| {
            let metrics = if touch {
                Metrics::touch()
            } else {
                Metrics::desktop()
            };
            Ok(Box::new(
                Window::new(cc, wb, load_error, metrics)
                    .with_preferences(preferences)
                    .with_source_path(source_path)
                    .with_windows(&more),
            ))
        }),
    )
}
