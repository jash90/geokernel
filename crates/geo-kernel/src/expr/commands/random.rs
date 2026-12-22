// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/RandomNumberGenerator.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdRandom.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRandom.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRandomFixed.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomUniform.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomUniformList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomElement.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomDiscrete.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomNormal.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomBinomial.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRandomPoisson.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoShuffle.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoSample.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/CmdSample.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The random numbers: `random()`, `RandomBetween` (`Random`),
//! `RandomUniform`, `RandomNormal`, `RandomBinomial` and `RandomPoisson`;
//! the lists `Shuffle` and `Sample`. What a node drew is kept in its tree (see
//! [`crate::expr::draws`]).

use super::{Ctx, ListOp, Node, Parser, Ty};
use crate::expr::draws::{Key, Reuse, LENGTH};
use crate::expr::lex::Tok;
use crate::expr::list::{Element, Slot};
use crate::expr::{children, Bin};
use crate::expr::{math, NONE};
use crate::kernel::animation::JavaRandom;
use crate::kernel::Value;

pub(super) const NAMES: &[&str] = &[
    "random",
    "Random",
    "RandomBetween",
    "RandomUniform",
    "RandomElement",
    "RandomDiscrete",
    "RandomNormal",
    "RandomBinomial",
    "RandomPoisson",
    "Shuffle",
    "Sample",
];

/// `AlgoSample.SAMPLE_MAXSIZE`: the longest sample.
const SAMPLE_MAX_SIZE: f64 = 10_000.0;

/// The most trials `RandomBinomial` draws for (one number each): past it the
/// number is undefined (the Bounds rule).
pub(crate) const MAX_BINOMIAL_TRIALS: f64 = 16_777_216.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RandomOp {
    /// `random()`, `RandomBetween()`: a number in `[0, 1)`.
    Unit,
    /// `RandomBetween(a, b)` (`AlgoRandom`).
    Between,
    /// `RandomBetween(a, b, true)` (`AlgoRandomFixed`): a new number only
    /// when `a` or `b` changes.
    BetweenFixed,
    /// `RandomUniform(a, b)` (`AlgoRandomUniform`).
    Uniform,
    /// The index of the element `RandomElement(list)` takes, from 1.
    Index,
    /// `RandomDiscrete(values, probabilities)`.
    Discrete,
    /// `RandomNormal(mean, deviation)` (`AlgoRandomNormal`).
    Normal,
    /// `RandomBinomial(n, p)` (`AlgoRandomBinomial`).
    Binomial,
    /// `RandomPoisson(mean)` (`AlgoRandomPoisson`).
    Poisson,
    /// `Shuffle(list)` (`AlgoShuffle`): a list node of the list.
    Shuffle,
    /// `Sample(list, n[, replacement])` (`AlgoSample`).
    Sample,
}

/// Whether the random list `op` takes a list and gives its elements.
pub(in crate::expr) fn takes_list(op: RandomOp) -> bool {
    matches!(op, RandomOp::Shuffle | RandomOp::Sample)
}

/// The type of `Shuffle` and `Sample`: the list they read, a number and a
/// boolean.
pub(in crate::expr) fn list_type(op: RandomOp, args: [Option<Ty>; 3]) -> Result<Ty, String> {
    let list = match args[0] {
        Some(Ty::List(elem)) => Ty::List(elem),
        _ => return Err(format!("`{op:?}` takes a list")),
    };
    match (op, args[1], args[2]) {
        (RandomOp::Shuffle, None, None)
        | (RandomOp::Sample, Some(Ty::Num(_)), None | Some(Ty::Bool)) => Ok(list),
        _ => Err(format!("`{op:?}` does not take these arguments")),
    }
}

/// The command `name` written in any case (`Commands.lookupInternal`).
pub(super) fn command(name: &str) -> Option<&'static str> {
    // XML names the integer command "Random"; "random" is the function.
    NAMES
        .iter()
        .copied()
        .find(|&n| n == name)
        .or_else(|| NAMES.iter().copied().find(|n| n.eq_ignore_ascii_case(name)))
}

