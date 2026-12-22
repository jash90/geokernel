//! The bars around the views: the description of the active tool, the input
//! bar across the window with its list of commands, and the sidebar.

use crate::app::{region, App};
use crate::geom::ToEgui;
use crate::{algebra, theme};
use eframe::egui::{self, vec2, Align2, CursorIcon, FontId, Rect, Sense, Stroke, Ui};
use geo_app_core::commands;
use geo_app_core::window::{Edge, InputPlace};

/// The width of the button of the list of commands.
const LIST_BUTTON: f32 = 120.0;
const SIDEBAR: &str = "Układy okna";
const LIST: &str = "Lista poleceń";
const COMMAND_GROUPS: &[(&str, &str)] = &[
    ("algebra", "Algebra"),
    ("function", "Funkcje"),
    ("geometry", "Geometria"),
    ("conic", "Krzywe stożkowe"),
    ("list", "Listy"),
    ("logical", "Logika"),
    ("transformation", "Przekształcenia"),
    ("vector", "Wektory i macierze"),
    ("statistics", "Statystyka"),
    ("probability", "Prawdopodobieństwo"),
    ("charts", "Wykresy"),
    ("spreadsheet", "Arkusz kalkulacyjny"),
    ("text", "Tekst"),
    ("discrete", "Matematyka dyskretna"),
    ("financial", "Finanse"),
    ("optimization", "Optymalizacja"),
    ("scripting", "Skrypty"),
    ("cas", "Obliczenia symboliczne"),
    ("geogebra", "Polecenia GeoGebry"),
    ("english", "Dodatkowe polecenia"),
];

fn command_group(name: &str) -> &'static str {
    use std::{collections::HashMap, sync::LazyLock};
    static GROUPS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
        include_str!("../../../docs/command-matrix.csv")
            .lines()
            .skip(1)
            .filter_map(|line| {
                let mut fields = line.splitn(4, ',');
                Some((fields.next()?, fields.nth(1)?))
            })
            .collect()
    });
    GROUPS.get(name).copied().unwrap_or("english")
}

/// Whether the input row is the last row of the algebra view.
pub(crate) fn input_in_algebra(app: &App) -> bool {
    let bars = app.wb.bars();
    bars.input && bars.input_place == InputPlace::Algebra
}

pub(crate) fn show(app: &mut App, ui: &mut Ui) {
    if let Some(rect) = app.regions.help {
        region(app, ui, rect.egui(), "tool_help", |app, ui| help(app, ui));
    }
    if let Some(rect) = app.regions.input {
        region(app, ui, rect.egui(), "input_bar", input);
    } else if !input_in_algebra(app) {
        // nothing to focus
        app.focus_input = false;
        app.focus_point_definition = false;
    }
    if let Some(rect) = app.regions.sidebar {
        region(app, ui, rect.egui(), "sidebar", sidebar);
    }
}

/// The name of the active tool and what to do with it.
fn help(app: &App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme::TOOLBAR_BG);
    let line = match Edge::of(app.wb.bars().toolbar_position) {
        Edge::Bottom => rect.top() + 0.5,
        _ => rect.bottom() - 0.5,
    };
    painter.hline(rect.x_range(), line, Stroke::new(1.0, theme::BORDER));
    let caption = painter.text(
        rect.left_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        app.tool.caption(),
        FontId::proportional(14.0),
        theme::TEXT,
    );
    painter.text(
        caption.right_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        app.tool.help(),
        FontId::proportional(13.0),
        theme::MUTED,
    );
    let help = format!("{}: {}", app.tool.caption(), app.tool.help());
    ui.interact(rect, ui.scope_id().with("tool_help"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &help));
}

fn input(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, theme::WHITE);
    let mut row = rect;
    if app.wb.bars().commands {
        row.max.x = (rect.right() - LIST_BUTTON).max(rect.left());
        command_list(app, ui, Rect::from_min_max(row.right_top(), rect.max));
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("input_row")
            .max_rect(row)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(row.intersect(ui.clip_rect()));
    algebra::input_row(
        app,
        &mut child,
        rect.height().min(algebra::bar_height(ui.ctx())),
    );
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, theme::BORDER),
    );
}

