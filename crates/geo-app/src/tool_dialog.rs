//! The dialogs that make and manage custom tools, and their button in the
//! toolbar.

use crate::app::App;
use crate::theme;
use crate::tool_icons;
use crate::tools::Tool;
use eframe::egui::{self, vec2, Align2, CursorIcon, FontId, Rect, Sense, Stroke, Ui};
use geo_app_core::text::{self, Label};
use geo_app_core::tool_dialog::{Creation, Dialog, Made, Manager};
use geo_kernel::kernel::tools::{Tool as CustomTool, MAX_ICON_BYTES};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

const MAKE: &str = "Utwórz nowe narzędzie…";
const MANAGE: &str = "Zarządzaj narzędziami…";
const ITEM_HEIGHT: f32 = 44.0;

/// The custom tools the toolbar shows.
pub(crate) fn in_toolbar(app: &App) -> impl Iterator<Item = &Arc<CustomTool>> {
    let tools = app.wb.custom_tools().iter();
    tools.filter(|tool| tool.show_in_toolbar)
}

/// The button after the groups of the toolbar, with the custom tools.
pub(crate) fn toolbar_button(app: &mut App, ui: &mut Ui, rect: Rect) {
    let tools: Vec<Arc<CustomTool>> = in_toolbar(app).cloned().collect();
    let active = app.tool.custom().cloned();
    let Some(shown) = active.clone().or_else(|| tools.first().cloned()) else {
        return;
    };
    if tools.is_empty() {
        return;
    }
    let response = ui
        .interact(rect, ui.scope_id().with("custom tools"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(&shown.name);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, shown.name.as_str()));
    let painter = ui.painter().clone();
    let (width, color) = match active {
        Some(_) => (2.0, theme::TOOL_ACTIVE),
        None => (1.0, theme::BORDER),
    };
    painter.rect(
        rect.shrink(width - 1.0),
        2.0,
        theme::WHITE,
        Stroke::new(width, color),
        egui::StrokeKind::Inside,
    );
    tool_icons::paint(&painter, Tool::Custom(shown.uid), rect.center(), 15.0);
    if response.clicked() {
        app.select_tool(Tool::Custom(shown.uid));
    }
    egui::Popup::menu(&response).gap(4.0).show(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        for tool in &tools {
            let (rect, response) = ui.allocate_exact_size(vec2(260.0, ITEM_HEIGHT), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, tool.name.as_str())
            });
            let painter = ui.painter();
            if app.tool.tool() == Tool::Custom(tool.uid) {
                painter.rect_filled(rect, 0.0, theme::SELECTED_ROW);
            } else if response.hovered() {
                painter.rect_filled(rect, 0.0, theme::HOVER_ROW);
            }
            let center = rect.left_center() + vec2(26.0, 0.0);
            tool_icons::paint(painter, Tool::Custom(tool.uid), center, 14.0);
            painter.with_clip_rect(rect).text(
                rect.left_center() + vec2(56.0, 0.0),
                Align2::LEFT_CENTER,
                &tool.name,
                FontId::proportional(16.0),
                theme::TEXT,
            );
            if response.clicked() {
                app.select_tool(Tool::Custom(tool.uid));
                ui.close();
            }
        }
    });
}

pub(crate) fn menu(app: &mut App, ui: &mut Ui) {
    if ui.button(MAKE).clicked() {
        match Creation::new(app) {
            Ok(creation) => app.tool_dialog = Some(Dialog::Create(Box::new(creation))),
            Err(why) => app.tool_error = Some(why),
        }
        ui.close();
    }
    if ui.button(MANAGE).clicked() {
        app.tool_dialog = Some(Dialog::Manage(Box::default()));
        ui.close();
    }
}

pub(crate) fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut dialog) = app.tool_dialog.take() else {
        return;
    };
    let modal = egui::Modal::new(egui::Id::unique("custom-tools")).show(ctx, |ui| {
        ctx.accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(egui::accesskit::Role::Dialog);
            node.set_label("Narzędzia");
        });
        ui.set_width(420.0_f32.min(ctx.content_rect().width() - 32.0).max(100.0));
        let height = (ctx.content_rect().height() - 80.0).max(100.0);
        egui::ScrollArea::vertical()
            .max_height(height)
            .min_scrolled_height(height)
            .show(ui, |ui| match &mut dialog {
                Dialog::Create(creation) => create(app, ui, creation),
                Dialog::Manage(manager) => manage(app, ui, manager),
            })
            .inner
    });
    if !modal.inner && !modal.should_close() {
        app.tool_dialog = Some(dialog);
    }
}

