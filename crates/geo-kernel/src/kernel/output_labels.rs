use super::{brace_twin, Construction, Def, Error, Id, Kind};
use crate::algo::polygon::{self, PolygonDef};
use crate::{bound, script};
use std::collections::{BTreeMap, BTreeSet};

/// A slot can exist without a public label, independently of its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LateLabel {
    Dormant,
    Default,
    Wanted(String),
    /// The first line of a command that has never had a defined one. It has
    /// its label, but the command is not listed (`GeoElement.setLabel`).
    Unseen,
}

/// What updates did to labels since the last look at it.
#[derive(Debug, Default)]
pub struct OutputLabelChanges {
    pub relabelled: bool,
    /// The objects that gave up their label for an output: old and new label.
    pub renames: Vec<(String, String)>,
    /// These objects, in the order of `renames`.
    pub displaced: Vec<Id>,
    /// The outputs that got their first label.
    pub published: Vec<Id>,
    /// The first outputs of the commands that are listed since then.
    pub shown: Vec<Id>,
}

impl OutputLabelChanges {
    pub(crate) fn discard_since(&mut self, len: usize) {
        self.published.retain(|id| id.0 < len);
        self.shown.retain(|id| id.0 < len);
        let mut kept = self.displaced.iter().map(|id| id.0 < len);
        self.renames.retain(|_| kept.next().unwrap_or(false));
        self.displaced.retain(|id| id.0 < len);
    }

    fn note_rename(&mut self, id: Id, from: String, to: String) {
        self.relabelled = true;
        self.renames.push((from, to));
        self.displaced.push(id);
    }
}

impl Construction {
    pub(crate) fn add_empty_interval_slot(
        &mut self,
        def: Def,
        owner: Option<Id>,
    ) -> Result<Id, Error> {
        let id = Id(self.len());
        let label = super::freed_label(id);
        if let Some(owner) = owner {
            return self.add_output(&label, def, owner);
        }
        let id = self.add(&label, def)?;
        let index = self.step;
        self.elements.insert(index, id.0 as u32);
        self.step += 1;
        self.reindex_elements_from(index);
        self.update_protocol();
        Ok(id)
    }

    pub(crate) fn retain_output(
        &mut self,
        owner: Id,
        def: Def,
        label: LateLabel,
    ) -> Result<Id, Error> {
        let id = self.add_output(&format!("\0output{}", self.len()), def, owner)?;
        self.output_labels.insert(id, label);
        Ok(id)
    }

    pub(crate) fn set_output_label(&mut self, id: Id, label: LateLabel) {
        self.output_labels.insert(id, label);
    }

    pub(crate) fn waits_for_label(&self, id: Id) -> bool {
        self.output_labels.contains_key(&id)
    }

    /// The label that the output `id` gets once it is defined.
    pub fn awaited_label(&self, id: Id) -> Option<&LateLabel> {
        self.output_labels.get(&id)
    }

    pub(crate) fn clear_output_label(&mut self, id: Id) {
        self.output_labels.remove(&id);
    }

    /// `owner` is the first of the lines that a new command made without a
    /// defined one. A line of the journal says it with all names in quotes.
    pub(crate) fn await_first_label(&mut self, owner: Id) {
        if self.held_outputs.is_none() && !self.file_slots {
            self.set_output_label(owner, LateLabel::Unseen);
        }
    }

    /// Whether the command that made `id` has never had a defined line:
    /// GeoGebra has no label for it yet, so the document does not list it. A
    /// line that another object reads is listed.
    pub fn awaits_first_label(&self, id: Id) -> bool {
        self.output_labels.get(&id) == Some(&LateLabel::Unseen)
            && self.children(id).next().is_none()
    }

