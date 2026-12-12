//! The construction protocol: the table of the construction's steps and the
//! navigation bar. Only the rows in view are laid out.

use crate::geom::ToEgui;
use crate::{theme, App};
use eframe::egui::{
    self, pos2, vec2, Align2, Button, CursorIcon, DragValue, EventFilter, FontId, Id, Key,
    Modifiers, Painter, Popup, PopupCloseBehavior, Pos2, Rect, Response, Role, ScrollArea, Sense,
    Shape, Stroke, TextEdit, Ui, UiBuilder, WidgetInfo,
};
use geo_app_core::properties::Field;
use geo_app_core::protocol::{
    self, CaptionEdit, Column, ProtocolRow, StepMove, NAVIGATION_VIEWS, PLAY_DELAYS,
    PLAY_DELAY_STEP,
};
use geo_app_core::text::{label, Label};

const HEADER_HEIGHT: f32 = 26.0;
const ROW_HEIGHT: f32 = 28.0;
pub(crate) const BAR_HEIGHT: f32 = 40.0;
const PADDING: f32 = 6.0;

/// The table, as the keyboard focus knows it.
pub(crate) fn table_id() -> Id {
    Id::unique("construction_protocol_table")
}

/// What the user did in the table this frame.
enum Action {
    Select(geo_kernel::Id),
    Go(StepMove),
    Breakpoint(geo_kernel::Id),
    Delete,
    /// Move the element at one position to another.
    Move(usize, usize),
    EditCaption(String, String),
    SaveCaption,
    LeaveCaption,
}

pub(crate) fn show(app: &mut App, ui: &mut Ui) {
    crate::app::file_notices(app, ui);
    ui.horizontal_wrapped(|ui| {
        ui.heading(label(Label::ProtocolView));
        app.protocol.menu_open = columns_menu(app, ui) | options_menu(app, ui);
        let close = ui.button("×");
        let title = "Zamknij protokół konstrukcji";
        close.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
        if close.on_hover_text(title).clicked() {
            app.show_protocol(false);
        }
    });
    let mut table = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    let bar = Rect::from_min_max(
        pos2(table.left(), table.bottom() - BAR_HEIGHT),
        table.right_bottom(),
    );
    table.max.y = bar.min.y;
    if table.height() > HEADER_HEIGHT {
        let mut child = ui.new_child(UiBuilder::new().id_salt("protocol_table").max_rect(table));
        child.set_clip_rect(table);
        let action = show_table(app, &mut child, table);
        if let Some(action) = action {
            act(app, &child, action);
        }
    }
    let mut child = ui.new_child(UiBuilder::new().id_salt("protocol_bar").max_rect(bar));
    navigation(app, &mut child, false);
}

/// Returns whether the menu is open.
fn popup(button: &Response, content: impl FnOnce(&mut Ui)) -> bool {
    Popup::menu(button)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(content)
        .is_some()
}

fn columns_menu(app: &mut App, ui: &mut Ui) -> bool {
    popup(&ui.button("Kolumny"), |ui| {
        let shown = app.wb.protocol_columns();
        for column in Column::ALL {
            let mut on = shown[column as usize];
            if column.can_hide() && ui.checkbox(&mut on, column.caption()).clicked() {
                app.wb.show_protocol_column(column as usize, on);
            }
        }
    })
}

