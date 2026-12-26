//! The numbers the random commands of one tree drew (`random()`,
//! `RandomBetween`, `RandomUniform`, ...).
//!
//! In the reference `random()` is a hidden free number and a random command
//! inside an expression a hidden algorithm; both are inputs of the object's
//! algorithm, and every update of that algorithm draws them again
//! (`AlgoElement.updateUnlabeledRandomGeos`), as does a labelled random
//! command whenever it computes. A command node keeps its numbers here, by
//! node and by the positions of the `Sequence` and `Zip` variables around
//! it, so that each element of a sequence draws its own number. The numbers
//! of one update are staged while the tree is evaluated and committed once,
//! so evaluating a tree several times in one update draws once. A tree that
//! is read outside an update (the samples of a function) draws once per
//! update of its object and keeps that number.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

static STAMPS: AtomicU64 = AtomicU64::new(1);

/// Which number of a tree: the node, the positions of the variables around
/// it from the innermost out, and the index of the number in the command.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    pub(super) node: u32,
    pub(super) path: Vec<u32>,
    pub(super) item: u32,
}

#[derive(Clone, Debug)]
struct Draw {
    /// The bits of the inputs the number was drawn for.
    inputs: [u64; 2],
    value: f64,
    /// The update that drew it.
    generation: u64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Records {
    committed: HashMap<Key, Draw>,
    staged: HashMap<Key, Draw>,
    /// Whether an update of the object is in progress.
    updating: bool,
    /// The number of updates so far.
    generation: u64,
    /// The last update, told from every other one of the process.
    stamp: u64,
    /// Numbers given to the next update (`SetRandomValue`), and whether a
    /// number the command refuses is drawn again (a file that loads) or
    /// leaves the old one (`SetValue`).
    given: Option<(HashMap<Key, f64>, Refused)>,
    /// The numbers given to the update in progress.
    giving: Option<(HashMap<Key, f64>, Refused)>,
}

/// What a random command does with a number it refuses to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    Draw,
    Keep,
}

/// The item of a key that keeps the length of a random list.
pub(super) const LENGTH: u32 = u32::MAX;

/// How a command reuses what it drew before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reuse {
    /// A new number at every update.
    Never,
    /// The number of the last update while the inputs stay equal
    /// (`AlgoRandomFixed`).
    SameInputs,
}

/// The records of a tree with a random command; `None` for any other
/// tree, which keeps nothing.
#[derive(Default)]
pub(crate) struct Draws(Mutex<Option<Box<Records>>>);

impl Clone for Draws {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.lock().clone()))
    }
}

impl Draws {
    pub(super) fn new(random: bool) -> Self {
        Self(Mutex::new(random.then(Box::default)))
    }

    pub(super) fn has_records(&self) -> bool {
        self.lock().is_some()
    }

    pub(super) fn restart(&self) -> bool {
        let mut records = self.lock();
        let Some(records) = records.as_deref_mut() else {
            return false;
        };
        *records = Records::default();
        true
    }

