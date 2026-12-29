// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdUpdateConstruction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Construction.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `UpdateConstruction`: every object is updated, which delivers the update
//! event of each. The random sliders are the only random numbers of the
//! kernel; they take new values. F9 and Ctrl+R do the same from the
//! keyboard ([`Workbench::recompute_construction`]).

use super::super::Event;
use super::{argument_error, count_error, Command};
use crate::workbench::Workbench;
use geo_kernel::script::saved::Property;
use geo_kernel::{Id, Value};

pub(crate) const COMMAND: Command = Command {
    name: "UpdateConstruction",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let rounds = match args {
        [] => 1usize,
        [n] => {
            let v = w.number(n)?;
            // `DoubleUtil.isInteger(val)`
            if !v.is_finite() || v.fract() != 0.0 {
                return Err(argument_error(n));
            }
            v as usize
        }
        _ => return Err(count_error("UpdateConstruction", "0 or 1")),
    };
    w.update_construction(rounds)
}

impl Workbench {
    /// F9, Ctrl+R and View, Recompute (`Kernel.updateConstruction(true)`):
    /// the random sliders take new values, and the update scripts of what
    /// changes run. The reference stores no checkpoint for it: the next
    /// step starts before it, and undo takes it back with the step before.
    /// Whether a value changed.
    pub fn recompute_construction(&mut self) -> bool {
        if self.gesture.is_some() {
            return false;
        }
        // `app.setUnsaved()` follows every recomputation.
        self.mark_unsaved();
        let version = self.version;
        self.without_checkpoint(|w| {
            w.run_grouped(|w| {
                if w.construction.has_splines() {
                    let (sliders, _) = w.update_algorithms();
                    // nobody handles the exception that a key ends with
                    w.construction.replace_update_exception(None);
                    for id in sliders {
                        w.fire_update(&[id]);
                    }
                    return;
                }
                let free: Vec<_> = w
                    .construction
                    .ids()
                    .filter(|&id| w.construction.def(id).is_free())
                    .collect();
                for id in free {
                    if let Some(value) = w.construction.next_random_value(id) {
                        w.put_number(id, value, true);
                    }
                }
                w.redraw_random_numbers();
            })
        });
        self.version != version
    }

    /// `Construction.updateConstruction`, `rounds` times: the update event
    /// of every independent object, then of every dependent one, in
    /// construction order.
    pub(crate) fn update_construction(&mut self, rounds: usize) -> Result<(), String> {
        // `CmdUpdateConstruction` calls `app.setUnsaved()`.
        self.mark_unsaved();
        for _ in 0..rounds {
            self.charged_line()?;
            // a round only visits the objects
            self.charge_items(self.construction.len() / 8)?;
            let (free, dependent) = self.updated_objects();
            for target in &free {
                self.dispatch(Event::Update, target, None, false);
            }
            if self.construction.has_splines() {
                if !self.update_with_splines(dependent) {
                    break;
                }
                continue;
            }
            // `updateAllFreeRandomGeosNoCascade`
            for target in &free {
                let Some(id) = self.construction.id(target) else {
                    continue;
                };
                if let Some(value) = self.construction.next_random_value(id) {
                    self.put_number(id, value, false);
                    self.dispatch(Event::Update, target, None, false);
                }
            }
            // the random commands compute again and draw new numbers
            self.redraw_random_numbers();
            self.construction.settle_all_tangents();
            self.construction.refresh_inactive_speeds();
            for target in &dependent {
                self.dispatch(Event::Update, target, None, false);
            }
            if self.scripting.run.as_ref().is_some_and(|run| run.stop) {
                break;
            }
        }
        Ok(())
    }

    /// The rest of a round of `updateConstruction` in a construction with
    /// splines, after the update events of the independent objects. Whether
    /// the command goes on: an exception ends it, and the objects after the
    /// one that threw have no update event.
    fn update_with_splines(&mut self, dependent: Vec<String>) -> bool {
        let (sliders, ended) = self.update_algorithms();
        self.construction.settle_all_tangents();
        self.construction.refresh_inactive_speeds();
        let sliders: Vec<String> = sliders
            .into_iter()
            .map(|id| self.construction.label(id).to_owned())
            .collect();
        let updated = self.updated_before(dependent, ended);
        for target in sliders.iter().chain(&updated) {
            self.dispatch(Event::Update, target, None, false);
        }
        ended.is_none() && !self.stopped()
    }

