// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/plugin/script/GgbScript.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/GeoScriptRunner.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/script/ScriptErrorHandler.java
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
//! the block, also the one of a script that is still running.
//!
//! A script must end: a text longer than [`MAX_SCRIPT_BYTES`] does not run,
//! one event runs at most [`MAX_LINES`] lines, nests at most [`MAX_DEPTH`]
//! scripts and evaluates at most [`MAX_WORK`]. Past a bound the run stops
//! with an error, and what ran so far stays journaled.

mod args;
mod commands;
#[cfg(test)]
mod tests;

use super::{UndoState, Workbench};
use args::Arg;
use geo_kernel::kernel::control::{CLICK, GGBSCRIPT, UPDATE};
use geo_kernel::script::saved::Property;
use geo_kernel::script::split_comment;
use geo_kernel::{Id, Kind, Value};
use std::collections::BTreeSet;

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
/// The errors one event reports; the rest is counted.
const MAX_REPORTED: usize = 4;
/// The dependencies a change may follow to find the objects to update.
const MAX_DEPENDENTS: usize = 1 << 20;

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
}

impl Event {
    fn name(self) -> &'static str {
        match self {
            Self::Click => CLICK,
            Self::Update => UPDATE,
        }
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
    more: usize,
    /// A bound was crossed: nothing more runs in this event.
    stop: bool,
}

/// The scripting state of a document.
#[derive(Default)]
pub(crate) struct Scripting {
    consent: Consent,
    /// `App.blockUpdateScripts`.
    block_updates: bool,
    run: Option<Run>,
    /// The events of a window frame that holds object ids: they run when
    /// the frame is done ([`Workbench::run_deferred_scripts`]).
    deferred: Option<Vec<Deferred>>,
}

/// An event that waits for the end of the frame.
enum Deferred {
    /// These objects changed.
    Update(Vec<String>),
    /// A click with the argument of its script.
    Click(String, Option<String>),
}

/// The events one frame keeps.
const MAX_DEFERRED: usize = 1024;

impl Workbench {
    pub fn script_consent(&self) -> Consent {
        self.scripting.consent
    }

