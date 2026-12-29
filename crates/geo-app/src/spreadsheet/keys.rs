//! The keys of the grid (`SpreadsheetKeyListenerD`) and the menu of a block.
//! The grid keeps focus until a cell is edited.

use crate::App;
use eframe::egui::{
    Event, Id, ImeEvent, Key, Modifiers, Popup, PopupKind, Pos2, Ui, ViewportCommand, WidgetText,
};
use geo_app_core::spreadsheet::{Insert, Move, Selection, SelectionKind};

enum Command {
    Move(Move, bool),
    Tab(bool),
    All,
    Edit,
    Enter,
    Copy,
    Cut,
    Paste(String),
    Delete,
    Undo,
    Redo,
}

fn key_command(key: Key, modifiers: Modifiers, text: bool) -> Option<Command> {
    let (shift, ctrl) = (modifiers.shift, modifiers.command);
    if modifiers.alt {
        return None;
    }
    let arrow = match key {
        Key::ArrowUp => Some((0, -1)),
        Key::ArrowDown => Some((0, 1)),
        Key::ArrowLeft if !text => Some((-1, 0)),
        Key::ArrowRight if !text => Some((1, 0)),
        _ => None,
    };
    if let Some((columns, rows)) = arrow {
        return match (text, ctrl) {
            (true, true) => None,
            (_, true) => Some(Command::Move(Move::Jump(columns, rows), shift)),
            (_, false) => Some(Command::Move(Move::Step(columns, rows), shift && !text)),
        };
    }
    match key {
        Key::Tab if !ctrl => Some(Command::Tab(shift)),
        _ if text => None,
        Key::Home if ctrl => Some(Command::Move(Move::Start, shift)),
        Key::Home => Some(Command::Move(Move::RowStart, shift)),
        Key::End => Some(Command::Move(Move::End, shift)),
        Key::A if ctrl => Some(Command::All),
        Key::F2 => Some(Command::Edit),
        Key::Enter if !ctrl => Some(Command::Enter),
        Key::Delete | Key::Backspace => Some(Command::Delete),
        Key::Z if ctrl && shift => Some(Command::Redo),
        Key::Z if ctrl => Some(Command::Undo),
        Key::Y if ctrl => Some(Command::Redo),
        _ => None,
    }
}

/// Takes the keys of the grid before the formula bar reads them.
pub(super) fn handle(app: &mut App, ui: &Ui, input: Id, inline: bool) {
    let busy = app.spreadsheet_editor.as_ref().is_none_or(|editor| {
        editor.create.is_some() || editor.trace.is_some() || editor.auto_target.is_some()
    });
    if busy || !ui.memory(|memory| memory.has_focus(input)) {
        return;
    }
    let active = app.spreadsheet_text_active();
    let mut text = active;
    let commands = ui.input_mut(|state| {
        let mut commands = Vec::new();
        state.events.retain(|event| {
            let command = match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => key_command(*key, *modifiers, text),
                Event::Copy if !text => Some(Command::Copy),
                Event::Cut if !text => Some(Command::Cut),
                Event::Paste(pasted) if !text => Some(Command::Paste(pasted.clone())),
                // the rest of the events of this frame are for the text
                Event::Text(inserted)
                | Event::Ime(ImeEvent::Commit(inserted))
                | Event::Ime(ImeEvent::Preedit { text: inserted, .. })
                    if !inserted.is_empty() =>
                {
                    text = true;
                    None
                }
                _ => None,
            };
            let taken = command.is_some();
            commands.extend(command);
            !taken
        });
        commands
    });
    if inline && text && !active {
        app.spreadsheet_editor.as_mut().unwrap().editing = true;
    }
    for command in commands {
        match command {
            Command::Move(to, extend) => app.move_spreadsheet_selection(to, extend),
            Command::Tab(back) => app.tab_spreadsheet_selection(back),
            Command::All => app.select_spreadsheet_block(),
            Command::Edit => {
                if let Some(editor) = &mut app.spreadsheet_editor {
                    editor.editing = true;
                }
            }
            Command::Enter => app.submit_spreadsheet_input(),
            Command::Copy => {
                if let Some(text) = app.copy_spreadsheet() {
                    ui.ctx().copy_text(text);
                }
            }
            Command::Cut => {
                if let Some(text) = app.cut_spreadsheet() {
                    ui.ctx().copy_text(text);
                }
            }
            Command::Paste(text) => app.paste_spreadsheet(&text),
            Command::Delete => app.delete_spreadsheet_cells(),
            Command::Undo => {
                app.undo();
            }
            Command::Redo => {
                app.redo();
            }
        }
        ui.ctx().request_repaint();
    }
}

#[derive(Clone, Copy)]
enum Entry {
    Copy,
    Cut,
    Paste,
    Delete,
    FillDown,
    Insert(Insert),
    DeleteColumns,
    DeleteRows,
    ShowObject,
    ShowLabel,
    ImportDataFile,
    StyleBar,
}

