//! The graphics views and the other panels of the window: where they are
//! drawn, their title bars, the bars between them and the menu that shows
//! and hides them (`DockManagerD`, `DockPanelD`, `ViewMenuD`).

use crate::app::App;
use crate::geom::{ToCore, ToEgui};
use crate::protocol::navigation_under;
use crate::{algebra, canvas, theme};
use eframe::egui::{self, vec2, CursorIcon, Id, Pos2, Rect, Sense, Stroke, Ui, UiBuilder};
use geo_app_core::dock::{self, perspective::Perspective, Places};
use geo_app_core::layout::Regions;
use geo_app_core::text::{self, Label};
use geo_app_core::views::ViewId;

mod frames;

/// The height of the title bar of a panel.
pub(crate) const TITLE: f32 = 26.0;

fn view_id() -> Id {
    Id::unique("drawn_graphics_view")
}

/// The id under which a drawing of the view that is being drawn is kept.
pub(crate) fn cache_id(ctx: &egui::Context, name: &'static str) -> Id {
    match ctx.data(|data| data.get_temp::<ViewId>(view_id())) {
        Some(ViewId::Second) => Id::unique((name, 2)),
        _ => Id::unique(name),
    }
}

/// Notes which view is drawn next, for `cache_id`.
fn drawing_of(ctx: &egui::Context, view: ViewId) {
    ctx.data_mut(|data| match view {
        ViewId::First => data.remove::<ViewId>(view_id()),
        ViewId::Second => {
            data.insert_temp(view_id(), view);
        }
    });
}

/// The panel of the menu, with its shortcut.
struct Entry {
    panel: i32,
    caption: &'static str,
    shortcut: &'static str,
}

const fn entry(panel: i32, caption: &'static str, shortcut: &'static str) -> Entry {
    Entry {
        panel,
        caption,
        shortcut,
    }
}

/// The panels of the menu (`getDefaultView*` and the shortcuts of
/// `GlobalKeyDispatcher`).
const MENU: [Entry; 6] = [
    entry(dock::ALGEBRA, "Widok algebry", "Ctrl+Shift+A"),
    entry(dock::SPREADSHEET, "Arkusz kalkulacyjny", "Ctrl+Shift+S"),
    entry(dock::CAS, "Widok CAS", "Ctrl+Shift+K"),
    entry(dock::GRAPHICS, "Grafika", "Ctrl+Shift+1"),
    entry(dock::GRAPHICS_2, "Grafika 2", "Ctrl+Shift+2"),
    entry(dock::PROTOCOL, "Protokół konstrukcji", "Ctrl+Shift+L"),
];

fn caption(panel: i32) -> &'static str {
    MENU.iter()
        .find(|entry| entry.panel == panel)
        .map_or("", |entry| entry.caption)
}

/// The entries of the "View" menu.
pub(crate) fn menu(app: &mut App, ui: &mut Ui) {
    for entry in &MENU {
        let mut shown = app.shows_panel(entry.panel);
        let button = egui::Checkbox::new(&mut shown, entry.caption);
        if ui.add(button).on_hover_text(entry.shortcut).clicked() {
            app.toggle_panel(entry.panel);
            ui.close();
        }
    }
    ui.separator();
    ui.menu_button("Układ okna", |ui| perspectives(app, ui));
    // `ViewMenuD.recomputeAllViews`
    if ui.button("Przelicz").on_hover_text("Ctrl+R").clicked() {
        app.run_action(geo_app_core::shortcuts::Action::Recompute);
        ui.close();
    }
}

/// The perspectives of the program, in the order and with the names of
/// `PerspectivePanel` (`Perspective.getId`).
pub(crate) fn perspectives(app: &mut App, ui: &mut Ui) {
    for (perspective, caption) in [
        (Perspective::Graphing, "Wykresy"),
        (Perspective::Cas, "CAS"),
        (Perspective::Geometry, "Geometria"),
        (Perspective::Spreadsheet, "Arkusz"),
    ] {
        if ui.button(caption).clicked() {
            let before = app.wb.layout().cloned();
            let _ = app.wb.set_perspective(perspective.code());
            // `PerspectivePanel` stores undo info when the layout changed.
            if app.wb.layout() != before.as_ref() {
                app.wb.mark_unsaved();
            }
            ui.close();
        }
    }
}

