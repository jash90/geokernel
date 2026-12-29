// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Construction.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The random numbers of the construction: drawing them again
//! (`Construction.updateConstruction(true)`) and the numbers a saved file or
//! an undo step restores (`SetRandomValue`).

use super::{Construction, Def, Id, Value};
use crate::algo::point::PointDef;
use crate::algo::random_objects::RandomPoint;
use crate::expr;

impl Construction {
    /// An XML rebuild does not carry over algorithms with unlabelled outputs.
    pub(super) fn discard_unlabelled_shuffles(&mut self) {
        for i in 0..self.len() {
            let Def::Expr(def) = self.defs[i] else {
                continue;
            };
            if !self.labels[i].starts_with("\0shuffle") {
                continue;
            }
            for parent in self.reads(Id(i)) {
                self.children[parent.0].remove(Id(i));
            }
            expr::reset_list_records(self, def);
            self.defs[i] = Def::Number(f64::NAN);
            self.values[i] = Value::Undefined;
        }
    }

    /// Loads a document with the application's current random stream.
    pub fn empty_with_same_random(&self) -> Self {
        Self {
            random: self.random.clone(),
            replayed_view: self.replay_window.or_else(|| self.shown_view()),
            ..Self::default()
        }
    }

    /// Draws the free sliders first, then recomputes the dependent random
    /// algorithms once, as `MyXMLio.doParseXML` does when opening a file.
    pub fn randomize_on_open(&mut self) -> Vec<(Id, f64)> {
        let mut changed = Vec::new();
        if !self.random_sliders.is_empty() {
            self.reset_replay_flags();
            for index in 0..self.len() {
                let id = Id(index);
                if !self.def(id).is_free() {
                    continue;
                }
                let Some(value) = self.next_random_value(id) else {
                    continue;
                };
                if self
                    .update_number_value(id, value, true)
                    .is_ok_and(|set| set)
                {
                    changed.push((id, value));
                }
            }
        }
        self.redraw_random_numbers_after(&changed);
        changed
    }

    /// Whether this definition itself draws, even without any named inputs.
    pub fn has_own_random_draws(&self, id: Id) -> bool {
        match self.defs.get(id.0) {
            Some(Def::Expr(d)) => expr::has_random(self, *d),
            Some(
                Def::Calculus(crate::algo::calculus::CalculusDef::RandomPolynomial { .. })
                | Def::Point(PointDef::Random(_)),
            ) => true,
            _ => false,
        }
    }

    /// What changes whenever the random commands in the expression of `id`
    /// draw new numbers; `None` without such a command.
    pub fn random_stamp(&self, id: Id) -> Option<u64> {
        match self.defs.get(id.0) {
            Some(Def::Expr(d)) => expr::random_stamp(self, *d),
            _ => None,
        }
    }

    pub(crate) fn is_full_random_update(&self) -> bool {
        self.full_random_update
    }

    /// `updateConstruction(true)` for the random commands: every object
    /// with one computes again, in construction order, and draws new
    /// numbers; what reads them follows. Whether an object computed.
    pub fn redraw_random_numbers(&mut self) -> bool {
        self.redraw_random_numbers_after(&[])
    }

    fn redraw_random_numbers_after(&mut self, changed: &[(Id, f64)]) -> bool {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for &(id, _) in changed {
            self.enqueue_updated_children(id, &mut dirty, false, None);
        }
        let mut any = false;
        for i in 0..self.len() {
            // `RandomPolynomial` and `RandomPointIn` compute again too, as
            // every algorithm does in `updateConstruction`
            if self.has_own_random_draws(Id(i)) {
                dirty.insert(self.evaluation_rank(Id(i)));
                any = true;
            }
        }
        if any || !changed.is_empty() {
            self.full_random_update = true;
            self.propagate_dirty(dirty, 0);
            self.full_random_update = false;
        } else {
            self.dirty = dirty;
        }
        // Anonymous colour algorithms are installed after the construction.
        // Drawing and saving read the stored sample without consuming the RNG.
        for channels in self.appearance_channels.values_mut() {
            for channel in channels.iter_mut().flatten() {
                if let super::appearance::Channel::Random([lo, hi], value) = channel {
                    *value = expr::integer_between(&self.random, *lo, *hi);
                    any = true;
                }
            }
        }
        any
    }

    /// The numbers the random command at the root of `id` drew, which a
    /// file saves as the value (`AlgoRandom`, `AlgoRandomUniform`, `a =
    /// random()`); `None` for any other object.
    pub fn random_root_values(&self, id: Id) -> Option<Vec<f64>> {
        match self.defs.get(id.0) {
            Some(Def::Expr(d)) => expr::random_root_values(self, *d),
            // `RandomPointIn`: the point it drew
            Some(Def::Point(PointDef::Random(_))) => Some(match self.values[id.0] {
                Value::Point { x, y } => vec![x, y],
                _ => Vec::new(),
            }),
            _ => None,
        }
    }

    /// The point of the `RandomPointIn` at `id`: the point given to it when
    /// it fits the region, else a new one.
    pub(crate) fn random_point(&self, id: Id, r: RandomPoint) -> Option<Value> {
        let given = self
            .random_points
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
        match given {
            Some((x, y)) if r.takes(self, (x, y)) => Some(Value::Point { x, y }),
            _ => r.compute(self),
        }
    }

    /// The objects with a random command at their root, with its numbers.
    pub fn random_roots(&self) -> Vec<(Id, Vec<f64>)> {
        (0..self.len())
            .filter_map(|i| Some((Id(i), self.random_root_values(Id(i))?)))
            .collect()
    }

    /// `SetValue` of a `RandomElement` (`AlgoRandomElement.setRandomValue`):
    /// takes the first element of its list equal to `value`, else keeps the
    /// element. Whether `id` is such an object.
    pub fn set_random_element(&mut self, id: Id, value: &Value) -> bool {
        let Some(Def::Expr(d)) = self.defs.get(id.0).copied() else {
            return false;
        };
        match expr::random_element_position(self, d, value) {
            Some(Some(at)) => self.set_random_root_values(id, &[at], false),
            Some(None) => true,
            None => false,
        }
    }

    /// Gives the random command at the root of `id` the numbers `values`
    /// and computes what reads them (`SetRandomValue`): a number the
    /// command refuses (out of its bounds) is drawn again when `load`, as
    /// a file that loads does, and leaves the old one otherwise, as
    /// `SetValue` does. Whether `id` has such a command.
    pub fn set_random_root_values(&mut self, id: Id, values: &[f64], load: bool) -> bool {
        match self.defs.get(id.0).copied() {
            Some(Def::Expr(d)) => {
                if !expr::give_random_root_values(self, d, values, load) {
                    return false;
                }
            }
            Some(Def::Point(PointDef::Random(r))) => {
                let &[x, y] = values else {
                    return true;
                };
                // a point out of the region is drawn again when a file
                // loads, and changes nothing for `SetValue`
                if r.takes(self, (x, y)) {
                    self.random_points
                        .get_mut()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(id, (x, y));
                } else if !load {
                    return true;
                }
            }
            _ => return false,
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        dirty.insert(self.evaluation_rank(id));
        self.propagate_dirty(dirty, 0);
        true
    }
}
