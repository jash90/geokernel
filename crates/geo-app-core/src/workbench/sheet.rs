//! Changes of many cells of the spreadsheet as one undo step.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::cell_looks::{labels, LookSource, Takes};
use super::{ToolUse, Workbench};
use crate::scriptlog::rename::moved;
use crate::spreadsheet::Shift;
use geo_kernel::kernel::{Construction, Id, Kind};
use geo_kernel::script::saved::Property;
use geo_kernel::spreadsheet::{edit_line, is_fill_line, Address};

/// Cells to delete, then lines to run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetChange {
    pub clear: Vec<Address>,
    pub lines: Vec<SheetLine>,
    /// Copies and what they take their look from.
    pub looks: Vec<(LookSource, Address)>,
    /// The copies continue a linear pattern: they take no show flag
    /// (`RelativeCopy.doCopyNoStoringUndoInfo1`).
    pub series: bool,
    /// The lines write cells: what they make is auxiliary.
    pub cells: bool,
    /// What the lines make is shown, whatever it is.
    pub shows: bool,
    /// Copies and the lock of the object they are made of.
    pub locks: Vec<(Address, bool)>,
    /// Whether the cells that are defined anew are replaced all at once
    /// after the new ones were made (`Construction.startCollectingRedefineCalls`).
    pub collects: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SheetLine {
    pub line: String,
    /// Runs instead when `line` fails. Without one the change fails.
    pub fallback: Option<String>,
    /// The change goes on without the line if it fails.
    pub optional: bool,
}

impl SheetLine {
    /// The cell that the line defines.
    fn target(&self) -> Option<Address> {
        let at = self.line.find([':', '='])?;
        Address::parse(self.line[..at].trim())
    }

    /// What the line writes into the cell, as it could be typed.
    fn input(&self) -> String {
        let Some((_, source)) = self.line.split_once([':', '=']) else {
            return String::new();
        };
        geo_kernel::spreadsheet::stored_input(source).unwrap_or_else(|| source.trim().to_owned())
    }
}

impl From<String> for SheetLine {
    fn from(line: String) -> Self {
        Self {
            line,
            fallback: None,
            optional: false,
        }
    }
}

impl Workbench {
    /// Grows the spreadsheet view to its cells (`SpreadsheetViewD.update`).
    pub(super) fn grow_spreadsheet_to_cells(&mut self) {
        let Some(view) = &mut self.file_spreadsheet_view else {
            return;
        };
        if let Some((row, column)) = self
            .construction
            .spreadsheet_cells()
            .map(|(address, _)| (address.row, address.column))
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
        {
            view.grow_to(geo_kernel::spreadsheet::Address { column, row });
        }
    }

    /// Shows the spreadsheet grid up to the cell, growing the sheet as the
    /// table of the reference grows with its selection.
    pub(crate) fn grow_spreadsheet_to(&mut self, address: geo_kernel::spreadsheet::Address) {
        if let Some(view) = &mut self.file_spreadsheet_view {
            view.grow_to(address);
        }
    }

    /// Sets the width of one column of the spreadsheet view.
    pub fn set_spreadsheet_column_width(&mut self, column: u16, width: u16) {
        self.file_spreadsheet_view
            .get_or_insert_with(Default::default)
            .set_cell_size(true, column, width);
        self.mark_unsaved();
    }

    /// Sets the height of one row of the spreadsheet view.
    pub fn set_spreadsheet_row_height(&mut self, row: u16, height: u16) {
        self.file_spreadsheet_view
            .get_or_insert_with(Default::default)
            .set_cell_size(false, row, height);
        self.mark_unsaved();
    }

    /// The format the spreadsheet draws in a cell.
    pub fn spreadsheet_cell_format(
        &self,
        address: geo_kernel::spreadsheet::Address,
    ) -> geo_import::CellFormat {
        self.file_spreadsheet_view
            .as_ref()
            .map_or_else(Default::default, |view| view.cell_format(address))
    }

    /// Sets or clears one format of a block of cells (`CellFormat.setFormat`).
    pub fn set_spreadsheet_cell_format(
        &mut self,
        first: geo_kernel::spreadsheet::Address,
        last: geo_kernel::spreadsheet::Address,
        token: &str,
        value: Option<&str>,
    ) {
        self.file_spreadsheet_view
            .get_or_insert_with(Default::default)
            .set_cell_format(first, last, token, value);
        self.mark_unsaved();
        self.version += 1;
    }

