//! Lines that edit a cell, where a list of labels or another name takes the
//! place of the address.

use super::*;
use geo_kernel::spreadsheet::{stored_input, Address};

/// The command that was typed into a cell. `$cell("=Vertex(c)")` is an edit
/// of the one cell before it: a list of labels and any other name take the
/// command itself.
fn cell_command(rhs: &str) -> Option<String> {
    let input = stored_input(rhs)?;
    let typed = input.trim();
    let command = typed.strip_prefix('=').unwrap_or(typed).trim();
    Some(mark_inline_arguments(command.to_owned()))
}

pub(super) fn definition(entry: &Entry) -> Cow<'_, str> {
    let rhs = entry
        .line
        .find([':', '='])
        .map_or("", |at| entry.line[at + 1..].trim());
    cell_command(rhs).map_or(Cow::Borrowed(rhs), Cow::Owned)
}

/// [`Entry::rhs`], or what was typed into the cell.
pub(super) fn command(entry: &Entry) -> Cow<'_, str> {
    match definition(entry) {
        Cow::Borrowed(_) => Cow::Borrowed(entry.rhs()),
        Cow::Owned(typed) => Cow::Owned(split_comment(&typed).0.trim().to_owned()),
    }
}

/// What the cell of `entry` shows in its editor, once its line lists all
/// outputs of the command: what was typed, or the definition of the line.
fn cell_input(entry: &Entry) -> Option<Property> {
    let (label, rhs) = entry.line.split_once('=')?;
    let address = Address::parse(label.trim())?;
    Some(Property::CellInput {
        label: address.label(),
        input: stored_input(rhs).unwrap_or_else(|| format!("={}", entry.rhs())),
    })
}

/// What the edit `input` of a cell with the definition `command` made before
/// another edit: one that names no object did not evaluate and made a text.
fn earlier_definition(c: &Construction, command: Cow<'_, str>, input: &str) -> String {
    let known = |word: &str| c.id(word).is_some() || word.parse::<f64>().is_ok();
    if command.contains(['"', '(']) || Bound::new(&command).free_tokens().all(known) {
        return command.into_owned();
    }
    geo_kernel::script::text::literal(input.trim())
}

impl Log {
    /// The journal ready for the new name `to` of the object `id`, which its
    /// lines call `from`: an edit of a cell becomes a plain definition where
    /// the name is no cell address or the line has to list its outputs.
    pub(super) fn without_cell_edits(&self, c: &Construction, id: Id, from: &str, to: &str) -> Log {
        let leaves = Address::parse(to).is_none();
        let ops = self.ops.items();
        let edits = |op: &Op| match op {
            Op::Define(entry) => {
                entry.labels.iter().any(|label| label == from)
                    && (entry.labels.len() > 1 || leaves)
                    && matches!(definition(entry), Cow::Owned(_))
            }
            Op::SavedProperty(property) => {
                leaves && matches!(&**property, Property::CellInput { label, .. } if label == from)
            }
            _ => false,
        };
        let Some(start) = ops.iter().position(|op| edits(op)) else {
            return self.clone();
        };
        let last = ops
            .iter()
            .rposition(|op| matches!(op, Op::Define(_)) && edits(op));
        let mut log = self.clone();
        log.ops = self.ops.prefix(start);
        for (at, &op) in ops.iter().enumerate().skip(start) {
            let entry = match op {
                Op::Define(entry) if edits(op) => entry,
                _ if edits(op) => continue,
                _ => {
                    log.ops.push(op.clone());
                    continue;
                }
            };
            let line = if entry.labels.len() > 1 {
                stated_line(entry, &BTreeSet::new())
            } else {
                let input = entry.line.split_once('=').map(|(_, rhs)| stored_input(rhs));
                input.flatten().map(|input| {
                    let definition = if Some(at) == last {
                        c.typed_definition(id, &input)
                    } else {
                        earlier_definition(c, definition(entry), &input)
                    };
                    format!("{from} = {}", mark_inline_arguments(definition))
                })
            };
            log.ops.push(Op::Define(Entry {
                line: line.unwrap_or_else(|| entry.line.clone()),
                labels: entry.labels.clone(),
            }));
            let kept = |property: &Property| !(leaves && property.label() == Some(from));
            if let Some(input) = cell_input(entry).filter(kept) {
                log.ops.push(Op::SavedProperty(Box::new(input)));
            }
        }
        log
    }

    /// What the cell of `entry` shows in its editor: the line that takes the
    /// place of the edit does not say it.
    pub(super) fn record_cell_input(&mut self, entry: &Entry) {
        if let Some(input) = cell_input(entry) {
            self.ops.push(Op::SavedProperty(Box::new(input)));
        }
    }

    /// [`Self::record_cell_input`] for a line that a replay just stated.
    pub(in crate::scriptlog) fn keep_cell_input(
        &mut self,
        c: &mut Construction,
        entry: &Entry,
    ) -> Result<(), String> {
        self.record_cell_input(entry);
        cell_input(entry).map_or(Ok(()), |input| input.apply(c))
    }
}
