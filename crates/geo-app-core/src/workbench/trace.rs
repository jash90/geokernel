//! Tracing objects to the sheet (`SpreadsheetTraceManager`).
//!
//! A traced object writes a row at each of its updates. The rows are plain
//! cells, so undo, saving and the replay treat them like cells typed by the
//! user. The settings of the traces are part of the journal.

use super::{ToolUse, Workbench};
use crate::properties::Field;
use crate::scriptlog::{exec_definition, Log};
use crate::spreadsheet::trace::{
    address, copy_source, headings, number_source, place, trace_mode, values, TraceMode,
    TraceOption, MAX_TRACE_LIMIT, MAX_TRACE_LIST,
};
use geo_import::SpreadsheetTrace;
use geo_kernel::kernel::{Id, Kind, Value};
use geo_kernel::spreadsheet::{Address, MAX_ROWS};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Objects visited to find the traces that depend on a moved object.
const MAX_DEPENDENTS: usize = 8192;

/// A rectangle of the sheet, counted from zero, both ends included.
#[derive(Clone, Copy)]
struct Block {
    columns: (i32, i32),
    rows: (i32, i32),
}

struct Put {
    address: Address,
    source: String,
    /// The object whose look a new copy takes (`setTraceCellAsGeoCopy`).
    style: Option<Id>,
}

impl Workbench {
    pub fn traces(&self) -> impl Iterator<Item = (&str, &SpreadsheetTrace)> {
        self.log
            .traces
            .iter()
            .map(|(label, trace)| (label.as_str(), trace))
    }

    pub fn trace(&self, label: &str) -> Option<&SpreadsheetTrace> {
        self.log.traces.get(label)
    }

    /// The trace that writes into the column of the cell.
    pub fn trace_of_column(&self, column: u16) -> Option<&str> {
        let column = i32::from(column) - 1;
        self.traces()
            .find(|(_, trace)| trace.columns().contains(&column))
            .map(|(label, _)| label)
    }

    /// Starts tracing the object, at the cell or in the next free column.
    pub fn add_trace(&mut self, label: &str, at: Option<Address>) -> Result<(), String> {
        let mode = self
            .construction
            .id(label)
            .and_then(|id| trace_mode(self, id))
            .ok_or_else(|| format!("`{label}` cannot be traced"))?;
        let mut trace = SpreadsheetTrace {
            copy: mode == TraceMode::Copy,
            ..Default::default()
        };
        if let Some(at) = at {
            trace.column1 = i32::from(at.column) - 1;
            trace.row1 = i32::from(at.row) - 1;
        }
        self.trace_step(|w| w.install_trace(label, trace))
    }

    pub fn set_trace_option(&mut self, label: &str, option: TraceOption) -> Result<(), String> {
        let mut trace = self.trace(label).ok_or("no trace")?.clone();
        self.trace_step(|w| {
            let start = trace.row1;
            match option {
                TraceOption::ColumnReset(on) => trace.column_reset = on,
                TraceOption::RowLimit(on) => trace.row_limit = on,
                TraceOption::ShowLabel(on) => trace.show_label = on,
                TraceOption::TraceList(on) => trace.trace_list = on,
                TraceOption::Copy(on) => trace.copy = on,
                TraceOption::StartRow(row) => {
                    if row == 0 || row >= MAX_ROWS {
                        return Err("row".into());
                    }
                    w.clear_trace(&trace, start)?;
                    trace.row1 = i32::from(row) - 1;
                }
                TraceOption::Rows(rows) => {
                    if rows == 0 || rows > MAX_TRACE_LIMIT {
                        return Err("rows".into());
                    }
                    trace.rows = i32::from(rows);
                }
            }
            // updateTraceSettings: the columns are still the ones before.
            w.change_trace(label, |t| *t = trace.clone());
            w.clear_trace(&trace, trace.row1)?;
            w.install_trace(label, trace)
        })
    }

