// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdUpdateConstruction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Construction.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `UpdateConstruction`: every object is updated, which delivers the update
//! event of each. The kernel has no random numbers, so recomputing changes
//! no value.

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
    /// `Construction.updateConstruction`, `rounds` times: the update event
    /// of every independent object, then of every dependent one, in
    /// construction order.
    pub(crate) fn update_construction(&mut self, rounds: usize) -> Result<(), String> {
        if self.scripting.consent != Consent::Allowed {
            return Ok(());
        }
        for _ in 0..rounds {
            self.charged_line()?;
            // a round only visits the objects
            self.charge_items(self.construction.len() / 8)?;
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
            for target in &dependent {
                self.dispatch(Event::Update, target, None, false);
            }
            if self.scripting.run.as_ref().is_some_and(|run| run.stop) {
                break;
            }
        }
        Ok(())
    }
}
