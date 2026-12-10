//! Which graphics views the objects are in, by label.

use super::Log;
use crate::views::ViewId;
use geo_kernel::{Construction, Id};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The directive that puts an object into views.
pub(super) const OBJECT_VIEWS: &str = "$objectViews";

/// The views of the objects that are not in the first view only, as bits.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Members(Arc<BTreeMap<String, u8>>);

const FIRST: u8 = 1;
const ALL: u8 = 3;

impl Members {
    pub(crate) fn get(&self, label: &str) -> u8 {
        self.0.get(label).copied().unwrap_or(FIRST)
    }

    /// Returns whether it changed.
    pub(crate) fn set(&mut self, label: &str, views: u8) -> bool {
        let views = views & ALL;
        if self.get(label) == views {
            return false;
        }
        let members = Arc::make_mut(&mut self.0);
        if views == FIRST {
            members.remove(label);
        } else {
            members.insert(label.to_owned(), views);
        }
        true
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, u8)> {
        self.0.iter().map(|(label, &views)| (label.as_str(), views))
    }

    pub(super) fn renamed(&self, name: impl Fn(&str) -> String) -> Self {
        if self.0.is_empty() {
            return self.clone();
        }
        Self(Arc::new(
            self.iter()
                .map(|(label, views)| (name(label), views))
                .collect(),
        ))
    }

    pub(crate) fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        if self.0.keys().any(|label| !keep(label)) {
            Arc::make_mut(&mut self.0).retain(|label, _| keep(label));
        }
    }
}

impl Log {
    /// Whether the object belongs to `view`, shown or not
    /// (`isVisibleInView`).
    pub(crate) fn in_view(&self, c: &Construction, id: Id, view: ViewId) -> bool {
        if self.views.0.is_empty() {
            return view == ViewId::First;
        }
        self.views.get(c.label(id)) & view.bit() != 0
    }

    /// Puts the object into a view or takes it out; whether that changed it.
    /// An object with no list of views yet (`fresh`) starts from none.
    pub(crate) fn set_in_view(
        &mut self,
        label: &str,
        view: ViewId,
        member: bool,
        fresh: bool,
    ) -> bool {
        let now = if fresh { 0 } else { self.views.get(label) };
        let next = if member {
            now | view.bit()
        } else {
            now & !view.bit()
        };
        (fresh || now != next) && self.views.set(label, next)
    }

    pub(super) fn write_views(&self, out: &mut String) {
        use std::fmt::Write;
        for (label, views) in self.views.iter() {
            let _ = writeln!(out, "{OBJECT_VIEWS}({label}, {views})");
        }
    }
}

/// The argument of the directive.
pub(super) fn read_views(text: &str) -> Option<u8> {
    text.parse().ok().filter(|&views: &u8| views <= ALL)
}
