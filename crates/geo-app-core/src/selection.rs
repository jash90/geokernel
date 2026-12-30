// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/main/SelectionManager.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java (compareLabels)
//   source/shared/common/src/main/java/org/geogebra/common/main/App.java (handleSpaceKey, deleteSelectedObjects)
//   source/shared/common/src/main/java/org/geogebra/common/util/CopyPaste.java (handleCutCopy)
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/util/CopyPasteD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/menubar/EditMenuD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The commands of the Edit menu: selecting objects by what they are, and
//! copying, showing and deleting the selected ones.
//!
//! The selection is `App::property_selection` with the object selected last
//! in `Workbench::selected`.

use crate::app::App;
use crate::tools::Tool;
use geo_kernel::{Id, Kind};
use std::cmp::Ordering;
use std::collections::BTreeSet;

/// The order of labels in `Construction.geoSetLabelOrder`
/// (`GeoElement.compareLabels`): `A2` before `A10`.
pub fn compare_labels(a: &str, b: &str) -> Ordering {
    let utf16 = |a: &str, b: &str| a.encode_utf16().cmp(b.encode_utf16());
    let prefix = |label: &str| {
        let digits = label.chars().rev().take_while(char::is_ascii_digit).count();
        let first = label.chars().next().map_or(0, char::len_utf8);
        label.len().saturating_sub(digits).max(first)
    };
    let (end_a, end_b) = (prefix(a), prefix(b));
    utf16(&a[..end_a], &b[..end_b])
        .then((a.len() - end_a).cmp(&(b.len() - end_b)))
        .then_with(|| utf16(a, b))
}

/// The layer the selected objects are in (`SelectionManager.getSelectedLayer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectedLayer {
    NothingSelected,
    Mixed,
    Layer(u8),
}

impl App {
    /// The selected objects, the one selected last at the end.
    pub fn selected_ids(&self) -> Vec<Id> {
        let c = self.wb.construction();
        let last = self.wb.selected.filter(|id| id.index() < c.len());
        let mut ids: Vec<Id> = self
            .property_selection
            .iter()
            .filter_map(|label| c.id(label))
            .filter(|&id| id.index() < c.len() && Some(id) != last)
            .collect();
        // what the show/hide tool selected is the window's selection
        // (`addSelectedGeo`): Delete and the properties take it
        for id in self.wb.marked_to_hide() {
            if !ids.contains(&id) && Some(id) != last {
                ids.push(id);
            }
        }
        ids.extend(last);
        ids
    }

    /// The selected objects in the order of the construction, the order in
    /// which commands on several objects take them.
    pub fn selected_ids_in_order(&self) -> Vec<Id> {
        let mut ids = self.selected_ids();
        ids.sort_unstable();
        ids
    }

    pub fn has_selection(&self) -> bool {
        self.wb.selected.is_some()
            || !self.property_selection.is_empty()
            || self.wb.marked_to_hide().next().is_some()
    }

