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
//!
//! The lines are written only if a replay of them gives the outputs of the
//! command the same labels.

use super::clip::{grows_by_form, renamed_line};
use super::*;
use cells::{command, definition};
use geo_kernel::kernel::Checkpoint;

mod cells;

/// The line of `entry` with every output of its command in a slot of its
/// own: an output without a label leaves its slot empty.
fn slot_entry(c: &Construction, entry: &Entry, slots: &[Id]) -> Entry {
    let label = |&id: &Id| public_label(c, id);
    Entry {
        line: slot_line(entry, slots.iter().map(|id| label(id).unwrap_or_default())),
        labels: slots.iter().filter_map(label).map(str::to_owned).collect(),
    }
}

fn slot_line<'a>(entry: &Entry, labels: impl Iterator<Item = &'a str>) -> String {
    let labels = labels.collect::<Vec<_>>().join(", ");
    format!("{{{labels}}} = {}", definition(entry))
}

fn public_label(c: &Construction, id: Id) -> Option<&str> {
    Some(c.label(id)).filter(|label| !is_internal_label(label))
}

/// The outputs of the command that made `id`, when one still waits for its
/// label and several others have one: a list of labels has to be complete.
pub(crate) fn waiting_slots(c: &Construction, id: Id) -> Option<Vec<Id>> {
    let slots = c.output_slots(id)?;
    let labelled = slots.iter().filter(|&&id| public_label(c, id).is_some());
    let labelled = labelled.count();
    (labelled > 1 && labelled < slots.len()).then_some(slots)
}

/// `entry` with a slot for every output of a command that has waiting ones.
pub(super) fn waiting_entry(c: &Construction, entry: &Entry) -> Option<Entry> {
    let slots = waiting_slots(c, c.id(entry.labels.first()?)?)?;
    let stated = slot_entry(c, entry, &slots);
    (stated.labels == entry.labels).then_some(stated)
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
    if geo_kernel::script::multi_output_count(c, &command(entry))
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
            .or_else(|| geo_kernel::script::initial_output_slots(c, &command(entry)))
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
    let line = |entry: &Entry| renamed_line(entry, &entry.labels, &names, growing, &|_| true).ok();
    match definition(entry) {
        Cow::Borrowed(_) => line(entry),
        Cow::Owned(command) => line(&Entry {
            line: format!("{} = {command}", defined_labels(&entry.line).next()?),
            labels: entry.labels.clone(),
        }),
    }
}

/// Whether `entry`, which has the label `label`, is a line of the object `id`
/// and not of another one that has or had the label. `holder` finds the
/// object that a line calls by its label, `newest` is the last line with it.
fn defines(
    c: &Construction,
    entry: &Entry,
    id: Id,
    label: &str,
    holder: &dyn Fn(&str) -> Option<Id>,
    newest: bool,
) -> bool {
    let owner = |id| c.output_owner(id).unwrap_or(id);
    let sibling = |other| owner(other) == owner(id);
    let others = entry.labels.iter().filter(|l| *l != label);
    let mut others = others.filter_map(|l| holder(l)).peekable();
    let slots = c.output_slots(id);
    if others.peek().is_some() {
        // Another command can have lost some of the outputs in its line.
        return match slots {
            Some(_) => others.all(sibling),
            None => newest || others.any(sibling),
        };
    }
    // The line of a command has all its outputs, except for the ones that
    // came with a slot line.
    let alone = |&other: &Id| {
        other == id || public_label(c, other).is_none_or(|l| holder(l) != Some(other))
    };
    boundary_slot_owner(entry.rhs()).is_some()
        || (owner(id) == id && slots.unwrap_or_default().iter().all(alone))
}

/// Whether the command that made `id` has the same outputs in `made`, with
/// the labels that `name` gives them. With `awaited` the outputs without a
/// label have to wait for the same ones too.
pub(crate) fn same_outputs(
    c: &Construction,
    made: &Construction,
    id: Id,
    name: &dyn Fn(&str) -> String,
    awaited: bool,
) -> bool {
    let slots = |c: &Construction, id| c.output_slots(id).unwrap_or_else(|| vec![id]);
    let outputs = slots(c, id);
    let label = |&id: &Id| public_label(c, id).map(name);
    let Some(first) = outputs.iter().find_map(label) else {
        return false;
    };
    let again = made.id(&first).map_or_else(Vec::new, |id| slots(made, id));
    outputs.len() == again.len()
        && outputs.iter().zip(again).all(|(id, again)| {
            label(id).as_deref() == public_label(made, again)
                && c.kind(*id) == made.kind(again)
                && (!awaited || c.awaited_label(*id) == made.awaited_label(again))
        })
}

/// The labels that outputs got while a text was read. The lines take them
/// together at the end, or when an object has to make room for one, and one
/// replay checks all of them ([`Self::checked`]).
pub(super) struct LoadedLabels {
    write: bool,
    /// The outputs with labels that the lines do not have yet.
    unwritten: Vec<Id>,
    outputs: Vec<Id>,
    displaced: Vec<Id>,
}

