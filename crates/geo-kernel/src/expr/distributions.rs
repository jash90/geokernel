//! The distribution a scalar distribution command keeps between computes
//! (`AlgoDistribution.getDist`).
//!
//! The reference algorithm keeps the parameters of its last compute and the
//! last distribution object it built. When the parameters equal the kept
//! ones it reuses that object. Otherwise it stores the new parameters
//! first and builds a new object, which commons-math refuses for a
//! non-positive scale or shape. The refused build leaves the old object in
//! place, so the next compute with the same parameters (a moved sample, a
//! new probability, the same value typed again) shows the old
//! distribution's value.
//!
//! A command node keeps that state in its tree. One compute of the
//! reference is one step of the state. The step is staged while the tree is
//! evaluated and committed once per update of the object, so evaluating a
//! tree several times in one update steps it once. A node steps when its
//! inputs differ from those of its last step: in the reference an input
//! changed only if it was updated, which computes the algorithm. An update
//! of the same values computes it too. That matters only for a node whose
//! last build failed while an older distribution stayed (an armed node);
//! the construction names the objects that its update cascade reaches so
//! that such a node steps there as well. A rebuild of the reference
//! construction (an undo, a reload, a redefinition that rebuilds) makes
//! new algorithms, which [`Distributions::reset`] models.

use std::sync::{Mutex, MutexGuard};

use super::eval::{Ctx, Env, Lists};
use super::{children, Entry, Node};

/// Function and sequence algorithms keep scalar commands that have no
/// local parameter as separate numeric helpers.
pub(super) fn scalar_helpers(nodes: &[Node]) -> Box<[u32]> {
    let mut reads_parameter = Vec::with_capacity(nodes.len());
    let mut helpers = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        let local = matches!(node, Node::Var | Node::VarY | Node::Local(..))
            || children(node).any(|child| reads_parameter[child as usize]);
        reads_parameter.push(local);
        if !local
            && matches!(node, Node::Probability(op, ..)
                if super::commands::probability::kept_distribution(*op).is_some())
        {
            helpers.push(i as u32);
        }
    }
    helpers.into_boxed_slice()
}

/// AlgoSequence updates the expression's own algorithm again after it
/// updates the local variable's cascade.
pub(super) fn sequence_distributions(nodes: &[Node]) -> Box<[u32]> {
    let mut direct: Vec<u32> = nodes
        .iter()
        .filter_map(|node| match *node {
            Node::Seq(expression, ..)
                if matches!(nodes[expression as usize], Node::Probability(op, ..)
                    if super::commands::probability::kept_distribution(op).is_some()) =>
            {
                Some(expression)
            }
            _ => None,
        })
        .collect();
    direct.sort_unstable();
    direct.dedup();
    direct.into_boxed_slice()
}

pub(super) fn refresh_helpers(c: &crate::Construction, entry: &Entry) {
    if entry.distribution_helpers.is_empty() {
        return;
    }
    let meter = Lists::new(Vec::new());
    let ctx = Ctx::<true> {
        meter: Some(&meter),
        ..Ctx::new(c, entry, &Env::None)
    };
    for &node in &entry.distribution_helpers {
        if ctx.stop(1) {
            break;
        }
        ctx.full_number(node);
    }
}

/// The commons-math distribution a command builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Normal,
    Exponential,
    Cauchy,
    Weibull,
    Gamma,
    ChiSquared,
    T,
    F,
}

impl Family {
    /// Whether the distribution constructor accepts the parameters
    /// (`NotStrictlyPositiveException` otherwise). The exponential command
    /// passes the reciprocal of its rate as the mean.
    fn builds(self, [a, b]: [f64; 2]) -> bool {
        match self {
            Self::Normal | Self::Cauchy => b > 0.0,
            Self::Weibull | Self::Gamma | Self::F => a > 0.0 && b > 0.0,
            Self::Exponential => 1.0 / a > 0.0,
            // The chi-squared distribution builds a gamma distribution
            // with half the degrees of freedom as its shape.
            Self::ChiSquared => a / 2.0 > 0.0,
            Self::T => a > 0.0,
        }
    }
}

/// What a command kept after its last compute.
#[derive(Clone, Copy, Debug)]
pub(crate) struct State {
    /// The bits of the inputs of the last compute.
    inputs: [u64; 4],
    /// `lastParam` and `lastParam2`.
    key: Option<[f64; 2]>,
    /// The parameters of the kept distribution (`realDistribution`).
    built: Option<[f64; 2]>,
    /// The last build failed while an older distribution stayed: computing
    /// again with the same inputs shows the older distribution.
    armed: bool,
    /// The result of the last compute.
    out: f64,
    /// The last compute of a command of [`kept`] left the result as it
    /// was.
    kept: bool,
}

