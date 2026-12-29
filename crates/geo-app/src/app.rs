//! The window layout: toolbar, algebra view, graphics view and the on-screen
//! keyboard, the keyboard shortcuts and the number dialog. The state lives in
//! `geo_app_core::app`.

use crate::algebra;
use crate::geom::{ToCore, ToEgui};
use crate::keyboard;
use crate::layout::{Frame, Regions};
use crate::theme;
use crate::toolbar;
use eframe::egui::{self, Rect, Stroke, Ui, UiBuilder};
pub use geo_app_core::app::{parse_number, App, ViewRequest};
use geo_app_core::text::{self, Label};
use geo_app_core::workbench::FileView;
use std::io::Write;
use std::path::Path;

/// Opens a script or construction file into the window.
pub(crate) fn open(app: &mut App, ctx: &egui::Context, path: &Path) {
    if crate::cli::opens_as_table(path) {
        app.import_spreadsheet_file(path);
        return;
    }
    if geo_app_core::files::is_web_page(path) {
        open_page(app, ctx, path);
        return;
    }
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ggt"))
    {
        app.load_error = crate::tool_dialog::open_tools(app, path).err();
        return;
    }
    match crate::cli::load_into(&mut app.wb, path) {
        Ok(()) => {
            show_document(app, ctx);
            app.document_loaded(Some(path));
        }
        Err(e) => {
            app.document_not_loaded();
            app.load_error = Some(e);
        }
    }
}

/// Only a successful page import detaches the previous save destination.
fn open_page(app: &mut App, ctx: &egui::Context, path: &Path) {
    match crate::cli::load_page(&mut app.wb, path) {
        Ok(true) => {
            show_document(app, ctx);
            app.web_page_loaded();
        }
        Ok(false) => {}
        Err(e) => app.load_error = Some(e),
    }
}

/// The window turns to the document that was just loaded.
pub(crate) fn show_document(app: &mut App, ctx: &egui::Context) {
    app.load_error = None;
    app.properties = None;
    app.options = None;
    app.property_selection.clear();
    if !app.wb.ignores_layout() {
        if let Some(size) = app.wb.document_window_size() {
            let size = egui::Vec2::from(size);
            let size = ctx.input(|i| {
                i.viewport().monitor_size.map_or(size, |monitor| {
                    if size.x > monitor.x || size.y > monitor.y {
                        monitor
                    } else {
                        size
                    }
                })
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        app.show_cas = app.wb.cas_visible_on_open();
        app.show_spreadsheet = app
            .wb
            .spreadsheet_view()
            .and_then(|view| view.visible)
            .unwrap_or(false);
    }
    app.save_error = None;
    app.cancel_cas_edit();
    app.protocol = Default::default();
    app.sync_spreadsheet_document();
    app.input_box_edit = None;
    app.inspector = None;
    app.input_box_rects.clear();
    ctx.memory_mut(|memory| {
        if let Some(id) = memory.focused() {
            memory.surrender_focus(id);
        }
    });
    app.reset_views();
    if app.wb.file_view().is_some() {
        app.decor = geo_app_core::app::Decor::for_document(&app.wb);
    }
    app.drag = None;
    // The tool's picks belonged to the other document.
    app.reset_tool();
    app.view_request = Some(ViewRequest::Initial);
}

pub(crate) fn file_notices(app: &mut App, ui: &mut Ui) {
    script_consent(app, ui);
    for (notice, prefix) in [
        (&mut app.save_error, None),
        (&mut app.load_error, Some(Label::OpenFailed)),
    ] {
        if let Some(message) = notice.as_deref() {
            let close = ui
                .horizontal_wrapped(|ui| {
                    let display = prefix.map_or(std::borrow::Cow::Borrowed(message), |prefix| {
                        format!("{}: {message}", text::label(prefix)).into()
                    });
                    ui.colored_label(theme::ERROR, display);
                    ui.small_button(text::label(Label::Close)).clicked()
                })
                .inner;
            if close {
                *notice = None;
            }
        }
    }
}

/// Whether the user still has to say if the scripts of the document may run.
pub(crate) fn asks_for_scripts(app: &App) -> bool {
    app.wb.has_scripts() && !app.wb.script_consent().decided()
}

/// Asks whether the scripts of the file may run. They stay data until the
/// user allows them for this document (`Workbench::set_scripts_allowed`).
fn script_consent(app: &mut App, ui: &mut Ui) {
    if !asks_for_scripts(app) {
        return;
    }
    let mut answer = None;
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(theme::TEXT, text::label(Label::ScriptsConsent));
        if ui.small_button(text::label(Label::ScriptsRun)).clicked() {
            answer = Some(true);
        }
        if ui
            .small_button(text::label(Label::ScriptsDontRun))
            .clicked()
        {
            answer = Some(false);
        }
    });
    if let Some(allowed) = answer {
        app.wb.set_scripts_allowed(allowed);
    }
}

fn shortcuts(app: &mut App, ctx: &egui::Context) {
    if crate::completion::escape(ctx) {
        return;
    }
    // While a text field has focus these keys belong to it: Cmd+Z undoes
    // the text, Escape leaves the field.
    // egui drops the focus itself when Escape arrives, so the field
    // counts as focused if it was a frame ago.
    // The formula bar of the spreadsheet stands for the grid until its
    // text is edited; the general shortcuts work there as in a `JTable`.
    let grid = app.spreadsheet_grid_focus && app.show_spreadsheet && !app.spreadsheet_text_active();
    let typing = ctx.egui_wants_keyboard_input()
        && !grid
        && !ctx.memory(|memory| {
            memory.has_focus(crate::properties::canvas_id())
                || memory.has_focus(crate::protocol::table_id())
        });
    let was_typing = std::mem::replace(&mut app.was_typing, typing);
    let typing = typing || was_typing;
    // egui ends any drag on Escape, whoever takes the key afterwards.
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.input_box_edit = None;
        app.open_drop_down = None;
        if !(app.drags_object() || app.holds_object()) {
            app.gesture.stop();
        }
        app.cancel_spreadsheet_range_extension();
        app.cancel_spreadsheet_function();
    }
    if app.protocol.menu_open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return;
    }
    if app.tool.asking().is_some()
        || app.tool.control_request().is_some()
        || app.image_request.is_some()
        || app.animation_export.is_some()
        || app.tool_dialog.is_some()
        || app.save_path.is_some()
        || app.files.asking()
    {
        return;
    }
    if typing {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            app.cancel_cas_edit();
            app.cancel_spreadsheet_edit();
            app.protocol.caption = None;
            app.set_input_draft(String::new());
            app.input_error = None;
            app.keyboard.open = false;
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    } else {
        crate::move_keys::handle(app, ctx);
        crate::shortcuts::run(app, ctx);
    }
}

