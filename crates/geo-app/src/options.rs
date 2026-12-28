//! The options dialog: the options of the document and of the program and
//! the default styles.

use crate::properties::{append_to_scene, canvas_id, field_input};
use crate::App;
use eframe::egui::{self, ComboBox, Id, Key as Press, Modal, Modifiers, Ui};
use geo_app_core::defaults;
use geo_app_core::options::{Dialog, Key, Opt, Page, GUI_FONTS};
use geo_app_core::preferences::Preferences;
use geo_app_core::properties::{EditError, Field, Input};
use geo_app_core::window::Bar;

pub(crate) const TITLE: &str = "Opcje";
const NAVIGATION: &str = "Pasek nawigacji";

/// What a page asks for besides a change of one input.
enum Action {
    RestoreStyles,
    ApplyStyles,
    AutoColor(bool),
    SavePreferences,
    RestorePreferences,
}

/// The size of the texts of the menus and dialogs: the chosen one, or else
/// the font size of the document (`FontSettings.getGuiFontSizeSafe`).
pub(crate) fn gui_font_size(app: &App) -> Option<f32> {
    let chosen = Opt::GuiFontSize.code(app.wb.options_for(Opt::GuiFontSize));
    let size = GUI_FONTS.get(chosen)?.parse::<f32>().ok()?;
    let size = if size > 0.0 {
        size
    } else {
        f32::from(Opt::FontSize.size(app.wb.options()))
    };
    // the size of the theme
    (size != 16.0).then_some(size)
}

pub(crate) fn show(app: &mut App, root: &Ui) {
    let ctx = root.ctx();
    let Some(mut dialog) = app.options.take() else {
        return;
    };
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Press::Escape)) {
        ctx.memory_mut(|m| m.request_focus(canvas_id()));
        return;
    }
    let view = dialog.view.filter(|&view| app.wb.shows_view(view));
    let before = app.turn_to(view.unwrap_or(app.wb.active_view()));
    let modal = Modal::new(Id::unique("options"));
    let layer = modal.area.layer();
    let response = modal.show(ctx, |ui| {
        ctx.accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(egui::accesskit::Role::Dialog);
            node.set_label(TITLE);
        });
        ui.set_width(470.0_f32.min(ctx.content_rect().width() - 32.0).max(100.0));
        ui.heading(TITLE);
        let mut next = dialog.page;
        ui.horizontal_wrapped(|ui| {
            for page in Page::ALL {
                if ui
                    .selectable_label(dialog.page == page, page.label())
                    .clicked()
                {
                    next = page;
                }
            }
        });
        crate::views::options_of(app, ui, &mut dialog);
        ui.separator();
        let previous = dialog.draft.take();
        let mut edits = Vec::new();
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt(dialog.page as u8)
            .max_height((ctx.content_rect().height() - 175.0).clamp(55.0, 540.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                page(
                    app,
                    ui,
                    &mut dialog,
                    previous.as_ref(),
                    &mut edits,
                    &mut action,
                );
            });
        // the text left behind comes before what was clicked
        let left = |key: &Key| previous.as_ref().is_some_and(|(active, _)| active == key);
        edits.sort_by_key(|(key, _)| !left(key));
        if !edits.is_empty() || action.is_some() {
            dialog.error = None;
            ctx.request_repaint();
        }
        for (key, value) in edits {
            let error = match key {
                Key::Default(kind, field) => app.wb.set_default(kind, field, &value),
                Key::Border(at) => app.set_view_border(at, &value),
                Key::Ratio => app.set_axes_ratio(&value),
                Key::Option(option) => app.wb.set_option(option, &value),
                Key::Bar(bar) => app.wb.set_bar(bar, &value),
            };
            dialog.error = dialog.error.or(error.err());
        }
        if let Some(action) = action {
            let frame = ui
                .ctx()
                .input(|i| i.viewport().inner_rect.map(|r| r.size()));
            act(app, &mut dialog, action, frame);
        }
        if next != dialog.page {
            dialog.page = next;
            dialog.draft = None;
            dialog.notice = None;
        }
        if let Some(error) = dialog.error {
            ui.label(match error {
                EditError::SelectionTooLarge => "Wybór jest zbyt duży dla tej zmiany.",
                EditError::MissingTarget => "Wybrany obiekt został usunięty.",
                EditError::InvalidValue => "Nieprawidłowa wartość.",
            });
        } else if let Some(notice) = &dialog.notice {
            ui.label(notice);
        }
        ui.separator();
        ui.horizontal(|ui| {
            let undo = egui::Button::new("Cofnij zmianę");
            if ui.add_enabled(app.wb.can_undo(), undo).clicked() {
                if app.undo() {
                    dialog.draft = None;
                }
                ctx.request_repaint();
            }
            let redo = egui::Button::new("Ponów zmianę");
            if ui.add_enabled(app.wb.can_redo(), redo).clicked() {
                if app.redo() {
                    dialog.draft = None;
                }
                ctx.request_repaint();
            }
            ui.button("Zamknij").clicked()
        })
        .inner
    });
    app.turn_to(before);
    append_to_scene(ctx, root.layer_id(), layer);
    if response.inner {
        ctx.memory_mut(|m| m.request_focus(canvas_id()));
    } else {
        app.options = Some(dialog);
    }
}