pub(super) fn parse(p: &mut Parser, name: &str) -> Result<Option<u32>, String> {
    let Some(name) = command(name) else {
        return Ok(None);
    };
    let start = p.nodes.len();
    // `random()`: no argument at all
    let empty = matches!(
        (
            p.toks.get(p.pos).map(|t| &t.tok),
            p.toks.get(p.pos + 1).map(|t| &t.tok)
        ),
        (Some(Tok::LParen), Some(Tok::RParen))
    );
    let args = if empty {
        p.pos += 2;
        Vec::new()
    } else {
        p.arguments()?
    };
    let node = match (name, args.as_slice()) {
        ("random" | "Random" | "RandomBetween", []) => Node::Random(RandomOp::Unit, [NONE; 2]),
        ("Random" | "RandomBetween", &[a, b]) => Node::Random(RandomOp::Between, [a, b]),
        ("Random" | "RandomBetween", &[a, b, third]) => {
            // `CmdRandom`: a boolean decides when the command is made, a
            // number is the length of a list
            match fixed_flag(p, third) {
                Some(true) => Node::Random(RandomOp::BetweenFixed, [a, b]),
                Some(false) => Node::Random(RandomOp::Between, [a, b]),
                None => Node::RandomList(RandomOp::Between, [a, b, third]),
            }
        }
        ("RandomUniform", &[a, b]) => Node::Random(RandomOp::Uniform, [a, b]),
        ("RandomUniform", &[a, b, n]) => Node::RandomList(RandomOp::Uniform, [a, b, n]),
        ("RandomElement", &[list]) => {
            // the kind of the element is read with a fixed index; the
            // element of the random index follows, as the root
            let one = p.push(Node::Num(1.0));
            let probe = p.element_command(start, list, one, false)?;
            let Node::ListOp(op, list, _) = p.node(probe) else {
                return Err("`RandomElement` takes a list".into());
            };
            let index = p.push(Node::Random(RandomOp::Index, [list, NONE]));
            Node::ListOp(op, list, index)
        }
        ("RandomDiscrete", &[values, probabilities]) => {
            Node::Random(RandomOp::Discrete, [values, probabilities])
        }
        ("RandomNormal", &[a, b]) => Node::Random(RandomOp::Normal, [a, b]),
        ("RandomBinomial", &[a, b]) => Node::Random(RandomOp::Binomial, [a, b]),
        ("RandomPoisson", &[a]) => Node::Random(RandomOp::Poisson, [a, NONE]),
        ("Shuffle", &[list]) => Node::RandomList(RandomOp::Shuffle, [list, NONE, NONE]),
        // `CmdOneListFunction`: numbers or points make the list (`wrapInList`)
        ("Shuffle", items) if p.are_numbers(items) || p.are_points(items) => {
            let first = p.nodes.len() as u32;
            for &a in items {
                p.push(Node::Item(a));
            }
            let list = p.push(Node::List(first, items.len() as u32));
            Node::RandomList(RandomOp::Shuffle, [list, NONE, NONE])
        }
        ("Sample", &[list, n]) => Node::RandomList(RandomOp::Sample, [list, n, NONE]),
        ("Sample", &[list, n, replacement]) => {
            Node::RandomList(RandomOp::Sample, [list, n, replacement])
        }
        ("random", _) => return Err("`random()` takes no arguments".into()),
        _ => return Ok(None),
    };
    Ok(Some(p.push(node)))
}

/// The value of the boolean third argument of `RandomBetween` when the
/// command is made; `None` when it is no boolean.
fn fixed_flag(p: &Parser, flag: u32) -> Option<bool> {
    match p.node(flag) {
        Node::Bool(b) => Some(b),
        Node::Obj(id) => match p.c.value(id) {
            crate::kernel::Value::Bool(b) => Some(b),
            _ => None,
        },
        _ => None,
    }
}

pub(in crate::expr) fn value_type(op: RandomOp, args: [Option<Ty>; 2]) -> Result<Ty, String> {
    let numbers = args
        .iter()
        .take(if op == RandomOp::Poisson { 1 } else { 2 })
        .all(|ty| matches!(ty, Some(Ty::Num(_)) | Some(Ty::Bool)));
    let lists = |n: usize| args[..n].iter().all(|ty| matches!(ty, Some(Ty::List(_))));
    match op {
        RandomOp::Unit => Ok(Ty::Num(0)),
        RandomOp::Index if lists(1) => Ok(Ty::Num(0)),
        RandomOp::Discrete if lists(2) => Ok(Ty::Num(0)),
        RandomOp::Index | RandomOp::Discrete => Err("a random element needs a list".into()),
        _ if numbers => Ok(Ty::Num(0)),
        _ => Err("a random number needs numeric bounds".into()),
    }
}