    /// Whether a block edit leaves the object alone.
    pub fn is_fixed(&self, id: Id) -> bool {
        self.fixed(id)
    }

    /// Applies the change as one undo step. The objects that depend on a
    /// deleted cell go with it. If a line fails, nothing changes.
    pub fn change_sheet(&mut self, change: &SheetChange) -> Result<(), String> {
        if change.clear.is_empty() && change.lines.is_empty() {
            return Ok(());
        }
        let result = self.outside_tool_use(|w| w.change_sheet_in_use(change, true));
        if result.is_ok() {
            // a table from outside can hold the line of a control
            self.review_script_consent();
            self.grow_spreadsheet_to_cells();
        }
        result
    }

    fn change_sheet_in_use(&mut self, change: &SheetChange, stored: bool) -> Result<(), String> {
        let mut lost = false;
        let result = self.sheet_use(false, |w| {
            let lines = w.clear_cells(&change.clear)?;
            w.exec_lines(&lines, true)?;
            let used: Vec<_> = (change.lines.iter())
                .filter_map(|line| Some((line, line.target()?)))
                .filter_map(|(line, cell)| Some((line.input(), cell, w.used_cell(cell)?)))
                .collect();
            let formulas = if change.collects {
                w.formula_cells()
            } else {
                Vec::new()
            };
            let before = (change.cells || change.shows).then(|| labels(&w.construction));
            // The command of a series makes the number that it is.
            if change.series {
                w.run_sheet_lines(&change.lines, change.collects)?;
            } else {
                let lines = change.lines.iter().map(|line| w.class_keeping(line));
                let lines: Vec<SheetLine> = lines.collect();
                w.run_sheet_lines(&lines, change.collects)?;
            }
            lost = w.loses_a_formula(&w.construction, &formulas, |cell| {
                change.lines.iter().any(|line| line.target() == Some(cell))
            });
            if lost {
                return Err("a cell cannot read the new definitions".into());
            }
            // A copy takes the look of its source instead.
            for (input, cell, old) in &used {
                w.keep_cell_look(*cell, old, input);
            }
            if let Some(before) = &before {
                if change.cells {
                    let written = change.lines.iter().filter_map(SheetLine::target);
                    w.flag_new_cells(before, written);
                } else {
                    w.log.hidden.retain(|label| before.contains(label));
                }
            }
            let takes = if change.series {
                Takes::Style
            } else {
                Takes::All
            };
            w.carry_looks(&change.looks, takes);
            for &(cell, locked) in &change.locks {
                w.copy_lock(cell, locked);
            }
            if let Some(tool_use) = w.tool_use.as_mut().filter(|_| !stored) {
                tool_use.changed = false;
            }
            Ok(())
        });
        if !lost || !stored {
            return result;
        }
        // `processCollectedRedefineCalls` cannot build the construction with
        // the new definitions: the used cells stay and the new ones are made.
        // The error ends the event before its undo point.
        let cells = self.construction.spreadsheet_cells();
        let used: BTreeSet<Address> = cells.map(|(cell, _)| cell).collect();
        let new = |line: &&SheetLine| line.target().is_some_and(|cell| !used.contains(&cell));
        let lines = change.lines.iter().filter(new).cloned();
        // `setAllVisualProperties` gave the cells that stay the look of their
        // sources before that, the show flag as well, and a shown number,
        // angle or truth value cannot be locked (`isFixable`).
        let shows = |to: Address| {
            let mut sources = change.looks.iter().filter(|look| look.1 == to);
            sources.any(|(from, _)| self.source_is_shown(from))
        };
        let fits = |&&(cell, locked): &&(Address, bool)| {
            let id = self.construction.spreadsheet_cell(cell);
            let kind = id.map(|id| self.construction.kind(id));
            let scalar = matches!(kind, Some(Kind::Number | Kind::Angle | Kind::Boolean));
            !(locked && scalar && shows(cell))
        };
        let new = SheetChange {
            lines: lines.collect(),
            locks: change.locks.iter().filter(fits).copied().collect(),
            ..change.clone()
        };
        let undrawn = (change.looks.iter()).filter(|(from, _)| !self.source_is_drawn(from));
        let undrawn: Vec<Address> = undrawn.map(|&(_, to)| to).collect();
        self.change_sheet_in_use(&new, false)?;
        // The construction is read again from its file, which has no tag for
        // the flags of a formula.
        self.read_untagged_looks();
        for cell in undrawn {
            let c = &self.construction;
            let formula = |&id: &Id| c.is_undrawn_scalar_formula(id);
            if c.spreadsheet_cell(cell).filter(formula).is_some() {
                self.log.hidden.insert(cell.label());
            }
        }
        Ok(())
    }

