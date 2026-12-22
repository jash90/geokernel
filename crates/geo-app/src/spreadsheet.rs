//! Spreadsheet surface. Only rows and columns intersecting the clip are built.

use crate::{completion, theme, App};
use eframe::egui::{
    pos2, vec2, Align2, CursorIcon, FontId, Key, Rect, Role, ScrollArea, Sense, Stroke, TextEdit,
    TextStyle, Ui, UiBuilder, WidgetInfo,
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
mod scroll;
mod special;
mod style;
mod trace;

const HEADER_HEIGHT: f32 = 24.0;
const HEADER_WIDTH: f32 = 32.0;

enum GridAction {
    Select(Address, bool),
    Edit(Address),
    Range {
        selection: Selection,
        finished: bool,
        additive: bool,
    },
    Fill(Address),
    FillDown,
    Toggle(Address),
    PressButton(Address),
    ChooseItem(Address, usize),
    /// A header edge dragged to a new width or height.
    Resize {
        column: bool,
        index: u16,
        size: u16,
    },
    /// The block menu; `None` keeps the selection.
    Menu(Option<Selection>, eframe::egui::Pos2),
}

pub(crate) fn show(app: &mut App, ui: &mut Ui) {
    if app.spreadsheet_editor.is_none() {
        let view = app.wb.spreadsheet_view();
        let address = view
            .and_then(|view| view.selected())
            .unwrap_or(Address { column: 1, row: 1 });
        // The saved scroll position of the file, put in once; with none the
        // selected cell is scrolled into view instead.
        let scroll = view.map(|view| view.scroll()).unwrap_or([0, 0]);
        app.select_spreadsheet_cell(address);
        if let Some(editor) = &mut app.spreadsheet_editor {
            if scroll == [0, 0] {
                app.spreadsheet_scroll_pending = None;
            } else {
                app.spreadsheet_scroll_pending = Some(geo_app_core::geom::Point::new(
                    scroll[0] as f32,
                    scroll[1] as f32,
                ));
                editor.reveal = false;
            }
        }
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

    let layout = app.wb.spreadsheet_grid().layout;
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
    app.spreadsheet_grid_focus =
        ui.memory(|memory| memory.has_focus(input_id)) && !app.spreadsheet_text_active();
    let completion_key = if layout.autocomplete && app.spreadsheet_text_active() {
        completion::keys(
            ui,
            input_id,
            &app.spreadsheet_editor.as_ref().unwrap().draft,
        )
    } else {
        completion::KeyAction::None
    };
    keys::handle(app, ui, input_id, !layout.formula_bar);
    let selected = app
        .spreadsheet_editor
        .as_ref()
        .map_or(selected, |editor| editor.selected);
    let mut enter = ui
        .horizontal(|ui| {
            ui.label(selected.label());
            modes::menus(app, ui);
            keys::menu(app, ui);
            trace::button(app, ui);
            layout.formula_bar && edit_input(app, ui, input_id, focus, None, completion_key)
        })
        .inner;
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
    // The style bar of the panel (`SpreadsheetStyleBar`), when it is open:
    // `DockPanelD.isStyleBarVisible` is the switch or no title bar.
    if app.wb.allows_style_bars()
        && (app.wb.panel_style_bar(geo_app_core::dock::SPREADSHEET) || !app.wb.shows_title_bars())
    {
        style::show(app, ui);
    }
    let mut sheet = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    let summary = if matches!(app.spreadsheet_analysis, Ok(Some(_))) {
        split_summary(ui, &mut sheet)
    } else {
        None
    };
    let mut active_cell = None;
    let clicked = if sheet.width() > HEADER_WIDTH && sheet.height() > HEADER_HEIGHT {
        let editor = app.spreadsheet_editor.as_mut().unwrap();
        let end = std::mem::take(&mut editor.reveal_end).then_some(editor.selection.end);
        let active = std::mem::take(&mut editor.reveal).then_some(editor.selected);
        let reveal = end.or(active);
        let initial = app
            .spreadsheet_scroll_pending
            .take()
            .map(|at| vec2(at.x, at.y));
        let mut scroll = vec2(app.spreadsheet_scroll.x, app.spreadsheet_scroll.y);
        let mut grid_ui = ui.new_child(UiBuilder::new().id_salt("sheet").max_rect(sheet));
        grid_ui.set_clip_rect(sheet);
        let clicked = grid(
            app,
            &mut grid_ui,
            selected,
            reveal,
            &mut active_cell,
            initial,
            &mut scroll,
        );
        app.spreadsheet_scroll = geo_app_core::geom::Point::new(scroll.x, scroll.y);
        clicked
    } else {
        None
    };
    if !layout.formula_bar {
        let editing = active_cell.filter(|_| app.spreadsheet_text_active());
        if let Some(rect) = editing {
            enter = edit_input(app, ui, input_id, focus, Some(rect), completion_key);
        } else {
            let rect =
                active_cell.unwrap_or_else(|| Rect::from_min_size(sheet.min, vec2(0.0, 0.0)));
            ui.interact(rect, input_id, Sense::focusable_noninteractive());
            if focus {
                select_input_text(app, ui, input_id);
            }
        }
    }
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
            GridAction::Edit(address) => {
                if app.commit_spreadsheet_input() {
                    app.select_spreadsheet_cell(address);
                    app.spreadsheet_editor.as_mut().unwrap().editing = true;
                }
            }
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
            GridAction::Range {
                selection,
                finished,
                additive,
            } => {
                let same = app.spreadsheet_editor.as_ref().is_some_and(|editor| {
                    let old = editor.selection;
                    (additive || editor.ranges().count() == 1)
                        && (old.anchor, old.end, old.kind)
                            == (selection.anchor, selection.end, selection.kind)
                });
                if !same {
                    if additive {
                        app.add_spreadsheet_range(selection);
                    } else {
                        app.select_spreadsheet_range(selection);
                    }
                }
                if finished {
                    app.finish_spreadsheet_function();
                }
            }
            GridAction::Fill(target) => app.fill_spreadsheet(target),
            GridAction::FillDown => app.fill_spreadsheet_down(),
            GridAction::Toggle(address) => app.toggle_spreadsheet_cell(address),
            GridAction::PressButton(address) => {
                if app.commit_spreadsheet_input() {
                    app.select_spreadsheet_cell(address);
                    if let Err(error) = app.wb.click(&address.label(), None) {
                        app.wb.notice = Some(error);
                    }
                }
            }
            GridAction::ChooseItem(address, item) => {
                if app.commit_spreadsheet_input() {
                    app.select_spreadsheet_cell(address);
                    if let Some(id) = app.wb.construction().spreadsheet_cell(address) {
                        if let Err(error) = app.wb.choose_list_item(id, item) {
                            app.wb.notice = Some(error);
                        }
                    }
                }
            }
            GridAction::Resize {
                column,
                index,
                size,
            } => {
                if column {
                    app.wb
                        .set_spreadsheet_column_width(index.saturating_sub(1), size);
                } else {
                    app.wb
                        .set_spreadsheet_row_height(index.saturating_sub(1), size);
                }
            }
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

fn select_input_text(app: &App, ui: &Ui, id: eframe::egui::Id) {
    use eframe::egui::text::{CCursor, CCursorRange};
    let editor = app.spreadsheet_editor.as_ref().unwrap();
    let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(0),
        CCursor::new(editor.draft.chars().count()),
    )));
    state.store(ui.ctx(), id);
}

