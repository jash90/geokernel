//! The construction protocol of the document: the step the construction is
//! shown at, breakpoints, moving elements, and the saved settings.
//!
//! The step is no part of the journal (the reference's undo state carries
//! none either): going through the steps is no undo step, and undo and redo
//! end at the last step. A breakpoint and the order of the elements are.

use super::Workbench;
use crate::scriptlog::tokens;
use geo_import::protocol::{NavigationBar, ProtocolSettings, DEFAULT_COLUMNS};
use geo_kernel::kernel::{Construction, Id, Kind};
use geo_kernel::script::unquoted;

/// What the construction was like before a line redefined an object.
pub(super) struct Redefinition {
    target: Id,
    was_free: bool,
    rhs: Option<String>,
}

/// The names of the variables of a function definition (`f(s, t) = ...`),
/// which name no objects in it.
fn parameters(line: &str) -> Vec<&str> {
    let head = line
        .split_once('=')
        // `f(A, B) == 5` is a comparison
        .filter(|(_, rest)| !rest.starts_with('='))
        .map(|(head, _)| head.trim_end().trim_end_matches(':').trim_end());
    let Some((name, variables)) = head
        .and_then(|head| head.strip_suffix(')'))
        .and_then(|head| head.split_once('('))
    else {
        return Vec::new();
    };
    let word = |text: &str| {
        text.starts_with(char::is_alphabetic)
            && text
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '{' | '}' | '\''))
    };
    let variables: Vec<&str> = variables.split(',').map(str::trim).collect();
    if word(name.trim()) && variables.iter().all(|variable| word(variable)) {
        variables
    } else {
        Vec::new()
    }
}

impl Workbench {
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
        self.leave_hidden_selection();
        self.version += 1;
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

    /// Makes the object a breakpoint or an ordinary row, as one undo step.
    pub fn toggle_breakpoint(&mut self, id: Id) {
        if id.index() >= self.construction.len() {
            return;
        }
        let label = self.construction.label(id).to_owned();
        let _ = self.outside_tool_use(|w| {
            if w.construction.id(&label).is_some() {
                w.record_undo(w.state(w.copy(&w.log)));
                let breakpoints = &mut w.log.protocol.breakpoints;
                if !breakpoints.remove(&label) {
                    breakpoints.insert(label);
                }
                w.version += 1;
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
        if !self.construction.move_protocol_element(from, to) {
            return false;
        }
        self.log.protocol.keep_order(&self.construction);
        self.log
            .grow_after_step(&mut self.construction, &mut self.boundary_outputs);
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
    pub(super) fn load_protocol(&mut self, settings: ProtocolSettings) {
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
        let text: String = unquoted(line).map(|(_, ch)| ch).collect();
        let parameters = parameters(&text);
        let hidden = tokens(&text)
            .filter(|label| !parameters.contains(label))
            .find(|label| c.id(label).is_some_and(|id| !c.available_at_step(id)));
        hidden.map_or(Ok(()), |label| Err(format!("unknown object `{label}`")))
    }

    pub(super) fn redefinition(&self, target: Option<Id>) -> Option<Redefinition> {
        let target = target?;
        let c = &self.construction;
        Some(Redefinition {
            target,
            was_free: c.def(target).is_free(),
            rhs: self.log.rhs_of(c.label(target)).map(str::to_owned),
        })
    }

    /// Puts a redefined object where the reference does.
    pub(super) fn order_redefinition(&mut self, before: &Redefinition) {
        let c = &mut self.construction;
        let label = c.label(before.target);
        let same = before.rhs.as_deref() == self.log.rhs_of(label);
        let still_free = before.was_free && c.def(before.target).is_free();
        // The sides and vertices of a polygon keep their place with it.
        let polygon = c.kind(before.target) == Kind::Polygon;
        if !same && !still_free && !polygon && c.replace_protocol_element(before.target) {
            self.log.protocol.keep_order(c);
        }
    }

    /// Notes the order after a change that added objects (or a step line).
    /// `mid_step`: the change began before the last step, so a replay would
    /// add them elsewhere.
    pub(super) fn note_protocol_order(&mut self, mid_step: bool) {
        if mid_step || !self.construction.at_last_step() {
            self.log.protocol.keep_order(&self.construction);
        } else {
            self.log.protocol.follow(&self.construction);
        }
    }

    /// After an undo or redo. The reference goes to the last step; only a
    /// step that a journal line of this very change set stays.
    pub(super) fn step_after_undo(&mut self, step_lines: u32) {
        if self.log.protocol.step_lines == step_lines {
            let last = self.last_construction_step();
            if self.construction.go_to_step(last) {
                self.log
                    .grow_after_step(&mut self.construction, &mut self.boundary_outputs);
            }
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