fn options_menu(app: &mut App, ui: &mut Ui) -> bool {
    popup(&ui.button("Opcje"), |ui| {
        let settings = app.wb.protocol_settings();
        let options = settings.options.unwrap_or_default();
        let bar = settings.navigation.clone().unwrap_or_default();
        let mut on = options.only_breakpoints;
        if ui.checkbox(&mut on, "Tylko punkty zatrzymania").clicked() {
            app.wb.set_only_breakpoints(on);
            app.protocol.reveal = true;
        }
        let mut on = options.use_colors;
        if ui
            .checkbox(&mut on, "Wiersze w kolorach obiektów")
            .clicked()
        {
            app.wb.edit_protocol_settings(|settings| {
                settings.options.get_or_insert_default().use_colors = on;
            });
        }
        ui.separator();
        for (view, caption) in NAVIGATION_VIEWS.into_iter().zip(NAVIGATION_CAPTIONS) {
            navigation_check(app, ui, view, caption);
        }
        let mut on = bar.play_button;
        if ui.checkbox(&mut on, "Przycisk odtwarzania").clicked() {
            app.wb.edit_protocol_settings(|settings| {
                settings.navigation.get_or_insert_default().play_button = on;
            });
            // `OptionsEuclidianD` calls `setUnsaved`
            app.wb.mark_unsaved();
        }
        let mut on = bar.protocol_button;
        let caption = "Przycisk protokołu na pasku pod rysunkiem";
        if ui.checkbox(&mut on, caption).clicked() {
            app.wb.edit_protocol_settings(|settings| {
                settings.navigation.get_or_insert_default().protocol_button = on;
            });
            // `OptionsEuclidianD` calls `setUnsaved`
            app.wb.mark_unsaved();
        }
    })
}

/// Plays the steps that are due.
pub(crate) fn play(app: &mut App, ctx: &egui::Context) {
    if app.protocol.playing.is_none() {
        return;
    }
    if let Some(wait) = app.play_steps(ctx.input(|i| i.time)) {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
    }
    ctx.request_repaint_after(std::time::Duration::from_secs(1));
}

#[derive(Clone, Copy)]
enum Glyph {
    First,
    Previous,
    Next,
    Last,
    Play,
    Pause,
    Table,
}

fn triangle(painter: &Painter, center: Pos2, half: f32, right: bool, color: egui::Color32) {
    let tip = if right { half } else { -half };
    painter.add(Shape::convex_polygon(
        vec![
            center + vec2(tip, 0.0),
            center + vec2(-tip, half),
            center + vec2(-tip, -half),
        ],
        color,
        Stroke::NONE,
    ));
}

fn paint_glyph(painter: &Painter, glyph: Glyph, c: Pos2, color: egui::Color32) {
    let bar = |x: f32| {
        let rect = Rect::from_center_size(c + vec2(x, 0.0), vec2(2.5, 12.0));
        painter.rect_filled(rect, 0.0, color);
    };
    match glyph {
        Glyph::First => {
            bar(-6.0);
            triangle(painter, c + vec2(2.0, 0.0), 6.0, false, color);
        }
        Glyph::Previous => triangle(painter, c, 6.0, false, color),
        Glyph::Next => triangle(painter, c, 6.0, true, color),
        Glyph::Last => {
            bar(6.0);
            triangle(painter, c - vec2(2.0, 0.0), 6.0, true, color);
        }
        Glyph::Play => {
            painter.circle_stroke(c, 10.0, Stroke::new(1.5, color));
            triangle(painter, c + vec2(1.0, 0.0), 4.5, true, color);
        }
        Glyph::Pause => {
            bar(-3.5);
            bar(3.5);
        }
        Glyph::Table => {
            let rect = Rect::from_center_size(c, vec2(16.0, 12.0));
            let stroke = Stroke::new(1.5, color);
            painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle);
            painter.hline(rect.x_range(), c.y - 2.0, stroke);
            painter.vline(c.x - 3.0, rect.y_range(), stroke);
        }
    }
}

fn glyph_button(ui: &mut Ui, glyph: Glyph, enabled: bool, tip: &'static str) -> bool {
    let button = Button::new("").min_size(vec2(32.0, 28.0));
    let response = ui.add_enabled(enabled, button);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, tip));
    let color = if enabled {
        theme::ICON
    } else {
        theme::ICON_DISABLED
    };
    paint_glyph(ui.painter(), glyph, response.rect.center(), color);
    response.on_hover_text(tip).clicked()
}