/// Runs `f` in a child ui that covers exactly `rect`.
pub(crate) fn region(
    app: &mut App,
    ui: &mut Ui,
    rect: Rect,
    salt: &str,
    f: impl FnOnce(&mut App, &mut Ui),
) {
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(salt)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    f(app, &mut child);
}

/// Lays out the whole window into `ui`.
pub fn show(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    app.wb.set_tool_picture_renderer(
        crate::tool_icons::picture,
        ctx.native_pixels_per_point().unwrap_or(1.0) > 1.0,
    );
    crate::files::take_dropped(app, &ctx);
    crate::files::run(app, &ctx);
    let size = ui.max_rect().size();
    app.wb
        .set_window_size([size.x.round() as u32, size.y.round() as u32]);
    app.sync_spreadsheet_document();
    let algebra = app.shows_panel(geo_app_core::dock::ALGEBRA);
    app.wb.set_algebra_shown(algebra);
    let _format = geo_app_core::describe::in_format(app.wb.number_format());
    if !app.modal() && !crate::input_help::is_open(&ctx) {
        shortcuts(app, &ctx);
    }
    // A press in the graphics view puts the keyboard away.
    let pressed_at = ctx.input(|i| {
        i.pointer
            .primary_pressed()
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    if pressed_at.is_some_and(|p| app.regions.graphics.egui().contains(p)) {
        app.keyboard.open = false;
    }
    crate::protocol::play(app, &ctx);
    let gui_font = crate::options::gui_font_size(app);
    theme::follow_font_size(&ctx, gui_font);
    app.gui_font = gui_font.unwrap_or(geo_app_core::metrics::GUI_FONT);
    let frame = Frame::new(&app.wb.bars(), app.input_error.is_some());
    let window = ui.max_rect().core();
    let mut metrics = app.tool_metrics();
    // The saved size of the spreadsheet view sizes its panel when the
    // window has no perspective of its own (`SpreadsheetViewD.setPreferredSize`).
    if app.show_spreadsheet && app.wb.arranged().is_none() {
        let size = app
            .wb
            .spreadsheet_view()
            .map(|view| view.size())
            .unwrap_or([None; 2]);
        if let Some(width) = size[0] {
            metrics.algebra_width = f32::from(width).max(crate::layout::SPLITTER);
        }
        if let Some(height) = size[1] {
            metrics.algebra_height = f32::from(height).max(crate::layout::SPLITTER);
        }
    }
    if let Some(height) = keyboard::preferred_size(app, geo_app_core::options::Opt::KeyboardHeight)
    {
        metrics.keyboard_height = height;
    }
    let mut regions = Regions::framed(window, app.keyboard.open, &metrics, &frame);
    if let Some((rect, width)) = regions.keyboard.as_mut().zip(keyboard::preferred_size(
        app,
        geo_app_core::options::Opt::KeyboardWidth,
    )) {
        let gutter = (rect.width() - width).max(0.0) / 2.0;
        rect.min.x += gutter;
        rect.max.x -= gutter;
    }
    let panels = crate::views::arrange(app, ui, &mut regions);
    let navigation = (panels.is_none() && app.navigation_bar()).then(|| {
        let mut bar = regions.graphics.egui();
        bar.min.y = bar.max.y - crate::protocol::BAR_HEIGHT.min(bar.height());
        regions.graphics.max.y = bar.min.y;
        bar
    });
    app.regions = regions;
    let splitter = regions.splitter.egui();
    let painter = ui.painter().clone();
    // The root ui of a real window has no fill of its own.
    painter.rect_filled(ui.max_rect(), 0.0, theme::WHITE);
    if panels.is_some() {
        // the panels have bars of their own
    } else if regions.portrait {
        painter.rect_filled(splitter, 0.0, theme::TOOLBAR_BG);
        for y in [splitter.top() + 0.5, splitter.bottom() - 0.5] {
            painter.hline(splitter.x_range(), y, Stroke::new(1.0, theme::BORDER));
        }
    } else {
        painter.rect_filled(splitter, 0.0, theme::TOOLBAR_BG);
        for x in [splitter.left() + 0.5, splitter.right() - 0.5] {
            painter.vline(x, splitter.y_range(), Stroke::new(1.0, theme::BORDER));
        }
    }
    if let Some(places) = &panels {
        crate::views::show(app, ui, places);
    } else {
        region(app, ui, regions.algebra.egui(), "algebra", |app, ui| {
            if app.protocol_open() {
                crate::protocol::show(app, ui);
            } else if app.show_spreadsheet {
                crate::views::spreadsheet(app, ui);
            } else if app.show_cas {
                crate::cas::show(app, ui);
            } else {
                algebra::show(app, ui);
            }
        });
        region(app, ui, regions.graphics.egui(), "graphics", |app, ui| {
            crate::views::show_single(app, ui)
        });
    }
    if let Some(rect) = navigation {
        region(app, ui, rect, "navigation", |app, ui| {
            crate::protocol::navigation(app, ui, true)
        });
    }
    if let Some(rect) = regions.keyboard {
        region(app, ui, rect.egui(), "keyboard", keyboard::show);
    }
    crate::window::show(app, ui);
    // Last, so that its drop-downs are above the views.
    if let Some(menu) = regions.menu_bar {
        region(app, ui, menu.egui(), "menu-bar", toolbar::menu_bar);
    } else {
        region(app, ui, regions.toolbar.egui(), "toolbar", toolbar::show);
    }
    number_dialog(app, &ctx);
    redefine_dialog(app, &ctx);
    crate::context_menu::show(app, &ctx);
    crate::context_menu::rename_dialog(app, &ctx);
    relation_dialog(app, &ctx);
    control_dialog(app, &ctx);
    save_dialog(app, &ctx);
    crate::files::dialogs(app, &ctx);
    crate::gif_export::dialog(app, &ctx);
    crate::picture_export::serve(app, &ctx);
    crate::tool_dialog::show(app, &ctx);
    image_dialog(app, &ctx);
    function_inspector(app, &ctx);
    crate::properties::show(app, ui);
    crate::options::show(app, ui);
    crate::input_help::show(app, &ctx);
    if let Some(message) = app.wb.script_error() {
        let dialog = egui::Modal::new(egui::Id::unique("script-error")).show(&ctx, |ui| {
            ui.set_max_width(440.0);
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    ui.label(message);
                });
            ui.button("OK").clicked()
        });
        if dialog.inner || dialog.should_close() {
            app.wb.dismiss_script_error();
            ctx.request_repaint();
        }
    }
    app.track_changes();
    crate::tips::dismiss(app, &ctx);
}

