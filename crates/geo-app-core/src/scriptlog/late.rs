//! Labels that outputs got after their command had run.
//!
//! `LabelManager.setLabels` leaves an output that is not defined without a
//! label, and the first update that defines it gives it one. The journal
//! then writes the label into the line of the command, as a list of all its
//! outputs (`{t, f} = Tangent(P, c)`): every edit that looks an object up by
//! its label finds the line, and a replay makes the label with the command
//! instead of choosing one again.
//!
//! A replay therefore has the label before the lines between the command and
//! the update that gave it. Those that chose a label of their own state it.

use super::clip::{grows_by_form, renamed_line};
use super::*;
use geo_kernel::kernel::Checkpoint;

/// The line of `entry` with every output of its command in a slot of its
/// own: an output without a label leaves its slot empty.
fn slot_entry(c: &Construction, entry: &Entry, slots: &[Id]) -> Entry {
    let label = |&id: &Id| Some(c.label(id)).filter(|label| !is_internal_label(label));
    Entry {
        line: slot_line(entry, slots.iter().map(|id| label(id).unwrap_or_default())),
        labels: slots.iter().filter_map(label).map(str::to_owned).collect(),
    }
}

fn slot_line<'a>(entry: &Entry, labels: impl Iterator<Item = &'a str>) -> String {
    let rhs = entry
        .line
        .find([':', '='])
        .map_or("", |at| entry.line[at + 1..].trim());
    format!("{{{}}} = {rhs}", labels.collect::<Vec<_>>().join(", "))
}

/// `entry` with a slot for every output, when one still waits for its label
/// and several others have one: a list of labels has to be complete.
pub(super) fn waiting_entry(c: &Construction, entry: &Entry) -> Option<Entry> {
    let slots = c.output_slots(c.id(entry.labels.first()?)?)?;
    let stated = slot_entry(c, entry, &slots);
    (stated.labels.len() > 1 && stated.labels.len() < slots.len() && stated.labels == entry.labels)
        .then_some(stated)
}

/// `entry` with the labels stated that its line leaves to the kernel;
/// `None` when it states them already.
fn stated_entry(c: &Construction, entry: &Entry) -> Option<Entry> {
    let first = c.id(entry.labels.first()?);
    if geo_kernel::spreadsheet::is_fill_line(&entry.line)
        || boundary_slot_owner(entry.rhs()).is_some()
        || defined_labels(&entry.line).eq(entry.labels.iter().map(String::as_str))
    {
        return None;
    }
    if let Some(slots) = first.and_then(|id| c.output_slots(id)) {
        let stated = slot_entry(c, entry, &slots);
        // Another line can have replaced the command since.
        return stated.labels.eq(&entry.labels).then_some(stated);
    }
    // A command can have outputs that it did not make. The list needs a
    // place for them, which only a replay finds (see `replay_labels`).
    if geo_kernel::script::multi_output_count(c, entry.rhs())
        .is_some_and(|count| count != Ok(entry.labels.len()))
    {
        return None;
    }
    // These lines take the labels of their entry when they are replayed.
    let growing = first
        .filter(|&id| grows_by_form(c, id))
        .map(|_| entry.labels[0].clone())
        .into_iter()
        .collect();
    let line = stated_line(entry, &growing)?;
    (line != entry.line).then(|| Entry {
        line,
        labels: entry.labels.clone(),
    })
}

/// Runs `entry` again with its labels stated, when its replay just gave the
/// objects from `before` on others: the kernel does once the object that kept
/// it from a label is gone. The reference chooses a label only once.
pub(super) fn replay_labels(
    c: &mut Construction,
    entry: &Entry,
    checkpoint: Checkpoint,
    before: usize,
    first: Option<Id>,
) -> Result<Option<(Entry, Option<Id>)>, String> {
    let states = |c: &Construction, first| {
        definition_outputs(c, before, first, &entry.line)
            .map(|id| c.label(id))
            .eq(entry.labels.iter().map(String::as_str))
    };
    if states(c, first) {
        return Ok(None);
    }
    let made: Vec<Id> = definition_outputs(c, before, first, &entry.line).collect();
    if made.len() != entry.labels.len() || made.iter().any(|id| id.index() < before) {
        return Ok(None);
    }
    let chosen: Vec<String> = made.iter().map(|&id| c.label(id).to_owned()).collect();
    let slots = c.output_slots(made[0]);
    let again = c.rollback(checkpoint).ok().and_then(|()| {
        let filled = slots
            .map(|slots| slots.iter().map(|id| made.contains(id)).collect())
            .or_else(|| geo_kernel::script::initial_output_slots(c, entry.rhs()))
            .filter(|slots: &Vec<bool>| slots.iter().filter(|&&made| made).count() == made.len());
        let line = match filled {
            Some(slots) => {
                let mut labels = entry.labels.iter();
                let slot = |made: &bool| made.then(|| labels.next()).flatten();
                slot_line(
                    entry,
                    slots.iter().map(slot).map(|l| l.map_or("", String::as_str)),
                )
            }
            None => stated_line(entry, &BTreeSet::new())?,
        };
        let stated = Entry {
            line,
            labels: entry.labels.clone(),
        };
        let first = stated.replay(c).ok()?;
        states(c, first).then_some((stated, first))
    });
    again.map(Some).ok_or_else(|| {
        format!(
            "`{}` created {chosen:?} instead of {:?}",
            entry.line, entry.labels
        )
    })
}

