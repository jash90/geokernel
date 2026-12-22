//! The toolbar across the top: one button per tool group, each with a
//! drop-down of the group's tools; undo, redo and the main menu at the right.

use crate::app::{App, ViewRequest};
use crate::icons::{self, Icon};
use crate::theme;
use crate::tool_icons;
use crate::tools::Tool;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Rect, Response, Sense, Stroke, Ui,
};
use geo_app_core::metrics::Metrics;
use geo_app_core::text::{self, Label};
use geo_app_core::toolbar::Item;
use geo_app_core::window::Edge;
use std::borrow::Cow;

const FIRST_LEFT: f32 = 5.0;
const ITEM_HEIGHT: f32 = 44.0;
/// The room the undo, redo and menu buttons take at the right.
const RIGHT_BUTTONS: f32 = 146.0;

/// A toolbar at the left or the right side of the window.
fn vertical(bar: Rect) -> bool {
    bar.height() > bar.width()
}

/// The rectangle of group button `i` in the strip `bar`.
pub fn button_rect(bar: Rect, i: usize, m: &Metrics) -> Rect {
    if vertical(bar) {
        return Rect::from_min_size(
            pos2(
                bar.center().x - m.toolbar_button / 2.0,
                bar.top() + FIRST_LEFT + m.toolbar_pitch * i as f32,
            ),
            vec2(m.toolbar_button, m.toolbar_button),
        );
    }
    Rect::from_min_size(
        pos2(
            bar.left() + FIRST_LEFT + m.toolbar_pitch * i as f32,
            bar.center().y - m.toolbar_button / 2.0,
        ),
        vec2(m.toolbar_button, m.toolbar_button),
    )
}

/// Centres of the undo, redo and menu buttons at the right of `bar`.
pub fn right_buttons(bar: Rect) -> [egui::Pos2; 3] {
    if vertical(bar) {
        return [126.0, 86.0, 32.0].map(|from| pos2(bar.center().x, bar.bottom() - from));
    }
    let y = bar.center().y;
    [
        pos2(bar.right() - 126.0, y),
        pos2(bar.right() - 86.0, y),
        pos2(bar.right() - 32.0, y),
    ]
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let bar = ui.max_rect();
    let painter = ui.painter().clone();
    painter.rect_filled(bar, 0.0, theme::TOOLBAR_BG);
    edge_line(app, &painter, bar);
    if app.wb.bars().toolbar {
        groups(app, ui, bar);
    }
    buttons(app, ui, bar);
}

/// The line between the toolbar and the rest of the window.
fn edge_line(app: &App, painter: &egui::Painter, bar: Rect) {
    let stroke = Stroke::new(1.0, theme::BORDER);
    let bars = app.wb.bars();
    match Edge::of(bars.toolbar_position) {
        Edge::Left if bars.toolbar => painter.vline(bar.right() - 0.5, bar.y_range(), stroke),
        Edge::Right if bars.toolbar => painter.vline(bar.left() + 0.5, bar.y_range(), stroke),
        Edge::Bottom if bars.toolbar => painter.hline(bar.x_range(), bar.top() + 0.5, stroke),
        _ => painter.hline(bar.x_range(), bar.bottom() - 0.5, stroke),
    };
}

fn groups(app: &mut App, ui: &mut Ui, bar: Rect) {
    // With a profile that adapts to narrow windows (touch), the tool groups
    // scroll sideways when they do not fit beside the buttons at the right;
    // otherwise (always on the desktop) they are laid out straight into the
    // bar, as they always were.
    app.update_toolbar();
    let strip = FIRST_LEFT + app.tool_metrics().toolbar_pitch * app.toolbar.groups.len() as f32;
    let room = bar.width() - RIGHT_BUTTONS;
    if vertical(bar) && strip > bar.height() - RIGHT_BUTTONS {
        let room = (bar.height() - RIGHT_BUTTONS).max(0.0);
        let area = Rect::from_min_size(bar.min, vec2(bar.width(), room));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt("groups"));
        child.set_clip_rect(area.intersect(ui.clip_rect()));
        if app.metrics.portrait_below <= 0.0 {
            // `ToolbarContainer`: the tools keep their places, and those past
            // the buttons are cut off
            let strip = Rect::from_min_size(bar.min, vec2(bar.width(), strip));
            group_buttons(app, &mut child, strip);
            return;
        }
        // with a profile for narrow windows (touch) the tools scroll
        egui::ScrollArea::vertical()
            .id_salt("groups")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut child, |ui| {
                let (inner, _) = ui.allocate_exact_size(vec2(bar.width(), strip), Sense::hover());
                group_buttons(app, ui, inner);
            });
    } else if app.metrics.portrait_below > 0.0 && strip > room && room > 0.0 {
        let area = Rect::from_min_size(bar.min, vec2(room, bar.height()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt("groups"));
        child.set_clip_rect(area.intersect(ui.clip_rect()));
        egui::ScrollArea::horizontal()
            .id_salt("groups")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut child, |ui| {
                let (inner, _) = ui.allocate_exact_size(vec2(strip, bar.height()), Sense::hover());
                group_buttons(app, ui, inner);
            });
    } else {
        group_buttons(app, ui, bar);
    }
}