fn save_dialog(app: &mut App, ctx: &egui::Context) {
    if let Some(path) = app
        .save_path
        .as_deref()
        .filter(|_| app.files.overwrite.is_none())
    {
        let path = app.destination(Path::new(path.trim()));
        match crate::chooser::choose(crate::chooser::Chooser::Save(&path)) {
            crate::chooser::Chosen::NotAsked => {}
            crate::chooser::Chosen::Cancelled => app.cancel_save(),
            crate::chooser::Chosen::Files(files) => {
                crate::files::save_chosen(app, &files[0]);
            }
        }
    }
    let script = app.save_path.as_deref().is_some_and(|path| {
        geo_app_core::files::is_script(&app.destination(Path::new(path.trim())))
    });
    let Some(path) = &mut app.save_path else {
        return;
    };
    let (heading, limits) = if script {
        (Label::SaveAsScript, crate::files::SCRIPT_LIMITS)
    } else {
        (
            Label::SaveAsGgb,
            "Biblioteka JavaScript nie zostanie zapisana. Skrypty obiektów będą wyłączone.",
        )
    };
    let response = egui::Modal::new(egui::Id::unique("save-ggb")).show(ctx, |ui| {
        ui.heading(text::label(heading));
        ui.label(limits);
        let caption = ui.label(text::label(Label::SavePath));
        ui.add(egui::TextEdit::singleline(path).desired_width(320.0))
            .labelled_by(caption.id);
        ui.horizontal(|ui| {
            (
                ui.add_enabled(
                    !path.trim().is_empty(),
                    egui::Button::new(text::label(Label::SaveFile)),
                )
                .clicked(),
                ui.button(text::label(Label::Cancel)).clicked(),
            )
        })
        .inner
    });
    let (save, cancel) = response.inner;
    if save {
        let path = app.destination(Path::new(app.save_path.as_deref().unwrap_or("").trim()));
        crate::files::save_as(app, path);
    } else if app.files.overwrite.is_none() && (cancel || response.should_close()) {
        app.cancel_save();
    }
}

fn image_dialog(app: &mut App, ctx: &egui::Context) {
    if app.image_request.is_none() {
        return;
    }
    match crate::chooser::choose(crate::chooser::Chooser::Image(None)) {
        crate::chooser::Chosen::NotAsked => {}
        crate::chooser::Chosen::Cancelled => {
            app.select_tool(crate::tools::Tool::Move);
            return;
        }
        crate::chooser::Chosen::Files(files) => {
            app.image_path = files[0].to_string_lossy().into_owned();
            let result = read_image(&files[0]).and_then(|bytes| app.finish_image(bytes));
            if let Err(error) = result {
                app.select_tool(crate::tools::Tool::Move);
                app.load_error = Some(format!("Nie można wstawić obrazu: {error}"));
            }
            return;
        }
    }
    let response = egui::Modal::new(egui::Id::unique("open-image")).show(ctx, |ui| {
        ui.heading(crate::tools::Tool::Image.caption());
        let caption = ui.label("Ścieżka do pliku obrazu");
        let field_id = ui.make_persistent_id("image-path");
        let submit = ui.memory(|memory| memory.has_focus(field_id))
            && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut app.image_path)
                    .id(field_id)
                    .desired_width(320.0),
            )
            .labelled_by(caption.id);
        if !ui.memory(|memory| memory.focused().is_some()) {
            field.request_focus();
        }
        ui.horizontal(|ui| {
            let ready = !app.image_path.trim().is_empty();
            let open = ui.add_enabled(ready, egui::Button::new("Otwórz")).clicked();
            let cancel = ui.button(text::label(Label::Cancel)).clicked();
            (ready && (submit || open), cancel)
        })
        .inner
    });
    let (open, cancel) = response.inner;
    if cancel || response.should_close() {
        app.select_tool(crate::tools::Tool::Move);
    } else if open {
        let result =
            read_image(Path::new(app.image_path.trim())).and_then(|bytes| app.finish_image(bytes));
        if let Err(error) = result {
            app.select_tool(crate::tools::Tool::Move);
            app.load_error = Some(format!("Nie można wstawić obrazu: {error}"));
        }
    }
}

pub(crate) fn read_image(path: &Path) -> Result<Vec<u8>, String> {
    let regular_file = |metadata: std::fs::Metadata| {
        if metadata.is_file() {
            Ok(())
        } else {
            Err("expected a regular image file".to_owned())
        }
    };
    regular_file(std::fs::metadata(path).map_err(|error| error.to_string())?)?;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // The path can be replaced by a pipe between metadata and open.
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(|error| error.to_string())?;
    regular_file(file.metadata().map_err(|error| error.to_string())?)?;
    read_image_bytes(file)
}

