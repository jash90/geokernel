//! What the keyboard, the fill handle and the menus of the grid do.
//!
//! Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
//! commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//!   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/view/spreadsheet/SpreadsheetKeyListenerD.java
//! Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
//! Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{
    copy_cells, fill_down_target, fill_target, BlockError, Insert, Selection, SelectionKind,
    MAX_BLOCK_CELLS,
};
use crate::app::App;
use geo_kernel::kernel::Def;
use geo_kernel::spreadsheet::{Address, MAX_COLUMNS, MAX_ROWS};
use geo_kernel::Construction;

/// Where a key moves the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// By one cell.
    Step(i32, i32),
    /// To the end of a filled block, or to the next filled cell.
    Jump(i32, i32),
    /// To the first column.
    RowStart,
    /// To the first cell.
    Start,
    /// To the last filled row and column.
    End,
}

fn step(from: Address, (columns, rows): (i32, i32)) -> Option<Address> {
    let column = u16::try_from(i32::from(from.column) + columns).ok()?;
    let row = u16::try_from(i32::from(from.row) + rows).ok()?;
    Address::new(column, row).filter(|_| column <= MAX_COLUMNS && row <= MAX_ROWS)
}

fn filled(c: &Construction, address: Address) -> bool {
    c.spreadsheet_cell(address).is_some()
}

/// The last filled row and column, each of them at or after `from`.
fn end(c: &Construction, from: Address) -> Address {
    c.spreadsheet_cells()
        .fold(from, |end, (address, _)| Address {
            column: end.column.max(address.column),
            row: end.row.max(address.row),
        })
}

impl Move {
    /// The cell reached, and whether it may extend the selection.
    fn target(self, c: &Construction, from: Address) -> (Address, bool) {
        match self {
            Self::Step(columns, rows) => (step(from, (columns, rows)).unwrap_or(from), true),
            Self::Jump(columns, rows) => {
                let start = filled(c, from);
                let mut at = from;
                while let Some(next) =
                    step(at, (columns, rows)).filter(|&next| filled(c, next) == start)
                {
                    at = next;
                }
                if start {
                    (at, true)
                } else {
                    (step(at, (columns, rows)).unwrap_or(at), false)
                }
            }
            Self::RowStart => (Address { column: 1, ..from }, true),
            Self::Start => (Address { column: 1, row: 1 }, true),
            Self::End => (end(c, from), true),
        }
    }
}

/// The value of a boolean cell without inputs.
pub fn free_boolean(c: &Construction, address: Address) -> Option<bool> {
    match c.def(c.spreadsheet_cell(address)?) {
        Def::Boolean(value) => Some(value),
        _ => None,
    }
}

impl App {
    pub fn move_spreadsheet_selection(&mut self, to: Move, extend: bool) {
        let Some(editor) = &self.spreadsheet_editor else {
            return;
        };
        let from = if extend {
            editor.selection.end
        } else {
            editor.selected
        };
        let (target, extends) = to.target(self.wb.construction(), from);
        self.cancel_spreadsheet_range_extension();
        if !self.commit_spreadsheet_input() {
            return;
        }
        if extend && extends {
            if let Some(editor) = &mut self.spreadsheet_editor {
                editor.selection.end = target;
                editor.selection.kind = SelectionKind::Cells;
                editor.reveal_end = true;
            }
            self.wb.grow_spreadsheet_to(target);
        } else {
            self.select_spreadsheet_cell(target);
        }
    }

    /// Tab moves along the row; the next Enter returns to the column where
    /// the first Tab started.
    pub fn tab_spreadsheet_selection(&mut self, back: bool) {
        let Some(editor) = &self.spreadsheet_editor else {
            return;
        };
        let column = editor.tab_return.unwrap_or(editor.selected.column);
        let before = editor.selected;
        self.move_spreadsheet_selection(Move::Step(if back { -1 } else { 1 }, 0), false);
        if let Some(editor) = &mut self.spreadsheet_editor {
            if editor.selected != before {
                editor.tab_return = Some(column);
            }
        }
    }

    /// Selects the block from the first cell to the last filled one.
    pub fn select_spreadsheet_block(&mut self) {
        let first = Address { column: 1, row: 1 };
        let last = end(self.wb.construction(), first);
        self.select_spreadsheet_range(Selection::cells(first, last));
    }

    /// The text of the selected cells, for the system clipboard.
    pub fn copy_spreadsheet(&mut self) -> Option<String> {
        let selection = self.ready_selection()?;
        match copy_cells(&self.wb, selection) {
            Ok(clip) => {
                let clip = clip?;
                let text = clip.text.clone();
                self.spreadsheet_editor.as_mut()?.clip = Some(clip);
                Some(text)
            }
            Err(error) => {
                self.spreadsheet_error(block_error(&error));
                None
            }
        }
    }

