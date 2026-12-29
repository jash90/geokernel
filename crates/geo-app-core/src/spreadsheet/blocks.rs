// Follows GeoGebra's EUPL 1.2 RelativeCopy, CopyPasteCut, CopyPasteAdapter
// and CellRangeProcessor.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! Edits of blocks of cells: the fill handle, the clipboard, inserted and
//! deleted rows and columns, and imported tables.

use std::collections::BTreeMap;

use geo_kernel::spreadsheet::{edit_line, Address, CopiedCells, MAX_COLUMNS, MAX_ROWS};
use geo_kernel::{Construction, Id, Kind, Value};

use super::modes::{bounds, cells, is_protected, size, used};
use super::table::{number_source, parse_table, precise, trimmed};
use super::{Selection, SelectionKind};
use crate::properties::Field;
use crate::workbench::{CellLook, LookSource, SheetChange, SheetLine, Workbench};

/// The longest expression a series of functions grows to.
const MAX_SERIES_SOURCE: usize = 4096;
/// The cells one edit of a block may write.
pub const MAX_BLOCK_CELLS: usize = 4_096;
/// The cells an imported table may have.
pub const MAX_IMPORT_CELLS: usize = 8_192;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockError {
    /// More than `MAX_BLOCK_CELLS` cells, or past the end of the sheet.
    TooLarge,
    /// Not a table.
    Table,
    /// The kernel refused the edit.
    Line(String),
}

/// Copied cells. They keep their definitions as long as the clipboard holds
/// the same text.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub text: String,
    first: Address,
    columns: u16,
    rows: u16,
    cells: Vec<Address>,
    /// The objects of the cells, for those that are deleted or defined anew
    /// before they are pasted.
    copied: CopiedCells,
    locked: Vec<bool>,
    /// How the objects looked when they were copied.
    looks: Vec<CellLook>,
    /// Cut cells are pasted as their text.
    cut: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Insert {
    Left,
    Right,
    Above,
    Below,
}

/// The cells from `from` to the cell the handle of `source` was dragged to,
/// in the direction the drag went furthest.
pub fn fill_target(source: Selection, to: Address) -> Option<(Address, Address)> {
    let (first, last) = source.bounds();
    let before = |start: u16, at: u16| start.saturating_sub(at);
    let left = before(first.column, to.column);
    let right = before(to.column, last.column);
    let up = before(first.row, to.row);
    let down = before(to.row, last.row);
    let across = left.max(right);
    let along = up.max(down);
    if across == 0 && along == 0 {
        return None;
    }
    Some(if across > along {
        if left > 0 {
            let end = Address {
                column: first.column - 1,
                row: last.row,
            };
            (
                Address {
                    column: to.column,
                    ..first
                },
                end,
            )
        } else {
            let start = Address {
                column: last.column + 1,
                row: first.row,
            };
            (
                start,
                Address {
                    column: to.column,
                    ..last
                },
            )
        }
    } else if up > 0 {
        let end = Address {
            column: last.column,
            row: first.row - 1,
        };
        (
            Address {
                row: to.row,
                ..first
            },
            end,
        )
    } else {
        let start = Address {
            column: first.column,
            row: last.row + 1,
        };
        (
            start,
            Address {
                row: to.row,
                ..last
            },
        )
    })
}

/// How many filled rows a double click on the handle gives: as far down as
/// the column beside the selection goes.
pub fn fill_down_target(c: &Construction, source: Selection) -> Option<Address> {
    let (first, last) = source.bounds();
    let filled = |column: u16, row: u16| {
        Address::new(column, row).is_some_and(|at| c.spreadsheet_cell(at).is_some())
    };
    let beside = [first.column.checked_sub(1), Some(last.column + 1)]
        .into_iter()
        .flatten()
        .find(|&column| filled(column, last.row))?;
    let mut row = last.row;
    while row < MAX_ROWS && filled(beside, row + 1) {
        row += 1;
    }
    (row > last.row).then_some(Address {
        column: last.column,
        row,
    })
}

fn block_size(first: Address, last: Address) -> Result<(), BlockError> {
    let (columns, rows) = size((first, last));
    (columns.saturating_mul(rows) <= MAX_BLOCK_CELLS)
        .then_some(())
        .ok_or(BlockError::TooLarge)
}

