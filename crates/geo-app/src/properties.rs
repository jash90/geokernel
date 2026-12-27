//! The keyboard-accessible properties inspector.

use crate::App;
use eframe::egui::{self, ComboBox, Id, Key, LayerId, Modal, Modifiers, TextEdit, Ui};
use geo_app_core::fill::{FillImage, PresetImage, PRESET_IMAGES};
use geo_app_core::properties::{ConicForms, EditError, Field, Input, Tab, CONIC_EQUATIONS};
use geo_kernel::Id as ObjectId;

pub(crate) const TITLE: &str = "Właściwości obiektu";

pub(crate) fn canvas_id() -> Id {
    Id::unique("properties_canvas_focus")
}

pub(crate) fn tab_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Basic => "Podstawowe",
        Tab::Text => "Tekst",
        Tab::Slider => "Suwak",
        Tab::Color => "Kolor",
        Tab::Style => "Styl",
        Tab::Position => "Położenie",
        Tab::Algebra => "Algebra",
        Tab::Advanced => "Zaawansowane",
        Tab::Scripting => "Skrypty",
    }
}

pub(crate) fn show(app: &mut App, root: &Ui) {
    let ctx = root.ctx();
    let Some(mut dialog) = app.properties.take() else {
        return;
    };
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        ctx.memory_mut(|m| m.request_focus(canvas_id()));
        return;
    }
    let Some(id) = app.wb.construction().id(dialog.primary()) else {
        ctx.memory_mut(|m| m.request_focus(canvas_id()));
        return;
    };
    let modal = Modal::new(Id::unique("object_properties"));
    let layer = modal.area.layer();
    let response = modal.show(ctx, |ui| {
        ctx.accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(egui::accesskit::Role::Dialog);
            node.set_label(TITLE);
        });
        ui.set_width(430.0_f32.min(ctx.content_rect().width() - 32.0).max(100.0));
        ui.heading(TITLE);
        if dialog.targets().len() == 1 {
            ui.label(dialog.primary());
        } else {
            ui.label(format!("Wybrane obiekty: {}", dialog.targets().len()));
        }
        let mut next_tab = dialog.tab;
        let tabs = dialog.fields.iter().fold(0u16, |tabs, field| {
            tabs | (1 << field.tab_for(app.wb.construction(), id) as u8)
        });
        ui.horizontal_wrapped(|ui| {
            let ctx = ui.ctx().clone();
            ctx.accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(egui::accesskit::Role::TabList);
            });
            for tab in Tab::ALL {
                let scripts = tab == Tab::Scripting && dialog.targets().len() == 1;
                if !scripts && tabs & (1 << tab as u8) == 0 {
                    continue;
                }
                let selected = dialog.tab == tab;
                let response = ui.selectable_label(selected, tab_label(tab));
                ctx.accesskit_node_builder(response.id, |node| {
                    node.set_role(egui::accesskit::Role::Tab);
                    node.set_selected(selected);
                });
                if response.clicked() {
                    next_tab = tab;
                }
            }
        });
        ui.separator();
        let previous_draft = dialog.draft.take();
        let mut blurred = None;
        let mut changes = Vec::new();
        let mut picture = None;
        let uses_dynamic_caption = dialog.tab == Tab::Basic
            && app.wb.property_value(id, Field::UseDynamicCaption) == "true";
        let conic_forms = (dialog.tab == Tab::Algebra
            && dialog.fields.contains(&Field::ConicEquation))
        .then(|| {
            let c = app.wb.construction();
            let ids = dialog.targets().iter().filter_map(|label| c.id(label));
            ConicForms::for_selection(c, ids)
        });
        // What this frame edits is for the part chosen before it.
        let parts = dialog.chart_part(app.wb.construction(), dialog.tab);
        let part = parts.map_or(0, |(part, _)| part);
        let mut next_part = part;
        // each object's window starts at the top of its tabs
        egui::ScrollArea::vertical()
            .id_salt((dialog.tab as u8, id))
            .max_height((ctx.content_rect().height() - 155.0).clamp(55.0, 540.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for &field in &dialog.fields {
                    if field.tab_for(app.wb.construction(), id) != dialog.tab
                        || field == Field::DynamicCaption && !uses_dynamic_caption
                    {
                        continue;
                    }
                    // A button only takes a picture. Keep the chooser and
                    // hide the pattern list even when another object is first.
                    if field == Field::FillType
                        && dialog.targets().iter().any(|label| {
                            let c = app.wb.construction();
                            c.id(label)
                                .is_some_and(|id| c.kind(id) == geo_kernel::Kind::Button)
                        })
                    {
                        let current = geo_app_core::fill::image(
                            app.wb.construction(),
                            app.wb.saved_style(dialog.primary()),
                            id,
                        );
                        let choose = ui
                            .horizontal(|ui| {
                                picture = preset_menu(ui, current.as_ref());
                                ui.button("Wybierz obraz…").clicked()
                            })
                            .inner;
                        if let Some(path) =
                            fill_image_picker(ui, choose, false, &mut dialog.fill_image_path)
                        {
                            picture = Some(Picture::File(path));
                        }
                        continue;
                    }
                    let mut value = app.wb.chart_part_value(id, field, part);
                    let condition_controls_visibility = field == Field::Visible
                        && !app.wb.property_value(id, Field::Condition).is_empty();
                    let caption_is_read_only = field == Field::Caption && uses_dynamic_caption;
                    let result = ui.add_enabled_ui(
                        !condition_controls_visibility && !caption_is_read_only,
                        |ui| {
                            ui.push_id(field, |ui| {
                                if let Some(forms) = conic_forms
                                    .as_ref()
                                    .filter(|_| field == Field::ConicEquation)
                                {
                                    return ui
                                        .horizontal(|ui| {
                                            let label = ui.label(field.label());
                                            let current = value.parse::<usize>().unwrap_or(0);
                                            let shown = forms
                                                .allows(current)
                                                .then(|| (current, CONIC_EQUATIONS[current]));
                                            choice_input(
                                                ui,
                                                label.id,
                                                shown,
                                                forms.choices(),
                                                &mut value,
                                            )
                                        })
                                        .inner;
                                }
                                if field == Field::DynamicCaption {
                                    return dynamic_caption(ui, &app.wb, &mut value);
                                }
                                if field == Field::FillSymbol && fill_symbol_picker(ui, &mut value)
                                {
                                    return true;
                                }
                                field_input(
                                    ui,
                                    field,
                                    field.input_for(app.wb.construction(), id),
                                    field.label_for(app.wb.construction(), id),
                                    &mut value,
                                    previous_draft.as_ref(),
                                    &mut dialog.draft,
                                )
                            })
                            .inner
                        },
                    );
                    if field == Field::FillType {
                        let image = value.parse::<u8>().ok()
                            == Some(geo_kernel::kernel::appearance::FillStyle::IMAGE);
                        let choose = image && (result.inner || ui.button("Zmień obraz…").clicked());
                        if let Some(file) =
                            fill_image_picker(ui, choose, result.inner, &mut dialog.fill_image_path)
                        {
                            picture = Some(Picture::File(file));
                        }
                        if choose {
                            continue;
                        }
                    }
                    if result.inner {
                        if previous_draft
                            .as_ref()
                            .is_some_and(|(active, _)| *active == field)
                        {
                            blurred = Some((field, value));
                        } else {
                            changes.push((field, value));
                        }
                    }
                }
                if let Some((_, count)) = parts {
                    let pie = app.wb.construction().kind(id) == geo_kernel::Kind::PieChart;
                    next_part = crate::part_chooser::show(ui, pie, count, part);
                }
                if dialog.tab == Tab::Scripting && dialog.targets().len() == 1 {
                    crate::script_editor::show(app, ui, dialog.primary());
                }
            });
        let mut edits = blurred.into_iter().chain(changes).peekable();
        if edits.peek().is_some() {
            dialog.error = None;
        }
        for (field, value) in edits {
            let error = if parts.is_some() && field.is_of_chart_parts() {
                app.wb
                    .edit_chart_part(dialog.targets(), field, &value, part)
                    .err()
            } else {
                let view = app.view.as_ref().map(|(_, view)| view);
                app.wb
                    .edit_property(dialog.targets(), field, &value, view)
                    .err()
            };
            if error.is_none() && field == Field::Name {
                if let Some(name) = value.split_whitespace().next() {
                    dialog.retarget(name);
                }
            }
            if error.is_none()
                && matches!(
                    field,
                    Field::Name
                        | Field::Definition
                        | Field::TextContent
                        | Field::Anchor
                        | Field::TextLatex
                        | Field::FillType
                        | Field::ShowOnAxis
                        | Field::Visible
                        | Field::Condition
                        | Field::ListAsCombo
                        | Field::ButtonFixedSize
                        | Field::Absolute
                        | Field::CenterImage
                )
            {
                app.wb.refresh_properties(&mut dialog);
            }
            dialog.error = dialog.error.or(error);
            ctx.request_repaint();
        }
        if let Some(picture) = picture {
            let result = match picture {
                Picture::File(path) => crate::app::read_image(&path)
                    .map_err(|_| EditError::InvalidValue)
                    .and_then(|bytes| app.wb.set_fill_image(dialog.targets(), part, bytes)),
                Picture::Preset(icon) => app.wb.set_fill_preset(dialog.targets(), part, icon),
            };
            if result.is_ok() {
                dialog.fill_image_path = None;
                app.wb.refresh_properties(&mut dialog);
            }
            dialog.error = result.err();
            ctx.request_repaint();
        }
        if next_part != part {
            dialog.choose_chart_part(next_part);
            dialog.fill_image_path = None;
            dialog.draft = None;
            app.wb.refresh_properties(&mut dialog);
        }
        if next_tab != dialog.tab {
            dialog.fill_image_path = None;
            dialog.tab = next_tab;
            dialog.draft = None;
        }
        if let Some(error) = dialog.error {
            ui.label(match error {
                EditError::SelectionTooLarge => "Wybór jest zbyt duży dla tej zmiany.",
                EditError::MissingTarget => "Wybrany obiekt został usunięty.",
                EditError::InvalidValue => "Nieprawidłowa wartość.",
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(app.wb.can_undo(), egui::Button::new("Cofnij zmianę"))
                .clicked()
            {
                if app.undo() {
                    dialog.draft = None;
                    dialog.fill_image_path = None;
                    app.wb.refresh_properties(&mut dialog);
                }
                ctx.request_repaint();
            }
            if ui
                .add_enabled(app.wb.can_redo(), egui::Button::new("Ponów zmianę"))
                .clicked()
            {
                if app.redo() {
                    dialog.draft = None;
                    dialog.fill_image_path = None;
                    app.wb.refresh_properties(&mut dialog);
                }
                ctx.request_repaint();
            }
            ui.button("Zamknij").clicked()
        })
        .inner
    });
    append_to_scene(ctx, root.layer_id(), layer);
    if response.inner {
        ctx.memory_mut(|m| m.request_focus(canvas_id()));
    } else {
        app.properties = Some(dialog);
    }
}