/// `RandomNumberGenerator.getRandomIntegerBetween`.
pub(crate) fn integer_between(random: &JavaRandom, low: f64, high: f64) -> i32 {
    // make sure 4.000000001 is not rounded up to 5
    let a = math::check_integer(low);
    let b = math::check_integer(high);
    let mut min = a.min(b).ceil() as i32;
    let mut max = a.max(b).floor() as i32;
    // `RandomBetween(5.5, 5.5)`
    if min > max {
        std::mem::swap(&mut min, &mut max);
    }
    let bound = max.wrapping_sub(min).wrapping_add(1);
    random
        .next_int(if bound <= 0 { i32::MAX } else { bound })
        .wrapping_add(min)
}

/// Numeric members of a literal sequence row are separate algorithms.
/// The loop variable updates those algorithms and then the list.
/// AlgoSequence updates the list once more to obtain the row it copies.
pub(super) fn sequence_list_draws<const M: bool>(
    ctx: &Ctx<'_, M>,
    body: u32,
    depth: u32,
) -> Option<Vec<[u32; 2]>> {
    fn scan<const M: bool>(
        ctx: &Ctx<'_, M>,
        node: u32,
        depth: u32,
        draws: &mut Vec<[u32; 2]>,
    ) -> Option<bool> {
        if ctx.stop(1) {
            return None;
        }
        Some(match ctx.node(node) {
            Node::Local(local, _) => local == depth,
            Node::Num(_) | Node::MinusOne | Node::Obj(_) => false,
            Node::Un(_, child) => scan(ctx, child, depth, draws)?,
            Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Pow, left, right) => {
                let left_reads_local = scan(ctx, left, depth, draws)?;
                scan(ctx, right, depth, draws)? || left_reads_local
            }
            Node::Random(RandomOp::Between, bounds)
                if bounds
                    .iter()
                    .all(|&end| matches!(ctx.node(end), Node::Num(_) | Node::Obj(_))) =>
            {
                draws.push(bounds);
                false
            }
            _ => return None,
        })
    }

    let Node::List(first, len) = ctx.node(body) else {
        return None;
    };
    let mut draws = Vec::new();
    for item in first..first + len {
        let Node::Item(node) = ctx.node(item) else {
            return None;
        };
        let before = draws.len();
        let reads_local = scan(ctx, node, depth, &mut draws)?;
        if !reads_local && draws.len() != before {
            return None;
        }
    }
    (!draws.is_empty()).then_some(draws)
}

pub(super) fn prepare_sequence_list_draws<const M: bool>(
    ctx: &Ctx<'_, M>,
    body: u32,
    first_row: bool,
    bounds: &[[u32; 2]],
) {
    let key = Key {
        node: body,
        path: ctx.local_positions(),
        item: 0,
    };
    ctx.e.draws.get(key, [0; 2], Reuse::Never, Some, || {
        let extra = if !first_row {
            0
        } else if ctx.e.draws.first_update() {
            // Each anonymous Random algorithm draws at creation.
            1
        } else if ctx.c.is_full_random_update() {
            // The random algorithms, their arithmetic expressions, the list
            // and the sequence each update before the first row.
            4
        } else {
            0
        };
        let random = ctx.c.random_generator();
        for _ in 0..2 + extra {
            for &[low, high] in bounds {
                if ctx.stop(1) {
                    return f64::NAN;
                }
                let (low, high) = (ctx.full_number(low), ctx.full_number(high));
                if low.is_finite() && high.is_finite() {
                    integer_between(random, low, high);
                }
            }
        }
        0.0
    });
}