/// Undo, redo and the main menu. Undo and redo belong to the toolbar
/// (`ToolbarContainer`) and go with it; the menu stays, as the reference's
/// menu bar does.
fn buttons(app: &mut App, ui: &mut Ui, bar: Rect) {
    let [undo, redo, menu] = right_buttons(bar);
    if app.wb.bars().toolbar {
        undo_redo(app, ui, undo, redo);
    }
    let menu = flat_button(ui, "menu", menu, Icon::Menu, true, text::label(Label::Menu));
    main_menu(app, &menu);
}

fn undo_redo(app: &mut App, ui: &mut Ui, undo: egui::Pos2, redo: egui::Pos2) {
    if flat_button(
        ui,
        "undo",
        undo,
        Icon::Undo,
        app.can_undo(),
        text::label(Label::Undo),
    )
    .clicked()
    {
        app.undo();
    }
    if flat_button(
        ui,
        "redo",
        redo,
        Icon::Redo,
        app.wb.can_redo(),
        text::label(Label::Redo),
    )
    .clicked()
    {
        app.redo();
    }
}

/// The tool group buttons laid out from the left of `bar`.
fn group_buttons(app: &mut App, ui: &mut Ui, bar: Rect) {
    let painter = ui.painter().clone();
    for i in 0..app.toolbar.groups.len() {
        let group = &app.toolbar.groups[i];
        let shown = group.shown;
        // The list names a custom tool, which has no icon of its own.
        let list = group.items().nth(1).is_some() || matches!(shown, Item::Tool(Tool::Custom(_)));
        let active = group.contains(Item::Tool(app.tool.tool()));
        let rect = button_rect(bar, i, &app.tool_metrics());
        let response = ui
            .interact(rect, ui.scope_id().with(("group", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, caption(app, shown))
        });
        let response = match shown {
            Item::Tool(Tool::Custom(_)) => response.on_hover_text(caption(app, shown)),
            _ => response,
        };
        painter.rect_filled(rect, 2.0, theme::WHITE);
        if active {
            painter.rect_stroke(
                rect.shrink(1.0),
                2.0,
                Stroke::new(2.0, theme::TOOL_ACTIVE),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_stroke(
                rect,
                2.0,
                Stroke::new(1.0, theme::BORDER),
                egui::StrokeKind::Inside,
            );
        }
        let icon = 15.0 * Metrics::tool_icon_factor(app.gui_font);
        tool_icons::paint_item(&painter, app.wb.custom_tools(), shown, rect.center(), icon);
        if response.clicked() {
            run(app, ui, shown);
        }
        if list {
            // A small corner mark: the button opens a list.
            let c = rect.right_bottom() - vec2(5.0, 5.0);
            painter.add(egui::Shape::convex_polygon(
                vec![c, c - vec2(5.0, 0.0), c - vec2(0.0, 5.0)],
                Color32::from_gray(0x90),
                Stroke::NONE,
            ));
            dropdown(app, &response, i);
        }
    }
}

/// Does what an item of the toolbar is for.
fn run(app: &mut App, ui: &Ui, item: Item) {
    match item {
        // `setMode` with the toolbar opens the chooser at once
        Item::Tool(Tool::Image) => {
            app.open_image_chooser();
            if app.image_request.is_none() {
                app.select_tool(Tool::Image);
            }
        }
        Item::Tool(tool) => app.select_tool(tool),
        Item::Create(kind) => app.open_spreadsheet_create(kind),
        Item::Function(function) => {
            let shift = ui.input(|input| input.modifiers.shift);
            app.run_spreadsheet_function(function, shift);
        }
        Item::Analysis(mode) => app.choose_analysis_mode(mode),
    }
    app.toolbar.pick(item);
}

/// The name of an item.
pub(crate) fn caption(app: &App, item: Item) -> Cow<'static, str> {
    match item {
        Item::Tool(Tool::Custom(uid)) => app
            .wb
            .custom_tool_by_uid(uid)
            .map_or(Cow::Borrowed(""), |tool| tool.name.clone().into()),
        Item::Tool(tool) => tool.caption().into(),
        Item::Create(kind) => crate::spreadsheet::modes::create_name(kind).into(),
        Item::Function(function) => crate::spreadsheet::modes::function_name(function).into(),
        Item::Analysis(mode) => crate::spreadsheet::modes::analysis_name(mode).into(),
    }
}

