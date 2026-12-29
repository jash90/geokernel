// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/plugin/script/GgbScript.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/GeoScriptRunner.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/script/ScriptErrorHandler.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Construction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Transform.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! GGBScript: the click and update scripts of the objects of a document.
//!
//! The scripts of a file are data until the user allows them for the
//! document ([`Workbench::set_scripts_allowed`]); a JavaScript script is
//! never run. An allowed script runs line by line as the input bar would
//! run the line (`GgbScript.run`): a scripting command goes through the
//! table of [`commands`], anything else is a construction line. A line that
//! fails is reported and the script goes on with the next line.
//!
//! A script and everything it triggers are one undo step, and every change
//! it makes is journaled like the same change made by hand, so that saving,
//! replaying, undoing and redoing give the same construction.
//!
//! Events follow `GeoScriptRunner.sendEvent`. A change of a free object
//! runs its update script, then those of the objects that depend on it
//! (`GeoElement.updateCascade` notifies each). While an update script runs,
//! no other update script starts; when one fails, update scripts stay
//! blocked for the document (`App.setBlockUpdateScripts`). `RunUpdateScript`
//! and `RunClickScript` run their script whatever the block; as in the
//! reference, an update script that `RunUpdateScript` ran to its end lifts
//! the block, also the one of a script that is still running. The end of a
//! drag runs the drag-end script of the dragged object within the step of
//! the drag, under the same block as an update script. The change script
//! of an input box is kept and never runs: the reference runs it only in
//! its symbolic editor.
//!
//! The objects an animation frame moves are updated too. The frames store
//! no undo step; what their scripts change is journaled, and is one step
//! for the whole animation run, after a drag none ([`Workbench::frame_events`]).
//!
//! A script must end: a text longer than [`MAX_SCRIPT_BYTES`] does not run,
//! one event runs at most [`MAX_LINES`] lines, nests at most [`MAX_DEPTH`]
//! scripts and evaluates at most [`MAX_WORK`]. Past a bound the run stops
//! with an error, and what ran so far stays journaled.

mod animation;
mod args;
mod commands;
mod edit;
pub(crate) mod get_time;
#[cfg(test)]
mod image_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unlabelled_tests;
pub(crate) mod view;

pub(crate) use commands::attach_view::attaches_copy;
pub use commands::export_image::{PictureFormat, PictureRequest, PictureTarget};
pub(crate) use commands::typed as typed_line;
pub use edit::{ObjectScript, EVENTS};

use super::{Redo, UndoState, Workbench};
use crate::view::Camera;
use args::Arg;
use geo_kernel::kernel::control::{ControlScript, CHANGE, CLICK, DRAG_END, GGBSCRIPT, UPDATE};
use geo_kernel::kernel::text::ValueTemplate;
use geo_kernel::script::saved::Property;
use geo_kernel::script::split_comment;
use geo_kernel::{Id, Kind, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

/// The longest script text that runs.
pub const MAX_SCRIPT_BYTES: usize = 64 * 1024;
/// The script lines one event runs, with those of `Repeat`, `Execute` and
/// of nested scripts.
pub const MAX_LINES: usize = 4096;
/// How deep one event nests scripts (`RunClickScript`, `RunUpdateScript`
/// and the update scripts of a click).
pub const MAX_DEPTH: usize = 32;
/// The evaluation work of one event, in the units of
/// `geo_kernel::expr::work_done`.
pub const MAX_WORK: u64 = geo_kernel::expr::MAX_EVALUATION_WORK;
/// The dependencies a change may follow to find the objects to update.
const MAX_DEPENDENTS: usize = 1 << 20;
/// The dependencies that one update follows for the cascades of the copies
/// of `AttachCopyToView`, and how deep copies of copies go: each doubles them.
const MAX_COPY_DEPENDENTS: usize = 1 << 14;
const MAX_COPY_DEPTH: usize = 32;

/// A scripting command typed without a label, which stores its checkpoint
/// also when it changes nothing (see `typed_command`). A labelled line
/// (`k = Slider(...)`, a control, a free copy) is a construction and keeps
/// the rule it had.
fn typed_checkpoint_command(line: &str) -> bool {
    call(line).is_some_and(|(name, arguments)| {
        commands::lookup(name).is_some()
            || name.eq_ignore_ascii_case("If") && commands::if_action::matches(&arguments, 0)
    })
}

/// An object edit in the input bar stores an undo step even when it
/// leaves the object as it was (Desktop 112919f, AlgebraProcessor and
/// FileAppState). It is a step of the construction also when its scripts
/// move the view; the other typed commands follow `typed_command`.
fn typed_object_edit(line: &str) -> bool {
    let Some((name, _)) = call(line) else {
        return false;
    };
    commands::lookup(name).is_some_and(|command| {
        matches!(
            command.name,
            "SetValue"
                | "SetCoords"
                | "SetFixed"
                | "SetCaption"
                | "SetColor"
                | "SetBackgroundColor"
                | "SetDynamicColor"
                | "SetLayer"
                | "ShowLayer"
                | "HideLayer"
                | "SetDecoration"
                | "SetFilling"
                | "SetLineOpacity"
                | "SetLineStyle"
                | "SetLineThickness"
                | "SetPointSize"
                | "SetPointStyle"
                | "SetLabelMode"
                | "SetTooltipMode"
                | "SetTrace"
                | "ShowLabel"
                | "SetConditionToShowObject"
                | "SetVisibleInView"
        )
    })
}

/// Whether the user allowed the scripts of this document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Consent {
    /// The document has scripts and the user has not decided.
    #[default]
    Undecided,
    Allowed,
    Refused,
}

impl Consent {
    pub fn decided(self) -> bool {
        self != Self::Undecided
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Click,
    Update,
    Change,
    DragEnd,
}

impl Event {
    fn name(self) -> &'static str {
        match self {
            Self::Click => CLICK,
            Self::Update => UPDATE,
            Self::Change => CHANGE,
            Self::DragEnd => DRAG_END,
        }
    }

    /// Whether the block of update scripts holds for the event
    /// (`GeoScriptRunner.sendEvent`).
    fn blocked(self) -> bool {
        self != Self::Click
    }
}

/// One undo step for a change and everything it triggers (see
/// [`Workbench::begin_group`]).
pub(crate) struct Group {
    before: UndoState,
    version: u64,
    rebuilds: u64,
}

/// The scripts of one event while they run.
struct Run {
    depth: usize,
    lines_left: usize,
    deadline: u64,
    errors: Vec<String>,
    /// A bound was crossed: nothing more runs in this event.
    stop: bool,
}

struct Checkpoint {
    before: UndoState,
    /// The state is the final one already if nothing followed.
    copied_at: Option<(u64, u64)>,
}

/// The scripting state of a document.
#[derive(Default)]
pub(crate) struct Scripting {
    consent: Consent,
    /// The scripts that the user allowed, or wrote while they were allowed;
    /// `None` unless the last answer was yes.
    allowed: Option<HashSet<ControlScript>>,
    /// `App.blockUpdateScripts`.
    block_updates: bool,
    /// `App.scriptingDisabled`, from the file: no script runs.
    disabled: bool,
    run: Option<Run>,
    /// ScriptErrorHandler reports each failing line separately. Keep the
    /// active message mirrored in the public notice for headless clients.
    dialogs: std::collections::VecDeque<String>,
    zoom_started: bool,
    /// A line of the input bar runs that makes its own steps.
    typed_line: bool,
    /// The animations of the views that have started and not ended.
    animations: Vec<animation::Animation>,
    checkpoints: Vec<Checkpoint>,
    input_box_resets: BTreeSet<String>,
    /// A change script may rename the box currently being edited.
    editing: Option<String>,
    /// The events of a window frame that holds object ids: they run when
    /// the frame is done ([`Workbench::run_deferred_scripts`]).
    deferred: Option<Vec<Deferred>>,
    /// The events of an animation frame run.
    in_frame: bool,
    /// The step of the animation run is recorded.
    frame_step: bool,
    /// The scripts of the release of a drag run.
    pub(super) release: bool,
    /// The redo steps from before that drag, which a script may make no step.
    pub(super) redo: Option<Redo<UndoState>>,
}

/// An event that waits for the end of the frame.
enum Deferred {
    /// These objects changed.
    Update(Vec<String>),
    /// These objects were set again to the values they have: no step holds
    /// what their scripts change yet.
    Again(Vec<String>),
    /// A click with the argument of its script.
    Click(String, Option<String>),
    /// A drag ended: the object whose script runs, and whether the step of
    /// the drag holds places.
    DragEnd(Option<String>, bool),
    /// An animation frame moved these objects.
    Frame(Vec<String>),
    /// The eraser hit a stroke: the names of the objects that this updates,
    /// which may be gone by then, with their update scripts. One that is
    /// updated often is there as often, with one text.
    Scripts(Vec<Arc<(String, String)>>),
}

/// The events one frame keeps.
pub const MAX_DEFERRED: usize = 1024;

impl Workbench {
    pub fn script_consent(&self) -> Consent {
        self.scripting.consent
    }

    /// Seeds the random sliders, the random commands and `random()`
    /// (`setRandomSeed`).
    pub fn set_random_seed(&mut self, seed: i32) {
        self.construction.set_random_seed(seed);
    }

    /// Records the user's decision about the scripts of this document. A
    /// new document asks again.
    pub fn set_scripts_allowed(&mut self, allowed: bool) {
        if allowed {
            self.scripting.consent = Consent::Allowed;
            self.allow_present_scripts();
        } else {
            self.scripting.consent = Consent::Refused;
            self.scripting.allowed = None;
        }
    }

    /// The scripts of an allowed document may run, also when an undo or a
    /// paste brings them back.
    pub(super) fn allow_present_scripts(&mut self) {
        if self.scripting.consent == Consent::Allowed {
            let allowed = self.scripting.allowed.get_or_insert_default();
            allowed.extend(self.construction.ggbscripts().cloned());
        }
    }

    /// Asks again when a step or a paste brought scripts that the user did
    /// not allow, and takes the question back when they are gone.
    pub(super) fn review_script_consent(&mut self) {
        if let Some(allowed) = &self.scripting.allowed {
            let mut scripts = self.construction.ggbscripts();
            self.scripting.consent = if scripts.all(|script| allowed.contains(script)) {
                Consent::Allowed
            } else {
                Consent::Undecided
            };
        }
    }

    /// Whether an object of the document carries a GGB script.
    pub fn has_scripts(&self) -> bool {
        self.construction.has_ggbscripts()
    }

