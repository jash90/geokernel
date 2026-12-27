//! Failed symbolic calls that the reference saves as NaN on their source
//! function (FunctionNVar.evalCasCommand and printCASevalMapXML).
//! Only the literal NaN is read here. Neither keys nor results are executed.

use super::{
    derivative_order, gid, includes_division_by_var, is_conditional, source_entry, Builder,
    CalculusDef, DerivativeMode,
};
use crate::expr::{self, Entry, Node, Un};
use crate::kernel::{Construction, Def, Id, Kind};
use std::collections::{BTreeMap, BTreeSet};

/// The cache in FunctionNVar holds at most 100 results.
pub const MAX_RESULTS: usize = 100;
/// Bounded by the same output budget as expression text, including
/// the command, parameter and order.
pub const MAX_KEY_BYTES: usize = (1 << 20) + 128;

pub(super) fn fractional(e: &Entry) -> bool {
    e.nodes
        .iter()
        .any(|node| matches!(node, Node::Un(Un::FractionalPart, _)))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CasOperation {
    Derivative(u32),
    Integral,
}

/// A query can survive an XML round trip under an older coefficient
/// name. It stays in the map and only becomes active again if the name
/// matches at a later load.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NanCasState {
    Pending,
    Restored,
    Inactive,
}

impl CasOperation {
    fn query(c: &Construction, d: CalculusDef) -> Option<(Id, Self)> {
        match d {
            CalculusDef::Derivative {
                function,
                order,
                mode: DerivativeMode::Symbolic,
            } => {
                let order = derivative_order(c, order)?;
                (order > 0).then_some((gid(function), Self::Derivative(order)))
            }
            CalculusDef::IndefiniteIntegral {
                function,
                numeric: false,
                ..
            } => Some((gid(function), Self::Integral)),
            CalculusDef::DefiniteIntegral {
                function,
                numeric: false,
                ..
            } => {
                let e = source_entry(c, gid(function))?;
                (!is_conditional(e, e.root) && !includes_division_by_var(&e.nodes, e.root))
                    .then_some((gid(function), Self::Integral))
            }
            _ => None,
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        let key = key.strip_suffix(']')?;
        if key.starts_with("Integral[") {
            Some(Self::Integral)
        } else {
            let (_, order) = key.strip_prefix("Derivative[")?.rsplit_once(',')?;
            let order = order.parse().ok()?;
            (order > 0).then_some(Self::Derivative(order))
        }
    }

    fn body<'a>(self, key: &'a str, variable: &str) -> Option<&'a str> {
        match self {
            Self::Integral => key
                .strip_prefix("Integral[")?
                .strip_suffix(&format!(",{variable}]")),
            Self::Derivative(n) => key
                .strip_prefix("Derivative[")?
                .strip_suffix(&format!(",{variable},{n}]")),
        }
    }

    fn key(self, body: &str, variable: &str) -> String {
        match self {
            Self::Integral => format!("Integral[{body},{variable}]"),
            Self::Derivative(n) => format!("Derivative[{body},{variable},{n}]"),
        }
    }
}

/// After a live rename, GeoGebra can both reuse earlier CAS answers
/// (which already refer to objects) and issue a new request using the
/// earlier text of the same expression. XML loading resets this binding.
#[derive(Default)]
pub(crate) struct CasSymbols {
    names: BTreeMap<Id, String>,
    known: BTreeSet<CasOperation>,
}

impl Construction {
    pub fn has_symbolic_calls(&self, source: Id) -> bool {
        expr::has_cas()
            && self.cas_source(source).is_some()
            && self
                .children(source)
                .any(|reader| self.nan_cas_source(reader) == Some(source))
    }

    pub(crate) fn keep_cas_symbol(&mut self, source: Id, parameter: Id, previous: &str) {
        if !self.kind(parameter).is_number()
            || !self.has_symbolic_calls(source)
            || !self.children(parameter).any(|id| id == source)
            || !crate::script::is_free_output_label(previous)
        {
            return;
        }
        if !self.cas_symbols.contains_key(&source) {
            let mut symbols = CasSymbols::default();
            for reader in self.children(source) {
                if symbols.known.len() >= MAX_RESULTS {
                    break;
                }
                let Def::Calculus(def) = self.def(reader) else {
                    continue;
                };
                if let Some((id, op)) = CasOperation::query(self, def) {
                    if id == source {
                        symbols.known.insert(op);
                    }
                }
            }
            self.cas_symbols.insert(source, symbols);
        }
        if let Some(symbols) = self.cas_symbols.get_mut(&source) {
            symbols
                .names
                .entry(parameter)
                .or_insert_with(|| previous.to_owned());
        }
    }

