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
    /// Outputs of `c` got their labels after all lines, so a formula with one
    /// of these names left a text in its cell. A text stays one
    /// (`spreadsheet-textname-003`): its line says it now, because a replay
    /// with the label in the line of its command would read the formula. A text
    /// with a random number stays a formula: it draws again. `every_edit` also
    /// takes the edits of the cell before the last one.
    pub(super) fn keep_texts(&mut self, c: &Construction, every_edit: bool) {
        // The text in a cell is what its last edit made.
        let edits = self.entries();
        let edits = edits.filter_map(|entry| Some((entry.labels.first()?, entry)));
        let last: HashMap<&String, &Entry> = edits.collect();
        let kept = self.with_lines(|entry| {
            let label = entry.labels.first()?;
            let text = |&id: &Id| c.is_independent_text(id) && !c.has_own_random_draws(id);
            let id = c.id(label).filter(text)?;
            if !every_edit && !std::ptr::eq(*last.get(label)?, entry) {
                return None;
            }
            let Cow::Owned(typed) = definition(entry) else {
                return None;
            };
            Some(format!("{label} = {}", c.typed_definition(id, &typed)))
        });
        *self = kept;
    }

    /// The journal ready for new names of objects (each with the name that its
    /// lines have and the new one): an edit of a cell becomes a plain
    /// definition where the name is no cell address or the line has to list
    /// its outputs.
    pub(super) fn without_cell_edits(&self, c: &Construction, renames: &[(Id, &str, &str)]) -> Log {
        let ids: HashMap<&str, Id> = renames.iter().map(|&(id, from, _)| (from, id)).collect();
        let leaving = renames
            .iter()
            .filter(|(.., to)| Address::parse(to).is_none());
        let leaving: HashSet<&str> = leaving.map(|&(_, from, _)| from).collect();
        let leaves = |label: &str| leaving.contains(label);
        let edits = |op: &Op| match op {
            Op::Define(entry) => {
                let listed = entry.labels.len() > 1;
                let renamed = |label: &String| ids.contains_key(&label[..]);
                let named = |label: &String| {
                    if listed {
                        renamed(label)
                    } else {
                        leaves(label)
                    }
                };
                entry.labels.iter().any(named) && matches!(definition(entry), Cow::Owned(_))
            }
            Op::SavedProperty(property) => {
                matches!(&**property, Property::CellInput { label, .. } if leaves(label))
            }
            _ => false,
        };
        let ops = self.ops.items();
        let edited: BTreeSet<usize> = (0..ops.len()).filter(|&at| edits(ops[at])).collect();
        let Some(&start) = edited.first() else {
            return self.clone();
        };
        let mut last = HashMap::new();
        for &at in &edited {
            if let Op::Define(entry) = ops[at] {
                last.insert(entry.labels[0].as_str(), at);
            }
        }
        let mut log = self.clone();
        log.ops = self.ops.prefix(start);
        for (at, &op) in ops.iter().enumerate().skip(start) {
            let entry = match op {
                Op::Define(entry) if edited.contains(&at) => entry,
                _ if edited.contains(&at) => continue,
                _ => {
                    log.ops.push(op.clone());
                    continue;
                }
            };
            let line = if entry.labels.len() > 1 {
                stated_line(entry, &BTreeSet::new())
            } else {
                let label = entry.labels[0].as_str();
                let input = entry.line.split_once('=').map(|(_, rhs)| stored_input(rhs));
                input.flatten().map(|input| {
                    let definition = if last[label] == at {
                        c.typed_definition(ids[label], &input)
                    } else {
                        earlier_definition(c, definition(entry), &input)
                    };
                    format!("{label} = {}", mark_inline_arguments(definition))
                })
            };
            log.ops.push(Op::Define(Entry {
                line: line.unwrap_or_else(|| entry.line.clone()),
                labels: entry.labels.clone(),
            }));
            let kept = |property: &Property| !property.label().is_some_and(leaves);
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