/// The button of the list of commands and the list: a choice goes to the
/// cursor of the input row.
fn command_list(app: &mut App, ui: &mut Ui, rect: Rect) {
    let mut rect = rect.shrink2(vec2(6.0, 8.0));
    rect.max.y = rect.max.y.min(rect.min.y + 30.0);
    let caption = egui::RichText::new(LIST).size(14.0);
    let button = egui::Button::new(caption).wrap_mode(egui::TextWrapMode::Extend);
    let button = ui.put(rect, button);
    let filter = egui::Id::unique("command_list_filter");
    let category = filter.with("category");
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(240.0);
            let mut text = ui
                .data(|data| data.get_temp::<String>(filter))
                .unwrap_or_default();
            let caption = ui.label("Szukaj");
            if ui
                .text_edit_singleline(&mut text)
                .labelled_by(caption.id)
                .changed()
            {
                ui.data_mut(|data| data.insert_temp(filter, text.clone()));
            }
            let mut selected = ui
                .data(|data| data.get_temp::<usize>(category))
                .unwrap_or(0);
            let names: Vec<_> = commands::matching(&text).collect();
            let group_label = if selected == 0 {
                "Wszystkie polecenia"
            } else {
                COMMAND_GROUPS[selected - 1].1
            };
            egui::CollapsingHeader::new(format!("Kategoria: {group_label}"))
                .id_salt(category)
                .show(ui, |ui| {
                    if selected != 0 {
                        ui.selectable_value(&mut selected, 0, "Wszystkie polecenia");
                    }
                    for (index, &(key, label)) in COMMAND_GROUPS.iter().enumerate() {
                        if names.iter().any(|name| command_group(name) == key) {
                            ui.selectable_value(&mut selected, index + 1, label);
                        }
                    }
                });
            ui.data_mut(|data| data.insert_temp(category, selected));
            let names: Vec<_> = names
                .into_iter()
                .filter(|name| {
                    selected == 0 || command_group(name) == COMMAND_GROUPS[selected - 1].0
                })
                .collect();
            let height = ui.spacing().interact_size.y;
            egui::ScrollArea::vertical().max_height(260.0).show_rows(
                ui,
                height,
                names.len(),
                |ui, rows| {
                    for name in &names[rows] {
                        if ui.button(*name).clicked() {
                            app.insert_command(name);
                            ui.data_mut(|data| data.remove::<String>(filter));
                            ui.close();
                        }
                    }
                },
            );
        });
}

/// A slim bar; it opens the list of the perspectives.
fn sidebar(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let enabled = !app.modal();
    let response = ui
        .interact(rect, ui.scope_id().with("sidebar"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, SIDEBAR));
    let painter = ui.painter_at(rect);
    let fill = match response.hovered() {
        true => theme::HOVER_ROW,
        false => theme::TOOLBAR_BG,
    };
    painter.rect_filled(rect, 0.0, fill);
    let east = app.wb.bars().sidebar_east;
    let (side, towards) = match east {
        true => (rect.left() + 0.5, -1.0),
        false => (rect.right() - 0.5, 1.0),
    };
    painter.vline(side, rect.y_range(), Stroke::new(1.0, theme::BORDER));
    let c = rect.center();
    painter.add(egui::Shape::convex_polygon(
        vec![
            c + vec2(3.0 * towards, 0.0),
            c + vec2(-3.0 * towards, -6.0),
            c + vec2(-3.0 * towards, 6.0),
        ],
        theme::ICON,
        Stroke::NONE,
    ));
    if enabled {
        egui::Popup::menu(&response.on_hover_text(SIDEBAR))
            .align(match east {
                true => egui::RectAlign::LEFT_START,
                false => egui::RectAlign::RIGHT_START,
            })
            .show(|ui| {
                ui.set_min_width(180.0);
                // `PerspectivePanel`: the title `CreateYourOwn`, bold and
                // disabled, then one item per perspective
                ui.add_enabled(
                    false,
                    egui::Button::new(egui::RichText::new("GeoGebra Classic").strong()),
                );
                crate::views::perspectives(app, ui);
            });
    }
}