    /// The objects the active tool has picked so far. They are drawn as
    /// selected ones, but no command takes them for the selection.
    fn picked_ids(&self) -> impl Iterator<Item = Id> + '_ {
        let c = self.wb.construction();
        self.tool
            .highlighted_picks()
            .filter_map(|pick| c.id(pick.label()))
            .filter(|id| id.index() < c.len())
    }

    /// Leaves nothing but picks of the active tool selected, once it picked an
    /// object: what is lit is then what the tool holds. In the reference this
    /// pick ends the light of the objects just created (`processMode`:
    /// `clearJustCreatedGeos`), and what was selected before went when the
    /// tool was chosen (`setMode`: `clearSelectedGeos`).
    pub(crate) fn deselect_all_but_picks(&mut self) {
        let picked: BTreeSet<Id> = self.picked_ids().collect();
        let c = self.wb.construction();
        self.property_selection
            .retain(|label| c.id(label).is_some_and(|id| picked.contains(&id)));
        self.wb.selected = self.wb.selected.filter(|id| picked.contains(id));
    }

    /// Whether the row of `id` in the Algebra view is drawn as a selected one
    /// (`AlgebraTreeCellRenderer`: `doHighlighting`).
    pub fn is_highlighted(&self, id: Id) -> bool {
        self.wb.selected == Some(id)
            || self
                .property_selection
                .contains(self.wb.construction().label(id))
            || self.picked_ids().any(|picked| picked == id)
    }

    /// Fills `ids` with the selected objects but the one selected last and
    /// with the picks of the active tool, in the order of their ids: what a
    /// frame highlights.
    pub fn fill_selection(&self, ids: &mut Vec<Id>) {
        let c = self.wb.construction();
        ids.clear();
        let others = self
            .property_selection
            .iter()
            .filter_map(|label| c.id(label));
        ids.extend(others.filter(|&id| id.index() < c.len() && Some(id) != self.wb.selected));
        // what the show/hide tool hides when it is left
        ids.extend(self.wb.marked_to_hide());
        ids.extend(self.picked_ids().filter(|&id| Some(id) != self.wb.selected));
        ids.sort_unstable();
        ids.dedup();
    }

    /// The labels of the selected objects, the one selected last at the end.
    pub fn selected_labels(&self) -> Vec<String> {
        let c = self.wb.construction();
        let label = |id| c.label(id).to_owned();
        self.selected_ids().into_iter().map(label).collect()
    }

    /// Selects `ids`, the last one last.
    pub fn select_objects(&mut self, ids: &[Id]) {
        let c = self.wb.construction();
        self.property_selection = ids.iter().map(|&id| c.label(id).to_owned()).collect();
        self.wb.selected = ids.last().copied();
    }

    /// Every object in the order of the labels.
    fn objects_by_label(&self) -> Vec<Id> {
        let c = self.wb.construction();
        let mut ids: Vec<Id> = self.wb.object_ids().collect();
        ids.sort_by(|&a, &b| compare_labels(c.label(a), c.label(b)));
        ids
    }

    /// Selects every object that may be selected, or those of one layer
    /// (`SelectionManager.selectAll`).
    pub fn select_all(&mut self, layer: Option<u8>) {
        let c = self.wb.construction();
        let chosen: Vec<Id> = self
            .objects_by_label()
            .into_iter()
            .filter(|&id| layer.is_none_or(|layer| c.drawing_style(id).layer == layer))
            .filter(|&id| self.wb.selection_allowed(id))
            .collect();
        self.select_objects(&chosen);
    }

    pub fn selected_layer(&self) -> SelectedLayer {
        let c = self.wb.construction();
        let mut layers = self
            .selected_ids()
            .into_iter()
            .map(|id| c.drawing_style(id).layer);
        let Some(first) = layers.next() else {
            return SelectedLayer::NothingSelected;
        };
        if layers.all(|layer| layer == first) {
            SelectedLayer::Layer(first)
        } else {
            SelectedLayer::Mixed
        }
    }

    /// Selects the layer of the selected objects when they share one.
    pub fn select_current_layer(&mut self) {
        if let SelectedLayer::Layer(layer) = self.selected_layer() {
            self.select_all(Some(layer));
        }
    }

    /// Selects what was not selected (`SelectionManager.invertSelection`).
    pub fn invert_selection(&mut self) {
        let selected: BTreeSet<Id> = self.selected_ids().into_iter().collect();
        let mut others = self.objects_by_label();
        others.retain(|id| !selected.contains(id));
        self.select_objects(&others);
    }

    /// Also selects what the selected objects depend on
    /// (`SelectionManager.selectAllPredecessors`).
    pub fn select_ancestors(&mut self) {
        let ids = self.selected_ids();
        let all = self.wb.with_ancestors(&ids);
        self.extend_selection(ids, all);
    }

    /// Also selects what depends on the selected objects
    /// (`SelectionManager.selectAllDescendants`).
    pub fn select_descendants(&mut self) {
        let ids = self.selected_ids();
        let all = self.wb.with_descendants(&ids);
        self.extend_selection(ids, all);
    }

    fn extend_selection(&mut self, mut ids: Vec<Id>, all: BTreeSet<Id>) {
        let known: BTreeSet<Id> = ids.iter().copied().collect();
        ids.extend(all.difference(&known));
        self.select_objects(&ids);
    }

    /// Selects the next object, or the previous one, in the order of the
    /// Algebra view (`SelectionManager.selectNextGeo`). Past the end nothing
    /// is selected.
    pub fn select_next(&mut self, back: bool) -> bool {
        let c = self.wb.construction();
        let algebra = self.shows_panel(crate::dock::ALGEBRA);
        let full: Vec<Id> = if algebra {
            self.wb.object_ids().collect()
        } else {
            self.tab_order().unwrap_or_else(|| self.objects_by_label())
        };
        let selectable =
            |id: &Id| self.wb.selection_allowed(*id) && (algebra || self.wb.is_seen(*id));
        let mut order: Vec<Id> = full.iter().copied().filter(selectable).collect();
        let selected = self.selected_ids();
        let Some(&last) = selected.last() else {
            let start = if back { order.last() } else { order.first() };
            let start = start.copied();
            self.select_only(start);
            return start.is_some();
        };
        if order.is_empty() {
            return false;
        }
        let single = selected.len() == 1 && !selectable(&last);
        let mut full = full;
        if back {
            order.reverse();
            full.reverse();
        }
        let after = |list: &[Id]| list.iter().position(|&id| id == last).map(|at| at + 1);
        // An object outside the order continues from its own place.
        let next = match after(&order) {
            Some(at) => order.get(at).copied(),
            None => {
                let from = single.then(|| after(&full)).flatten();
                let found = from.and_then(|at| full[at..].iter().copied().find(selectable));
                found.or_else(|| if back { None } else { order.first().copied() })
            }
        };
        debug_assert!(next.is_none_or(|id| id.index() < c.len()));
        self.select_only(next);
        next.is_some()
    }

    /// The objects of the list `tabOrder`, which orders the traversal while
    /// the Algebra view is closed.
    fn tab_order(&self) -> Option<Vec<Id>> {
        let c = self.wb.construction();
        let list = c.id("tabOrder")?;
        if c.kind(list) != Kind::List {
            return None;
        }
        let items = self.wb.definition("tabOrder")?;
        let items = items.trim().strip_prefix('{')?.strip_suffix('}')?;
        Some(
            items
                .split(',')
                .filter_map(|label| c.id(label.trim()))
                .filter(|id| id.index() < c.len())
                .collect(),
        )
    }

    /// Shows or hides the selected objects (`showHideSelection`).
    pub fn toggle_selection_visible(&mut self) {
        let labels = self.selected_labels();
        self.wb.toggle_all_visible(&labels);
    }

    /// Shows or hides the labels of the selected objects
    /// (`showHideSelectionLabels`).
    pub fn toggle_selection_labels(&mut self) {
        let labels = self.selected_labels();
        self.wb.toggle_all_labels(&labels);
    }

    /// Deletes the selected objects as one undo step.
    pub fn delete_selection(&mut self) -> bool {
        self.delete_selected(false)
    }

    fn delete_selected(&mut self, cut: bool) -> bool {
        let labels = self.selected_labels();
        if labels.is_empty() {
            // a selected axis stays, but not its selection
            self.wb.selected = None;
            return false;
        }
        if !self.wb.delete_objects(&labels, cut) {
            return false;
        }
        let last = labels
            .last()
            .and_then(|label| self.wb.construction().id(label));
        self.prune_property_selection();
        if cut {
            self.property_selection
                .remember_cut(self.wb.version(), labels);
        }
        self.wb.selected = last;
        self.cancel_cas_edit();
        self.reload_spreadsheet_selection();
        true
    }

    /// Copies the selected objects (`CopyPasteD.copyToXML`). An empty
    /// selection keeps what the clipboard holds.
    pub fn copy_selection(&mut self) -> bool {
        self.copy_for_edit(false)
    }

    fn copy_for_edit(&mut self, cut: bool) -> bool {
        // The objects of an unfinished tool use are no objects of the document.
        self.reset_tool();
        let c = self.wb.construction();
        // CopyPasteD.copyToXML writes the XML in construction order, but
        // beforeSavingToXML lists the labels in the order of the selection
        // and CopyPaste.handleLabels renames the pasted objects in that
        // order. When k and k_{1} are both selected, the first one gets
        // the first available index even if it was constructed last. The
        // copy itself is taken in construction order; only the order in
        // which a paste reserves the names follows the selection.
        let selected = self.selected_ids();
        let mut ordered = selected.clone();
        ordered.sort_unstable();
        let label = |id: &Id| c.label(*id).to_owned();
        let labels: Vec<String> = ordered.iter().map(label).collect();
        match self.wb.copy_objects(&labels) {
            Ok(Some(mut copied)) => {
                if ordered != selected {
                    let reserved: Vec<String> = selected.iter().map(label).collect();
                    copied.reserve_in_selection_order(&reserved);
                }
                self.clipboard = Some(copied);
                self.move_tool();
                true
            }
            Ok(None)
                if !selected.is_empty()
                    && selected
                        .iter()
                        .all(|&id| self.wb.clipboard_skips_slider(id)) =>
            {
                // CopyPasteD clears its previous XML before filtering out
                // locked sliders. A cut still runs deleteSelectedObjects.
                self.clipboard = None;
                cut
            }
            Ok(None) => false,
            Err(error) => {
                self.tool_error = Some(error);
                false
            }
        }
    }

    /// Copies the selected objects and deletes them with the inputs of their
    /// commands (`CopyPaste.handleCutCopy`).
    pub fn cut_selection(&mut self) -> bool {
        self.copy_for_edit(true) && self.delete_selected(true)
    }

    /// Pastes the copied objects, with no undo step of their own; nothing
    /// stays selected (`CopyPasteD.pasteFromXML`).
    pub fn paste(&mut self) -> bool {
        let Some(mut clipboard) = self.clipboard.take() else {
            return false;
        };
        self.reset_tool();
        let pasted = self.wb.paste_without_checkpoint(&mut clipboard);
        self.clipboard = Some(clipboard);
        match pasted {
            Ok(_) => {
                self.end_paste();
                true
            }
            Err(error) => {
                self.tool_error = Some(error);
                false
            }
        }
    }

    /// Inserts the objects of a file, `overwrite` or rename. As after a
    /// paste nothing is selected, the Move tool is active and there is no
    /// undo step of its own (`AppD.insertFile`, `CopyPasteD.insertFrom`).
    pub fn insert_copy(
        &mut self,
        clipboard: &mut crate::workbench::clipboard::Clipboard,
        overwrite: bool,
    ) -> Result<(), String> {
        self.reset_tool();
        self.wb.insert_without_checkpoint(clipboard, overwrite)?;
        self.end_paste();
        Ok(())
    }

    fn end_paste(&mut self) {
        self.select_only(None);
        self.move_tool();
        self.cancel_cas_edit();
        self.reload_spreadsheet_selection();
    }

    /// Copies and pastes the selected objects (`CopyPaste.duplicate`).
    pub fn duplicate_selection(&mut self) -> bool {
        self.copy_selection() && self.paste()
    }

    pub fn can_paste(&self) -> bool {
        self.clipboard.is_some()
    }

    /// The move tool, with the selection as it is.
    fn move_tool(&mut self) {
        let selection = std::mem::take(&mut self.property_selection);
        let last = self.wb.selected;
        self.select_tool(Tool::Move);
        self.property_selection = selection;
        self.wb.selected = last;
    }
}

mod labels;
pub use labels::Labels;

#[cfg(test)]
mod tests;
