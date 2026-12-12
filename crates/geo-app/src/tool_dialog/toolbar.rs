//! The dialog that changes the toolbar.

use crate::app::App;
use crate::theme;
use crate::tool_icons;
use eframe::egui::{self, vec2, Align2, FontId, Response, Sense, Ui};
use geo_app_core::dock;
use geo_app_core::text::{self, Label};
use geo_app_core::toolbar::customize::{Customize, Node, VIEWS};
use geo_app_core::toolbar::{
    definition::{ANALYSIS_PANEL, PROBABILITY_PANEL, SEPARATOR},
    item,
};
use std::borrow::Cow;

pub(super) const CUSTOMIZE: &str = "Dostosuj pasek narzędzi…";
const ROW: f32 = 26.0;
const LIST: f32 = 300.0;

fn view_name(view: Option<i32>) -> &'static str {
    match view {
        Some(dock::SPREADSHEET) => "Arkusz",
        Some(dock::CAS) => "CAS",
        Some(PROBABILITY_PANEL) => "Kalkulator prawdopodobieństwa",
        Some(ANALYSIS_PANEL) => "Analiza danych",
        _ => "Ogólny",
    }
}

fn mode_name(app: &App, mode: i32) -> Cow<'static, str> {
    if mode == SEPARATOR {
        return "Separator".into();
    }
    match item(mode, app.wb.custom_tools()) {
        Some(item) => crate::toolbar::caption(app, item),
        None => format!("Niedostępne narzędzie {mode}").into(),
    }
}

/// A row with the icon and the name of a mode.
fn row(app: &App, ui: &mut Ui, mode: i32, indent: f32, selected: bool) -> Response {
    let size = vec2(ui.available_width(), ROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let name = mode_name(app, mode);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, name.as_ref())
    });
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if selected {
        painter.rect_filled(rect, 0.0, theme::SELECTED_ROW);
    } else if response.hovered() {
        painter.rect_filled(rect, 0.0, theme::HOVER_ROW);
    }
    let left = rect.left_center() + vec2(indent, 0.0);
    if let Some(item) = item(mode, app.wb.custom_tools()) {
        tool_icons::paint_item(
            &painter,
            app.wb.custom_tools(),
            item,
            left + vec2(14.0, 0.0),
            9.0,
        );
    }
    painter.text(
        left + vec2(32.0, 0.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(14.0),
        theme::TEXT,
    );
    response
}

/// Returns whether the dialog is done.
pub(super) fn show(app: &mut App, ui: &mut Ui, customize: &mut Customize) -> bool {
    ui.heading("Dostosuj pasek narzędzi");
    let mut view = customize.view();
    ui.horizontal(|ui| {
        let caption = ui.label("Pasek widoku");
        egui::ComboBox::from_id_salt("toolbar view")
            .selected_text(view_name(view))
            .show_ui(ui, |ui| {
                for other in VIEWS {
                    ui.selectable_value(&mut view, other, view_name(other));
                }
            })
            .response
            .labelled_by(caption.id);
    });
    if view != customize.view() {
        customize.show(&app.wb, view);
    }
    let (mut insert, mut remove, mut up, mut down) = (false, false, false, false);
    ui.columns(2, |sides| {
        let [left, right] = sides else {
            return;
        };
        left.strong("Pasek narzędzi");
        egui::ScrollArea::vertical()
            .id_salt("toolbar menus")
            .max_height(LIST)
            .auto_shrink([false, true])
            .show(left, |ui| tree(app, ui, customize));
        left.horizontal_wrapped(|ui| {
            up = ui.button("W górę").clicked();
            down = ui.button("W dół").clicked();
            remove = ui.button("Usuń >").clicked();
        });
        right.strong("Narzędzia");
        egui::ScrollArea::vertical()
            .id_salt("unused tools")
            .max_height(LIST)
            .auto_shrink([false, true])
            .show(right, |ui| unused(app, ui, customize));
        insert = right.button("< Wstaw").clicked();
    });
    if insert {
        customize.insert();
    } else if remove {
        customize.remove();
    } else if up || down {
        customize.shift(up);
    }
    if let Some(error) = &customize.error {
        ui.colored_label(theme::ERROR, error);
    }
    ui.separator();
    let mut close = false;
    ui.horizontal(|ui| {
        if ui.button("Przywróć domyślny pasek narzędzi").clicked() {
            customize.reset(&app.wb);
        }
        if ui.button("Zastosuj").clicked() {
            customize.apply(app);
        }
        close = ui.button(text::label(Label::Close)).clicked();
    });
    close
}

fn tree(app: &App, ui: &mut Ui, customize: &mut Customize) {
    ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
    for node in customize.rows() {
        let selected = customize.selected() == node;
        match node {
            Node::Root => {
                if ui.selectable_label(selected, "Pasek").clicked() {
                    customize.select(node);
                }
            }
            Node::Menu(at) => {
                let menu = &customize.menus()[at];
                let (first, expanded) = (menu.modes.first().copied(), menu.expanded);
                ui.horizontal(|ui| {
                    ui.push_id(at, |ui| {
                        let arrow = ui.small_button(if expanded { "-" } else { "+" });
                        let name = format!("Grupa {}", at + 1);
                        arrow.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, name.as_str())
                        });
                        if arrow.clicked() {
                            customize.toggle(at);
                        }
                        let mode = first.unwrap_or(SEPARATOR);
                        if row(app, ui, mode, 0.0, selected).clicked() {
                            customize.select(node);
                        }
                    });
                });
            }
            Node::Entry(menu, at) => {
                let mode = customize.menus()[menu].modes[at];
                let response = ui
                    .push_id((menu, at), |ui| row(app, ui, mode, 34.0, selected))
                    .inner;
                if response.clicked() {
                    customize.select(node);
                }
            }
        }
    }
}

fn unused(app: &App, ui: &mut Ui, customize: &mut Customize) {
    ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
    let mut chosen = None;
    for (at, &mode) in customize.unused().iter().enumerate() {
        let response = ui
            .push_id(at, |ui| row(app, ui, mode, 0.0, customize.is_chosen(at)))
            .inner;
        if response.clicked() {
            chosen = Some(at);
        }
    }
    if let Some(at) = chosen {
        let also = ui.input(|i| i.modifiers.command || i.modifiers.shift);
        customize.choose(at, also);
    }
}
