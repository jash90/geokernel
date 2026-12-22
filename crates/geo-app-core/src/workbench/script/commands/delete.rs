// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdDelete.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Delete`: the object and everything that depends on it goes.

use super::{count_error, Command};
use crate::workbench::Workbench;
use geo_kernel::spreadsheet::Address;
use geo_kernel::{Id, Value};

pub(crate) const COMMAND: Command = Command {
    name: "Delete",
    run,
};

fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target] = args else {
        return Err(count_error("Delete", "1"));
    };
    // A cell range clears its cells (`CopyPasteCut.delete`).
    if let Some((first, last)) = cell_range(target) {
        w.charge_items(w.construction.len())?;
        return w.delete_cell_block(first, last, false);
    }
    // An argument that does not name an object is ignored (`CmdDelete`).
    let Ok(id) = w.object(target) else {
        return Ok(());
    };
    w.charge_items(w.construction.len())?;
    w.remove_or_set_undefined(id)
}

/// `A1:B3`, the first and the last cell, in either order.
fn cell_range(text: &str) -> Option<(Address, Address)> {
    let (a, b) = text.split_once(':')?;
    let (a, b) = (Address::parse(a.trim())?, Address::parse(b.trim())?);
    let first = Address::new(a.column.min(b.column), a.row.min(b.row))?;
    let last = Address::new(a.column.max(b.column), a.row.max(b.row))?;
    Some((first, last))
}

impl Workbench {
    /// A fixed spreadsheet cell (`GeoElement.isProtected` for a removal).
    pub(crate) fn protected(&self, id: Id) -> bool {
        self.is_fixed(id) && Address::parse(self.construction.label(id)).is_some()
    }

    /// Deletes `id` as the Delete tool and Delete do
    /// (`removeOrSetUndefinedIfHasFixedDescendent`): whether anything
    /// changed.
    pub fn delete_or_set_undefined(&mut self, id: Id) -> bool {
        if id.index() >= self.construction.len() || self.protected(id) {
            return false;
        }
        if !self.holds_fixed_cell(id) {
            return self.delete(id);
        }
        let version = self.version;
        self.remove_or_set_undefined(id).is_ok() && self.version != version
    }

    /// Whether a fixed cell depends on `id` (`preventsAncestorRemoval`).
    pub(crate) fn holds_fixed_cell(&self, id: Id) -> bool {
        self.dependents(&[id]).iter().any(|label| {
            self.construction
                .id(label)
                .is_some_and(|child| self.protected(child))
        })
    }

    /// `GeoElement.removeOrSetUndefinedIfHasFixedDescendent`: a fixed cell
    /// stays; an object a fixed cell depends on becomes undefined instead;
    /// anything else goes with what depends on it.
    pub(crate) fn remove_or_set_undefined(&mut self, id: Id) -> Result<(), String> {
        if self.protected(id) {
            return Ok(());
        }
        let held = self.holds_fixed_cell(id);
        let label = self.construction.label(id).to_owned();
        // `?` keeps a free number or point of its kind, journaled.
        let undefined_by_value = matches!(
            self.construction.value(id),
            Value::Number(_) | Value::Point { .. }
        );
        if held && self.construction.def(id).is_free() && undefined_by_value {
            return self.set_value(&label, "?");
        }
        if held {
            if matches!(
                self.construction.kind(id),
                geo_kernel::Kind::Line
                    | geo_kernel::Kind::Circle
                    | geo_kernel::Kind::Conic
                    | geo_kernel::Kind::List
            ) {
                if self.construction.value(id).is_defined() {
                    self.save_property(geo_kernel::script::saved::Property::UndefinedValue {
                        label,
                    })?;
                    self.fire_update(&[id]);
                }
                return Ok(());
            }
            // Until it is computed or defined again: the journal keeps its
            // definition.
            if self.construction.set_undefined_until_computed(id).is_some() {
                self.version += 1;
                self.fire_update(&[id]);
            }
            return Ok(());
        }
        if !self.delete(id) {
            return Err(format!("`{label}` cannot be deleted"));
        }
        Ok(())
    }
}