fn entries(selection: Selection) -> Vec<(Entry, String)> {
    let (first, last) = selection.bounds();
    let named = |entry, title: &str| (entry, title.to_owned());
    let mut entries = vec![
        named(Entry::Copy, "Kopiuj"),
        named(Entry::Paste, "Wklej"),
        named(Entry::Cut, "Wytnij"),
        named(Entry::Delete, "Usuń"),
    ];
    if selection.kind == SelectionKind::Cells {
        entries.push(named(Entry::FillDown, "Wypełnij w dół"));
    }
    if matches!(
        selection.kind,
        SelectionKind::Cells | SelectionKind::Columns
    ) {
        let range = match (first.column, last.column) {
            (a, b) if a == b => {
                format!("Usuń kolumnę {}", super::Address::column_name(a))
            }
            (a, b) => format!(
                "Usuń kolumny {}–{}",
                super::Address::column_name(a),
                super::Address::column_name(b)
            ),
        };
        entries.extend([
            named(Entry::Insert(Insert::Left), "Wstaw kolumnę z lewej"),
            named(Entry::Insert(Insert::Right), "Wstaw kolumnę z prawej"),
            (Entry::DeleteColumns, range),
        ]);
    }
    if matches!(selection.kind, SelectionKind::Cells | SelectionKind::Rows) {
        let range = match (first.row, last.row) {
            (a, b) if a == b => format!("Usuń wiersz {a}"),
            (a, b) => format!("Usuń wiersze {a}–{b}"),
        };
        entries.extend([
            named(Entry::Insert(Insert::Above), "Wstaw wiersz powyżej"),
            named(Entry::Insert(Insert::Below), "Wstaw wiersz poniżej"),
            (Entry::DeleteRows, range),
        ]);
    }
    entries.push(named(Entry::StyleBar, "Pasek stylu"));
    entries
}

/// Whether no cell of the selection holds an object
/// (`SpreadsheetContextMenu.isEmptySelection`).
fn empty(app: &App, selection: Selection) -> bool {
    let c = app.wb.construction();
    !c.spreadsheet_cells()
        .any(|(address, _)| selection.contains(address))
}

/// `flags`: the state of the entries for the graphics view, if there are any.
fn choose(
    ui: &mut Ui,
    selection: Selection,
    empty: bool,
    flags: [Option<bool>; 2],
) -> Option<Entry> {
    let mut entries = entries(selection);
    // `enableDataImport`
    if empty {
        entries.push((Entry::ImportDataFile, "Importuj plik danych".to_owned()));
    }
    let mut chosen = None;
    for (entry, title) in entries {
        if ui.button(WidgetText::from(title)).clicked() {
            chosen = Some(entry);
            ui.close();
        }
    }
    let shows = [
        (Entry::ShowObject, "Pokaż obiekt"),
        (Entry::ShowLabel, "Pokaż etykietę"),
    ];
    for ((entry, title), flag) in shows.into_iter().zip(flags) {
        if flag.is_some_and(|mut on| ui.checkbox(&mut on, title).clicked()) {
            chosen = Some(entry);
            ui.close();
        }
    }
    chosen
}

fn run(app: &mut App, ui: &Ui, entry: Entry) {
    match entry {
        Entry::Copy => {
            if let Some(text) = app.copy_spreadsheet() {
                ui.ctx().copy_text(text);
            }
        }
        Entry::Cut => {
            if let Some(text) = app.cut_spreadsheet() {
                ui.ctx().copy_text(text);
            }
        }
        // The text arrives as a paste event of the formula bar.
        Entry::Paste => ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste),
        Entry::Delete => app.delete_spreadsheet_cells(),
        Entry::FillDown => app.fill_spreadsheet_down(),
        Entry::Insert(insert) => app.insert_spreadsheet_cells(insert),
        Entry::DeleteColumns => app.delete_spreadsheet_columns(),
        Entry::DeleteRows => app.delete_spreadsheet_rows(),
        Entry::ShowObject => app.toggle_spreadsheet_objects(),
        Entry::ShowLabel => app.toggle_spreadsheet_labels(),
        Entry::ImportDataFile => app.files.data_path = Some(String::new()),
        Entry::StyleBar => {
            let panel = geo_app_core::dock::SPREADSHEET;
            let shown = app.wb.panel_style_bar(panel);
            app.wb.set_panel_style_bar(panel, !shown);
        }
    }
    if let Some(editor) = &mut app.spreadsheet_editor {
        editor.focus = true;
    }
    ui.ctx().request_repaint();
}

/// The block menu of the toolbar, for a screen without a second button.
pub(super) fn menu(app: &mut App, ui: &mut Ui) {
    let Some(selection) = app.spreadsheet_selection() else {
        return;
    };
    let empty = empty(app, selection);
    let flags = app.wb.cell_menu_flags(selection);
    let menu = ui.menu_button("Edycja", |ui| choose(ui, selection, empty, flags));
    super::modes::named(&menu.response, "Edycja komórek");
    if let Some(entry) = menu.inner.flatten() {
        run(app, ui, entry);
    }
}

fn popup_id(ui: &Ui) -> Id {
    ui.make_persistent_id("spreadsheet_block_menu")
}

/// Opens the block menu at the pointer.
pub(super) fn open_popup(ui: &Ui, at: Pos2) {
    ui.data_mut(|data| data.insert_temp(popup_id(ui), at));
}

pub(super) fn popup(app: &mut App, ui: &Ui) {
    let id = popup_id(ui);
    let Some(at) = ui.data(|data| data.get_temp::<Pos2>(id)) else {
        return;
    };
    let Some(selection) = app.spreadsheet_selection() else {
        return;
    };
    let empty = empty(app, selection);
    let flags = app.wb.cell_menu_flags(selection);
    let mut open = true;
    let chosen = Popup::new(id, ui.ctx().clone(), at, ui.layer_id())
        .kind(PopupKind::Menu)
        .open_bool(&mut open)
        .show(|ui| choose(ui, selection, empty, flags))
        .and_then(|shown| shown.inner);
    if !open || chosen.is_some() {
        ui.data_mut(|data| data.remove_temp::<Pos2>(id));
    }
    if let Some(entry) = chosen {
        run(app, ui, entry);
    }
}