/// The number the random command at `node` gives.
pub(in crate::expr) fn value<const M: bool>(
    ctx: &Ctx<'_, M>,
    op: RandomOp,
    [a, b]: [u32; 2],
    node: u32,
) -> f64 {
    let random = ctx.c.random_generator();
    let path = ctx.local_positions();
    // Inside a `Sequence` the reference made the command (and drew) when
    // the document read it, then computes the expression of each element
    // once, or twice when it reads the variable
    // (`AlgoSequence.updateLocalVar`: `updateAllUntil`, then `update`).
    let sequence = if ctx.sequence_list_draws_prepared {
        None
    } else {
        ctx.locals
            .and_then(|l| sequence_reads_variable(&ctx.e.nodes, node, l.depth))
    };
    let made = sequence.is_some() && path.iter().all(|&p| p == 0) && ctx.e.draws.first_update();
    // A command inside an expression whose inputs changed computes twice:
    // in the update of what changed, then as an unlabelled input of the
    // expression (`updateUnlabeledRandomGeos`).
    // RandomElement stores its draw in the index of the output node. In
    // GeoGebra the selection is one algorithm, even when its list is derived.
    let is_random_output = |output| {
        output == node
            || op == RandomOp::Index
                && matches!(ctx.node(output), Node::ListOp(_, _, index) if index == node)
    };
    let nested = !is_random_output(ctx.e.root) && path.is_empty() && op != RandomOp::Unit;
    let twice = sequence == Some(true);
    let (list, probabilities) = (a, b);
    let (a, b) = match op {
        RandomOp::Between
        | RandomOp::BetweenFixed
        | RandomOp::Uniform
        | RandomOp::Normal
        | RandomOp::Binomial => (ctx.full_number(a), ctx.full_number(b)),
        RandomOp::Poisson => (ctx.full_number(a), 0.0),
        RandomOp::Shuffle | RandomOp::Sample => return f64::NAN,
        RandomOp::Unit | RandomOp::Discrete => (0.0, 0.0),
        // `AlgoRandomElement`: the length of the list
        RandomOp::Index => (ctx.list(list).map_or(0.0, |(_, n)| f64::from(n)), 0.0),
    };
    // `RandomDiscrete`: numbers that are all finite, as many as the values
    let discrete = match op {
        RandomOp::Discrete => match discrete_input(ctx, list, probabilities) {
            Some(input) => Some(input),
            None => return f64::NAN,
        },
        _ => None,
    };
    // an undefined input leaves the number undefined, drawing nothing
    // (`AlgoTwoNumFunction.compute`); so does an empty list
    if a.is_nan() || b.is_nan() || op == RandomOp::Index && a == 0.0 {
        return f64::NAN;
    }
    // `computeValue`: a negative deviation or probability, a mean that is
    // not positive, or more trials than the bound give no number
    match op {
        RandomOp::Normal | RandomOp::Binomial if b < 0.0 => return f64::NAN,
        RandomOp::Poisson if a <= 0.0 => return f64::NAN,
        RandomOp::Binomial if a > MAX_BINOMIAL_TRIALS || ctx.stop(a.max(0.0) as u64) => {
            return f64::NAN
        }
        _ => {}
    }
    let reuse = if op == RandomOp::BetweenFixed {
        Reuse::SameInputs
    } else {
        Reuse::Never
    };
    let key = Key {
        node,
        path,
        item: 0,
    };
    let inputs = [a.to_bits(), b.to_bits()];
    let full = ctx.c.is_full_random_update() && !ctx.e.draws.first_update();
    let uses_directly = |parent| match ctx.node(parent) {
        Node::Un(_, child) => child == node,
        Node::Bin(_, left, right) => left == node || right == node,
        _ => false,
    };
    let twice = twice
        || nested
            && !ctx.e.draws.first_update()
            && (full && uses_directly(ctx.e.root)
                || ctx
                    .e
                    .draws
                    .inputs_before(&key)
                    .is_some_and(|old| old != inputs));
    // On a full update, Construction also updates the anonymous command once on its
    // own. AlgoSequence.update then recomputes its random input before the
    // first row, going through the input's arithmetic algorithm if present.
    let before_sequence = if key.path.as_slice() == [0] && op != RandomOp::Unit {
        match ctx.node(ctx.e.root) {
            Node::Seq(body, ..) if full && is_random_output(body) => 2,
            Node::Seq(body, ..) if full && uses_directly(body) => 3,
            // A sequence updated by its range first refreshes its unlabelled
            // input, then evaluates that input once per row.
            Node::Seq(body, ..)
                if is_random_output(body)
                    && sequence == Some(false)
                    && !ctx.e.draws.first_update()
                    && !ctx.e.draws.is_restoring() =>
            {
                1
            }
            _ => 0,
        }
    } else {
        0
    };
    // `setRandomValue`: what a saved file or `SetValue` gives is kept when
    // it fits the command
    let restored =
        |v: f64| match op {
            RandomOp::Unit => Some(v.clamp(0.0, 1.0)),
            RandomOp::Between => {
                let d = math::java_round(v) as f64;
                (d >= a && d <= b || d >= b && d <= a).then_some(d)
            }
            // `Math.max(a, Math.min(v, b))` keeps NaN
            RandomOp::Uniform if v.is_nan() => Some(v),
            RandomOp::Uniform => Some(a.max(v.min(b))),
            // `AlgoRandomElement.setRandomValue`: a position of the list
            RandomOp::Index => (v.fract() == 0.0 && v >= 1.0 && v <= a).then_some(v),
            RandomOp::Discrete => discrete.as_ref()?.0.iter().copied().find(|candidate| {
                math::is_equal_eps(*candidate, v, crate::tol::STANDARD_PRECISION)
            }),
            RandomOp::Normal => Some(v),
            // `Math.max(0, Math.min(Math.round(v), n))`
            RandomOp::Binomial => Some(0f64.max((math::java_round(v) as f64).min(a))),
            // `Math.max(0, Math.round(checkInteger(v)))`
            RandomOp::Poisson => Some(0f64.max(math::java_round(math::check_integer(v)) as f64)),
            RandomOp::BetweenFixed | RandomOp::Shuffle | RandomOp::Sample => None,
        };
    let once = || match op {
        RandomOp::Unit => random.next_double(),
        RandomOp::Between if a.is_infinite() || b.is_infinite() => f64::NAN,
        RandomOp::Between | RandomOp::BetweenFixed => f64::from(integer_between(random, a, b)),
        RandomOp::Uniform => a + random.next_double() * (b - a),
        RandomOp::Index => (random.next_double() * a).floor() + 1.0,
        RandomOp::Discrete => {
            let (values, probabilities) = discrete
                .as_ref()
                .map_or((&[][..], &[][..]), |(v, p)| (v, p));
            discrete_value(values, probabilities, random.next_double())
        }
        RandomOp::Normal => normal(random, a, b),
        RandomOp::Binomial => binomial(random, a as i32, b),
        RandomOp::Poisson => f64::from(poisson(random, a)),
        RandomOp::Shuffle | RandomOp::Sample => f64::NAN,
    };
    let draw = || {
        for _ in 0..usize::from(made) + usize::from(twice) + before_sequence {
            once();
        }
        once()
    };
    ctx.e.draws.get(key, inputs, reuse, restored, draw)
}

