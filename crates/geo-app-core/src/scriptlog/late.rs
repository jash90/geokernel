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
//! The lines are written only if a replay of them makes the same document
//! (see `compare.rs`): a line that comes before the update can read the label
//! as something else. Otherwise they stay, and [`LineLabels`] tells which
//! labels they do not have.

use super::clip::{grows_by_form, renamed_line};
use super::*;
use cells::{command, definition};
use compare::same_document;
use geo_kernel::algo::lines::LineDef;
use geo_kernel::kernel::output_labels::LateLabel;
use geo_kernel::kernel::Checkpoint;
pub(crate) use lines::LineLabels;
pub(super) use loaded::{LoadedLabels, Written};

mod cells;
mod compare;
mod lines;
mod loaded;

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
        // What the others wait for follows from the line as it is.
        if slots.iter().any(|&id| c.awaited_label(id).is_some()) {
            return None;
        }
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

/// Whether an output of `c` and the same one of `made` wait for the same
/// label. A list of common tangents does not tell it once the user renamed
/// the outer ones or the circles touch: the inner ones may then get other
/// names than in GeoGebra, but the tangents can still be edited. They never
/// come to take the name that the user gave to an outer one.
fn awaits_alike(c: &Construction, id: Id, made: &Construction, again: Id) -> bool {
    let labels = (c.awaited_label(id), made.awaited_label(again));
    let common = matches!(c.def(id), Def::Lines(LineDef::CommonTangent(_)));
    let named = |label: Option<&LateLabel>| label.is_some_and(|l| *l != LateLabel::Dormant);
    let takes = |c: &Construction, label: Option<&LateLabel>| match label {
        Some(LateLabel::Wanted(label)) => c.id(label).is_some(),
        _ => false,
    };
    labels.0 == labels.1
        || (common
            && named(labels.0)
            && named(labels.1)
            && (takes(c, labels.0) || !takes(made, labels.1)))
}

/// Whether the command that made `id` has the same outputs in `made`, with
/// the labels that `name` gives them, and the ones without a label wait for
/// the same one.
pub(crate) fn same_outputs(
    c: &Construction,
    made: &Construction,
    id: Id,
    name: &dyn Fn(&str) -> String,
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
                && awaits_alike(c, *id, made, again)
        })
}

impl Log {
    /// Writes down the labels that the last updates of `c` gave to outputs,
    /// and the new ones of the objects that had them before. Returns what
    /// changed. The lines stay as they are when a replay of them would make
    /// another document: it then gives the labels where the updates are.
    pub(crate) fn settle_output_labels(&mut self, c: &mut Construction) -> OutputLabelChanges {
        self.settle_with(c, &|_, _| ())
    }

    /// `born` writes the lines of the outputs that the same updates made.
    pub(super) fn settle_with(
        &mut self,
        c: &mut Construction,
        born: &dyn Fn(&mut Log, &Construction),
    ) -> OutputLabelChanges {
        let changes = c.take_output_label_changes();
        if changes.published.is_empty() && changes.renames.is_empty() {
            born(self, c);
            return changes;
        }
        let checked = |mut log: Log| {
            born(&mut log, c);
            log.replaying(c)
        };
        let taken = |(label, _): &(String, String)| self.line_labels.contains(label);
        let displaced = if changes.renames.iter().any(taken) {
            None
        } else {
            self.displacing(c, &changes)
        };
        let written = displaced.as_ref().and_then(|displaced| {
            let stated = checked(displaced.publishing(c, &changes));
            stated.or_else(|| (!changes.renames.is_empty()).then(|| checked(displaced.clone()))?)
        });
        *self = written.unwrap_or_else(|| {
            let waits = changes
                .displaced
                .iter()
                .any(|&id| waiting_slots(c, id).is_some());
            let settled = !waits && !changes.published.is_empty();
            let outside = displaced.filter(|log| settled && log.lacks(c, &changes.published));
            let mut log = match outside {
                Some(mut log) => {
                    log.line_labels.note_published(c, &changes);
                    log
                }
                None => {
                    let mut log = self.renamed_beside_lines(c, &changes.renames);
                    log.line_labels.note(c, &changes);
                    log
                }
            };
            born(&mut log, c);
            log
        });
        self.note_published(c, &changes);
        changes
    }

    /// The same for a replay `c` of this journal, which has the labels that
    /// the updates in it gave before. What the document says of an object is
    /// about its last name already, and so are the lines after the update:
    /// an object that made room keeps its lines. An output that made room in
    /// the same updates has none.
    pub(super) fn settle_replayed_labels(&mut self, c: &mut Construction) {
        let changes = c.take_output_label_changes();
        if changes.published.is_empty() && changes.renames.is_empty() {
            return;
        }
        let mut displaced = changes.displaced.iter();
        if displaced.all(|id| changes.published.contains(id)) {
            if let Some(written) = self.publishing(c, &changes).replaying(c) {
                *self = written;
                return;
            }
        }
        self.line_labels.note(c, &changes);
    }

    fn note_published(&mut self, c: &Construction, changes: &OutputLabelChanges) {
        if !changes.published.is_empty() {
            let labels = changes.published.iter().map(|&id| c.label(id).to_owned());
            self.note_taken(&labels.collect::<Vec<_>>());
        }
    }

    /// The journal as a replay leaves it, if the replay makes `c` again.
    fn replaying(&self, c: &Construction) -> Option<Log> {
        let (mut made, mut kept) = self.replayed(Some(c)).ok()?;
        let changes = made.take_output_label_changes();
        kept.line_labels.note(&made, &changes);
        same_document((c, self), (&made, &kept)).then_some(kept)
    }

    /// Whether a replay has none of the labels of `outputs`: the update that
    /// gave them is in no line. An object that made room for them then has its
    /// new label from its own line on, or the replay calls it by theirs.
    fn lacks(&self, c: &Construction, outputs: &[Id]) -> bool {
        let none = |made: &Construction| outputs.iter().all(|&id| made.id(c.label(id)).is_none());
        !outputs.is_empty() && self.replayed(Some(c)).is_ok_and(|(made, _)| none(&made))
    }

    /// The journal with the new names of the objects that made room for a
    /// label in what it says beside its lines: that is about the end of them.
    fn renamed_beside_lines(&self, c: &Construction, renames: &[(String, String)]) -> Log {
        let lines = self.ops.items().len();
        renames.iter().fold(self.clone(), |log, (from, to)| {
            log.renamed_exactly(c, from, to, lines).unwrap_or(log)
        })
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
