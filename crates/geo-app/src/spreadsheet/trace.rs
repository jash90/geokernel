//! The dialog of the objects traced to the sheet.

use crate::{theme, App};
use eframe::egui::{vec2, Button, Id, Modal, Role, ScrollArea, TextEdit, Ui, WidgetInfo};
use geo_app_core::spreadsheet::{trace_mode, TraceDialog, TraceMode, TraceOption, MAX_TRACE_LIMIT};
use geo_app_core::workbench::Workbench;

const TITLE: &str = "Śledzenie w arkuszu";
const OBJECT: &str = "Obiekt do śledzenia";
/// Objects the dialog offers.
const MAX_CHOICES: usize = 200;

pub(super) fn button(app: &mut App, ui: &mut Ui) {
    // The fonts have no sign for a recording: a drawn dot.
    let side = ui.spacing().interact_size.y;
    let response = ui.add(Button::new("").min_size(vec2(side, side)));
    let color = ui.style().interact(&response).fg_stroke.color;
    ui.painter()
        .circle_filled(response.rect.center(), side / 4.0, color);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, TITLE));
    if response.on_hover_text(TITLE).clicked() && app.commit_spreadsheet_input() {
        let first = app.wb.traces().next().map(|(label, _)| label.to_owned());
        if let Some(editor) = &mut app.spreadsheet_editor {
            editor.trace = Some(TraceDialog {
                selected: first,
                ..Default::default()
            });
        }
        ui.ctx().request_repaint();
    }
}

fn choices(wb: &Workbench) -> Vec<String> {
    let c = wb.construction();
    wb.object_ids()
        .filter(|&id| trace_mode(wb, id).is_some())
        .map(|id| c.label(id))
        .filter(|label| wb.trace(label).is_none())
        .take(MAX_CHOICES)
        .map(str::to_owned)
        .collect()
}

enum Action {
    Add(String),
    Option(String, TraceOption),
    Erase(String),
    Remove(String),
    Pause(bool),
}

pub(super) fn dialog(app: &mut App, ui: &Ui) {
    let Some(mut dialog) = app
        .spreadsheet_editor
        .as_mut()
        .and_then(|editor| editor.trace.take())
    else {
        return;
    };
    let mut action = None;
    let response = Modal::new(Id::unique("spreadsheet-trace")).show(ui.ctx(), |ui| {
        ui.heading(TITLE);
        ui.label(OBJECT);
        ScrollArea::vertical()
            .id_salt("trace-objects")
            .max_height(90.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for label in choices(&app.wb) {
                        if ui.button(format!("+ {label}")).clicked() {
                            action = Some(Action::Add(label));
                        }
                    }
                });
            });
        let traced: Vec<String> = app.wb.traces().map(|(label, _)| label.to_owned()).collect();
        ui.horizontal_wrapped(|ui| {
            for label in &traced {
                let chosen = dialog.selected.as_deref() == Some(label);
                if ui.selectable_label(chosen, label).clicked() {
                    dialog.selected = Some(label.clone());
                    dialog.start_row.clear();
                    dialog.rows.clear();
                }
            }
        });
        if let Some((label, trace)) = dialog
            .selected
            .clone()
            .and_then(|label| app.wb.trace(&label).cloned().map(|trace| (label, trace)))
        {
            options(&mut dialog, ui, &app.wb, &label, &trace, &mut action);
        }
        let mut paused = app.wb.traces().any(|(_, trace)| trace.pause);
        if !traced.is_empty() && ui.checkbox(&mut paused, "Wstrzymaj wszystkie").changed() {
            action = Some(Action::Pause(paused));
        }
        if let Some(error) = &dialog.error {
            ui.colored_label(theme::ERROR, error);
        }
        ui.button("Zamknij").clicked()
    });
    let close = response.inner || response.should_close();
    if let Some(action) = action {
        let result = match action {
            Action::Add(label) => {
                dialog.selected = Some(label.clone());
                app.wb.add_trace(&label, None)
            }
            Action::Option(label, option) => app.wb.set_trace_option(&label, option),
            Action::Erase(label) => app.wb.erase_trace(&label),
            Action::Remove(label) => app.wb.remove_trace(&label),
            Action::Pause(pause) => app.wb.pause_traces(pause),
        };
        dialog.error = result.err().map(|error| match error.as_str() {
            "rows" => format!("Limit wierszy: od 1 do {MAX_TRACE_LIMIT}"),
            "row" => "Nieprawidłowy wiersz początkowy".into(),
            _ => "Nie można zmienić śledzenia".into(),
        });
        ui.ctx().request_repaint();
    }
    if close {
        ui.ctx().request_repaint();
    } else if let Some(editor) = &mut app.spreadsheet_editor {
        editor.trace = Some(dialog);
    }
}

fn options(
    dialog: &mut TraceDialog,
    ui: &mut Ui,
    wb: &Workbench,
    label: &str,
    trace: &geo_app_core::spreadsheet::SpreadsheetTrace,
    action: &mut Option<Action>,
) {
    let mut send = |option| *action = Some(Action::Option(label.to_owned(), option));
    if let Some(row) = number(
        ui,
        "Wiersz początkowy",
        &mut dialog.start_row,
        trace.row1 + 1,
    ) {
        send(TraceOption::StartRow(row));
    }
    let mut limit = trace.row_limit;
    if ui.checkbox(&mut limit, "Limit wierszy").changed() {
        send(TraceOption::RowLimit(limit));
    }
    if limit {
        if let Some(rows) = number(ui, "Liczba wierszy", &mut dialog.rows, trace.rows) {
            send(TraceOption::Rows(rows));
        }
    }
    let mode = wb
        .construction()
        .id(label)
        .and_then(|id| trace_mode(wb, id));
    for (copy, text, possible) in [
        (false, "Wartości", mode != Some(TraceMode::Copy)),
        (true, "Kopie obiektu", mode != Some(TraceMode::Values)),
    ] {
        let radio = eframe::egui::RadioButton::new(trace.copy == copy, text);
        if ui.add_enabled(possible, radio).clicked() && trace.copy != copy {
            send(TraceOption::Copy(copy));
        }
    }
    for (value, text, option) in [
        (
            trace.show_label,
            "Pokaż nagłówki",
            TraceOption::ShowLabel as fn(bool) -> TraceOption,
        ),
        (trace.trace_list, "Zbieraj w liście", TraceOption::TraceList),
        (
            trace.column_reset,
            "Nowa kolumna po każdym przeciągnięciu",
            TraceOption::ColumnReset,
        ),
    ] {
        let mut on = value;
        if ui.checkbox(&mut on, text).changed() {
            send(option(on));
        }
    }
    ui.horizontal(|ui| {
        if ui.button("Wyczyść ślad").clicked() {
            *action = Some(Action::Erase(label.to_owned()));
        }
        if ui.button("Usuń śledzenie").clicked() {
            *action = Some(Action::Remove(label.to_owned()));
        }
    });
}

/// A number that counts once the field loses the focus.
fn number(ui: &mut Ui, title: &'static str, text: &mut String, value: i32) -> Option<u16> {
    ui.horizontal(|ui| {
        ui.label(title);
        let mut shown = if text.is_empty() {
            value.to_string()
        } else {
            text.clone()
        };
        let response = ui.add(TextEdit::singleline(&mut shown).desired_width(60.0));
        response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, title));
        if response.changed() {
            *text = shown;
        }
        if !response.lost_focus() || text.is_empty() {
            return None;
        }
        let entered = text.trim().parse().unwrap_or(0);
        text.clear();
        (i32::from(entered) != value).then_some(entered)
    })
    .inner
}
