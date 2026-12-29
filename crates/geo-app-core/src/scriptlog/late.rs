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
pub(super) use cells::command;
use cells::definition;
use compare::same_document;
use geo_kernel::kernel::output_labels::LateLabel;
use geo_kernel::kernel::Checkpoint;
pub(super) use lines::inputs;
pub(crate) use lines::LineLabels;
pub(super) use loaded::{LoadedLabels, Written};

mod cells;
mod compare;
mod lines;
mod loaded;
mod redefined;

/// The line of `entry` with every output of its command in a slot of its
/// own. A line without a label has the name that it waits for in quotes, and
/// so has a point of a command without a name (its line says it already). Any
/// other output without a label leaves its slot empty. The first line of a
/// command that is not listed yet has its own label in quotes.
fn slot_entry(c: &Construction, entry: &Entry, slots: &[Id]) -> Entry {
    let head = entry.line.split_once('=').map_or("", |(head, _)| head);
    let says = |id: &Id| c.kind(*id) == Kind::Line || head.contains('"');
    let label = |&id: &Id| public_label(c, id);
    let slot = |id: &Id| match c.awaited_label(*id).filter(|_| says(id)) {
        Some(LateLabel::Unseen) => format!("\"{}\"", c.label(*id)).into(),
        _ if label(id).is_some() => label(id).unwrap_or_default().into(),
        Some(LateLabel::Wanted(name)) => format!("\"{name}\"").into(),
        Some(LateLabel::Default) => "\"\"".into(),
        Some(LateLabel::Dormant) | None => Cow::Borrowed(""),
    };
    Entry {
        line: slot_line(entry, slots.iter().map(slot)),
        labels: slots.iter().filter_map(label).map(str::to_owned).collect(),
    }
}

fn slot_line<S: std::borrow::Borrow<str>>(
    entry: &Entry,
    labels: impl Iterator<Item = S>,
) -> String {
    let labels = labels.collect::<Vec<_>>().join(", ");
    format!("{{{labels}}} = {}", definition(entry))
}

/// The label of the command of `line` when all its names are in quotes: the
/// command is not listed yet (`Construction::awaits_first_label`). A line that
/// just names the first output is that of a command that is or was listed.
pub(super) fn unseen_label(line: &str) -> Option<&str> {
    let head = line.split_once('=')?.0.trim();
    let slots = head.strip_prefix('{')?.strip_suffix('}')?.split(',');
    let mut names = slots.map(|slot| slot.trim().strip_prefix('"')?.strip_suffix('"'));
    let first = names.next()??;
    (!first.is_empty() && names.all(|name| name.is_some())).then_some(first)
}

/// The line of a command that is listed from now on.
pub(super) fn seen_line(line: &str) -> Option<String> {
    let label = unseen_label(line)?;
    Some(line.replacen(&format!("\"{label}\""), label, 1))
}

/// The line that `seen_line` made `line` of.
pub(super) fn unseen_line(line: &str) -> Option<String> {
    let (first, others) = line.strip_prefix('{')?.split_once(',')?;
    Some(format!("{{\"{first}\",{others}"))
}

/// `line` with `awaited` in place of every name that its outputs wait for.
fn with_awaited(line: &str, awaited: impl Fn(&str) -> String) -> Option<String> {
    let (head, rhs) = line.split_once('=')?;
    if !head.starts_with('{') || !head.contains('"') {
        return None;
    }
    let own = unseen_label(line);
    let slot = |(at, part): (usize, &str)| match at % 2 {
        0 => part.trim_end_matches('~').to_owned(),
        _ if at == 1 && own.is_some() => format!("\"{part}\""),
        _ => awaited(part),
    };
    let head: String = head.split('"').enumerate().map(slot).collect();
    Some(format!("{head}={rhs}"))
}

/// `line` with `~` before the names that its outputs wait for: a replay then
/// gives the labels where an update defines the outputs, not at its end. No
/// update has defined those of a command that is not listed.
fn released_line(line: &str) -> Option<String> {
    let released = with_awaited(line, |name| format!("~\"{name}\""));
    released.filter(|_| unseen_label(line).is_none())
}

/// `line` with a default name for every output that waits for its label.
pub(super) fn unnamed_line(line: &str) -> Option<String> {
    with_awaited(line, |_| "\"\"".to_owned())
}

