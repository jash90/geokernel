use super::{Construction, Def, Error, Id, Kind};
use crate::algo::conic_parts::ConicPartDef;
use crate::algo::polygon::{self, PolygonDef};
use crate::bound::Bound;
use crate::script;
use std::collections::{BTreeMap, BTreeSet};

/// A slot can exist without a public label, independently of its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LateLabel {
    Dormant,
    Default,
    Wanted(String),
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
}

impl OutputLabelChanges {
    pub(crate) fn discard_since(&mut self, len: usize) {
        self.published.retain(|id| id.0 < len);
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

    pub(crate) fn publish_output_label(&mut self, id: Id) {
        let Some(pending) = self.output_labels.get(&id) else {
            return;
        };
        if matches!(pending, LateLabel::Dormant) || !script::is_finite(&self.value(id)) {
            return;
        }
        if self.is_named_by_a_text(id, pending) {
            self.set_output_label(id, LateLabel::Dormant);
            return;
        }
        let label = match self.output_labels.remove(&id).expect("pending label") {
            LateLabel::Wanted(label) => label,
            LateLabel::Default if self.kind(id) == Kind::Point => {
                polygon::default_point_label(self)
            }
            LateLabel::Default => {
                polygon::default_line_label(self, &Default::default()).expect("free line label")
            }
            LateLabel::Dormant => unreachable!(),
        };
        self.reclaim_output_label(id, &label);
        self.mark_labelled_saved_slot(id);
        self.output_label_changes.published.push(id);
    }

    /// Whether the line `id` would take the only label of its undefined
    /// command while a formula with that label left a text in a cell (`=t`).
    /// The next rebuild would write the new name of the first line there.
    fn is_named_by_a_text(&self, id: Id, pending: &LateLabel) -> bool {
        let (LateLabel::Wanted(label), Some(owner)) = (pending, self.output_owner(id)) else {
            return false;
        };
        let directrix = matches!(self.def(id), Def::ConicPart(ConicPartDef::Directrix { .. }));
        let line = self.kind(id) == Kind::Line && !directrix;
        let formula = |(&cell, input): (&Id, &String)| {
            input.starts_with('=')
                && Bound::new(input).free_tokens().any(|name| name == label)
                && self.is_independent_text(cell)
        };
        line && self.id(label) == Some(owner) && self.cell_inputs.iter().any(formula)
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
            self.set_output_label(id, LateLabel::Default);
            if script::is_finite(&self.value(id)) {
                visible.insert(id);
            }
        }
        if !visible.is_empty() {
            for (label, id) in self.reopened_labels(&visible) {
                self.set_output_label(id, LateLabel::Wanted(label));
                self.publish_output_label(id);
            }
        }
        true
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
            let scripts = self.object_scripts.remove(&old);
            if let Some(address) = crate::spreadsheet::Address::parse(&old) {
                self.spreadsheet_slots.remove(&address);
            }
            self.relabel_outputs(&[previous], &[&renamed]);
            self.rename_in_sources(previous, &old, &renamed);
            self.output_label_changes
                .note_rename(previous, old, renamed.clone());
            if let Some(scripts) = scripts {
                self.object_scripts.insert(renamed, scripts);
            }
        }
        self.relabel_outputs(&[id], &[label]);
        self.output_label_changes.relabelled = true;
        self.last_update_requires_replay = true;
    }
}