fn edit_input(
    app: &mut App,
    ui: &mut Ui,
    id: eframe::egui::Id,
    focus: bool,
    inline: Option<Rect>,
    completion_key: completion::KeyAction,
) -> bool {
    if focus {
        select_input_text(app, ui, id);
    }
    let editor = app.spreadsheet_editor.as_mut().unwrap();
    if ui.memory(|memory| memory.has_focus(id)) {
        completion::argument_keys(ui, id, &editor.draft);
    }
    let edit = TextEdit::singleline(&mut editor.draft)
        .id(id)
        .hint_text(label(Label::SpreadsheetInput))
        .char_limit(MAX_INPUT_BYTES)
        .lock_focus(true)
        .desired_width(f32::INFINITY);
    let response = match inline {
        Some(rect) => {
            ui.painter().rect_filled(rect, 0.0, theme::WHITE);
            ui.put(rect, edit)
        }
        None => ui.add(edit),
    };
    response
        .widget_info(|| WidgetInfo::labeled(Role::TextInput, true, label(Label::SpreadsheetInput)));
    if response.changed() || response.clicked() || response.drag_started() {
        editor.editing = true;
    }
    let layout = app.wb.spreadsheet_grid().layout;
    let complete = layout.autocomplete
        && editor.editing
        && !editor.draft.starts_with('"')
        && (!layout.equals_required || editor.draft.starts_with('='));
    let _ = completion::show(
        &response,
        &mut editor.draft,
        app.wb.construction(),
        2,
        complete,
        completion_key,
    );
    (response.has_focus() || response.lost_focus())
        && ui.input(|input| input.key_pressed(Key::Enter))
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

fn grid(
    app: &App,
    ui: &mut Ui,
    selected: Address,
    reveal: Option<Address>,
    active_cell: &mut Option<Rect>,
    initial: Option<eframe::egui::Vec2>,
    scroll: &mut eframe::egui::Vec2,
) -> Option<GridAction> {
    let mut clicked = None;
    let c = app.wb.construction();
    let editor = app.spreadsheet_editor.as_ref().unwrap();
    let selection = editor.selection;
    let extend = ui.input(|input| {
        input.modifiers.shift || (editor.range_extension_armed && input.modifiers.is_none())
    });
    let additive = ui.input(|input| input.modifiers.command) && editor.auto_target.is_none();
    // A finger scrolls the sheet; a mouse selects and scrolls by the wheel.
    let mouse = !ui.input(|input| input.has_touch_screen());
    let font = FontId::proportional(13.0);
    let layout = app.wb.spreadsheet_grid();
    let view = layout.layout;
    let special_editors = view.special_editor && app.wb.spreadsheet_shows_values();
    let header_width = if view.row_header { HEADER_WIDTH } else { 0.0 };
    let header_height = if view.column_header {
        HEADER_HEIGHT
    } else {
        0.0
    };
    *scroll = scroll::SheetScrollArea::new(view)
        // The viewport is in spreadsheet coordinates, including its scroll offset.
        .show_viewport(ui, initial, |ui, viewport| {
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
                let select =
                    Rect::from_min_max(hit.min, pos2((hit.max.x - 4.0).max(hit.min.x), hit.max.y));
                let address = Address { column, row: 1 };
                let kind = SelectionKind::Columns;
                let name = || format!("Kolumna {}", Address::column_name(column));
                if let Some(action) = header_action(ui, select, editor, address, kind, name) {
                    clicked = Some(action);
                }
                if view.column_header && header_height > 0.0 {
                    let handle = Rect::from_min_max(
                        pos2(header.right() - 2.0, header_y),
                        pos2(header.right() + 2.0, header_y + header_height),
                    );
                    let size = edge_drag(
                        ui,
                        handle,
                        ("resize_column", column),
                        format!("Szerokość kolumny {}", Address::column_name(column)),
                        false,
                        origin.x + header_width + layout.columns.edge(column - 1),
                    );
                    if let Some(size) = size {
                        clicked = Some(GridAction::Resize {
                            column: true,
                            index: column,
                            size,
                        });
                    }
                }
            }
            let corner = Rect::from_min_size(clip.min, vec2(header_width, header_height));
            let response = ui.interact(corner, ui.make_persistent_id("select_all"), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Zaznacz wszystko"));
            if response.clicked() {
                clicked = Some(GridAction::Range {
                    selection: Selection {
                        kind: SelectionKind::All,
                        ..Selection::cells(
                            Address { column: 1, row: 1 },
                            Address {
                                column: MAX_COLUMNS,
                                row: MAX_ROWS,
                            },
                        )
                    },
                    finished: true,
                    additive: false,
                });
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
                    let additive =
                        ui.data_mut(|data| *data.get_temp_mut_or_insert_with(moved, || additive));
                    if let Some((anchor, end)) = ends.and_then(|(a, b)| at(a).zip(at(b))) {
                        clicked = Some(GridAction::Range {
                            selection: Selection::cells(anchor, end),
                            finished: false,
                            additive,
                        });
                    }
                } else if response.drag_stopped() {
                    if let Some(additive) = ui.data_mut(|data| data.remove_temp::<bool>(moved)) {
                        clicked = Some(GridAction::Range {
                            selection,
                            finished: true,
                            additive,
                        });
                    }
                }
            }
            for range in editor.ranges() {
                let (first, last) = range.bounds();
                let mut highlight =
                    cell_rect(first.column, first.row).union(cell_rect(last.column, last.row));
                if matches!(range.kind, SelectionKind::Columns | SelectionKind::All) {
                    (highlight.min.y, highlight.max.y) = (body.min.y, body.max.y);
                }
                if matches!(range.kind, SelectionKind::Rows | SelectionKind::All) {
                    (highlight.min.x, highlight.max.x) = (body.min.x, body.max.x);
                }
                let highlight = highlight.intersect(body);
                if highlight.is_positive() {
                    painter.rect_filled(highlight, 0.0, theme::TOOLBAR_BG);
                }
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
                let select =
                    Rect::from_min_max(hit.min, pos2(hit.max.x, (hit.max.y - 4.0).max(hit.min.y)));
                let address = Address { column: 1, row };
                let kind = SelectionKind::Rows;
                let name = || format!("Wiersz {row}");
                if let Some(action) = header_action(ui, select, editor, address, kind, name) {
                    clicked = Some(action);
                }
                if view.row_header && header_width > 0.0 {
                    let handle = Rect::from_min_max(
                        pos2(header_x, row_rect.bottom() - 2.0),
                        pos2(header_x + header_width, row_rect.bottom() + 2.0),
                    );
                    let size = edge_drag(
                        ui,
                        handle,
                        ("resize_row", row),
                        format!("Wysokość wiersza {row}"),
                        true,
                        origin.y + header_height + layout.rows.edge(row - 1),
                    );
                    if let Some(size) = size {
                        clicked = Some(GridAction::Resize {
                            column: false,
                            index: row,
                            size,
                        });
                    }
                }
                for column in cols.clone() {
                    let address = Address { column, row };
                    let rect = cell_rect(column, row);
                    let hit = rect.intersect(body);
                    if !hit.is_positive() {
                        continue;
                    }
                    if address == selected {
                        *active_cell = Some(hit);
                    }
                    let response =
                        ui.interact(hit, ui.make_persistent_id((column, row)), Sense::click());
                    let active = editor.ranges().any(|range| range.contains(address));
                    let shown = app.wb.spreadsheet_cell_text(address);
                    let format = layout
                        .formats
                        .as_ref()
                        .map_or_else(CellFormat::default, |formats| formats.get(address));
                    let id = c.spreadsheet_cell(address).filter(|&id| app.wb.at_step(id));
                    let special = id.filter(|_| special_editors).map(|id| (id, c.kind(id)));
                    let boolean = special
                        .filter(|(_, kind)| *kind == Kind::Boolean)
                        .map(|(id, _)| id);
                    let free = boolean.and_then(|_| free_boolean(c, address));
                    let response = match id {
                        // `getLongDescriptionHTML` (`SpreadsheetMouseListenerD`)
                        Some(id) if view.tooltips => response.on_hover_ui(|ui| {
                            let definition = if c.def(id).is_free() {
                                String::new()
                            } else {
                                app.wb.shown_definition(c.label(id)).unwrap_or_default()
                            };
                            ui.label(geo_app_core::tooltip::description(
                                c,
                                id,
                                &definition,
                                app.decor.axes,
                            ));
                        }),
                        _ => response,
                    };
                    response.widget_info(|| {
                        let mut info =
                            WidgetInfo::selected(Role::Button, true, active, address.label());
                        info.current_text_value = Some(shown.clone());
                        info
                    });
                    let control = match special {
                        Some((id, Kind::List)) if !extend && !additive => {
                            let (text, chosen) = special::list(app, c, id, &response);
                            if let Some(chosen) = chosen {
                                clicked = Some(GridAction::ChooseItem(address, chosen));
                            }
                            Some(text)
                        }
                        Some((id, Kind::Button)) => Some(special::button(app, c, id)),
                        _ => None,
                    };
                    if response.clicked() && additive && !extend {
                        clicked = Some(GridAction::Range {
                            selection: Selection::cells(address, address),
                            finished: true,
                            additive: true,
                        });
                    } else if response.clicked() && free.is_some() && !extend {
                        clicked = Some(GridAction::Toggle(address));
                    } else if response.clicked()
                        && !extend
                        && special.is_some_and(|(_, kind)| kind == Kind::Button)
                    {
                        clicked = Some(GridAction::PressButton(address));
                    } else if response.double_clicked() && !extend && editor.auto_target.is_none() {
                        clicked = Some(GridAction::Edit(address));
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
                    } else if let Some(text) = control {
                        special::paint(&painter, rect, text, &font, response.hovered());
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

/// A header edge dragged to a new width or height of the cell before it.
/// `start` is the window position of that cell's near edge.
fn edge_drag(
    ui: &Ui,
    edge: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    name: String,
    vertical: bool,
    start: f32,
) -> Option<u16> {
    if !edge.is_positive() {
        return None;
    }
    let response = ui.interact(edge, ui.make_persistent_id(id), Sense::drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name.clone()));
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(if vertical {
            CursorIcon::ResizeVertical
        } else {
            CursorIcon::ResizeHorizontal
        });
    }
    let down = response.is_pointer_button_down_on();
    let at = down
        .then(|| {
            response
                .interact_pointer_pos()
                .or_else(|| ui.ctx().pointer_latest_pos())
        })
        .flatten()?;
    let size = (if vertical { at.y } else { at.x }) - start;
    // The grid's own minimum keeps a cell usable; the maximum is its index range.
    let minimum = if vertical { 16.0 } else { 32.0 };
    let maximum = if vertical {
        f32::from(MAX_ROWS)
    } else {
        f32::from(MAX_COLUMNS)
    };
    Some(size.round().clamp(minimum, maximum) as u16)
}

/// A header selects its column or row, and Shift the ones up to it.
fn header_action(
    ui: &Ui,
    hit: Rect,
    editor: &geo_app_core::spreadsheet::Editor,
    address: Address,
    kind: SelectionKind,
    name: impl Fn() -> String,
) -> Option<GridAction> {
    if !hit.is_positive() {
        return None;
    }
    let id = ui.make_persistent_id(("header", address.column, address.row, kind as u8));
    let response = ui.interact(hit, id, Sense::click());
    let selection = editor.selection;
    let active = editor.ranges().any(|range| {
        range.kind == SelectionKind::All || (range.kind == kind && range.contains(address))
    });
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, active, name()));
    let one = Selection {
        kind,
        ..Selection::cells(address, address)
    };
    if response.clicked() {
        let modifiers = ui.input(|input| input.modifiers);
        let extend = modifiers.shift && selection.kind == kind;
        let anchor = if extend { selection.anchor } else { address };
        return Some(GridAction::Range {
            selection: Selection { anchor, ..one },
            finished: true,
            additive: modifiers.command && editor.auto_target.is_none(),
        });
    }
    if response.secondary_clicked() {
        let at = response.interact_pointer_pos()?;
        return Some(GridAction::Menu((!active).then_some(one), at));
    }
    None
}
