//! The scripts of an object in its properties: for each event one script,
//! in GGBScript or JavaScript (`ScriptInputDialog`).

use crate::App;
use eframe::egui::{ComboBox, Id, TextEdit, Ui};
use geo_app_core::workbench::{ObjectScript, MAX_SCRIPT_BYTES, SCRIPT_EVENTS};
use geo_kernel::kernel::control::{CHANGE, CLICK, DRAG_END, UPDATE};

/// The script that is being edited: it is kept while the saved one stays as
/// it was, so that undo and another edit of the object show their text.
#[derive(Clone, Default)]
struct Draft {
    label: String,
    event: &'static str,
    saved: String,
    text: String,
    saved_javascript: bool,
    javascript: bool,
    error: Option<String>,
}

fn event_label(event: &str) -> &'static str {
    match event {
        CLICK => "Po kliknięciu",
        UPDATE => "Po aktualizacji",
        DRAG_END => "Po przeciągnięciu",
        CHANGE => "Po zmianie",
        _ => "",
    }
}

/// The editor of the scripts of the object `label`.
pub(crate) fn show(app: &mut App, ui: &mut Ui, label: &str) {
    let Some(id) = app.wb.construction().id(label) else {
        return;
    };
    let offered: Vec<&'static str> = SCRIPT_EVENTS
        .into_iter()
        .filter(|event| app.wb.offers_script(id, event))
        .collect();
    let key = Id::unique("object_script_draft");
    let mut draft = ui
        .data(|data| data.get_temp::<Draft>(key))
        .filter(|draft| draft.label == label && offered.contains(&draft.event))
        .unwrap_or_else(|| Draft {
            label: label.to_owned(),
            event: offered.first().copied().unwrap_or(UPDATE),
            ..Draft::default()
        });
    let mut event = draft.event;
    let name = ui.label("Zdarzenie");
    ComboBox::from_id_salt("script_event")
        .selected_text(event_label(event))
        .show_ui(ui, |ui| {
            for &offer in &offered {
                ui.selectable_value(&mut event, offer, event_label(offer));
            }
        })
        .response
        .labelled_by(name.id);
    if event != draft.event {
        // the text of the event that was shown is applied first
        apply(app, &mut draft);
        if draft.error.is_none() {
            draft.event = event;
            draft.saved.clear();
            draft.text.clear();
            draft.saved_javascript = false;
            draft.javascript = false;
        }
    }
    let (saved_javascript, saved) = match app.wb.object_script(label, draft.event) {
        ObjectScript::Other(text) => (true, text),
        ObjectScript::Ggb(text) => (false, text),
    };
    if draft.saved != saved || draft.saved_javascript != saved_javascript {
        draft.saved = saved.to_owned();
        draft.text = saved.to_owned();
        draft.saved_javascript = saved_javascript;
        draft.javascript = saved_javascript;
        draft.error = None;
    }
    // `ScriptType.getName`: the menu keys `Script` and `JavaScript`
    let language = |javascript: bool| match javascript {
        true => "JavaScript",
        false => "Skrypt",
    };
    let name = ui.label("Język");
    ComboBox::from_id_salt("script_language")
        .selected_text(language(draft.javascript))
        .show_ui(ui, |ui| {
            for javascript in [false, true] {
                ui.selectable_value(&mut draft.javascript, javascript, language(javascript));
            }
        })
        .response
        .labelled_by(name.id);
    if draft.javascript {
        ui.label("Skrypt JavaScript nie jest uruchamiany.");
    }
    let name = ui.label(match draft.javascript {
        true => "Skrypt JavaScript",
        false => "Skrypt GeoGebry",
    });
    ui.add(
        TextEdit::multiline(&mut draft.text)
            .code_editor()
            .char_limit(MAX_SCRIPT_BYTES)
            .desired_rows(6)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(name.id);
    let changed = draft.text != draft.saved || draft.javascript != draft.saved_javascript;
    let button = eframe::egui::Button::new("Zapisz skrypt");
    if ui.add_enabled(changed, button).clicked() {
        apply(app, &mut draft);
    }
    if let Some(error) = &draft.error {
        ui.label(error);
    }
    ui.data_mut(|data| data.insert_temp(key, draft));
}

fn apply(app: &mut App, draft: &mut Draft) {
    if draft.text == draft.saved && draft.javascript == draft.saved_javascript {
        return;
    }
    draft.error = app
        .wb
        .edit_script_as(&draft.label, draft.event, &draft.text, draft.javascript)
        .err()
        .map(|_| "Skryptu nie można zapisać: jest zbyt długi.".to_owned());
}