impl LoadedLabels {
    /// `write`: the lines take the labels.
    pub(super) fn new(write: bool) -> Self {
        LoadedLabels {
            write,
            unwritten: Vec::new(),
            outputs: Vec::new(),
            displaced: Vec::new(),
        }
    }

    pub(super) fn settle(&mut self, log: &mut Log, c: &mut Construction) -> OutputLabelChanges {
        let changes = c.take_output_label_changes();
        log.note_published(c, &changes);
        self.unwritten.extend(&changes.published);
        if changes.renames.is_empty() {
            return changes;
        }
        // No line has the label that an unwritten output gives up.
        let unwritten: BTreeSet<Id> = self.unwritten.iter().copied().collect();
        let renames = changes.renames.iter().zip(&changes.displaced);
        let (renames, displaced): (Vec<_>, Vec<_>) = renames
            .filter(|(_, id)| !unwritten.contains(id))
            .map(|(rename, &id)| (rename.clone(), id))
            .unzip();
        if !displaced.is_empty() {
            self.displaced.extend(&displaced);
            let written = OutputLabelChanges {
                published: std::mem::take(&mut self.unwritten),
                renames,
                displaced,
                ..Default::default()
            };
            self.write(log, c, &written);
        }
        changes
    }

    /// A line was recorded with the labels of the objects from `before` on.
    pub(super) fn recorded(&mut self, log: &mut Log, c: &mut Construction, before: usize) {
        if !self.settle(log, c).published.is_empty() {
            let (old, new) = self.unwritten.iter().partition(|id| id.index() < before);
            self.unwritten = old;
            self.outputs.extend::<Vec<Id>>(new);
        }
    }

    pub(super) fn finish(&mut self, log: &mut Log, c: &mut Construction) {
        self.settle(log, c);
        let changes = OutputLabelChanges {
            published: std::mem::take(&mut self.unwritten),
            ..Default::default()
        };
        self.write(log, c, &changes);
    }

    fn write(&mut self, log: &mut Log, c: &Construction, changes: &OutputLabelChanges) {
        self.outputs.extend(&changes.published);
        let displacing = log.displacing(c, changes);
        let next = match &displacing {
            Some(log) if self.write => Some(log.publishing(c, changes)),
            _ => displacing,
        };
        if let Some(next) = next {
            *log = next;
        }
    }

    /// The journal, if a replay of it gives the same labels. Otherwise the
    /// text has to be read again without writing them.
    pub(super) fn checked(&self, log: &Log, c: &Construction) -> Option<Log> {
        if !self.write || (self.outputs.is_empty() && self.displaced.is_empty()) {
            return Some(log.clone());
        }
        log.replaying(c, self.outputs.iter().chain(&self.displaced))
    }
}

impl Log {
    /// Writes down the labels that the last updates of `c` gave to outputs,
    /// and the new ones of the objects that had them before. Returns what
    /// changed. The lines stay as they are when a replay would not give the
    /// labels: it then gives them where the updates are.
    pub(crate) fn settle_output_labels(&mut self, c: &mut Construction) -> OutputLabelChanges {
        let changes = c.take_output_label_changes();
        if changes.published.is_empty() && changes.renames.is_empty() {
            return changes;
        }
        if let Some(displaced) = self.displacing(c, &changes) {
            let stated = displaced.publishing(c, &changes);
            let objects = changes.published.iter().chain(&changes.displaced);
            let written = stated.replaying(c, objects).or_else(|| {
                let displaces = !changes.renames.is_empty();
                displaces.then(|| displaced.replaying(c, changes.displaced.iter()))?
            });
            if let Some(written) = written {
                *self = written;
            }
        }
        self.note_published(c, &changes);
        changes
    }

    fn note_published(&mut self, c: &Construction, changes: &OutputLabelChanges) {
        if !changes.published.is_empty() {
            let labels = changes.published.iter().map(|&id| c.label(id).to_owned());
            self.note_taken(&labels.collect::<Vec<_>>());
        }
    }