    /// A click on the object `label` (`GeoElement.runClickScripts`): its
    /// click script runs, and `%0` in it is `argument` (the text of an
    /// input box) or else the label. The click and what its script changes
    /// are one undo step. Whether the document changed.
    pub fn click(&mut self, label: &str, argument: Option<&str>) -> Result<bool, String> {
        let id = self
            .construction
            .id(label)
            .ok_or_else(|| format!("unknown object `{label}`"))?;
        if self.scripting.consent != Consent::Allowed
            || self.construction.ggbscript(label, CLICK).is_none()
        {
            return Ok(false);
        }
        // An input box submits its text (`GeoInputBox.textSubmitted`).
        let own = (self.construction.kind(id) == Kind::InputBox)
            .then(|| self.construction.input_box_text(id).into_owned());
        let argument = argument.map(str::to_owned).or(own);
        if let Some(deferred) = &mut self.scripting.deferred {
            if deferred.len() < MAX_DEFERRED {
                deferred.push(Deferred::Click(label.to_owned(), argument));
            }
            return Ok(false);
        }
        self.finish_style_edits();
        self.cancel_tool_use();
        let before = (self.version, self.rebuilds);
        self.dispatch(Event::Click, label, argument.as_deref(), false);
        Ok((self.version, self.rebuilds) != before)
    }

    /// Dispatch an editor key event for the draft, before submission.
    /// A plain input box only sends the click event on submit.
    pub fn editor_key(&mut self, label: &str, draft: &str) -> Result<bool, String> {
        self.editor_key_in_box(&mut label.to_owned(), draft)
    }

    /// Keep a live editor on its box across a rename by its own script.
    pub fn editor_key_in_box(&mut self, label: &mut String, draft: &str) -> Result<bool, String> {
        let c = self.construction();
        let id = c
            .id(label)
            .ok_or_else(|| format!("unknown object `{label}`"))?;
        if c.kind(id) != Kind::InputBox {
            return Err("expected an input box".into());
        }
        if !c.symbolic_mode(id)
            || c.editable_input_box_link(id).is_none()
            || c.ggbscript(label, CHANGE).is_none()
            || self.scripting.consent != Consent::Allowed
            || self.scripting.disabled
            || self.scripting.block_updates
        {
            return Ok(false);
        }
        // GeoScriptRunner only checkpoints clicks. Typed changes remain
        // part of the next stored step, normally GeoInputBox.updateLinkedGeo.
        let before = (self.version, self.rebuilds);
        let previous = self.scripting.editing.replace(label.clone());
        self.without_checkpoint(|wb| wb.dispatch(Event::Change, label, Some(draft), false));
        if let Some(name) = std::mem::replace(&mut self.scripting.editing, previous) {
            *label = name;
        }
        Ok(before != (self.version, self.rebuilds))
    }

    /// Runs one line as a script of the document runs it: a scripting
    /// command of [`commands`] or a construction line. One undo step.
    pub fn run_command(&mut self, line: &str) -> Result<(), String> {
        if self.scripting.consent != Consent::Allowed {
            return Err("the scripts of this document are not allowed".into());
        }
        self.finish_style_edits();
        self.cancel_tool_use();
        let top = self.start();
        let group = self.begin_group();
        let result = self
            .charged_line()
            .and_then(|()| self.script_line(line.trim()));
        self.end_group(group);
        self.finish(top);
        result
    }

    /// A scripting command typed in the input bar, which runs them as a
    /// script line does (`AlgebraProcessor` with the user's lookup). The
    /// user typed it, so it runs whatever the consent of the document; the
    /// scripts it triggers still wait for that consent. One undo step.
    /// `None` when the line is no such command.
    pub(crate) fn typed_command(&mut self, line: &str) -> Option<Result<(), String>> {
        if !commands::typed(line) {
            return None;
        }
        // AlgebraInputD asks AlgebraProcessor to store undo info for every
        // non-null result, and a successful scripting command returns an
        // empty array. FileAppState.equalsTo is always false, so a command
        // that changes nothing stores another step as well. A click, drag
        // or internal script line still uses its own group.
        let typed_set = typed_object_edit(line);
        let command = typed_checkpoint_command(line);
        Some(self.outside_tool_use(|w| {
            let top = w.start();
            let group = w.begin_group();
            // An outer group or an open drag covers the zooms as well.
            w.scripting.typed_line = group.is_some() && w.gesture.is_none();
            let result = w.charged_line().and_then(|()| w.script_line(line));
            w.scripting.typed_line = false;
            // A line that failed or whose run was stopped by a bound
            // invents no step.
            let ok = result.is_ok() && !w.stopped();
            // What moved the view alone is a view step of the group
            // already, which does not replay the journal.
            let viewed = w.script_view.touched() || w.other_view_touched();
            let store = ok && (typed_set || command && !viewed);
            w.end_group_storing(group, store);
            w.end_typed_animations();
            w.finish(top);
            result
        }))
    }

    /// The step of a typed line that has a result and leaves the journal as
    /// it is: the label of an object, a construction step or a relation
    /// (see `typed_command`). An open group or drag covers it. While a tool
    /// use holds points that are no step yet it stores nothing: taking the
    /// use back could remove the very object that was read.
    pub(crate) fn store_typed_checkpoint(&mut self) {
        if self.tool_use_pending() {
            return;
        }
        let group = self.begin_group();
        self.end_group_storing(group, true);
    }

    /// Makes `text` the GGB script of the object `label` for `event`
    /// (`click`, `update`, `dragEnd` or `change`), replacing its script for that event; an
    /// empty text removes it. One undo step.
    pub fn attach_script(&mut self, label: &str, event: &str, text: &str) -> Result<(), String> {
        self.set_script(label, event, text, GGBSCRIPT, false)
    }

    /// Puts `text` in `language` as the script of `label` for `event`; with
    /// `only`, it replaces the scripts of the event in every language.
    pub(super) fn set_script(
        &mut self,
        label: &str,
        event: &str,
        text: &str,
        language: &str,
        only: bool,
    ) -> Result<(), String> {
        if !matches!(event, CLICK | UPDATE | DRAG_END | CHANGE) {
            return Err(format!("unknown script event `{event}`"));
        }
        let id = self
            .construction
            .id(label)
            .ok_or_else(|| format!("unknown object `{label}`"))?;
        if event == CHANGE && self.construction.kind(id) != Kind::InputBox {
            return Err("only an input box has a change script".into());
        }
        if event == CLICK && !self.takes_click_script(id) {
            return Err("numbers and booleans have no click script".into());
        }
        if text.len() > MAX_SCRIPT_BYTES {
            return Err("the script is too long".into());
        }
        let mut scripts = self.construction.object_scripts(label).to_vec();
        scripts.retain(|script| !((only || script.language == language) && script.event == event));
        if !text.is_empty() {
            scripts.push(ControlScript {
                language: language.into(),
                event: event.into(),
                text: text.into(),
            });
        }
        let property = Property::ObjectScripts {
            label: label.into(),
            scripts,
        };
        self.note_change();
        property.apply(&mut self.construction)?;
        self.log.record_saved_property(property);
        self.version += 1;
        self.allow_present_scripts();
        Ok(())
    }

    /// Runs `change` as one undo step with everything it triggers, as a
    /// script run is.
    pub fn run_grouped<T>(&mut self, change: impl FnOnce(&mut Self) -> T) -> T {
        let group = self.begin_group();
        let result = change(self);
        self.end_group(group);
        result
    }

    /// Starts a change that is one undo step together with everything it
    /// triggers. `None` while a group is open: the outer one covers it.
    pub(crate) fn begin_group(&mut self) -> Option<Group> {
        self.begin_group_with(|w| w.state(w.copy(&w.log)))
    }

    fn begin_group_with(&mut self, before: impl FnOnce(&Self) -> UndoState) -> Option<Group> {
        if self.in_script_group {
            return None;
        }
        self.finish_style_edits();
        self.in_script_group = true;
        self.scripting.zoom_started = false;
        Some(Group {
            before: before(self),
            version: self.version,
            rebuilds: self.rebuilds,
        })
    }

    /// The group of a change that may run update scripts. A document whose
    /// scripts do not run records the change itself, as without a script.
    pub(crate) fn begin_event_group(&mut self) -> Option<Group> {
        self.begin_event_group_with(|w| w.state(w.copy(&w.log)))
    }

    pub(super) fn begin_event_group_with(
        &mut self,
        before: impl FnOnce(&Self) -> UndoState,
    ) -> Option<Group> {
        if self.scripting.consent != Consent::Allowed || !self.construction.has_ggbscripts() {
            return None;
        }
        self.begin_group_with(before)
    }

    /// Ends the group of `begin_group` and records its step when the
    /// document changed and no drag is open (the step of the drag covers
    /// it then).
    pub(crate) fn end_group(&mut self, group: Option<Group>) {
        self.end_group_storing(group, false);
    }

    /// [`Self::end_group`] where `store` asks for the step although the
    /// document is as it was: the checkpoint of a command typed
    /// in the input bar (see `typed_command`). It is still one step, so a
    /// change is not recorded twice; an inner group (`None`) is left to
    /// the outer one, and an open drag to the step of the drag.
    fn end_group_storing(&mut self, group: Option<Group>, store: bool) {
        let replaced = self.construction.take_replaced_tool_conditions();
        self.log
            .forget_tool_conditions(replaced.map(|id| self.construction.label(id)));
        let Some(group) = group else {
            return;
        };
        self.in_script_group = false;
        let checkpoints = std::mem::take(&mut self.scripting.checkpoints);
        let changed = self.version != group.version || self.rebuilds != group.rebuilds;
        if self.gesture.is_some() {
            // Scripts of a drag step that moved nothing change the document
            // first: the step of the drag starts with them.
            if changed && self.gesture.as_ref().is_some_and(|g| !g.committed) {
                self.note_change();
            }
            self.keep_view_in_last_step();
        } else if changed || store || self.script_view.touched() || self.other_view_touched() {
            let mut before = group.before;
            self.keep_view_before(&mut before);
            if changed || store {
                if let Some(base) = self.take_trace_base() {
                    before.log = base;
                }
                self.show_hide_before_step();
                before = self.start_of_step(before);
                self.stamp_decor(&mut before);
                self.undo.record(before);
            } else {
                self.record_view_undo(before);
            }
            self.record_script_checkpoints(checkpoints, changed);
            self.step_decor = Some(self.decors_now());
        }
    }

    fn record_script_checkpoints(&mut self, checkpoints: Vec<Checkpoint>, changed: bool) {
        let final_copy = (!self.script_view.touched() && !self.other_view_touched())
            .then_some((self.version, self.rebuilds));
        for Checkpoint {
            mut before,
            copied_at,
        } in checkpoints
        {
            let last = copied_at.is_some() && copied_at == final_copy;
            if let Some(stored) = self.unstored_before.take() {
                self.undo.record(stored);
                self.unstored_before = (!last).then_some(before);
                continue;
            }
            if last {
                continue;
            }
            if changed {
                self.undo.record(before);
            } else {
                before.view_only = true;
                self.undo.record_view(before, |s| s.view_only);
            }
        }
    }