/// `AlgoRandomNormal.randomNormal`: the polar method of Marsaglia.
fn normal(random: &JavaRandom, mean: f64, sd: f64) -> f64 {
    let (v1, rsq) = loop {
        let v1 = 2.0 * random.next_double() - 1.0;
        let v2 = 2.0 * random.next_double() - 1.0;
        let rsq = v1 * v1 + v2 * v2;
        if rsq < 1.0 && rsq != 0.0 {
            break (v1, rsq);
        }
    };
    let fac = (-2.0 * rsq.ln() / rsq).sqrt();
    v1 * fac * sd + mean
}

/// `AlgoRandomBinomial.randomBinomial`: the count of `n` draws below `p`.
fn binomial(random: &JavaRandom, n: i32, p: f64) -> f64 {
    let mut count = 0;
    for _ in 0..n.max(0) {
        if random.next_double() < p {
            count += 1;
        }
    }
    f64::from(count)
}

/// `AlgoRandomPoisson.randomPoissonTRS`: Hörmann's transformed rejection
/// with squeeze for a mean of 10 and more, multiplication below.
fn poisson(random: &JavaRandom, mu: f64) -> i32 {
    if mu < 10.0 {
        // `randomPoisson`
        let l = (-mu).exp();
        let mut p = 1.0;
        let mut k = 0;
        loop {
            k += 1;
            p *= random.next_double();
            if p < l {
                return k - 1;
            }
        }
    }
    let b = 0.931 + 2.53 * mu.sqrt();
    let a1 = -0.059 + 0.02438 * b;
    let v_r = 0.9277 - 3.6224 / (b - 2.0);
    let mut us = 0.0;
    let mut v = 1.0;
    loop {
        let mut k = -1;
        while k < 0 || us < 0.013 && v > us {
            let u = random.next_double() - 0.5;
            v = random.next_double();
            us = 0.5 - u.abs();
            k = ((2.0 * a1 / us + b) * u + mu + 0.43).floor() as i32;
            if us >= 0.07 && v < v_r {
                return k;
            }
        }
        let alpha = 1.1239 + 1.1328 / (b - 3.4);
        let lnmu = mu.ln();
        v = v * alpha / (a1 / (us * us) + b);
        if (v * alpha / (a1 / us / us + b)).ln() <= -mu + f64::from(k) * lnmu - log_factorial(k) {
            return k;
        }
    }
}