    /// `updateConstruction(true)` in a construction with splines. Returns the
    /// random sliders that took a new number, and the object whose exception
    /// ended the update.
    fn update_algorithms(&mut self) -> (Vec<Id>, Option<Id>) {
        let c = &mut self.construction;
        let free: Vec<Id> = c.ids().filter(|&id| c.def(id).is_free()).collect();
        let numbers: Vec<(Id, f64)> = free
            .into_iter()
            .filter_map(|id| Some((id, c.next_random_value(id)?)))
            .collect();
        let draws = c.ids().any(|id| c.has_own_random_draws(id));
        if numbers.is_empty() && !draws && !c.is_unsettled() {
            if self.construction.redraw_random_colors() {
                self.note_change();
                self.version += 1;
            }
            return (Vec::new(), None);
        }
        // before the update: a step writes new numbers into the journal
        self.note_change();
        let ended = self.compute_algorithms(&numbers, true);
        let sliders: Vec<Id> = numbers.into_iter().map(|(id, _)| id).collect();
        for &id in &sliders {
            let label = self.construction.label(id).to_owned();
            self.discard_number_literal(id, &label);
        }
        if !sliders.is_empty() {
            self.grow_boundary_outputs(sliders.iter().copied());
            self.trace_updates(&sliders);
        }
        (sliders, ended)
    }

    /// Every algorithm computes once, until one throws: that object is
    /// returned. The journal keeps the update with the numbers it drew.
    fn compute_algorithms(&mut self, sliders: &[(Id, f64)], randomize: bool) -> Option<Id> {
        let ended = self.construction.update_construction(sliders, randomize);
        let c = &self.construction;
        let numbers = sliders.iter().filter_map(|&(id, _)| match c.value(id) {
            Value::Number(value) => Some((id, vec![value])),
            _ => None,
        });
        let drawn = numbers
            .chain(c.random_roots())
            .map(|(id, values)| (c.label(id).to_owned(), values))
            .filter(|(label, values)| {
                !label.is_empty()
                    && !values.is_empty()
                    && !crate::scriptlog::is_internal_label(label)
            })
            .collect();
        self.log
            .record_saved_property(Property::Update { below: None, drawn });
        self.version += 1;
        ended
    }

    /// `updateConstruction(false)` for the objects it changes: those that an
    /// exception of a spline kept from an update before, and a spline whose
    /// degree the next update refuses. It belongs to the step of the change
    /// before it, and nobody handles its exception.
    pub(in crate::workbench) fn update_unsettled(&mut self) -> Option<Id> {
        if !self.construction.is_unsettled() {
            return None;
        }
        let earlier = self.construction.replace_update_exception(None);
        let ended = self.compute_algorithms(&[], false);
        self.construction.replace_update_exception(earlier);
        ended
    }

    /// Those of `labels` that an update reached before the object `ended`
    /// threw.
    fn updated_before(&self, labels: Vec<String>, ended: Option<Id>) -> Vec<String> {
        let Some(end) = ended else {
            return labels;
        };
        let c = &self.construction;
        let updated = |label: &String| c.id(label).is_some_and(|id| c.is_evaluated_before(id, end));
        labels.into_iter().filter(updated).collect()
    }

    /// The independent objects and the others, each in construction order.
    fn updated_objects(&self) -> (Vec<String>, Vec<String>) {
        let mut free = Vec::new();
        let mut dependent = Vec::new();
        for id in self.construction.ids() {
            if self.construction.label(id).starts_with('\0') {
                continue;
            }
            let target = self.construction.label(id).to_owned();
            if self.construction.def(id).is_free() {
                free.push(target);
            } else {
                dependent.push(target);
            }
        }
        (free, dependent)
    }

    /// The update events of a round without new random numbers
    /// (`updateConstruction(false)`).
    pub(in crate::workbench) fn update_every_object(&mut self) {
        let ended = self.update_unsettled();
        let (free, dependent) = self.updated_objects();
        let dependent = self.updated_before(dependent, ended);
        for target in free.iter().chain(&dependent) {
            self.dispatch(Event::Update, target, None, false);
        }
    }

    /// The random commands of the construction draw new numbers
    /// (`updateConstruction(true)`), which the journal keeps.
    pub(crate) fn redraw_random_numbers(&mut self) {
        if self.construction.redraw_random_numbers() {
            self.note_change();
            self.log.record_random_values(&self.construction);
            self.version += 1;
        }
    }
}
