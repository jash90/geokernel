//! The construction protocol of the document: the step the construction is
//! shown at, breakpoints, moving elements, and the saved settings.
//!
//! The step is no part of the journal (the reference's undo state carries
//! none either): going through the steps is no undo step, and undo and redo
//! end at the last step. A breakpoint and the order of the elements are.

use super::Workbench;
use crate::bound::Bound;
use geo_import::protocol::{NavigationBar, ProtocolSettings, DEFAULT_COLUMNS};
use geo_kernel::kernel::{Construction, Id, Kind};
use geo_kernel::script::{
    assignment_label, assignment_target, find_top_level, unquoted, writes_other_constants,
};

/// Every id by the place of its element. The outputs of one command stay
/// together behind the object that opens their element, in the order the
/// protocol rows have (`output_rank`, then the id). An object in no element
/// (a helper) stays behind the object made before it, as in
/// `Construction::arrange_protocol`. The stable sort finds a nearly sorted
/// list, and runs once per change, not per reader.
fn construction_order(c: &Construction) -> Vec<Id> {
    let mut place = (0, 0);
    let mut placed: Vec<((usize, u8), Id)> = c
        .ids()
        .map(|id| {
            if let Some(index) = c.protocol_index(id) {
                place = (index + 1, crate::protocol::output_rank(c, id));
            }
            (place, id)
        })
        .collect();
    placed.sort_by_key(|&(place, _)| place);
    placed.into_iter().map(|(_, id)| id).collect()
}

/// What the construction was like before a line redefined an object.
pub(super) struct Redefinition {
    pub(super) target: Id,
    /// `GeoElement.isIndependent`.
    was_free: bool,
    /// `GeoElement.hasChildren`: something is computed from the object, as
    /// the sides of a polygon are.
    had_children: bool,
    pub(super) kind: Kind,
    /// The label flag of the object before the line: a text that replaces a
    /// number or a boolean takes it over.
    label_shown: bool,
    rhs: Option<String>,
}

/// `AlgebraProcessor.compatibleTypes` (112919f): a free object of the kind
/// `old` is set to the value of a free object of the kind `new`. Another
/// pair goes to `Construction.replace`.
fn compatible_types(old: Kind, new: Kind) -> bool {
    let class = |kind| match kind {
        Kind::Angle => Kind::Number,
        Kind::Circle => Kind::Conic,
        Kind::Vector => Kind::List,
        kind => kind,
    };
    class(old) == class(new)
}

impl Redefinition {
    pub(super) fn had_children(&self) -> bool {
        self.had_children
    }
}

impl Workbench {
    /// The protocol can move an object without changing its id. Cache the
    /// order only for documents that have recorded such a move.
    pub(super) fn ids_in_protocol_order(&self) -> &[Id] {
        self.protocol_ids
            .get_or_init(|| construction_order(&self.construction))
    }