    /// The first lines of the commands that are not listed.
    pub fn unseen_commands(&self) -> impl Iterator<Item = Id> + '_ {
        let waiting = self.output_labels.keys().copied();
        waiting.filter(|&id| self.awaits_first_label(id))
    }

    /// The commands whose first line is read are listed from now on, also
    /// when what reads it goes.
    pub fn show_read_outputs(&mut self) {
        let unseen = self.output_labels.iter();
        let unseen = unseen.filter(|(_, label)| **label == LateLabel::Unseen);
        let unseen = unseen.map(|(id, _)| *id);
        let read: Vec<Id> = unseen.filter(|&id| !self.awaits_first_label(id)).collect();
        for id in read {
            self.show_output(id);
        }
    }

    /// A text that is no definition, such as a dynamic color, makes no child of
    /// what it names: the commands that it names are listed here.
    pub fn show_named_outputs(&mut self, text: &str) {
        let named = |&id: &Id| bound::words(text).any(|(_, word)| word == self.label(id));
        let named: Vec<Id> = self.unseen_commands().filter(named).collect();
        for id in named {
            self.show_output(id);
        }
    }

    fn show_output(&mut self, owner: Id) {
        if self.output_labels.get(&owner) == Some(&LateLabel::Unseen) {
            self.output_labels.remove(&owner);
            self.output_label_changes.shown.push(owner);
            self.output_label_changes.relabelled = true;
        }
    }

    /// From here the lines say in quotes which outputs have no label at their
    /// end (`{t, "t"} = ...`): what the lines define in between decides nothing.
    pub fn hold_outputs(&mut self) {
        self.held_outputs = Some(BTreeSet::new());
    }

    /// The lines are at their end: an output that is defined takes its label, a
    /// default one as when a file is opened. Returns whether one did.
    pub fn release_outputs(&mut self) -> bool {
        let published = self.output_label_changes.published.len();
        let held = self.held_outputs.take().unwrap_or_default();
        let (unnamed, named): (BTreeSet<Id>, BTreeSet<Id>) = held.into_iter().partition(|id| {
            self.output_labels.get(id) == Some(&LateLabel::Default)
                && script::is_finite(&self.value(*id))
        });
        for id in named {
            self.publish_output_label(id);
        }
        self.publish_reopened(&unnamed);
        self.output_label_changes.published.len() > published
    }

    pub fn holds_outputs(&self) -> bool {
        self.held_outputs
            .as_ref()
            .is_some_and(|held| !held.is_empty())
    }

    pub(crate) fn hold_output(&mut self, id: Id) {
        if let Some(held) = &mut self.held_outputs {
            held.insert(id);
        }
    }

    fn is_held(&self, id: Id) -> bool {
        self.held_outputs
            .as_ref()
            .is_some_and(|held| held.contains(&id))
    }

    pub(crate) fn publish_output_label(&mut self, id: Id) {
        let Some(pending) = self.output_labels.get(&id).filter(|_| !self.is_held(id)) else {
            return;
        };
        if matches!(pending, LateLabel::Dormant) || !script::is_finite(&self.value(id)) {
            return;
        }
        self.show_output(self.output_owner(id).unwrap_or(id));
        let Some(pending) = self.output_labels.remove(&id) else {
            return;
        };
        let label = match pending {
            LateLabel::Wanted(label) => label,
            LateLabel::Default if self.kind(id) == Kind::Point => {
                polygon::default_point_label(self)
            }
            LateLabel::Default => {
                polygon::default_line_label(self, &Default::default()).expect("free line label")
            }
            LateLabel::Dormant | LateLabel::Unseen => unreachable!(),
        };
        self.reclaim_output_label(id, &label);
        self.mark_labelled_saved_slot(id);
        self.output_label_changes.published.push(id);
    }

    /// The outputs of the command that made `id` in the order of its
    /// algorithm, those without a label too. `None` when the command has no
    /// output that waits for its label.
    pub fn output_slots(&self, id: Id) -> Option<Vec<Id>> {
        let owner = self.output_owner(id).unwrap_or(id);
        let retained = script::retained_output_index(self.def(owner)).is_some();
        if !retained && !matches!(self.def(owner), Def::Polygon(PolygonDef::Polygon(_))) {
            return None;
        }
        let outputs = self.ids_from(owner.0 + 1);
        let mut slots: Vec<Id> = std::iter::once(owner)
            .chain(outputs.take_while(|&id| self.output_owner(id) == Some(owner)))
            .collect();
        if retained {
            slots.sort_by_key(|&id| script::retained_output_index(self.def(id)));
        }
        Some(slots)
    }

    /// The outputs that wait for their label.
    pub fn unlabelled_outputs(&self) -> impl Iterator<Item = Id> + '_ {
        self.output_labels.keys().copied()
    }

    pub(crate) fn mark_labelled_saved_slot(&mut self, id: Id) {
        self.labelled_saved_slots.insert(id);
    }

    /// An empty slot in the archive may be visible on load and get a name.
    pub fn is_labelled_saved_slot(&self, id: Id) -> bool {
        self.labelled_saved_slots.contains(&id)
    }

    /// Takes the labels away that points of root commands got because the file
    /// has none for them, and returns them for [`Self::show_saved_slots`]: the
    /// document as the file names it.
    pub fn hide_saved_slots(&mut self) -> Vec<(Id, String)> {
        let mut slots: Vec<Id> = self.labelled_saved_slots.iter().copied().collect();
        slots.retain(|&id| script::slot_outputs(self, id).is_some());
        let mut hidden = Vec::new();
        for id in slots {
            let label = self.label(id).to_owned();
            if self.free_output_label(id) {
                hidden.push((id, label));
            }
        }
        hidden
    }

    pub fn show_saved_slots(&mut self, slots: Vec<(Id, String)>) {
        for (id, label) in slots {
            let shown = self.relabel_output(id, &label);
            debug_assert_eq!(shown, Ok(()));
        }
    }

    /// Reads the labels that newly visible slots took.
    pub fn take_output_label_changes(&mut self) -> OutputLabelChanges {
        std::mem::take(&mut self.output_label_changes)
    }

    /// Empty XML slots reopen without a preferred name. The entry of the
    /// journal for it ends the lines of a file.
    pub fn restore_empty_output_labels(&mut self) -> bool {
        self.end_file_slots();
        if self.output_labels.is_empty() {
            return false;
        }
        let slots: Vec<_> = self.output_labels.keys().copied().collect();
        let mut visible = BTreeSet::new();
        for id in slots {
            if self.output_labels[&id] == LateLabel::Unseen {
                continue;
            }
            self.set_output_label(id, LateLabel::Default);
            if script::is_finite(&self.value(id)) && !self.is_held(id) {
                visible.insert(id);
            }
        }
        self.publish_reopened(&visible);
        true
    }

    /// The entry of the journal for [`Self::restore_empty_output_labels`]. The
    /// lines before it say no name in quotes that was forgotten then: one that
    /// they do say is of a later definition in the place of an old line.
    pub(crate) fn replay_empty_output_labels(&mut self) {
        let held = self.held_outputs.iter().flatten();
        let stated = held.filter_map(|id| Some((*id, self.output_labels.get(id)?.clone())));
        let stated: Vec<_> = stated.collect();
        self.restore_empty_output_labels();
        self.output_labels.extend(stated);
    }

    fn publish_reopened(&mut self, visible: &BTreeSet<Id>) {
        if visible.is_empty() {
            return;
        }
        for (label, id) in self.reopened_labels(visible) {
            self.set_output_label(id, LateLabel::Wanted(label));
            self.publish_output_label(id);
        }
    }

    /// The names of the outputs `visible` that a file lists without one.
    /// An output takes the first default name that is free among the objects
    /// before it, and a later object with the same name moves it on to the
    /// next index (`GeoElement.setLabel`).
    fn reopened_labels(&self, visible: &BTreeSet<Id>) -> BTreeMap<String, Id> {
        let mut listed: Vec<_> = self
            .ids()
            .filter(|&id| visible.contains(&id) || !self.label(id).starts_with('\0'))
            .map(|id| {
                let slot = script::retained_output_index(self.def(id)).map(usize::from);
                (self.protocol_index(id), slot.unwrap_or(id.0), id)
            })
            .collect();
        listed.sort_unstable();
        let mut late = BTreeMap::new();
        let mut loaded = std::collections::HashSet::new();
        // A name that was taken stays taken: a late output only leaves its
        // name to another object.
        let mut defaults = [0; 2];
        let mut indexes = std::collections::HashMap::<String, usize>::new();
        for (_, _, id) in listed {
            if visible.contains(&id) {
                let point = self.kind(id) == Kind::Point;
                let label =
                    polygon::default_label_beside(point, &mut defaults[usize::from(point)], |l| {
                        loaded.contains(l) || late.contains_key(l)
                    });
                late.insert(label, id);
                continue;
            }
            let label = self.label(id);
            if let Some(moved) = late.remove(label) {
                let prefix = label.split('_').next().unwrap_or(label);
                let index = indexes.entry(prefix.to_owned()).or_insert(1);
                let next = loop {
                    let long = format!("{prefix}_{{{index}}}");
                    let short = format!("{prefix}_{index}");
                    let taken = |l: &str| l == label || loaded.contains(l) || late.contains_key(l);
                    if !taken(&long) && (*index >= 10 || !taken(&short)) {
                        break long;
                    }
                    *index += 1;
                };
                late.insert(next, moved);
            }
            loaded.insert(label);
        }
        late
    }

    /// Moves outputs that took a default name while a file loads out of the
    /// way of `labels`, the names that its next line gives. Returns whether
    /// one had to move.
    pub fn yield_default_labels<'a>(&mut self, labels: impl IntoIterator<Item = &'a str>) -> bool {
        let mut moved = false;
        if self.labelled_saved_slots.is_empty() {
            return moved;
        }
        for label in labels {
            let holder = self.id(label);
            if let Some(id) = holder.filter(|&id| self.is_labelled_saved_slot(id)) {
                let next = script::index_label(self, label.split('_').next().unwrap_or(label));
                self.relabel_outputs(&[id], &[&next]);
                self.output_label_changes
                    .note_rename(id, label.to_owned(), next);
                moved = true;
            }
        }
        moved
    }

    /// GeoElement.setLabel displaces an object that took a pending name.
    pub(crate) fn reclaim_output_label(&mut self, id: Id, label: &str) {
        if let Some(previous) = self
            .definition_owner(label)
            .filter(|&previous| previous != id)
        {
            let prefix = label.split('_').next().unwrap_or(label);
            let renamed = script::index_label(self, prefix);
            let old = self.label(previous).to_owned();
            // A reader can have the other spelling of a label.
            let other = brace_twin(&old).filter(|other| self.id(other).is_none());
            let scripts = self.object_scripts.remove(&old);
            if let Some(address) = crate::spreadsheet::Address::parse(&old) {
                self.spreadsheet_slots.remove(&address);
            }
            self.relabel_outputs(&[previous, id], &[&renamed, label]);
            let names: Vec<&str> = std::iter::once(&*old).chain(other.as_deref()).collect();
            self.rename_in_sources(previous, &names, &renamed);
            self.output_label_changes
                .note_rename(previous, old, renamed.clone());
            if let Some(scripts) = scripts {
                self.object_scripts.insert(renamed, scripts);
            }
        } else {
            self.relabel_outputs(&[id], &[label]);
        }
        self.output_label_changes.relabelled = true;
        self.last_update_requires_replay = true;
    }
}