/// The captions of `NAVIGATION_VIEWS`.
const NAVIGATION_CAPTIONS: [&str; 3] = [
    "Pasek nawigacji pod rysunkiem",
    "Pasek nawigacji pod drugim rysunkiem",
    "Pasek nawigacji pod arkuszem",
];

/// Whether `view` has a navigation bar.
pub(crate) fn navigation_check(app: &mut App, ui: &mut Ui, view: i32, caption: &str) {
    let mut on = app.navigation_bar_of(view);
    if ui.checkbox(&mut on, caption).clicked() {
        app.show_navigation_bar_of(view, on);
    }
}

/// Draws the navigation bar of `view` at the bottom of `body`, if it has one;
/// returns what is left.
pub(crate) fn navigation_under(app: &mut App, ui: &mut Ui, view: i32, body: Rect) -> Rect {
    if !app.navigation_bar_of(view) {
        return body;
    }
    let mut bar = body;
    bar.min.y = bar.max.y - BAR_HEIGHT.min(bar.height());
    crate::app::region(app, ui, bar, &format!("navigation{view}"), |app, ui| {
        navigation(app, ui, true)
    });
    Rect::from_min_max(body.min, pos2(body.right(), bar.top()))
}

/// The navigation bar: of the protocol, or `under_drawing`.
pub(crate) fn navigation(app: &mut App, ui: &mut Ui, under_drawing: bool) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, theme::TOOLBAR_BG);
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, theme::BORDER),
    );
    app.protocol.rows.refresh(&app.wb);
    let count = app.protocol.rows.last_number();
    let current = app.protocol.rows.current_number(&app.wb);
    let playing = app.protocol.playing.is_some();
    let (play_button, protocol_button) = match &app.wb.protocol_settings().navigation {
        Some(bar) => (bar.play_button, bar.protocol_button),
        None => (true, true),
    };
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_space(PADDING);
        let free = !playing;
        let mut to = None;
        if glyph_button(ui, Glyph::First, free, "Pierwszy krok") {
            to = Some(StepMove::First);
        }
        if glyph_button(ui, Glyph::Previous, free, "Poprzedni krok") {
            to = Some(StepMove::Previous);
        }
        ui.label(format!("{current} / {count}"));
        if glyph_button(ui, Glyph::Next, free, "Następny krok") {
            to = Some(StepMove::Next);
        }
        if glyph_button(ui, Glyph::Last, free, "Ostatni krok") {
            to = Some(StepMove::Last);
        }
        if let Some(to) = to {
            app.go_to_step(to);
        }
        if play_button {
            let (glyph, tip) = if playing {
                (Glyph::Pause, "Zatrzymaj odtwarzanie kroków")
            } else {
                (Glyph::Play, "Odtwórz kroki")
            };
            if glyph_button(ui, glyph, true, tip) {
                let now = ui.input(|i| i.time);
                app.toggle_playing(now);
                ui.ctx().request_repaint();
            }
            let mut delay = app.play_delay();
            let drag = DragValue::new(&mut delay)
                .range(PLAY_DELAYS)
                .speed(PLAY_DELAY_STEP / 4.0)
                .fixed_decimals(2)
                .suffix(" s");
            let response = ui.add_enabled(free, drag);
            let response = response.on_hover_text("Czas między krokami");
            if response.changed() {
                let steps = (delay / PLAY_DELAY_STEP).round();
                app.set_play_delay(steps * PLAY_DELAY_STEP);
            }
        }
        if under_drawing && protocol_button && !app.protocol_open() {
            let tip = "Pokaż protokół konstrukcji";
            if glyph_button(ui, Glyph::Table, true, tip) {
                app.show_protocol(true);
            }
        }
    });
}

fn width(column: Column) -> f32 {
    match column {
        Column::Number => 40.0,
        Column::Name => 110.0,
        Column::ToolIcon => 76.0,
        Column::Description => 150.0,
        Column::Definition => 160.0,
        Column::Value => 170.0,
        Column::Caption => 120.0,
        Column::Breakpoint => 132.0,
    }
}