/// Give the pressed panel its toolbar. A press outside a graphics view
/// leaves the active construction view unchanged.
fn activate(app: &mut App, ui: &Ui, regions: &Regions, places: Option<&Places>) {
    if app.modal() {
        return;
    }
    let pressed = ui.input(|input| {
        input.events.iter().find_map(|event| match *event {
            egui::Event::PointerButton {
                pos, pressed: true, ..
            }
            | egui::Event::Touch {
                pos,
                phase: egui::TouchPhase::Start,
                ..
            } => Some(pos),
            _ => None,
        })
    });
    let Some(pos) = pressed else { return };
    if ui.ctx().layer_id_at(pos) != Some(ui.layer_id()) {
        return;
    }
    let panel = if let Some(places) = places {
        places
            .panels
            .iter()
            .find_map(|&(id, rect)| rect.contains(pos.core()).then_some(id))
    } else if regions.graphics.contains(pos.core()) {
        Some(app.wb.active_view().panel())
    } else if regions.algebra.contains(pos.core()) {
        Some(if app.protocol_open() {
            dock::PROTOCOL
        } else if app.show_spreadsheet {
            dock::SPREADSHEET
        } else if app.show_cas {
            dock::CAS
        } else {
            dock::ALGEBRA
        })
    } else {
        None
    };
    let Some(panel) = panel else { return };
    if let Some(view) = ViewId::of_panel(panel) {
        if places.is_some() && !app.activate_view(view) {
            return;
        }
    }
    app.focused_panel = Some(panel);
    app.spreadsheet_focus = panel == dock::SPREADSHEET;
}

/// The panels of this frame when the window is not the default one; sets
/// the regions the rest of the window reads.
pub(crate) fn arrange(app: &mut App, ui: &Ui, regions: &mut Regions) -> Option<Places> {
    app.sync_panels();
    app.follow_active_view();
    if regions.portrait && !frames::has_frames(app) {
        activate(app, ui, regions, None);
        return None;
    }
    let area = regions.algebra.union(regions.graphics);
    app.wb.set_panels_area(area);
    let places = app.wb.arranged().map(|layout| dock::places(layout, area));
    activate(app, ui, regions, places.as_ref());
    let places = places?;
    let active = app.wb.active_view();
    let titles = titles(app, &places);
    let content = |panel: i32| {
        places
            .panel(panel)
            .map(|rect| content_of(rect.egui(), titles).core())
    };
    let nothing = geo_app_core::geom::Rect::ZERO;
    regions.graphics = content(active.panel()).unwrap_or(nothing);
    regions.algebra = content(dock::ALGEBRA).unwrap_or(nothing);
    regions.splitter = nothing;
    Some(places)
}

/// Whether the panels have title bars: a panel alone has none, nor has any
/// when the option is off (`DockPanelD.updateTitleBarIfNecessary`).
fn titles(app: &App, places: &Places) -> bool {
    places.panels.len() >= 2 && app.wb.shows_title_bars()
}

/// The panel without its title bar.
fn content_of(rect: Rect, titles: bool) -> Rect {
    if !titles {
        return rect;
    }
    let top = (rect.top() + TITLE).min(rect.bottom());
    Rect::from_min_max(egui::pos2(rect.left(), top), rect.max)
}

fn child(ui: &mut Ui, rect: Rect, salt: impl std::hash::Hash + std::fmt::Debug) -> Ui {
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(salt)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child
}

/// Draws the panels, the graphics views last.
pub(crate) fn show(app: &mut App, ui: &mut Ui, places: &Places) {
    let titles = titles(app, places);
    let second_shown = places.panel(dock::GRAPHICS_2).is_some();
    if !second_shown && !frames::has_frame(app, dock::GRAPHICS_2) {
        app.wb.publish_views(None);
    }
    for &(panel, rect) in &places.panels {
        let rect = rect.egui();
        if titles {
            title(app, ui, places, panel, rect);
        }
        let body = content_of(rect, titles);
        let mut ui = child(ui, body, ("panel", panel));
        non_graphics(app, &mut ui, panel);
    }
    graphics(app, ui, places, titles);
    dividers(app, ui, places);
    frames::show(app, ui.ctx());
    notices_over_graphics(app, ui.ctx(), places);
}

/// The question about the scripts and the errors of files over the graphics
/// view when no other view is open: the others show them themselves
/// (`app::file_notices`).
fn notices_over_graphics(app: &mut App, ctx: &egui::Context, places: &Places) {
    let shows = |id: i32| {
        ViewId::of_panel(id).is_none() && (places.panel(id).is_some() || frames::has_frame(app, id))
    };
    let any =
        crate::app::asks_for_scripts(app) || app.save_error.is_some() || app.load_error.is_some();
    if !any || dock::PANELS.into_iter().any(shows) {
        return;
    }
    let mut over = app.regions.graphics;
    if places.panel(app.wb.active_view().panel()).is_none() {
        // the active view has a window of its own
        over = places.panels.first().map_or(over, |(_, rect)| *rect);
    }
    egui::Area::new(Id::unique("file_notices"))
        .fixed_pos(over.egui().min)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| crate::app::file_notices(app, ui))
        });
}

