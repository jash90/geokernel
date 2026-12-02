//! Spreadsheet surface. Only rows and columns intersecting the clip are built.

use crate::{theme, App};
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{
    pos2, vec2, Align2, FontId, Key, Rect, Role, ScrollArea, Sense, Stroke, TextEdit, TextStyle,
    Ui, UiBuilder, WidgetInfo,
};
use geo_app_core::spreadsheet::{
    fill_target, free_boolean, Analysis, AnalysisError, CellAlign, CellFormat, SampleSummary,
    Selection, SelectionKind, SAMPLE_STATISTIC_INDICES,
};
use geo_app_core::text::{label, Label};
use geo_kernel::kernel::{Kind, Value};
use geo_kernel::spreadsheet::{Address, MAX_COLUMNS, MAX_INPUT_BYTES, MAX_ROWS};
use geo_kernel::Construction;

mod cell;
mod keys;
pub(crate) mod modes;
mod trace;

const HEADER_HEIGHT: f32 = 24.0;
const HEADER_WIDTH: f32 = 32.0;

enum GridAction {
    Select(Address, bool),
    /// A drag over the cells; `true` at its end.
    Range(Selection, bool),
    Fill(Address),
    FillDown,
    Toggle(Address),
    /// The block menu; `None` keeps the selection.
    Menu(Option<Selection>, eframe::egui::Pos2),
}