/// The lines of a copy of `id` in the cell `to`, `None` if the object has no
/// definition to copy.
fn copy(c: &Construction, id: Id, from: Address, to: Address) -> Option<SheetLine> {
    let source = c.relative_source(
        id,
        i32::from(to.column) - i32::from(from.column),
        i32::from(to.row) - i32::from(from.row),
    )?;
    // The copy of a conic is the line of its equation (`A2: x² + y² = B2`).
    Some(copied_line(
        geo_kernel::spreadsheet::copy_line(c, id, to, &source),
        to,
    ))
}

/// The line that writes a copy into the cell `to`. A free number that the
/// copy reads itself takes the value of the formula, as it does in the cell
/// editor (`spreadsheet-equationfill-014`).
fn copied_line(line: String, to: Address) -> SheetLine {
    let fallback = line
        .split_once('=')
        .filter(|(label, _)| label.trim() == to.label())
        .filter(|(_, formula)| geo_kernel::spreadsheet::names_cell(formula, &to.label()))
        .map(|(_, formula)| edit_line(to, &format!("={}", formula.trim())));
    SheetLine {
        line,
        fallback,
        optional: true,
    }
}

/// The cells in the order of the construction.
fn in_order(c: &Construction, cells: impl Iterator<Item = Address>) -> Vec<(Id, Address)> {
    let mut found: Vec<_> = cells
        .filter_map(|address| Some((c.spreadsheet_cell(address)?, address)))
        .collect();
    found.sort();
    found
}

/// `RelativeCopy.doDragCopy`
pub(crate) fn fill_change(
    wb: &Workbench,
    source: (Address, Address),
    target: (Address, Address),
) -> Result<SheetChange, BlockError> {
    block_size(source.0, source.1)?;
    block_size(target.0, target.1)?;
    let mut change = SheetChange {
        collects: true,
        cells: true,
        ..Default::default()
    };
    let vertical = source.0.column == target.0.column && source.1.column == target.1.column;
    let horizontal = source.0.row == target.0.row && source.1.row == target.1.row;
    // Along the direction of the fill: the source, and the cells to fill in
    // the order they are filled.
    let along = |a: Address| if vertical { a.row } else { a.column };
    let at = |address: Address, n: u16| {
        if vertical {
            Address { row: n, ..address }
        } else {
            Address {
                column: n,
                ..address
            }
        }
    };
    if !vertical && !horizontal {
        return Ok(change);
    }
    let (start, end) = (along(source.0), along(source.1));
    let (from, to) = (along(target.0), along(target.1));
    let back = to < start;
    if !back && from <= end {
        return Ok(change);
    }
    let c = wb.construction();
    let pattern = start + 1 == end
        && cells(source.0, source.1, false).iter().all(|&cell| {
            c.spreadsheet_cell(cell).is_some_and(|id| {
                matches!(
                    c.kind(id),
                    Kind::Number | Kind::Angle | Kind::Function | Kind::Point
                )
            })
        });
    let lines = cells(source.0, at(source.1, start), !vertical);
    if pattern {
        change.series = true;
        for cell in lines {
            series(wb, &mut change, at, cell, (start, end), (from, to), back);
        }
        return Ok(change);
    }
    let edge = if back { start } else { end };
    let sources = in_order(c, lines.into_iter().map(|cell| at(cell, edge)));
    for n in from..=to {
        for &(id, cell) in &sources {
            let to = at(cell, n);
            if is_protected(wb, to) {
                continue;
            }
            if let Some(line) = copy(c, id, cell, to) {
                change.lines.push(line);
                change.looks.push((LookSource::Cell(cell), to));
            }
        }
    }
    Ok(change)
}