fn non_graphics(app: &mut App, ui: &mut Ui, panel: i32) {
    match panel {
        dock::ALGEBRA => algebra::show(app, ui),
        dock::SPREADSHEET => spreadsheet(app, ui),
        dock::CAS => crate::cas::show(app, ui),
        dock::PROTOCOL => crate::protocol::show(app, ui),
        _ => {}
    }
}

fn graphics(app: &mut App, ui: &mut Ui, places: &Places, titles: bool) {
    let mut drawn: Vec<(ViewId, Rect)> = ViewId::ALL
        .into_iter()
        .filter_map(|view| {
            let body = content_of(places.panel(view.panel())?.egui(), titles);
            Some((view, body))
        })
        .collect();
    let active = app.view_at();
    drawn.sort_by_key(|&(view, _)| view != active);
    let mut drawn = drawn.into_iter();
    let Some((view, body)) = drawn.next() else {
        if !frames::has_frame(app, dock::GRAPHICS) && !frames::has_frame(app, dock::GRAPHICS_2) {
            canvas::show_none(app, ui);
        }
        return;
    };
    let before = app.turn_to(view);
    let body = navigation_under(app, ui, view.panel(), body);
    drawing_of(ui.ctx(), view);
    let mut first = child(ui, body, ("graphics", view.index()));
    canvas::show_with(app, &mut first, |app, _| {
        for (view, body) in drawn {
            let body = navigation_under(app, ui, view.panel(), body);
            drawing_of(ui.ctx(), view);
            let mut ui = child(ui, body, ("graphics", view.index()));
            let before = app.turn_to(view);
            canvas::show_frame(app, &mut ui);
            app.turn_to(before);
        }
    });
    app.turn_to(before);
    drawing_of(ui.ctx(), ViewId::First);
}

/// The spreadsheet with its navigation bar.
pub(crate) fn spreadsheet(app: &mut App, ui: &mut Ui) {
    let body = ui.max_rect();
    let left = navigation_under(app, ui, dock::SPREADSHEET, body);
    if left == body {
        crate::spreadsheet::show(app, ui);
    } else {
        let mut ui = child(ui, left, "spreadsheet");
        crate::spreadsheet::show(app, &mut ui);
    }
}

/// Draws the only view of the default window.
pub(crate) fn show_single(app: &mut App, ui: &mut Ui) {
    let view = app.view_at();
    if view == ViewId::First {
        app.wb.publish_views(None);
    }
    drawing_of(ui.ctx(), view);
    canvas::show(app, ui);
    drawing_of(ui.ctx(), ViewId::First);
}