    /// Every id in the order of `getGeoSetConstructionOrder()`: the outputs of
    /// a root command that the last read made stand together in the order of
    /// their slots (`BoundaryOutputs::in_slot_order`), also after the protocol
    /// moved their command.
    pub(super) fn ids_in_construction_order(&self) -> impl Iterator<Item = Id> + '_ {
        let c = &self.construction;
        let order = self
            .log
            .protocol
            .keeps_order()
            .then(|| self.ids_in_protocol_order());
        let ids = c.ids().map(move |id| {
            order
                .and_then(|ids| ids.get(id.index()).copied())
                .unwrap_or(id)
        });
        self.boundary_outputs.in_slot_order(c, ids)
    }

    /// The current step: the position of the last element that is shown, -1
    /// when nothing is.
    pub fn construction_step(&self) -> i32 {
        self.construction.step()
    }

    pub fn last_construction_step(&self) -> i32 {
        self.construction.protocol_elements().len() as i32 - 1
    }

    /// Whether the object exists at the current step.
    pub fn at_step(&self, id: Id) -> bool {
        id.index() >= self.construction.len() || self.construction.available_at_step(id)
    }

    /// `Kernel.setConstructionStep`: a step outside the construction is
    /// ignored. Returns whether the step changed.
    pub fn set_construction_step(&mut self, step: i32) -> bool {
        if step == self.construction.step() {
            return false;
        }
        // Pending points and an open drag belong to the step they began at.
        self.cancel_tool_use();
        if self.gesture.is_some() || !self.construction.go_to_step(step) {
            return false;
        }
        self.log
            .grow_after_step(&mut self.construction, &mut self.boundary_outputs);
        self.settle_output_labels();
        self.leave_hidden_selection();
        self.version += 1;
        self.mark_unsaved();
        true
    }

    /// `Kernel.firstStep`.
    pub fn go_to_first_step(&mut self) -> bool {
        self.set_construction_step(if self.only_breakpoints() {
            self.breakpoint_from(0)
        } else {
            0
        })
    }

    /// `Kernel.previousStep`.
    pub fn go_to_previous_step(&mut self) -> bool {
        self.set_construction_step(self.closest_step(self.construction_step() - 1))
    }

    /// `Kernel.nextStep`.
    pub fn go_to_next_step(&mut self) -> bool {
        let next = self.construction_step() + 1;
        self.set_construction_step(if self.only_breakpoints() {
            self.breakpoint_from(next)
        } else {
            next
        })
    }

    /// `Kernel.lastStep`.
    pub fn go_to_last_step(&mut self) -> bool {
        self.set_construction_step(self.closest_step(self.last_construction_step()))
    }

    /// Shows the whole construction, as closing the protocol does.
    pub fn leave_construction_steps(&mut self) -> bool {
        self.set_construction_step(self.last_construction_step())
    }

    /// `Kernel.getClosestStep`: the step itself, or the breakpoint before it.
    pub(crate) fn closest_step(&self, step: i32) -> i32 {
        if !self.only_breakpoints() {
            return step;
        }
        let elements = self.breakpoint_elements();
        (0..=step)
            .rev()
            .find(|&step| elements.get(step as usize) == Some(&true))
            .unwrap_or(-1)
    }

    /// `Kernel.getNextBreakpoint`: the last step when there is none.
    fn breakpoint_from(&self, step: i32) -> i32 {
        let elements = self.breakpoint_elements();
        let last = self.last_construction_step();
        (step.max(0)..=last)
            .find(|&step| elements.get(step as usize) == Some(&true))
            .unwrap_or(last)
    }

    /// Which elements have an output that is a breakpoint.
    fn breakpoint_elements(&self) -> Vec<bool> {
        let c = &self.construction;
        let mut elements = vec![false; c.protocol_elements().len()];
        for label in &self.log.protocol.breakpoints {
            if let Some(index) = c.id(label).and_then(|id| c.protocol_index(id)) {
                elements[index] = true;
            }
        }
        elements
    }

    pub fn is_breakpoint(&self, id: Id) -> bool {
        id.index() < self.construction.len()
            && self
                .log
                .protocol
                .breakpoints
                .contains(self.construction.label(id))
    }

    /// Makes the object a breakpoint or an ordinary row. The reference
    /// stores no checkpoint for it (`ConstructionProtocolView`): the next
    /// step starts before it, and undo takes it back with the step before.
    pub fn toggle_breakpoint(&mut self, id: Id) {
        if id.index() >= self.construction.len() {
            return;
        }
        let label = self.construction.label(id).to_owned();
        let _ = self.outside_tool_use(|w| {
            if w.construction.id(&label).is_some() {
                w.without_checkpoint(|w| {
                    let breakpoints = &mut w.log.protocol.breakpoints;
                    if !breakpoints.remove(&label) {
                        breakpoints.insert(label);
                    }
                    w.version += 1;
                });
            }
            Ok(())
        });
    }

    /// Moves the element at `from` to the position `to` when everything it
    /// reads stays before it and everything that reads it behind it, as one
    /// undo step. Returns whether it moved.
    pub fn move_protocol_element(&mut self, from: usize, to: usize) -> bool {
        if self.tool_use_pending() || self.gesture.is_some() {
            return false;
        }
        let before = self.state(self.copy(&self.log));
        let ids = self.ids_in_protocol_order().to_vec();
        let all_shown = from.max(to) as i64 <= i64::from(self.construction.step());
        if !self.construction.move_protocol_element(from, to) {
            return false;
        }
        // `Construction.moveInConstructionList` tells the views of a move
        // only when it takes an element across the current step.
        if all_shown {
            self.view_ids.get_or_insert(ids);
        } else {
            self.view_ids = None;
            self.row_order_at = None;
        }
        self.log.protocol.keep_order(&self.construction);
        self.protocol_ids.take();
        self.log
            .grow_after_step(&mut self.construction, &mut self.boundary_outputs);
        self.settle_output_labels();
        self.record_undo(before);
        self.leave_hidden_selection();
        self.version += 1;
        true
    }

    /// The element positions the one at `from` may be moved to.
    pub fn protocol_range(&self, from: usize) -> Option<(usize, usize)> {
        self.construction.protocol_range(from)
    }

    /// The saved settings of the protocol.
    pub fn protocol_settings(&self) -> &ProtocolSettings {
        &self.protocol_settings
    }

    pub fn protocol_uses_colors(&self) -> bool {
        self.protocol_settings
            .options
            .is_none_or(|options| options.use_colors)
    }

    /// Changes the settings of the protocol. They are saved with the file
    /// and are no undo step.
    pub fn edit_protocol_settings(&mut self, edit: impl FnOnce(&mut ProtocolSettings)) {
        edit(&mut self.protocol_settings);
        self.version += 1;
    }

    pub fn only_breakpoints(&self) -> bool {
        self.protocol_settings
            .options
            .is_some_and(|options| options.only_breakpoints)
    }

    /// `showOnlyBreakpointsAction`.
    pub fn set_only_breakpoints(&mut self, on: bool) {
        self.edit_protocol_settings(|settings| {
            settings
                .options
                .get_or_insert_with(Default::default)
                .only_breakpoints = on;
        });
    }

    pub fn protocol_columns(&self) -> [bool; geo_import::protocol::COLUMNS] {
        self.protocol_settings.columns.unwrap_or(DEFAULT_COLUMNS)
    }

    /// Shows or hides a column of the protocol. The breakpoints are only
    /// seen when all rows are.
    pub fn show_protocol_column(&mut self, column: usize, on: bool) {
        let mut columns = self.protocol_columns();
        let Some(slot) = columns.get_mut(column) else {
            return;
        };
        *slot = on;
        self.edit_protocol_settings(|settings| settings.columns = Some(columns));
        if on && column == crate::protocol::Column::Breakpoint as usize {
            self.set_only_breakpoints(false);
        }
    }

    /// Takes over the settings of a file, and its step when a navigation
    /// bar shows it.
    pub(super) fn load_protocol(&mut self, mut settings: ProtocolSettings, use_colors: bool) {
        // MyXMLHandler reads the protocol options without changing the
        // desktop view's color toggle.
        if settings.options.is_some() || !use_colors {
            settings.options.get_or_insert_default().use_colors = use_colors;
        }
        self.protocol_settings = settings;
        let Some(NavigationBar {
            views,
            step: Some(step),
            through_step,
            ..
        }) = &self.protocol_settings.navigation
        else {
            return;
        };
        if views.is_empty() || *step < -1 {
            return;
        }
        let c = &self.construction;
        // The file counts its own elements; some may have been left out.
        let step = through_step
            .iter()
            .filter_map(|label| c.id(label).and_then(|id| c.protocol_index(id)))
            .max()
            .map_or(-1, |index| index as i32);
        if self.construction.go_to_step(step) {
            self.log
                .grow_after_step(&mut self.construction, &mut self.boundary_outputs);
            self.settle_output_labels();
            self.version += 1;
        }
    }

    /// Takes over the breakpoints of a file.
    pub(super) fn load_breakpoints(&mut self) {
        for (label, style) in self.file_object_styles.iter() {
            if style.breakpoint == Some(true) && self.construction.id(label).is_some() {
                self.log.protocol.breakpoints.insert(label.to_string());
            }
        }
    }

    /// The settings to save: with the step, and with the parts an open
    /// protocol panel writes.
    pub(super) fn saved_protocol_settings(&self) -> ProtocolSettings {
        let mut settings = self.protocol_settings.clone();
        if settings.visible == Some(true) {
            settings.columns.get_or_insert(DEFAULT_COLUMNS);
            settings.options.get_or_insert_with(Default::default);
        }
        if let Some(bar) = &mut settings.navigation {
            bar.step = Some(self.construction_step());
        }
        settings
    }

    /// A line may not name an object that does not exist at the current
    /// step (`Construction.lookupLabel`).
    pub(super) fn check_step(&self, line: &str) -> Result<(), String> {
        let c = &self.construction;
        if c.at_last_step() {
            return Ok(());
        }
        let text: String = unquoted(line)
            .filter_map(|(_, ch)| (ch != '$').then_some(ch))
            .collect();
        let hidden = Bound::new(&text).free_tokens().find(|label| {
            c.resolve_label(label)
                .is_some_and(|id| !c.available_at_step(id))
        });
        hidden.map_or(Ok(()), |label| Err(format!("unknown object `{label}`")))
    }

    /// An assignment to a name used at a later step creates a new object
    /// under the first free index (`GeoElement.setLabel`). References on
    /// the right still must resolve at the current step.
    pub(super) fn name_at_step(&self, mut line: String) -> String {
        let c = &self.construction;
        if c.at_last_step() {
            return line;
        }
        let Some(label) = assignment_label(&line) else {
            return line;
        };
        let separator = find_top_level(&line, '=');
        if separator.is_some_and(|at| line.as_bytes().get(at + 1) == Some(&b'='))
            && find_top_level(&line, ':').is_none()
        {
            return line;
        }
        if assignment_target(c, &line).is_some_and(|id| !self.at_step(id)) {
            let name =
                crate::scriptlog::clip::index_label(label, &mut Default::default(), |name| {
                    c.id(name).is_none()
                });
            let end = label.len();
            line.replace_range(..end, &name);
        }
        line
    }

    pub(super) fn redefinition(&self, target: Option<Id>) -> Option<Redefinition> {
        let target = target?;
        let c = &self.construction;
        Some(Redefinition {
            target,
            was_free: c.is_independent(target),
            had_children: c.kind(target) == Kind::Polygon || self.has_algorithm_child(target),
            kind: c.kind(target),
            label_shown: c.drawing_style(target).show_label,
            rhs: self.log.rhs_of(c.label(target)).map(str::to_owned),
        })
    }

    /// Puts an object redefined in place where the reference does.
    pub(super) fn order_redefinition(&mut self, before: &Redefinition) {
        self.place_redefinition(before);
        self.carry_label_flag_to_text(before);
    }

    /// Puts an object redefined by building the construction again where
    /// the reference does.
    pub(super) fn order_replayed(&mut self, before: Option<Redefinition>, label: &str) {
        if let Some((before, target)) = before.zip(self.construction.id(label)) {
            self.place_redefinition(&Redefinition { target, ..before });
        }
    }

    /// `AlgebraProcessor` sets a free object to the value of a free object of a
    /// compatible class (`compatibleTypes`).
    pub(super) fn sets_value(&self, before: &Redefinition) -> bool {
        let c = &self.construction;
        before.was_free
            && c.is_independent(before.target)
            && compatible_types(before.kind, c.kind(before.target))
    }

    fn place_redefinition(&mut self, before: &Redefinition) {
        let mut rebuilt = false;
        self.place_replaced(before, &mut rebuilt);
        if rebuilt {
            self.end_read_of_roots(false);
        }
    }

    /// Sets `rebuilt` when the reference built the construction again.
    fn place_replaced(&mut self, before: &Redefinition, rebuilt: &mut bool) {
        let set = self.sets_value(before);
        let c = &mut self.construction;
        let target = before.target;
        let label = c.label(target);
        let now = self.log.rhs_of(label);
        let free = [before.was_free, c.is_independent(target)];
        // `Construction.replace` leaves the same definition alone, and puts
        // other constants into the algorithm that is there (`softRedefine`).
        let kept = before.rhs.as_deref() == now
            || free == [false; 2]
                && before.rhs.as_deref().zip(now).is_some_and(|(old, now)| {
                    let line = |rhs| format!("{label} = {rhs}");
                    writes_other_constants(c, &line(old), &line(now))
                });
        if set || kept {
            return;
        }
        if before.had_children {
            // The reference builds the construction again, the view as well.
            self.view_ids = None;
            *rebuilt = true;
            c.read_slider_speed_inputs();
        } else if let Some(ids) = &mut self.view_ids {
            ids.retain(|&id| id != target);
        }
        // Without an algorithm child (`!oldGeo.hasChildren()`; a slider that
        // names the object at an end is none) Construction.replace (112919f)
        // removes the old object and adds the new one at the end of the
        // construction list (`addToConstructionList(newGeo, true)`). With
        // one the object only goes behind what it reads. It keeps its place
        // when its children went with the old definition, and so do the
        // sides and vertices of a polygon with it.
        let keeps_place = before.had_children
            && (c.kind(target) == Kind::Polygon || c.algorithm_dependents(target).next().is_none());
        if !keeps_place && c.replace_protocol_element(target) {
            self.log.protocol.keep_order(c);
            // `object_ids` lists the object at its new place at once, as
            // the reference's set in construction order does.
            self.protocol_ids.take();
        }
    }

    /// A text typed over a free number, angle or boolean keeps the label
    /// flag of the object it replaces (k=2 or k=true, then k="abc").
    ///
    /// Reference (112919f): a text is no `compatibleTypes` partner of a
    /// number or a boolean, so AlgebraProcessor hands the pair to
    /// Construction.replace. Its `!oldGeo.hasChildren()` branch (a slider
    /// that names the object at an end is a listener, no child) calls
    /// `copyStyleForRedefine` (Construction.java:1502, 1807), and
    /// `newGeo.setAllVisualProperties(oldGeo, false)` there overwrites the
    /// class defaults of the new GeoText with the flags of the old object:
    /// it stays hidden and its label flag stays set. A copy and paste of the
    /// slider before the line changes neither object, so it changes nothing.
    ///
    /// The kernel keeps a drawing style that is stored, but a number that
    /// was never styled has none, and the text would read the default of
    /// its own class (no label). The flag is stored as an edit of the label,
    /// so the journal, undo and redo, and a saved file all carry it.
    fn carry_label_flag_to_text(&mut self, before: &Redefinition) {
        let c = &mut self.construction;
        let target = before.target;
        let was_scalar = before.kind.is_number() || before.kind == Kind::Boolean;
        if c.kind(target) != Kind::Text || !was_scalar {
            return;
        }
        let mut style = c.drawing_style(target);
        if style.show_label == before.label_shown {
            return;
        }
        style.show_label = before.label_shown;
        style.label_edited = true;
        c.set_drawing_style(target, style);
        self.log
            .record_saved_property(geo_kernel::script::saved::Property::DrawingStyle {
                label: c.label(target).to_owned(),
                style,
            });
    }

    /// Notes the order after a change that added objects (or a step line).
    /// `mid_step`: the change began before the last step, so a replay would
    /// add them elsewhere.
    pub(super) fn note_protocol_order(&mut self, mid_step: bool) {
        self.protocol_ids.take();
        if mid_step || !self.construction.at_last_step() {
            self.log.protocol.keep_order(&self.construction);
        } else {
            self.log.protocol.follow(&self.construction);
        }
    }

    /// After an undo or redo the reference is at the last step, even when
    /// the change undone was a `SetConstructionStep` line.
    pub(super) fn step_after_undo(&mut self) {
        let last = self.last_construction_step();
        if self.construction.go_to_step(last) {
            self.log
                .grow_after_step(&mut self.construction, &mut self.boundary_outputs);
            self.settle_output_labels();
        }
        self.leave_hidden_selection();
    }

    fn leave_hidden_selection(&mut self) {
        if self.selected.is_some_and(|id| !self.at_step(id)) {
            self.selected = None;
        }
    }
}

/// The step of `new` that shows what `old` showed: a rebuild that is no
/// undo leaves the user at the step they were looking at.
pub(super) fn carried_step(old: &Construction, new: &Construction) -> i32 {
    if old.at_last_step() {
        return new.protocol_elements().len() as i32 - 1;
    }
    let shown = (old.step() + 1) as usize;
    old.protocol_elements()
        .take(shown)
        .filter_map(|id| new.id(old.label(id)).and_then(|id| new.protocol_index(id)))
        .max()
        .map_or(-1, |index| index as i32)
}

#[cfg(test)]
mod tests;