    /// Ends the group without a step: the change it held was taken back.
    pub(crate) fn abandon_group(&mut self, group: Option<Group>) {
        if group.is_some() {
            self.in_script_group = false;
            self.scripting.checkpoints.clear();
            self.keep_view_in_last_step();
        }
    }

    /// `setStandardView(true)` of a typed line stores undo info at once.
    fn keep_standard_view_checkpoint(&mut self) {
        if self.scripting.typed_line {
            // The history is still at the step before the line, whose file
            // keeps what was read from it. This one is written anew.
            let read = (
                self.restored_locus_points.take(),
                self.restored_formula_shows.take(),
                self.frame_origin.take(),
            );
            let mut before = self.state(self.copy(&self.log));
            (
                self.restored_locus_points,
                self.restored_formula_shows,
                self.frame_origin,
            ) = read;
            before.camera = Some(self.current_view());
            self.write_decor(&mut before);
            self.scripting.checkpoints.push(Checkpoint {
                before,
                copied_at: None,
            });
        }
    }

    fn keep_zoom_checkpoint(&mut self, before: Camera) {
        if self.in_script_group
            && !self.scripting.typed_line
            && self.gesture.is_none()
            && before != self.current_view()
            && std::mem::replace(&mut self.scripting.zoom_started, true)
        {
            let mut step = self.state(self.copy(&self.log));
            step.camera = Some(before);
            self.stamp_decor(&mut step);
            self.scripting.checkpoints.push(Checkpoint {
                before: step,
                copied_at: None,
            });
        }
    }

    /// A command that stores undo info itself has ended: the copy of a
    /// function (`CmdCopyFreeObject`) or a fill of cells from a list.
    fn keep_command_checkpoint(&mut self) {
        if self.in_script_group && self.gesture.is_none() {
            let mut before = self.state(self.copy(&self.log));
            self.write_decor(&mut before);
            self.scripting.checkpoints.push(Checkpoint {
                before,
                // a typed line stores its own step after it in any case
                copied_at: (!self.scripting.typed_line).then_some((self.version, self.rebuilds)),
            });
        }
    }

    /// The frame consumes the reset requested by SetValue for the linked object.
    pub fn take_input_box_reset(&mut self, box_label: Option<&str>) -> bool {
        let reset = box_label
            .and_then(|label| self.construction.id(label))
            .and_then(|id| self.construction.input_box_link(id))
            .is_some_and(|id| {
                self.scripting
                    .input_box_resets
                    .contains(self.construction.label(id))
            });
        self.scripting.input_box_resets.clear();
        reset
    }

    /// The update events of the objects the last line set or defined again.
    pub(crate) fn fire_update_labels(&mut self, labels: &[String]) {
        if labels.is_empty() {
            return;
        }
        let ids: Vec<Id> = labels
            .iter()
            .filter_map(|label| self.construction.id(label))
            .collect();
        self.fire_update(&ids);
    }

    /// The update scripts after the free objects `roots` changed
    /// (`GeoElement.updateCascade`): the script of each changed object,
    /// then those of the objects that depend on them, in creation order.
    pub(crate) fn fire_update(&mut self, roots: &[Id]) {
        self.update_events(roots, false);
    }

    /// `GeoElement.updateRepaint` of an object that has its value already.
    pub(crate) fn update_repaint(&mut self, id: Id) {
        self.update_unsettled_below(id);
        self.construction.update_again(&[id]);
        self.fire_update(&[id]);
    }

    /// The update cascade of `id` with the value it has computes what an
    /// exception of a spline kept from an update before, and a spline whose
    /// degree the next update refuses. The journal repeats it.
    pub(crate) fn update_unsettled_below(&mut self, id: Id) {
        if !self.construction.update_settles(id) {
            return;
        }
        self.note_change();
        let label = self.construction.label(id).to_owned();
        self.construction.update_below(id);
        self.log.record_saved_property(Property::Update {
            below: Some(label),
            drawn: Vec::new(),
        });
        self.version += 1;
    }

    pub(super) fn has_immediate_root_update(&self, id: Id) -> bool {
        self.scripts_run()
            && !self.scripting.disabled
            && !self.scripting.block_updates
            && self.scripting.deferred.is_none()
            && self.tool_use.is_none()
            && self
                .construction
                .ggbscript(self.construction.label(id), Event::Update.name())
                .is_some()
    }

    pub(super) fn run_root_update(&mut self, label: &str) {
        self.dispatch(Event::Update, label, None, false);
    }

    /// The update events of `id` as a part of the step that the change of it
    /// just stored.
    pub(super) fn fire_update_in_last_step(&mut self, id: Id) {
        if self.scripts_wait() {
            self.fire_update(&[id]);
        } else {
            self.in_last_step(true, |wb| wb.fire_update(&[id]));
        }
    }

    /// The update events of `root` and of everything that depends on it, one
    /// each, as the reader of its XML sends them while it loads.
    pub(super) fn run_loaded_updates(&mut self, root: Id) {
        let mut labels = self.dependents(&[root]);
        labels.insert(0, self.construction.label(root).to_owned());
        for label in labels {
            self.run_root_update(&label);
        }
    }

    pub(super) fn fire_dependent_updates(&mut self, root: Id) {
        self.update_events(&[root], true);
    }

    /// The update events of the stroke `id`, which the eraser hit
    /// (`GeoLocusStroke.deletePart` ends with `updateCascade`). Every hit has
    /// its own, also when one frame has several of them, and the last one may
    /// delete the stroke before the scripts of the frame run.
    pub(super) fn fire_stroke_hit(&mut self, id: Id) {
        if self.scripting.deferred.is_none() {
            self.fire_update(&[id]);
            return;
        }
        self.refresh_script_bounds();
        self.draw_conditioned_sliders();
        if !self.scripts_run() || self.tool_use.is_some() {
            return;
        }
        let mut known = BTreeMap::new();
        let mut scripts = Vec::new();
        for label in self.update_targets(&[id], false) {
            let script = known.entry(label).or_insert_with_key(|label| {
                let script = self.construction.ggbscript(label, Event::Update.name())?;
                Some(Arc::new((label.clone(), script.text.clone())))
            });
            scripts.extend(script.clone());
        }
        if let Some(deferred) = &mut self.scripting.deferred {
            if !scripts.is_empty() && deferred.len() < MAX_DEFERRED {
                deferred.push(Deferred::Scripts(scripts));
            }
        }
    }

    fn update_events(&mut self, roots: &[Id], skip_roots: bool) {
        self.refresh_script_bounds();
        self.draw_conditioned_sliders();
        if self.scripting.consent != Consent::Allowed
            || !self.construction.has_ggbscripts()
            || self.tool_use.is_some()
        {
            return;
        }
        if let Some(deferred) = &mut self.scripting.deferred {
            let label = |id: Id| self.construction.label(id).to_owned();
            let changed: Vec<String> = roots.iter().copied().map(label).collect();
            let waits = deferred
                .iter()
                .any(|event| matches!(event, Deferred::Update(labels) if *labels == changed));
            if !waits && deferred.len() < MAX_DEFERRED {
                deferred.push(Deferred::Update(changed));
            }
            return;
        }
        for target in self.update_targets(roots, skip_roots) {
            self.dispatch(Event::Update, &target, None, false);
        }
    }

    /// The names of the objects that an update of `roots` tells, in order.
    fn update_targets(&self, roots: &[Id], skip_roots: bool) -> Vec<String> {
        // An object whose visibility condition was updated is told after the
        // boolean (`GeoBoolean.update`).
        let conditioned: Vec<(String, String)> = self
            .log
            .condition_booleans()
            .filter(|(label, _)| {
                self.construction
                    .ggbscript(label, Event::Update.name())
                    .is_some()
            })
            .map(|(label, boolean)| (label.to_owned(), boolean.to_owned()))
            .collect();
        let mut dependents = self.dependent_ids(roots, &mut { MAX_DEPENDENTS });
        if let Some(end) = self.construction.update_ended_at(roots) {
            dependents.retain(|&id| self.construction.is_evaluated_before(id, end));
        }
        let mut told = roots.to_vec();
        let mut work = MAX_COPY_DEPENDENTS;
        for id in dependents {
            self.push_update(id, &mut work, 0, &mut told);
        }
        let mut targets = Vec::new();
        for id in told {
            let target = self.construction.label(id);
            if !skip_roots || !roots.contains(&id) {
                targets.push(target.to_owned());
            }
            for (label, boolean) in &conditioned {
                if boolean == target {
                    targets.push(label.clone());
                }
            }
        }
        targets
    }

    /// The update of the algorithm of `id`, as a part of a cascade. A copy
    /// that `AttachCopyToView` keeps on the screen has a cascade of its own
    /// before that (`AlgoAttachCopyToView.compute`).
    fn push_update(&self, id: Id, work: &mut usize, depth: usize, told: &mut Vec<Id>) {
        if depth < MAX_COPY_DEPTH && *work > 0 && self.construction.copy_updates_itself(id) {
            told.push(id);
            for child in self.dependent_ids(&[id], work) {
                self.push_update(child, work, depth + 1, told);
            }
        }
        told.push(id);
    }

    /// The update event of the free object `id` set again to the value it
    /// has (`updateRepaint` after an input box takes the same text, or a
    /// drag step that keeps a point): its update scripts and those of what
    /// reads it run, and what they change is one undo step.
    pub fn update_unchanged(&mut self, id: Id) {
        if id.index() >= self.construction.len() || self.tool_use_pending() {
            return;
        }
        self.update_unsettled_below(id);
        if !self.scripts_run() {
            return;
        }
        if let Some(deferred) = &mut self.scripting.deferred {
            if deferred.len() < MAX_DEFERRED {
                let label = self.construction.label(id).to_owned();
                deferred.push(Deferred::Again(vec![label]));
            }
            return;
        }
        let group = self.begin_event_group();
        self.fire_update(&[id]);
        self.end_group(group);
    }

    /// The flags of `<scripting>` a file brought (`startScriptingElement`).
    pub(crate) fn take_scripting_flags(&mut self, blocked: bool, disabled: bool) {
        self.scripting.block_updates = blocked;
        self.scripting.disabled = disabled;
    }

    /// The flags of `<scripting>` a saved file has (`App.getScriptingXML`).
    pub(crate) fn scripting_flags(&self) -> (bool, bool) {
        (self.scripting.block_updates, self.scripting.disabled)
    }

    /// Whether the document has scripts that the user allowed.
    pub(crate) fn scripts_run(&self) -> bool {
        self.scripting.consent == Consent::Allowed && self.construction.has_ggbscripts()
    }

