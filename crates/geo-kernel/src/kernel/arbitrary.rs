// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ArbitraryConstantRegistry.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The arbitrary constants of CAS answers (`ArbitraryConstantRegistry`):
//! free numbers `c_1`, `c_2`, ... that a command made for the constant of
//! its answer. The construction remembers which numbers they are
//! (`Construction.getArbitraryConstants`, saved as `arbitraryConstant`)
//! and which of them a loaded file or journal brought before their
//! command, for that command to take (`getUnclaimedArbitraryConstants`).

use super::{Construction, Def, Error, Id};
use crate::algo::calculus::{CalculusDef, OdeConstant};

/// A constant a loaded file or journal brought before its command: a free
/// number, or the last value of one the user deleted while its solution
/// stayed. `at` is the length of the construction when it came, for a
/// rollback to drop it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Unclaimed {
    Object(Id),
    Value { value: f64, at: usize },
}

impl Construction {
    /// Whether `id` is the arbitrary constant of a command's answer.
    pub fn is_arbitrary_constant(&self, id: Id) -> bool {
        self.arbitrary_constants.contains_key(&id)
    }

    /// A free number a command just made for its constant.
    pub(crate) fn mark_arbitrary_constant(&mut self, id: Id) {
        self.arbitrary_constants.insert(id, false);
    }

    /// A saved arbitrary constant, read before the command that takes it
    /// (`ConsElementXMLHandler` puts it in the unclaimed list).
    pub fn restore_arbitrary_constant(&mut self, id: Id) -> Result<(), Error> {
        self.restore_saved_constant(id, false)
    }

    pub(crate) fn restore_saved_constant(&mut self, id: Id, detached: bool) -> Result<(), Error> {
        if !self.exists(id) || !matches!(self.def(id), Def::Number(_)) {
            return Err(Error::UnknownObject);
        }
        if self.arbitrary_constants.insert(id, detached).is_none() {
            self.unclaimed_constants.push(Unclaimed::Object(id));
        }
        Ok(())
    }

    /// The last value of a deleted arbitrary constant whose solution stayed,
    /// for the next command to read in its place.
    pub fn restore_deleted_arbitrary_constant(&mut self, value: f64) {
        let at = self.len();
        self.unclaimed_constants
            .push(Unclaimed::Value { value, at });
    }

    /// The first unclaimed constant that is still a free number or a kept
    /// value (`lookupConstant` takes the first of the list).
    pub(crate) fn claim_arbitrary_constant(&mut self) -> Option<OdeConstant> {
        while !self.unclaimed_constants.is_empty() {
            match self.unclaimed_constants.remove(0) {
                Unclaimed::Object(id)
                    if self.exists(id) && matches!(self.def(id), Def::Number(_)) =>
                {
                    return Some(OdeConstant::Object(id.0 as u32));
                }
                Unclaimed::Object(_) => {}
                Unclaimed::Value { value, .. } => return Some(OdeConstant::Value(value)),
            }
        }
        None
    }

    /// Reuse a constant from the loaded file or create the next free
    /// number in the construction's c_n family.
    pub(crate) fn arbitrary_constant(&mut self, start: f64) -> Result<OdeConstant, String> {
        if let Some(claimed) = self.claim_arbitrary_constant() {
            return Ok(claimed);
        }
        let label = crate::script::index_label(self, "c");
        let id = self
            .add(&label, Def::Number(start))
            .map_err(|e| e.to_string())?;
        self.mark_arbitrary_constant(id);
        Ok(OdeConstant::Object(
            u32::try_from(id.0).map_err(|_| "too many objects")?,
        ))
    }

    /// The command that created this number, for the construction order
    /// of an XML file. Other readers of the same CAS result share it
    /// until reload, but do not move it after themselves in the file.
    pub fn arbitrary_constant_creator(&self, id: Id) -> Option<Id> {
        if *self.arbitrary_constants.get(&id)? {
            return None;
        }
        self.arbitrary_constant_owner(id)
    }

    /// The solution that reads the arbitrary constant `id` (the output of
    /// the algorithm the constant's `AlgoDependentArbitraryConstant` updates).
    pub fn arbitrary_constant_owner(&self, id: Id) -> Option<Id> {
        if !self.is_arbitrary_constant(id) {
            return None;
        }
        self.direct_dependents(id).find(|&child| {
            matches!(
                self.def(child),
                Def::Calculus(CalculusDef::SymbolicOde { constant: Some(OdeConstant::Object(k)), .. }
                    | CalculusDef::IndefiniteIntegral { constant: Some(OdeConstant::Object(k)), .. })
                    if k as usize == id.0
            )
        })
    }

    /// The arbitrary constant the solution `id` reads.
    pub fn arbitrary_constant_of(&self, id: Id) -> Option<Id> {
        match self.def(id) {
            Def::Calculus(
                CalculusDef::SymbolicOde {
                    constant: Some(OdeConstant::Object(k)),
                    ..
                }
                | CalculusDef::IndefiniteIntegral {
                    constant: Some(OdeConstant::Object(k)),
                    ..
                },
            ) => Some(Id(k as usize)),
            _ => None,
        }
    }

    pub(super) fn discard_arbitrary_constants_since(&mut self, len: usize) {
        self.arbitrary_constants.split_off(&Id(len));
        self.unclaimed_constants.retain(|u| match *u {
            Unclaimed::Object(id) => id.0 < len,
            Unclaimed::Value { at, .. } => at <= len,
        });
    }
}