    #[cfg(feature = "giac")]
    pub(crate) fn cas_coefficient(
        &self,
        source: Option<Id>,
        parent: Id,
        order: Option<u32>,
    ) -> Option<Id> {
        let Some(symbols) = source.and_then(|id| self.cas_symbols.get(&id)) else {
            return Some(parent);
        };
        let op = order.map_or(CasOperation::Integral, CasOperation::Derivative);
        if symbols.known.contains(&op) {
            return Some(parent);
        }
        let Some(name) = symbols.names.get(&parent) else {
            return Some(parent);
        };
        self.id(name).filter(|&id| self.kind(id).is_number())
    }

    /// Readers built after a live rename that can bind differently
    /// once the file reconstructs the symbolic expression.
    pub fn rebound_cas_readers(&self) -> Vec<Id> {
        let mut readers = Vec::new();
        for (&source, symbols) in &self.cas_symbols {
            for child in self.children(source) {
                if let Def::Calculus(def) = self.def(child) {
                    if CasOperation::query(self, def)
                        .is_some_and(|(id, op)| id == source && !symbols.known.contains(&op))
                    {
                        readers.push(child);
                    }
                }
            }
        }
        readers
    }

    pub fn reset_cas_symbols(&mut self) -> bool {
        if self.cas_symbols.is_empty() {
            return false;
        }
        for source in std::mem::take(&mut self.cas_symbols).into_keys() {
            self.update_cas_readers(source);
        }
        true
    }

    fn cas_source(&self, id: Id) -> Option<(&str, String)> {
        self.cas_input(id, false)
    }

    fn cas_input(&self, id: Id, derivative: bool) -> Option<(&str, String)> {
        if self.kind(id) != Kind::Function || self.label(id).starts_with('\0') {
            return None;
        }
        let e = source_entry(self, id)?;
        // The no-CAS Desktop reports NaN for fractionalPart when a
        // symbolic request reaches the CAS. Polynomials with a constant
        // fractionalPart coefficient are handled before that request.
        if !derivative && !fractional(e) {
            return None;
        }
        let work = expr::work_deadline()
            .saturating_sub(expr::work_done())
            .min(expr::MAX_PRESENTATION_WORK);
        let mut builder = Builder::function(e);
        builder.limit_expansion(work);
        let polynomial = builder.expand(self, e.root).is_ok();
        if !expr::reserve_work(work - builder.expansion_left())
            || builder.expansion_spent()
            || polynomial
        {
            return None;
        }
        Some((e.variable(self), self.symbolic_cas_expression(e)?))
    }

    /// The cache is owned by the source, not a particular reader.
    pub fn nan_cas_source(&self, reader: Id) -> Option<Id> {
        let Def::Calculus(d) = self.def(reader) else {
            return None;
        };
        let (source, _) = CasOperation::query(self, d)?;
        Some(source)
    }

    /// Persist the symbolic expression at the time of the request. A
    /// subsequent rename reuses that expression until the next file read.
    pub(crate) fn remember_step_derivative(&mut self, id: Id, order: u32) {
        if order == 0 || expr::has_cas() {
            return;
        }
        let operation = CasOperation::Derivative(order);
        let saved = self.cas_nan.get(&id);
        if saved.is_some_and(|s| {
            s.iter().any(|(key, state)| {
                *state != NanCasState::Inactive && CasOperation::from_key(key) == Some(operation)
            })
        }) {
            return;
        }
        let Some((variable, body)) = self.cas_input(id, true) else {
            return;
        };
        let body = saved
            .into_iter()
            .flat_map(|map| map.iter())
            .find_map(|(key, state)| {
                if *state == NanCasState::Inactive {
                    return None;
                }
                CasOperation::from_key(key)?.body(key, variable)
            })
            .unwrap_or(&body);
        let key = operation.key(body, variable);
        if key.len() <= MAX_KEY_BYTES {
            self.store_nan_cas(id, &key, NanCasState::Pending);
        }
    }