pub(crate) fn show(app: &mut App, ui: &mut Ui) {
    if app.spreadsheet_editor.is_none() {
        let address = app
            .wb
            .spreadsheet_view()
            .and_then(|view| view.selected())
            .unwrap_or(Address { column: 1, row: 1 });
        app.select_spreadsheet_cell(address);
    }
    let analysis_open = matches!(app.spreadsheet_analysis, Ok(Some(_)));
    let (first, last) = app
        .spreadsheet_editor
        .as_ref()
        .expect("spreadsheet selection")
        .selection
        .bounds();
    let paired = first.column != last.column && first.row != last.row;
    let (launch, multiple, close) = ui
        .horizontal_wrapped(|ui| {
            let buttons = if Analysis::available() {
                let title = if paired {
                    "Analiza dwóch zmiennych"
                } else {
                    "Analiza jednej zmiennej"
                };
                let launch = ui.button("Analiza");
                launch.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
                let launch = launch.on_hover_text(title).clicked();
                let multiple = ui.button("Próby");
                let title = "Analiza wielu prób";
                multiple.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
                let multiple = multiple.on_hover_text(title).clicked();
                // Reserve the close slot so opening the summary cannot move the grid.
                let close = ui.add_visible(analysis_open, eframe::egui::Button::new("×"));
                let close = analysis_open && {
                    let title = "Zamknij podsumowanie";
                    close.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
                    close.on_hover_text(title).clicked()
                };
                (launch, multiple, close)
            } else {
                (false, false, false)
            };
            ui.heading(label(Label::SpreadsheetView));
            let editor = app
                .spreadsheet_editor
                .as_mut()
                .expect("spreadsheet selection");
            ui.checkbox(&mut editor.range_extension_armed, "Zaznacz zakres");
            buttons
        })
        .inner;
    modes::dialog(app, ui);
    trace::dialog(app, ui);
    crate::app::file_notices(app, ui);

    let editor = app
        .spreadsheet_editor
        .as_mut()
        .expect("spreadsheet selection");
    let selected = editor.selected;
    let focus = std::mem::take(&mut editor.focus);
    let input_id = ui.make_persistent_id("spreadsheet_input");
    if focus {
        ui.memory_mut(|memory| memory.request_focus(input_id));
    }
    keys::handle(app, ui, input_id);
    let selected = app
        .spreadsheet_editor
        .as_ref()
        .map_or(selected, |editor| editor.selected);
    let response = ui
        .horizontal(|ui| {
            ui.label(selected.label());
            modes::menus(app, ui);
            keys::menu(app, ui);
            trace::button(app, ui);
            let editor = app
                .spreadsheet_editor
                .as_mut()
                .expect("spreadsheet selection");
            let mut text = TextEdit::load_state(ui.ctx(), input_id).unwrap_or_default();
            if focus {
                use eframe::egui::text::{CCursor, CCursorRange};
                text.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(editor.draft.chars().count()),
                )));
                text.store(ui.ctx(), input_id);
            }
            ui.add(
                TextEdit::singleline(&mut editor.draft)
                    .id(input_id)
                    .hint_text(label(Label::SpreadsheetInput))
                    .char_limit(MAX_INPUT_BYTES)
                    // Tab moves along the row; Escape leaves the sheet.
                    .lock_focus(true)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    response
        .widget_info(|| WidgetInfo::labeled(Role::TextInput, true, label(Label::SpreadsheetInput)));
    if response.clicked() || response.drag_started() {
        if let Some(editor) = &mut app.spreadsheet_editor {
            editor.editing = true;
        }
    }
    let enter = (response.has_focus() || response.lost_focus())
        && ui.input(|input| input.key_pressed(Key::Enter));
    let error = app
        .spreadsheet_editor
        .as_ref()
        .and_then(|editor| editor.error.as_deref());
    if let Some(error) = error {
        ui.colored_label(
            theme::ERROR,
            format!("{} {error}", label(Label::SpreadsheetError)),
        );
    }
    // Close from the header even if only the grid fits below the formula bar.
    if close {
        app.spreadsheet_analysis = Ok(None);
        app.cancel_spreadsheet_range_extension();
        ui.ctx().request_repaint();
    }
    if let Err(error) = app.spreadsheet_analysis {
        ui.colored_label(theme::ERROR, analysis_error(error));
    }
    let mut sheet = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    let summary = if matches!(app.spreadsheet_analysis, Ok(Some(_))) {
        split_summary(ui, &mut sheet)
    } else {
        None
    };
    let clicked = if sheet.width() > HEADER_WIDTH && sheet.height() > HEADER_HEIGHT {
        let editor = app.spreadsheet_editor.as_mut().unwrap();
        let end = std::mem::take(&mut editor.reveal_end).then_some(editor.selection.end);
        let active = std::mem::take(&mut editor.reveal).then_some(editor.selected);
        let reveal = end.or(active);
        let mut grid_ui = ui.new_child(UiBuilder::new().id_salt("sheet").max_rect(sheet));
        grid_ui.set_clip_rect(sheet);
        grid(app, &mut grid_ui, selected, reveal)
    } else {
        None
    };
    if let Ok(Some(analysis)) = &mut app.spreadsheet_analysis {
        let construction = app.wb.construction();
        if let Some(summary) = summary {
            let mut summary_ui =
                ui.new_child(UiBuilder::new().id_salt("summary").max_rect(summary));
            summary_ui.set_clip_rect(summary);
            show_analysis(analysis, construction, &mut summary_ui);
        } else {
            let _ = analysis.refresh_active(construction);
        }
    }
    keys::popup(app, ui);
    if enter {
        app.submit_spreadsheet_input();
        ui.ctx().request_repaint();
    } else if multiple {
        app.launch_multiple_spreadsheet_analysis();
        ui.ctx().request_repaint();
    } else if launch {
        if paired {
            app.launch_paired_spreadsheet_analysis();
        } else {
            app.launch_spreadsheet_analysis();
        }
        ui.ctx().request_repaint();
    } else if let Some(action) = clicked {
        match action {
            GridAction::Select(address, true) => {
                app.extend_spreadsheet_selection(address);
                app.finish_spreadsheet_function();
            }
            GridAction::Select(address, false) => {
                let keep = app
                    .spreadsheet_editor
                    .as_ref()
                    .is_some_and(|editor| editor.auto_target.is_some());
                if keep {
                    app.select_spreadsheet_range(Selection::cells(address, address));
                    app.finish_spreadsheet_function();
                } else {
                    app.cancel_spreadsheet_range_extension();
                    if app.commit_spreadsheet_input() {
                        app.select_spreadsheet_cell(address);
                    }
                }
            }
            GridAction::Range(selection, finished) => {
                let same = app.spreadsheet_selection().is_some_and(|old| {
                    (old.anchor, old.end, old.kind)
                        == (selection.anchor, selection.end, selection.kind)
                });
                if !same {
                    app.select_spreadsheet_range(selection);
                }
                if finished {
                    app.finish_spreadsheet_function();
                }
            }
            GridAction::Fill(target) => app.fill_spreadsheet(target),
            GridAction::FillDown => app.fill_spreadsheet_down(),
            GridAction::Toggle(address) => app.toggle_spreadsheet_cell(address),
            GridAction::Menu(selection, at) => {
                if let Some(selection) = selection {
                    app.select_spreadsheet_range(selection);
                }
                keys::open_popup(ui, at);
            }
        }
        ui.ctx().request_repaint();
    }
}