enum Picture {
    File(std::path::PathBuf),
    Preset(Option<&'static PresetImage>),
}

/// The first cell of FillingPanelD's icon grid removes the current picture.
fn preset_menu(ui: &mut Ui, current: Option<&FillImage>) -> Option<Picture> {
    const LABELS: [&str; PRESET_IMAGES.len()] = [
        "Odtwórz",
        "Wstrzymaj",
        "Zatrzymaj",
        "Przewiń wstecz",
        "Przewiń do przodu",
        "Poprzedni",
        "Następny",
        "Zapętl",
        "Odtwórz ponownie",
        "Cofnij",
        "Ponów",
        "Strzałka w górę",
        "Strzałka w dół",
        "Strzałka w lewo",
        "Strzałka w prawo",
        "Minus",
        "Plus",
        "Znacznik wyboru",
        "Krzyżyk",
        "Pomniejsz",
        "Powiększ",
        "Dopasuj do widoku",
        "Wyśrodkuj widok",
        "Pomoc",
        "Ustawienia",
    ];
    let active = match current {
        Some(FillImage::Internal(path)) => PRESET_IMAGES.iter().find(|icon| icon.path == path),
        _ => None,
    };
    if let Some(asset) = active.and_then(PresetImage::asset) {
        let (_, rect) = ui.allocate_space(egui::Vec2::splat(24.0));
        crate::draw::paint_button_picture(
            ui.painter(),
            rect,
            &asset,
            0.0,
            Some(ui.visuals().text_color()),
        );
    }
    let response = ui.button("Wybierz ikonę…");
    let mut selected = None;
    egui::Popup::menu(&response).show(|ui| {
        egui::Grid::new("button_presets")
            .spacing([2.0, 2.0])
            .show(ui, |ui| {
                let empty = std::iter::once(("Usuń obraz", None));
                let icons = LABELS.into_iter().zip(PRESET_IMAGES.iter().map(Some));
                for (index, (label, icon)) in empty.chain(icons).enumerate() {
                    let chosen = match icon {
                        None => current.is_none(),
                        Some(icon) => active.is_some_and(|item| item.path == icon.path),
                    };
                    let response =
                        ui.add_sized([32.0, 32.0], egui::Button::new("").selected(chosen));
                    response.widget_info(|| {
                        let description = if icon.is_some() {
                            format!("Ikona „{label}”")
                        } else {
                            label.to_owned()
                        };
                        egui::WidgetInfo::labeled(egui::Role::Button, true, description)
                    });
                    let fg = ui.style().interact_selectable(&response, chosen).fg_stroke;
                    let rect = response.rect.shrink(4.0);
                    if let Some(asset) = icon.and_then(PresetImage::asset) {
                        crate::draw::paint_button_picture(
                            ui.painter(),
                            rect,
                            &asset,
                            0.0,
                            Some(fg.color),
                        );
                    } else {
                        ui.painter().circle_stroke(rect.center(), 9.0, fg);
                        let half = egui::vec2(6.4, -6.4);
                        ui.painter()
                            .line_segment([rect.center() - half, rect.center() + half], fg);
                    }
                    if response.on_hover_text(label).clicked() {
                        selected = Some(Picture::Preset(icon));
                        ui.close();
                    }
                    if index % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
    });
    selected
}

fn fill_image_picker(
    ui: &mut Ui,
    choose: bool,
    changed: bool,
    pending: &mut Option<String>,
) -> Option<std::path::PathBuf> {
    let mut picture = None;
    if choose {
        use crate::chooser::{choose, Chooser, Chosen};
        match choose(Chooser::Image(None)) {
            Chosen::Files(files) => picture = files.into_iter().next(),
            Chosen::Cancelled => *pending = None,
            Chosen::NotAsked => *pending = Some(String::new()),
        }
    } else if changed {
        *pending = None;
    }
    if let Some(path) = pending {
        let label = ui.label("Plik wypełnienia");
        let input = ui.text_edit_singleline(path).labelled_by(label.id);
        let submit = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let cancel = ui
            .horizontal(|ui| {
                let ready = !path.trim().is_empty();
                if ui
                    .add_enabled(ready, egui::Button::new("Wczytaj obraz"))
                    .clicked()
                    || (ready && submit)
                {
                    picture = Some(std::path::PathBuf::from(path.trim()));
                }
                ui.button("Anuluj wybór").clicked()
            })
            .inner;
        if cancel {
            *pending = None;
        }
    }
    picture
}

fn dynamic_caption(
    ui: &mut Ui,
    wb: &geo_app_core::workbench::Workbench,
    value: &mut String,
) -> bool {
    let c = wb.construction();
    let mut changed = false;
    ui.horizontal(|ui| {
        let label = ui.label(Field::DynamicCaption.label());
        ComboBox::from_id_salt("caption_text")
            .selected_text(if value.is_empty() {
                "Brak tekstu"
            } else {
                value.as_str()
            })
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(value.is_empty(), "Brak tekstu")
                    .clicked()
                {
                    value.clear();
                    changed = true;
                }
                for id in wb
                    .object_ids()
                    .filter(|&id| c.kind(id) == geo_kernel::Kind::Text)
                {
                    let text = c.label(id);
                    if ui.selectable_label(value == text, text).clicked() {
                        text.clone_into(value);
                        changed = true;
                    }
                }
            })
            .response
            .labelled_by(label.id);
    });
    changed
}

/// Egui flattens separately painted layers into a fresh buffer each frame.
/// With the entire scene already in that buffer, appending even one dialog
/// shape would double its allocation. Preserve the modal's input layer but
/// append its paint to the scene when nothing needs to draw between them.
pub(crate) fn append_to_scene(ctx: &egui::Context, scene: LayerId, modal: LayerId) {
    if ctx.layer_transform_to_global(scene).is_some()
        || ctx.layer_transform_to_global(modal).is_some()
    {
        return;
    }
    let layers: Vec<_> = ctx.memory(|m| {
        m.layer_ids()
            .filter(|layer| {
                *layer != scene
                    && *layer != modal
                    && (scene.order..=modal.order).contains(&layer.order)
            })
            .collect()
    });
    ctx.graphics_mut(|graphics| {
        if layers
            .iter()
            .any(|&layer| graphics.get(layer).is_some_and(|list| !list.is_empty()))
        {
            return;
        }
        let mut shapes = std::mem::take(graphics.entry(modal));
        let target = graphics.entry(scene);
        for index in 0..shapes.next_idx().0 {
            shapes.mutate_shape(egui::layers::ShapeIdx(index), |shape| {
                let paint = std::mem::replace(&mut shape.shape, egui::Shape::Noop);
                let index = target.add(shape.clip_rect, paint);
                target.mutate_shape(index, |target| {
                    target.transform_after_tessellation = shape.transform_after_tessellation;
                });
            });
        }
    });
}

pub(crate) fn fill_symbols() -> impl Iterator<Item = char> {
    // FillingPanelD.buildInsertUnicodeButton.
    (0x2660..0x2670)
        .chain(0x2654..0x2660)
        .chain(0x2725..0x2728)
        .chain(0x2729..0x2740)
        .chain([u32::from('$'), u32::from('#')])
        .chain(0x2b12..0x2b1a)
        .filter_map(char::from_u32)
}

fn fill_symbol_picker(ui: &mut Ui, value: &mut String) -> bool {
    let response = ui.button("Wybierz symbol");
    let mut selected = None;
    egui::Popup::menu(&response).show(|ui| {
        egui::Grid::new("fill_symbols").show(ui, |ui| {
            for (index, symbol) in fill_symbols().enumerate() {
                let font = crate::theme::fill_symbol_font(ui.ctx(), 16.0, symbol);
                let text = egui::RichText::new(symbol.to_string()).font(font);
                if ui
                    .add_sized([24.0, 24.0], egui::Button::new(text))
                    .clicked()
                {
                    selected = Some(symbol);
                    ui.close();
                }
                if index % 8 == 7 {
                    ui.end_row();
                }
            }
        });
    });
    let Some(symbol) = selected else {
        return false;
    };
    value.clear();
    value.push(symbol);
    true
}

/// One input of a dialog. The answer is whether `value` is a new one.
pub(crate) fn field_input<K: Copy + PartialEq>(
    ui: &mut Ui,
    field: K,
    input: Input,
    label: &str,
    value: &mut String,
    previous_draft: Option<&(K, String)>,
    next_draft: &mut Option<(K, String)>,
) -> bool {
    if matches!(input, Input::Check) {
        let mut checked = value == "true";
        if ui.checkbox(&mut checked, label).changed() {
            *value = checked.to_string();
            return true;
        }
        return false;
    }
    ui.horizontal(|ui| {
        let label = ui.label(label);
        if let Input::Choice(choices) = input {
            let current = value.parse::<usize>().ok();
            let selected = current.and_then(|i| Some((i, *choices.get(i)?)));
            let choices = choices.iter().copied().enumerate();
            return choice_input(ui, label.id, selected, choices, value);
        }
        // Without a draft the field edits the value in place: it is copied
        // only while it has the focus.
        let mut draft = previous_draft
            .filter(|(editing, _)| *editing == field)
            .map(|(_, value)| value.clone());
        let edited = draft.as_mut().unwrap_or(value);
        let multiline = matches!(input, Input::Multiline);
        let editor = if multiline {
            TextEdit::multiline(edited)
                .desired_rows(3)
                .desired_width(230.0)
        } else {
            TextEdit::singleline(edited).desired_width(135.0)
        };
        let response = ui.add(editor.char_limit(2048)).labelled_by(label.id);
        let submit = multiline
            && response.has_focus()
            && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Enter));
        if submit {
            response.surrender_focus();
        }
        if response.has_focus() && !submit {
            *next_draft = Some((field, edited.clone()));
        } else if let Some(draft) = draft {
            if draft != *value {
                *value = draft;
                return true;
            }
        } else if response.lost_focus() && response.changed() {
            return true;
        }
        false
    })
    .inner
}

fn choice_input<'a>(
    ui: &mut Ui,
    label: Id,
    selected: Option<(usize, &str)>,
    choices: impl Iterator<Item = (usize, &'a str)>,
    value: &mut String,
) -> bool {
    let mut chosen = None;
    ComboBox::from_id_salt("choice")
        .selected_text(selected.map_or_else(
            || {
                if value.parse::<usize>().is_err() {
                    value.as_str()
                } else {
                    ""
                }
            },
            |(_, name)| name,
        ))
        .show_ui(ui, |ui| {
            for (i, choice) in choices {
                let active = selected.is_some_and(|(index, _)| index == i);
                if ui.selectable_label(active, choice).clicked() {
                    chosen = Some(i);
                }
            }
        })
        .response
        .labelled_by(label);
    if let Some(chosen) = chosen {
        *value = chosen.to_string();
        return true;
    }
    false
}

pub(crate) fn open(app: &mut App, id: ObjectId) {
    app.open_properties(id);
}