    /// Ends the drag in progress, of the object `dragged` when one was
    /// dragged, and runs its drag-end script
    /// (`EuclidianController.wrapMouseReleasedND`). What the script changes is
    /// in no step, except after a drag whose step holds the document.
    pub fn end_drag(&mut self, dragged: Option<Id>, keep_step: bool) {
        let dragged = dragged.filter(|id| id.index() < self.construction.len());
        let scripted = dragged
            .filter(|_| self.scripts_run())
            .map(|id| self.construction.label(id).to_owned())
            .filter(|label| self.construction.ggbscript(label, DRAG_END).is_some());
        let gesture = self.gesture.as_ref();
        let kept = keep_step && !self.lost(gesture.and_then(|g| g.drag.as_ref()));
        let stepped = kept && gesture.is_some_and(|g| g.committed);
        let mut redo = None;
        if kept {
            if let Some(id) = dragged {
                self.keep_dragged(id);
            }
            redo = self.gesture.as_mut().and_then(|g| g.redo.take());
            self.end_gesture();
        } else {
            self.end_gesture_without_step();
        }
        let places = stepped && self.undo.next_undo().is_some_and(|s| s.drag.is_some());
        if scripted.is_none() && !(places && self.scripts_run()) {
            return;
        }
        if !stepped {
            self.leave_out_of_steps();
        }
        self.scripting.redo = redo;
        if let Some(deferred) = &mut self.scripting.deferred {
            if deferred.len() < MAX_DEFERRED {
                deferred.push(Deferred::DragEnd(scripted, places));
            }
            return;
        }
        self.scripting.release = places;
        self.in_last_step(true, |wb| wb.finish_drag(scripted.as_deref(), places));
        self.scripting.release = false;
    }

    fn finish_drag(&mut self, label: Option<&str>, places: bool) {
        if let Some(label) = label {
            self.dispatch(Event::DragEnd, label, None, false);
        }
        if places {
            // the scripts may have moved the dragged object
            self.keep_later_places();
        }
        self.scripting.redo = None;
    }

    /// Runs `change` with its scripts at once and without undo steps.
    pub(super) fn with_scripts_at_once(&mut self, change: impl FnOnce(&mut Self)) {
        let deferred = self.scripting.deferred.take();
        let running = std::mem::replace(&mut self.in_script_group, true);
        change(self);
        self.in_script_group = running;
        self.scripting.checkpoints.clear();
        self.scripting.deferred = deferred;
        self.keep_view_in_last_step();
    }

    /// Runs `events` as a part of the last step, or of what is in no step yet.
    fn in_last_step(&mut self, last: bool, events: impl FnOnce(&mut Self)) {
        if !last || self.in_script_group {
            events(self);
            return;
        }
        self.in_script_group = true;
        let before = (self.version, self.rebuilds);
        events(self);
        self.in_script_group = false;
        self.keep_view_in_last_step();
        let checkpoints = std::mem::take(&mut self.scripting.checkpoints);
        self.record_script_checkpoints(checkpoints, before != (self.version, self.rebuilds));
    }

    /// One animation frame of a document whose scripts run.
    pub(crate) fn animate_with_scripts(&mut self, frame_rate: f64) -> bool {
        let mut moved = Vec::new();
        self.construction
            .animate_each(frame_rate, |id| moved.push(id));
        if moved.is_empty() {
            return false;
        }
        self.settle_output_labels();
        self.version += 1;
        let label = |id: Id| self.construction.label(id).to_owned();
        let moved: Vec<String> = moved.into_iter().map(label).collect();
        self.trace_frame();
        if let Some(deferred) = &mut self.scripting.deferred {
            if deferred.len() < MAX_DEFERRED {
                deferred.push(Deferred::Frame(moved));
            }
        } else {
            self.frame_events(&moved);
        }
        true
    }

    /// The update events of the objects an animation frame moved. What the
    /// scripts of all frames of an animation run change is one undo step,
    /// recorded by the first frame whose scripts change something: undo
    /// gives the document before it, and the animation plays on with a step
    /// for what its scripts change from then on. The frames that follow a
    /// change by hand join the step on top; what those after a drag change is
    /// in no step.
    fn frame_events(&mut self, moved: &[String]) {
        self.scripting.in_frame = true;
        let top = self.start();
        self.fire_update_labels(moved);
        self.finish(top);
        self.scripting.in_frame = false;
        if !self.construction.is_animating() {
            self.forget_frame_step();
        }
    }

    /// Whether the frames of the animation join the undo step on top.
    pub(crate) fn frames_join_a_step(&self) -> bool {
        self.scripting.frame_step
    }

    /// The animation run ended: the next one has a step of its own.
    pub(crate) fn forget_frame_step(&mut self) {
        self.scripting.frame_step = false;
    }

    /// From here to [`Self::run_deferred_scripts`] events wait: a script may
    /// rebuild the construction, and the caller holds object ids.
    pub fn defer_scripts(&mut self) {
        self.scripting.deferred.get_or_insert_with(Vec::new);
    }

    /// Whether events wait for the end of the frame.
    pub fn scripts_wait(&self) -> bool {
        self.scripting.deferred.is_some()
    }

    /// The changes that fired the waiting events are taken back.
    pub(crate) fn forget_deferred_scripts(&mut self) {
        if let Some(deferred) = &mut self.scripting.deferred {
            deferred.clear();
        }
    }

    /// Runs the events that waited. What an update script changes belongs to
    /// the step of the change that fired it; a click is a step of its own.
    pub fn run_deferred_scripts(&mut self) {
        let Some(events) = self.scripting.deferred.take().filter(|e| !e.is_empty()) else {
            return;
        };
        // Every frame of an animation joins the step of its run, and the
        // other events of the window frame are one run.
        let (frames, events): (Vec<_>, Vec<_>) = events
            .into_iter()
            .partition(|event| matches!(event, Deferred::Frame(_)));
        if !events.is_empty() {
            // a change or a drag has recorded its step or is in none yet; a
            // click records its own
            let has = |wanted: fn(&Deferred) -> bool| events.iter().any(wanted);
            let stepped = if has(|e| matches!(e, Deferred::DragEnd(..))) {
                !has(|e| matches!(e, Deferred::Click(..)))
            } else {
                matches!(events[0], Deferred::Update(_) | Deferred::Scripts(_))
            };
            let group = if stepped {
                self.in_script_group = true;
                None
            } else {
                self.begin_group()
            };
            self.scripting.release = has(|e| matches!(e, Deferred::DragEnd(_, true)));
            let top = self.start();
            let before = (self.version, self.rebuilds);
            for event in events {
                match event {
                    Deferred::Update(labels)
                    | Deferred::Again(labels)
                    | Deferred::Frame(labels) => {
                        self.fire_update_labels(&labels);
                    }
                    Deferred::Click(label, argument) => {
                        self.dispatch(Event::Click, &label, argument.as_deref(), false);
                    }
                    Deferred::DragEnd(label, places) => {
                        self.finish_drag(label.as_deref(), places);
                    }
                    Deferred::Scripts(scripts) => {
                        for script in scripts {
                            let (label, text) = &*script;
                            self.deliver(Event::Update, label, text, None, false);
                        }
                    }
                }
            }
            self.finish(top);
            self.scripting.release = false;
            if stepped {
                self.keep_view_in_last_step();
                let checkpoints = std::mem::take(&mut self.scripting.checkpoints);
                self.record_script_checkpoints(
                    checkpoints,
                    before != (self.version, self.rebuilds),
                );
            }
            self.in_script_group = false;
            self.end_group(group);
        }
        for frame in frames {
            if let Deferred::Frame(moved) = frame {
                self.frame_events(&moved);
            }
        }
    }

    /// The labels of the objects that depend on `roots`, in creation order.
    pub(super) fn dependents(&self, roots: &[Id]) -> Vec<String> {
        let label = |id| self.construction.label(id).to_owned();
        let dependents = self.dependent_ids(roots, &mut { MAX_DEPENDENTS });
        dependents.into_iter().map(label).collect()
    }

    fn dependent_ids(&self, roots: &[Id], work: &mut usize) -> Vec<Id> {
        let c = &self.construction;
        let mut seen: BTreeSet<Id> = roots.iter().copied().collect();
        let mut pending = roots.to_vec();
        while let Some(id) = pending.pop() {
            for child in c.direct_dependents(id) {
                if *work == 0 {
                    return Vec::new();
                }
                *work -= 1;
                if seen.insert(child) {
                    pending.push(child);
                }
            }
        }
        seen.into_iter().filter(|id| !roots.contains(id)).collect()
    }

    /// Delivers an event to the script of `target` (`GeoScriptRunner.sendEvent`).
    fn dispatch(&mut self, event: Event, target: &str, argument: Option<&str>, always: bool) {
        // `GeoScriptRunner.sendEvent`
        if self.scripting.consent != Consent::Allowed || self.scripting.disabled {
            return;
        }
        // `GeoElement.setScript` keeps no click script of these objects.
        let id = self.construction.id(target);
        if event == Event::Click && id.is_some_and(|id| !self.takes_click_script(id)) {
            return;
        }
        let Some(text) = self
            .construction
            .ggbscript(target, event.name())
            .map(|script| script.text.clone())
        else {
            return;
        };
        self.deliver(event, target, &text, argument, always);
    }

    /// Runs the script `text` of `target` unless `event` runs none now.
    fn deliver(
        &mut self,
        event: Event,
        target: &str,
        text: &str,
        argument: Option<&str>,
        always: bool,
    ) {
        if self.scripting.consent != Consent::Allowed || self.scripting.disabled {
            return;
        }
        if event.blocked() && self.scripting.block_updates && !always {
            return;
        }
        if self.scripting.in_frame && !self.in_script_group {
            let state = |wb: &Self| (wb.version, wb.rebuilds, wb.camera, wb.undo.depth());
            let before = state(self);
            // a step here would start before the drag and take it back
            let last = self.scripting.frame_step || self.unstored_before.is_some();
            self.in_last_step(last, |wb| wb.run_event(event, target, text, argument));
            // within a drag the step is the one of the drag, which a cancel
            // takes back
            self.scripting.frame_step |= self.gesture.is_none() && state(self) != before;
        } else {
            self.run_event(event, target, text, argument);
        }
    }

    /// Runs the script `text` of `target` for `event`.
    fn run_event(&mut self, event: Event, target: &str, text: &str, argument: Option<&str>) {
        let top = self.start();
        if text.len() > MAX_SCRIPT_BYTES {
            self.fail(event, "the script is too long to run");
        } else if self.enter(target) {
            // A click and what it triggers are one step (`handleClick`).
            let group = self.begin_group();
            // No update script starts while this one runs.
            if event.blocked() {
                self.scripting.block_updates = true;
            }
            let ok = self.run_text(event, text, target, argument);
            self.leave();
            self.end_group(group);
            // A failed one leaves them blocked.
            if event.blocked() {
                self.scripting.block_updates = !ok;
            }
        }
        self.finish(top);
    }

    /// Opens the run of an event, or joins the run in progress.
    fn start(&mut self) -> bool {
        let top = self.scripting.run.is_none();
        if top {
            self.scripting.run = Some(Run {
                depth: 0,
                lines_left: MAX_LINES,
                deadline: geo_kernel::expr::work_done().saturating_add(MAX_WORK),
                errors: Vec::new(),
                stop: false,
            });
        }
        top
    }

