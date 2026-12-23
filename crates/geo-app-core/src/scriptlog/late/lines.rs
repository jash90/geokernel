//! Labels that the lines do not have: a replay gives them where an update
//! gave them.

use super::*;

/// What the lines call the objects whose label came later than the lines
/// can have it: the label that an object had before it made room, or nothing
/// for an output without a label at that place. Every other object has the
/// label of its line.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LineLabels(BTreeMap<String, Option<String>>);

impl LineLabels {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn contains(&self, label: &str) -> bool {
        self.0.contains_key(label)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// Whether every object still has its label in `made`.
    pub(crate) fn stay(&self, c: &Construction, made: &Construction) -> bool {
        self.iter().all(|label| stays(c, made, label))
    }

    /// Whether the objects still have these labels in `made`, after an edit of
    /// the document `c`, unless they are gone: the updates of a replay give
    /// the labels again, and another one can be free then.
    pub(crate) fn kept(&self, c: &Construction, made: &Construction) -> bool {
        self.0.iter().all(|(label, written)| {
            // An empty cell shows nothing under any name.
            if made.id(label).is_some_and(|id| !made.is_blank_cell(id)) {
                return stays(c, made, label);
            }
            let Some(id) = c.id(label) else { return true };
            let same_kind = |id: Id, other: Id| c.kind(id) == made.kind(other);
            match written {
                Some(_) if c.is_blank_cell(id) => true,
                Some(written) => !made.id(written).is_some_and(|other| same_kind(id, other)),
                None => {
                    let owner = public_label(c, c.output_owner(id).unwrap_or(id));
                    owner.is_none_or(|owner| made.id(owner).is_none())
                }
            }
        })
    }

    /// The label in the lines of the object that is called `label` now.
    pub(crate) fn written<'a>(&'a self, label: &'a str) -> Option<&'a str> {
        match self.0.get(label) {
            Some(written) => written.as_deref(),
            None => Some(label),
        }
    }

    /// The labels in the lines that are no names of their objects now, each
    /// with the name if the object still has one.
    pub(crate) fn current(&self) -> BTreeMap<&str, Option<&str>> {
        let none = self.iter().map(|label| (label, None));
        let moved = self.0.iter();
        let moved = moved.filter_map(|(label, written)| Some((written.as_deref()?, label)));
        none.chain(moved.map(|(written, label)| (written, Some(label.as_str()))))
            .collect()
    }

    /// Takes note of `changes` that the lines do not have.
    pub(super) fn note(&mut self, c: &Construction, changes: &OutputLabelChanges) {
        for ((from, to), id) in changes.renames.iter().zip(&changes.displaced) {
            let written = match self.0.remove(from) {
                Some(written) => written,
                None if changes.published.contains(id) => None,
                None => Some(from.clone()),
            };
            self.0.insert(to.clone(), written);
        }
        let published = changes.published.iter().map(|&id| c.label(id).to_owned());
        self.0.extend(published.map(|label| (label, None)));
    }
}

/// Whether the object `label` is the same output of its command in `made`.
fn stays(c: &Construction, made: &Construction, label: &str) -> bool {
    let slot = |c: &Construction, id| c.output_slots(id)?.iter().position(|&slot| slot == id);
    match (c.id(label), made.id(label)) {
        (Some(id), Some(other)) => slot(c, id) == slot(made, other),
        (id, other) => id == other,
    }
}

/// Whether the line of the object `id` calls `other` by its label.
fn reads(c: &Construction, id: Id, other: Id) -> bool {
    let mut pending = vec![id];
    let mut seen = BTreeSet::new();
    while let Some(id) = pending.pop() {
        for input in c.reads(id) {
            if input == other {
                return true;
            }
            if public_label(c, input).is_none() && seen.insert(input) {
                pending.push(input);
            }
        }
    }
    false
}

impl Log {
    /// The journal with the present names of the objects in their lines, for
    /// a file, which has no updates between them. A replay is not what it is
    /// for: an object can have its name before another one gives it up.
    pub(crate) fn in_current_labels(&self, c: &Construction) -> Cow<'_, Log> {
        let current = self.line_labels.current();
        if current.values().all(Option::is_none) {
            return Cow::Borrowed(self);
        }
        let mut log = self.clone();
        log.line_labels = LineLabels::default();
        log.ops = Chain::default();
        for op in self.ops.items() {
            let Op::Define(entry) = op else {
                log.ops.push(op.clone());
                continue;
            };
            let named = |label: &String| match current.get(label.as_str()) {
                Some(label) => label.map(str::to_owned),
                None => Some(label.clone()),
            };
            let labels: Vec<String> = entry.labels.iter().filter_map(named).collect();
            let Some(id) = labels.first().and_then(|label| c.id(label)) else {
                continue;
            };
            let mut line = match definition(entry) {
                _ if labels == entry.labels => entry.line.clone(),
                _ if labels.len() > 1 => slot_line(entry, entry.labels.iter().map(String::as_str)),
                Cow::Owned(command) => format!("{} = {command}", entry.labels[0]),
                Cow::Borrowed(_) => entry.line.clone(),
            };
            for (&written, &label) in &current {
                let Some(label) = label else { continue };
                let other = c.id(label);
                if labels.iter().any(|own| own == label)
                    || other.is_some_and(|other| reads(c, id, other))
                {
                    line = rename_line(&line, written, label, c.is_independent_text(id));
                }
            }
            log.ops.push(Op::Define(Entry { labels, line }));
        }
        Cow::Owned(log)
    }
}