/// A linear pattern of two cells: each new cell is a free copy of twice the
/// cell before it without the one before that.
fn series(
    wb: &Workbench,
    change: &mut SheetChange,
    at: impl Fn(Address, u16) -> Address,
    cell: Address,
    (start, end): (u16, u16),
    (from, to): (u16, u16),
    back: bool,
) {
    let c = wb.construction();
    let order: Vec<u16> = if back {
        (from..=to).rev().collect()
    } else {
        (from..=to).collect()
    };
    let (mut first, mut second) = if back {
        (at(cell, end), at(cell, start))
    } else {
        (at(cell, start), at(cell, end))
    };
    let value = |address| c.value(c.spreadsheet_cell(address).expect("a pattern cell"));
    let mut values = (value(first), value(second));
    let kind = |address: Address| c.spreadsheet_cell(address).map(|id| c.kind(id));
    let kinds = [kind(first), kind(second)];
    let angles = kinds == [Some(Kind::Angle); 2];
    let plain = |kind: &Option<Kind>| matches!(kind, Some(Kind::Number | Kind::Point));
    let literals = angles || kinds.iter().all(plain);
    // a function enters by its body, as the expression of the copy does
    let body = |address: Address| {
        let id = c.spreadsheet_cell(address)?;
        let source = (c.kind(id) == Kind::Function)
            .then(|| c.relative_source(id, 0, 0))
            .flatten()?;
        // `y = x^3`
        Some(match geo_kernel::script::find_equals(&source) {
            Some(at) => source[at + 1..].trim().to_owned(),
            None => source,
        })
    };
    let mut bodies = (body(first), body(second));
    for n in order {
        let next = at(cell, n);
        if is_protected(wb, next) {
            break;
        }
        let literal = match values {
            _ if !literals => None,
            (Value::Number(a), Value::Number(b)) => {
                let value = 2.0 * b - a;
                values = (values.1, Value::Number(value));
                Some(if angles {
                    let degrees = geo_kernel::spreadsheet::literal(value.to_degrees());
                    format!("{degrees}°")
                } else {
                    geo_kernel::spreadsheet::literal(value)
                })
            }
            // A number with a point stands for both coordinates.
            (a, b @ Value::Point { .. }) | (a @ Value::Point { .. }, b) => {
                let both = |value| match value {
                    Value::Point { x, y } => (x, y),
                    Value::Number(n) => (n, n),
                    _ => (f64::NAN, f64::NAN),
                };
                let ((ax, ay), (bx, by)) = (both(a), both(b));
                let (x, y) = (2.0 * bx - ax, 2.0 * by - ay);
                values = (values.1, Value::Point { x, y });
                Some(format!(
                    "({}, {})",
                    geo_kernel::spreadsheet::literal(x),
                    geo_kernel::spreadsheet::literal(y)
                ))
            }
            _ => None,
        };
        let source = literal.unwrap_or_else(|| match &bodies {
            (Some(a), Some(b)) => format!("2 ({b}) - ({a})"),
            _ => format!("CopyFreeObject(2*{}-{})", second.label(), first.label()),
        });
        if source.len() > MAX_SERIES_SOURCE {
            break;
        }
        if bodies.0.is_some() {
            bodies = (bodies.1, Some(source.clone()));
        }
        change.lines.push(SheetLine {
            line: format!("{} = {source}", next.label()),
            fallback: None,
            optional: true,
        });
        change.looks.push((LookSource::Cell(second), next));
        first = second;
        second = next;
    }
}

/// The text of a cell on the clipboard.
fn clip_text(wb: &Workbench, id: Id) -> String {
    let c = wb.construction();
    if let Some(text) = c.text(id) {
        return trimmed(text).to_owned();
    }
    match c.value(id) {
        Value::Number(n) if c.kind(id) == Kind::Angle => {
            format!("{}°", precise(n.to_degrees()))
        }
        Value::Number(n) => trimmed(&precise(n)).to_owned(),
        Value::Point { x, y } => format!("({}, {})", precise(x), precise(y)),
        _ => Address::parse(c.label(id))
            .map(|address| wb.spreadsheet_display(address))
            .unwrap_or_default(),
    }
}