    /// Whether a script may start here, within the nesting bound.
    fn enter(&mut self, target: &str) -> bool {
        let Some(run) = self.scripting.run.as_mut() else {
            return false;
        };
        if run.stop {
            return false;
        }
        if run.depth >= MAX_DEPTH {
            run.stop = true;
            let message = format!("scripts nested deeper than {MAX_DEPTH} on `{target}`");
            run.errors.push(message);
            return false;
        }
        run.depth += 1;
        true
    }

    fn leave(&mut self) {
        if let Some(run) = self.scripting.run.as_mut() {
            run.depth -= 1;
        }
    }

    /// Reports a failure of the whole event.
    fn fail(&mut self, event: Event, message: &str) {
        if let Some(run) = self.scripting.run.as_mut() {
            run.stop = true;
            run.errors.push(message.to_owned());
        }
        if event.blocked() {
            self.scripting.block_updates = true;
        }
    }

    /// Closes the run of an event and tells the user what failed.
    fn finish(&mut self, top: bool) {
        if !top {
            return;
        }
        let Some(run) = self.scripting.run.take() else {
            return;
        };
        if !run.errors.is_empty() {
            // Headless clients can consume a notice directly between events.
            if self.notice.is_none() {
                self.scripting.dialogs.clear();
            }
            // One line can report an error plus the event's stopping error.
            // Repeated animation events must not grow the backlog forever.
            let room = (MAX_LINES + MAX_DEPTH + 1).saturating_sub(self.scripting.dialogs.len());
            self.scripting
                .dialogs
                .extend(run.errors.into_iter().take(room));
            self.notice = self.scripting.dialogs.front().cloned();
        }
    }

    /// The next script failure to acknowledge, in execution order.
    pub fn script_error(&self) -> Option<&str> {
        self.scripting.dialogs.front().map(String::as_str)
    }

    /// Advance by one dialog without clearing an unrelated notice.
    pub fn dismiss_script_error(&mut self) {
        if let Some(message) = self.scripting.dialogs.pop_front() {
            if self.notice.as_ref() == Some(&message) {
                self.notice = self.scripting.dialogs.front().cloned();
            }
        }
    }

    /// Charges the lines a change of the whole document costs: one for
    /// every 32 `items` it replays.
    pub(crate) fn charge_items(&mut self, items: usize) -> Result<(), String> {
        let Some(run) = self.scripting.run.as_mut() else {
            return Ok(());
        };
        match run.lines_left.checked_sub(items / 32) {
            Some(left) => run.lines_left = left,
            None => {
                run.stop = true;
                return Err("the scripts of this event exceed their evaluation limit".into());
            }
        }
        Ok(())
    }

    /// Runs `lines`, a command that runs lines of its own (`Repeat`,
    /// `Execute`), one level deeper.
    pub(crate) fn nested(
        &mut self,
        lines: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        if !self.enter("Repeat / Execute") {
            return Err("the event was stopped".into());
        }
        let result = lines(self);
        self.leave();
        result
    }

    /// Charges one script line, within the line and work bounds.
    fn charged_line(&mut self) -> Result<(), String> {
        let Some(run) = self.scripting.run.as_mut() else {
            return Ok(());
        };
        if run.stop {
            return Err("the event was stopped".into());
        }
        if run.lines_left == 0 {
            run.stop = true;
            return Err(format!(
                "a script of this event would run more than {MAX_LINES} lines"
            ));
        }
        if geo_kernel::expr::work_done() > run.deadline {
            run.stop = true;
            return Err("the scripts of this event exceed their evaluation limit".into());
        }
        run.lines_left -= 1;
        Ok(())
    }

    /// Whether the evaluation of the event may still do work, and how much.
    pub(crate) fn work_left(&self) -> Option<u64> {
        let run = self.scripting.run.as_ref()?;
        Some(
            run.deadline
                .saturating_sub(geo_kernel::expr::work_done())
                .max(1),
        )
    }

    /// `GgbScript.run`: the lines of `text` in order. Whether every line ran.
    fn run_text(&mut self, event: Event, text: &str, target: &str, argument: Option<&str>) -> bool {
        let source = if event == Event::Change {
            // GgbScript.substitutePlaceholders uses the field label for
            // %0, then the preprocessed draft and its validity for %1, %2.
            substituted(text, "%0", target).and_then(|source| {
                if !source.contains("%1") && !source.contains("%2") {
                    return Some(source);
                }
                let (content, valid) = self.validate_editor_input(target, argument?).ok()?;
                let expanded = substituted(&source, "%1", &content)?;
                substituted(&expanded, "%2", if valid { "true" } else { "false" })
            })
        } else {
            substituted(text, "%0", argument.unwrap_or(target))
        };
        let Some(source) = source else {
            self.report("the script is too long to run".into());
            if let Some(run) = self.scripting.run.as_mut() {
                run.stop = true;
            }
            return false;
        };
        let mut ok = true;
        let mut lines = source
            .split('\n')
            .map(str::trim)
            .enumerate()
            .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
            .peekable();
        while let Some((index, line)) = lines.next() {
            let result = self.charged_line().and_then(|()| {
                if let Some(result) = self.script_delete_batch(line, &mut lines) {
                    result
                } else {
                    self.script_line(line)
                }
            });
            if let Err(error) = result {
                ok = false;
                let message = crate::errors::polish(&error);
                let line = index + 1;
                let known = [crate::errors::INVALID_INPUT, crate::errors::REPLACE_FAILED];
                self.report(if known.contains(&error.as_str()) {
                    format!("Błąd w skrypcie w wierszu {line} (o nazwie od {target})\n{message}")
                } else {
                    format!("Błąd w skrypcie w wierszu {line} obiektu `{target}`: {message}")
                });
                if self.scripting.run.as_ref().is_some_and(|run| run.stop) {
                    break;
                }
            }
        }
        ok
    }

    /// Consecutive deletes of named objects have no intermediate update events.
    /// Replay their removal once, so surviving algorithms are computed once.
    fn script_delete_batch<'a>(
        &mut self,
        first: &'a str,
        lines: &mut std::iter::Peekable<impl Iterator<Item = (usize, &'a str)>>,
    ) -> Option<Result<(), String>> {
        let first = self.batch_delete_label(first)?;
        self.batch_delete_label(lines.peek()?.1)?;
        let cost = self.construction.len() / 32;
        let available = self.scripting.run.as_ref()?.lines_left.checked_sub(cost)?;
        let additional = available / (1 + cost);
        if additional == 0 {
            return None;
        }
        let mut labels = vec![first];
        for _ in 0..additional.min(63) {
            let Some(label) = lines
                .peek()
                .and_then(|&(_, line)| self.batch_delete_label(line))
            else {
                break;
            };
            lines.next();
            labels.push(label);
        }
        // Keep the per-delete limit. The current size bounds the smaller
        // constructions the individual deletes would have replayed.
        let run = self.scripting.run.as_mut()?;
        run.lines_left -= (1 + cost) * labels.len() - 1;
        Some(
            self.delete_objects(&labels, false)
                .then_some(())
                .ok_or_else(|| "the objects could not be deleted".into()),
        )
    }

    fn batch_delete_label(&self, line: &str) -> Option<String> {
        let (command, args) = call(line)?;
        let [label] = args.as_slice() else {
            return None;
        };
        if !command.eq_ignore_ascii_case("Delete") {
            return None;
        }
        let id = self.construction.id(label)?;
        if id.index() >= self.construction.len() || self.protected(id) || self.holds_fixed_cell(id)
        {
            return None;
        }
        Some((*label).to_owned())
    }

    /// Whether the run of the event was stopped by a bound.
    pub(crate) fn stopped(&self) -> bool {
        self.scripting.run.as_ref().is_some_and(|run| run.stop)
    }

    /// `app.showError` of a command that goes on: the user sees it once
    /// the event is over.
    pub(crate) fn show_error(&mut self, error: &str) {
        self.report(crate::errors::polish(error));
    }

    fn report(&mut self, message: String) {
        let Some(run) = self.scripting.run.as_mut() else {
            return;
        };
        // A repeated failure may include the whole source line. Retain
        // the line and target prefix without copying 64 KiB per iteration.
        let mut message = message;
        if message.len() > 4096 {
            message.truncate(message.floor_char_boundary(4096));
            message.push('…');
            message.shrink_to_fit();
        }
        run.errors.push(message);
    }

    /// One script line (`processAlgebraCommandNoExceptionHandling` with the
    /// script's lookup): a scripting command of the table, else a
    /// construction line as the input bar runs it.
    fn script_line(&mut self, line: &str) -> Result<(), String> {
        let error = self.exception_of(&super::normalize(line));
        self.reporting_exceptions(error, |w| w.run_script_line(line))
    }

    fn run_script_line(&mut self, line: &str) -> Result<(), String> {
        let (body, _) = split_comment(line);
        let line = self.with_time(body.trim().to_owned())?;
        let line = line.as_str();
        if line.is_empty() {
            return Ok(());
        }
        if let Some((name, arguments)) = call(line) {
            if name.eq_ignore_ascii_case("If") && commands::if_action::matches(&arguments, 0) {
                return commands::if_action::run(self, &arguments);
            }
            if let Some(command) = commands::lookup(name) {
                if !commands::computed(name, &arguments) {
                    return (command.run)(self, &arguments);
                }
            }
        }
        self.define(line)?;
        let fills = |line: &str| geo_kernel::spreadsheet::is_fill_line(line);
        if self
            .plain_fill_line(line)
            .map_or(fills(line), |line| fills(&line))
            && geo_kernel::spreadsheet::last_fill_stores_undo()
        {
            self.keep_command_checkpoint();
        }
        Ok(())
    }

    /// Runs a command that is an argument of another one (`If`). Its result
    /// has no label until that one ends: the step that the copy of a
    /// function stores is a file without the copy.
    fn script_argument(&mut self, line: &str) -> Result<(), String> {
        let copies =
            call(line).is_some_and(|(name, _)| name.eq_ignore_ascii_case("CopyFreeObject"));
        let before = (copies && self.scripting.typed_line).then(|| {
            let mut before = self.state(self.copy(&self.log));
            self.write_decor(&mut before);
            before
        });
        let stored = self.scripting.checkpoints.len();
        self.script_line(line)?;
        if let Some((before, step)) = before.zip(self.scripting.checkpoints.get_mut(stored)) {
            step.before = before;
        }
        Ok(())
    }

    /// A construction line of a script: a bare definition gets the next
    /// free label (`Workbench::run_line`), without the input history. A
    /// command the table constructs itself (`CopyFreeObject`) runs there.
    pub(crate) fn define(&mut self, line: &str) -> Result<(), String> {
        let line = super::normalize(line);
        if line.is_empty() || self.construction.id(&line).is_some() {
            return Ok(());
        }
        if let Some(result) = commands::construct(self, &line) {
            return result;
        }
        self.run_definition(line)
    }