fn read_image_bytes(file: impl std::io::Read) -> Result<Vec<u8>, String> {
    use geo_kernel::kernel::image::MAX_ASSET_BYTES;
    use std::io::Read as _;

    let mut bytes = Vec::new();
    file.take(MAX_ASSET_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_ASSET_BYTES {
        return Err("image asset is too large".into());
    }
    if bytes.starts_with(b"BM") {
        return bmp_as_png(&bytes);
    }
    Ok(bytes)
}

/// A BMP file as the PNG the reference writes into the document for any
/// image but a JPEG (`MyXMLioJre.writeImageToStream`).
fn bmp_as_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use geo_kernel::kernel::image::{MAX_ASSET_BYTES, MAX_DIMENSION};
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(u64::from(MAX_DIMENSION).pow(2) * 4);
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Bmp);
    reader.limits(limits);
    let pixels = reader
        .decode()
        .map_err(|error| error.to_string())?
        .into_rgba8();
    let mut png = Vec::new();
    pixels
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    if png.len() as u64 > MAX_ASSET_BYTES {
        return Err("image asset is too large".into());
    }
    Ok(png)
}

fn function_inspector(app: &mut App, ctx: &egui::Context) {
    use geo_app_core::editor::{Column, Tab};
    let Some(inspector) = &mut app.inspector else {
        return;
    };
    let wb = &app.wb;
    let rounding = inspector.rounding;
    let format = |v: f64| {
        if v.is_finite() {
            rounding.text(v)
        } else {
            "?".to_owned()
        }
    };
    // `kernel.format(root, defaultTemplate)`
    let root_format = |v: f64| wb.construction().format_display_number(v);
    let mut open = true;
    let mut copy = false;
    egui::Window::new(crate::tools::Tool::FunctionInspector.caption())
        .open(&mut open)
        .show(ctx, |ui| {
            ui.strong(&inspector.label);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut inspector.tab, Tab::Interval, "Przedział");
                ui.selectable_value(&mut inspector.tab, Tab::Points, "Punkty");
            });
            ui.horizontal(|ui| {
                // `SpecialNumberFormat`: the rounding menu
                ui.menu_button("Zaokrąglanie", |ui| {
                    let chosen = inspector.chosen_rounding();
                    for (index, caption) in geo_app_core::editor::rounding_menu()
                        .into_iter()
                        .enumerate()
                    {
                        let Some(caption) = caption else {
                            ui.separator();
                            continue;
                        };
                        if ui.radio(chosen == Some(index), caption).clicked() {
                            inspector.choose_rounding(index);
                            ui.close();
                        }
                    }
                });
                // `btnOptions`: copy to the spreadsheet
                copy = ui.button("Kopiuj do arkusza kalkulacyjnego").clicked();
            });
            ui.separator();
            match inspector.tab {
                Tab::Interval => {
                    ui.horizontal(|ui| {
                        for (caption, value) in
                            ["Od", "Do"].into_iter().zip(&mut inspector.interval)
                        {
                            let label = ui.label(caption);
                            ui.add(egui::DragValue::new(value).speed(0.01))
                                .labelled_by(label.id);
                        }
                    });
                    let report = inspector.interval_report(wb);
                    egui::Grid::new("function-interval")
                        .striped(true)
                        .show(ui, |ui| {
                            ui.strong("Własność");
                            ui.strong("Wartość");
                            ui.end_row();
                            let Some(report) = report else {
                                return;
                            };
                            for row in
                                geo_app_core::editor::interval_rows(&report, format, root_format)
                            {
                                if let Some((property, value)) = row {
                                    ui.label(property);
                                    ui.label(value);
                                }
                                ui.end_row();
                            }
                        });
                }
                Tab::Points => {
                    ui.horizontal(|ui| {
                        let label = ui.label("x");
                        ui.add(egui::DragValue::new(&mut inspector.start).speed(0.01))
                            .labelled_by(label.id);
                        let label = ui.label("Krok");
                        ui.add(
                            egui::DragValue::new(&mut inspector.interval[2])
                                .speed(0.01)
                                .range(f64::MIN_POSITIVE..=f64::MAX),
                        )
                        .labelled_by(label.id);
                    });
                    ui.horizontal(|ui| {
                        // `btnTable`, `btnXYSegments`, `btnTangent`,
                        // `btnOscCircle`
                        ui.checkbox(&mut inspector.show_table, "Pokaż tabelę punktów");
                        ui.checkbox(&mut inspector.show_lines, "Pokaż położenie prostych x, y");
                        ui.checkbox(&mut inspector.show_tangent, "Pokaż styczną");
                        ui.checkbox(&mut inspector.show_circle, "Pokaż okrąg styczny");
                    });
                    ui.horizontal(|ui| {
                        ui.menu_button("Dodaj kolumnę", |ui| {
                            for column in Column::ALL {
                                if ui.button(column.caption()).clicked() {
                                    inspector.columns.push(column);
                                    ui.close();
                                }
                            }
                        });
                        let remove = ui.add_enabled(
                            !inspector.columns.is_empty(),
                            egui::Button::new("Usuń ostatnią kolumnę"),
                        );
                        if remove.clicked() {
                            inspector.columns.pop();
                        }
                    });
                    let rows = inspector.point_rows(wb);
                    let columns = inspector.column_values(wb, &rows);
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            egui::Grid::new("function-values")
                                .striped(true)
                                .show(ui, |ui| {
                                    ui.strong("x");
                                    ui.strong("y(x)");
                                    for column in &inspector.columns {
                                        ui.strong(column.caption());
                                    }
                                    ui.end_row();
                                    for (index, (x, y)) in rows.iter().enumerate() {
                                        ui.label(format(*x));
                                        ui.label(format(*y));
                                        for (column, values) in
                                            inspector.columns.iter().zip(&columns)
                                        {
                                            // `updateExtraColumns` leaves the
                                            // first difference empty
                                            let first = index == 0 && *column == Column::Difference;
                                            let value = values.get(index).copied();
                                            ui.label(match value {
                                                Some(v) if !first => format(v),
                                                _ => String::new(),
                                            });
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                }
            }
        });
    if copy {
        if let Some(inspector) = &app.inspector {
            if let Err(error) = inspector.copy_to_spreadsheet(&mut app.wb) {
                app.tool_error = Some(geo_app_core::errors::polish(&error));
            }
        }
    }
    if !open {
        app.inspector = None;
    }
}

pub(crate) fn default_save_path(source: Option<&Path>) -> String {
    let path = source.map_or_else(
        || "construction.ggb".into(),
        |path| {
            if geo_app_core::files::has_extension(path, "ggb") {
                let mut name = path.file_stem().unwrap_or_default().to_os_string();
                name.push("-copy.ggb");
                path.with_file_name(name)
            } else if path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("geo") || ext.eq_ignore_ascii_case("xml")
            }) {
                path.with_extension("ggb")
            } else {
                geo_app_core::files::save_path(path)
            }
        },
    );
    path.to_string_lossy().into_owned()
}

