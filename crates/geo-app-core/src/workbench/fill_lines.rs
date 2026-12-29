//! Typed fill commands (`FillRow`, `FillColumn`, `FillCells`), as
//! `CmdFillRow` and the others run them through `AlgebraProcessor`: the
//! journal keeps the cells the fill wrote, one line each, as the saved file
//! of the reference does; a label of the command names no object.

use super::*;
use geo_kernel::spreadsheet::Address;

impl Workbench {
    /// `line` without the label of a fill command, as `AlgebraProcessor`
    /// runs it: an unlabelled fill, the assignment of the list to an
    /// existing object, or nothing for `FillCells` there. `None` for other
    /// lines.
    pub(super) fn plain_fill_line(&self, line: &str) -> Option<String> {
        let at = find_top_level(line, '=')?;
        let (label, call) = (line[..at].trim(), line[at + 1..].trim());
        let (command, args) = geo_kernel::script::split_call(call)?;
        if !matches!(command, "FillRow" | "FillColumn" | "FillCells") {
            return None;
        }
        if self.construction.id(label).is_none() {
            return Some(call.to_owned());
        }
        match (command, args.as_slice()) {
            ("FillCells", _) => Some(String::new()),
            (_, [_, list]) => Some(format!("{label} = {list}")),
            _ => None,
        }
    }

    /// Runs `line` when it is a fill command, else `None`.
    pub(super) fn typed_fill(&mut self, line: &str) -> Option<Result<(), String>> {
        let (label, call) = match find_top_level(line, '=') {
            Some(at) => (Some(line[..at].trim()), line[at + 1..].trim()),
            None => (None, line.trim()),
        };
        let (command, args) = geo_kernel::script::split_call(call)?;
        if !matches!(
            command,
            "FillRow" | "FillColumn" | "FillCells" | "$spreadsheetDrag"
        ) {
            return None;
        }
        if let Some(label) = label.filter(|label| self.construction.id(label).is_some()) {
            // `processReplace`: the object takes the list the command
            // returns and no cell is written; `FillCells` returns nothing.
            return Some(match (command, args.as_slice()) {
                ("FillCells", _) => Ok(()),
                (_, [_, list]) => {
                    let line = format!("{label} = {list}");
                    self.outside_tool_use(|w| {
                        let replaced = w.replaced_with_dependents(&line);
                        if let Err(error) = w.exec_lines(std::slice::from_ref(&line), false) {
                            w.redefine_by_replay(&line, error)?;
                            w.after_replace(replaced);
                        }
                        Ok(())
                    })
                }
                _ => Err(format!("{command} takes two arguments")),
            });
        }
        Some(self.outside_tool_use(|w| {
            w.fill_by_replay(call)?;
            // the step of the command itself and that of the line
            if geo_kernel::spreadsheet::last_fill_stores_undo() {
                w.store_typed_checkpoint();
            }
            Ok(())
        }))
    }

    /// The journal with the removals of `FillCells` and one line for each
    /// cell the fill writes, built again.
    fn fill_by_replay(&mut self, call: &str) -> Result<(), String> {
        let (removed, planned) =
            geo_kernel::spreadsheet::fill_preview(&mut self.construction, call)
                .unwrap_or_else(|| Err("not a fill command".into()))?;
        let snapshot = self.copy(&self.log);
        let mut next = self.copy(&snapshot);
        for label in &removed {
            if !next.remove(label, &self.construction) {
                return Err(format!("cannot remove `{label}`"));
            }
        }
        let written = planned.iter();
        let edited: Vec<_> = written
            .map(|write| (String::new(), write.label.clone()))
            .collect();
        let (mut scratch, _) = next.rebuild()?;
        geo_kernel::spreadsheet::take_fill_writes();
        scratch.take_hidden_requests();
        let ran = geo_kernel::script::exec(&mut scratch, call);
        let writes = geo_kernel::spreadsheet::take_fill_writes();
        match ran {
            Ok(_) => {
                for id in scratch.take_hidden_requests() {
                    next.hide(scratch.label(id));
                }
                next.record_fill_writes(writes);
            }
            // A destination that others read changes its kind: the
            // reference builds the construction again with the new
            // definition in its place (`Construction.replace`).
            Err(error) if error.contains("requires the original") => {
                for write in planned {
                    if write.slider {
                        next.push_definition(Vec::new(), write.line);
                        continue;
                    }
                    if next.define_entry(&write.label).is_some() {
                        next = next
                            .replaced(&write.label, &write.line)
                            .ok_or(error.clone())?;
                    } else {
                        next.hide(&write.label);
                        next.push_definition(vec![write.label], write.line);
                    }
                }
            }
            Err(error) => return Err(error),
        }
        // The style a file gave a removed cell goes with it, although the
        // new one has its label.
        let mut styles = self.file_object_styles.clone();
        if removed
            .iter()
            .any(|cell| styles.contains_key(cell.as_str()))
        {
            Arc::make_mut(&mut styles).retain(|label, _| !removed.iter().any(|c| **c == **label));
        }
        // The copies of an object take its lock.
        let source = geo_kernel::script::split_call(call)
            .and_then(|(_, args)| self.construction.id(args.get(1)?))
            .map(|id| self.fixed(id));
        let group = self.begin_event_group();
        let before = self.state(snapshot);
        if let Err(error) = self.restore_renamed(next, false, Some(styles), &edited, None) {
            self.abandon_group(group);
            return Err(error);
        }
        for (_, cell) in &edited {
            if let (Some(locked), Some(cell)) = (source, Address::parse(cell)) {
                self.copy_lock(cell, locked);
            }
        }
        self.note_change_with(|_| before);
        self.version += 1;
        self.end_group(group);
        Ok(())
    }
}