/// The list of a group's items under its button.
fn dropdown(app: &mut App, button: &Response, group: usize) {
    egui::Popup::menu(button)
        .gap(4.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let entries = app.toolbar.groups[group].entries.clone();
            for entry in entries {
                let Some(item) = entry else {
                    // Only a definition has separators.
                    ui.add(egui::Separator::default().spacing(5.0));
                    continue;
                };
                let (rect, response) =
                    ui.allocate_exact_size(vec2(260.0, ITEM_HEIGHT), Sense::click());
                let caption = caption(app, item);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, caption.as_ref())
                });
                let painter = ui.painter();
                if Item::Tool(app.tool.tool()) == item {
                    painter.rect_filled(rect, 0.0, theme::SELECTED_ROW);
                } else if response.hovered() {
                    painter.rect_filled(rect, 0.0, theme::HOVER_ROW);
                }
                tool_icons::paint_item(
                    painter,
                    app.wb.custom_tools(),
                    item,
                    rect.left_center() + vec2(26.0, 0.0),
                    14.0,
                );
                painter.with_clip_rect(rect).text(
                    rect.left_center() + vec2(56.0, 0.0),
                    Align2::LEFT_CENTER,
                    caption,
                    FontId::proportional(16.0),
                    theme::TEXT,
                );
                if response.clicked() {
                    run(app, ui, item);
                    ui.close();
                }
            }
        });
}

/// A borderless icon button.
fn flat_button(
    ui: &mut Ui,
    key: &str,
    center: egui::Pos2,
    icon: Icon,
    enabled: bool,
    tip: &str,
) -> Response {
    let rect = Rect::from_center_size(center, vec2(36.0, 36.0));
    let response = ui.interact(rect, ui.scope_id().with(key), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.circle_filled(center, 18.0, theme::HOVER_ROW);
    }
    let color = if enabled {
        theme::ICON
    } else {
        theme::ICON_DISABLED
    };
    icons::paint(painter, icon, center, 13.0, color);
    if enabled {
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tip)
    } else {
        response
    }
}

pub fn menu_bar(app: &mut App, ui: &mut Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        menu_sections(app, ui, true);
    });
}

fn main_menu(app: &mut App, button: &Response) {
    egui::Popup::menu(button).show(|ui| {
        ui.set_min_width(200.0);
        menu_sections(app, ui, false);
        view_actions(app, ui);
    });
}

fn menu_sections(app: &mut App, ui: &mut Ui, standalone: bool) {
    ui.menu_button(text::label(Label::File), |ui| crate::files::menu(app, ui));
    ui.menu_button("Narzędzia", |ui| crate::tool_dialog::menu(app, ui));
    ui.menu_button(text::label(Label::Edit), |ui| {
        crate::shortcuts::edit_menu(app, ui)
    });
    ui.menu_button("Widok", |ui| {
        crate::views::menu(app, ui);
        if standalone {
            view_actions(app, ui);
        }
    });
}

fn view_actions(app: &mut App, ui: &mut Ui) {
    if app.wb.arranged().is_none() {
        left_panels(app, ui);
    }
    let mut navigation = app.navigation_bar();
    let caption = text::label(Label::ProtocolNavigation);
    if ui.checkbox(&mut navigation, caption).clicked() {
        app.show_navigation_bar(navigation);
    }
    let mut decor = app.decor;
    ui.checkbox(&mut decor.axes, text::label(Label::Axes));
    ui.checkbox(&mut decor.grid, text::label(Label::Grid));
    if decor != app.decor {
        app.set_decor_as_step(decor);
    }
    if ui.button("Opcje…").clicked() {
        app.options = Some(Default::default());
        ui.close();
    }
    if ui.button("Widok standardowy").clicked() {
        app.view_request = Some(ViewRequest::Standard);
        ui.close();
    }
    if ui.button("Pokaż wszystkie obiekty").clicked() {
        app.view_request = Some(ViewRequest::Fit);
        ui.close();
    }
    ui.separator();
    let label = if app.keyboard.open {
        text::label(Label::CloseKeyboard)
    } else {
        text::label(Label::OpenKeyboard)
    };
    if ui.button(label).clicked() {
        app.keyboard.open = !app.keyboard.open;
        ui.close();
    }
}

/// The panels that take the place left of the drawing in the default window.
fn left_panels(app: &mut App, ui: &mut egui::Ui) {
    let protocol = app.protocol_open();
    let view = if app.show_cas && !protocol {
        Label::AlgebraView
    } else {
        Label::CasView
    };
    if ui.button(text::label(view)).clicked() {
        app.toggle_cas_view();
        ui.close();
    }
    let view = if app.show_spreadsheet && !protocol {
        Label::AlgebraView
    } else {
        Label::SpreadsheetView
    };
    if ui.button(text::label(view)).clicked() {
        app.toggle_spreadsheet_view();
        ui.close();
    }
    let view = if protocol {
        Label::AlgebraView
    } else {
        Label::ProtocolView
    };
    if ui.button(text::label(view)).clicked() {
        app.toggle_protocol_view();
        ui.close();
    }
}