#[derive(Clone, Copy)]
enum HeaderDrag {
    Resize(Column),
    Move(Column),
}

#[derive(Clone, Copy)]
struct TableColumns {
    order: [Column; Column::ALL.len()],
    widths: [f32; Column::ALL.len()],
    drag: Option<HeaderDrag>,
}

impl Default for TableColumns {
    fn default() -> Self {
        Self {
            order: Column::ALL,
            widths: Column::ALL.map(width),
            drag: None,
        }
    }
}

impl TableColumns {
    /// The visible columns with their left edges and widths.
    fn placed(
        self,
        shown: [bool; Column::ALL.len()],
    ) -> impl Iterator<Item = (Column, f32, f32)> + Clone {
        let mut x = 0.0;
        self.order
            .into_iter()
            .filter(move |&column| shown[column as usize] || !column.can_hide())
            .map(move |column| {
                let left = x;
                let width = self.widths[column as usize];
                x += width;
                (column, left, width)
            })
    }

    fn move_to(&mut self, from: Column, to: Column) {
        let index = |column| {
            self.order
                .iter()
                .position(|&entry| entry == column)
                .unwrap()
        };
        let (from, to) = (index(from), index(to));
        if from < to {
            self.order[from..=to].rotate_left(1);
        } else if from > to {
            self.order[to..=from].rotate_right(1);
        }
    }
}