    /// A construction line that the kernel makes.
    fn run_definition(&mut self, line: String) -> Result<(), String> {
        if let Some((name, rhs)) = line
            .split_once('=')
            .filter(|(_, rhs)| !rhs.starts_with('='))
        {
            let name = name.trim();
            let rhs = rhs.trim();
            let c = &self.construction;
            if let Some(id) = c.resolve_label(name).filter(|&id| {
                matches!(
                    c.kind(id),
                    geo_kernel::Kind::Number | geo_kernel::Kind::Angle | geo_kernel::Kind::Boolean
                ) && (c.def(id).is_free() || c.reads(id).is_empty())
                    && !matches!(geo_kernel::script::split_call(rhs), Some(("Slider", _)))
            }) {
                if geo_kernel::expr::expression_names(rhs)
                    .into_iter()
                    .any(|dependency| c.resolve_label(dependency) == Some(id))
                {
                    // `Construction.replace` assigns the computed value to an
                    // independent number or Boolean the new definition reads.
                    let label = c.label(id).to_owned();
                    return self.set_value(&label, rhs);
                }
            }
        }
        self.run_labeled_definition(line)
    }

    /// Runs `line`, with a label when it has none.
    fn run_labeled_definition(&mut self, line: String) -> Result<(), String> {
        let bare = self.is_bare(&line);
        let line = self.with_label(line);
        // GgbScript submits each definition through the algebra processor.
        // As in the input bar, a change of algorithm can require rebuilding
        // the journal. Keep the rebuild inside the click's undo group.
        let lines = std::slice::from_ref(&line);
        if let Err(error) = self.exec_lines_for_control(lines, false, None, bare) {
            if !Self::requires_redefinition_replay(&error) && self.kept_chart(&line).is_none() {
                return Err(error);
            }
            self.charge_items(self.construction.len())?;
            let replaced = self.replaced_with_dependents(&line);
            self.redefine_by_replay(&line, error)?;
            self.after_replace(replaced);
        }
        Ok(())
    }

    /// `Construction.replace` releases the old sides before assigning the
    /// new algorithm's outputs. Reserve names against the entire live
    /// document, including objects after this entry in construction order.
    pub(super) fn script_polygon_replacement(
        &self,
        target: Id,
        line: &str,
    ) -> Result<Option<String>, String> {
        use geo_kernel::algo::polygon::PolygonDef;
        use geo_kernel::Def;
        let c = &self.construction;
        if !self.in_script_group || self.scripting.run.is_none() || c.kind(target) != Kind::Polygon
        {
            return Ok(None);
        }
        let label = c.label(target);
        let Some((_, outputs)) = self.log.define_entry(label) else {
            return Ok(None);
        };
        if outputs.first().map(String::as_str) != Some(label)
            || outputs.len() < 2
            || outputs[1..]
                .iter()
                .any(|name| c.id(name).is_none_or(|id| c.kind(id) != Kind::Segment))
        {
            return Ok(None);
        }
        let Some((command, args)) = line.split_once('=').and_then(|(_, rhs)| call(rhs.trim()))
        else {
            return Ok(None);
        };
        let mut polygon = String::new();
        let count = match command {
            "Polygon"
                if args.len() >= 3
                    && args
                        .iter()
                        .all(|arg| c.id(arg).is_some_and(|id| c.kind(id) == Kind::Point)) =>
            {
                polygon = args.join(", ");
                args.len()
            }
            "Rotate" if matches!(args.len(), 2 | 3) => {
                // Transform.transformPoly builds the polygon from the
                // images of these vertices. Changing the source polygon's
                // vertex count later does not change this list of images.
                let Some(Def::Polygon(PolygonDef::Polygon(vertices))) =
                    c.id(args[0]).map(|id| c.def(id))
                else {
                    return Ok(None);
                };
                let vertices = c.list(vertices);
                let rest = args[1..].join(", ");
                for &vertex in vertices {
                    let name = c.label(vertex);
                    if name.starts_with('\0') {
                        return Ok(None);
                    }
                    if !polygon.is_empty() {
                        polygon.push_str(", ");
                    }
                    polygon.push_str(&format!("$arg(Rotate({name}, {rest}))"));
                    if polygon.len() > MAX_SCRIPT_BYTES {
                        return Err("the script is too long to run".into());
                    }
                }
                vertices.len()
            }
            _ => return Ok(None),
        };
        let released: BTreeSet<_> = outputs[1..].iter().map(String::as_str).collect();
        let sides = crate::labels::free_segment_labels(|name| {
            !released.contains(name) && c.id(name).is_some()
        });
        let mut names = label.to_owned();
        for side in sides.take(count) {
            names.push_str(", ");
            names.push_str(&side);
        }
        let definition = format!("{{{names}}} = Polygon({polygon})");
        if definition.len() > MAX_SCRIPT_BYTES {
            return Err("the script is too long to run".into());
        }
        Ok(Some(definition))
    }

    /// `CmdRename`: the object gets the label the text names. The journal
    /// is written again with the new name everywhere and replayed, so the
    /// construction, the saved file and undo all use it
    /// (`GeoElement.rename`). The scripts keep their text: the reference
    /// renames in them only when it pastes a copy.
    pub(crate) fn rename(&mut self, label: &str, text: &str) -> Result<(), String> {
        // `parseLabel`: the surrounding space is cut, and anything after a space.
        let new = text.split_whitespace().next().unwrap_or_default();
        let valid =
            geo_kernel::script::assignment_label(&format!("{new} = 1")).is_some_and(|l| l == new);
        if !valid {
            return Err(format!("`{text}` is not a valid object name"));
        }
        if new == label {
            return Ok(());
        }
        // `LabelManager.isValidLabel`: the name is free and the kernel takes it.
        if self.construction.id(new).is_some() {
            return Err(format!("object `{new}` already exists"));
        }
        let at = self.construction.checkpoint();
        let accepted = geo_kernel::script::exec(&mut self.construction, &format!("{new} = 1"));
        let _ = self.construction.rollback(at);
        self.construction.take_look_requests();
        accepted?;
        self.charge_items(self.construction.len())?;
        self.rename_all(&[(label.to_owned(), new.to_owned())], Some((label, new)))?;
        // The new name comes with an `updateCascade`.
        if let Some(id) = self.construction.id(new) {
            self.construction.settle_tangents(id);
        }
        Ok(())
    }

    pub(super) fn rename_presentation(
        &mut self,
        pairs: &[(String, String)],
        styles: &mut super::FileObjectStyles,
    ) {
        let presentation = std::sync::Arc::make_mut(&mut self.label_presentation);
        let styles = std::sync::Arc::make_mut(styles);
        for (label, new) in pairs {
            let (label, new) = (label.as_str(), new.as_str());
            if let Some(offset) = presentation.offsets.remove(label) {
                presentation.offsets.insert(new.to_owned(), offset);
            }
            if let Some(animation) = presentation.slider_animation.remove(label) {
                presentation
                    .slider_animation
                    .insert(new.to_owned(), animation);
            }
            if self.fresh_in_first_view.remove(label) {
                self.fresh_in_first_view.insert(new.to_owned());
            }
            if let Some(style) = styles.remove(label) {
                styles.insert(std::sync::Arc::from(new), style);
            }
        }
        // Saved anchors and vertical steps name their inputs by the new labels.
        let names = crate::scriptlog::last_names(pairs);
        let renamed =
            |text: &str| crate::scriptlog::rename_words(text, &|name| names.get(name).copied());
        // So do the step and the speed of the sliders of a file.
        for animation in presentation.slider_animation.values_mut() {
            let texts = [&mut animation.step, &mut animation.speed];
            for text in texts.into_iter().flatten() {
                *text = renamed(text);
            }
        }
        for style in styles.values_mut() {
            let tags = style.preserved.as_ref();
            if tags.is_some_and(|tags| tags.names_point_reference(|text| renamed(text) != text)) {
                if let Some(tags) = &mut std::sync::Arc::make_mut(style).preserved {
                    tags.rename_point_references(|text| Some(renamed(text)));
                }
            }
        }
    }

    /// Gives every object of `pairs` its new label at once, as `rename`
    /// does, with one replay. The new labels are free. When the replay
    /// fails, nothing changes.
    pub(crate) fn rename_all(
        &mut self,
        pairs: &[(String, String)],
        turtle: Option<(&str, &str)>,
    ) -> Result<(), String> {
        self.settle_output_labels();
        let mut log = self
            .copy(&self.log)
            .ready_for_renames(&self.construction, pairs);
        for (label, new) in pairs {
            log = log.renamed(&self.construction, label, new)?;
        }
        self.check_awaited_labels(&log, pairs)?;
        // What the document keeps by label follows the object.
        let selected = self
            .selected
            .filter(|id| id.index() < self.construction.len())
            .map(|id| self.construction.label(id).to_owned());
        let kept = (
            self.label_presentation.clone(),
            self.fresh_in_first_view.clone(),
        );
        let mut styles = self.file_object_styles.clone();
        self.rename_presentation(pairs, &mut styles);
        // a rename inside a drag keeps it: the drag is one undo step
        let gesture = self.gesture.take();
        let step = self.construction.step();
        let mut stopped = self.construction.stopped_values();
        stopped.rename(pairs);
        let restored = self.restore_renamed(log, false, Some(styles), pairs, turtle);
        self.gesture = gesture;
        if let Err(error) = restored {
            (self.label_presentation, self.fresh_in_first_view) = kept;
            return Err(error);
        }
        self.follow_renames(pairs);
        if let Some(name) = &mut self.scripting.editing {
            if let Some((_, new)) = pairs.iter().find(|(old, _)| old == name) {
                name.clone_from(new);
            }
        }
        self.construction.restore_stopped_values(&stopped);
        self.construction.go_to_step(step);
        if let Some(selected) = selected {
            let name = pairs
                .iter()
                .find(|(label, _)| *label == selected)
                .map_or(selected.as_str(), |(_, new)| new.as_str());
            self.selected = self.construction.id(name);
        }
        Ok(())
    }

    /// One allowance covers the entire tree, including temporary objects.
    /// Accumulate the item charge across short sublists before rounding.
    fn with_copy_buffer(
        &mut self,
        write: impl FnOnce(&mut Self, &mut CopyBuffer) -> Result<(), String>,
    ) -> Result<String, String> {
        let mut copy = CopyBuffer {
            text: String::new(),
            items: 0,
            lines: self
                .scripting
                .run
                .as_ref()
                .map_or(MAX_LINES, |run| run.lines_left),
        };
        let result = write(self, &mut copy);
        self.charge_items(copy.items)?;
        result.map(|()| copy.text)
    }