impl State {
    /// Whether the state depends on more than the current parameters, so
    /// that a later compute can differ from the compute of a new algorithm.
    fn historical(&self) -> bool {
        if self.kept {
            // A new algorithm's output starts at zero.
            return self.out.to_bits() != 0;
        }
        match (self.key, self.built) {
            (Some(key), Some(built)) => key.map(f64::to_bits) != built.map(f64::to_bits),
            _ => false,
        }
    }

    /// One compute of the reference algorithm.
    fn step(
        previous: Option<State>,
        family: Family,
        params: [f64; 2],
        defined: bool,
        inputs: [u64; 4],
        evaluate: impl FnOnce([f64; 2]) -> f64,
    ) -> State {
        let mut next = previous.unwrap_or(State {
            inputs,
            key: None,
            built: None,
            armed: false,
            out: f64::NAN,
            kept: false,
        });
        next.inputs = inputs;
        if !defined {
            // An undefined input leaves the result undefined before
            // `getDist` is called.
            next.armed = false;
            next.out = f64::NAN;
            return next;
        }
        let used = if next.built.is_some() && next.key == Some(params) {
            next.built
        } else {
            next.key = Some(params);
            if family.builds(params) {
                next.built = Some(params);
            }
            next.built.filter(|_| family.builds(params))
        };
        next.armed = used.is_none() && next.built.is_some();
        next.out = used.map_or(f64::NAN, evaluate);
        next
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Records {
    committed: Vec<(u32, State)>,
    staged: Vec<(u32, State)>,
}

fn put(states: &mut Vec<(u32, State)>, node: u32, state: State) {
    match states.iter_mut().find(|(n, _)| *n == node) {
        Some(slot) => slot.1 = state,
        None => states.push((node, state)),
    }
}

fn get(states: &[(u32, State)], node: u32) -> Option<State> {
    states.iter().find(|(n, _)| *n == node).map(|&(_, s)| s)
}

/// The states of the distribution commands of one tree, by node.
#[derive(Default)]
pub(crate) struct Distributions(Mutex<Records>);

impl Clone for Distributions {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.records().clone()))
    }
}

impl Distributions {
    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Drops the steps staged by evaluations outside an update.
    pub(super) fn begin(&self) {
        self.records().staged.clear();
    }

    /// Keeps the staged steps. Returns whether a step changed a state that
    /// depends on history, which a coalesced journal could not replay, and
    /// whether a node is armed now.
    pub(super) fn commit(&self) -> (bool, bool) {
        let mut records = self.records();
        let Records { committed, staged } = &mut *records;
        let mut history = false;
        for (node, state) in staged.drain(..) {
            let before = get(committed, node);
            history |= state.historical() || before.is_some_and(|s| s.historical());
            put(committed, node, state);
        }
        (history, committed.iter().any(|(_, s)| s.armed))
    }

    /// Whether a command built no distribution at all: its parameters were
    /// refused at every compute so far.
    pub(super) fn failed(&self) -> bool {
        self.records()
            .committed
            .iter()
            .any(|(_, s)| s.key.is_some() && s.built.is_none())
    }

    pub(super) fn armed(&self) -> bool {
        self.records().committed.iter().any(|(_, s)| s.armed)
    }

    /// Forgets the states that a new algorithm would not have. Returns
    /// whether one was forgotten.
    pub(super) fn reset(&self) -> bool {
        let mut records = self.records();
        records.staged.clear();
        let before = records.committed.len();
        records.committed.retain(|(_, s)| !s.historical());
        records.committed.len() != before
    }

    pub(super) fn snapshot(&self) -> Records {
        self.records().clone()
    }

    pub(super) fn restore(&self, records: Records) {
        *self.records() = records;
    }
}

/// The objects the current update cascade reaches, by index and in
/// order, while it steps armed nodes (see the module documentation), and
/// the expression of an object redefined with the definition it has.
#[derive(Default)]
pub(crate) struct Cascade {
    reached: Option<Vec<usize>>,
    own: Option<u32>,
}

impl Cascade {
    pub(super) fn set(&mut self, reached: Option<Vec<usize>>, own: Option<u32>) {
        self.reached = reached;
        self.own = own;
    }