fn show_table(app: &mut App, ui: &mut Ui, rect: Rect) -> Option<Action> {
    app.wb.refresh_rows();
    app.protocol.rows.refresh(&app.wb);
    let playing = app.protocol.playing.is_some();
    let focus = ui.interact(rect, table_id(), Sense::focusable_noninteractive());
    focus.widget_info(|| {
        WidgetInfo::labeled(Role::GenericContainer, true, label(Label::ProtocolView))
    });
    let mut action = None;
    if std::mem::take(&mut app.protocol.focus) {
        focus.request_focus();
    }
    if focus.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                table_id(),
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    tab: false,
                    escape: false,
                },
            );
        });
        if !playing {
            action = keys(app, ui);
        }
    }
    let reveal = std::mem::take(&mut app.protocol.reveal);
    let dragged = match app.protocol.dragged {
        Some((from, document)) if document == app.protocol_document() => Some(from),
        _ => {
            app.protocol.dragged = None;
            None
        }
    };
    let mut caption = app.protocol.caption.take();
    let columns_id = table_id().with("columns");
    let mut table_columns = ui
        .data_mut(|data| data.get_temp::<TableColumns>(columns_id))
        .unwrap_or_default();
    let columns = table_columns.placed(app.wb.protocol_columns());
    let width = columns.clone().last().map_or(0.0, |(_, x, w)| x + w);
    let mut started = None;
    let view = &*app;
    let rows = view.protocol.rows.rows();
    ScrollArea::both()
        .id_salt("protocol_rows")
        .auto_shrink([false, false])
        .min_scrolled_height(0.0)
        .animated(false)
        .show_viewport(ui, |ui, viewport| {
            let origin = ui.cursor().min;
            let clip = ui.clip_rect();
            let width = width.max(clip.width());
            ui.set_min_size(vec2(width, HEADER_HEIGHT + ROW_HEIGHT * rows.len() as f32));
            let body = Rect::from_min_max(pos2(clip.left(), clip.top() + HEADER_HEIGHT), clip.max);
            let row_rect = |row: usize| {
                Rect::from_min_size(
                    origin + vec2(0.0, HEADER_HEIGHT + ROW_HEIGHT * row as f32),
                    vec2(width, ROW_HEIGHT),
                )
            };
            let step = view.wb.construction_step();
            if reveal {
                let row = usize::try_from(step).ok();
                let row = row.map_or(0, |step| rows.partition_point(|row| row.index < step));
                // The header covers the top of the view.
                let mut place = row_rect(row.min(rows.len().saturating_sub(1)));
                place.min.y -= HEADER_HEIGHT;
                ui.scroll_to_rect(place, None);
                ui.ctx().request_repaint();
            }
            let first = (viewport.top() / ROW_HEIGHT).floor().max(0.0) as usize;
            let last = ((viewport.bottom() - HEADER_HEIGHT) / ROW_HEIGHT)
                .ceil()
                .max(0.0) as usize;
            let range = first.min(rows.len())..last.min(rows.len());
            let pointer = ui.input(|i| i.pointer.interact_pos());
            let mut target = None;
            {
                let mut ui = ui.new_child(UiBuilder::new().id_salt("rows").max_rect(body));
                ui.set_clip_rect(body);
                for i in range {
                    let row = &rows[i];
                    let rect = row_rect(i);
                    if pointer.is_some_and(|p| body.contains(p) && rect.contains(p)) {
                        target = Some((row.index, rect));
                    }
                    let seen = show_row(view, &mut ui, row, rect, columns.clone(), &mut caption);
                    if seen.dragged {
                        started = Some(row.index);
                    }
                    action = seen.action.or(action.take());
                }
                if let (Some(from), Some((to, rect))) = (dragged, target) {
                    let allowed = allowed(view, from, to);
                    ui.ctx().set_cursor_icon(if allowed {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::NotAllowed
                    });
                    if allowed {
                        let y = if to > from { rect.bottom() } else { rect.top() };
                        let stroke = Stroke::new(2.0, theme::ACCENT);
                        ui.painter().hline(rect.x_range(), y, stroke);
                    }
                }
            }
            if dragged.is_some() && !ui.input(|i| i.pointer.any_down()) {
                if let (Some(from), Some((to, _))) = (dragged, target) {
                    if allowed(view, from, to) {
                        action = Some(Action::Move(from, to));
                    }
                }
                started = None;
            }
            let header = Rect::from_min_size(clip.min, vec2(clip.width(), HEADER_HEIGHT));
            if show_header(ui, header, origin.x, columns, &mut table_columns) && !playing {
                action = Some(Action::Go(StepMove::To(-1)));
            }
        });
    ui.data_mut(|data| data.insert_temp(columns_id, table_columns));
    if focus.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            0.0,
            Stroke::new(1.0, theme::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    app.protocol.caption = caption;
    if dragged.is_some() && !ui.input(|i| i.pointer.any_down()) {
        app.protocol.dragged = None;
    }
    if let Some(from) = started {
        app.protocol.dragged = Some((from, app.protocol_document()));
    }
    action
}

fn allowed(app: &App, from: usize, to: usize) -> bool {
    from != to
        && app
            .wb
            .protocol_range(from)
            .is_some_and(|(min, max)| (min..=max).contains(&to))
}

/// The keys of the table (`ConstructionProtocolViewD.ConstructionKeyListener`),
/// and Alt with an arrow to move the selected element, or the one at the
/// step.
fn keys(app: &App, ui: &Ui) -> Option<Action> {
    // A key without modifiers would also be found with Alt held.
    let moved = ui.input_mut(|input| {
        if input.consume_key(Modifiers::ALT, Key::ArrowUp) {
            Some(false)
        } else {
            input
                .consume_key(Modifiers::ALT, Key::ArrowDown)
                .then_some(true)
        }
    });
    if let Some(down) = moved {
        let from = match app.wb.selected {
            Some(id) => app.wb.construction().protocol_index(id)?,
            None => usize::try_from(app.wb.construction_step()).ok()?,
        };
        let to = if down { from + 1 } else { from.checked_sub(1)? };
        return allowed(app, from, to).then_some(Action::Move(from, to));
    }
    ui.input_mut(|input| {
        let mut pressed = |key| input.consume_key(Modifiers::NONE, key);
        Some(if pressed(Key::ArrowUp) || pressed(Key::ArrowRight) {
            Action::Go(StepMove::Previous)
        } else if pressed(Key::ArrowDown) || pressed(Key::ArrowLeft) {
            Action::Go(StepMove::Next)
        } else if pressed(Key::Home) || pressed(Key::PageUp) {
            Action::Go(StepMove::To(-1))
        } else if pressed(Key::End) || pressed(Key::PageDown) {
            Action::Go(StepMove::Last)
        } else if pressed(Key::Delete) {
            Action::Delete
        } else {
            return None;
        })
    })
}