/// The title bar of a panel: its name, the button that closes it, and the
/// drag that docks it elsewhere.
fn title(app: &mut App, ui: &mut Ui, places: &Places, panel: i32, rect: Rect) {
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), TITLE.min(rect.height())));
    let active = ViewId::of_panel(panel) == Some(app.wb.active_view())
        || app.focused_panel == Some(panel) && app.focused_panel() == panel;
    let painter = ui.painter_at(bar);
    painter.rect_filled(bar, 0.0, theme::TOOLBAR_BG);
    painter.hline(
        bar.x_range(),
        bar.bottom() - 0.5,
        Stroke::new(1.0, theme::BORDER),
    );
    let font = egui::FontId::proportional(13.0);
    let color = if active { theme::ACCENT } else { theme::TEXT };
    painter.text(
        bar.left_center() + vec2(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        caption(panel),
        font,
        color,
    );
    let enabled = !app.modal();
    let drag = ui.interact(
        bar,
        ui.scope_id().with(("panel_title", panel)),
        if enabled {
            Sense::drag()
        } else {
            Sense::hover()
        },
    );
    drag.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::GenericContainer, true, caption(panel))
    });
    let close = Rect::from_center_size(
        bar.right_center() - vec2(TITLE / 2.0, 0.0),
        vec2(TITLE - 6.0, TITLE - 6.0),
    );
    let button = ui.interact(
        close,
        ui.scope_id().with(("panel_close", panel)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    button.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            enabled,
            format!("{}: {}", text::label(Label::Close), caption(panel)),
        )
    });
    let detach = Rect::from_center_size(
        bar.right_center() - vec2(TITLE * 1.5, 0.0),
        vec2(TITLE - 6.0, TITLE - 6.0),
    );
    let response = ui.interact(
        detach,
        ui.scope_id().with(("panel_detach", panel)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, enabled, "Otwórz widok w osobnym oknie")
    });
    painter.rect_stroke(
        detach.shrink(5.0),
        0.0,
        Stroke::new(
            1.5,
            if response.hovered() {
                theme::TEXT
            } else {
                theme::MUTED
            },
        ),
        egui::StrokeKind::Inside,
    );
    if response
        .on_hover_text("Otwórz widok w osobnym oknie")
        .clicked()
    {
        app.set_panel_in_frame(panel, true);
        return;
    }
    if panel == dock::SPREADSHEET && app.wb.allows_style_bars() {
        let rect = Rect::from_center_size(
            bar.right_center() - vec2(TITLE * 2.5, 0.0),
            vec2(TITLE - 6.0, TITLE - 6.0),
        );
        let shown = app.wb.panel_style_bar(panel);
        let response = ui.interact(
            rect,
            ui.scope_id().with(("panel_style_bar", panel)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, enabled, shown, "Pasek stylu arkusza")
        });
        let color = if shown {
            theme::ACCENT
        } else if response.hovered() {
            theme::TEXT
        } else {
            theme::MUTED
        };
        let stroke = Stroke::new(1.5, color);
        let inner = rect.shrink(7.0);
        for i in 0..3 {
            let y = inner.top() + i as f32 * inner.height() / 2.0;
            painter.hline(inner.x_range(), y, stroke);
        }
        if response.clicked() {
            app.wb.set_panel_style_bar(panel, !shown);
        }
    }
    let stroke = Stroke::new(
        1.5,
        if button.hovered() {
            theme::TEXT
        } else {
            theme::MUTED
        },
    );
    let cross = close.shrink(6.0);
    painter.line_segment([cross.left_top(), cross.right_bottom()], stroke);
    painter.line_segment([cross.right_top(), cross.left_bottom()], stroke);
    if button.clicked() {
        app.show_panel(panel, false);
        return;
    }
    if drag.dragged() || drag.drag_stopped() {
        let Some(at) = ui.input(|input| input.pointer.latest_pos()) else {
            return;
        };
        let target = places
            .panels
            .iter()
            .find(|(id, rect)| *id != panel && rect.contains(at.core()));
        if let Some(&(target, rect)) = target {
            let side = dock::side_at(rect, at.core());
            if drag.drag_stopped() {
                app.dock_panel(panel, target, side);
            } else {
                let half = dock::half(rect, side).egui();
                let painter = ui
                    .ctx()
                    .layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("dock")));
                painter.rect_filled(half, 0.0, theme::ACCENT.gamma_multiply(0.2));
                painter.rect_stroke(
                    half,
                    0.0,
                    Stroke::new(2.0, theme::ACCENT),
                    egui::StrokeKind::Inside,
                );
            }
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if drag.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
}

/// The bars between the panels; dragging one moves it.
fn dividers(app: &mut App, ui: &mut Ui, places: &Places) {
    for divider in &places.dividers {
        let rect = divider.rect.egui();
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, theme::TOOLBAR_BG);
        let stroke = Stroke::new(1.0, theme::BORDER);
        if divider.vertical {
            for y in [rect.top() + 0.5, rect.bottom() - 0.5] {
                painter.hline(rect.x_range(), y, stroke);
            }
        } else {
            for x in [rect.left() + 0.5, rect.right() - 0.5] {
                painter.vline(x, rect.y_range(), stroke);
            }
        }
        if app.modal() {
            continue;
        }
        let id = ui.scope_id().with(("divider", divider.pane));
        let response = ui.interact(rect, id, Sense::drag());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Granica paneli"));
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(if divider.vertical {
                CursorIcon::ResizeVertical
            } else {
                CursorIcon::ResizeHorizontal
            });
        }
        if let Some(at) = response
            .dragged()
            .then(|| response.interact_pointer_pos())
            .flatten()
        {
            app.move_divider(divider.pane, distance(divider, at));
        }
    }
}

/// How far from the start of its split a divider dragged to `at` is.
fn distance(divider: &dock::Divider, at: Pos2) -> f32 {
    let area = divider.area;
    let (at, start, end) = if divider.vertical {
        (at.y, area.top(), area.bottom())
    } else {
        (at.x, area.left(), area.right())
    };
    let least = (2.0 * TITLE).min((end - start) / 2.0);
    (at - start).clamp(least, (end - start - least).max(least))
}

/// The choice of the view whose options the dialog shows.
pub(crate) fn options_of(app: &App, ui: &mut Ui, dialog: &mut geo_app_core::options::Dialog) {
    if !ViewId::ALL.into_iter().all(|view| app.wb.shows_view(view)) {
        return;
    }
    ui.horizontal(|ui| {
        for view in ViewId::ALL {
            let here = app.view_at() == view;
            if ui.selectable_label(here, caption(view.panel())).clicked() && !here {
                dialog.view = Some(view);
                dialog.draft = None;
                dialog.notice = None;
            }
        }
    });
}