    fn reaches(&self, c: &crate::Construction, e: &super::Entry, node: u32) -> bool {
        // `Construction.replace` computes the algorithm of an object that
        // is redefined with the definition it has.
        if let Some(own) = self.own {
            if node == e.root
                && c.exprs
                    .entries
                    .get(own as usize)
                    .is_some_and(|own| std::ptr::eq(own, e))
            {
                return true;
            }
        }
        let Some(reached) = self.reached.as_deref() else {
            return false;
        };
        let reached = |id: crate::kernel::Id| reached.binary_search(&id.0).is_ok();
        let mut pending = vec![node];
        while let Some(i) = pending.pop() {
            let node = &e.nodes[i as usize];
            let hit = match *node {
                Node::Obj(id)
                | Node::ObjectDefined(id)
                | Node::IntervalBound(_, id)
                | Node::FunctionObject(id)
                | Node::CellItem(id)
                | Node::CellWatch(id)
                | Node::ItemObject(id)
                | Node::Apply(id, _)
                | Node::Apply2(id, ..)
                | Node::ApplyN(id, ..) => reached(id),
                Node::Cmd(def, _) => def.parents().as_slice().iter().any(|&p| reached(p)),
                _ => false,
            };
            if hit {
                return true;
            }
            pending.extend(children(node));
        }
        false
    }
}

/// The result of the distribution command at `node`, whose parameters are
/// `params` and whose other inputs have the bits `inputs`. `evaluate` gives
/// the result of a distribution with the parameters it is passed.
pub(super) fn compute<const M: bool>(
    ctx: &Ctx<'_, M>,
    node: u32,
    family: Family,
    params: [f64; 2],
    defined: bool,
    inputs: [u64; 4],
    evaluate: impl FnOnce([f64; 2]) -> f64,
) -> f64 {
    let helper = ctx.e.distribution_helpers.binary_search(&node).is_ok();
    let records = &ctx.e.distributions;
    if !helper && ctx.locals.is_some() && matches!(ctx.env, Env::None) {
        let mut records = records.records();
        let mut previous = get(&records.staged, node).or_else(|| get(&records.committed, node));
        if ctx.e.sequence_distributions.binary_search(&node).is_ok() {
            previous = Some(State::step(
                previous,
                family,
                params,
                defined,
                inputs,
                |_| f64::NAN,
            ));
        }
        let next = State::step(previous, family, params, defined, inputs, evaluate);
        put(&mut records.staged, node, next);
        return next.out;
    }
    if ctx.locals.is_some() || !matches!(ctx.env, Env::None) {
        if helper {
            let records = records.records();
            let staged = matches!(ctx.env, Env::None)
                .then(|| get(&records.staged, node))
                .flatten();
            if let Some(state) = staged.or_else(|| get(&records.committed, node)) {
                if state.inputs == inputs {
                    return state.out;
                }
            }
        }
        // A parameter-dependent command is evaluated at the current sample.
        return State::step(None, family, params, defined, inputs, evaluate).out;
    }
    if (ctx.e.function || matches!(ctx.node(ctx.e.root), Node::SystemFunction(..))) && !helper {
        return State::step(None, family, params, defined, inputs, evaluate).out;
    }
    let previous = get(&records.records().committed, node);
    let steps = previous.is_none_or(|s| {
        s.inputs != inputs || s.armed && ctx.c.exprs.cascade.reaches(ctx.c, ctx.e, node)
    });
    if !steps {
        return previous.map_or(f64::NAN, |s| s.out);
    }
    let next = State::step(previous, family, params, defined, inputs, evaluate);
    put(&mut records.records().staged, node, next);
    next.out
}

/// The result of the command at `node` whose compute can leave its output
/// as it was (`AlgoMedian`, `AlgoQ1`, `AlgoQ3`): `compute` gives `None`
/// then, and a new output is zero. Kept like a distribution state, so a
/// rebuild forgets it.
pub(super) fn kept<const M: bool>(
    ctx: &Ctx<'_, M>,
    node: u32,
    compute: impl FnOnce() -> Option<f64>,
) -> f64 {
    let result = compute();
    if ctx.e.function || ctx.locals.is_some() || !matches!(ctx.env, Env::None) {
        // Each sample or element is the output of a new algorithm.
        return result.unwrap_or(0.0);
    }
    let records = &ctx.e.distributions;
    let out =
        result.unwrap_or_else(|| get(&records.records().committed, node).map_or(0.0, |s| s.out));
    let state = State {
        inputs: [0; 4],
        key: None,
        built: None,
        armed: false,
        out,
        kept: result.is_none(),
    };
    put(&mut records.records().staged, node, state);
    out
}