fn show_header(
    ui: &Ui,
    rect: Rect,
    origin: f32,
    columns: impl Iterator<Item = (Column, f32, f32)> + Clone,
    table: &mut TableColumns,
) -> bool {
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, theme::TOOLBAR_BG);
    let edge = Stroke::new(1.0, theme::SEPARATOR);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, edge);
    for (column, x, width) in columns.clone() {
        let cell = Rect::from_min_size(pos2(origin + x, rect.top()), vec2(width, rect.height()));
        painter.with_clip_rect(cell.intersect(rect)).text(
            cell.left_center() + vec2(PADDING, 0.0),
            Align2::LEFT_CENTER,
            column.caption(),
            FontId::proportional(13.0),
            theme::MUTED,
        );
        painter.vline(cell.right() - 0.5, rect.y_range(), edge);
    }
    let response = ui.interact(rect, table_id().with("header"), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Nagłówek protokołu"));
    let edge = |x: f32| {
        columns
            .clone()
            .find_map(|(column, left, w)| ((x - origin - left - w).abs() <= 5.0).then_some(column))
    };
    let column_at = |x: f32| {
        columns.clone().find_map(|(column, left, w)| {
            ((left..left + w).contains(&(x - origin))).then_some(column)
        })
    };
    if response.drag_started() {
        table.drag = ui
            .input(|input| input.pointer.press_origin())
            .and_then(|at| {
                edge(at.x)
                    .map(HeaderDrag::Resize)
                    .or_else(|| column_at(at.x).map(HeaderDrag::Move))
            });
    }
    if response.dragged() {
        match table.drag {
            Some(HeaderDrag::Resize(column)) => {
                let width = &mut table.widths[column as usize];
                *width = (*width + response.drag_delta().x).max(15.0);
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            Some(HeaderDrag::Move(from)) => {
                if let Some(pointer) = response.interact_pointer_pos().map(|at| at.x - origin) {
                    let start = columns.clone().find(|&(column, _, _)| column == from);
                    let target = columns
                        .clone()
                        .find(|&(_, x, w)| (x..x + w).contains(&pointer));
                    if let (Some((_, from_x, _)), Some((to, x, w))) = (start, target) {
                        // Wait until the pointer passes the target's center.
                        let center = x + w / 2.0;
                        if x > from_x && pointer > center || x < from_x && pointer < center {
                            table.move_to(from, to);
                        }
                    }
                }
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
            None => (),
        }
        ui.ctx().request_repaint();
    } else {
        table.drag = None;
        if response.hover_pos().is_some_and(|at| edge(at.x).is_some()) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
    }
    response
        .on_hover_text("Kliknij dwukrotnie, aby przejść przed pierwszy krok")
        .double_clicked()
}

#[derive(Default)]
struct Seen {
    action: Option<Action>,
    dragged: bool,
}

fn show_row(
    app: &App,
    ui: &mut Ui,
    row: &ProtocolRow,
    rect: Rect,
    columns: impl Iterator<Item = (Column, f32, f32)>,
    caption: &mut Option<CaptionEdit>,
) -> Seen {
    let mut seen = Seen::default();
    let c = app.wb.construction();
    let label = c.label(row.id);
    let id = table_id().with(label);
    let playing = app.protocol.playing.is_some();
    let step = app.wb.construction_step();
    let at_step = row.index as i32 <= step;
    let clip = ui.clip_rect();
    let painter = ui.painter().clone();
    let response = ui.interact(
        rect.intersect(clip),
        id.with("row"),
        if playing {
            Sense::click()
        } else {
            Sense::click_and_drag()
        },
    );
    seen.dragged = response.drag_started();
    let selected = app.wb.selected == Some(row.id) || app.property_selection.contains(label);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label));
    if row.index as i32 == step {
        painter.rect_filled(rect, 0.0, theme::SELECTED_ROW);
    } else if response.hovered() {
        painter.rect_filled(rect, 0.0, theme::HOVER_ROW);
    }
    if selected {
        let mark = Rect::from_min_size(rect.min, vec2(3.0, rect.height()));
        painter.rect_filled(mark, 0.0, theme::ACCENT);
    }
    let edge = Stroke::new(1.0, theme::SEPARATOR);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, edge);
    let color = if !at_step {
        theme::MUTED
    } else if app.wb.protocol_uses_colors() {
        app.wb.palette().color(row.id).egui()
    } else {
        theme::TEXT
    };
    let text = protocol::text_row(app.wb.current_rows(), row.id);
    let mut caption_cell = None;
    for (column, x, width) in columns {
        let cell = Rect::from_min_size(rect.min + vec2(x, 0.0), vec2(width, rect.height()));
        if !cell.intersects(clip) {
            continue;
        }
        painter.vline(cell.right() - 0.5, rect.y_range(), edge);
        let inner = cell.intersect(clip);
        match column {
            Column::Number => {
                let handle = ui.interact(inner, id.with("handle"), Sense::drag());
                handle.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("Przenieś: {label}"))
                });
                seen.dragged |= handle.drag_started() && !playing;
                handle.on_hover_cursor(CursorIcon::Grab);
                if row.first {
                    paint_text(&painter, cell, &row.number.to_string(), color);
                }
            }
            Column::Name => paint_text(&painter, cell, &protocol::name(c, row.id), color),
            Column::ToolIcon => {
                // an output of a custom tool shows its icon (`AlgoMacro`)
                let custom = || {
                    let (name, _) = geo_kernel::script::split_call(protocol::definition(c, text))?;
                    let tool = app.wb.custom_tool(name)?;
                    Some(geo_app_core::tools::Tool::Custom(tool.uid))
                };
                let tool = row
                    .first
                    .then(|| protocol::tool(c, row.id, text).or_else(custom))
                    .flatten();
                if let Some(tool) = tool {
                    let painter = painter.with_clip_rect(inner);
                    crate::tool_icons::paint_item(
                        &painter,
                        app.wb.custom_tools(),
                        geo_app_core::toolbar::Item::Tool(tool),
                        cell.center(),
                        11.0,
                    );
                }
            }
            Column::Description => {
                paint_text(&painter, cell, &protocol::description(c, text), color);
            }
            Column::Definition => {
                paint_text(&painter, cell, protocol::definition(c, text), color);
            }
            Column::Value => paint_text(&painter, cell, &protocol::value(c, row.id, text), color),
            Column::Caption => {
                caption_cell = Some(cell);
                match caption {
                    Some(edit) if edit.label == label => {
                        let field = TextEdit::singleline(&mut edit.draft);
                        let field = ui.put(cell.shrink(2.0), field.id(id.with("caption")));
                        if std::mem::take(&mut edit.focus) {
                            field.request_focus();
                        }
                        field.widget_info(|| {
                            WidgetInfo::labeled(Role::TextInput, true, format!("Podpis: {label}"))
                        });
                        if field.lost_focus() {
                            seen.action = Some(if ui.input(|i| i.key_pressed(Key::Escape)) {
                                Action::LeaveCaption
                            } else {
                                Action::SaveCaption
                            });
                        }
                    }
                    _ => paint_text(&painter, cell, &protocol::caption(&app.wb, row.id), color),
                }
            }
            Column::Breakpoint => {
                let on = app.wb.is_breakpoint(row.id);
                let mut checked = on;
                let place = Rect::from_center_size(cell.center(), vec2(22.0, 22.0));
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .id_salt(id.with("breakpoint"))
                        .max_rect(place),
                );
                child.set_clip_rect(inner);
                let check = child.checkbox(&mut checked, "");
                check.widget_info(|| {
                    let name = format!("Punkt zatrzymania: {label}");
                    WidgetInfo::selected(Role::CheckBox, true, on, name)
                });
                if check.clicked() {
                    seen.action = Some(Action::Breakpoint(row.id));
                }
            }
        }
    }
    if response.clicked() || response.double_clicked() {
        ui.memory_mut(|memory| memory.request_focus(table_id()));
    }
    let on_caption = response
        .interact_pointer_pos()
        .zip(caption_cell)
        .is_some_and(|(p, cell)| cell.contains(p));
    if response.double_clicked() {
        if on_caption && at_step {
            let draft = protocol::caption(&app.wb, row.id);
            seen.action = Some(Action::EditCaption(label.to_owned(), draft));
        } else if !playing {
            seen.action = Some(Action::Go(StepMove::To(row.index as i32)));
        }
    } else if response.clicked() && at_step {
        seen.action = Some(Action::Select(row.id));
    }
    seen
}