    /// Inline geometry has no object id after argument evaluation rolls back.
    /// Freeze each such member while its temporary object still exists.
    fn freeze_copy_argument(
        &mut self,
        source: &str,
        value: &Arg,
        depth: usize,
        copy: &mut CopyBuffer,
    ) -> Result<(), String> {
        if depth >= MAX_DEPTH {
            return Err("the list to copy is too deeply nested".into());
        }
        match value {
            Arg::Unnamed(_) => {
                self.with_temporary(source, |c, id, _| copy.item(c, &Arg::Object(id), depth))?
            }
            Arg::List(items) if needs_copy_checkpoint(value) => {
                let sources = source
                    .strip_prefix('{')
                    .and_then(|s| s.strip_suffix('}'))
                    .and_then(split_arguments)
                    .filter(|sources| sources.len() == items.len())
                    .ok_or("the list cannot be copied")?;
                copy.list(items.len(), |copy, k| {
                    self.freeze_copy_argument(sources[k], &items[k], depth + 1, copy)
                })
            }
            _ => copy.item(&self.construction, value, depth),
        }
    }

    /// `CmdCopyFreeObject`: a free object with the value of `source`, under
    /// `label` or the next free label of its kind.
    pub(crate) fn copy_free_object(
        &mut self,
        label: Option<&str>,
        source: &str,
    ) -> Result<(), String> {
        // `deepCopyGeo` of a polygon, also one given inline, is the number
        // of its area at the time of the copy (`spreadsheet-inputcopypolygon`).
        let area = match self.read_for_copy(source) {
            Ok(Arg::Object(id)) if self.construction.kind(id) == Kind::Polygon => {
                Ok(polygon_area(&self.construction, id, 0))
            }
            Ok(Arg::Object(id)) => Err(id),
            Ok(value @ (Arg::Point(..) | Arg::Vector(..))) => {
                let (kind, command, x, y) = match value {
                    Arg::Point(x, y) => (Kind::Point, "$point", x, y),
                    Arg::Vector(x, y) => (Kind::Vector, "$vector", x, y),
                    _ => unreachable!(),
                };
                let label = label.map(str::to_owned).unwrap_or_else(|| {
                    crate::labels::next_label(kind, |l| self.construction.id(l).is_some())
                });
                return self.run_labeled_definition(format!("{label} = {command}({x}, {y})"));
            }
            Ok(value @ Arg::List(_)) if needs_copy_checkpoint(&value) => {
                let label = label.map(str::to_owned).unwrap_or_else(|| {
                    crate::labels::next_label(Kind::List, |l| self.construction.id(l).is_some())
                });
                let line = self.with_copy_buffer(|w, copy| {
                    copy.push(&format!("{label} = "))?;
                    w.freeze_copy_argument(source, &value, 0, copy)
                })?;
                return self.run_labeled_definition(line);
            }
            _ => {
                let mut function = false;
                let line = self.with_copy_buffer(|w, copy| {
                    w.with_temporary(source, |c, id, _| {
                        let kind = if c.kind(id) == Kind::Polygon {
                            Kind::Number
                        } else {
                            c.kind(id)
                        };
                        let label = label.map(str::to_owned).unwrap_or_else(|| {
                            crate::labels::next_label(kind, |l| c.id(l).is_some())
                        });
                        if matches!(kind, Kind::Function | Kind::FunctionNVar) {
                            let variables = c.function_variable(id).unwrap_or("x");
                            let body = c
                                .template_value_string(id, ValueTemplate::Xml)
                                .ok_or("the function cannot be copied")?;
                            function = true;
                            copy.push(&format!("{label}({variables}) = {body}"))
                        } else if kind == Kind::List && c.value(id).is_defined() {
                            copy.push(&format!("{label} = "))?;
                            copy.item(c, &Arg::Object(id), 0)
                        } else {
                            let (sign, value) = frozen_geometry(c, id)?;
                            copy.push(&format!("{label} {sign} {value}"))
                        }
                    })?
                })?;
                self.run_labeled_definition(line)?;
                if function {
                    self.keep_command_checkpoint();
                }
                return Ok(());
            }
        };
        let id = match area {
            Err(id) => id,
            Ok(area) => {
                let area = area.ok_or("the polygon cannot be copied")?;
                let label = match label {
                    Some(label) => label.trim().to_owned(),
                    None => crate::labels::next_label(Kind::Number, |l| {
                        self.construction.id(l).is_some()
                    }),
                };
                return self.run_labeled_definition(format!("{label} = {}", copy_number(area)));
            }
        };
        let source_label = self.construction.label(id).to_owned();
        let kind = self.construction.kind(id);
        let is_turtle = self.construction.turtle(id).is_some();
        let label = match label {
            Some(label) => label.trim().to_owned(),
            None => crate::labels::next_label(kind, |l| self.construction.id(l).is_some()),
        };
        let point_label = geo_kernel::script::is_vector_label(&label);
        let value = self.read(&source_label)?;
        let line = match (kind, &value) {
            // the copy of a turtle has no coordinates
            (Kind::Point, _) if is_turtle => format!("{label} = $point(?, ?)"),
            (Kind::Point, value) => {
                let (x, y) = value
                    .coordinates(&self.construction)
                    .unwrap_or((f64::NAN, f64::NAN));
                let [x, y] = [x, y].map(copy_number);
                if point_label {
                    format!("{label} = $point({x}, {y})")
                } else {
                    format!("{label} = ({x}, {y})")
                }
            }
            (Kind::Vector, value) => {
                let (x, y) = value
                    .coordinates(&self.construction)
                    .unwrap_or((f64::NAN, f64::NAN));
                let [x, y] = [x, y].map(copy_number);
                format!("{label} = $vector({x}, {y})")
            }
            (Kind::Number | Kind::Angle, value) => {
                let v = copy_number(value.number(&self.construction).unwrap_or(f64::NAN));
                if kind == Kind::Angle {
                    format!("{label} = ({v}) rad")
                } else {
                    format!("{label} = {v}")
                }
            }
            (Kind::Boolean, value) => format!(
                "{label} = {}",
                value.boolean(&self.construction).unwrap_or(false)
            ),
            (Kind::Text, value) => {
                let text = value
                    .text(&self.construction)
                    .ok_or("a dependent text cannot be copied")?;
                format!("{label} = {}", geo_kernel::script::text::literal(&text))
            }
            (Kind::List, _) => self.with_copy_buffer(|w, copy| {
                copy.push(&format!("{label} = "))?;
                let c = &w.construction;
                let list = c.elements(id).ok_or("the list cannot be copied")?;
                copy.list(list.len(), |copy, k| {
                    // A named list copies a function as the tree of its value,
                    // unless it is constant and needs ParseToFunction.
                    if let Some(member) = list
                        .object(k)
                        .filter(|m| matches!(c.kind(*m), Kind::Function | Kind::FunctionNVar))
                    {
                        let text = c
                            .template_value_string(member, ValueTemplate::Xml)
                            .filter(|text| reads_variables(text, c.kind(member)))
                            .map_or_else(|| copy_free_list_item(c, &Arg::Object(member)), Ok)?;
                        return copy.push(&text);
                    }
                    copy.member(c, list, k, 1)
                })
            })?,
            (Kind::Function | Kind::FunctionNVar, _) => {
                let c = &self.construction;
                let variables = c.function_variable(id).unwrap_or("x");
                let rhs = c
                    .template_value_string(id, ValueTemplate::Xml)
                    .ok_or("the function cannot be copied")?;
                format!("{label}({variables}) = {rhs}")
            }
            _ => {
                let (sign, value) = frozen_geometry(&self.construction, id)?;
                format!("{label} {sign} {value}")
            }
        };
        let drawing = self.construction.drawing_style(id);
        let source = self.exported_style(&source_label).unwrap_or_default();
        let appearance = self.construction.appearance(id).clone();
        self.run_labeled_definition(line)?;
        let target = self.construction.id(&label).ok_or("the copy is missing")?;
        self.edit_drawing(target, |style| {
            style.color = drawing.color.or(source.color);
            style.layer = drawing.layer;
            style.line_thickness = drawing.line_thickness;
            style.show_label = drawing.show_label;
            style.label_edited = true;
        })?;
        self.edit_appearance(target, |style| {
            style.label_mode = source.label_mode;
            style.fill_opacity = source.alpha;
            style.fill = appearance.fill;
            style.tooltip = appearance.tooltip;
            style.line_type = source.line.map(|line| line.kind);
            style.line_opacity = source.line.and_then(|line| line.opacity);
            style.decoration = appearance.decoration;
            style.point_style = source.point_style;
            style.point_size = source.point_size;
            style.text_background = source.background;
            style.fixed = appearance.fixed;
            style.auxiliary = appearance.auxiliary;
            style.selection_allowed = appearance.selection_allowed;
            if matches!(kind, Kind::Button | Kind::InputBox) {
                style.label_offset = appearance.label_offset;
            }
        })?;
        if matches!(kind, Kind::Function | Kind::FunctionNVar) {
            self.keep_command_checkpoint();
        }
        Ok(())
    }
}

fn needs_copy_checkpoint(value: &Arg) -> bool {
    match value {
        Arg::Unnamed(Kind::List | Kind::PieChart | Kind::Arc | Kind::Sector | Kind::Locus) => true,
        Arg::List(items) => items.iter().any(needs_copy_checkpoint),
        _ => false,
    }
}