    pub(crate) fn reload_step_derivatives(&mut self, id: Id) {
        if let Some(saved) = self.cas_nan.get_mut(&id) {
            // The XML handler collects the text in key order before
            // inserting it into FunctionNVar's bounded map.
            saved
                .make_contiguous()
                .sort_unstable_by(|a, b| a.0.cmp(&b.0));
            let keys: Vec<_> = saved
                .iter()
                .map(|(key, _)| key)
                .filter(|key| key.starts_with("Derivative["))
                .cloned()
                .collect();
            for key in keys {
                self.remember_nan_cas(id, &key);
            }
        }
    }

    /// Results for the XML of a named source, including calls whose
    /// dependent object has since been deleted.
    pub fn nan_cas_keys(&self, id: Id) -> Vec<String> {
        let saved = self.cas_nan.get(&id);
        let derivative = saved.is_some();
        let Some((variable, body)) = self.cas_input(id, derivative) else {
            return Vec::new();
        };
        let keys = saved.into_iter().flatten().map(|(key, _)| key);
        if !source_entry(self, id).is_some_and(fractional) {
            return keys
                .filter(|key| {
                    matches!(
                        CasOperation::from_key(key),
                        Some(CasOperation::Derivative(_))
                    )
                })
                .cloned()
                .collect();
        }
        let mut keys: BTreeSet<String> = keys.cloned().collect();
        if expr::has_cas() {
            return keys.into_iter().collect();
        }
        // FunctionNVar shares one symbolic rendering across all operations
        // until XML loading rebuilds the expression. A rename alone does
        // not update the rendering, even for an operation requested later.
        let body = saved
            .into_iter()
            .flat_map(|map| map.iter())
            .find_map(|(key, state)| {
                if *state == NanCasState::Inactive {
                    return None;
                }
                CasOperation::from_key(key)?.body(key, variable)
            })
            .unwrap_or(&body);
        for child in self.children(id) {
            if keys.len() >= MAX_RESULTS {
                break;
            }
            if let Some(record) = self.calculus_record(child) {
                for &order in &record.cas_orders {
                    if keys.len() >= MAX_RESULTS {
                        break;
                    }
                    keys.insert(CasOperation::Derivative(order).key(body, variable));
                }
            }
            if keys.len() >= MAX_RESULTS {
                break;
            }
            if let Def::Calculus(d) = self.def(child) {
                if let Some((source, op)) = CasOperation::query(self, d) {
                    if source == id {
                        keys.insert(op.key(body, variable));
                    }
                }
            }
        }
        keys.into_iter().collect()
    }

    /// Rebind one result when restoring an XML file or undo point. Only a
    /// literal match is ever used to evaluate a reader.
    pub fn remember_nan_cas(&mut self, id: Id, key: &str) -> Option<NanCasState> {
        if key.len() > MAX_KEY_BYTES {
            return None;
        }
        let op = CasOperation::from_key(key)?;
        let (variable, body) = self.cas_input(id, matches!(op, CasOperation::Derivative(_)))?;
        let current = op.key(&body, variable);
        let state = if key == current {
            NanCasState::Restored
        } else if self.renamed_query(id, variable, key, &current) {
            NanCasState::Inactive
        } else {
            return None;
        };
        self.store_nan_cas(id, key, state).then_some(state)
    }

    /// Recognize only one-to-one name substitutions of direct numeric
    /// parameters. Punctuation, operation, variable and order must agree.
    /// Never parse or execute a key as an expression.
    fn renamed_query(&self, id: Id, variable: &str, key: &str, current: &str) -> bool {
        use crate::bound::words;
        let mut saved = words(key);
        let mut forward = BTreeMap::new();
        let mut reverse = BTreeMap::new();
        let (mut before, mut after) = (0, 0);
        let mut changed = false;
        for (start, name) in words(current) {
            let Some((pos, old)) = saved.next() else {
                return false;
            };
            if key[before..pos] != current[after..start] {
                return false;
            }
            if forward.insert(old, name).is_some_and(|prior| prior != name)
                || reverse.insert(name, old).is_some_and(|prior| prior != old)
            {
                return false;
            }
            if old != name {
                if old == variable
                    || name == variable
                    || !crate::script::is_free_output_label(old)
                    || !self.id(name).is_some_and(|p| {
                        self.kind(p).is_number() && self.children(p).any(|reader| reader == id)
                    })
                {
                    return false;
                }
                changed = true;
            }
            before = pos + old.len();
            after = start + name.len();
        }
        changed
            && key[before..] == current[after..]
            && forward
                .iter()
                .all(|(old, new)| old == new || !reverse.contains_key(old))
    }