/// The selected cells, as far as the sheet is used.
pub fn copy_cells(wb: &Workbench, selection: Selection) -> Result<Option<Clip>, BlockError> {
    let c = wb.construction();
    let Some((first, last)) = bounds(c, selection) else {
        return Ok(None);
    };
    block_size(first, last)?;
    let mut text = String::new();
    for row in first.row..=last.row {
        for column in first.column..=last.column {
            if let Some(id) = c.spreadsheet_cell(Address { column, row }) {
                text.push_str(&clip_text(wb, id));
            }
            if column != last.column {
                text.push('\t');
            }
        }
        if row != last.row {
            text.push('\n');
        }
    }
    let cells = in_order(c, cells(first, last, false).into_iter());
    let (columns, rows) = size((first, last));
    Ok(Some(Clip {
        text,
        first,
        columns: columns as u16,
        rows: rows as u16,
        copied: c.copied_cells(cells.iter().map(|&(id, _)| id)),
        locked: cells.iter().map(|&(id, _)| wb.is_fixed(id)).collect(),
        looks: cells.iter().map(|&(id, _)| wb.cell_look(id)).collect(),
        cells: cells.into_iter().map(|(_, address)| address).collect(),
        cut: false,
    }))
}

impl Clip {
    /// The same cells after they were cut.
    pub fn into_cut(self) -> Self {
        Self { cut: true, ..self }
    }

    /// Whether a paste of `text` pastes these cells.
    pub fn holds(&self, text: &str) -> bool {
        !self.cut && self.text == text
    }
}

/// Where a paste starts and, for more than one cell, ends.
fn destination(selection: Selection) -> (Address, Option<Address>) {
    let (first, last) = selection.bounds();
    match selection.kind {
        SelectionKind::Cells => (first, (first != last).then_some(last)),
        SelectionKind::Columns => (Address { row: 1, ..first }, None),
        SelectionKind::Rows => (Address { column: 1, ..first }, None),
        SelectionKind::All => (Address { column: 1, row: 1 }, None),
    }
}

/// `CopyPasteCut.pasteInternalMultiple`
fn paste_clip(
    wb: &Workbench,
    clip: &Clip,
    selection: Selection,
) -> Result<SheetChange, BlockError> {
    let c = wb.construction();
    let (start, end) = destination(selection);
    let last = end.unwrap_or(start);
    block_size(start, last)?;
    let inside = |address: Address| {
        (clip.first.column..clip.first.column + clip.columns).contains(&address.column)
            && (clip.first.row..clip.first.row + clip.rows).contains(&address.row)
    };
    let mut change = SheetChange {
        collects: true,
        cells: true,
        ..Default::default()
    };
    let mut paste = c.paste(&clip.copied);
    for column in (start.column..=last.column).step_by(usize::from(clip.columns)) {
        for row in (start.row..=last.row).step_by(usize::from(clip.rows)) {
            for (index, &from) in clip.cells.iter().enumerate() {
                let to = Address::new(
                    column + (from.column - clip.first.column),
                    row + (from.row - clip.first.row),
                )
                .ok_or(BlockError::TooLarge)?;
                let cropped = end.is_some_and(|end| to.column > end.column || to.row > end.row);
                if cropped || inside(to) {
                    continue;
                }
                if change.lines.len() >= MAX_BLOCK_CELLS {
                    return Err(BlockError::TooLarge);
                }
                let look = match paste.current(index, from) {
                    Some(_) => LookSource::Cell(from),
                    None => LookSource::Copied(Box::new(clip.looks[index].clone())),
                };
                let line = paste.line(index, from, to);
                if let Some(line) = line.map_err(|_| BlockError::TooLarge)? {
                    change.lines.push(copied_line(line, to));
                    change.looks.push((look, to));
                    change.locks.push((to, clip.locked[index]));
                }
            }
        }
    }
    Ok(change)
}

/// The line that gives a cell a text from outside: only a number or a
/// formula after `=` is more than text.
fn external(c: &Construction, address: Address, text: &str) -> SheetLine {
    let used = c.spreadsheet_cell(address).is_some();
    if let Some(number) = number_source(text) {
        return SheetLine {
            line: format!("{} = {number}", address.label()),
            fallback: None,
            optional: used,
        };
    }
    // Without `=`, an input that is not a quoted text is the text itself.
    let input = if text.starts_with('=')
        || (text.len() > 1 && text.starts_with('"') && text.ends_with('"'))
    {
        std::borrow::Cow::Borrowed(text)
    } else {
        std::borrow::Cow::Owned(geo_kernel::spreadsheet::text_input(text))
    };
    SheetLine {
        line: edit_line(address, &input),
        fallback: text
            .strip_prefix('=')
            .map(|formula| edit_line(address, formula.trim())),
        optional: used,
    }
}