/// The path offered for a script: the name of the document with `.geo`, or a
/// copy next to a script that is open.
pub(crate) fn default_script_path(source: Option<&Path>) -> String {
    let path = source.map_or_else(
        || "construction.geo".into(),
        |path| {
            let mut name = if ["geo", "ggb", "xml"]
                .iter()
                .any(|e| geo_app_core::files::has_extension(path, e))
            {
                path.file_stem().unwrap_or_default().to_os_string()
            } else {
                path.file_name().unwrap_or_default().to_os_string()
            };
            name.push(match geo_app_core::files::is_script(path) {
                true => "-copy.geo",
                false => ".geo",
            });
            path.with_file_name(name)
        },
    );
    path.to_string_lossy().into_owned()
}

/// The document as a file, without a thumbnail (`GgbAPI.getBase64()`).
pub(crate) fn file_bytes(app: &App) -> Result<Vec<u8>, String> {
    file_bytes_with(app, None)
}

/// The document as the window saves it, with the thumbnail of the view
/// (`MyXMLioJre.writeGeoGebraFile(file)`).
pub(crate) fn saved_file_bytes(app: &mut App, path: &Path) -> Result<Vec<u8>, String> {
    if geo_app_core::files::is_script(path) {
        let script = app
            .wb
            .script_file()
            .map_err(|error| format!("Tej konstrukcji nie można zapisać jako skryptu: {error}"))?;
        app.script_changes = script.changed;
        return Ok(script.text.into_bytes());
    }
    let source = app.source_path.as_deref();
    let over_source = || source.is_some_and(|source| geo_app_core::files::same_file(source, path));
    let refusal = app.wb.native_save_refusal();
    let preserve = refusal.is_none();
    if let Some(reason) = refusal.filter(|_| over_source()) {
        return Err(format!("Nie można zachować wszystkich obiektów w oryginalnym pliku: {reason}. Zapisz kopię pod inną nazwą."));
    }
    let thumbnail = crate::thumbnail::thumbnail(app);
    let bytes = file_bytes_with(app, thumbnail.as_deref())?;
    if preserve {
        app.wb.preserve_native_save(bytes)
    } else {
        Ok(bytes)
    }
}

fn file_bytes_with(app: &App, thumbnail: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let view = app.view.map(|(rect, transform)| {
        let (x, y) = transform.world_to_screen(0.0, 0.0);
        FileView {
            size: [
                (rect.width().round() as u32).max(1),
                (rect.height().round() as u32).max(1),
            ],
            origin: [x, y],
            scale: [transform.xscale(), transform.yscale()],
            axes: match app.decor.axes {
                true => geo_app_core::options::Plane::of(app.wb.options()).shown_axes(),
                false => [false; 2],
            },
            grid: app.decor.grid,
        }
    });
    app.wb
        .export_ggb_with_spreadsheet(
            view,
            app.show_cas,
            app.show_spreadsheet,
            app.spreadsheet_editor
                .as_ref()
                .map(|editor| editor.selected),
            [
                app.spreadsheet_scroll.x.max(0.0).round() as u32,
                app.spreadsheet_scroll.y.max(0.0).round() as u32,
            ],
            thumbnail,
        )
        .map_err(|e| e.to_string())
}

/// Writes the document to a new file.
pub(crate) fn save_to(app: &mut App, path: &Path) -> Result<(), String> {
    let bytes = saved_file_bytes(app, path)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                text::label(Label::SaveDestinationExists).into()
            } else {
                error.to_string()
            }
        })?;
    if let Err(error) = file.write_all(&bytes) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error.to_string());
    }
    Ok(())
}

fn relation_dialog(app: &mut App, ctx: &egui::Context) {
    use geo_app_core::relation::{checked_numerically, more};
    let Some(reports) = &app.relation_report else {
        return;
    };
    let mut expand = None;
    let modal = egui::Modal::new(egui::Id::unique("relation_dialog")).show(ctx, |ui| {
        ui.heading(crate::tools::Tool::Relation.caption());
        for (row, report) in reports.iter().enumerate() {
            // `Relation.getRows`: the finding, "checked numerically", and
            // "More…" for a true finding with a symbolic check
            ui.horizontal(|ui| {
                ui.vertical(
                    |ui| match app.relation_details.get(row).and_then(Option::as_deref) {
                        Some(details) => {
                            ui.label(details);
                        }
                        None => {
                            ui.label(text::relation_message(report.message));
                            ui.weak(checked_numerically());
                        }
                    },
                );
                if app.relation_row_expandable(row) && ui.button(more()).clicked() {
                    expand = Some(row);
                }
            });
            ui.separator();
        }
        ui.button("OK").clicked()
    });
    if let Some(row) = expand {
        app.expand_relation_row(row);
    }
    if modal.inner || modal.should_close() {
        app.relation_report = None;
        app.relation_details.clear();
    }
}