    pub fn cut_spreadsheet(&mut self) -> Option<String> {
        let text = self.copy_spreadsheet()?;
        let editor = self.spreadsheet_editor.as_mut()?;
        editor.clip = editor.clip.take().map(super::Clip::into_cut);
        self.delete_spreadsheet_cells();
        Some(text)
    }

    pub fn paste_spreadsheet(&mut self, text: &str) {
        let clip = self
            .spreadsheet_editor
            .as_ref()
            .and_then(|editor| editor.clip.clone());
        self.block_edit(|app, selection| app.wb.paste_cells(clip.as_ref(), text, selection));
    }

    pub fn delete_spreadsheet_cells(&mut self) {
        self.block_edit(|app, selection| app.wb.delete_selected_cells(selection));
    }

    /// Drags the fill handle of the selection to a cell.
    pub fn fill_spreadsheet(&mut self, to: Address) {
        let Some(selection) = self.ready_selection() else {
            return;
        };
        let Some(target) = fill_target(selection, to) else {
            return;
        };
        let filled = self.block_edit(|app, selection| app.wb.fill_cells(selection, target));
        if filled {
            let (first, last) = selection.bounds();
            let union = Selection::cells(
                Address {
                    column: first.column.min(target.0.column),
                    row: first.row.min(target.0.row),
                },
                Address {
                    column: last.column.max(target.1.column),
                    row: last.row.max(target.1.row),
                },
            );
            if let Some(editor) = &mut self.spreadsheet_editor {
                editor.selection = union;
            }
        }
    }

    /// A double click on the fill handle.
    pub fn fill_spreadsheet_down(&mut self) {
        let Some(selection) = self.ready_selection() else {
            return;
        };
        if let Some(to) = fill_down_target(self.wb.construction(), selection) {
            self.fill_spreadsheet(to);
        }
    }

    pub fn insert_spreadsheet_cells(&mut self, insert: Insert) {
        self.block_edit(|app, selection| app.wb.insert_cells(selection, insert));
    }

    /// Shows or hides the objects of the selected cells in the graphics view.
    pub fn toggle_spreadsheet_objects(&mut self) {
        if let Some(selection) = self.ready_selection() {
            self.wb.toggle_cell_objects(selection);
        }
    }

    /// Shows or hides their labels.
    pub fn toggle_spreadsheet_labels(&mut self) {
        if let Some(selection) = self.ready_selection() {
            self.wb.toggle_cell_labels(selection);
        }
    }

    pub fn delete_spreadsheet_columns(&mut self) {
        self.block_edit(|app, selection| app.wb.delete_columns(selection));
    }

    pub fn delete_spreadsheet_rows(&mut self) {
        self.block_edit(|app, selection| app.wb.delete_rows(selection));
    }

    /// A click on the checkbox of a free boolean cell.
    pub fn toggle_spreadsheet_cell(&mut self, address: Address) {
        if !self.commit_spreadsheet_input() {
            return;
        }
        if let Some(value) = free_boolean(self.wb.construction(), address) {
            let input = if value { "=false" } else { "=true" };
            if self.wb.edit_spreadsheet_cell(address, input).is_err() {
                self.spreadsheet_error(block_error(&BlockError::Line(String::new())));
                return;
            }
        }
        self.select_spreadsheet_cell(address);
    }

    /// The selection, once a pending edit is written.
    fn ready_selection(&mut self) -> Option<Selection> {
        self.cancel_spreadsheet_range_extension();
        if !self.commit_spreadsheet_input() {
            return None;
        }
        self.spreadsheet_selection()
    }

    fn block_edit(
        &mut self,
        edit: impl FnOnce(&mut Self, Selection) -> Result<(), BlockError>,
    ) -> bool {
        let Some(selection) = self.ready_selection() else {
            return false;
        };
        match edit(self, selection) {
            Ok(()) => {
                self.reload_spreadsheet_selection();
                true
            }
            Err(error) => {
                self.spreadsheet_error(block_error(&error));
                false
            }
        }
    }
}

pub fn block_error(error: &BlockError) -> String {
    match error {
        BlockError::TooLarge => format!(
            "Blok jest za duży (najwyżej {MAX_BLOCK_CELLS} komórek) lub wychodzi poza arkusz."
        ),
        BlockError::Table => "Tekst nie jest tabelą.".into(),
        BlockError::Line(_) => "Nie można zmienić tych komórek.".into(),
    }
}