    /// Whether the cell is locked, `None` for one that holds nothing.
    pub(crate) fn cell_lock(&self, cell: Address) -> Option<bool> {
        let c = &self.construction;
        let id = c.spreadsheet_cell(cell)?;
        (!c.is_blank_cell(id)).then(|| self.fixed(id))
    }

    /// A new definition typed into a cell takes the lock of the old one
    /// (`Construction.replace` with `setAllVisualProperties`). A number and a
    /// truth value that are shown cannot be locked (`isFixable`).
    pub(super) fn keep_lock(&mut self, cell: Address, locked: bool) {
        let c = &self.construction;
        let free = c.spreadsheet_cell(cell).is_none_or(|id| {
            matches!(c.kind(id), Kind::Number | Kind::Angle | Kind::Boolean) && self.show_flag(id)
        });
        if !(locked && free) {
            self.copy_lock(cell, locked);
        }
    }

    /// Whether the cell holds a line that no equation gave a form of its own
    /// (`Line(A, B)`).
    pub(super) fn holds_plain_line(&self, cell: Address) -> bool {
        let c = &self.construction;
        let line = c.spreadsheet_cell(cell);
        line.is_some_and(|id| c.kind(id) == Kind::Line && c.equation_form(id).is_none())
    }

    /// The equation typed over such a line keeps the implicit form
    /// (`spreadsheet-equationform`).
    pub(super) fn keep_plain_form(&mut self, cell: Address) {
        let c = &self.construction;
        let typed = c.spreadsheet_cell(cell).filter(|&id| {
            c.kind(id) == Kind::Line && matches!(c.def(id), geo_kernel::Def::Equation(_))
        });
        let Some(id) = typed else {
            return;
        };
        let property = Property::EquationForm {
            label: c.label(id).to_owned(),
            form: geo_kernel::kernel::EquationForm::Implicit,
        };
        if property.apply(&mut self.construction).is_ok() {
            self.log.record_saved_property(property);
        }
    }

    /// `GeoElement.setFixed` of a copy (`setAllVisualProperties`).
    pub(super) fn copy_lock(&mut self, cell: Address, locked: bool) {
        use crate::properties::Field;
        let c = &self.construction;
        let Some(id) = c.spreadsheet_cell(cell) else {
            return;
        };
        let label = c.label(id).to_owned();
        let fixable = || {
            Field::Fixed.supports_with(c, self.saved_style(&label), id)
                && self.offers_to(Field::Fixed, id)
        };
        if self.fixed(id) == locked || locked && !fixable() {
            return;
        }
        let mut style = Box::new(c.appearance(id).clone());
        style.fixed = Some(locked);
        let property = Property::Appearance { label, style };
        if property.apply(&mut self.construction).is_ok() {
            self.log.record_saved_property(property);
        }
    }

    /// The cells that hold no text.
    pub(super) fn formula_cells(&self) -> Vec<Address> {
        let c = &self.construction;
        c.spreadsheet_cells()
            .filter(|&(_, id)| c.kind(id) != Kind::Text)
            .map(|(address, _)| address)
            .collect()
    }

    /// Whether one of the cells `formulas` that is not `written` is only a
    /// text in the construction `next`. `Construction.replace` reads the
    /// saved formulas and gives up when one cannot be evaluated, while the
    /// replay of a cell edit keeps such an input as a text.
    pub(super) fn loses_a_formula(
        &self,
        next: &Construction,
        formulas: &[Address],
        written: impl Fn(Address) -> bool,
    ) -> bool {
        formulas.iter().any(|&cell| {
            let id = next.spreadsheet_cell(cell);
            id.is_some_and(|id| next.is_independent_text(id)) && !written(cell)
        })
    }