/// The redefine dialog (`DialogManagerD.createRedefineDialog`): titled
/// "Redefine", with the name description above the field, the properties
/// button on the left and OK, Cancel and Apply on the right.
fn redefine_dialog(app: &mut App, ctx: &egui::Context) {
    app.dismiss_stale_redefine();
    let Some(dialog) = app.redefine.as_mut().filter(|dialog| !dialog.inline) else {
        return;
    };
    #[derive(PartialEq)]
    enum Answer {
        Ok,
        Apply,
        Cancel,
        Properties,
    }
    let mut answer = None;
    let mut open = true;
    egui::Window::new("Przedefiniuj")
        .id(egui::Id::unique("redefine_dialog"))
        .collapsible(false)
        .resizable(true)
        .open(&mut open)
        .show(ctx, |ui| {
            let message = ui.label(&dialog.title);
            let field = ui.add(
                egui::TextEdit::singleline(&mut dialog.text)
                    .id(egui::Id::unique("redefine_field"))
                    .desired_width(320.0),
            );
            let field = field.labelled_by(message.id);
            if !field.has_focus() && !field.lost_focus() {
                field.request_focus();
            }
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                answer = Some(Answer::Ok);
            }
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                answer = Some(Answer::Cancel);
            }
            if let Some(error) = &dialog.error {
                ui.colored_label(theme::ERROR, error);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Właściwości").clicked() {
                    answer = Some(Answer::Properties);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Zastosuj").clicked() {
                        answer = Some(Answer::Apply);
                    }
                    if ui.button("Anuluj").clicked() {
                        answer = Some(Answer::Cancel);
                    }
                    if ui.button("OK").clicked() {
                        answer = Some(Answer::Ok);
                    }
                });
            });
        });
    if !open {
        answer = Some(Answer::Cancel);
    }
    match answer {
        Some(Answer::Ok) => app.submit_redefine(),
        Some(Answer::Apply) => app.apply_redefine(),
        Some(Answer::Cancel) => app.redefine = None,
        Some(Answer::Properties) => {
            let object = dialog.object;
            app.redefine = None;
            app.open_properties(object);
        }
        None => {}
    }
}

/// The dialog of a tool that needs a number.
fn number_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(request) = app.tool.asking() else {
        return;
    };
    let mut answer: Option<Option<f64>> = None;
    let modal = egui::Modal::new(egui::Id::unique("number_dialog")).show(ctx, |ui| {
        ui.set_width(300.0);
        ui.heading(app.tool.custom().map_or(request.title, |tool| &tool.name));
        ui.add_space(8.0);
        let prompt = ui.label(request.prompt);
        let field = ui.add(
            egui::TextEdit::singleline(&mut app.number_text)
                .id(egui::Id::unique("number_field"))
                .desired_width(f32::INFINITY),
        );
        let field = field.labelled_by(prompt.id);
        // `InputDialogRotateD.keyReleased`: a degree sign follows a field of
        // digits alone after a digit is typed
        if field.changed()
            && app.tool.tool() == crate::tools::Tool::Rotate
            && !app.number_text.is_empty()
            && app.number_text.chars().all(|c| c.is_ascii_digit())
        {
            let caret = app.number_text.chars().count();
            app.number_text.push('°');
            if let Some(mut editor) = egui::TextEdit::load_state(ui.ctx(), field.id) {
                let at = egui::text::CCursor::new(caret);
                editor
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(at)));
                editor.store(ui.ctx(), field.id);
            }
        }
        if !field.has_focus() && !field.lost_focus() {
            field.request_focus();
            if matches!(
                app.tool.tool(),
                crate::tools::Tool::AngleFixed | crate::tools::Tool::SegmentFixed
            ) {
                let mut editor = egui::TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
                editor
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::select_all_str(
                        &app.number_text,
                    )));
                editor.store(ui.ctx(), field.id);
            }
        }
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let parsed = app
            .tool_number_value()
            .filter(|&value| app.tool.valid_number(value));
        if parsed.is_none() {
            ui.colored_label(theme::ERROR, text::label(Label::NotANumber));
        }
        if app.tool.tool() == crate::tools::Tool::Rotate {
            // `AngleInputDialogD`: counterclockwise unless chosen otherwise.
            ui.radio_value(
                &mut app.rotate_clockwise,
                false,
                "W kierunku przeciwnym do ruchu wskazówek zegara",
            );
            ui.radio_value(
                &mut app.rotate_clockwise,
                true,
                "zgodnie z ruchem wskazówek zegara",
            );
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Anuluj").clicked() {
                answer = Some(None);
            }
            let ok = ui.add_enabled(parsed.is_some(), egui::Button::new("OK"));
            if (ok.clicked() || enter) && parsed.is_some() {
                answer = Some(parsed);
            }
        });
    });
    if modal.should_close() && answer.is_none() {
        answer = Some(None);
    }
    match answer {
        Some(Some(v)) => {
            // `DialogManager.rotateObject` turns the clockwise angle into
            // `-(angle)`.
            let rotate = app.tool.tool() == crate::tools::Tool::Rotate;
            let clockwise = rotate && app.rotate_clockwise;
            if rotate && app.number_text.trim_end().ends_with('°') {
                app.rotate_angle_text = app.number_text.clone();
            }
            let (v, text) = if clockwise {
                // a plain number takes the sign as the kernel prints `-(n°)`
                let typed = app.number_text.trim();
                let plain =
                    !typed.starts_with('-') && geo_app_core::app::parse_number(typed).is_some();
                (
                    -v,
                    if plain {
                        format!("-{typed}")
                    } else {
                        format!("-({typed})")
                    },
                )
            } else if matches!(app.tool.tool(), crate::tools::Tool::Custom(_)) {
                (v, app.custom_number_source(v))
            } else {
                (v, app.number_text.clone())
            };
            let outcome = {
                let c = app.wb.construction();
                app.tool
                    .finish_number_text(v, Some(&text), &|l| c.id(l).is_some())
            };
            app.apply_outcome(outcome);
        }
        Some(None) => {
            if app.tool.tool() == crate::tools::Tool::CircleRadius {
                app.wb.end_tool_use();
                app.select_only(None);
            }
            app.reset_tool();
        }
        None => {}
    }
}

/// The objects the new checkbox hides (`ToolCreationDialogD
/// .createInputOutputPanel`): the selected ones and those chosen from the
/// list of the objects by name description (`getGeoSetNameDescriptionOrder`).
fn checkbox_objects(app: &mut App, ui: &mut egui::Ui) {
    use geo_app_core::properties::Field;
    let c = app.wb.construction();
    let describe = |label: &str| match c.id(label) {
        Some(id) => format!("{} {label}", geo_app_core::tooltip::type_name(c, id)),
        None => label.to_owned(),
    };
    let mut offered: Vec<(String, String)> = app
        .wb
        .object_ids()
        .filter(|&id| Field::Condition.supports(c, id))
        .map(|id| c.label(id))
        .filter(|label| !app.checkbox_targets.iter().any(|t| t == label))
        .map(|label| (describe(label), label.to_owned()))
        .collect();
    offered.sort();
    let listed: Vec<String> = app.checkbox_targets.iter().map(|l| describe(l)).collect();
    let name = ui.label("Wybierz obiekty w konstrukcji lub wybierz z listy");
    let mut added = None;
    egui::ComboBox::from_id_salt("checkbox_objects")
        .selected_text("")
        .show_ui(ui, |ui| {
            for (text, label) in &offered {
                if ui.selectable_label(false, text).clicked() {
                    added = Some(label.clone());
                }
            }
        })
        .response
        .labelled_by(name.id);
    let mut removed = None;
    for (i, text) in listed.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(text);
            if ui.small_button("Usuń").clicked() {
                removed = Some(i);
            }
        });
    }
    if let Some(label) = added {
        app.checkbox_targets.push(label);
    }
    if let Some(i) = removed {
        app.checkbox_targets.remove(i);
    }
}