    /// A live rename keeps the active rendering, including its original
    /// key. Only the next XML load reclassifies the saved results.
    pub(crate) fn replay_nan_cas(&mut self, id: Id, key: &str, state: NanCasState) {
        if key.len() > MAX_KEY_BYTES {
            return;
        }
        let Some(op) = CasOperation::from_key(key) else {
            return;
        };
        if self
            .cas_input(id, matches!(op, CasOperation::Derivative(_)))
            .is_none()
        {
            return;
        }
        // Journal replay may already have evaluated a step under a new
        // parameter name. Its transient request is replaced by the one
        // made before the rename. Keep inactive keys from earlier loads.
        if state != NanCasState::Inactive && matches!(op, CasOperation::Derivative(_)) {
            if let Some(saved) = self.cas_nan.get_mut(&id) {
                saved.retain(|(other, old)| {
                    *old != NanCasState::Pending
                        || other == key
                        || CasOperation::from_key(other) != Some(op)
                });
            }
        }
        self.store_nan_cas(id, key, state);
    }

    fn store_nan_cas(&mut self, id: Id, key: &str, state: NanCasState) -> bool {
        let saved = self.cas_nan.entry(id).or_default();
        let old = if let Some((_, previous)) = saved.iter_mut().find(|(k, _)| k == key) {
            if *previous == state {
                return false;
            }
            Some(std::mem::replace(previous, state))
        } else {
            // MaxSizeHashMap uses insertion order. Looking up an
            // existing request does not make it the newest entry.
            if saved.len() >= MAX_RESULTS {
                saved.pop_front();
            }
            saved.push_back((key.to_owned(), state));
            None
        };
        if state == NanCasState::Restored || old == Some(NanCasState::Restored) {
            self.update_cas_readers(id);
        }
        true
    }

    pub fn nan_cas_state(&self, id: Id, key: &str) -> NanCasState {
        self.cas_nan
            .get(&id)
            .and_then(|saved| {
                saved
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, value)| *value)
            })
            .unwrap_or(NanCasState::Pending)
    }

    /// Recompute the numeric fallback that was visible before the
    /// antiderivative cache was re-parsed. Used to check the file's
    /// saved number, which can differ from what the reader will show.
    pub fn integral_before_cas_restore(&self, id: Id) -> Option<f64> {
        if !self.defined_nan_integral(id) {
            return None;
        }
        let Def::Calculus(mut d) = self.def(id) else {
            return None;
        };
        let CalculusDef::DefiniteIntegral { numeric, .. } = &mut d else {
            return None;
        };
        *numeric = true;
        match super::definite_integral(self, &d)? {
            crate::kernel::Value::Number(n) => Some(n),
            _ => None,
        }
    }

    pub(crate) fn defined_nan_integral(&self, id: Id) -> bool {
        if self.cas_nan.is_empty() || self.value(id).is_defined() {
            return false;
        }
        let Def::Calculus(CalculusDef::DefiniteIntegral {
            function,
            a,
            b,
            evaluate,
            numeric: false,
        }) = self.def(id)
        else {
            return false;
        };
        restored_integral(self, gid(function))
            && [function, a, b]
                .into_iter()
                .all(|i| self.value(gid(i)).is_defined())
            && evaluate.is_none_or(|i| super::boolean(self, gid(i)) != Some(false))
    }
}

fn restored(c: &Construction, id: Id, op: CasOperation) -> bool {
    c.cas_nan.get(&id).is_some_and(|map| {
        map.iter().any(|(key, state)| {
            *state == NanCasState::Restored && CasOperation::from_key(key) == Some(op)
        })
    })
}

pub(crate) fn restored_step_derivative(c: &Construction, id: Id, order: u32) -> bool {
    restored(c, id, CasOperation::Derivative(order))
}

pub(super) fn restored_integral(c: &Construction, id: Id) -> bool {
    restored(c, id, CasOperation::Integral)
}

/// A freshly failed symbolic operation is undefined. After XML parsing
/// its stored NaN is a function object, undefined at every argument.
pub(super) fn restored_function(c: &Construction, d: &CalculusDef) -> Option<Entry> {
    if c.cas_nan.is_empty() {
        return None;
    }
    let (source, op) = CasOperation::query(c, *d)?;
    if !restored(c, source, op) {
        return None;
    }
    let entry = source_entry(c, source)?;
    let mut b = Builder::function(entry);
    let root = b.push(Node::Num(f64::NAN));
    let mut tree = expr::function_entry(c, b.finish(c, root).ok()?);
    tree.take_variable(c, entry);
    Some(tree)
}
