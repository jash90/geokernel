//! What a document keeps by label, for outputs that get theirs late (see
//! `scriptlog/late.rs`).

use super::Workbench;
use crate::scriptlog::late::{same_outputs, waiting_slots};
use crate::scriptlog::Log;
use geo_kernel::kernel::output_labels::OutputLabelChanges;
use geo_kernel::Id;
use std::collections::{BTreeMap, BTreeSet};

impl Workbench {
    /// Takes over the labels of updates that no edit of the journal follows:
    /// an animation frame, another construction step or another view.
    pub(super) fn settle_output_labels(&mut self) {
        let changes = self.log.settle_output_labels(&mut self.construction);
        self.follow_output_labels(&changes);
    }

    /// Refuses the rename `pairs` when `log`, the journal after it, would give
    /// an output of a renamed object's command another label than it has or
    /// waits for now: the line lists the labels that are there, and the others
    /// follow from them.
    pub(super) fn check_awaited_labels(
        &self,
        log: &Log,
        pairs: &[(String, String)],
    ) -> Result<(), String> {
        let c = &self.construction;
        let line_labels = &self.log.line_labels;
        if let Some((label, _)) = pairs.iter().find(|(from, _)| line_labels.contains(from)) {
            return Err(format!("the line of `{label}` does not have that label"));
        }
        // A list of the labels leaves out the ones that are in no line.
        let late = |slots: &Vec<Id>| slots.iter().any(|&id| line_labels.contains(c.label(id)));
        let group = |label: &str| {
            let id = c.id(label)?;
            waiting_slots(c, id).or_else(|| c.output_slots(id).filter(late))
        };
        let groups: BTreeSet<Id> = pairs
            .iter()
            .filter_map(|(label, _)| group(label)?.first().copied())
            .collect();
        if groups.is_empty() {
            return Ok(());
        }
        let name = |label: &str| {
            let pair = pairs.iter().find(|(from, _)| from == label);
            pair.map_or(label, |(_, to)| to).to_owned()
        };
        let (made, _) = self.replay(log)?;
        if groups.iter().all(|&id| same_outputs(c, &made, id, &name)) {
            return Ok(());
        }
        let label = c.label(*groups.first().expect("a group")).to_owned();
        Err(format!(
            "the outputs beside `{label}` that are not in its line would get other labels"
        ))
    }

    pub(super) fn follow_output_labels(&mut self, changes: &OutputLabelChanges) {
        if !changes.renames.is_empty() {
            let mut styles = self.file_object_styles.clone();
            self.rename_presentation(&changes.renames, &mut styles);
            self.file_object_styles = styles;
        }
        if !changes.published.is_empty() {
            self.present_beside_siblings(&changes.published);
        }
        if changes.relabelled {
            self.objects_changed();
            // The rows of the command have another output.
            self.rows_at = None;
        }
    }

    /// The constructor of `GeoElement` puts an output into the view that was
    /// active when its command ran, not when it got its label: that is where
    /// the outputs with a label are.
    fn present_beside_siblings(&mut self, published: &[Id]) {
        let new: BTreeSet<Id> = published.iter().copied().collect();
        let mut siblings = BTreeMap::new();
        let mut alone = Vec::new();
        for &id in published {
            let c = &self.construction;
            let owner = c.output_owner(id).unwrap_or(id);
            let sibling = *siblings.entry(owner).or_insert_with(|| {
                let shown = |slot: &Id| !new.contains(slot) && !c.label(*slot).starts_with('\0');
                c.output_slots(id)?.into_iter().find(shown)
            });
            let Some(sibling) = sibling else {
                alone.push(id);
                continue;
            };
            let (from, to) = (
                self.construction.label(sibling),
                self.construction.label(id),
            );
            self.log.views.set(to, self.log.views.get(from));
            if self.fresh_in_first_view.contains(from) {
                self.fresh_in_first_view.insert(to.to_owned());
            } else {
                self.fresh_in_first_view.remove(to);
            }
        }
        self.put_in_active_view(&alone);
        self.style_as_new(published.to_vec());
    }

    /// The outputs that an undo step names are objects of the file it reads:
    /// they are made anew in the active view.
    pub(super) fn present_restored_outputs(&mut self, published: Vec<Id>) {
        if !published.is_empty() {
            self.put_in_active_view(&published);
            self.style_as_new(published);
        }
    }
}