/// `CopyPasteAdapter.pasteExternalMultiple`
pub(crate) fn paste_table(
    c: &Construction,
    rows: &[Vec<String>],
    selection: Selection,
    limit: usize,
) -> Result<SheetChange, BlockError> {
    let width = rows.first().map_or(0, Vec::len);
    if width == 0 {
        return Err(BlockError::Table);
    }
    let (start, end) = destination(selection);
    let (columns, lines) = size((start, end.unwrap_or(start)));
    let tiles = ((columns / width).max(1), (lines / rows.len()).max(1));
    if width.saturating_mul(rows.len()) > limit
        || (width * tiles.0).saturating_mul(rows.len() * tiles.1) > limit
        || usize::from(start.column) - 1 + width * tiles.0 > usize::from(MAX_COLUMNS)
        || usize::from(start.row) - 1 + rows.len() * tiles.1 > usize::from(MAX_ROWS)
    {
        return Err(BlockError::TooLarge);
    }
    let mut change = SheetChange {
        cells: true,
        ..Default::default()
    };
    for across in 0..tiles.0 {
        for down in 0..tiles.1 {
            for (y, row) in rows.iter().enumerate() {
                for (x, value) in row.iter().enumerate() {
                    let address = Address {
                        column: start.column + (across * width + x) as u16,
                        row: start.row + (down * rows.len() + y) as u16,
                    };
                    let value = value.trim();
                    if !value.is_empty() {
                        change.lines.push(external(c, address, value));
                    } else if c.spreadsheet_cell(address).is_some() {
                        change.clear.push(address);
                    }
                }
            }
        }
    }
    Ok(change)
}

/// Where the cells go, and how many columns or rows move over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shift {
    pub columns: bool,
    /// The first column or row that moves.
    pub start: u16,
    pub by: i32,
}

impl Shift {
    /// The new address of a cell, which may be off the sheet.
    pub fn to(self, address: Address) -> Option<Address> {
        let n = if self.columns {
            address.column
        } else {
            address.row
        };
        if n < self.start {
            return None;
        }
        let n = u16::try_from(i32::from(n) + self.by).ok()?;
        if self.columns {
            Address::new(n, address.row)
        } else {
            Address::new(address.column, n)
        }
    }
}

pub(crate) fn insert_shift(selection: Selection, insert: Insert) -> Shift {
    let (first, last) = selection.bounds();
    Shift {
        columns: matches!(insert, Insert::Left | Insert::Right),
        start: match insert {
            Insert::Left => first.column,
            Insert::Right => last.column + 1,
            Insert::Above => first.row,
            Insert::Below => last.row + 1,
        },
        by: 1,
    }
}

impl Workbench {
    /// Fills the cells of `target` from the selected ones as one undo step.
    pub fn fill_cells(
        &mut self,
        source: Selection,
        target: (Address, Address),
    ) -> Result<(), BlockError> {
        let mut change = fill_change(self, source.bounds(), target)?;
        // A series copies the look of the cell before.
        let mut locks = BTreeMap::new();
        for (from, to) in &change.looks {
            let LookSource::Cell(from) = from else {
                continue;
            };
            let locked = locks.get(from).copied().or_else(|| self.cell_lock(*from));
            locks.extend(locked.map(|locked| (*to, locked)));
        }
        change.locks = locks.into_iter().collect();
        self.change_sheet(&change).map_err(BlockError::Line)
    }

    /// Pastes the text of the clipboard, or the copied cells it still holds.
    pub fn paste_cells(
        &mut self,
        clip: Option<&Clip>,
        text: &str,
        selection: Selection,
    ) -> Result<(), BlockError> {
        let change = match clip.filter(|clip| clip.holds(text)) {
            Some(clip) => paste_clip(self, clip, selection)?,
            None => {
                let rows = parse_table(text)?;
                paste_table(self.construction(), &rows, selection, MAX_BLOCK_CELLS)?
            }
        };
        self.change_sheet(&change).map_err(BlockError::Line)
    }