/// `TextPreviewer.guessLaTeX`.
fn guess_latex(text: &str) -> bool {
    text.contains('\\') || text.contains('^')
}

fn control_dialog(app: &mut App, ctx: &egui::Context) {
    if app.tool.control_request().is_none() {
        return;
    }
    let tool = app.tool.tool();
    let slider = tool == crate::tools::Tool::Slider;
    let input_box = tool == crate::tools::Tool::InputBox;
    let button = tool == crate::tools::Tool::Button;
    let text = tool == crate::tools::Tool::Text;
    let mut confirm = false;
    let mut cancel = false;
    let mut numbers = None;
    let checkbox = tool == crate::tools::Tool::Checkbox;
    let mut caption_enter = false;
    let body = |ui: &mut egui::Ui| {
        ui.set_min_width(240.0);
        ui.heading(tool.caption());
        if slider {
            // `rbNumber` / `rbAngle` / `rbInteger` set the interval of their
            // kind; an angle's is typed in degrees.
            ui.horizontal(|ui| {
                let current = (app.slider_integer, app.slider_angle);
                let mut kind = current;
                ui.radio_value(&mut kind, (false, false), "Liczba");
                ui.radio_value(&mut kind, (false, true), "Kąt");
                ui.radio_value(&mut kind, (true, false), "Liczba całkowita");
                if kind != current {
                    (app.slider_integer, app.slider_angle) = kind;
                    let (min, max, step) = match kind {
                        (true, _) => crate::tools::SliderOptions::INTEGER,
                        (_, true) => {
                            let [min, max] = app.wb.default_slider_bounds(true);
                            (
                                min.to_degrees(),
                                max.to_degrees(),
                                crate::tools::SliderOptions::ANGLE_DEGREES.2,
                            )
                        }
                        _ => {
                            let [min, max] = app.wb.default_slider_bounds(false);
                            (min, max, crate::tools::SliderOptions::NUMBER.2)
                        }
                    };
                    app.control_fields = [min, max, step].map(|v| v.to_string());
                    let width = if app.slider_angle {
                        crate::tools::SliderOptions::ANGLE_WIDTH
                    } else {
                        crate::tools::SliderOptions::default().width
                    };
                    app.slider_width = width.to_string();
                }
            });
            egui::Grid::new("slider_fields").show(ui, |ui| {
                for (label, field) in ["Minimum", "Maksimum", "Krok"]
                    .into_iter()
                    .zip(&mut app.control_fields)
                {
                    let label = ui.label(label);
                    ui.text_edit_singleline(field).labelled_by(label.id);
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                let label = ui.label("Szerokość");
                ui.text_edit_singleline(&mut app.slider_width)
                    .labelled_by(label.id);
            });
            ui.checkbox(&mut app.slider_fixed, "Ustalony");
            if let ([Some(min), Some(max), Some(step)], Some(width)) = (
                app.control_fields.each_ref().map(|s| parse_number(s)),
                parse_number(&app.slider_width),
            ) {
                if min < max && step > 0.0 && width > 0.0 {
                    let angle = app.slider_angle;
                    let unit = |v: f64| if angle { v.to_radians() } else { v };
                    numbers = Some(crate::tools::SliderOptions {
                        min: unit(min),
                        max: unit(max),
                        step: unit(step),
                        width,
                        fixed: app.slider_fixed,
                        integer: app.slider_integer,
                        angle,
                    });
                }
            }
            if numbers.is_none() {
                ui.colored_label(
                    theme::ERROR,
                    "Podaj rosnący zakres, dodatni krok i dodatnią szerokość.",
                );
            }
        } else if text {
            let caption = ui.label("Treść");
            let editor = ui
                .add(
                    // `TextInputDialogD` edits in a text pane: Enter starts
                    // a new line, OK confirms
                    egui::TextEdit::multiline(&mut app.control_fields[0])
                        .char_limit(crate::tools::MAX_PLACED_TEXT_CHARS)
                        .desired_rows(3),
                )
                .labelled_by(caption.id);
            if std::mem::take(&mut app.control_focus) {
                editor.request_focus();
            }
            // `TextPreviewer.guessLaTeX` ticks the box while the user has
            // not unticked it
            if editor.changed() && app.text_detect_latex && guess_latex(&app.control_fields[0]) {
                app.text_latex = true;
            }
            if ui.checkbox(&mut app.text_latex, "Formuła LaTeX").changed() {
                app.text_detect_latex = app.text_latex;
            }
        } else {
            let caption = ui.label("Podpis");
            let editor = egui::TextEdit::singleline(&mut app.control_fields[0]);
            let editor = if input_box {
                editor.char_limit(geo_kernel::kernel::control::MAX_INPUT_BOX_CHARS)
            } else if button {
                editor.char_limit(geo_kernel::kernel::control::MAX_BUTTON_CHARS)
            } else {
                editor
            };
            let field = ui.add(editor).labelled_by(caption.id);
            // the checkbox dialog leaves the input bar open: Enter there is not
            // the dialog's
            caption_enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if button {
                let script = ui.label("Skrypt po kliknięciu");
                ui.add(
                    egui::TextEdit::multiline(&mut app.control_fields[1])
                        .char_limit(crate::tools::MAX_BUTTON_SCRIPT_CHARS)
                        .desired_rows(4),
                )
                .labelled_by(script.id);
            }
            if checkbox {
                checkbox_objects(app, ui);
            }
            if input_box {
                let link = ui.label("Powiązany obiekt");
                ui.add(
                    egui::TextEdit::singleline(&mut app.control_fields[1])
                        .char_limit(geo_kernel::kernel::control::MAX_INPUT_BOX_CHARS),
                )
                .labelled_by(link.id);
            }
        }
        ui.horizontal(|ui| {
            cancel = ui.button("Anuluj").clicked();
            let link = app.control_fields[1].trim();
            let enabled = (!slider || numbers.is_some())
                && (!input_box || link.is_empty() || app.wb.construction().id(link).is_some())
                && (!text || !app.control_fields[0].trim().is_empty());
            let enter = if checkbox {
                caption_enter
            } else {
                ui.input(|i| i.key_pressed(egui::Key::Enter))
            };
            confirm = ui.add_enabled(enabled, egui::Button::new("OK")).clicked()
                || (enabled && !button && !text && enter);
        });
    };
    // The checkbox dialog leaves the view open: a click there adds an object
    // to its list (`CheckboxCreationDialog.geoElementSelected`).
    let close = if checkbox {
        egui::Window::new(tool.caption())
            .id(egui::Id::unique("checkbox_dialog"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, body);
        ctx.input(|i| i.key_pressed(egui::Key::Escape))
    } else {
        egui::Modal::new(egui::Id::unique("control_dialog"))
            .show(ctx, body)
            .should_close()
    };
    if confirm {
        let c = app.wb.construction();
        let taken = |label: &str| c.id(label).is_some();
        let outcome = if let Some(options) = numbers {
            app.tool.finish_slider_with(options, taken)
        } else if text {
            app.tool
                .finish_text(&app.control_fields[0], app.text_latex, taken)
        } else if button {
            app.tool
                .finish_button(&app.control_fields[0], &app.control_fields[1], taken)
        } else if input_box {
            let link = app.control_fields[1].trim();
            app.tool.finish_input_box(
                &app.control_fields[0],
                (!link.is_empty()).then_some(link),
                taken,
            )
        } else {
            app.tool
                .finish_checkbox_for(&app.control_fields[0], &app.checkbox_targets, taken)
        };
        let clear_selection = (text || input_box || button)
            && matches!(outcome, geo_app_core::tools::Outcome::Run(_));
        app.apply_outcome(outcome);
        if clear_selection {
            app.select_only(None);
        }
    } else if cancel || close {
        app.reset_tool();
    }
}

#[cfg(test)]
mod export_path_tests {
    use super::*;

    #[test]
    fn failed_save_as_is_visible_from_cas() {
        use egui::accesskit::{Action, ActionRequest, TreeId};

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = App::new(crate::Workbench::default(), None);
        app.show_cas = true;
        let path = std::env::temp_dir()
            .join(format!("geokernel-missing-{}", std::process::id()))
            .join("a.ggb");
        app.save_path = Some(path.to_string_lossy().into_owned());
        let frame = |app: &mut App, events| {
            let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 500.0));
            let mut output = ctx.run_ui(
                crate::headless::raw_input(screen, 0.0, 0.016, events),
                |ui| show(app, ui),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        frame(&mut app, Vec::new());
        let tree = frame(&mut app, Vec::new());
        let save = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(text::label(Label::SaveFile)))
            .unwrap_or_else(|| {
                panic!(
                    "Save button: {:?}",
                    tree.nodes
                        .iter()
                        .filter_map(|(_, n)| n.label().or_else(|| n.value()))
                        .collect::<Vec<_>>()
                )
            })
            .0;
        frame(
            &mut app,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: save,
                data: None,
            })],
        );
        assert!(!path.exists());
        assert!(app.save_path.is_none());
        let tree = frame(&mut app, Vec::new());
        assert!(tree.nodes.iter().any(|(_, n)| n
            .value()
            .is_some_and(|label| label.starts_with(text::label(Label::SaveFailed))
                && label.contains("a.ggb"))));
    }

    #[test]
    fn save_as_defaults_next_to_the_source_and_keeps_a_dotted_name() {
        let source = Path::new("worksheets/my.v2.ggb");
        assert_eq!(
            default_save_path(Some(source)),
            source.with_file_name("my.v2-copy.ggb").to_string_lossy()
        );
        assert_eq!(
            default_save_path(Some(&Path::new("worksheets").join("my.v2"))),
            Path::new("worksheets").join("my.v2.ggb").to_string_lossy()
        );
        for (source, script) in [
            ("my.v2.ggb", "my.v2.geo"),
            ("my.v2", "my.v2.geo"),
            ("my.geo", "my-copy.geo"),
        ] {
            assert_eq!(
                default_script_path(Some(&Path::new("worksheets").join(source))),
                Path::new("worksheets").join(script).to_string_lossy()
            );
        }
        assert_eq!(default_script_path(None), "construction.geo");
    }
}