    /// Records the user's decision about the scripts of this document. A
    /// new document asks again.
    pub fn set_scripts_allowed(&mut self, allowed: bool) {
        self.scripting.consent = if allowed {
            Consent::Allowed
        } else {
            Consent::Refused
        };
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

    /// Makes `text` the GGB script of the object `label` for `event`
    /// (`click` or `update`), replacing its script for that event; an
    /// empty text removes it. One undo step.
    pub fn attach_script(&mut self, label: &str, event: &str, text: &str) -> Result<(), String> {
        if !matches!(
            event,
            CLICK | UPDATE | geo_kernel::kernel::control::DRAG_END
        ) {
            return Err(format!("unknown script event `{event}`"));
        }
        if text.len() > MAX_SCRIPT_BYTES {
            return Err("the script is too long".into());
        }
        let mut scripts = self.construction.object_scripts(label).to_vec();
        scripts.retain(|script| !(script.language == GGBSCRIPT && script.event == event));
        if !text.is_empty() {
            scripts.push(geo_kernel::kernel::control::ControlScript {
                language: GGBSCRIPT.into(),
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
        if self.in_script_group {
            return None;
        }
        self.finish_style_edits();
        self.in_script_group = true;
        Some(Group {
            before: self.state(self.copy(&self.log)),
            version: self.version,
            rebuilds: self.rebuilds,
        })
    }

    /// The group of a change that may run update scripts. A document whose
    /// scripts do not run records the change itself, as without a script.
    pub(crate) fn begin_event_group(&mut self) -> Option<Group> {
        if self.scripting.consent != Consent::Allowed || !self.construction.has_ggbscripts() {
            return None;
        }
        self.begin_group()
    }

    /// Ends the group of `begin_group` and records its step when the
    /// document changed and no drag is open (the step of the drag covers
    /// it then).
    pub(crate) fn end_group(&mut self, group: Option<Group>) {
        let Some(group) = group else {
            return;
        };
        self.in_script_group = false;
        if self.gesture.is_none()
            && (self.version != group.version || self.rebuilds != group.rebuilds)
        {
            self.undo.record(group.before);
        }
    }

    /// Ends the group without a step: the change it held was taken back.
    pub(crate) fn abandon_group(&mut self, group: Option<Group>) {
        if group.is_some() {
            self.in_script_group = false;
        }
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
        if self.scripting.consent != Consent::Allowed
            || !self.construction.has_ggbscripts()
            || self.tool_use.is_some()
        {
            return;
        }
        let label = |id: Id| self.construction.label(id).to_owned();
        let changed: Vec<String> = roots.iter().copied().map(label).collect();
        if let Some(deferred) = &mut self.scripting.deferred {
            let waits = deferred
                .iter()
                .any(|event| matches!(event, Deferred::Update(labels) if *labels == changed));
            if !waits && deferred.len() < MAX_DEFERRED {
                deferred.push(Deferred::Update(changed));
            }
            return;
        }
        for target in &changed {
            self.dispatch(Event::Update, target, None, false);
        }
        for target in self.dependents(roots) {
            if !changed.contains(&target) {
                self.dispatch(Event::Update, &target, None, false);
            }
        }
    }

    /// From here to [`Self::run_deferred_scripts`] events wait: a script may
    /// rebuild the construction, and the caller holds object ids.
    pub fn defer_scripts(&mut self) {
        self.scripting.deferred.get_or_insert_with(Vec::new);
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
        let group = if matches!(events[0], Deferred::Update(_)) {
            // the change has recorded its step
            self.in_script_group = true;
            None
        } else {
            self.begin_group()
        };
        let top = self.start();
        for event in events {
            match event {
                Deferred::Update(labels) => self.fire_update_labels(&labels),
                Deferred::Click(label, argument) => {
                    self.dispatch(Event::Click, &label, argument.as_deref(), false);
                }
            }
        }
        self.finish(top);
        self.in_script_group = false;
        self.end_group(group);
    }

    /// The labels of the objects that depend on `roots`, in creation order.
    fn dependents(&self, roots: &[Id]) -> Vec<String> {
        let c = &self.construction;
        let mut seen: BTreeSet<Id> = roots.iter().copied().collect();
        let mut pending = roots.to_vec();
        let mut work = MAX_DEPENDENTS;
        while let Some(id) = pending.pop() {
            for child in c.direct_dependents(id) {
                if work == 0 {
                    return Vec::new();
                }
                work -= 1;
                if seen.insert(child) {
                    pending.push(child);
                }
            }
        }
        seen.into_iter()
            .filter(|id| !roots.contains(id))
            .map(|id| c.label(id).to_owned())
            .collect()
    }

    /// Delivers an event to the script of `target` (`GeoScriptRunner.sendEvent`).
    fn dispatch(&mut self, event: Event, target: &str, argument: Option<&str>, always: bool) {
        if self.scripting.consent != Consent::Allowed {
            return;
        }
        let Some(text) = self
            .construction
            .ggbscript(target, event.name())
            .map(|script| script.text.clone())
        else {
            return;
        };
        if event == Event::Update && self.scripting.block_updates && !always {
            return;
        }
        let top = self.start();
        if text.len() > MAX_SCRIPT_BYTES {
            self.fail(event, "the script is too long to run");
        } else if self.enter(target) {
            // A click and what it triggers are one step (`handleClick`).
            let group = self.begin_group();
            // No other update script starts while this one runs.
            if event == Event::Update {
                self.scripting.block_updates = true;
            }
            let ok = self.run_text(&text, target, argument);
            self.leave();
            self.end_group(group);
            // A failed update script leaves them blocked.
            if event == Event::Update {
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
                more: 0,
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
        if event == Event::Update {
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
            let mut text = run.errors.join("\n");
            if run.more > 0 {
                text.push_str(&format!("\n… i {} kolejnych błędów", run.more));
            }
            self.notice = Some(text);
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
    fn run_text(&mut self, text: &str, target: &str, argument: Option<&str>) -> bool {
        let argument = argument.unwrap_or(target);
        let Some(source) = substituted(text, "%0", argument) else {
            self.report("the script is too long to run".into());
            if let Some(run) = self.scripting.run.as_mut() {
                run.stop = true;
            }
            return false;
        };
        let mut ok = true;
        for (index, raw) in source.split('\n').enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let result = self.charged_line().and_then(|()| self.script_line(line));
            if let Err(error) = result {
                ok = false;
                self.report(format!(
                    "Błąd w skrypcie w wierszu {} obiektu `{}`: {}",
                    index + 1,
                    target,
                    crate::errors::polish(&error)
                ));
                if self.scripting.run.as_ref().is_some_and(|run| run.stop) {
                    break;
                }
            }
        }
        ok
    }

    fn report(&mut self, message: String) {
        let Some(run) = self.scripting.run.as_mut() else {
            return;
        };
        if run.errors.len() < MAX_REPORTED {
            run.errors.push(message);
        } else {
            run.more += 1;
        }
    }

    /// One script line (`processAlgebraCommandNoExceptionHandling` with the
    /// script's lookup): a scripting command of the table, else a
    /// construction line as the input bar runs it.
    fn script_line(&mut self, line: &str) -> Result<(), String> {
        let (body, _) = split_comment(line);
        let line = body.trim();
        if line.is_empty() {
            return Ok(());
        }
        if let Some((name, arguments)) = call(line) {
            if let Some(command) = commands::lookup(name) {
                return (command.run)(self, &arguments);
            }
        }
        self.define(line)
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
        let line = self.with_label(line);
        self.exec_lines(std::slice::from_ref(&line), false)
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
        self.construction.take_hidden_requests();
        accepted?;
        self.charge_items(self.construction.len())?;
        let log = self.log.renamed(label, new)?;
        // What the document keeps by label follows the object.
        let selected = self
            .selected
            .is_some_and(|id| self.construction.label(id) == label);
        if let Some(offset) = self.label_offsets.remove(label) {
            self.label_offsets.insert(new.to_owned(), offset);
        }
        if let Some(animation) = self.file_slider_animation.remove(label) {
            self.file_slider_animation.insert(new.to_owned(), animation);
        }
        let styles = std::sync::Arc::make_mut(&mut self.file_object_styles);
        if let Some(style) = styles.remove(label) {
            styles.insert(std::sync::Arc::from(new), style);
        }
        let styles = self.file_object_styles.clone();
        // a rename inside a drag keeps it: the drag is one undo step
        let gesture = self.gesture.take();
        let step = self.construction.step();
        let restored = self.restore_state(log, false, Some(styles));
        self.gesture = gesture;
        restored?;
        self.construction.go_to_step(step);
        if selected {
            self.selected = self.construction.id(new);
        }
        Ok(())
    }

    /// `CmdCopyFreeObject`: a free object with the value of `source`, under
    /// `label` or the next free label of its kind.
    pub(crate) fn copy_free_object(
        &mut self,
        label: Option<&str>,
        source: &str,
    ) -> Result<(), String> {
        let id = self.object(source)?;
        let source_label = self.construction.label(id).to_owned();
        let kind = self.construction.kind(id);
        let label = match label {
            Some(label) => label.trim().to_owned(),
            None => crate::labels::next_label(kind, |l| self.construction.id(l).is_some()),
        };
        let point_label = geo_kernel::script::is_vector_label(&label);
        let value = self.read(&source_label)?;
        let line = match (kind, &value) {
            (Kind::Point, value) => {
                let (x, y) = value
                    .coordinates(&self.construction)
                    .filter(|&(x, y)| x.is_finite() && y.is_finite())
                    .ok_or("an undefined object cannot be copied")?;
                if point_label {
                    format!("{label} = $point({x}, {y})")
                } else {
                    format!("{label} = ({x}, {y})")
                }
            }
            (Kind::Vector, value) => {
                let (x, y) = value
                    .coordinates(&self.construction)
                    .filter(|&(x, y)| x.is_finite() && y.is_finite())
                    .ok_or("an undefined object cannot be copied")?;
                format!("{label} = $vector({x}, {y})")
            }
            (Kind::Number, value) => {
                let v = value
                    .number(&self.construction)
                    .filter(|v| v.is_finite())
                    .ok_or("an undefined object cannot be copied")?;
                format!("{label} = {v}")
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
            (Kind::List, value) => {
                let items = value
                    .list(&self.construction)
                    .ok_or("the list cannot be copied")?;
                let parts: Vec<String> = items
                    .iter()
                    .map(|item| item.definition_text(&self.construction))
                    .collect::<Result<_, _>>()?;
                format!("{label} = {{{}}}", parts.join(", "))
            }
            (Kind::Function, Arg::Object(source)) => {
                // The function is entered again as its own definition.
                let name = self.construction.label(*source).to_owned();
                match self.definition(&name) {
                    Some(rhs) if !rhs.starts_with('$') && !rhs.contains('(') => {
                        format!("{label}(x) = {rhs}")
                    }
                    _ => return Err(format!("`{name}` cannot be entered again as a function")),
                }
            }
            (Kind::Segment | Kind::Ray, Arg::Object(source)) => {
                // Copied with free endpoints (`copyFreeSegment`): a new free
                // point for each endpoint, then the segment or ray between them.
                let endpoints = self
                    .construction
                    .segment_endpoints(*source)
                    .ok_or("the segment cannot be copied")?;
                let mut lines = Vec::with_capacity(3);
                let mut names = [String::new(), String::new()];
                for (slot, endpoint) in [endpoints.0, endpoints.1].into_iter().enumerate() {
                    let Value::Point { x, y } = self.construction.value(endpoint) else {
                        return Err("an undefined object cannot be copied".into());
                    };
                    let name = crate::labels::next_label(Kind::Point, |l| {
                        self.construction.id(l).is_some()
                    });
                    lines.push(format!("{name} = ({x}, {y})"));
                    names[slot] = name;
                }
                let command = if kind == Kind::Segment {
                    "Segment"
                } else {
                    "Ray"
                };
                lines.push(format!("{label} = {command}({}, {})", names[0], names[1]));
                return self.exec_lines(&lines, false);
            }
            _ => return Err(format!("a {kind} cannot be copied as a free object")),
        };
        self.exec_lines(&[line], false)
    }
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
    let inner = &line[open + 1..line.len().checked_sub(1)?];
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