    /// Empties the rows and starts them again.
    pub fn erase_trace(&mut self, label: &str) -> Result<(), String> {
        let trace = self.trace(label).ok_or("no trace")?.clone();
        self.trace_step(|w| {
            w.clear_trace(&trace, trace.row1 + trace.header)?;
            let mut lists = Vec::new();
            for column in trace.columns() {
                if let Some(address) = address(column, trace.row1) {
                    if w.list_cell(address).is_some() {
                        lists.push(format!("{} = {{}}", address.label()));
                    }
                }
            }
            w.exec_lines(&lists, true)?;
            w.change_trace(label, |t| t.tracing_row = t.row1);
            Ok(())
        })
    }

    /// Stops tracing. The rows stay.
    pub fn remove_trace(&mut self, label: &str) -> Result<(), String> {
        self.trace_step(|w| {
            Arc::make_mut(&mut w.log.traces)
                .remove(label)
                .map(|_| ())
                .ok_or_else(|| "no trace".into())
        })
    }

    /// Pauses all traces, or goes on with a row of the present values.
    pub fn pause_traces(&mut self, pause: bool) -> Result<(), String> {
        self.trace_step(|w| {
            w.set_traces_paused(pause);
            Ok(())
        })
    }

    /// `pause_traces` inside the undo step of a script.
    pub(super) fn script_pause_traces(&mut self, pause: bool) {
        if self.traced_ids().is_empty() {
            return;
        }
        self.note_change();
        self.set_traces_paused(pause);
        self.version += 1;
    }

    fn set_traces_paused(&mut self, pause: bool) {
        for id in self.traced_ids() {
            let label = self.construction.label(id).to_owned();
            self.change_trace(&label, |t| t.pause = pause);
            if !pause {
                self.trace_row(id);
            }
        }
    }

    /// Deletes the cells that are not fixed, as one undo step, and lets the
    /// traces know. `whole_columns` deletes columns.
    pub fn delete_cells(
        &mut self,
        first: Address,
        last: Address,
        whole_columns: bool,
    ) -> Result<(), String> {
        self.sheet_step(|w| {
            w.delete_cell_block(first, last, whole_columns)?;
            Ok(())
        })
    }

    /// The cells that a fixed cell reads: they lost their value and stay.
    pub(super) fn delete_cell_block(
        &mut self,
        first: Address,
        last: Address,
        whole_columns: bool,
    ) -> Result<Vec<Address>, String> {
        let block = Block {
            columns: (i32::from(first.column) - 1, i32::from(last.column) - 1),
            rows: (i32::from(first.row) - 1, i32::from(last.row) - 1),
        };
        self.delete_block(block, whole_columns)
    }

    /// The moved object was released (`resetTraceColumns`).
    pub(super) fn release_trace(&mut self) {
        if let Some(label) = self.trace_moved.take() {
            if self.log.traces.contains_key(&label) {
                self.change_trace(&label, |t| t.needs_reset = true);
            }
        }
    }

    /// Writes a row for each trace that depends on the changed objects.
    pub(super) fn trace_updates(&mut self, changed: &[Id]) {
        if self.log.traces.is_empty() {
            return;
        }
        let updated = self.updated_by(changed);
        for id in self.traced_ids() {
            if updated.contains(&id) {
                self.trace_update(id);
            }
        }
    }

    /// Writes the row of one update of the object itself.
    pub(super) fn trace_update(&mut self, id: Id) {
        let trace = self.trace(self.construction.label(id));
        if trace.is_some_and(|trace| !trace.pause) {
            self.trace_row(id);
        }
    }

    /// The rows of one animation frame. A frame is no undo step: the next
    /// step goes back to the document before the rows, unless the frames
    /// join the step of their scripts.
    pub(super) fn trace_frame(&mut self) {
        if self.log.traces.is_empty() {
            return;
        }
        let c = &self.construction;
        let playing: Vec<Id> = c
            .ids()
            .filter(|&id| c.animation(id).is_some_and(|a| a.playing))
            .collect();
        let before =
            (self.trace_base.is_none() && !self.frames_join_a_step()).then(|| self.copy(&self.log));
        self.trace_updates(&playing);
        if let Some(before) = before.filter(|before| *before != self.log) {
            self.trace_base = Some(before);
        }
    }