#[cfg(test)]
#[test]
fn image_reader_stops_at_the_compressed_byte_limit() {
    use geo_kernel::kernel::image::MAX_ASSET_BYTES;
    use std::io::Read as _;
    let mut input = std::io::repeat(0).take(MAX_ASSET_BYTES + 4096);
    assert_eq!(
        read_image_bytes(&mut input).unwrap_err(),
        "image asset is too large"
    );
    assert_eq!(input.limit(), 4095);
}

/// A BMP file goes into the document as a PNG of the same pixels.
#[cfg(test)]
#[test]
fn a_bmp_image_is_inserted_as_a_png() {
    let mut pixels = image::RgbImage::new(3, 2);
    pixels.put_pixel(0, 0, image::Rgb([255, 0, 0]));
    pixels.put_pixel(2, 1, image::Rgb([0, 0, 255]));
    let mut bmp = Vec::new();
    pixels
        .write_to(&mut std::io::Cursor::new(&mut bmp), image::ImageFormat::Bmp)
        .unwrap();
    let png = read_image_bytes(bmp.as_slice()).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    let decoded = image::load_from_memory(&png).unwrap().into_rgb8();
    assert_eq!(decoded, pixels);
    // a broken one says why
    assert!(read_image_bytes(&b"BM\0\0"[..]).is_err());
}