    pub(super) fn sheet_step(
        &mut self,
        change: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        self.outside_tool_use(|w| w.sheet_use(false, change))
    }

    fn sheet_use(
        &mut self,
        changed: bool,
        change: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        self.tool_use = Some(ToolUse {
            snapshot: self.copy(&self.log),
            conic_order: self.current_conic_order(),
            file_object_styles: self.file_object_styles.clone(),
            label_presentation: self.label_presentation.clone(),
            changed,
        });
        match change(self) {
            Ok(()) => {
                self.end_tool_use();
                Ok(())
            }
            Err(error) => {
                self.cancel_tool_use();
                Err(error)
            }
        }
    }

    /// A cell that others read takes a definition of another kind: the
    /// construction is built again with it in its place
    /// (`Construction.replace`), and the readers follow.
    fn replace_in_sheet_use(
        &mut self,
        line: &str,
        error: String,
        collects: bool,
    ) -> Result<(), String> {
        let target = geo_kernel::script::assignment_target(&self.construction, line)
            .ok_or_else(|| error.clone())?;
        let label = self.construction.label(target).to_owned();
        let next = self
            .log
            .replaced(&label, line)
            .ok_or_else(|| error.clone())?;
        let untagged = self.untagged_readers(target);
        let locks = self.reader_locks(target);
        let restored = self.restore_redefined(next, target, line, !collects);
        restored.map_err(|refused| refused.unwrap_or(error))?;
        self.read_again_by_default(&untagged);
        self.keep_reader_locks(locks);
        self.construction.forget_blank_cells();
        if let Some(tool_use) = &mut self.tool_use {
            tool_use.changed = true;
        }
        Ok(())
    }

    /// The line that writes a number into a used cell as an object of the
    /// class that the cell has.
    fn class_keeping(&self, line: &SheetLine) -> SheetLine {
        let c = &self.construction;
        let used = line.target().and_then(|cell| c.spreadsheet_cell(cell));
        let kept = used.and_then(|id| {
            let (name, body) = line.line.split_once('=')?;
            (name.trim() == c.label(id))
                .then(|| c.type_preserving_line(id, body.trim()))
                .flatten()
        });
        SheetLine {
            line: kept.unwrap_or_else(|| line.line.clone()),
            ..line.clone()
        }
    }

    fn run_sheet_lines(&mut self, lines: &[SheetLine], collects: bool) -> Result<(), String> {
        let single = |line: &SheetLine| line.fallback.is_some() || line.optional;
        for group in lines.chunk_by(|a, b| !single(a) && !single(b)) {
            if let [entry] = group {
                let result = self.run_sheet_line(&entry.line, collects).or_else(|error| {
                    if let Some(fallback) = &entry.fallback {
                        self.run_sheet_line(fallback, collects)
                    } else {
                        Err(error)
                    }
                });
                if !entry.optional {
                    result?;
                }
                continue;
            }
            let sources: Vec<String> = group.iter().map(|line| line.line.clone()).collect();
            match self.exec_lines(&sources, true) {
                Err(error) if Self::requires_redefinition_replay(&error) => {
                    for line in &sources {
                        self.run_sheet_line(line, collects)?;
                    }
                }
                result => result?,
            }
        }
        Ok(())
    }

    fn run_sheet_line(&mut self, line: &String, collects: bool) -> Result<(), String> {
        match self.exec_lines(std::slice::from_ref(line), true) {
            Err(_) if self.kept_chart(line).is_some() => {
                if let Some(tool_use) = &mut self.tool_use {
                    tool_use.changed = true;
                }
                Ok(())
            }
            Err(error) if Self::requires_redefinition_replay(&error) => {
                self.replace_in_sheet_use(line, error, collects)
            }
            result => result,
        }
    }