fn copy_number(value: f64) -> String {
    if value.is_nan() {
        "?".into()
    } else if value.is_infinite() {
        if value.is_sign_positive() {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into()
    } else {
        value.to_string()
    }
}

fn frozen_geometry(c: &geo_kernel::Construction, id: Id) -> Result<(&'static str, String), String> {
    let kind = c.kind(id);
    let out = match c.value(id) {
        Value::Point { x, y } => format!("$point({x}, {y})"),
        Value::Vector { x, y } => format!("$vector({x}, {y})"),
        Value::Number(value) | Value::Polygon { area: value } => copy_number(value),
        Value::Bool(value) => value.to_string(),
        Value::Segment { x1, y1, x2, y2 } => format!("Segment(({x1}, {y1}), ({x2}, {y2}))"),
        Value::Ray { x, y, a, b, .. } => format!("Ray(({x}, {y}), Vector(({b}, {})))", -a),
        Value::Line { a, b, c } => return Ok((":", format!("({a}) x + ({b}) y = {}", -c))),
        Value::Circle { cx, cy, r } => format!("Circle(({cx}, {cy}), {r})"),
        Value::Button => "$button(_)".into(),
        Value::InputBox => "$inputBox(, _)".into(),
        Value::PolyLine { .. } => {
            let points = c
                .vertices(id)
                .map(|point| point.map_or_else(|| "(?, ?)".into(), |(x, y)| format!("({x}, {y})")))
                .collect::<Vec<_>>()
                .join(", ");
            format!("PolyLine({{{points}}})")
        }
        Value::Conic { .. } => {
            let [a, b, d, h, u, v] = c.conic(id).ok_or("the conic cannot be copied")?.matrix;
            format!(
                "Conic({{{a}, {b}, {d}, {}, {}, {}}})",
                2.0 * h,
                2.0 * u,
                2.0 * v
            )
        }
        Value::Curve { start, end } => {
            let text = c
                .template_value_string(id, ValueTemplate::Xml)
                .ok_or("the curve cannot be copied")?;
            let call = format!("Curve{text}");
            let (_, coords) =
                geo_kernel::script::split_call(&call).ok_or("the curve has no coordinates")?;
            let [x, y] = coords.as_slice() else {
                return Err("the curve has no coordinates".into());
            };
            let variable = c.curve_parameter(id).unwrap_or("t");
            format!("Curve({x}, {y}, {variable}, {start}, {end})")
        }
        Value::Undefined if kind == Kind::Point => "$point(?, ?)".into(),
        Value::Undefined if kind == Kind::Vector => "$vector(?, ?)".into(),
        Value::Undefined if matches!(kind, Kind::Number | Kind::Polygon) => "?".into(),
        Value::Undefined if kind == Kind::Circle => "Circle((0, 0), ?)".into(),
        Value::Undefined if kind == Kind::Segment => "Segment((?, ?), (?, ?))".into(),
        Value::Undefined if kind == Kind::List => "If(false, {})".into(),
        _ if matches!(kind, Kind::Arc | Kind::Sector) => c
            .arc(id)
            .map(|part| part.frozen_definition())
            .ok_or("the conic part cannot be copied")?,
        _ if kind == Kind::Locus => c
            .locus(id)
            .map(geo_kernel::LocusData::frozen_definition)
            .ok_or("the locus cannot be copied")?,
        _ if kind == Kind::PieChart => geo_kernel::algo::charts::pie_copy_definition(c, id)
            .unwrap_or_else(|| "PieChart({})".to_owned()),
        _ if kind == Kind::PenStroke => c
            .stroke(id)
            .map(geo_kernel::algo::stroke::saved_definition)
            .ok_or("the stroke cannot be copied")?,
        _ if kind == Kind::ImplicitCurve => {
            let equation = c
                .template_value_string(id, ValueTemplate::Xml)
                .ok_or("the implicit curve cannot be copied")?;
            return Ok((":", equation));
        }
        _ if kind == Kind::Image => {
            use geo_kernel::kernel::image::{ImageCorner, ImagePlacement};
            let image = c.image(id).ok_or("the image cannot be copied")?;
            let placement = match image.placement {
                ImagePlacement::Screen(xy) => ImagePlacement::Screen(xy),
                ImagePlacement::World {
                    corners,
                    centered,
                    screen_coords,
                } => {
                    let mut frozen = [None; 3];
                    for (to, from) in frozen.iter_mut().zip(corners) {
                        *to = match from {
                            Some(ImageCorner::Point(point)) => match c.value(point) {
                                Value::Point { x, y } => Some(ImageCorner::Coordinates([x, y])),
                                _ => return Err("the image anchor is undefined".into()),
                            },
                            Some(ImageCorner::Coordinates(xy)) => {
                                Some(ImageCorner::Coordinates(xy))
                            }
                            None => None,
                        };
                    }
                    ImagePlacement::World {
                        corners: frozen,
                        centered,
                        screen_coords,
                    }
                }
            };
            geo_kernel::script::image::definition(&image.name, placement, image.style)
        }
        _ if kind == Kind::Text => {
            geo_kernel::script::text::literal(c.text(id).unwrap_or_default())
        }
        _ => return Err(format!("a {kind} cannot be copied as a free object")),
    };
    Ok(("=", out))
}

/// Stream list definitions into one bounded buffer. Check the allowance
/// before expanding any member, including lists held by reference.
struct CopyBuffer {
    text: String,
    items: usize,
    lines: usize,
}

impl CopyBuffer {
    fn push(&mut self, text: &str) -> Result<(), String> {
        if text.len() > MAX_SCRIPT_BYTES - self.text.len() {
            return Err("the script is too long to run".into());
        }
        self.text.push_str(text);
        Ok(())
    }

    fn list(
        &mut self,
        len: usize,
        mut write: impl FnMut(&mut Self, usize) -> Result<(), String>,
    ) -> Result<(), String> {
        self.items = self.items.saturating_add(len);
        if self.items / 32 > self.lines {
            return Err("the scripts of this event exceed their evaluation limit".into());
        }
        // Two braces and at least one byte per item with comma-space separators.
        if len.saturating_mul(3).max(2) > MAX_SCRIPT_BYTES - self.text.len() {
            return Err("the script is too long to run".into());
        }
        self.push("{")?;
        for k in 0..len {
            if k != 0 {
                self.push(", ")?;
            }
            write(self, k)?;
        }
        self.push("}")
    }

    fn member(
        &mut self,
        c: &geo_kernel::Construction,
        list: geo_kernel::expr::List<'_>,
        k: usize,
        depth: usize,
    ) -> Result<(), String> {
        if depth >= MAX_DEPTH {
            return Err("the list to copy is too deeply nested".into());
        }
        if let Some(geo_kernel::expr::Element::List(nested)) = list.get(k) {
            return self.list(nested.len(), |copy, j| copy.member(c, nested, j, depth + 1));
        }
        self.item(c, &args::element(&list, k, depth), depth)
    }

    fn item(
        &mut self,
        c: &geo_kernel::Construction,
        item: &Arg,
        depth: usize,
    ) -> Result<(), String> {
        if depth >= MAX_DEPTH {
            return Err("the list to copy is too deeply nested".into());
        }
        if let Arg::List(items) = item {
            return self.list(items.len(), |copy, k| copy.item(c, &items[k], depth + 1));
        }
        if let Arg::Object(id) = *item {
            if let Some(list) = c.elements(id).filter(|_| c.kind(id) == Kind::List) {
                return self.list(list.len(), |copy, k| copy.member(c, list, k, depth + 1));
            }
            if let Some(locus) = c.locus(id) {
                // Even a zero coordinate needs one digit and a separator.
                if locus.points.len().saturating_mul(9) > MAX_SCRIPT_BYTES - self.text.len() {
                    return Err("the script is too long to run".into());
                }
            }
        }
        self.push(&frozen_scalar(c, item)?)
    }
}

fn frozen_scalar(c: &geo_kernel::Construction, item: &Arg) -> Result<String, String> {
    if let Arg::Object(id) = *item {
        match c.value(id) {
            Value::Point { x, y } => return Ok(format!("({x}, {y})")),
            Value::Vector { x, y } => return Ok(format!("Vector(({x}, {y}))")),
            Value::Line { a, b, c } => {
                let (x, y) = if a.abs() > b.abs() {
                    (-c / a, 0.0)
                } else {
                    (0.0, -c / b)
                };
                return Ok(format!("Line(({x}, {y}), Vector(({b}, {})))", -a));
            }
            _ => {}
        }
        if matches!(c.kind(id), Kind::Function | Kind::FunctionNVar) {
            let body = c
                .template_value_string(id, ValueTemplate::Xml)
                .ok_or("the function cannot be copied")?;
            let body = geo_kernel::script::text::literal(&body);
            return if let Some(vars) = c.function_variable(id).filter(|vars| *vars != "x") {
                let vars = vars
                    .split(',')
                    .map(|var| geo_kernel::script::text::literal(var.trim()))
                    .collect::<Vec<_>>()
                    .join(", ");
                Ok(format!("ParseToFunction({body}, {{{vars}}})"))
            } else {
                Ok(format!("ParseToFunction({body})"))
            };
        }
        return frozen_geometry(c, id).map(|(_, value)| value);
    }
    item.definition_text(c)
}

/// `GeoList.deepCopyGeo` copies the value expression of a function element
/// with its dependencies substituted, including a constant function.
fn copy_free_list_item(c: &geo_kernel::Construction, item: &Arg) -> Result<String, String> {
    use geo_kernel::kernel::text::ValueTemplate;
    let Arg::Object(id) = *item else {
        return item.definition_text(c);
    };
    match (c.kind(id), c.function_variable(id)) {
        (Kind::Function, Some("x")) => {
            let body = c
                .template_value_string(id, ValueTemplate::Xml)
                .ok_or("the function cannot be copied")?;
            Ok(format!(
                "ParseToFunction({})",
                geo_kernel::script::text::literal(&body)
            ))
        }
        _ => item.definition_text(c),
    }
}

/// The area of a polygon; `None` for any other object.
fn polygon_area(c: &geo_kernel::Construction, id: Id, _: usize) -> Option<f64> {
    match c.value(id) {
        Value::Polygon { area } if c.kind(id) == Kind::Polygon => Some(area),
        _ => None,
    }
}

/// Whether the value text of a copied function names its variables, so that
/// it reads again as a function: `x`, or `x` and `y`.
fn reads_variables(text: &str, kind: Kind) -> bool {
    let names = |name: &str| {
        text.split(|ch: char| !ch.is_alphanumeric() && ch != '_')
            .any(|word| word == name)
    };
    names("x") && (kind == Kind::Function || names("y"))
}

/// `text` with every `mark` replaced by `argument`; `None` past
/// [`MAX_SCRIPT_BYTES`].
pub(crate) fn substituted(text: &str, mark: &str, argument: &str) -> Option<String> {
    let grown = text
        .matches(mark)
        .count()
        .checked_mul(argument.len())?
        .checked_add(text.len())?;
    (grown <= MAX_SCRIPT_BYTES).then(|| text.replace(mark, argument))
}

/// `Name(arguments)` or the legacy `Name[arguments]`: the name and the
/// trimmed arguments. `None` for anything else.
fn call(line: &str) -> Option<(&str, Vec<&str>)> {
    if line.starts_with('(') || line.starts_with('{') {
        return None;
    }
    let open = line.find(['(', '['])?;
    let inner = line.get(open + 1..line.len().checked_sub(1)?)?;
    let closed = match line.as_bytes()[open] {
        b'(' => line.ends_with(')'),
        _ => line.ends_with(']'),
    };
    let name = line[..open].trim();
    if !closed || name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    split_arguments(inner).map(|arguments| (name, arguments))
}

/// The arguments of a call, split at the commas outside brackets and strings.
fn split_arguments(inner: &str) -> Option<Vec<&str>> {
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    let mut arguments = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in inner.char_indices() {
        if escaped {
            escaped = false;
        } else if quoted && ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
        } else if quoted {
            continue;
        } else {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.checked_sub(1)?,
                ',' if depth == 0 => {
                    arguments.push(inner[start..index].trim());
                    start = index + 1;
                }
                _ => {}
            }
        }
    }
    if depth != 0 || quoted {
        return None;
    }
    arguments.push(inner[start..].trim());
    Some(arguments)
}