pub(super) fn public_label(c: &Construction, id: Id) -> Option<&str> {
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

/// `entry` with what the lines of its command wait for, if its own line does
/// not say it: a replay must not find out again which line has the label.
fn waiting_lines(c: &Construction, entry: &Entry) -> Option<Entry> {
    let first = c.id(entry.labels.first()?)?;
    let slots = c
        .output_slots(first)
        .filter(|_| c.kind(first) == Kind::Line)?;
    if slots.iter().all(|&id| c.awaited_label(id).is_none()) {
        return None;
    }
    let stated = slot_entry(c, entry, &slots);
    (stated.labels == entry.labels && stated.line != entry.line).then_some(stated)
}

/// `entry` with its outputs in their slots, when they read a point where a new
/// locus put it: a replay makes them with the point at its parameter, where
/// others of them can be defined.
fn moved_slots(c: &Construction, entry: &Entry) -> Option<Entry> {
    let first = c.id(entry.labels.first()?)?;
    if !c.everything_below(c.moved_locus_drivers()).contains(&first) {
        return None;
    }
    if let Some(slots) = c.output_slots(first) {
        let stated = slot_entry(c, entry, &slots);
        return (stated.labels == entry.labels).then_some(stated);
    }
    let filled = geo_kernel::script::made_output_slots(c, &command(entry), first)?;
    filled_entry(entry, filled)
}

/// `entry` with its labels in the slots that are `filled`.
fn filled_entry(entry: &Entry, filled: Vec<bool>) -> Option<Entry> {
    if filled.iter().filter(|&&made| made).count() != entry.labels.len() {
        return None;
    }
    let mut labels = entry.labels.iter();
    let slots = filled
        .iter()
        .map(|&made| made.then(|| labels.next()).flatten());
    let slots = slots.map(|label| label.map_or("", String::as_str));
    Some(Entry {
        line: slot_line(entry, slots),
        labels: entry.labels.clone(),
    })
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
            .and_then(|filled| filled_entry(entry, filled));
        let stated = match filled {
            Some(stated) => stated,
            None => Entry {
                line: stated_line(entry, &BTreeSet::new())?,
                labels: entry.labels.clone(),
            },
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

/// The first of the `lines` with the label `label` that defines the object
/// `id`: the later ones define it again. `None` for an output whose label is
/// in no line yet.
fn first_definition(
    c: &Construction,
    id: Id,
    label: &str,
    lines: &[(usize, &Entry)],
    holder: &dyn Fn(&str) -> Option<Id>,
) -> Option<usize> {
    // A command that lost an output freed its label for another object.
    let freed = growth_owner(c, label).is_some_and(|first| c.is_freed_output(first));
    let mut start = None;
    for &(at, entry) in lines.iter().rev() {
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

/// The outputs of the commands that made `ids`, for every command once.
fn groups(c: &Construction, ids: impl Iterator<Item = Id>) -> Vec<Vec<Id>> {
    let owners: BTreeSet<Id> = ids.map(|id| c.output_owner(id).unwrap_or(id)).collect();
    let slots = owners.into_iter().filter_map(|id| c.output_slots(id));
    slots.collect()
}

/// What each name is after `renames`, one object after the other.
pub(crate) fn last_names(renames: &[(String, String)]) -> HashMap<&str, &str> {
    let mut names: HashMap<&str, &str> = HashMap::new();
    for (from, to) in renames.iter().rev() {
        let last = names.get(to.as_str()).copied().unwrap_or(to);
        names.insert(from.as_str(), last);
    }
    names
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
                && c.awaited_label(*id) == made.awaited_label(again)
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

    /// The lines of the replay `c` are at their end: its outputs take their
    /// labels.
    pub(crate) fn release_outputs(&mut self, c: &mut Construction) -> OutputLabelChanges {
        if c.release_outputs() {
            self.keep_texts(c, &OutputLabelChanges::default());
        }
        self.settle_output_labels(c)
    }

    /// `born` writes the lines of the outputs that the same updates made.
    pub(super) fn settle_with(
        &mut self,
        c: &mut Construction,
        born: &dyn Fn(&mut Log, &Construction),
    ) -> OutputLabelChanges {
        c.show_read_outputs();
        let changes = c.take_output_label_changes();
        self.show_outputs(c, &changes);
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
        // An output made room for another one of its command: the line cannot
        // stay as it was typed, so a text with one of the names becomes its own
        // definition when the formula in its cell would be read.
        let published: HashSet<Id> = changes.published.iter().copied().collect();
        let made_room = |&id: &Id| {
            let published = |id: &Id| published.contains(id);
            let slots = c.output_slots(id).unwrap_or_default();
            !published(&id) && slots.iter().any(published)
        };
        let made_room = changes.displaced.iter().any(made_room);
        let stated = displaced.as_ref().and_then(|log| {
            let log = log.publishing(c, &changes);
            let mut named = made_room.then(|| log.clone());
            checked(log).or_else(|| {
                named.as_mut()?.keep_texts(c, &changes);
                checked(named?)
            })
        });
        *self = stated.unwrap_or_else(|| {
            let displaced = displaced.map(|log| log.without_holds());
            let renamed = displaced.clone().filter(|_| !changes.renames.is_empty());
            let mut log = renamed.and_then(checked).unwrap_or_else(|| {
                let waits = |&id: &Id| waiting_slots(c, id).is_some();
                let settled = !changes.published.is_empty() && !changes.displaced.iter().any(waits);
                let lacks = |log: &Log| settled && log.lacks(c, &changes.published);
                let mut log = match displaced.filter(lacks) {
                    Some(mut log) => {
                        log.line_labels.note_published(c, &changes);
                        log
                    }
                    None => {
                        let released = |texts: bool| {
                            let mut log = self.without_holds();
                            if texts {
                                log.keep_texts(c, &changes);
                            }
                            let mut log = log.renamed_beside_lines(c, &changes.renames);
                            log.line_labels.note(c, &changes);
                            log
                        };
                        if let Some(log) = checked(released(false)) {
                            return log;
                        }
                        // The replay gives a label where the update is, so it can
                        // read a formula that left a text before the last line.
                        if let Some(log) = checked(released(true)) {
                            return log.published(c, &changes).unwrap_or(log);
                        }
                        released(false)
                    }
                };
                born(&mut log, c);
                log
            });
            log.state_waiting_lines(c);
            log
        });
        self.note_published(c, &changes);
        changes
    }

    /// The lines of the commands that are listed since the last look at them.
    /// They still have the labels from before the same updates.
    fn show_outputs(&mut self, c: &Construction, changes: &OutputLabelChanges) {
        let before = |&id: &Id| {
            let renamed = changes.displaced.iter().position(|&other| other == id);
            renamed.map_or_else(|| c.label(id), |at| changes.renames[at].0.as_str())
        };
        let shown: Vec<&str> = changes.shown.iter().map(before).collect();
        if !shown.is_empty() {
            *self = self.with_lines(|entry| {
                let label = entry.labels.first()?;
                seen_line(&entry.line).filter(|_| shown.contains(&label.as_str()))
            });
        }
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
        match self.published(c, &changes) {
            Some(written) => *self = written,
            None => self.line_labels.note(c, &changes),
        }
    }

    /// The journal with the new labels in its lines, if a replay makes `c`
    /// again.
    fn published(&self, c: &Construction, changes: &OutputLabelChanges) -> Option<Log> {
        let mut displaced = changes.displaced.iter();
        let written = displaced.all(|id| changes.published.contains(id));
        written.then(|| self.publishing(c, changes).replaying(c))?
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
        let label = |to| NewLabel {
            to,
            start: usize::MAX,
            keep_texts: false,
        };
        let labels = last_names(renames);
        let labels = labels.into_iter().map(|(from, to)| (from, label(to)));
        self.renamed_all(c, &labels.collect())
            .expect("no line changes")
    }

    /// The journal with the objects that made room for a label under their
    /// new one. `None` when a line cannot be written so.
    fn displacing(&self, c: &Construction, changes: &OutputLabelChanges) -> Option<Log> {
        // An output that got the label in the same updates is in no line.
        let mut seen: BTreeSet<Id> = changes.published.iter().copied().collect();
        let displaced = changes.renames.iter().zip(&changes.displaced);
        let displaced: Vec<(Id, &str, &str)> = displaced
            .filter(|(_, &id)| seen.insert(id))
            .map(|((from, _), &id)| (id, from.as_str(), c.label(id)))
            .collect();
        let log = self.without_cell_edits(c, &displaced);
        // The lines have the old labels.
        let ids: HashMap<&str, Id> = displaced.iter().map(|&(id, from, _)| (from, id)).collect();
        let holder = |label: &str| {
            let id = ids.get(label).copied();
            id.or_else(|| c.id(label).filter(|id| !seen.contains(id)))
        };
        let mut lines: HashMap<&str, Vec<(usize, &Entry)>> = HashMap::new();
        for (at, op) in log.ops.items().into_iter().enumerate() {
            let Op::Define(entry) = op else { continue };
            for label in &entry.labels {
                if ids.contains_key(label.as_str()) {
                    lines.entry(label).or_default().push((at, entry));
                }
            }
        }
        let label = |&(id, from, to)| {
            let start = first_definition(c, id, from, lines.get(from)?, &holder)?;
            // An output of a command that made room for another one.
            let keep_texts = c.output_slots(id).is_some();
            let label = NewLabel {
                to,
                start,
                keep_texts,
            };
            Some((from, label))
        };
        let labels = displaced.iter().filter_map(label).collect();
        log.renamed_all(c, &labels).ok()
    }

    /// The journal with the labels of `changes` in the lines of their
    /// commands. A line that kept a label another object has now would be
    /// read as a new definition of that object, so every later line states
    /// its labels.
    fn publishing(&self, c: &Construction, changes: &OutputLabelChanges) -> Log {
        let outputs = changes.published.iter().chain(&changes.displaced);
        self.stating(c, groups(c, outputs.copied()), &changes.published, true)
    }

    /// The command of the last line just ran: see [`waiting_lines`] and
    /// [`moved_slots`].
    pub(crate) fn state_last_line(&mut self, c: &Construction) {
        let Some(Op::Define(entry)) = self.ops.last() else {
            return;
        };
        if let Some(stated) = waiting_lines(c, entry).or_else(|| moved_slots(c, entry)) {
            let typed = entry.clone();
            self.ops.replace_last(Op::Define(stated));
            self.record_cell_input(&typed);
        }
    }

    /// The same for every line, at the end of a replay or of a text. A line
    /// that does not have a label of its command stays as it is.
    pub(crate) fn state_waiting_lines(&mut self, c: &Construction) {
        let waiting = c
            .unlabelled_outputs()
            .filter(|&id| c.kind(id) == Kind::Line);
        let groups = groups(c, waiting);
        if !groups.is_empty() {
            *self = self.stating(c, groups, &[], false);
        }
    }

    /// The journal whose outputs take their labels where the updates give
    /// them instead of at the end of its lines.
    fn without_holds(&self) -> Log {
        self.with_lines(|entry| released_line(&entry.line))
    }

    /// The journal after its outputs forgot the names that they waited for. A
    /// name with a `~` stays: an update before the end of the lines gives it.
    pub(super) fn with_forgotten_names(&self) -> Log {
        self.with_lines(|entry| {
            let (head, _) = entry.line.split_once('=')?;
            let line = unnamed_line(&entry.line).filter(|_| !head.contains('~'))?;
            (line != entry.line).then_some(line)
        })
    }

    /// The journal with the lines that `written` has another text for.
    fn with_lines(&self, written: impl Fn(&Entry) -> Option<String>) -> Log {
        let written = |op: &Op| match op {
            Op::Define(entry) => written(entry),
            _ => None,
        };
        let mut log = self.clone();
        let ops = self.ops.items();
        if let Some(start) = ops.iter().position(|op| written(op).is_some()) {
            log.ops = self.ops.prefix(start);
            for &op in &ops[start..] {
                match (op, written(op)) {
                    (Op::Define(entry), Some(line)) => {
                        let labels = entry.labels.clone();
                        log.ops.push(Op::Define(Entry { labels, line }));
                        log.record_cell_input(entry);
                    }
                    _ => log.ops.push(op.clone()),
                }
            }
        }
        log
    }

    /// The labels of the commands that `c` does not list.
    pub(crate) fn unseen_labels(&self, c: &Construction) -> BTreeSet<String> {
        let labels = c.unseen_commands().map(|id| c.label(id));
        let mut labels: BTreeSet<&str> = labels.collect();
        if !labels.is_empty() {
            let lines = self.entries().filter_map(|entry| unseen_label(&entry.line));
            let lines: BTreeSet<&str> = lines.collect();
            labels.retain(|label| lines.contains(label));
        }
        labels.into_iter().map(str::to_owned).collect()
    }

    /// The journal without the commands that `c` does not list: a file and a
    /// stored undo state of the reference do not have them (`MyXMLHandler`
    /// leaves out a command without a label). `None` when there is none.
    pub(crate) fn without_unseen(&self, c: &Construction) -> Option<Log> {
        let labels = self.unseen_labels(c);
        (!labels.is_empty()).then(|| {
            let mut log = self.clone();
            log.drop_labels(&labels);
            log.keep_labels(|label| !labels.contains(label));
            log.forget_tool_conditions(&labels);
            log
        })
    }

    /// The journal ready for renames: the line of a command with outputs that
    /// wait for their label lists all of them.
    pub(crate) fn ready_for_renames(&self, c: &Construction, pairs: &[(String, String)]) -> Log {
        let renames = pairs.iter();
        let renames = renames.filter_map(|(from, to)| Some((c.id(from)?, from.as_str(), &to[..])));
        let renames: Vec<_> = renames.collect();
        let groups = renames.iter().filter_map(|&(id, ..)| waiting_slots(c, id));
        self.without_cell_edits(c, &renames)
            .stating(c, groups.collect(), &[], false)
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
                let Some(slots) = groups.remove(&group) else {
                    continue;
                };
                let stated = slot_entry(c, entry, &slots);
                // Without new labels one that is in no line stays outside.
                if later || (stated.labels == entry.labels && stated.line != entry.line) {
                    lines.insert(at, stated);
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
