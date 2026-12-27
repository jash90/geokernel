//! Failed symbolic calls that the reference saves as NaN on their source
//! function (FunctionNVar.evalCasCommand and printCASevalMapXML).
//! Only the literal NaN is read here. Neither keys nor results are executed.

use super::{
    derivative_order, gid, includes_division_by_var, is_conditional, source_entry, Builder,
    CalculusDef, DerivativeMode,
};
use crate::expr::{self, Entry, Node, Un};
use crate::kernel::{Construction, Def, Id, Kind};
use std::collections::BTreeMap;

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
pub(crate) enum CasOperation {
    Derivative(u32),
    Integral,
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

    fn key(self, body: &str, variable: &str) -> String {
        match self {
            Self::Integral => format!("Integral[{body},{variable}]"),
            Self::Derivative(n) => format!("Derivative[{body},{variable},{n}]"),
        }
    }
}

impl Construction {
    fn cas_source(&self, id: Id) -> Option<(&str, String)> {
        if self.kind(id) != Kind::Function || self.label(id).starts_with('\0') {
            return None;
        }
        let e = source_entry(self, id)?;
        // The no-CAS Desktop reports NaN for fractionalPart when a
        // symbolic request reaches the CAS. Polynomials with a constant
        // fractionalPart coefficient are handled before that request.
        if !fractional(e) {
            return None;
        }
        if Builder::function(e).expand(self, e.root).is_ok() {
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

    /// Results for the XML of a named source, including calls whose
    /// dependent object has since been deleted.
    pub fn nan_cas_keys(&self, id: Id) -> Vec<String> {
        let Some((variable, body)) = self.cas_source(id) else {
            return Vec::new();
        };
        let mut keys = BTreeMap::new();
        if let Some(saved) = self.cas_nan.get(&id) {
            for (&op, (key, _)) in saved {
                keys.insert(op, key.clone());
            }
        }
        if expr::has_cas() {
            return keys.into_values().collect();
        }
        for child in self.children(id) {
            if keys.len() >= MAX_RESULTS {
                break;
            }
            if let Some(record) = self.calculus_record(child) {
                for &order in &record.cas_orders {
                    if keys.len() >= MAX_RESULTS {
                        break;
                    }
                    let op = CasOperation::Derivative(order);
                    keys.entry(op).or_insert_with(|| op.key(&body, variable));
                }
            }
            if keys.len() >= MAX_RESULTS {
                break;
            }
            if let Def::Calculus(d) = self.def(child) {
                if let Some((source, op)) = CasOperation::query(self, d) {
                    if source == id {
                        keys.entry(op).or_insert_with(|| op.key(&body, variable));
                    }
                }
            }
        }
        keys.into_values().collect()
    }

    /// A file (or an undo point) parses the cache anew. A miss remains
    /// a normal symbolic request. In particular renaming a parameter can
    /// leave an old key that must not match the new expression.
    pub fn remember_nan_cas(&mut self, id: Id, key: &str, restored: bool) -> bool {
        let Some(op) = CasOperation::from_key(key) else {
            return false;
        };
        let Some((variable, body)) = self.cas_source(id) else {
            return false;
        };
        if restored && op.key(&body, variable) != key {
            return false;
        }
        self.store_nan_cas(id, key, op, restored)
    }

    /// Renaming a coefficient leaves the previous query and NaN result in
    /// the first file. A subsequent load misses that key and recomputes.
    /// Recognize a single parameter rename without evaluating saved text.
    pub fn stale_integral_key(&self, id: Id, key: &str) -> bool {
        use crate::bound::words;
        if !key.starts_with("Integral[") || key.len() > MAX_KEY_BYTES {
            return false;
        }
        let Some((variable, body)) = self.cas_source(id) else {
            return false;
        };
        let current = CasOperation::Integral.key(&body, variable);
        let mut saved = words(key);
        let mut rename = None;
        let (mut before, mut after) = (0, 0);
        for (start, name) in words(&current) {
            let Some((pos, old)) = saved.next() else {
                return false;
            };
            if key[before..pos] != current[after..start] {
                return false;
            }
            if old != name {
                if rename.is_none() {
                    if old == variable
                        || name == variable
                        || self.id(old).is_some()
                        || !crate::script::is_free_output_label(old)
                        || !self.id(name).is_some_and(|p| {
                            self.kind(p).is_number() && self.children(p).any(|reader| reader == id)
                        })
                    {
                        return false;
                    }
                    rename = Some((old, name));
                } else if rename != Some((old, name)) {
                    return false;
                }
            }
            before = pos + old.len();
            after = start + name.len();
        }
        // Every occurrence of the parameter must have been renamed.
        rename.is_some_and(|(old, new)| {
            !words(key).any(|(_, word)| word == new)
                && !words(&current).any(|(_, word)| word == old)
        }) && key[before..] == current[after..]
    }

    /// The workbench replays an already checked cache entry. A rename
    /// leaves an active result with an old key until the next XML load.
    pub(crate) fn replay_nan_cas(&mut self, id: Id, key: &str, restored: bool) {
        if let Some(op) = CasOperation::from_key(key) {
            if self.cas_source(id).is_some() {
                self.store_nan_cas(id, key, op, restored);
            }
        }
    }

    fn store_nan_cas(&mut self, id: Id, key: &str, op: CasOperation, restored: bool) -> bool {
        if key.len() > MAX_KEY_BYTES {
            return false;
        }
        let saved = self.cas_nan.entry(id).or_default();
        if let Some((old, loaded)) = saved.get(&op) {
            // Deleting another reader cannot turn a restored hit back
            // into a fresh failure.
            if old == key && (*loaded || !restored) {
                return false;
            }
        } else if saved.len() >= MAX_RESULTS {
            return false;
        }
        saved.insert(op, (key.to_owned(), restored));
        if restored {
            self.update_cas_readers(id);
        }
        true
    }

    /// The journal must distinguish a pending XML write from an
    /// already parsed value even after a coefficient was renamed.
    pub fn nan_cas_loaded(&self, id: Id, key: &str) -> bool {
        CasOperation::from_key(key).is_some_and(|op| restored(self, id, op))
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
    c.cas_nan
        .get(&id)
        .and_then(|saved| saved.get(&op))
        .is_some_and(|(_, loaded)| *loaded)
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