    /// Replaces the sheet with a table in comma or tab separated text, as
    /// one undo step (`CopyPasteCutD.pasteFromURL`).
    pub fn import_table(&mut self, text: &str) -> Result<(), BlockError> {
        let rows = parse_table(text)?;
        let start = Address { column: 1, row: 1 };
        let mut change = paste_table(
            self.construction(),
            &rows,
            Selection::cells(start, start),
            MAX_IMPORT_CELLS,
        )?;
        change.clear = self
            .construction()
            .spreadsheet_cells()
            .filter(|&(_, id)| !self.protected(id))
            .map(|(address, _)| address)
            .collect();
        self.change_sheet(&change).map_err(BlockError::Line)
    }

    /// Deletes the selected cells that are not fixed as one undo step.
    pub fn delete_selected_cells(&mut self, selection: Selection) -> Result<(), BlockError> {
        let Some((first, last)) = bounds(self.construction(), selection) else {
            return Ok(());
        };
        let columns = matches!(selection.kind, SelectionKind::Columns | SelectionKind::All);
        self.delete_cells(first, last, columns)
            .map_err(BlockError::Line)
    }

    /// The labels of the selected objects, column by column.
    fn selected_objects(&self, selection: Selection) -> Vec<String> {
        let c = self.construction();
        let mut found: Vec<(Address, Id)> = c
            .spreadsheet_cells()
            .filter(|&(address, _)| selection.contains(address))
            .collect();
        found.sort_by_key(|(address, _)| (address.column, address.row));
        found
            .into_iter()
            .map(|(_, id)| c.label(id).to_owned())
            .collect()
    }

    /// The entries Show Object and Show Label of the menu of the selected
    /// cells, checked as the first object has them: without a flag there is
    /// no entry (`SpreadsheetContextMenu.initMenu`).
    pub fn cell_menu_flags(&self, selection: Selection) -> [Option<bool>; 2] {
        let c = self.construction();
        let first = self.selected_objects(selection).into_iter().next();
        let Some(id) = first.and_then(|label| c.id(&label)) else {
            return [None; 2];
        };
        let label = Field::ShowLabel.supports(c, id);
        [
            self.menu_show_flag(id),
            label.then(|| c.drawing_style(id).show_label),
        ]
    }

    /// Shows or hides the selected objects in the graphics view, each from
    /// its own state, as one undo step (`SpreadsheetContextMenu`).
    pub fn toggle_cell_objects(&mut self, selection: Selection) {
        let labels = self.selected_objects(selection);
        self.toggle_show_flags(&labels);
    }

    /// The same for the labels of the objects.
    pub fn toggle_cell_labels(&mut self, selection: Selection) {
        let labels = self.selected_objects(selection);
        self.toggle_all_labels(&labels);
    }

    /// Inserts a column or a row beside the selected ones.
    pub fn insert_cells(&mut self, selection: Selection, insert: Insert) -> Result<(), BlockError> {
        self.shift_cells(insert_shift(selection, insert), None)
    }

    /// Deletes the selected columns and moves the others over.
    pub fn delete_columns(&mut self, selection: Selection) -> Result<(), BlockError> {
        let (first, last) = selection.bounds();
        let shift = Shift {
            columns: true,
            start: last.column + 1,
            by: -i32::from(last.column - first.column + 1),
        };
        let end = Address {
            row: used(self.construction()).map_or(1, |a| a.row),
            ..last
        };
        self.shift_cells(shift, Some((Address { row: 1, ..first }, end)))
    }

    /// Deletes the selected rows and moves the others up.
    pub fn delete_rows(&mut self, selection: Selection) -> Result<(), BlockError> {
        let (first, last) = selection.bounds();
        let shift = Shift {
            columns: false,
            start: last.row + 1,
            by: -i32::from(last.row - first.row + 1),
        };
        let end = Address {
            column: used(self.construction()).map_or(1, |a| a.column),
            ..last
        };
        self.shift_cells(shift, Some((Address { column: 1, ..first }, end)))
    }

