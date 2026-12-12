//! The menus of the spreadsheet modes and the dialog that makes an object.

use crate::{theme, App};
use eframe::egui::{Button, Id, Modal, Role, TextEdit, Ui, WidgetInfo};
use geo_app_core::spreadsheet::{can_create_from_ranges, AutoFunction, CreateKind};

pub(crate) fn create_name(kind: CreateKind) -> &'static str {
    match kind {
        CreateKind::List => "Lista",
        CreateKind::ListOfPoints => "Lista punktów",
        CreateKind::Matrix => "Macierz",
        CreateKind::TableText => "Tabela",
        CreateKind::PolyLine => "Łamana",
    }
}

pub(crate) fn function_name(function: AutoFunction) -> &'static str {
    match function {
        AutoFunction::Sum => "Suma",
        AutoFunction::Mean => "Średnia",
        AutoFunction::Count => "Liczba elementów",
        AutoFunction::Max => "Maksimum",
        AutoFunction::Min => "Minimum",
    }
}

/// `OneVarStats`, `TwoVarStats` and `MultiVarStats` of the reference.
pub(crate) fn analysis_name(mode: geo_app_core::toolbar::AnalysisMode) -> &'static str {
    use geo_app_core::toolbar::AnalysisMode;
    match mode {
        AnalysisMode::OneVariable => "Analiza Jednej Zmiennej",
        AnalysisMode::TwoVariable => "Analiza Regresji Dwóch Zmiennych",
        AnalysisMode::MultipleVariable => "Analiza Wielu Zmiennych",
    }
}

pub(super) fn named(response: &eframe::egui::Response, title: &'static str) {
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
}

pub(super) fn menus(app: &mut App, ui: &mut Ui) {
    let Some(editor) = &app.spreadsheet_editor else {
        return;
    };
    let create = ui.menu_button("{ }", |ui| {
        let mut chosen = None;
        let ranges = editor.ranges().collect::<Vec<_>>();
        for kind in CreateKind::ALL {
            let possible = can_create_from_ranges(app.wb.construction(), &ranges, kind);
            if ui
                .add_enabled(possible, Button::new(create_name(kind)))
                .clicked()
            {
                chosen = Some(kind);
                ui.close();
            }
        }
        chosen
    });
    named(&create.response, "Utwórz obiekt z komórek");
    let function = ui.menu_button("Σ", |ui| {
        let mut chosen = None;
        for function in AutoFunction::ALL {
            if ui.button(function_name(function)).clicked() {
                chosen = Some(function);
                ui.close();
            }
        }
        chosen
    });
    named(&function.response, "Funkcje zakresu");
    if let Some(kind) = create.inner.flatten() {
        app.open_spreadsheet_create(kind);
        ui.ctx().request_repaint();
    }
    if let Some(function) = function.inner.flatten() {
        let shift = ui.input(|input| input.modifiers.shift);
        app.run_spreadsheet_function(function, shift);
        ui.ctx().request_repaint();
    }
}

pub(super) fn dialog(app: &mut App, ui: &Ui) {
    let Some(dialog) = app
        .spreadsheet_editor
        .as_mut()
        .and_then(|editor| editor.create.as_mut())
    else {
        return;
    };
    let response = Modal::new(Id::unique("spreadsheet-create")).show(ui.ctx(), |ui| {
        ui.heading(create_name(dialog.kind));
        let caption = ui.label("Nazwa");
        ui.add(TextEdit::singleline(&mut dialog.name).desired_width(200.0))
            .labelled_by(caption.id);
        let options = &mut dialog.options;
        ui.radio_value(&mut options.by_value, false, "Obiekt zależny");
        ui.radio_value(&mut options.by_value, true, "Obiekt swobodny");
        match dialog.kind {
            CreateKind::List => {
                ui.radio_value(&mut options.by_column, false, "Kolejność wierszami");
                ui.radio_value(&mut options.by_column, true, "Kolejność kolumnami");
            }
            CreateKind::ListOfPoints | CreateKind::PolyLine => {
                ui.radio_value(&mut options.right_to_left, false, "X -> Y");
                ui.radio_value(&mut options.right_to_left, true, "Y <- X");
            }
            CreateKind::Matrix | CreateKind::TableText => {
                ui.checkbox(&mut options.transpose, "Transponuj");
            }
        }
        if let Some(error) = &dialog.error {
            ui.colored_label(theme::ERROR, error);
        }
        ui.horizontal(|ui| (ui.button("OK").clicked(), ui.button("Anuluj").clicked()))
            .inner
    });
    let (ok, cancel) = response.inner;
    if ok {
        app.confirm_spreadsheet_create();
        ui.ctx().request_repaint();
    } else if cancel || response.should_close() {
        if let Some(editor) = &mut app.spreadsheet_editor {
            editor.create = None;
        }
        ui.ctx().request_repaint();
    }
}
