//! One use of the show/hide tool, as the reference runs it: the hidden
//! objects are shown and selected while the tool is active, a click selects
//! or deselects an object, and the selected objects are hidden when the
//! tool is left, as one undo step when a click changed something.

// Translated from GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use std::collections::BTreeSet;

use geo_kernel::kernel::{Def, Id, Kind};

use super::{UndoState, Workbench};
use crate::scriptlog::is_internal_label;

/// The state of the tool while it is active.
pub(super) struct ShowHideUse {
    /// The hidden objects the tool shows while it is active.
    shown: BTreeSet<String>,
    /// The selection of the tool: the objects hidden when it is left.
    marked: BTreeSet<String>,
    /// The document when the tool was chosen; taken when another step goes
    /// on the stack first, so that the tool's step comes after it.
    before: Option<UndoState>,
    /// Whether choosing the tool changed the selected objects.
    entry_changed: bool,
    /// Whether a click changed the selection (`toggleModeChangedKernel`).
    clicked: bool,
}

impl Workbench {
    /// `isEuclidianToggleable`: an object the user can show or hide, which
    /// has no condition to show and is no dependent boolean.
    fn toggleable(&self, id: Id) -> bool {
        let c = &self.construction;
        let label = c.label(id);
        id.index() < c.len()
            && !is_internal_label(label)
            && c.tool_condition(id).is_none()
            && self.log.condition(label).is_none()
            && (c.kind(id) != Kind::Boolean || c.def(id).is_free())
    }

    /// The tool is chosen (`initNewMode`): the selected objects change
    /// their visibility, then every hidden object is shown and selected,
    /// but for the independent numbers and booleans, which would become
    /// sliders and checkboxes.
    pub(crate) fn begin_show_hide(&mut self, selected: &[Id]) {
        self.end_show_hide();
        let before = Some(self.state(self.copy(&self.log)));
        let mut entry_changed = false;
        for &id in selected {
            if self.toggleable(id) {
                let label = self.construction.label(id).to_owned();
                if !self.log.hidden.remove(&label) {
                    self.log.hidden.insert(label);
                }
                entry_changed = true;
            }
        }
        let c = &self.construction;
        let shown: BTreeSet<String> = self
            .log
            .hidden
            .iter()
            .filter(|label| {
                c.id(label).is_some_and(|id| {
                    self.toggleable(id) && !matches!(c.def(id), Def::Number(_) | Def::Boolean(_))
                })
            })
            .cloned()
            .collect();
        self.show_hide = Some(ShowHideUse {
            marked: shown.clone(),
            shown,
            before,
            entry_changed,
            clicked: false,
        });
        self.version += 1;
    }

    /// A click on an object (`showHideObject`, `toggleSelectedGeo`).
    pub(crate) fn show_hide_click(&mut self, id: Id) {
        let label = self.construction.label(id).to_owned();
        if let Some(open) = &mut self.show_hide {
            if !open.marked.remove(&label) {
                open.marked.insert(label);
            }
            open.clicked = true;
            self.version += 1;
        }
    }

    /// The tool is left (`endOfMode`): the selected objects are hidden,
    /// and the use is one undo step when it changed something.
    pub(crate) fn end_show_hide(&mut self) {
        let Some(open) = self.show_hide.take() else {
            return;
        };
        let before = match open.before {
            Some(before) => (open.clicked || open.entry_changed).then_some(before),
            // a step went on the stack since: the tool's step starts there
            None => open.clicked.then(|| self.state(self.copy(&self.log))),
        };
        for label in &open.shown {
            self.log.hidden.remove(label);
        }
        for label in open.marked {
            self.log.hidden.insert(label);
        }
        if let Some(before) = before {
            self.undo.clear_redo();
            self.undo.record(before);
        }
        self.version += 1;
    }

    /// Another undo step is recorded while the tool is active: what
    /// choosing the tool changed goes on the stack before it, and the clicks
    /// are a step of their own when the tool is left.
    pub(super) fn show_hide_before_step(&mut self) {
        let Some(open) = &mut self.show_hide else {
            return;
        };
        let entry_changed = open.entry_changed;
        if let Some(before) = open.before.take() {
            if entry_changed {
                self.undo.record(before);
            }
        }
    }

    /// Whether undo has a step of the tool to take back.
    pub(super) fn show_hide_pending(&self) -> bool {
        self.show_hide
            .as_ref()
            .is_some_and(|open| open.clicked || (open.entry_changed && open.before.is_some()))
    }

    /// The object `label` that the tool shows is hidden by another way (the
    /// algebra view, a shortcut): the tool no longer shows or selects it,
    /// and the document has it hidden already.
    pub(super) fn hide_shown(&mut self, label: &str) -> bool {
        let Some(open) = &mut self.show_hide else {
            return false;
        };
        if !open.shown.remove(label) {
            return false;
        }
        open.marked.remove(label);
        self.version += 1;
        true
    }

    /// Whether the show/hide tool is active.
    pub fn show_hide_active(&self) -> bool {
        self.show_hide.is_some()
    }

    /// Whether the show/hide tool shows the hidden object `label`.
    pub(super) fn shown_by_show_hide(&self, label: &str) -> bool {
        self.show_hide
            .as_ref()
            .is_some_and(|open| open.shown.contains(label))
    }

    /// The objects the show/hide tool hides when it is left, which it draws
    /// selected.
    pub fn marked_to_hide(&self) -> impl Iterator<Item = Id> + '_ {
        let c = &self.construction;
        self.show_hide
            .iter()
            .flat_map(|open| open.marked.iter())
            .filter_map(|label| c.id(label))
    }
}