enum Edit {
    Remove(usize),
    Up(usize),
    Down(usize),
}

/// A list of chosen objects with the ones that can be added.
fn objects(
    ui: &mut Ui,
    title: &str,
    chosen: &[String],
    creation: &Creation,
    offered: &[(String, String)],
) -> (Option<String>, Option<Edit>) {
    let (mut added, mut edit) = (None, None);
    let heading = ui.strong(title);
    egui::ComboBox::from_id_salt(title)
        .selected_text("Dodaj obiekt…")
        .show_ui(ui, |ui| {
            for (label, text) in offered {
                if ui.selectable_label(false, text).clicked() {
                    added = Some(label.clone());
                }
            }
        })
        .response
        .labelled_by(heading.id);
    for (at, label) in chosen.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(creation.described(label));
            let up = ui.add_enabled(at > 0, egui::Button::new("W górę"));
            let down = ui.add_enabled(at + 1 < chosen.len(), egui::Button::new("W dół"));
            if up.clicked() {
                edit = Some(Edit::Up(at));
            } else if down.clicked() {
                edit = Some(Edit::Down(at));
            } else if ui.button("Usuń").clicked() {
                edit = Some(Edit::Remove(at));
            }
        });
    }
    ui.add_space(6.0);
    (added, edit)
}

fn apply(list: &mut Vec<String>, edit: Edit) {
    match edit {
        Edit::Remove(at) => drop(list.remove(at)),
        Edit::Up(at) => list.swap(at - 1, at),
        Edit::Down(at) => list.swap(at, at + 1),
    }
}

/// Reads at most `limit` bytes of a file.
fn read(path: &str, limit: u64) -> Result<Vec<u8>, String> {
    let path = Path::new(path.trim());
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("Plik jest za duży.".into());
    }
    Ok(bytes)
}

/// Returns whether the dialog is done.
fn create(app: &mut App, ui: &mut Ui, creation: &mut Creation) -> bool {
    ui.heading("Nowe narzędzie");
    if let Some(tool) = &creation.replaces {
        ui.label(format!(
            "Narzędzie z poleceniem {} już istnieje. Zastąpić je?",
            tool.command
        ));
        let (mut replace, mut keep) = (false, false);
        ui.horizontal(|ui| {
            replace = ui.button("Zastąp").clicked();
            keep = ui.button("Nie zastępuj").clicked();
        });
        if replace {
            return creation.replace(app) == Made::Done;
        }
        if keep {
            creation.replaces = None;
        }
        return false;
    }
    let offered: Vec<_> = creation.offered_outputs().cloned().collect();
    let outputs = creation.outputs.clone();
    let (added, edit) = objects(ui, "Obiekty wyjściowe", &outputs, creation, &offered);
    if let Some(label) = added {
        creation.add_output(&label);
        creation.propose_inputs();
    }
    if let Some(edit) = edit {
        apply(&mut creation.outputs, edit);
    }
    let offered: Vec<_> = creation.offered_inputs().cloned().collect();
    let inputs = creation.inputs.clone();
    let (added, edit) = objects(ui, "Obiekty wejściowe", &inputs, creation, &offered);
    if let Some(label) = added {
        creation.add_input(&label);
    }
    if let Some(edit) = edit {
        apply(&mut creation.inputs, edit);
    }
    ui.strong("Nazwa i ikona");
    if line(ui, "Nazwa narzędzia", &mut creation.texts.name) {
        creation.name_changed();
    }
    if line(ui, "Nazwa polecenia", &mut creation.texts.command) {
        creation.own_command = true;
    }
    line(ui, "Pomoc", &mut creation.texts.help);
    line(ui, "Ikona (ścieżka pliku)", &mut creation.icon_path);
    ui.checkbox(
        &mut creation.texts.show_in_toolbar,
        "Pokaż na pasku narzędzi",
    );
    if let Some(error) = &creation.error {
        ui.colored_label(theme::ERROR, error);
    }
    let (mut make, mut cancel) = (false, false);
    ui.horizontal(|ui| {
        let ready = !creation.outputs.is_empty() && !creation.inputs.is_empty();
        make = ui.add_enabled(ready, egui::Button::new("Utwórz")).clicked();
        cancel = ui.button(text::label(Label::Cancel)).clicked();
    });
    if make {
        match icon(&creation.icon_path) {
            Ok((name, data)) => {
                creation.texts.icon = name;
                creation.texts.icon_data = data;
                return creation.finish(app) == Made::Done;
            }
            Err(why) => creation.error = Some(why),
        }
    }
    cancel
}