/// The line with all the labels of its entry, unless one of `growing` is the
/// first.
fn stated_line(entry: &Entry, growing: &BTreeSet<String>) -> Option<String> {
    let own = |label: &String| (label.clone(), label.clone());
    let names = entry.labels.iter().map(own).collect();
    renamed_line(entry, &entry.labels, &names, growing, &|_| true).ok()
}

impl Log {
    /// Writes down the labels that the last updates of `c` gave to outputs,
    /// and the new ones of the objects that had them before. Returns what
    /// changed.
    pub(crate) fn settle_output_labels(&mut self, c: &mut Construction) -> OutputLabelChanges {
        let changes = c.take_output_label_changes();
        let renamed = self.record_output_renames(&changes.renames);
        // A line that kept a label another object has now would be read as a
        // new definition of that object.
        if renamed && (changes.relabelled || !changes.published.is_empty()) {
            let waiting = self.waiting_groups(c);
            self.state_outputs(c, changes.published.iter().copied().chain(waiting), true);
        }
        if !changes.published.is_empty() {
            let labels = changes.published.iter().map(|&id| c.label(id).to_owned());
            self.note_taken(&labels.collect::<Vec<_>>());
        }
        changes
    }

    /// States the outputs of the commands that made `ids` and, with `later`,
    /// the labels of every line after the first of them.
    fn state_outputs(&mut self, c: &Construction, ids: impl Iterator<Item = Id>, later: bool) {
        let mut owners = BTreeSet::new();
        let groups: Vec<Vec<Id>> = ids
            .filter(|&id| owners.insert(c.output_owner(id).unwrap_or(id)))
            .filter_map(|id| c.output_slots(id))
            .collect();
        let members: BTreeMap<&str, usize> = groups
            .iter()
            .enumerate()
            .flat_map(|(group, slots)| slots.iter().map(move |&slot| (c.label(slot), group)))
            .collect();
        // The newest line of an object is the one that defines it.
        let ops = self.ops.items();
        let mut lines: BTreeMap<usize, Entry> = BTreeMap::new();
        let mut open: BTreeSet<usize> = (0..groups.len()).collect();
        for (at, op) in ops.iter().enumerate().rev() {
            if open.is_empty() {
                break;
            }
            let Op::Define(entry) = op else { continue };
            let group = entry
                .labels
                .iter()
                .find_map(|label| members.get(label.as_str()));
            if let Some(&group) = group.filter(|group| open.remove(group)) {
                lines.insert(at, slot_entry(c, entry, &groups[group]));
            }
        }
        let Some(&start) = lines.keys().next() else {
            return;
        };
        let mut stated = self.ops.prefix(start);
        for (at, &op) in ops.iter().enumerate().skip(start) {
            stated.push(match (lines.remove(&at), op) {
                (Some(entry), _) => Op::Define(entry),
                (None, Op::Define(entry)) if later => {
                    Op::Define(stated_entry(c, entry).unwrap_or_else(|| entry.clone()))
                }
                (None, op) => op.clone(),
            });
        }
        self.ops = stated;
    }

    /// The commands with an output that waits for its label and several that
    /// have one. A list of labels has to have a place for every output, so
    /// their lines state all of them before one gets a new name.
    fn waiting_groups(&self, c: &Construction) -> Vec<Id> {
        let labelled = |slots: &[Id]| {
            let shown = |id: &&Id| !is_internal_label(c.label(**id));
            slots.iter().filter(shown).count()
        };
        let mut owners = BTreeSet::new();
        c.unlabelled_outputs()
            .filter(|&id| owners.insert(c.output_owner(id)))
            .filter(|&id| c.output_slots(id).is_some_and(|slots| labelled(&slots) > 1))
            .collect()
    }

    /// Makes the lines ready for a rename.
    pub(crate) fn state_waiting_outputs(&mut self, c: &Construction) {
        let waiting = self.waiting_groups(c);
        self.state_outputs(c, waiting.into_iter(), false);
    }
}