    /// One frame that puts the number at `value`, as an animation does. For
    /// the replay of recorded frames.
    pub fn trace_test_frame(&mut self, id: Id, value: f64) -> bool {
        let moved = self.construction.set_number(id, value).is_ok();
        self.version += 1;
        let before =
            (self.trace_base.is_none() && !self.frames_join_a_step()).then(|| self.copy(&self.log));
        self.trace_updates(&[id]);
        if let Some(before) = before.filter(|before| *before != self.log) {
            self.trace_base = Some(before);
        }
        moved
    }

    /// The journal before the rows of the frames since the last step.
    pub(super) fn take_trace_base(&mut self) -> Option<Log> {
        self.trace_base.take()
    }

    fn traced_ids(&self) -> Vec<Id> {
        let mut ids: Vec<Id> = self
            .log
            .traces
            .keys()
            .filter_map(|label| self.construction.id(label))
            .collect();
        ids.sort();
        ids
    }

    fn updated_by(&self, changed: &[Id]) -> BTreeSet<Id> {
        let mut pending = changed.to_vec();
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if seen.len() < MAX_DEPENDENTS && seen.insert(id) {
                pending.extend(self.construction.direct_dependents(id));
            }
        }
        seen
    }

    fn trace_step(
        &mut self,
        change: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        self.outside_tool_use(|w| {
            w.tool_use = Some(ToolUse {
                snapshot: w.copy(&w.log),
                conic_order: w.current_conic_order(),
                file_object_styles: w.file_object_styles.clone(),
                label_presentation: w.label_presentation.clone(),
                changed: true,
            });
            let result = change(w);
            match &result {
                Ok(()) => {
                    w.end_tool_use();
                    w.version += 1;
                }
                Err(_) => {
                    w.cancel_tool_use();
                }
            }
            result
        })
    }

    fn change_trace(&mut self, label: &str, change: impl FnOnce(&mut SpreadsheetTrace)) {
        if let Some(trace) = Arc::make_mut(&mut self.log.traces).get_mut(label) {
            change(trace);
        }
    }

    fn install_trace(&mut self, label: &str, mut trace: SpreadsheetTrace) -> Result<(), String> {
        let id = self.construction.id(label).ok_or("no object")?;
        let mut width = Vec::new();
        values(self, id, &mut width);
        place(&mut trace, self.next_trace_column(), width.len() as i32);
        Arc::make_mut(&mut self.log.traces).insert(label.to_owned(), trace.clone());
        self.clear_trace(&trace, trace.row1)?;
        let lists: Vec<String> = trace
            .columns()
            .filter(|_| trace.trace_list)
            .filter_map(|column| Some(format!("{} = {{}}", address(column, trace.row1)?.label())))
            .collect();
        let made = lists
            .iter()
            .filter_map(|line| Some(line.split_once(" = ")?.0.to_owned()));
        let made: Vec<String> = made.collect();
        self.exec_lines(&lists, true)?;
        self.log.hidden.extend(made.iter().cloned());
        self.log.make_auxiliary(&mut self.construction, made);
        self.write_headings(label)
    }

    fn next_trace_column(&self) -> i32 {
        let used = self
            .construction
            .spreadsheet_cells()
            .map(|(address, _)| i32::from(address.column) - 1);
        let traced = self.traces().map(|(_, trace)| trace.column2);
        used.chain(traced).max().unwrap_or(-1) + 1
    }

    fn write_headings(&mut self, label: &str) -> Result<(), String> {
        let (Some(trace), Some(id)) = (self.trace(label).cloned(), self.construction.id(label))
        else {
            return Ok(());
        };
        if !trace.show_label {
            return Ok(());
        }
        let mut sources = Vec::new();
        headings(self, id, trace.copy, &mut sources);
        let lines: Vec<String> = (trace.column1..)
            .zip(sources)
            .filter_map(|(column, source)| {
                let cell = address(column, trace.row1 + trace.header - 1)?.label();
                Some(format!("{cell} = {source}"))
            })
            .collect();
        // A heading is hidden and no auxiliary object.
        let new = |line: &String| {
            let cell = line.split_once(" = ")?.0;
            let used = self.construction.id(cell).is_some();
            (!used).then(|| cell.to_owned())
        };
        let made: Vec<String> = lines.iter().filter_map(new).collect();
        self.exec_lines(&lines, true)?;
        self.log.hidden.extend(made);
        Ok(())
    }

    /// Deletes the rows of the trace from `row` on.
    fn clear_trace(&mut self, trace: &SpreadsheetTrace, row: i32) -> Result<(), String> {
        let block = Block {
            columns: (trace.column1, trace.column2),
            rows: (row, i32::from(MAX_ROWS)),
        };
        self.delete_block(block, false).map(drop)
    }

    fn delete_block(&mut self, block: Block, whole_columns: bool) -> Result<Vec<Address>, String> {
        let mut cells = Vec::new();
        let mut held = Vec::new();
        let locked = |(_, id)| self.protected(id);
        let locked = self.construction.spreadsheet_cells().any(locked);
        for (address, id) in self.construction.spreadsheet_cells() {
            let column = i32::from(address.column) - 1;
            let row = i32::from(address.row) - 1;
            if !(block.columns.0..=block.columns.1).contains(&column)
                || !(block.rows.0..=block.rows.1).contains(&row)
                || self.protected(id)
            {
                continue;
            }
            if locked && self.holds_fixed_cell(id) {
                held.push(address);
            } else {
                cells.push(address);
            }
        }
        let emptied = self.clear_cells(&cells)?;
        self.exec_lines(&emptied, true)?;
        self.empty_held_cells(&held)?;
        self.traces_after_delete(block, whole_columns)?;
        Ok(held)
    }

    /// The cells that a fixed cell reads lose their value and stay
    /// (`removeOrSetUndefinedIfHasFixedDescendent`). A number keeps the
    /// definition that was typed, which brings it back when the construction
    /// is built again; one that was set to a value and a point have nothing
    /// but their value (`spreadsheet-heldcells`).
    pub(super) fn empty_held_cells(&mut self, cells: &[Address]) -> Result<(), String> {
        for &address in cells {
            let c = &self.construction;
            let Some(id) = c.spreadsheet_cell(address) else {
                continue;
            };
            let value = c.value(id);
            if !value.is_defined() {
                continue;
            }
            let typed = c.construction_source(id).is_some_and(
                |source| matches!(value, Value::Number(n) if c.numeric_value(source) == Some(n)),
            );
            let undefined = match value {
                _ if !c.def(id).is_free() => None,
                Value::Number(_) if !typed => Some("?"),
                Value::Point { .. } => Some("$point(?, ?)"),
                _ => None,
            };
            if let Some(value) = undefined {
                self.exec_lines(&[format!("{} = {value}", address.label())], true)?;
            } else if typed && c.def(id).is_free() {
                self.construction.set_undefined_until_computed(id);
                self.version += 1;
                self.fire_update(&[id]);
            } else {
                self.remove_or_set_undefined(id)?;
            }
            if let Some(tool_use) = &mut self.tool_use {
                tool_use.changed = true;
            }
        }
        Ok(())
    }

    /// `handleColumnDelete`.
    fn traces_after_delete(&mut self, block: Block, whole_columns: bool) -> Result<(), String> {
        for id in self.traced_ids() {
            let label = self.construction.label(id).to_owned();
            let Some(trace) = self.trace(&label).cloned() else {
                continue;
            };
            if block.columns.1 < trace.column1 || block.columns.0 > trace.column2 {
                continue;
            }
            let (first, last) = block.rows;
            if whole_columns {
                self.write_headings(&label)?;
                self.change_trace(&label, |t| t.tracing_row = 0);
                continue;
            }
            if first < last && first < trace.header {
                self.write_headings(&label)?;
            }
            if last >= trace.tracing_row - 1 + trace.header {
                let row = self.next_empty_row(&trace, first);
                self.change_trace(&label, |t| t.tracing_row = row);
            }
        }
        Ok(())
    }

    /// `resetFromLastDeletedRow`: the first row of the empty ones above.
    fn next_empty_row(&self, trace: &SpreadsheetTrace, deleted: i32) -> i32 {
        if deleted - trace.header <= 0 {
            return 0;
        }
        let mut row = deleted;
        loop {
            row -= 1;
            let used = trace.columns().any(|column| {
                address(column, row)
                    .is_some_and(|cell| self.construction.spreadsheet_cell(cell).is_some())
            });
            if used || row < trace.header {
                return row + 1 - trace.header;
            }
        }
    }

    fn list_cell(&self, address: Address) -> Option<Id> {
        let id = self.construction.spreadsheet_cell(address)?;
        (self.construction.kind(id) == Kind::List).then_some(id)
    }

    /// Writes the next row of the object (`traceToSpreadsheet`).
    fn trace_row(&mut self, id: Id) {
        let label = self.construction.label(id).to_owned();
        let Some(mut trace) = self.trace(&label).cloned() else {
            return;
        };
        if trace.needs_reset && trace.column_reset {
            trace.column1 = self.next_trace_column();
            trace.tracing_row = trace.row1;
            trace.needs_reset = false;
        }
        let mut numbers = Vec::new();
        values(self, id, &mut numbers);
        let text_number = (!trace.copy && self.construction.kind(id) == Kind::Text)
            .then(|| crate::spreadsheet::trace::text_number(self, id))
            .flatten();
        let sources: Vec<Option<String>> = if trace.copy {
            vec![copy_source(&self.construction, id)]
        } else if let Some((term, _)) = text_number {
            vec![Some(self.frozen_number(&term))]
        } else {
            numbers
                .iter()
                .map(|&(value, angle)| Some(number_source(value, angle)))
                .collect()
        };
        let row = if trace.tracing_row == -1 {
            trace.row2
        } else {
            trace.tracing_row + trace.header
        };
        let mut puts = Vec::new();
        if trace.tracing_row != -1 {
            let style = trace.copy.then_some(id);
            for (column, source) in (trace.column1..).zip(&sources) {
                puts.extend(put(column, row, source.clone(), style));
            }
        } else {
            self.shift_rows(&trace, &sources, trace.copy.then_some(id), &mut puts);
        }
        trace.tracing_row = if row < trace.row2 {
            trace.tracing_row + 1
        } else {
            -1
        };
        if trace.trace_list {
            for (column, source) in trace.columns().zip(&sources) {
                let added = address(column, trace.row1).zip(source.as_deref());
                puts.extend(added.and_then(|(cell, source)| self.append_to_list(cell, source)));
            }
        }
        self.write_traced(puts);
        self.change_trace(&label, |t| *t = trace);
    }

    /// The rows of a full block move up by one.
    fn shift_rows(
        &self,
        trace: &SpreadsheetTrace,
        sources: &[Option<String>],
        traced: Option<Id>,
        puts: &mut Vec<Put>,
    ) {
        let first = trace.row1 + trace.header + i32::from(trace.rows > 1);
        let rows = i64::from(trace.row2) - i64::from(first) + 1;
        let columns = i64::from(trace.column2) - i64::from(trace.column1) + 1;
        // A sheet without a row limit that is full stays as it is.
        if !trace.row_limit || rows * columns > i64::from(MAX_TRACE_LIMIT) {
            return;
        }
        for (column, newest) in trace.columns().zip(sources) {
            for row in first..=trace.row2 {
                if trace.rows > 1 {
                    let cell =
                        address(column, row).and_then(|at| self.construction.spreadsheet_cell(at));
                    let source = cell.and_then(|cell| self.traced_source(cell, trace.copy));
                    let style = cell.filter(|_| trace.copy);
                    puts.extend(put(column, row - 1, source, style));
                }
                if row == trace.row2 {
                    puts.extend(put(column, row, newest.clone(), traced));
                }
            }
        }
    }

    fn traced_source(&self, cell: Id, copy: bool) -> Option<String> {
        let c = &self.construction;
        if copy {
            return copy_source(c, cell);
        }
        match c.value(cell) {
            Value::Number(value) => Some(number_source(value, c.kind(cell) == Kind::Angle)),
            _ => None,
        }
    }

    fn append_to_list(&self, address: Address, source: &str) -> Option<Put> {
        let id = self.list_cell(address)?;
        let count = self.construction.elements(id)?.len();
        if count >= MAX_TRACE_LIST {
            return None;
        }
        let list = self.construction.object_literal(id, false)?;
        let list = list.trim().strip_suffix('}')?;
        let comma = if count == 0 { "" } else { ", " };
        Some(Put {
            address,
            source: format!("{list}{comma}{source}}}"),
            style: None,
        })
    }

    fn write_traced(&mut self, puts: Vec<Put>) {
        let mut written = Vec::new();
        let mut added = Vec::new();
        let mut styled = Vec::new();
        for Put {
            address,
            source,
            style,
        } in puts
        {
            let label = address.label();
            let line = format!("{label} = {source}");
            let c = &mut self.construction;
            let before = c.id(&label).map(|id| c.kind(id));
            // the look of the traced object, read before a shift replaces it
            let look = style.map(|from| self.trace_look(from));
            let c = &mut self.construction;
            if exec_definition(c, &line).is_err() {
                continue;
            }
            self.log.apply_look_requests(&mut self.construction);
            let c = &self.construction;
            if before.is_some() && before == c.id(&label).map(|id| c.kind(id)) {
                written.push((label, line));
            } else {
                styled.extend(look.map(|look| (label.clone(), look)));
                added.push((label, line));
            }
        }
        if written.is_empty() && added.is_empty() {
            return;
        }
        if !added.is_empty() {
            self.objects_changed();
        }
        for (label, _) in &added {
            self.log.hidden.insert(label.clone());
        }
        self.log
            .record_cells(&mut self.construction, written, added);
        for (label, look) in styled {
            if let Some(cell) = self.construction.id(&label) {
                self.give_trace_look(cell, look);
            }
        }
        self.version += 1;
    }

    /// The value of a numeric term of a text, as a number of a cell: the
    /// term is evaluated in a scratch object that goes again.
    fn frozen_number(&mut self, term: &str) -> String {
        let c = &self.construction;
        if let Some(id) = c.id(term) {
            let value = match c.value(id) {
                Value::Number(n) => n,
                _ => f64::NAN,
            };
            return number_source(value, c.kind(id) == Kind::Angle);
        }
        // a free name for the scratch object
        let Some(scratch) = (0..64)
            .map(|n| format!("traceValue{n}"))
            .find(|label| c.id(label).is_none())
        else {
            return number_source(f64::NAN, false);
        };
        let c = &mut self.construction;
        let before = c.checkpoint();
        let value = match exec_definition(c, &format!("{scratch} = {term}")) {
            Ok(_) => c
                .id(&scratch)
                .map(|id| (c.value(id), c.kind(id) == Kind::Angle)),
            Err(_) => None,
        };
        // nothing was moved in between: the scratch object goes again
        let _ = self.construction.rollback(before);
        match value {
            Some((Value::Number(n), angle)) => number_source(n, angle),
            _ => number_source(f64::NAN, false),
        }
    }

    /// The look `setAllVisualProperties` copies from a traced object: the
    /// fields of the Copy Visual Style tool and the visibility.
    fn trace_look(&self, from: Id) -> Vec<(Field, String)> {
        let c = &self.construction;
        if !c.exists(from) {
            return Vec::new();
        }
        let mut look: Vec<(Field, String)> = super::visual_style::COPIED
            .iter()
            .filter(|field| field.supports(c, from))
            .map(|&field| (field, self.property_value(from, field)))
            .collect();
        look.push((Field::Visible, self.property_value(from, Field::Visible)));
        look
    }

    /// A new copy takes the look of the traced object, without its label,
    /// as an auxiliary object; a text copy is not drawn
    /// (`setTraceCellAsGeoCopy`).
    fn give_trace_look(&mut self, cell: Id, look: Vec<(Field, String)>) {
        for (field, value) in look {
            if field == Field::Visible && value == "true" {
                let label = self.construction.label(cell);
                self.log.hidden.remove(label);
            } else if field != Field::Visible {
                self.style_property(cell, field, &value);
            }
        }
        self.style_property(cell, Field::ShowLabel, "false");
        self.style_property(cell, Field::Auxiliary, "true");
        if self.construction.kind(cell) == Kind::Text {
            let label = self.construction.label(cell).to_owned();
            self.log.hidden.insert(label);
        }
    }
}

fn put(column: i32, row: i32, source: Option<String>, style: Option<Id>) -> Option<Put> {
    Some(Put {
        address: address(column, row)?,
        source: source?,
        style,
    })
}