fn page(
    app: &mut App,
    ui: &mut Ui,
    dialog: &mut Dialog,
    previous: Option<&(Key, String)>,
    edits: &mut Vec<(Key, String)>,
    action: &mut Option<Action>,
) {
    match dialog.page {
        Page::Defaults => return styles(app, ui, dialog, previous, edits, action),
        Page::Graphics => {
            let borders = app.view_borders().unwrap_or_default();
            // A view that follows bounds shows their objects, as the
            // reference's text fields show the min/max object labels.
            let sources = app.wb.view_bounds();
            for (at, label) in ["x min", "x maks", "y min", "y maks"]
                .into_iter()
                .enumerate()
            {
                let key = Key::Border(at);
                let mut value = match sources {
                    Some(bounds) => bounds[[0, 2, 1, 3][at]].to_owned(),
                    None => ((borders[at] * 1e6).round() / 1e6).to_string(),
                };
                ui.push_id(label, |ui| {
                    if field_input(
                        ui,
                        key,
                        Input::Text,
                        label,
                        &mut value,
                        previous,
                        &mut dialog.draft,
                    ) {
                        edits.push((key, value));
                    }
                });
            }
            let mut value = app.camera.map_or_else(String::new, |camera| {
                let ratio = camera.yscale / camera.xscale;
                ((ratio * 1e6).round() / 1e6).to_string()
            });
            let locked = app.axes_ratio_locked();
            ui.push_id("ratio", |ui| {
                if locked {
                    ui.disable();
                }
                let (key, label) = (Key::Ratio, "Stosunek osi (x : y)");
                let draft = &mut dialog.draft;
                if field_input(ui, key, Input::Text, label, &mut value, previous, draft) {
                    edits.push((key, value));
                }
            });
            let mut axes = app.decor.axes;
            if ui.checkbox(&mut axes, "Pokaż osie").changed() {
                app.set_decor_as_step(geo_app_core::app::Decor { axes, ..app.decor });
            }
            let view = app.view_at().panel();
            crate::protocol::navigation_check(app, ui, view, NAVIGATION);
        }
        Page::Spreadsheet => {
            let view = geo_app_core::dock::SPREADSHEET;
            crate::protocol::navigation_check(app, ui, view, NAVIGATION);
        }
        Page::Grid => {
            ui.checkbox(&mut app.decor.grid, "Pokaż siatkę");
        }
        Page::Layout => bars(app, ui, dialog, previous, edits),
        _ => {}
    }
    for &option in Opt::ALL {
        // `OptionsLayoutD` has the check box commented out; the flag is
        // only in the preferences
        if option.page() != dialog.page || option == Opt::IgnoreDocument {
            continue;
        }
        let key = Key::Option(option);
        let mut value = app.wb.option_value(option);
        ui.push_id(option, |ui| {
            if field_input(
                ui,
                key,
                option.input(),
                option.label(),
                &mut value,
                previous,
                &mut dialog.draft,
            ) {
                edits.push((key, value));
            }
        });
    }
    if dialog.page == Page::Program {
        ui.separator();
        let stored = app.preferences.is_some();
        if ui
            .add_enabled(stored, egui::Button::new("Zapisz ustawienia"))
            .on_disabled_hover_text("Program nie ma katalogu na ustawienia.")
            .clicked()
        {
            *action = Some(Action::SavePreferences);
        }
        if ui.button("Przywróć ustawienia domyślne").clicked() {
            *action = Some(Action::RestorePreferences);
        }
    }
}

/// The bars of the window.
fn bars(
    app: &App,
    ui: &mut Ui,
    dialog: &mut Dialog,
    previous: Option<&(Key, String)>,
    edits: &mut Vec<(Key, String)>,
) {
    let shown = app.wb.bars();
    for bar in Bar::ALL {
        let key = Key::Bar(bar);
        let mut value = bar.value(&shown);
        ui.push_id(bar, |ui| {
            let (input, label, draft) = (bar.input(), bar.label(), &mut dialog.draft);
            if field_input(ui, key, input, label, &mut value, previous, draft) {
                edits.push((key, value));
            }
        });
    }
    ui.separator();
}

