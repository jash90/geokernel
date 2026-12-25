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

use super::super::{Consent, Event};
use super::{argument_error, count_error, Command};
use crate::workbench::Workbench;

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
        if self.scripting.consent != Consent::Allowed {
            return Ok(());
        }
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
            for target in &dependent {
                self.dispatch(Event::Update, target, None, false);
            }
            if self.scripting.run.as_ref().is_some_and(|run| run.stop) {
                break;
            }
        }
        Ok(())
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
        let (free, dependent) = self.updated_objects();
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