/// `AlgoRandomPoisson.logOfKFactorial`: exact below 10, Stirling's series
/// from there.
fn log_factorial(k: i32) -> f64 {
    if k < 10 {
        return (1..=k).map(f64::from).product::<f64>().ln();
    }
    let k1 = f64::from(k) + 1.0;
    let halflog2pi = 0.5 * (2.0 * std::f64::consts::PI).ln();
    halflog2pi + (f64::from(k) + 0.5) * k1.ln() - k1
        + (1.0 / 12.0 - (1.0 / 360.0 - 1.0 / 1260.0 / k1 / k1) / k1 / k1) / k1
}

/// The values and probabilities of `RandomDiscrete`; `None` when they are
/// empty, of different lengths or not all finite numbers.
fn discrete_input<const M: bool>(
    ctx: &Ctx<'_, M>,
    values: u32,
    probabilities: u32,
) -> Option<(Vec<f64>, Vec<f64>)> {
    let numbers = |node: u32| -> Option<Vec<f64>> {
        let lists = ctx.lists?;
        let (start, len) = ctx.list(node)?;
        lists.with_list(ctx.c, start, len, |list| {
            list.iter()
                .map(|e| match e {
                    Element::Value(_, Value::Number(v)) if v.is_finite() => Some(v),
                    _ => None,
                })
                .collect()
        })
    };
    let (v, p) = (numbers(values)?, numbers(probabilities)?);
    (!v.is_empty() && v.len() == p.len()).then_some((v, p))
}

/// `AlgoRandomDiscrete.compute`: the value whose running sum of
/// probabilities first reaches `random` times the sum of all of them.
fn discrete_value(values: &[f64], probabilities: &[f64], random: f64) -> f64 {
    let sum: f64 = probabilities.iter().sum();
    let target = sum * random;
    let mut total = probabilities[0];
    let mut count = 0;
    while total < target && count + 1 < probabilities.len() {
        count += 1;
        total += probabilities[count];
    }
    values[count]
}

/// `AlgoRandomList` and `AlgoRandomUniformList`: `n` numbers, all drawn
/// again at every update.
pub(in crate::expr) fn list<const M: bool>(
    ctx: &Ctx<'_, M>,
    op: RandomOp,
    [a, b, n]: [u32; 3],
    node: u32,
) -> Option<(u32, u32)> {
    if takes_list(op) {
        return elements(ctx, op, [a, b, n], node);
    }
    let lists = ctx.lists?;
    let (a, b, n) = (ctx.full_number(a), ctx.full_number(b), ctx.full_number(n));
    if a.is_nan() || b.is_nan() || n.is_nan() || n < 1.0 {
        return None;
    }
    let path = ctx.local_positions();
    let length = Key {
        node,
        path: path.clone(),
        item: LENGTH,
    };
    let before = ctx.e.draws.before(&length).unwrap_or(0.0) as u32;
    let n = n as i32 as u32;
    let inputs = [u64::from(n), a.to_bits() ^ b.to_bits().rotate_left(1)];
    // inside an expression, new inputs compute the list twice (see `value`)
    let twice = node != ctx.e.root
        && path.is_empty()
        && !ctx.e.draws.first_update()
        && ctx
            .e
            .draws
            .inputs_before(&length)
            .is_some_and(|old| old != inputs);
    let first = list_length(before, n);
    let len = if twice { list_length(first, n) } else { first };
    let start = lists.reserve(len)?;
    if !lists.charge(u64::from(len)) {
        return None;
    }
    let random = ctx.c.random_generator();
    let once = || match op {
        RandomOp::Uniform => a + random.next_double() * (b - a),
        _ => f64::from(integer_between(random, a, b)),
    };
    for item in 0..len {
        let key = Key {
            node,
            path: path.clone(),
            item,
        };
        // `setRandomValue` clamps every given number to the bounds
        let restored = |v: f64| Some(if v.is_nan() { v } else { a.max(v.min(b)) });
        let v = ctx.e.draws.get(
            key,
            [a.to_bits(), b.to_bits()],
            Reuse::Never,
            restored,
            || {
                // the first computation draws a whole list first
                if twice && item == 0 {
                    (0..first).for_each(|_| {
                        once();
                    });
                }
                once()
            },
        );
        lists.set(start + item, Slot::number(v));
    }
    ctx.e.draws.note(length, inputs, f64::from(len));
    Some((start, len))
}