    fn shift_cells(
        &mut self,
        shift: Shift,
        delete: Option<(Address, Address)>,
    ) -> Result<(), BlockError> {
        let last = used(self.construction());
        let end = last.map_or(0, |a| if shift.columns { a.column } else { a.row });
        let limit = if shift.columns { MAX_COLUMNS } else { MAX_ROWS };
        if shift.by > 0 && end >= shift.start && i32::from(end) + shift.by > i32::from(limit) {
            return Err(BlockError::TooLarge);
        }
        self.move_cells(shift, delete).map_err(BlockError::Line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(label: &str) -> Address {
        Address::parse(label).unwrap()
    }

    fn block(first: &str, last: &str) -> Selection {
        Selection::cells(at(first), at(last))
    }

    fn shown(wb: &Workbench, cell: &str) -> String {
        wb.spreadsheet_display(at(cell))
    }

    fn steps(wb: &Workbench) -> usize {
        wb.undo_depth().0
    }

    #[test]
    fn a_refused_block_changes_nothing() {
        let mut wb = Workbench::from_script("A1 = 1").unwrap();
        let depth = steps(&wb);
        let rows = "1\n".repeat(MAX_BLOCK_CELLS + 1);
        let import = "1,2\n".repeat(MAX_IMPORT_CELLS / 2 + 1);
        let last = at("A9999");
        assert_eq!(
            wb.paste_cells(None, &rows, block("B1", "B1")),
            Err(BlockError::TooLarge)
        );
        assert_eq!(wb.import_table(&import), Err(BlockError::TooLarge));
        assert_eq!(
            wb.fill_cells(block("A1", "A1"), (at("A2"), last)),
            Err(BlockError::TooLarge)
        );
        assert_eq!(
            wb.paste_cells(None, "1\n2", Selection::cells(last, last)),
            Err(BlockError::TooLarge)
        );
        wb.delete_selected_cells(block("C1", "D9")).unwrap();
        assert_eq!(steps(&wb), depth);
        assert_eq!(wb.construction().spreadsheet_cells().count(), 1);
    }

    #[test]
    fn a_series_of_functions_stays_bounded() {
        let mut wb = Workbench::from_script("A1(x) = x^2\nA2(x) = 2x").unwrap();
        wb.fill_cells(block("A1", "A2"), (at("A3"), at("A300")))
            .unwrap();
        assert!(wb.construction().spreadsheet_cells().count() < 40);
    }

    #[test]
    fn the_steps_of_a_session_undo_one_by_one_and_replay() {
        let mut wb = Workbench::default();
        let mut states = Vec::new();
        let mut step = |wb: &mut Workbench, edit: &dyn Fn(&mut Workbench)| {
            let depth = steps(wb);
            let cells = |wb: &Workbench| -> Vec<(Address, String)> {
                let mut cells: Vec<_> = wb
                    .construction()
                    .spreadsheet_cells()
                    .map(|(at, _)| (at, wb.spreadsheet_display(at)))
                    .collect();
                cells.sort();
                cells
            };
            // A sheet built again shows the empty cells that expressions
            // name, which the edits kept empty (`isEmptySpreadsheetCell`).
            let rebuilt = |cells: Vec<(Address, String)>, kept: &[(Address, String)]| {
                for cell in kept {
                    assert!(cells.contains(cell), "{cell:?} in {cells:?}");
                }
                assert!(cells
                    .iter()
                    .all(|cell| kept.contains(cell) || cell.1 == "?"));
            };
            let before = cells(wb);
            edit(wb);
            assert_eq!(steps(wb), depth + 1);
            let after = cells(wb);
            assert!(wb.undo());
            rebuilt(cells(wb), &before);
            assert!(wb.redo());
            let redone = cells(wb);
            rebuilt(redone.clone(), &after);
            let mut again = Workbench::default();
            again
                .load_bytes(&wb.export_ggb(None).unwrap(), "again")
                .unwrap();
            assert_eq!(cells(&again), redone);
            states.push(after);
        };
        step(&mut wb, &|wb| wb.import_table("1;2\n3;4").unwrap());
        step(&mut wb, &|wb| {
            wb.edit_spreadsheet_cell(at("C1"), "=A1+$B$1").unwrap()
        });
        step(&mut wb, &|wb| {
            wb.fill_cells(block("C1", "C1"), (at("C2"), at("C2")))
                .unwrap()
        });
        step(&mut wb, &|wb| {
            wb.insert_cells(block("A1", "A1"), Insert::Left).unwrap()
        });
        step(&mut wb, &|wb| wb.delete_rows(block("A1", "A1")).unwrap());
        step(&mut wb, &|wb| {
            wb.delete_selected_cells(block("A1", "Z1")).unwrap()
        });
        assert_eq!(states.len(), 6);
    }

    #[test]
    fn a_cut_cell_is_pasted_once_the_original_is_gone() {
        let mut wb = Workbench::from_script("A1 = 2\nB1 = A1 + 1").unwrap();
        let clip = copy_cells(&wb, block("B1", "B1")).unwrap().unwrap();
        let text = clip.text.clone();
        assert!(clip.holds(&text));
        let clip = clip.into_cut();
        assert!(!clip.holds(&text));
        wb.delete_selected_cells(block("B1", "B1")).unwrap();
        wb.paste_cells(Some(&clip), &text, block("C3", "C3"))
            .unwrap();
        assert_eq!(shown(&wb, "C3"), "3");
    }

    #[test]
    fn a_function_cell_can_be_unlocked_for_deletion_after_reopening() {
        use crate::properties::Field;

        let mut wb = Workbench::from_script("A1 = x^2").unwrap();
        let selection = block("A1", "A1");
        wb.delete_selected_cells(selection).unwrap();
        let id = wb.construction().id("A1").unwrap();
        assert_eq!(wb.property_value(id, Field::Fixed), "true");
        wb.edit_property(&["A1".into()], Field::Fixed, "false", None)
            .unwrap();

        let bytes = wb.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "unlocked-function").unwrap();
        reopened.delete_selected_cells(selection).unwrap();
        assert!(reopened.construction().id("A1").is_none());
    }

    #[test]
    fn spreadsheet_angles_in_degrees_minutes_and_seconds_survive_reopening() {
        use crate::options::Opt;

        let mut wb = Workbench::from_script("A1 = 30.5°\nB1 = {A1}").unwrap();
        wb.set_option(Opt::AngleUnit, "2").unwrap();
        let check = |wb: &Workbench| {
            assert_eq!(shown(wb, "A1"), "30°30'0″");
            assert_eq!(shown(wb, "B1"), "{30°30'0″}");
        };
        check(&wb);

        let bytes = wb.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "angles").unwrap();
        check(&reopened);
    }

