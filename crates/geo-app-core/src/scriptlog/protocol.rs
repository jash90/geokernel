//! What the journal keeps of the construction protocol: the breakpoints,
//! and the order of the elements where a replay would make another one.

use super::Labels;
use geo_kernel::{Construction, Id};
use std::collections::HashSet;
use std::fmt::Write;
use std::sync::Arc;

pub(super) const BREAKPOINT: &str = "$breakpoint";
pub(super) const ORDER: &str = "$protocolOrder";

/// Undo steps hold copies of this: the parts share their storage.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Protocol {
    /// Labels of the objects that are breakpoints.
    pub breakpoints: Labels,
    /// The labels that open the elements, in protocol order; `None` while a
    /// replay of the journal makes the elements in their order.
    order: Option<Arc<[Box<str>]>>,
}

impl Protocol {
    /// Whether the order is written down, so that changes must renew it.
    pub fn keeps_order(&self) -> bool {
        self.order.is_some()
    }

    /// Writes down the order the construction has now.
    pub fn keep_order(&mut self, c: &Construction) {
        self.order = Some(
            c.protocol_elements()
                .map(|id| Box::from(c.label(id)))
                .collect(),
        );
    }

    /// Renews the order if it is written down.
    pub fn follow(&mut self, c: &Construction) {
        if self.keeps_order() {
            self.keep_order(c);
        }
    }

    /// Takes the order of a file line.
    pub fn read_order(&mut self, c: &mut Construction, labels: &[&str]) {
        self.order = Some(labels.iter().map(|&label| Box::from(label)).collect());
        self.arrange(c);
    }

    /// Puts the elements of a replay into the order that was written down.
    /// Labels that are gone leave no trace in it.
    pub fn arrange(&self, c: &mut Construction) {
        if let Some(order) = &self.order {
            let ids: Vec<Id> = order.iter().filter_map(|label| c.id(label)).collect();
            c.arrange_protocol(&ids);
        }
    }

    /// Drops the places of the labels that new objects take: those come at
    /// the end, not where the last objects of the labels were.
    pub fn forget_places(&mut self, taken: &HashSet<&str>) {
        if let Some(order) = &mut self.order {
            if order.iter().any(|label| taken.contains(label.as_ref())) {
                let left = order.iter().filter(|label| !taken.contains(label.as_ref()));
                *order = left.cloned().collect();
            }
        }
    }

    /// With the object `from` named `to`.
    pub fn renamed(&self, from: &str, to: &str) -> Self {
        self.relabelled(|label| if label == from { to } else { label }.to_owned())
    }

    /// With every label replaced by its `name`.
    pub fn relabelled(&self, name: impl Fn(&str) -> String) -> Self {
        let mut breakpoints = Labels::default();
        for label in &self.breakpoints {
            breakpoints.insert(name(label));
        }
        let order = self
            .order
            .as_ref()
            .map(|order| order.iter().map(|label| Box::from(name(label))).collect());
        Self { breakpoints, order }
    }

    pub fn write(&self, out: &mut String) {
        // Writing to a `String` cannot fail.
        for label in &self.breakpoints {
            let _ = writeln!(out, "{BREAKPOINT}({label})");
        }
        if let Some(order) = &self.order {
            let _ = writeln!(out, "{ORDER}({})", order.join(", "));
        }
    }
}
