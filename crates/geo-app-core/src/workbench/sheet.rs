//! Changes of many cells of the spreadsheet as one undo step.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{ToolUse, Workbench};
use crate::properties::Field;
use crate::scriptlog::rename::moved;
use crate::spreadsheet::Shift;
use geo_kernel::kernel::{Id, Kind};
use geo_kernel::script::saved::Property;
use geo_kernel::spreadsheet::{edit_line, Address};

/// Cells to delete, then lines to run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetChange {
    pub clear: Vec<Address>,
    pub lines: Vec<SheetLine>,
    /// Copies that take the look of the cell they are made of.
    pub looks: Vec<(Address, Address)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SheetLine {
    pub line: String,
    /// Runs instead when `line` fails. Without one the change fails.
    pub fallback: Option<String>,
    /// The change goes on without the line if it fails.
    pub optional: bool,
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
    /// Whether the object is fixed, so a block edit leaves it alone. The
    /// reference fixes every new function (`ConstructionDefaults`).
    pub fn is_fixed(&self, id: Id) -> bool {
        self.construction.kind(id) == Kind::Function
            || self.property_value(id, Field::Fixed) == "true"
    }

    /// Applies the change as one undo step. The objects that depend on a
    /// deleted cell go with it. If a line fails, nothing changes.
    pub fn change_sheet(&mut self, change: &SheetChange) -> Result<(), String> {
        if change.clear.is_empty() && change.lines.is_empty() {
            return Ok(());
        }
        self.outside_tool_use(|w| w.change_sheet_in_use(change))
    }

    fn change_sheet_in_use(&mut self, change: &SheetChange) -> Result<(), String> {
        self.sheet_use(false, |w| {
            let lines = w.clear_cells(&change.clear)?;
            w.exec_lines(&lines, true)?;
            w.run_sheet_lines(&change.lines)?;
            w.carry_looks(&change.looks);
            Ok(())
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
            file_object_styles: self.file_object_styles.clone(),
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

    fn run_sheet_lines(&mut self, lines: &[SheetLine]) -> Result<(), String> {
        let single = |line: &SheetLine| line.fallback.is_some() || line.optional;
        for group in lines.chunk_by(|a, b| !single(a) && !single(b)) {
            let sources: Vec<String> = group.iter().map(|line| line.line.clone()).collect();
            let result = self.exec_lines(&sources, true);
            let [SheetLine {
                fallback, optional, ..
            }] = group
            else {
                result?;
                continue;
            };
            let result = match (result, fallback) {
                (Err(_), Some(fallback)) => self.exec_lines(std::slice::from_ref(fallback), true),
                (result, _) => result,
            };
            if !optional {
                result?;
            }
        }
        Ok(())
    }

    /// The visibility and the edited style of each copied cell.
    fn carry_looks(&mut self, looks: &[(Address, Address)]) {
        for &(from, to) in looks {
            let c = &self.construction;
            let (Some(from), Some(to)) = (c.spreadsheet_cell(from), c.spreadsheet_cell(to)) else {
                continue;
            };
            let label = c.label(to).to_owned();
            if self.log.hidden.contains(c.label(from)) {
                self.log.hidden.insert(label.clone());
            }
            let views = self.log.views.get(c.label(from));
            self.log.views.set(&label, views);
            let style = c.drawing_style(from);
            if style == Default::default() || style == c.drawing_style(to) {
                continue;
            }
            self.construction.set_drawing_style(to, style);
            self.log
                .record_saved_property(Property::DrawingStyle { label, style });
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
            if let Some((first, last)) = delete {
                w.delete_cell_block(first, last, shift.columns)?;
            }
            let mut cells: Vec<Address> = w
                .construction
                .spreadsheet_cells()
                .map(|(address, _)| address)
                .collect();
            cells.sort_by_key(|a| (a.column, a.row));
            let mut taken: BTreeSet<Address> = BTreeSet::new();
            if shift.by < 0 {
                for address in cells {
                    match shift.to(address) {
                        Some(to) if !taken.contains(&to) => {}
                        _ => {
                            taken.insert(address);
                        }
                    }
                }
            }
            let to = |address: Address| shift.to(address).filter(|_| !taken.contains(&address));
            let next = w.log.move_cells(&to)?;
            if next == w.log {
                return Ok(());
            }
            let styles = w
                .file_object_styles
                .iter()
                .map(|(label, style)| (moved(label, &to).into(), style.clone()))
                .collect();
            w.restore_state(next, false, Some(Arc::new(styles)))?;
            if let Some(tool_use) = &mut w.tool_use {
                tool_use.changed = true;
            }
            Ok(())
        })
    }

    /// Removes the cells from the journal with one replay. A cell that
    /// shares its line with others is emptied by the line returned.
    pub(super) fn clear_cells(&mut self, cells: &[Address]) -> Result<Vec<String>, String> {
        let mut next = self.copy(&self.log);
        let mut lines = Vec::new();
        let mut removed = Vec::new();
        // how many labels the last line of each label makes
        let made: BTreeMap<&str, usize> = self
            .log
            .entries()
            .flat_map(|entry| {
                let count = entry.labels.len();
                entry
                    .labels
                    .iter()
                    .map(move |label| (label.as_str(), count))
            })
            .collect();
        let frozen = self.construction.frozen_line_starts();
        let owners: BTreeSet<&str> = frozen.iter().map(|(.., owner)| owner.as_str()).collect();
        for &address in cells {
            if self.construction.spreadsheet_cell(address).is_none() {
                continue;
            }
            let label = address.label();
            let Some(&count) = made.get(label.as_str()) else {
                continue;
            };
            if count != 1 {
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
