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

    /// Whether `line` names one of the objects, by its label or by the one in
    /// the lines, in either spelling of an index.
    pub(crate) fn named_in(&self, line: &str) -> bool {
        let plain = |name: &str| name.replace(['{', '}'], "");
        let names: BTreeSet<String> = self.current().into_keys().map(plain).collect();
        !names.is_empty()
            && Bound::new(line)
                .free_tokens()
                .any(|token| names.contains(&plain(token)))
    }

    /// Whether an object that made room for an output would have its old label
    /// again without the objects `gone`, and with it all that the document
    /// says of the output. An empty cell shows nothing under any name.
    pub(crate) fn come_back(&self, c: &Construction, gone: &BTreeSet<String>) -> bool {
        let made_room = |(label, written): (&String, &Option<String>)| {
            c.id(label).filter(|&id| !c.is_blank_cell(id))?;
            c.id(written.as_ref()?)
        };
        let mut pending: Vec<Id> = self.0.iter().filter_map(made_room).collect();
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if gone.contains(c.label(id)) {
                return true;
            }
            if seen.insert(id) {
                pending.extend(c.reads(id));
                pending.extend(c.output_owner(id));
            }
        }
        false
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
        self.note_published(c, changes);
    }

    /// The same when the lines have the new labels of the objects that made
    /// room.
    pub(super) fn note_published(&mut self, c: &Construction, changes: &OutputLabelChanges) {
        let published = changes.published.iter().map(|&id| c.label(id).to_owned());
        self.0.extend(published.map(|label| (label, None)));
    }
}

/// What the line of the object `id` can call by a label: all that it reads,
/// also through helpers without a name.
pub(in crate::scriptlog) fn inputs(c: &Construction, id: Id) -> BTreeSet<Id> {
    let mut pending = vec![id];
    let mut seen = BTreeSet::new();
    while let Some(id) = pending.pop() {
        for input in c.reads(id) {
            if seen.insert(input) && public_label(c, input).is_none() {
                pending.push(input);
            }
        }
    }
    seen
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
        // A name that a root command took back (`GeoElement.setLabel`) is
        // still that of its point in the lines of the command.
        let is_root_point = |label: &str| {
            let id = c.id(label);
            id.is_some_and(|id| geo_kernel::script::slot_outputs(c, id).is_some())
        };
        let taken_back = |written: &str, label: Option<&str>| {
            is_root_point(written) && !label.is_some_and(is_root_point)
        };
        let taken_back: BTreeSet<&str> = current
            .iter()
            .filter_map(|(&written, &label)| taken_back(written, label).then_some(written))
            .collect();
        let mut root_names = BTreeSet::new();
        let mut log = self.clone();
        log.line_labels = LineLabels::default();
        log.ops = Chain::default();
        for op in self.ops.items() {
            let Op::Define(entry) = op else {
                log.ops.push(op.clone());
                continue;
            };
            if !taken_back.is_empty() {
                let of_root = boundary_slot_owner(entry.rhs()).map_or_else(
                    || geo_kernel::script::is_root_command(entry.rhs()),
                    |owner| root_names.contains(owner),
                );
                if of_root {
                    root_names.extend(entry.labels.iter().map(String::as_str));
                    let own = |label: &String| taken_back.contains(label.as_str());
                    if entry.labels.iter().any(own) {
                        log.ops.push(op.clone());
                        continue;
                    }
                }
            }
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
            let read = inputs(c, id);
            for (&written, &label) in &current {
                let Some(label) = label else { continue };
                if labels.iter().any(|own| own == label)
                    || c.id(label).is_some_and(|other| read.contains(&other))
                {
                    line = rename_line(&line, &renaming(written, label), c.is_independent_text(id));
                }
            }
            log.ops.push(Op::Define(Entry { labels, line }));
        }
        Cow::Owned(log)
    }
}
