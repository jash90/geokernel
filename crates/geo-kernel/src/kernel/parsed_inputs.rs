//! The additional parents of commands that resolve an object at runtime.

use super::{axis, expr, BTreeMap, CalculusDef, Construction, Def, Id, Propagation, Value};
use crate::spreadsheet::Address;

impl Construction {
    pub(super) fn record_cell_lookup(&mut self, id: Id, def: Def) {
        let next = match def {
            Def::Expr(d) if self.tool_scope.is_none() => expr::cell_lookup_addresses(self, d),
            _ => None,
        }
        .map(|mut addresses| {
            addresses.sort_unstable();
            addresses.dedup();
            addresses
        });
        if next.as_ref() == self.cell_lookups.get(&id) {
            return;
        }
        if let Some(old) = self.cell_lookups.remove(&id) {
            self.remove_lookup_readers(id, &old);
        }
        if let Some(addresses) = next {
            for &address in &addresses {
                self.cell_lookup_readers
                    .entry(address)
                    .or_default()
                    .insert(id);
            }
            self.cell_lookups.insert(id, addresses);
        }
    }

    fn remove_lookup_readers(&mut self, id: Id, addresses: &[Address]) {
        for address in addresses {
            let Some(readers) = self.cell_lookup_readers.get_mut(address) else {
                continue;
            };
            readers.remove(&id);
            if readers.is_empty() {
                self.cell_lookup_readers.remove(address);
            }
        }
    }

    pub(super) fn discard_cell_lookups_since(&mut self, len: usize) {
        for (id, addresses) in self.cell_lookups.split_off(&Id(len)) {
            self.remove_lookup_readers(id, &addresses);
        }
    }

    pub(super) fn is_late_cell_input(&self, child: Id, parent: Id) -> bool {
        self.cell_lookups.contains_key(&child)
            && self
                .parsed_inputs
                .get(&child)
                .is_some_and(|inputs| inputs.contains(&parent))
    }

    pub(crate) fn refresh_cell_lookups(&mut self, from: usize) {
        if self.tool_scope.is_some()
            || self.replacement_target.is_some()
            || self.cell_lookup_readers.is_empty()
        {
            return;
        }
        for index in from..self.len() {
            let Some(address) = Address::parse(&self.labels[index]) else {
                continue;
            };
            self.pending_parsed_inputs
                .extend(self.cell_lookup_readers.get(&address).into_iter().flatten());
        }
        self.refresh_parsed_inputs();
    }

    pub(super) fn parsed_input_candidates(&self, id: Id, def: Def) -> Option<Vec<Id>> {
        let mut inputs = match def {
            Def::Expr(d) => expr::parsed_number_inputs(self, d).or_else(|| {
                Some(
                    self.cell_lookups
                        .get(&id)?
                        .iter()
                        .filter_map(|&address| self.spreadsheet_slot(address))
                        .collect(),
                )
            })?,
            Def::Calculus(
                CalculusDef::ParseToFunction { .. } | CalculusDef::ParseToFunctionNVar { .. },
            ) => self
                .calculus_record(id)
                .and_then(|record| record.tree.as_ref())
                .map_or_else(Vec::new, |tree| expr::entry_parents(tree).to_vec()),
            _ => return None,
        };
        let static_inputs = self.read_ids(&def);
        inputs.retain(|input| axis::get(*input).is_none() && !static_inputs.contains(input));
        inputs.sort_unstable();
        inputs.dedup();
        Some(inputs)
    }

    pub(super) fn queue_parsed_inputs(&mut self, id: Id, def: Def) {
        if self.cell_lookups.contains_key(&id) {
            self.record_cell_lookup(id, def);
        }
        if self.parsed_input_candidates(id, def).is_some_and(|inputs| {
            inputs.as_slice() != self.parsed_inputs.get(&id).map_or(&[][..], Vec::as_slice)
        }) {
            self.pending_parsed_inputs.insert(id);
        }
    }

    /// Run after the current update so the pending ranks and dependency-order
    /// checkpoints all refer to the same graph.
    pub(super) fn refresh_parsed_inputs(&mut self) -> usize {
        let mut recomputed = 0;
        // A newly parsed expression can change the text read by another one.
        // Each pass consumes the same bound as one level of an expression.
        for _ in 0..256 {
            if self.pending_parsed_inputs.is_empty() {
                break;
            }
            let pending = std::mem::take(&mut self.pending_parsed_inputs);
            let mut again = Vec::new();
            let mut children = Vec::new();
            for id in pending {
                let def = self.def(id);
                let Some(mut inputs) = self.parsed_input_candidates(id, def) else {
                    continue;
                };
                let old: &[Id] = self.parsed_inputs.get(&id).map_or(&[], Vec::as_slice);
                if inputs == old {
                    continue;
                }
                let lookup = self.cell_lookups.contains_key(&id);
                let mut refresh = lookup;
                if inputs
                    .iter()
                    .any(|&parent| self.dependency_needs_reorder(parent, id))
                {
                    let mut parents = self.read_ids(&def);
                    parents.extend_from_slice(&inputs);
                    let order = self.locus_order_inputs().and_then(|locus_inputs| {
                        self.replacement_order(
                            &BTreeMap::from([(id, parents)]),
                            &locus_inputs,
                            self.len(),
                        )
                    });
                    match order {
                        Ok(order) => refresh |= self.install_replacement_order(order),
                        Err(_) => {
                            refresh = false;
                            inputs.clear();
                            if let Def::Expr(d) = def {
                                expr::clear_parsed_number(self, d);
                            }
                            self.values[id.0] = Value::Undefined;
                            children.extend(self.children(id));
                        }
                    }
                }
                if let Some(old) = self.parsed_inputs.remove(&id) {
                    for parent in old {
                        self.children[parent.0].remove(id);
                    }
                }
                for &parent in &inputs {
                    self.children[parent.0].insert(id);
                }
                if !inputs.is_empty() {
                    self.parsed_inputs.insert(id, inputs);
                }
                if refresh {
                    again.push(id);
                }
            }

            if !again.is_empty() || !children.is_empty() {
                let mut dirty = std::mem::take(&mut self.dirty);
                dirty.fit(self.len());
                if !again.is_empty() {
                    self.refresh_circle_hints(&mut dirty);
                }
                for id in again.into_iter().chain(children) {
                    dirty.insert(self.evaluation_rank(id));
                }
                let replay = self.last_update_requires_replay;
                recomputed += self
                    .propagate_dirty_while(dirty, 0, Propagation::Live, &mut || true)
                    .expect("unlimited propagation");
                self.last_update_requires_replay |= replay;
            }
        }
        self.pending_parsed_inputs.clear();
        recomputed
    }
}