fn styles(
    app: &mut App,
    ui: &mut Ui,
    dialog: &mut Dialog,
    previous: Option<&(Key, String)>,
    edits: &mut Vec<(Key, String)>,
    action: &mut Option<Action>,
) {
    ui.horizontal(|ui| {
        let label = ui.label("Rodzaj obiektu");
        let name = |kind| {
            defaults::KINDS
                .iter()
                .find(|(known, _)| *known == kind)
                .map_or("", |(_, name)| *name)
        };
        ComboBox::from_id_salt("kind")
            .selected_text(name(dialog.kind))
            .show_ui(ui, |ui| {
                for &(kind, name) in defaults::KINDS {
                    if ui.selectable_label(kind == dialog.kind, name).clicked() {
                        dialog.kind = kind;
                        dialog.draft = None;
                    }
                }
            })
            .response
            .labelled_by(label.id);
    });
    ui.separator();
    let kind = dialog.kind;
    let auto_color = app.wb.default_auto_color(kind);
    if let Some(mut turn) = auto_color {
        if ui.checkbox(&mut turn, "Kolejne kolory").changed() {
            *action = Some(Action::AutoColor(turn));
        }
    }
    let Some(style) = app.wb.defaults().style(kind) else {
        return;
    };
    for field in defaults::fields(kind) {
        if field == Field::Color && auto_color == Some(true) {
            continue;
        }
        let Some(mut value) = defaults::value(style, field) else {
            continue;
        };
        // Only the object dialog can attach an image. Keep an existing
        // image default visible without offering it as a new choice.
        let input = match (field, field.input()) {
            (Field::FillType, Input::Choice(choices))
                if value.parse::<u8>().ok()
                    != Some(geo_kernel::kernel::appearance::FillStyle::IMAGE) =>
            {
                Input::Choice(
                    choices
                        .strip_suffix(&[geo_app_core::properties::IMAGE_FILL])
                        .unwrap_or(choices),
                )
            }
            (_, input) => input,
        };
        let key = Key::Default(kind, field);
        ui.push_id((kind, field), |ui| {
            if field_input(
                ui,
                key,
                input,
                field.label(),
                &mut value,
                previous,
                &mut dialog.draft,
            ) {
                edits.push((key, value));
            }
        });
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let selected = app.wb.selected.is_some() || !app.property_selection.is_empty();
        let apply = egui::Button::new("Zastosuj do wybranych obiektów");
        if ui.add_enabled(selected, apply).clicked() {
            *action = Some(Action::ApplyStyles);
        }
        if ui.button("Przywróć style domyślne").clicked() {
            *action = Some(Action::RestoreStyles);
        }
    });
}

fn act(app: &mut App, dialog: &mut Dialog, action: Action, frame: Option<egui::Vec2>) {
    match action {
        Action::RestoreStyles => app.wb.restore_defaults(),
        Action::AutoColor(on) => app.wb.set_default_auto_color(dialog.kind, on),
        Action::ApplyStyles => {
            let c = app.wb.construction();
            let mut labels: Vec<String> = app.property_selection.iter().cloned().collect();
            // an axis has no style of an object
            let selected = app.wb.selected.filter(|id| id.index() < c.len());
            let selected = selected.map(|id| c.label(id).to_owned());
            labels.extend(selected.filter(|label| !app.property_selection.contains(label)));
            dialog.error = app.wb.apply_defaults(&labels).err();
        }
        Action::SavePreferences => {
            let Some(store) = &app.preferences else {
                return;
            };
            // the size of the window (`<window width height>`)
            let mut preferences = app.wb.preferences();
            if let Some(frame) = frame {
                geo_app_core::preferences::set_window_size(
                    &mut preferences,
                    frame.x.round() as u32,
                    frame.y.round() as u32,
                );
            }
            let saved = store.save(&preferences);
            if saved.is_ok() {
                // a new document starts with them from now on
                app.wb.set_preferences(store.load());
            }
            dialog.notice = Some(match saved {
                Ok(()) => "Ustawienia zapisane.".into(),
                Err(error) => format!("Nie można zapisać ustawień: {error}"),
            });
        }
        Action::RestorePreferences => {
            app.wb.set_decor(app.decor);
            app.wb.restore_options_to_factory();
            if let Some(decor) = app.wb.take_restored_decor() {
                app.decor = decor;
            }
            if let Some(Err(error)) = app
                .preferences
                .as_ref()
                .map(|store| store.save(&Preferences::default()))
            {
                dialog.notice = Some(format!("Nie można zapisać ustawień: {error}"));
            }
        }
    }
    dialog.draft = None;
}