/// Leaves the entire viewport to the editable grid when both panes would be cramped.
fn split_summary(ui: &Ui, sheet: &mut Rect) -> Option<Rect> {
    let spacing = ui.spacing().item_spacing.y;
    // Allow room for the grid header and two ordinary cell targets, and
    // for the summary heading and its first three statistics.
    let grid_min = HEADER_HEIGHT + 2.0 * (ui.spacing().interact_size.y + spacing);
    let summary_min = ui.text_style_height(&TextStyle::Heading)
        + 3.0 * (ui.text_style_height(&TextStyle::Body) + spacing);
    let summary_max = sheet.height() - grid_min - spacing;
    if summary_max < summary_min {
        return None;
    }

    let mut summary = *sheet;
    let height = (sheet.height() * 0.5)
        .min(260.0)
        .clamp(summary_min, summary_max);
    summary.min.y = summary.max.y - height;
    sheet.max.y = summary.min.y - spacing;
    ui.painter().hline(
        sheet.x_range(),
        sheet.bottom() + spacing / 2.0,
        Stroke::new(1.0, theme::SEPARATOR),
    );
    Some(summary)
}

fn analysis_error(error: AnalysisError) -> &'static str {
    match error {
        AnalysisError::Range => "Zaznacz jeden wiersz lub jedną kolumnę (do 256 komórek).",
        AnalysisError::Cells => "Wszystkie komórki zakresu muszą zawierać skończone liczby.",
        AnalysisError::PairedRange => {
            "Zaznacz zakres dwóch wierszy lub dwóch kolumn (do 256 komórek)."
        }
        AnalysisError::SampleRange => {
            "Zaznacz co najmniej dwa wiersze i dwie kolumny (do 256 komórek)."
        }
        AnalysisError::EmptySample => "Każda próba musi zawierać co najmniej jedną liczbę.",
        AnalysisError::Pairs => "Zaznacz zakres z co najmniej jedną parą liczb.",
        AnalysisError::Evaluation => "Nie udało się obliczyć statystyk.",
    }
}

fn show_analysis(analysis: &mut Analysis, c: &Construction, ui: &mut Ui) {
    let (first, last) = analysis.endpoints();
    let range = if first == last {
        first.label()
    } else {
        format!("{}:{}", first.label(), last.label())
    };
    ui.heading(range);
    if analysis.is_multiple() {
        match analysis.refresh_multiple(c) {
            Ok(samples) => show_samples(ui, c, samples),
            Err(error) => {
                ui.colored_label(theme::ERROR, analysis_error(error));
            }
        }
        return;
    }
    if analysis.is_paired() {
        if ui.button("Zamień X i Y").clicked() {
            analysis.swap_axes();
        }
        let names = [
            "Średnia X",
            "Średnia Y",
            "Odchylenie standardowe próby X",
            "Odchylenie standardowe próby Y",
            "Korelacja Pearsona",
            "Korelacja Spearmana",
            "Sxx",
            "Syy",
            "Sxy",
        ];
        ScrollArea::vertical()
            .min_scrolled_height(0.0)
            .show(ui, |ui| match analysis.refresh_paired(c) {
                Ok(summary) => show_statistic_rows(ui, c, &names, &summary.rows),
                Err(error) => {
                    ui.colored_label(theme::ERROR, analysis_error(error));
                }
            });
        return;
    }
    ScrollArea::vertical()
        .min_scrolled_height(0.0)
        .show(ui, |ui| match analysis.refresh(c) {
            Ok(summary) => {
                show_statistic_rows(ui, c, &SUMMARY_NAMES, &summary.rows);
            }
            Err(error) => {
                ui.colored_label(theme::ERROR, analysis_error(error));
            }
        });
}

const SUMMARY_NAMES: [&str; 11] = [
    "Liczba danych",
    "Średnia",
    "Odchylenie standardowe",
    "Odchylenie standardowe próby",
    "Suma",
    "Suma kwadratów",
    "Minimum",
    "Pierwszy kwartyl",
    "Mediana",
    "Trzeci kwartyl",
    "Maksimum",
];