/// `AlgoShuffle` and `AlgoSample`: elements of the list drawn at every
/// update. Each element keeps the number in `[0, 1)` it drew, which picks
/// it among the elements left.
fn elements<const M: bool>(
    ctx: &Ctx<'_, M>,
    op: RandomOp,
    [list, n, replacement]: [u32; 3],
    node: u32,
) -> Option<(u32, u32)> {
    let lists = ctx.lists?;
    let (size, with_replacement) = match op {
        RandomOp::Sample => {
            let n = ctx.full_number(n);
            let replace = replacement != NONE && ctx.full_number(replacement) != 0.0;
            if n.is_nan() || !(1.0..=SAMPLE_MAX_SIZE).contains(&n) {
                return None;
            }
            (Some(n as u32), replace)
        }
        _ => (None, false),
    };
    let (s, len) = ctx.list(list)?;
    let size = size.unwrap_or(len);
    // `Shuffle` of no element is undefined; a sample without replacement
    // takes at most every element, one with replacement at least one
    if len == 0 || !with_replacement && size > len {
        return None;
    }
    let start = lists.reserve(size)?;
    if !lists.charge(u64::from(size) * u64::from(1 + len.ilog2())) {
        return None;
    }
    let path = ctx.local_positions();
    let random = ctx.c.random_generator();
    let mut left: Vec<u32> = (0..len).collect();
    for item in 0..size {
        let key = Key {
            node,
            path: path.clone(),
            item,
        };
        let r = ctx.e.draws.get(
            key,
            [u64::from(len), u64::from(size)],
            Reuse::Never,
            |v: f64| (0.0..1.0).contains(&v).then_some(v),
            || random.next_double(),
        );
        let at = if with_replacement {
            (r * f64::from(len)).floor() as u32
        } else {
            let pos = (r * (left.len() as f64)).floor() as usize;
            left.remove(pos.min(left.len() - 1))
        };
        lists.set(start + item, lists.read(ctx.c, s + at.min(len - 1)));
    }
    Some((start, size))
}

/// The length `ensureListSize` leaves a list of `before` numbers asked for
/// `n`: a shorter list loses every second element from index `n - 1` on.
fn list_length(before: u32, n: u32) -> u32 {
    if before <= n {
        return n;
    }
    // the loop `for (i = n - 1; i < size; i++) remove(i)`
    let gap = before - (n - 1);
    before - gap.div_ceil(2)
}

/// Whether the expression of the `Sequence` of variable `depth` around
/// `node` reads its variable; `None` when no `Sequence` binds it.
fn sequence_reads_variable(nodes: &[Node], node: u32, depth: u32) -> Option<bool> {
    let within = |root: u32, hit: &dyn Fn(&Node, u32) -> bool| {
        let mut stack = vec![root];
        while let Some(i) = stack.pop() {
            let n = &nodes[i as usize];
            if hit(n, i) {
                return true;
            }
            stack.extend(children(n));
        }
        false
    };
    nodes.iter().find_map(|n| match *n {
        Node::Seq(body, _, _, _, d) if d == depth && within(body, &|_, i| i == node) => Some(
            within(body, &|n, _| matches!(n, Node::Local(d, _) if *d == depth)),
        ),
        _ => None,
    })
}