    fn lock(&self) -> MutexGuard<'_, Option<Box<Records>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn with<R>(&self, f: impl FnOnce(&mut Records) -> R) -> R {
        f(self.lock().get_or_insert_with(Box::default))
    }

    /// An update of the object starts.
    pub(super) fn begin(&self) {
        if let Some(r) = self.lock().as_mut() {
            r.staged.clear();
            r.updating = true;
            r.giving = r.given.take();
            r.generation += 1;
            r.stamp = STAMPS.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// What changes whenever the tree draws new numbers.
    pub(super) fn stamp(&self) -> Option<u64> {
        self.lock().as_ref().map(|r| r.stamp)
    }

    /// Whether the update in progress is the first of the object: the
    /// reference makes its random commands then, which draws once.
    pub(super) fn first_update(&self) -> bool {
        self.lock().as_ref().is_some_and(|r| r.generation == 1)
    }

    pub(super) fn is_restoring(&self) -> bool {
        self.lock().as_ref().is_some_and(|r| r.giving.is_some())
    }

    /// The update is done: its numbers are kept.
    pub(super) fn commit(&self) {
        if let Some(r) = self.lock().as_mut() {
            let Records {
                committed, staged, ..
            } = &mut **r;
            committed.extend(staged.drain());
            r.updating = false;
            r.giving = None;
        }
    }

    /// The number `key` for the inputs `inputs`; `draw` gives a new one.
    /// A restored number is kept as `restored` gives it, or drawn again
    /// when that gives `None`.
    pub(super) fn get(
        &self,
        key: Key,
        inputs: [u64; 2],
        reuse: Reuse,
        restored: impl FnOnce(f64) -> Option<f64>,
        draw: impl FnOnce() -> f64,
    ) -> f64 {
        let mut guard = self.lock();
        let r = guard.get_or_insert_with(Box::default);
        if r.updating {
            if let Some(d) = r.staged.get(&key) {
                return d.value;
            }
        }
        let generation = r.generation;
        let given = r
            .giving
            .as_ref()
            .and_then(|(given, refused)| Some((*given.get(&key)?, *refused)));
        if let (Some((v, _)), Reuse::Never) = (given, reuse) {
            if !key.path.is_empty() {
                // `AlgoSequence.setRandomValue` computes the element first
                // and keeps what it drew when the command refuses `v`
                drop(guard);
                let drawn = draw();
                let value = restored(v).unwrap_or(drawn);
                self.keep(key, inputs, value, generation);
                return value;
            }
        }
        let committed = r.committed.get(&key);
        let kept = match (given, reuse) {
            (Some((v, refused)), Reuse::Never) => restored(v).or(match refused {
                Refused::Keep => committed.map(|d| d.value),
                Refused::Draw => None,
            }),
            (_, Reuse::SameInputs) => committed.filter(|d| d.inputs == inputs).map(|d| d.value),
            (None, Reuse::Never) if r.updating => None,
            (None, Reuse::Never) => committed
                .filter(|d| d.generation == generation)
                .map(|d| d.value),
        };
        drop(guard);
        let value = kept.unwrap_or_else(draw);
        self.keep(key, inputs, value, generation);
        value
    }

    fn keep(&self, key: Key, inputs: [u64; 2], value: f64, generation: u64) {
        self.with(|r| {
            let draw = Draw {
                inputs,
                value,
                generation,
            };
            if r.updating {
                r.staged.insert(key, draw);
            } else {
                r.committed.insert(key, draw);
            }
        });
    }

    /// The number kept for `key` before the update in progress.
    pub(super) fn before(&self, key: &Key) -> Option<f64> {
        let r = self.lock();
        r.as_ref()?.committed.get(key).map(|d| d.value)
    }

    /// The inputs `key` was drawn for before the update in progress.
    pub(super) fn inputs_before(&self, key: &Key) -> Option<[u64; 2]> {
        let r = self.lock();
        r.as_ref()?.committed.get(key).map(|d| d.inputs)
    }

    /// Keeps `value` for `key` and its inputs with the numbers of this
    /// update.
    pub(super) fn note(&self, key: Key, inputs: [u64; 2], value: f64) {
        let generation = self.with(|r| r.generation);
        self.keep(key, inputs, value, generation);
    }

    /// The numbers the command `node` drew at the root of the tree, the
    /// first first: the numbers of the command, or with `elements` one
    /// number for each element of the `Sequence` at the root.
    pub(super) fn root_values(&self, node: u32, elements: bool) -> Vec<f64> {
        let r = self.lock();
        let Some(r) = r.as_ref() else {
            return Vec::new();
        };
        let mut values: Vec<_> = r
            .committed
            .iter()
            .filter(|(key, _)| key.node == node && key.item != LENGTH)
            .filter_map(|(key, d)| match (elements, key.path.as_slice()) {
                (false, []) => Some((key.item, d.value)),
                (true, &[i]) if key.item == 0 => Some((i, d.value)),
                _ => None,
            })
            .collect();
        values.sort_by_key(|&(i, _)| i);
        values.into_iter().map(|(_, v)| v).collect()
    }

    /// Gives the numbers of [`Draws::root_values`] to the next update.
    pub(super) fn give_root(&self, node: u32, elements: bool, values: &[f64], refused: Refused) {
        let given = values
            .iter()
            .enumerate()
            .map(|(i, &value)| {
                let i = i as u32;
                let (path, item) = if elements {
                    (vec![i], 0)
                } else {
                    (Vec::new(), i)
                };
                (Key { node, path, item }, value)
            })
            .collect();
        self.with(|r| r.given = Some((given, refused)));
    }

    pub(super) fn snapshot(&self) -> Option<Box<Records>> {
        self.lock().clone()
    }

    pub(super) fn restore(&self, records: Option<Box<Records>>) {
        *self.lock() = records;
    }
}