    /// Deletes a block, if one is given, and moves the cells after it, as
    /// one undo step. A cell whose new place is taken stays.
    pub(crate) fn move_cells(
        &mut self,
        shift: Shift,
        delete: Option<(Address, Address)>,
    ) -> Result<(), String> {
        self.sheet_step(|w| {
            let held = match delete {
                Some((first, last)) => w.delete_cell_block(first, last, shift.columns)?,
                None => Vec::new(),
            };
            let mut cells: Vec<Address> = w
                .construction
                .spreadsheet_cells()
                .map(|(address, _)| address)
                .collect();
            cells.sort_by_key(|a| (a.column, a.row));
            let mut taken: BTreeSet<Address> = BTreeSet::new();
            if shift.by < 0 {
                for &address in &cells {
                    match shift.to(address) {
                        Some(to) if !taken.contains(&to) => {}
                        _ => {
                            taken.insert(address);
                        }
                    }
                }
            }
            let to = |address: Address| shift.to(address).filter(|_| !taken.contains(&address));
            let formulas: Vec<Address> = w.formula_cells();
            let next = w.log.move_cells(&to, &w.construction)?;
            if next == w.log {
                return Ok(());
            }
            let styles = w
                .file_object_styles
                .iter()
                .map(|(label, style)| (moved(label, &to).into(), style.clone()))
                .collect();
            // `CellRangeProcessor` starts at the end where there is room, and
            // every new name comes with an `updateCascade`.
            let along = |a: &Address| i32::from(if shift.columns { a.column } else { a.row });
            cells.sort_by_key(|a| if shift.by > 0 { -along(a) } else { along(a) });
            let pairs = cells
                .iter()
                .filter_map(|&cell| Some((cell.label(), to(cell)?.label())));
            let pairs: Vec<_> = pairs.collect();
            w.restore_renamed(next, false, Some(Arc::new(styles)), &pairs, None)?;
            let formulas: Vec<Address> = formulas
                .into_iter()
                .map(|cell| to(cell).unwrap_or(cell))
                .collect();
            if w.loses_a_formula(&w.construction, &formulas, |_| false) {
                return Err("a cell cannot read the cells at their new places".into());
            }
            for (_, label) in &pairs {
                if let Some(id) = w.construction.id(label) {
                    w.construction.settle_tangents(id);
                }
            }
            // The cells only get new names: what lost its value stays so.
            w.empty_held_cells(&held)?;
            if let Some(tool_use) = &mut w.tool_use {
                tool_use.changed = true;
            }
            Ok(())
        })?;
        // `CellRangeProcessor`: the formats follow (`shiftFormats`); the
        // sizes and the traces keep their places.
        if let Some(view) = &mut self.file_spreadsheet_view {
            use geo_import::ShiftDirection::*;
            let direction = match (shift.columns, shift.by > 0) {
                (true, true) => Right,
                (true, false) => Left,
                (false, true) => Down,
                (false, false) => Up,
            };
            view.shift_formats(i32::from(shift.start) - 1, shift.by.abs(), direction);
        }
        self.grow_spreadsheet_to_cells();
        Ok(())
    }

    /// Removes the cells from the journal with one replay. Old fill entries
    /// which still share a journal line are emptied in place.
    pub(super) fn clear_cells(&mut self, cells: &[Address]) -> Result<Vec<String>, String> {
        let mut next = self.copy(&self.log);
        let mut lines = Vec::new();
        let mut removed = Vec::new();
        let made: BTreeMap<&str, bool> = self
            .log
            .entries()
            .flat_map(|entry| {
                let shared_fill = entry.labels.len() > 1 && is_fill_line(&entry.line);
                entry
                    .labels
                    .iter()
                    .map(move |label| (label.as_str(), shared_fill))
            })
            .collect();
        let frozen = self.construction.frozen_line_starts();
        let owners: BTreeSet<&str> = frozen.iter().map(|(.., owner)| owner.as_str()).collect();
        for &address in cells {
            if self.construction.spreadsheet_cell(address).is_none() {
                continue;
            }
            let label = address.label();
            let Some(&shared_fill) = made.get(label.as_str()) else {
                continue;
            };
            if shared_fill {
                lines.push(edit_line(address, ""));
                continue;
            }
            if owners.contains(label.as_str()) {
                let Some((at, _)) = next.define_entry(&label) else {
                    continue;
                };
                let owned = frozen.iter().filter(|(.., owner)| *owner == label);
                for (placed, (line, x, y, _)) in owned.enumerate() {
                    next.keep_frozen_start(at + 1 + placed, line, *x, *y);
                }
            }
            removed.push(label);
        }
        if !removed.is_empty() {
            next.remove_cells(&removed, &self.construction)?;
            self.restore(next)?;
            if let Some(tool_use) = &mut self.tool_use {
                tool_use.changed = true;
            }
        }
        Ok(lines)
    }
}