    /// The journal as a replay leaves it, if the replay makes `objects` with
    /// the labels they have in `c`.
    fn replaying<'a>(
        &self,
        c: &Construction,
        objects: impl Iterator<Item = &'a Id>,
    ) -> Option<Log> {
        let owners: BTreeSet<Id> = objects
            .map(|&id| c.output_owner(id).unwrap_or(id))
            .collect();
        let (made, kept) = self.replayed(Some(c)).ok()?;
        let same = |&id: &Id| same_outputs(c, &made, id, &str::to_owned, false);
        owners.iter().all(same).then_some(kept)
    }

    /// The journal with the objects that made room for a label under their
    /// new one. `None` when a line cannot be written so.
    fn displacing(&self, c: &Construction, changes: &OutputLabelChanges) -> Option<Log> {
        let mut log = self.clone();
        let renames: Vec<_> = changes.renames.iter().zip(&changes.displaced).collect();
        for (at, &((from, to), &id)) in renames.iter().enumerate() {
            log = log.without_cell_edits(c, id, from, to);
            // The lines have the labels before the renames that follow.
            let holder = |label: &str| {
                let later = renames[at..].iter().find(|((from, _), _)| from == label);
                later
                    .map(|(_, &id)| id)
                    .or_else(|| c.id(label).filter(|id| !changes.published.contains(id)))
            };
            if let Some(start) = log.first_definition(c, id, from, &holder) {
                log = log.renamed_exactly(c, from, to, start).ok()?;
            }
        }
        Some(log)
    }

    /// The journal with the labels of `changes` in the lines of their
    /// commands. A line that kept a label another object has now would be
    /// read as a new definition of that object, so every later line states
    /// its labels.
    fn publishing(&self, c: &Construction, changes: &OutputLabelChanges) -> Log {
        let outputs = changes.published.iter().chain(&changes.displaced);
        let groups = outputs.filter_map(|&id| c.output_slots(id)).collect();
        self.stating(c, groups, &changes.published, true)
    }

    /// The first line that defines the object `id`, whose lines call it
    /// `label`: the later ones define it again. `None` for an output whose
    /// label is in no line yet.
    fn first_definition(
        &self,
        c: &Construction,
        id: Id,
        label: &str,
        holder: &dyn Fn(&str) -> Option<Id>,
    ) -> Option<usize> {
        let ops = self.ops.items();
        let named = ops
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(at, op)| match op {
                Op::Define(entry) if entry.labels.iter().any(|l| l == label) => Some((at, entry)),
                _ => None,
            });
        // A command that lost an output freed its label for another object.
        let freed = growth_owner(c, label).is_some_and(|first| c.is_freed_output(first));
        let mut start = None;
        for (at, entry) in named {
            let slot = boundary_slot_owner(entry.rhs()).is_some();
            let lost = slot || (freed && BoundaryOutputs::is_command(entry.rhs()));
            let newest = start.is_none();
            let defines = defines(c, entry, id, label, holder, newest);
            if start.is_some() && (lost || !defines) {
                break;
            }
            if defines {
                start = Some(at);
                if slot {
                    break;
                }
            }
        }
        start
    }

    /// The journal ready for renames: the line of a command with outputs that
    /// wait for their label lists all of them.
    pub(crate) fn ready_for_renames(&self, c: &Construction, pairs: &[(String, String)]) -> Log {
        let mut log = self.clone();
        let mut groups = Vec::new();
        for (from, to) in pairs {
            let Some(id) = c.id(from) else { continue };
            log = log.without_cell_edits(c, id, from, to);
            groups.extend(waiting_slots(c, id));
        }
        log.stating(c, groups, &[], false)
    }

    /// The journal with a slot for every output in the lines of the commands
    /// that made `groups` and, with `later`, all labels in the lines after
    /// the first of them. A line that has only labels of `new` is about the
    /// objects that had them before.
    fn stating(&self, c: &Construction, groups: Vec<Vec<Id>>, new: &[Id], later: bool) -> Log {
        let new: BTreeSet<Id> = new.iter().copied().collect();
        let mut groups: BTreeMap<Id, Vec<Id>> =
            groups.into_iter().map(|slots| (slots[0], slots)).collect();
        // The group of every label, and whether the label is new.
        let members: BTreeMap<&str, (Id, bool)> = groups
            .iter()
            .flat_map(|(&group, slots)| slots.iter().map(move |&id| (group, id)))
            .filter_map(|(group, id)| Some((public_label(c, id)?, (group, new.contains(&id)))))
            .collect();
        // The newest line of an object is the one that defines it.
        let ops = self.ops.items();
        let mut lines: BTreeMap<usize, Entry> = BTreeMap::new();
        for (at, op) in ops.iter().enumerate().rev() {
            if groups.is_empty() {
                break;
            }
            let Op::Define(entry) = op else { continue };
            let mut labels = entry.labels.iter().map(|label| members.get(label.as_str()));
            let Some(&(group, _)) = labels.clone().next().flatten() else {
                continue;
            };
            let old = labels.clone().flatten().any(|(_, new)| !new);
            if old && labels.all(|label| label.is_some_and(|(other, _)| *other == group)) {
                if let Some(slots) = groups.remove(&group) {
                    lines.insert(at, slot_entry(c, entry, &slots));
                }
            }
        }
        let mut log = self.clone();
        let Some(&start) = lines.keys().next() else {
            return log;
        };
        log.ops = self.ops.prefix(start);
        for (at, &op) in ops.iter().enumerate().skip(start) {
            let stated = match (lines.remove(&at), op) {
                (None, Op::Define(entry)) if later => stated_entry(c, entry),
                (stated, _) => stated,
            };
            match (stated, op) {
                (Some(stated), Op::Define(entry)) => {
                    log.ops.push(Op::Define(stated));
                    log.record_cell_input(entry);
                }
                _ => log.ops.push(op.clone()),
            }
        }
        log
    }
}
