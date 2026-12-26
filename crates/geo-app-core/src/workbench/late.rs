//! What a document keeps by label, for outputs that get theirs late (see
//! `scriptlog/late.rs`).

use super::Workbench;
use crate::bound::Bound;
use crate::scriptlog::late::{same_outputs, waiting_slots};
use crate::scriptlog::{exec_definition, Entry, Log};
use geo_import::export::element_class;
use geo_kernel::expr::expression_names;
use geo_kernel::kernel::output_labels::OutputLabelChanges;
use geo_kernel::kernel::{Construction, Kind};
use geo_kernel::script::{reads_again, split_call, writes_again};
use geo_kernel::Id;
use std::collections::{BTreeMap, BTreeSet};

/// The kind of what the definition `line` makes, which reads no object.
fn constant_kind(line: &str) -> Option<Kind> {
    let mut empty = Construction::new();
    let id = exec_definition(&mut empty, line).ok()??;
    Some(empty.kind(id))
}

impl Workbench {
    /// Takes over the labels of updates that no edit of the journal follows:
    /// an animation frame, another construction step or another view.
    pub(super) fn settle_output_labels(&mut self) {
        let changes = self.log.settle_output_labels(&mut self.construction);
        self.follow_output_labels(&changes);
    }

    /// The lines of a replay or a text are at their end: an output that waits
    /// takes its label now if the window of the document defines it.
    pub(super) fn release_outputs(&mut self) {
        let changes = self.log.release_outputs(&mut self.construction);
        self.follow_output_labels(&changes);
        self.log.state_waiting_lines(&self.construction);
    }

    /// Whether `line`, with the new definition `new` of `target`, writes the one
    /// it has again, or only with other constants. The reference sets them in
    /// place, for a free object (`AlgebraProcessor.processReplace`) as for the
    /// arguments of a command (`AlgoElement.setFrom`).
    fn sets_constants(&self, target: Id, line: &str, new: &str) -> bool {
        let c = &self.construction;
        let label = c.label(target);
        let old = self.definition(label).unwrap_or_default();
        // The signs of a product and of a power do not count.
        // shortcut: `2 * -k` counts as `2 - k` as well, which keeps the commands
        let plain = |rhs: &str| {
            let rhs = rhs.replace('*', " ").replace('²', "^2").replace('³', "^3");
            format!("{label} = {rhs}")
        };
        let again = writes_again(c, &plain(old), &plain(new)) || reads_again(c, old, new);
        if old == new || again {
            return true;
        }
        // The variables of a function are no objects.
        let head = line.split([':', '=']).next().unwrap_or_default();
        let heads = [self.function_head(label).unwrap_or_default(), head];
        let own: Vec<_> = heads.into_iter().flat_map(expression_names).collect();
        let is_command = |name: &str| match name {
            // What they make is free.
            "Function" | "Slider" => false,
            // An operation in a function.
            "If" => !head.contains('('),
            _ => name == "random" || name.starts_with(char::is_uppercase),
        };
        let constant = |text: &str| {
            let reads = |name: &str| is_command(name) || c.resolve_label(name).is_some();
            let mut names = expression_names(text).into_iter();
            !names.any(|name| !own.contains(&name) && reads(name))
        };
        if constant(old) && constant(new) {
            let compatible = |a: Kind, b: Kind| {
                a.is_number() && b.is_number() || element_class(a) == element_class(b)
            };
            return constant_kind(line).is_none_or(|kind| compatible(kind, c.kind(target)));
        }
        let (Some((command, before)), Some((name, after))) = (split_call(old), split_call(new))
        else {
            return false;
        };
        // An angle is another input than a number.
        let class = |text: &str| constant_kind(&format!("A = {text}")).map(element_class);
        let same = |a: &str, b: &str| constant(a) && constant(b) && class(a) == class(b);
        let mut pairs = before.iter().zip(&after);
        command == name
            && name.chars().all(char::is_alphanumeric)
            && before.len() == after.len()
            && Bound::new(new).is_empty()
            && pairs.all(|(a, b)| a == b || same(a, b) || reads_again(c, a, b))
    }

    /// The commands that are not listed and that the new definition `line` of
    /// `target` loses. `Construction.replace` of the reference builds the
    /// construction again from a text without them. It does not when nothing
    /// reads `target`, nor when only constants change.
    pub(super) fn lost_commands(&self, target: Id, line: &str) -> BTreeSet<String> {
        let c = &self.construction;
        let mut unseen = self.log.unseen_labels(c);
        if unseen.is_empty() || c.direct_dependents(target).next().is_none() {
            return BTreeSet::new();
        }
        let new = Entry {
            labels: Vec::new(),
            line: line.to_owned(),
        };
        let new = new.rhs();
        if self.sets_constants(target, line, new) {
            return BTreeSet::new();
        }
        // What the line reads is listed from now on.
        let read = expression_names(new);
        unseen.retain(|label| !read.contains(&label.as_str()));
        unseen
    }

    /// Takes away the commands `labels` of `lost_commands` after the kernel put
    /// the new definition in place, which can have defined their lines.
    pub(super) fn lose_commands(&mut self, labels: &BTreeSet<String>) {
        if labels.is_empty() {
            return;
        }
        self.settle_output_labels();
        let mut log = self.log.clone();
        let made = labels.iter().filter_map(|label| log.define_entry(label));
        let labels = made.flat_map(|(_, made)| made.iter().cloned()).collect();
        log.record_random_values(&self.construction);
        log.drop_labels(&labels);
        let (gesture, notice) = (self.gesture.take(), self.notice.take());
        // On an error the document stays as it is, with the commands.
        let _ = self.restore(log);
        (self.gesture, self.notice) = (gesture, notice);
    }

    /// Refuses the replay `c` of a new definition when an output would take its
    /// label at the end of the lines and `log`, its journal, could not be
    /// replayed with it: a line before that reads the name as an empty cell,
    /// which has no line of its own.
    pub(super) fn check_released_labels(&self, c: &Construction, log: &Log) -> Result<(), String> {
        // A replay fails with an output that is defined between the lines.
        let defined = |id| c.value(id).is_defined();
        if !c.holds_outputs() || !c.unlabelled_outputs().any(defined) {
            return Ok(());
        }
        let (mut made, mut log) = self.replay(log)?;
        self.carry_view(&mut made);
        log.release_outputs(&mut made);
        if log.line_labels.is_empty() {
            return Ok(());
        }
        self.replay(&log).map(|_| ())
    }

    /// Refuses the rename `pairs` when `log`, the journal after it, would give
    /// an output of a renamed object's command another label than it has or
    /// waits for now: the line lists the labels that are there, and what a
    /// point waits for follows from them.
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