fn paint_text(painter: &Painter, cell: Rect, text: &str, color: egui::Color32) {
    if text.is_empty() {
        return;
    }
    let clip = cell.shrink2(vec2(PADDING - 2.0, 0.0));
    painter
        .with_clip_rect(clip.intersect(painter.clip_rect()))
        .text(
            cell.left_center() + vec2(PADDING, 0.0),
            Align2::LEFT_CENTER,
            first_line(text),
            FontId::proportional(14.0),
            color,
        );
}

/// Enough of a text for its cell: one line of bounded length.
fn first_line(text: &str) -> &str {
    let line = text.lines().next().unwrap_or_default();
    match line.char_indices().nth(120) {
        Some((end, _)) => &line[..end],
        None => line,
    }
}

fn act(app: &mut App, ui: &Ui, action: Action) {
    let focus_table = |ui: &Ui| ui.memory_mut(|memory| memory.request_focus(table_id()));
    match action {
        Action::Select(id) => app.select_only(Some(id)),
        Action::Go(to) => drop(app.go_to_step(to)),
        Action::Breakpoint(id) => app.wb.toggle_breakpoint(id),
        Action::Delete => {
            let step = app.wb.construction_step();
            let element = usize::try_from(step).ok();
            let id = element.and_then(|at| app.wb.construction().protocol_elements().nth(at));
            if let Some(id) = id {
                app.cancel_drag();
                app.reset_tool();
                app.delete_object(id);
                app.protocol.reveal = true;
            }
        }
        Action::Move(from, to) => {
            app.reset_tool();
            app.wb.move_protocol_element(from, to);
        }
        Action::EditCaption(label, draft) => {
            app.protocol.caption = Some(CaptionEdit {
                label,
                draft,
                focus: true,
            });
        }
        Action::SaveCaption => {
            if let Some(CaptionEdit { label, draft, .. }) = app.protocol.caption.take() {
                let c = app.wb.construction();
                let old = c.id(&label).map(|id| protocol::caption(&app.wb, id));
                if old.is_some_and(|old| old != draft) {
                    let labels = [label];
                    let saved = app.wb.edit_property(&labels, Field::Caption, &draft, None);
                    if saved.is_err() {
                        app.wb.notice = Some("Nie można zmienić podpisu.".into());
                    }
                }
            }
            focus_table(ui);
        }
        Action::LeaveCaption => {
            app.protocol.caption = None;
            focus_table(ui);
        }
    }
    ui.ctx().request_repaint();
}