    #[test]
    fn formats_shift_as_the_reference_shifts_them() {
        // `CellFormat.shiftFormats` with the extent of a map read from a
        // file: an inserted row moves nothing, a deleted row clears the
        // formats of its first row.
        let xml = r#"<geogebra format="5.0"><spreadsheetView>
            <spreadsheetCellFormat formatMap="0,0,a,0:0,3,c,-65536"/></spreadsheetView>
            <construction><element type="numeric" label="A1"><value val="1"/></element>
            </construction></geogebra>"#;
        let mut wb = Workbench::default();
        wb.load_bytes(xml.as_bytes(), "formats").unwrap();
        let background = |wb: &Workbench, cell| {
            wb.spreadsheet_grid()
                .formats
                .as_ref()
                .unwrap()
                .get(at(cell))
                .background
        };
        assert_eq!(background(&wb, "A4"), Some([255, 0, 0]));
        wb.insert_cells(block("A2", "A2"), Insert::Above).unwrap();
        assert_eq!(background(&wb, "A4"), Some([255, 0, 0]));
        assert_eq!(background(&wb, "A5"), None);
        wb.delete_rows(Selection {
            kind: SelectionKind::Rows,
            ..block("A4", "A4")
        })
        .unwrap();
        assert_eq!(background(&wb, "A4"), None);
        let bytes = wb.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "reopened").unwrap();
        assert_eq!(background(&reopened, "A4"), None);
        let align = |wb: &Workbench| {
            wb.spreadsheet_grid()
                .formats
                .as_ref()
                .unwrap()
                .get(at("A1"))
                .align
        };
        assert_eq!(align(&reopened), align(&wb));
        assert!(align(&wb).is_some());
    }
}