fn show_samples(ui: &mut Ui, c: &Construction, samples: &[SampleSummary]) {
    let row_height = ui
        .text_style_height(&TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    let headings =
        std::iter::once("Próba").chain(SAMPLE_STATISTIC_INDICES.map(|index| SUMMARY_NAMES[index]));
    let font = TextStyle::Body.resolve(ui.style());
    let mut widths: Vec<_> = headings
        .clone()
        .map(|heading| {
            let text_width = ui
                .painter()
                .layout_no_wrap(heading.into(), font.clone(), ui.visuals().text_color())
                .size()
                .x;
            (5.0 * row_height).max(text_width + ui.spacing().item_spacing.x)
        })
        .collect();
    widths[0] = widths[0].max(7.0 * row_height);
    let spacing = ui.spacing().item_spacing;
    let stride = row_height + spacing.y;
    let width = widths.iter().sum::<f32>() + (widths.len() - 1) as f32 * spacing.x;
    ScrollArea::both()
        .id_salt("spreadsheet_samples")
        .min_scrolled_height(0.0)
        .show_viewport(ui, |ui, viewport| {
            let origin = ui.max_rect().min;
            let content_height = (samples.len() + 1) as f32 * stride - spacing.y;
            ui.set_min_size(vec2(width, content_height));

            // Cancel the vertical scroll offset for the header while keeping the shared x offset.
            let header_top = origin.y + viewport.top();
            let header = Rect::from_min_size(pos2(origin.x, header_top), vec2(width, stride));
            let mut headings_ui =
                ui.new_child(UiBuilder::new().id_salt("headings").max_rect(header));
            headings_ui.set_clip_rect(header.intersect(ui.clip_rect()));
            headings_ui.horizontal(|ui| {
                for (name, &width) in headings.zip(&widths) {
                    ui.add_sized([width, row_height], eframe::egui::Label::new(name));
                }
            });

            let first = (viewport.top() / stride).floor() as usize;
            let end = ((viewport.bottom() / stride).ceil() as usize).min(samples.len());
            if first >= end {
                return;
            }
            let row_top = origin.y + (first + 1) as f32 * stride;
            let rows = Rect::from_min_max(
                pos2(origin.x, row_top),
                pos2(origin.x + width, origin.y + content_height),
            );
            let clip = ui.clip_rect();
            let mut rows_ui = ui.new_child(UiBuilder::new().id_salt("rows").max_rect(rows));
            rows_ui.set_clip_rect(Rect::from_min_max(
                pos2(clip.left(), header.bottom().min(clip.bottom())),
                clip.max,
            ));
            for sample in &samples[first..end] {
                rows_ui.horizontal(|ui| {
                    let first = sample.first.label();
                    let title = if sample.first == sample.last {
                        first
                    } else {
                        format!("{first}:{}", sample.last.label())
                    };
                    let values = std::iter::once(title)
                        .chain(sample.rows.map(|number| c.format_display_number(number)));
                    for (value, &width) in values.zip(&widths) {
                        ui.add_sized(
                            [width, row_height],
                            eframe::egui::Label::new(value).truncate(),
                        );
                    }
                });
            }
        });
}

fn show_statistic_rows(ui: &mut Ui, c: &Construction, names: &[&str], rows: &[f64]) {
    eframe::egui::Grid::new("spreadsheet_statistics").show(ui, |ui| {
        for (&name, &value) in names.iter().zip(rows) {
            ui.label(name);
            ui.label(c.format_display_number(value));
            ui.end_row();
        }
    });
}

fn grid(app: &App, ui: &mut Ui, selected: Address, reveal: Option<Address>) -> Option<GridAction> {
    let mut clicked = None;
    let c = app.wb.construction();
    let editor = app.spreadsheet_editor.as_ref().unwrap();
    let selection = editor.selection;
    let extend = ui.input(|input| {
        input.modifiers.shift || (editor.range_extension_armed && input.modifiers.is_none())
    });
    // A finger scrolls the sheet; a mouse selects and scrolls by the wheel.
    let mouse = !ui.input(|input| input.has_touch_screen());
    let font = FontId::proportional(13.0);
    let layout = app.wb.spreadsheet_grid();
    let view = layout.layout;
    let checkboxes = view.special_editor && app.wb.spreadsheet_shows_values();
    let header_width = if view.row_header { HEADER_WIDTH } else { 0.0 };
    let header_height = if view.column_header {
        HEADER_HEIGHT
    } else {
        0.0
    };
    // egui hides the bars of both directions or of none.
    let bars = if view.horizontal_bar || view.vertical_bar {
        ScrollBarVisibility::VisibleWhenNeeded
    } else {
        ScrollBarVisibility::AlwaysHidden
    };
    ScrollArea::both()
        .id_salt("spreadsheet_grid")
        .scroll_bar_visibility(bars)
        .auto_shrink([false, false])
        .min_scrolled_height(0.0)
        .animated(false)
        .show_viewport(ui, |ui, viewport| {
            let origin = ui.cursor().min;
            ui.set_min_size(vec2(
                header_width + layout.columns.edge(MAX_COLUMNS),
                header_height + layout.rows.edge(MAX_ROWS),
            ));
            let col_at = |x: f32| layout.columns.cell_at(x - header_width);
            let row_at = |y: f32| layout.rows.cell_at(y - header_height);
            let cols = col_at(viewport.left())..=col_at(viewport.right());
            let rows = row_at(viewport.top())..=row_at(viewport.bottom());
            let cell_rect = |column: u16, row: u16| {
                let left = layout.columns.edge(column - 1);
                let top = layout.rows.edge(row - 1);
                let right = layout.columns.edge(column);
                let bottom = layout.rows.edge(row);
                let body = origin + vec2(header_width, header_height);
                Rect::from_min_max(body + vec2(left, top), body + vec2(right, bottom))
            };
            let clip = ui.clip_rect();
            if let Some(cell) = reveal.map(|cell| cell_rect(cell.column, cell.row)) {
                if !clip.contains_rect(cell) {
                    ui.scroll_to_rect(cell, None);
                    ui.ctx().request_repaint();
                }
            }
            let header_y = clip.top();
            let header_x = clip.left();
            let painter = ui.painter().clone();
            painter.rect_filled(
                Rect::from_min_size(
                    pos2(clip.left(), header_y),
                    vec2(clip.width(), header_height),
                ),
                0.0,
                theme::TOOLBAR_BG,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    pos2(header_x, clip.top()),
                    vec2(header_width, clip.height()),
                ),
                0.0,
                theme::TOOLBAR_BG,
            );
            for column in cols.clone() {
                let header = cell_rect(column, 1);
                let pos = pos2(header.center().x, header_y + header_height / 2.0);
                if view.column_header && pos.x >= header_x + header_width {
                    painter.text(
                        pos,
                        Align2::CENTER_CENTER,
                        Address::column_name(column),
                        font.clone(),
                        theme::MUTED,
                    );
                }
                let hit =
                    Rect::from_x_y_ranges(header.x_range(), header_y..=header_y + header_height)
                        .intersect(Rect::everything_right_of(header_x + header_width));
                let address = Address { column, row: 1 };
                let kind = SelectionKind::Columns;
                let name = || format!("Kolumna {}", Address::column_name(column));
                if let Some(action) = header_action(ui, hit, selection, address, kind, name) {
                    clicked = Some(action);
                }
            }
            let corner = Rect::from_min_size(clip.min, vec2(header_width, header_height));
            let response = ui.interact(corner, ui.make_persistent_id("select_all"), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Zaznacz wszystko"));
            if response.clicked() {
                clicked = Some(GridAction::Range(
                    Selection {
                        kind: SelectionKind::All,
                        ..Selection::cells(
                            Address { column: 1, row: 1 },
                            Address {
                                column: MAX_COLUMNS,
                                row: MAX_ROWS,
                            },
                        )
                    },
                    true,
                ));
            }
            let body = Rect::from_min_max(clip.min + vec2(header_width, header_height), clip.max);
            let painter = painter.with_clip_rect(body);
            if mouse {
                let response = ui.interact(body, ui.make_persistent_id("cells"), Sense::drag());
                let at = |pos: eframe::egui::Pos2| {
                    let delta = body.clamp(pos) - origin;
                    Address::new(col_at(delta.x), row_at(delta.y))
                };
                let ends =
                    ui.input(|input| input.pointer.press_origin().zip(input.pointer.latest_pos()));
                // A press that has not moved yet is a click on its cell.
                let moved = response.id.with("moved");
                if response.dragged() && ui.input(|input| input.pointer.is_decidedly_dragging()) {
                    ui.data_mut(|data| data.insert_temp(moved, true));
                    if let Some((anchor, end)) = ends.and_then(|(a, b)| at(a).zip(at(b))) {
                        clicked = Some(GridAction::Range(Selection::cells(anchor, end), false));
                    }
                } else if response.drag_stopped()
                    && ui
                        .data_mut(|data| data.remove_temp::<bool>(moved))
                        .is_some()
                {
                    clicked = Some(GridAction::Range(selection, true));
                }
            }
            let (first, last) = selection.bounds();
            let mut highlight =
                cell_rect(first.column, first.row).union(cell_rect(last.column, last.row));
            if matches!(selection.kind, SelectionKind::Columns | SelectionKind::All) {
                (highlight.min.y, highlight.max.y) = (body.min.y, body.max.y);
            }
            if matches!(selection.kind, SelectionKind::Rows | SelectionKind::All) {
                (highlight.min.x, highlight.max.x) = (body.min.x, body.max.x);
            }
            let highlight = highlight.intersect(body);
            if highlight.is_positive() {
                painter.rect_filled(highlight, 0.0, theme::TOOLBAR_BG);
            }
            let edge = Stroke::new(1.0, theme::SEPARATOR);
            if layout.show_lines {
                for column in cols.clone() {
                    let right = cell_rect(column, 1).right();
                    if body.x_range().contains(right) {
                        painter.vline(right - 0.5, body.y_range(), edge);
                    }
                }
            }
            for row in rows {
                let row_rect = cell_rect(1, row);
                if layout.show_lines && body.y_range().contains(row_rect.bottom()) {
                    painter.hline(body.x_range(), row_rect.bottom() - 0.5, edge);
                }
                let y = row_rect.center().y;
                if view.row_header && y >= header_y + header_height {
                    ui.painter().text(
                        pos2(header_x + header_width / 2.0, y),
                        Align2::CENTER_CENTER,
                        row.to_string(),
                        font.clone(),
                        theme::MUTED,
                    );
                }
                let hit =
                    Rect::from_x_y_ranges(header_x..=header_x + header_width, row_rect.y_range())
                        .intersect(Rect::everything_below(body.top()));
                let address = Address { column: 1, row };
                let kind = SelectionKind::Rows;
                let name = || format!("Wiersz {row}");
                if let Some(action) = header_action(ui, hit, selection, address, kind, name) {
                    clicked = Some(action);
                }
                for column in cols.clone() {
                    let address = Address { column, row };
                    let rect = cell_rect(column, row);
                    let hit = rect.intersect(body);
                    if !hit.is_positive() {
                        continue;
                    }
                    let response =
                        ui.interact(hit, ui.make_persistent_id((column, row)), Sense::click());
                    let active = selection.contains(address);
                    let shown = app.wb.spreadsheet_cell_text(address);
                    let format = layout
                        .formats
                        .as_ref()
                        .map_or_else(CellFormat::default, |formats| formats.get(address));
                    let id = c.spreadsheet_cell(address);
                    let boolean = id.filter(|&id| checkboxes && c.kind(id) == Kind::Boolean);
                    let free = boolean.and_then(|_| free_boolean(c, address));
                    let response = match id {
                        Some(_) if view.tooltips => response.on_hover_ui(|ui| {
                            let input = c.spreadsheet_input(address).unwrap_or_default();
                            ui.label(match input.strip_prefix('=') {
                                Some(formula) => format!("{} = {formula}", address.label()),
                                None => format!("{}: {input}", address.label()),
                            });
                        }),
                        _ => response,
                    };
                    response.widget_info(|| {
                        let mut info =
                            WidgetInfo::selected(Role::Button, true, active, address.label());
                        info.current_text_value = Some(shown.clone());
                        info
                    });
                    if response.clicked() && free.is_some() && !extend {
                        clicked = Some(GridAction::Toggle(address));
                    } else if response.clicked() {
                        clicked = Some(GridAction::Select(address, extend));
                    } else if response.secondary_clicked() {
                        let keep = selection.contains(address);
                        clicked = response.interact_pointer_pos().map(|at| {
                            let cell = Selection::cells(address, address);
                            GridAction::Menu((!keep).then_some(cell), at)
                        });
                    }
                    let painter = painter.with_clip_rect(hit);
                    cell::background(&painter, rect, format, active);
                    if let Some(id) = boolean {
                        let checked = c.value(id) == Value::Number(1.0);
                        cell::checkbox(&painter, rect.center(), checked, free.is_some());
                    } else if !shown.is_empty() && rect.center().y <= body.bottom() - 5.0 {
                        let text = id.is_some_and(|id| c.kind(id) == Kind::Text);
                        let align = format.align.unwrap_or(if text {
                            CellAlign::Left
                        } else {
                            CellAlign::Right
                        });
                        // a number cut at its start would read as another one
                        if align == CellAlign::Left || rect.right() <= body.right() + 2.0 {
                            cell::text(&painter, rect, shown, &font, align, format);
                        }
                    }
                    cell::borders(&painter, rect, format);
                }
            }
            if let Some(waiting) = editor.auto_target {
                let frame = cell_rect(waiting.target.column, waiting.target.row).intersect(body);
                if frame.is_positive() {
                    painter.rect_stroke(
                        frame,
                        0.0,
                        Stroke::new(1.5, theme::MUTED),
                        eframe::egui::StrokeKind::Inside,
                    );
                }
            }
            let (first, last) = selection.bounds();
            let fillable = selection.kind == SelectionKind::Cells
                && (first != last || c.spreadsheet_cell(selected).is_some());
            if fillable {
                let corner = cell_rect(last.column, last.row).right_bottom() - vec2(5.0, 5.0);
                let handle = Rect::from_center_size(corner, vec2(8.0, 8.0));
                if body.contains_rect(handle) {
                    let response = ui.interact(
                        handle,
                        ui.make_persistent_id("spreadsheet_fill_handle"),
                        Sense::click_and_drag(),
                    );
                    response.widget_info(|| {
                        WidgetInfo::labeled(Role::Button, true, label(Label::SpreadsheetFill))
                    });
                    let pointed = ui
                        .ctx()
                        .pointer_latest_pos()
                        .filter(|pos| body.contains(*pos))
                        .and_then(|pos| {
                            let delta = pos - origin;
                            Address::new(col_at(delta.x), row_at(delta.y))
                        });
                    if response.double_clicked() {
                        clicked = Some(GridAction::FillDown);
                    } else if response.drag_stopped() {
                        clicked = pointed.map(GridAction::Fill);
                    } else if response.dragged() {
                        if let Some((from, to)) = pointed.and_then(|to| fill_target(selection, to))
                        {
                            let target = cell_rect(from.column, from.row)
                                .union(cell_rect(to.column, to.row))
                                .intersect(body);
                            painter.rect_stroke(
                                target,
                                0.0,
                                Stroke::new(1.5, theme::MUTED),
                                eframe::egui::StrokeKind::Inside,
                            );
                        }
                    }
                    painter.rect_filled(handle, 1.0, theme::TEXT);
                }
            }
        });
    clicked
}

/// A header selects its column or row, and Shift the ones up to it.
fn header_action(
    ui: &Ui,
    hit: Rect,
    selection: Selection,
    address: Address,
    kind: SelectionKind,
    name: impl Fn() -> String,
) -> Option<GridAction> {
    if !hit.is_positive() {
        return None;
    }
    let id = ui.make_persistent_id(("header", address.column, address.row, kind as u8));
    let response = ui.interact(hit, id, Sense::click());
    let active = selection.kind == SelectionKind::All
        || (selection.kind == kind && selection.contains(address));
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, active, name()));
    let one = Selection {
        kind,
        ..Selection::cells(address, address)
    };
    if response.clicked() {
        let extend = ui.input(|input| input.modifiers.shift) && selection.kind == kind;
        let anchor = if extend { selection.anchor } else { address };
        return Some(GridAction::Range(Selection { anchor, ..one }, true));
    }
    if response.secondary_clicked() {
        let at = response.interact_pointer_pos()?;
        return Some(GridAction::Menu((!active).then_some(one), at));
    }
    None
}
