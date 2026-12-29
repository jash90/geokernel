//! The labels of the selected objects in the order they were selected
//! (`SelectionManager.selectedGeos` is a list).

use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Labels {
    order: Vec<String>,
    members: HashSet<String>,
    // CopyPaste.handleCutCopy restores the old selection, including
    // objects that have just been removed. Only the next undo can
    // resolve their names. They must not select newly created objects.
    cut: Option<(u64, Vec<String>)>,
}

impl Labels {
    pub(crate) fn remember_cut(&mut self, version: u64, labels: Vec<String>) {
        self.cut = Some((version, labels));
    }

    pub(crate) fn take_cut(&mut self, version: u64) -> Option<Vec<String>> {
        let (before, labels) = self.cut.take()?;
        (version == before).then_some(labels)
    }

    /// Adds `label` at the end; one already there keeps its place.
    pub fn insert(&mut self, label: String) -> bool {
        self.cut = None;
        if self.members.contains(&label) {
            return false;
        }
        self.members.insert(label.clone());
        self.order.push(label);
        true
    }

    pub fn remove(&mut self, label: &str) -> bool {
        self.cut = None;
        if !self.members.remove(label) {
            return false;
        }
        self.order.retain(|l| l != label);
        true
    }

    pub fn contains(&self, label: &str) -> bool {
        self.members.contains(label)
    }

    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.order.iter()
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn clear(&mut self) {
        self.cut = None;
        self.order.clear();
        self.members.clear();
    }

    /// The label selected last.
    pub fn last(&self) -> Option<&String> {
        self.order.last()
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&String) -> bool) {
        let members = &mut self.members;
        self.order.retain(|label| {
            let kept = keep(label);
            if !kept {
                members.remove(label);
            }
            kept
        });
    }
}

impl Extend<String> for Labels {
    fn extend<I: IntoIterator<Item = String>>(&mut self, labels: I) {
        for label in labels {
            self.insert(label);
        }
    }
}

impl FromIterator<String> for Labels {
    fn from_iter<I: IntoIterator<Item = String>>(labels: I) -> Self {
        let mut set = Self::default();
        set.extend(labels);
        set
    }
}

impl<'a> IntoIterator for &'a Labels {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
