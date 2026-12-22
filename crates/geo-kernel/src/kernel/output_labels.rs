use super::{Construction, Def, Error, Id, Kind};
use crate::{algo::polygon, script};

/// A slot can exist without a public label, independently of its value.
pub(crate) enum LateLabel {
    Dormant,
    Default,
    Wanted(String),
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
    }

    pub(crate) fn mark_labelled_saved_slot(&mut self, id: Id) {
        self.labelled_saved_slots.insert(id);
    }

    /// An empty slot in the archive may be visible on load and get a name.
    pub fn is_labelled_saved_slot(&self, id: Id) -> bool {
        self.labelled_saved_slots.contains(&id)
    }

    /// Reads the public renames caused by newly visible slots.
    pub fn take_output_label_changes(&mut self) -> (bool, Vec<(String, String)>) {
        (
            std::mem::take(&mut self.output_labels_changed),
            std::mem::take(&mut self.output_label_renames),
        )
    }

    /// Empty XML slots reopen without a preferred name.
    pub fn restore_empty_output_labels(&mut self) -> bool {
        if self.output_labels.is_empty() {
            return false;
        }
        let slots: Vec<_> = self.output_labels.keys().copied().collect();
        for id in slots {
            self.set_output_label(id, LateLabel::Default);
            self.publish_output_label(id);
        }
        true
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
            self.output_label_renames.push((old, renamed.clone()));
            if let Some(scripts) = scripts {
                self.object_scripts.insert(renamed, scripts);
            }
        }
        self.relabel_outputs(&[id], &[label]);
        self.output_labels_changed = true;
        self.last_update_requires_replay = true;
    }
}