/// `AlgoRandomElement.setRandomValue`: the position, from 1, of the first
/// element of the list of the `RandomElement` at the root of `e` that is
/// equal to `value`; `None` when `e` is no such command.
pub(in crate::expr) fn element_position(
    c: &crate::Construction,
    e: &crate::expr::Entry,
    value: &Value,
) -> Option<Option<f64>> {
    use crate::expr::eval::{Env, Lists};
    let Node::ListOp(ListOp::Element(_) | ListOp::ObjectIndex(_), list, index) =
        e.nodes[e.root as usize]
    else {
        return None;
    };
    if !matches!(e.nodes[index as usize], Node::Random(RandomOp::Index, _)) {
        return None;
    }
    let lists = Lists::new(Vec::new());
    let ctx = Ctx::<true> {
        lists: Some(&lists),
        meter: Some(&lists),
        ..Ctx::new(c, e, &Env::None)
    };
    let Some((start, len)) = ctx.list(list) else {
        return Some(None);
    };
    Some(lists.with_list(c, start, len, |items| {
        let at = items
            .iter()
            .position(|item| matches!(item, Element::Value(_, v) if v == *value))?;
        Some(at as f64 + 1.0)
    }))
}

/// `AlgoShuffle.setRandomValue`: the numbers in `[0, 1)` that pick the
/// elements `values` of the `Shuffle` at the root of `e` from its list, each
/// the first equal element left; an element with no equal one is skipped,
/// and the elements left are drawn after them. `None` when `e` is no such
/// command; `Some(None)` when the lengths differ.
pub(in crate::expr) fn shuffle_draws(
    c: &crate::Construction,
    e: &crate::expr::Entry,
    values: &[f64],
) -> Option<Option<Vec<f64>>> {
    use crate::expr::eval::{Env, Lists};
    let Node::RandomList(RandomOp::Shuffle, [list, _, _]) = e.nodes[e.root as usize] else {
        return None;
    };
    let lists = Lists::new(Vec::new());
    let ctx = Ctx::<true> {
        lists: Some(&lists),
        meter: Some(&lists),
        ..Ctx::new(c, e, &Env::None)
    };
    let Some((start, len)) = ctx.list(list) else {
        return Some(None);
    };
    if values.len() != len as usize {
        return Some(None);
    }
    let items = lists.with_list(c, start, len, |items| {
        Some(
            items
                .iter()
                .map(|item| match item {
                    Element::Value(_, Value::Number(v)) => v,
                    _ => f64::NAN,
                })
                .collect::<Vec<_>>(),
        )
    })?;
    // `isEqual` of two numbers: within `STANDARD_PRECISION`
    let equal = |a: f64, b: f64| a == b || (a - b).abs() <= crate::tol::STANDARD_PRECISION;
    let mut left: Vec<f64> = items;
    let mut draws = Vec::new();
    for &v in values {
        if let Some(pos) = left.iter().position(|&item| equal(item, v)) {
            draws.push((pos as f64 + 0.5) / left.len() as f64);
            left.remove(pos);
        }
    }
    Some(Some(draws))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_follow_java_random() {
        // `new Random(42)`: `nextDouble`, then `nextInt(9)` for 42..50
        let random = JavaRandom::new(42);
        assert_eq!(random.next_double(), 0.7275636800328681);
        assert_eq!(integer_between(&random, 42.0, 50.0), 42);
        // a power of two takes the other branch of `nextInt`
        let random = JavaRandom::new(7);
        let n: Vec<i32> = (0..4).map(|_| integer_between(&random, 1.0, 8.0)).collect();
        assert!(n.iter().all(|v| (1..=8).contains(v)), "{n:?}");
    }

    #[test]
    fn a_shorter_list_keeps_what_ensure_list_size_leaves() {
        assert_eq!(list_length(0, 3), 3);
        assert_eq!(list_length(3, 5), 5);
        assert_eq!(list_length(5, 2), 3);
        assert_eq!(list_length(6, 1), 3);
        assert_eq!(list_length(4, 4), 4);
    }

    #[test]
    fn bounds_are_swapped_and_snapped() {
        let random = JavaRandom::new(1);
        for _ in 0..50 {
            let v = integer_between(&random, 4.7, 3.2);
            assert_eq!(v, 4);
            let v = integer_between(&random, 5.5, 5.5);
            assert!(v == 5 || v == 6, "{v}");
            let v = integer_between(&random, 2.000000000001, 3.0);
            assert!(v == 2 || v == 3, "{v}");
        }
        // a range past `int` saturates the bounds and draws `nextInt` of
        // the largest `int` above the lower one
        let v = integer_between(&random, -3e9, 3e9);
        assert!(v < 0, "{v}");
    }
}
