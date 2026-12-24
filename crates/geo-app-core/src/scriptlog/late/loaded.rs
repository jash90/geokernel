//! Labels that outputs got while a text was read.

use super::*;

/// Which of the labels that came late the lines of a text take.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::scriptlog) enum Written {
    All,
    /// Only the new names of the objects that made room for one.
    Displaced,
    Nothing,
}

/// The labels that outputs got while a text was read. The lines take them
/// together at the end, or when an object has to make room for one, and one
/// replay checks all of them ([`Self::checked`]).
pub(in crate::scriptlog) struct LoadedLabels {
    written: Written,
    /// The outputs with labels that the lines do not have yet.
    pending: Vec<Id>,
    published: bool,
    displaced: bool,
}

impl LoadedLabels {
    pub(in crate::scriptlog) fn new(written: Written) -> Self {
        LoadedLabels {
            written,
            pending: Vec::new(),
            published: false,
            displaced: false,
        }
    }

    /// `born` writes the lines of the outputs that the same update made.
    pub(in crate::scriptlog) fn settle_with(
        &mut self,
        log: &mut Log,
        c: &mut Construction,
        born: &dyn Fn(&mut Log, &Construction),
    ) -> OutputLabelChanges {
        let changes = self.settle(log, c);
        born(log, c);
        changes
    }

    pub(in crate::scriptlog) fn settle(
        &mut self,
        log: &mut Log,
        c: &mut Construction,
    ) -> OutputLabelChanges {
        let changes = c.take_output_label_changes();
        if changes.published.is_empty() && changes.renames.is_empty() {
            return changes;
        }
        self.published |= !changes.published.is_empty();
        log.note_published(c, &changes);
        if self.written == Written::Nothing {
            log.line_labels.note(c, &changes);
        }
        self.pending.extend(&changes.published);
        if changes.renames.is_empty() {
            return changes;
        }
        self.displaced = true;
        // No line has the label that an unwritten output gives up.
        let pending: BTreeSet<Id> = self.pending.iter().copied().collect();
        let mut written = OutputLabelChanges::default();
        let mut unwritten = Vec::new();
        for (rename, id) in changes.renames.iter().zip(&changes.displaced) {
            if self.written == Written::Nothing || pending.contains(id) {
                unwritten.push(rename.clone());
            } else {
                written.renames.push(rename.clone());
                written.displaced.push(*id);
            }
        }
        *log = log.renamed_beside_lines(c, &unwritten);
        if !written.displaced.is_empty() {
            written.published = std::mem::take(&mut self.pending);
            self.write(log, c, &written);
        }
        changes
    }

    /// A line was recorded with the labels of the objects from `before` on.
    pub(in crate::scriptlog) fn recorded(
        &mut self,
        log: &mut Log,
        c: &mut Construction,
        before: usize,
    ) {
        if !self.settle(log, c).published.is_empty() {
            self.pending.retain(|id| id.index() < before);
        }
    }

    pub(in crate::scriptlog) fn finish(&mut self, log: &mut Log, c: &mut Construction) {
        self.settle(log, c);
        let changes = OutputLabelChanges {
            published: std::mem::take(&mut self.pending),
            ..Default::default()
        };
        self.write(log, c, &changes);
    }

    fn write(&self, log: &mut Log, c: &Construction, changes: &OutputLabelChanges) {
        if self.written == Written::Nothing {
            return;
        }
        if let Some(displaced) = log.displacing(c, changes) {
            *log = match self.written {
                Written::All => displaced.publishing(c, changes),
                _ => displaced,
            };
        }
    }

    /// Whether an output of the text got its label in the reading and its
    /// line leaves it out.
    pub(in crate::scriptlog) fn leaves_slots(&self) -> bool {
        self.published && self.written != Written::All
    }

    /// The journal, if a replay of it makes the same document. Otherwise the
    /// text has to be read again with fewer labels in the lines.
    pub(in crate::scriptlog) fn checked(&self, log: Log, c: &Construction) -> Result<Log, Written> {
        if self.written == Written::Nothing || !(self.published || self.displaced) {
            return Ok(log);
        }
        log.replaying(c)
            .ok_or(if self.displaced && self.written == Written::All {
                Written::Displaced
            } else {
                Written::Nothing
            })
    }
}