/// The name and the bytes of an icon; both empty without a path.
fn icon(path: &str) -> Result<(String, Arc<[u8]>), String> {
    if path.trim().is_empty() {
        return Ok((String::new(), Arc::from([])));
    }
    let bytes = read(path, MAX_ICON_BYTES as u64)?;
    let name = Path::new(path.trim()).file_name();
    let name = name.map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    Ok((name, bytes.into()))
}

/// A field with its caption; returns whether the text changed.
fn line(ui: &mut Ui, caption: &str, value: &mut String) -> bool {
    let label = ui.label(caption);
    ui.add(
        egui::TextEdit::singleline(value)
            .char_limit(4096)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id)
    .changed()
}

/// Returns whether the dialog is done.
fn manage(app: &mut App, ui: &mut Ui, manager: &mut Manager) -> bool {
    ui.heading("Zarządzanie narzędziami");
    if manager.deletes {
        ui.label("Czy na pewno usunąć zaznaczone narzędzia?");
        ui.horizontal(|ui| {
            if ui.button("Usuń narzędzie").clicked() {
                manager.delete(app);
            }
            if ui.button("Nie usuwaj").clicked() {
                manager.deletes = false;
            }
        });
        return false;
    }
    let tools: Vec<Arc<CustomTool>> = app.wb.custom_tools().to_vec();
    if tools.is_empty() {
        ui.label("Dokument nie ma własnych narzędzi.");
    }
    for tool in &tools {
        let selected = manager.selected.contains(&tool.command);
        let row = ui.selectable_label(selected, format!("{}: {}", tool.name, tool.syntax()));
        if row.clicked() {
            let also = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            manager.select(tool, also);
        }
    }
    let any = !manager.selected.is_empty();
    ui.horizontal_wrapped(|ui| {
        let button = |text| egui::Button::new(text);
        if ui.add_enabled(any, button("Usuń")).clicked() {
            manager.deletes = true;
        }
        if ui.add_enabled(any, button("W górę")).clicked() {
            manager.shift(app, true);
        }
        if ui.add_enabled(any, button("W dół")).clicked() {
            manager.shift(app, false);
        }
    });
    let mut take = false;
    if let Some((_, texts)) = manager.edited.as_mut().filter(|_| any) {
        ui.separator();
        line(ui, "Nazwa narzędzia", &mut texts.name);
        line(ui, "Nazwa polecenia", &mut texts.command);
        line(ui, "Pomoc", &mut texts.help);
        ui.checkbox(&mut texts.show_in_toolbar, "Pokaż na pasku narzędzi");
        take = ui.button("Zastosuj").clicked();
    }
    if take {
        manager.apply(app);
    }
    ui.separator();
    line(ui, "Plik narzędzi (.ggt)", &mut manager.path);
    ui.horizontal(|ui| {
        let path = !manager.path.trim().is_empty();
        if ui.add_enabled(path, egui::Button::new("Otwórz")).clicked() {
            match read(&manager.path, geo_app_core::tool_dialog::MAX_BYTES) {
                Ok(bytes) => manager.open(app, &bytes),
                Err(why) => manager.error = Some(why),
            }
        }
        let save = ui.add_enabled(path && any, egui::Button::new("Zapisz zaznaczone"));
        if save.clicked() {
            if let Some(bytes) = manager.save(app) {
                let path = ggt_path(&manager.path);
                let written = std::fs::write(path, bytes).map_err(|e| e.to_string());
                manager.error = written.err();
            }
        }
    });
    if let Some(error) = &manager.error {
        ui.colored_label(theme::ERROR, error);
    }
    ui.button("Zamknij").clicked()
}

/// Adds the tools of a file to the document; what was left out is an error.
pub(crate) fn open_tools(app: &mut App, path: &Path) -> Result<(), String> {
    let bytes = read(
        &path.to_string_lossy(),
        geo_app_core::tool_dialog::MAX_BYTES,
    )?;
    let notes = app
        .wb
        .open_custom_tools(&bytes)
        .map_err(|why| geo_app_core::errors::polish(&why))?;
    if notes.is_empty() {
        Ok(())
    } else {
        Err(notes.join("\n"))
    }
}

fn ggt_path(text: &str) -> std::path::PathBuf {
    let path = Path::new(text.trim());
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ggt"))
    {
        return path.to_owned();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".ggt");
    name.into()
}
