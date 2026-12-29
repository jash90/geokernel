// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyDouble.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNodeEvaluator.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/Operation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyList.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Static types of an expression tree: numbers with their angle dimension,
//! points or vectors, and booleans; plus the size of the evaluation.
//!
//! GeoGebra finds a misplaced boolean only when it evaluates the line (a
//! `MyError` from `Operation`); the evaluation of a new object always runs,
//! so rejecting the same trees here gives the same lines errors.

use super::cas::{self, graph};
use super::commands;
use super::{
    AlgebraOp, Bin, CallOp, Elem, Element, IfMode, ListOp, Node, TransformOp, Ty, Un, NONE,
};
use crate::algo::predicate;
use crate::kernel::{Construction, Def, Id, Kind};

/// Types, depths, costs and variable counts of the nodes reachable from
/// `root`; children always come before their parents in the arena, and
/// nodes left behind by a rewrite are skipped.
#[allow(clippy::type_complexity)]
/// The types, depths, costs and variable counts of the nodes typed so far.
struct State {
    body_root: u32,
    point_increment: bool,
    expand_line_calls: bool,
    graph_rewrites: usize,
    /// the type of the variable `x`: a number, or a complex number when the
    /// body of a function is typed as evaluated at a complex argument
    variable: Ty,
    tys: Vec<Ty>,
    depth: Vec<u32>,
    cost: Vec<u64>,
    vars: Vec<u64>,
    /// the type of the variable of every `Zip` whose expression is being
    /// typed (`GeoList.createTemplateElement`), newest last; scoped to it
    zip_locals: Vec<(u32, Ty)>,
    /// the operands of `∥` and `⟂`: the only place a line made by an
    /// inline command is accepted
    line_operands: Vec<bool>,
}

impl State {
    /// The type of the variable of the `Zip` of `depth`: the innermost one
    /// that binds it, the element its parse-time type names otherwise.
    fn local(&self, depth: u32, elem: Elem) -> Result<Ty, String> {
        match self
            .zip_locals
            .iter()
            .rev()
            .find(|&&(d, _)| d == depth)
            .map(|&(_, t)| t)
        {
            Some(t) => Ok(t),
            None if elem == Elem::Object => Ok(Ty::Object),
            None => ty_of(elem),
        }
    }
}

/// The type of node `i` as an operand: a segment, a polygon, a polyline, an
/// arc and a sector are numbers (`GeoNumberValue`), their length or area.
pub(super) fn operand_type(c: &Construction, nodes: &[Node], i: usize, ty: Ty) -> Ty {
    match (nodes[i], ty) {
        (Node::Obj(id), Ty::Object)
            if matches!(
                c.kind(id),
                Kind::Segment | Kind::Polygon | Kind::PolyLine | Kind::Arc | Kind::Sector
            ) =>
        {
            Ty::Num(0)
        }
        (_, ty) => ty,
    }
}

/// Whether node `i` is an arc or a sector. As a branch of an `If` that reads
/// `x`, or compared with `x`, the reference takes the graph of its conic.
fn is_arc(c: &Construction, nodes: &[Node], i: usize) -> bool {
    matches!(nodes[i], Node::Obj(id) if matches!(c.kind(id), Kind::Arc | Kind::Sector))
}

/// Whether node `i` is a comparison, a logic operator or `!`. With a list it
/// gives a list, which keeps numbers in place of its booleans when an object
/// is read (see [`member_test_type`]), and is still an operand of logic.
pub(super) fn is_member_test(nodes: &[Node], i: usize) -> bool {
    match nodes[i] {
        Node::Bin(op, ..) => op.is_comparison() || op.is_logic(),
        Node::Un(op, _) => op == Un::Not,
        _ => false,
    }
}

/// Whether the tree at `i` is made of constants only, so that the list it
/// gives is no `AlgoDependentListExpression`.
pub(super) fn is_independent(nodes: &[Node], i: u32) -> bool {
    let node = nodes[i as usize];
    let constant = matches!(
        node,
        Node::Num(_)
            | Node::MinusOne
            | Node::Degree
            | Node::AngleLiteral(_)
            | Node::Bool(_)
            | Node::List(..)
            | Node::Item(_)
            | Node::Un(..)
            | Node::Bin(..)
    ) && !matches!(node, Node::Bin(op, ..) if op.is_command());
    constant && super::children(&node).all(|child| is_independent(nodes, child))
}

/// Whether the list at `i` has only numbers, booleans and lists of them, at
/// every depth. The type of a list of lists does not tell.
fn holds_numbers(c: &Construction, nodes: &[Node], tys: &[Ty], i: usize) -> bool {
    let number = |kind| matches!(kind, Kind::Number | Kind::Angle | Kind::Boolean);
    let holds = |i: u32| holds_numbers(c, nodes, tys, i as usize);
    match (nodes[i], tys[i]) {
        (_, Ty::Num(_) | Ty::Bool | Ty::List(Elem::Num | Elem::Bool | Elem::Empty)) => true,
        // the slots hold the members of the inner lists too
        (Node::Obj(id) | Node::ItemObject(id), _) => {
            number(c.kind(id))
                || c.kind(id) == Kind::List
                    && super::list_slots(c, id).is_some_and(|slots| {
                        slots.iter().all(|s| s.kind == Kind::List || number(s.kind))
                    })
        }
        (Node::List(..) | Node::Item(_) | Node::Bin(..) | Node::Un(..), _) => {
            super::children(&nodes[i]).all(holds)
        }
        (Node::Seq(member, ..), _) => holds(member),
        _ => false,
    }
}

/// `MyList.apply` for `<`, `<=`, `>`, `>=` and the logic operators: member by
/// member, or every member with the other operand. The members are booleans
/// in a constant list, and the numbers 1 and 0 in a list that depends on an
/// object (`MyBoolean` is a `NumberValue`).
fn member_test_type(
    c: &Construction,
    nodes: &[Node],
    tys: &[Ty],
    op: Bin,
    operands: [(usize, Ty); 2],
) -> Result<Ty, String> {
    let logic = op.is_logic();
    let mut nested = false;
    let mut members = [Ty::Bool; 2];
    for (member, (i, ty)) in members.iter_mut().zip(operands) {
        *member = match ty {
            Ty::List(Elem::Empty) if logic => Ty::Bool,
            Ty::List(Elem::Num) if logic && is_member_test(nodes, i) => Ty::Bool,
            Ty::List(Elem::List) if !logic && holds_numbers(c, nodes, tys, i) => {
                nested = true;
                Ty::Num(0)
            }
            Ty::List(elem) => ty_of(elem)?,
            ty => ty,
        };
        if !logic && !matches!(member, Ty::Num(_) | Ty::Bool) {
            return Err("only numbers can be ordered".into());
        }
    }
    scalar_binary_type(op, members[0], members[1])?;
    Ok(Ty::List(if nested {
        Elem::List
    } else if operands
        .iter()
        .all(|&(i, _)| is_independent(nodes, i as u32))
    {
        Elem::Bool
    } else {
        Elem::Num
    }))
}

/// What `check` returns: the type, depth, cost and variable count of every
/// node, in the order of the arena.
pub(crate) type Checked = (Vec<Ty>, Vec<u32>, Vec<u64>, Vec<u64>);

#[cfg(test)]
thread_local! {
    // Each check scans the arena, including nodes unreachable from its root.
    pub(super) static CHECKED_SLOTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn check(c: &Construction, nodes: &[Node], root: u32) -> Result<Checked, String> {
    check_line_calls(c, nodes, root, true)
}

pub(super) fn check_line_calls(
    c: &Construction,
    nodes: &[Node],
    root: u32,
    expand_line_calls: bool,
) -> Result<Checked, String> {
    check_in(
        c,
        nodes,
        root,
        expand_line_calls,
        Ty::Num(0),
        Context::Expression,
    )
}

pub(super) fn check_forced_point(
    c: &Construction,
    nodes: &[Node],
    root: u32,
) -> Result<Checked, String> {
    check_in(c, nodes, root, false, Ty::Num(0), Context::ForcedPoint)
}

/// The type, depth, cost and variable count of the body of the function
/// `f` when its variable is a complex number (`Function.evalComplex`
/// evaluates the whole body in the complex arithmetic): the tree of `f`
/// typed with `x` a complex number.
pub(super) fn application_complex_type(
    c: &Construction,
    f: Id,
) -> Result<(Ty, u32, u64, u64), String> {
    let e = super::function_object_entry(c, f).ok_or("a function takes a number")?;
    let (tys, depth, cost, vars) =
        check_in(c, &e.nodes, e.root, true, Ty::Complex, Context::Expression)?;
    let r = e.root as usize;
    Ok((tys[r], depth[r], cost[r], vars[r]))
}

pub(super) fn check_step(
    c: &Construction,
    nodes: &[Node],
    root: u32,
    expand_line_calls: bool,
) -> Result<Checked, String> {
    check_in(
        c,
        nodes,
        root,
        expand_line_calls,
        Ty::Num(0),
        Context::PointIncrement,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    Expression,
    ForcedPoint,
    PointIncrement,
}

fn check_in(
    c: &Construction,
    nodes: &[Node],
    root: u32,
    expand_line_calls: bool,
    variable: Ty,
    context: Context,
) -> Result<Checked, String> {
    check_with_scalar_classes(c, nodes, root, expand_line_calls, variable, context, None)
}

/// Predict the class of a dependent expression when a slider's saved
/// definition will be read as a different numeric class.
pub(super) fn scalar_class(
    c: &Construction,
    e: &super::Entry,
    changed: &std::collections::BTreeMap<Id, Kind>,
) -> Option<Kind> {
    let (types, ..) = check_with_scalar_classes(
        c,
        &e.nodes,
        e.root,
        e.function,
        Ty::Num(0),
        Context::Expression,
        Some(changed),
    )
    .ok()?;
    match types[e.root as usize] {
        Ty::Num(1) => Some(Kind::Angle),
        Ty::Num(_) => Some(Kind::Number),
        _ => None,
    }
}

fn check_with_scalar_classes(
    c: &Construction,
    nodes: &[Node],
    root: u32,
    expand_line_calls: bool,
    variable: Ty,
    context: Context,
    changed: Option<&std::collections::BTreeMap<Id, Kind>>,
) -> Result<Checked, String> {
    let n = nodes.len();
    #[cfg(test)]
    CHECKED_SLOTS.set(CHECKED_SLOTS.get() + n);
    let mut reachable = vec![false; n];
    reachable[root as usize] = true;
    for i in (0..n).rev() {
        if reachable[i] {
            for child in super::children(&nodes[i]) {
                reachable[child as usize] = true;
            }
        }
    }
    // `AlgebraProcessor.processExpressionNode`: a tree with the imaginary
    // unit forces complex arithmetic (`ExpressionNode.forceComplexArithmetic`)
    // on the operations its root reaches through other operations and
    // function applications. A list element, a command argument or an `If`
    // branch is a root of its own, and a function's tree is never forced.
    let mut imaginary = vec![false; n];
    for i in 0..n {
        imaginary[i] = matches!(nodes[i], Node::Imaginary)
            || super::children(&nodes[i]).any(|child| imaginary[child as usize]);
    }
    let function = (0..n).any(|i| reachable[i] && matches!(nodes[i], Node::Var | Node::VarY));
    let mut forced = vec![false; n];
    forced[root as usize] =
        (context == Context::ForcedPoint || imaginary[root as usize]) && !function;
    for i in (0..n).rev() {
        if function || !reachable[i] {
            continue;
        }
        match nodes[i] {
            Node::Un(_, a) | Node::Apply(_, a) => forced[a as usize] |= forced[i],
            Node::Bin(op, a, b) if !op.is_command() => {
                forced[a as usize] |= forced[i];
                forced[b as usize] |= forced[i];
            }
            Node::Apply2(_, a, b) => {
                forced[a as usize] |= forced[i];
                forced[b as usize] |= forced[i];
            }
            node => {
                for child in super::children(&node) {
                    forced[child as usize] |= imaginary[child as usize];
                }
            }
        }
    }
    let mut line_operands = vec![false; n];
    for node in nodes {
        if let Node::Bin(op, a, b) = *node {
            if op.is_line_test() {
                line_operands[a as usize] = true;
                line_operands[b as usize] = true;
            }
        }
    }
    let mut state = State {
        body_root: super::body_root(nodes, root),
        point_increment: context == Context::PointIncrement,
        expand_line_calls,
        graph_rewrites: 0,
        variable,
        tys: Vec::with_capacity(n),
        depth: Vec::with_capacity(n),
        cost: Vec::with_capacity(n),
        vars: Vec::with_capacity(n),
        zip_locals: Vec::new(),
        line_operands,
    };
    // the expressions of `Zip` calls are typed by their own arm, with the
    // variables bound to the elements of their lists
    let mut in_zip = vec![false; n];
    for node in nodes {
        if let Node::Call(CallOp::Zip, first, _) = *node {
            if let Node::Item(e) = nodes[first as usize] {
                for j in subtree_min(nodes, e)..=e {
                    in_zip[j as usize] = true;
                }
            }
        }
    }
    for i in 0..n {
        state.tys.push(Ty::Num(0));
        state.depth.push(0);
        state.cost.push(0);
        state.vars.push(0);
        if !reachable[i] || in_zip[i] {
            continue;
        }
        type_node(c, nodes, &mut state, i as u32)?;
        if let (Some(classes), Node::Obj(id)) = (changed, nodes[i]) {
            if let Some(&kind) = classes.get(&id) {
                state.tys[i] = result_type(kind)?;
            }
        }
        if forced[i] && real_to_complex(nodes[i], &state.tys) {
            // `Operation.isRealToComplex` of a number: `wrapComplex`
            state.tys[i] = Ty::Complex;
        }
    }
    Ok((state.tys, state.depth, state.cost, state.vars))
}

/// `Operation.isRealToComplex` (`sqrt`, `nroot`, `asin` and `acos`) of a
/// number: under forced complex arithmetic the number is a complex one.
pub(super) fn real_to_complex(node: Node, tys: &[Ty]) -> bool {
    match node {
        Node::Un(Un::Sqrt | Un::Asin | Un::AsinD | Un::Acos | Un::AcosD, a)
        | Node::Bin(Bin::RootPow, a, _) => matches!(tys[a as usize], Ty::Num(_)),
        _ => false,
    }
}

/// The first node of the subtree of `root` (its children come before it).
fn subtree_min(nodes: &[Node], root: u32) -> u32 {
    let mut min = root;
    for child in super::children(&nodes[root as usize]) {
        min = min.min(subtree_min(nodes, child));
    }
    min
}

/// Types node `i` from the types of its children (which come before it in
/// the arena), assigns the result to `state` and returns it.
fn type_node(
    c: &Construction,
    nodes: &[Node],
    state: &mut State,
    i: u32,
) -> Result<(Ty, u32, u64, u64), String> {
    let i = i as usize;
    let (ty, d, k, v) = match nodes[i] {
        Node::Num(_) | Node::MinusOne | Node::CasVariable(_) => (Ty::Num(0), 1, 1, 0),
        Node::Bool(_) => (Ty::Bool, 1, 1, 0),
        Node::Text | Node::Relation { .. } => (Ty::Text, 1, 1, 0),
        Node::TextCmd(op, first, count) => {
            let end = (first + count) as usize;
            let first = first as usize;
            let ty = commands::text::result_type(c, op, nodes, &state.tys, first..end)?;
            let v = state.vars[first..end]
                .iter()
                .fold(0u64, |a, b| a.saturating_add(*b));
            let k = state.cost[first..end]
                .iter()
                .fold(1u64, |a, b| a.saturating_add(*b));
            (
                ty,
                1 + state.depth[first..end].iter().copied().max().unwrap_or(0),
                k,
                v,
            )
        }
        Node::Base { to, value, radix } => {
            let (v, r) = (value as usize, radix as usize);
            if !matches!(state.tys[r], Ty::Num(_))
                || if to {
                    !matches!(state.tys[v], Ty::Num(_))
                } else {
                    state.tys[v] != Ty::Text
                }
                || state.vars[v].saturating_add(state.vars[r]) != 0
            {
                return Err("invalid base conversion arguments".into());
            }
            let ty = if to { Ty::Text } else { Ty::Num(0) };
            (
                ty,
                1 + state.depth[v].max(state.depth[r]),
                1u64.saturating_add(state.cost[v])
                    .saturating_add(state.cost[r]),
                0,
            )
        }
        Node::Side(..) => (Ty::Num(0), 1, 1, 0),
        Node::Financial(_, args) => {
            let args = args
                .iter()
                .copied()
                .take_while(|&a| a != super::NONE)
                .map(|a| a as usize)
                .collect::<Vec<_>>();
            if args.iter().any(|&a| !matches!(state.tys[a], Ty::Num(_))) {
                return Err("a financial command needs numbers".into());
            }
            let depth = args.iter().map(|&a| state.depth[a]).max().unwrap_or(0);
            let cost = args
                .iter()
                .map(|&a| state.cost[a])
                .fold(2u64, |sum, c| sum.saturating_add(c))
                .saturating_mul(3);
            let vars = args.iter().map(|&a| state.vars[a]).sum();
            (Ty::Num(0), 1 + depth, cost, vars)
        }
        Node::RandomList(op, args) if commands::random::takes_list(op) => {
            let tys = args.map(|arg| state.tys.get(arg as usize).copied());
            let ty = commands::random::list_type(op, tys)?;
            let mut depth = 0;
            let mut cost = 2u64;
            for arg in args.into_iter().filter(|&arg| arg != super::NONE) {
                let index = arg as usize;
                if state.vars[index] != 0 {
                    return Err("a random list cannot contain a free variable".into());
                }
                depth = depth.max(state.depth[index]);
                cost = cost.saturating_add(state.cost[index]);
            }
            (ty, depth + 1, cost, 0)
        }
        Node::RandomList(_, args) => {
            let mut depth = 0;
            let mut cost = 2u64;
            for (k, arg) in args.into_iter().enumerate() {
                let index = arg as usize;
                let number = match operand_type(c, nodes, index, state.tys[index]) {
                    Ty::Num(_) => true,
                    Ty::Bool => k < 2,
                    _ => false,
                };
                if !number {
                    return Err("a random list needs numbers".into());
                }
                if state.vars[index] != 0 {
                    return Err("a random number cannot contain a free variable".into());
                }
                depth = depth.max(state.depth[index]);
                cost = cost.saturating_add(state.cost[index]);
            }
            (Ty::List(Elem::Num), depth + 1, cost, 0)
        }
        Node::Random(op, args) => {
            let tys = args.map(|arg| {
                let index = arg as usize;
                let ty = *state.tys.get(index)?;
                Some(if op == commands::random::RandomOp::Between {
                    operand_type(c, nodes, index, ty)
                } else {
                    ty
                })
            });
            let ty = commands::random::value_type(op, tys)?;
            let mut depth = 0;
            let mut cost = 2u64;
            for arg in args.into_iter().filter(|&arg| arg != super::NONE) {
                let index = arg as usize;
                if state.vars[index] != 0 {
                    return Err("a random number cannot contain a free variable".into());
                }
                depth = depth.max(state.depth[index]);
                cost = cost.saturating_add(state.cost[index]);
            }
            (ty, depth + 1, cost, 0)
        }
        Node::Probability(op, args) => {
            let numeric_types = args.map(|arg| {
                let index = arg as usize;
                let ty = *state.tys.get(index)?;
                Some(match nodes[index] {
                    Node::Obj(id) if c.kind(id) == Kind::Segment => Ty::Num(0),
                    Node::Cmd(def, _) if def.kind() == Kind::Segment => Ty::Num(0),
                    _ => ty,
                })
            });
            let ty = commands::probability::value_type(op, numeric_types)?;
            let function = op.is_function();
            let mut depth = 0;
            let mut cost = op.cost();
            for (slot, arg) in args
                .into_iter()
                .enumerate()
                .filter(|&(_, arg)| arg != super::NONE)
            {
                let index = arg as usize;
                if !(function && slot == 2) && state.vars[index] != 0 {
                    return Err("a distribution parameter cannot contain a free variable".into());
                }
                depth = depth.max(state.depth[index]);
                cost = cost.saturating_add(state.cost[index].saturating_mul(3));
            }
            (ty, depth + 1, cost, u64::from(function))
        }
        Node::BetaIncomplete { a, b, x, .. } => {
            let (a, b, x) = (a as usize, b as usize, x as usize);
            let number = |i: usize| matches!(state.tys[i], Ty::Num(_) | Ty::Bool);
            if !(number(a) && number(b) && number(x)) {
                return Err("the incomplete beta function needs three numbers".into());
            }
            (
                Ty::Num(0),
                1 + state.depth[a].max(state.depth[b]).max(state.depth[x]),
                1u64.saturating_add(state.cost[a])
                    .saturating_add(state.cost[b])
                    .saturating_add(state.cost[x]),
                state.vars[a]
                    .saturating_add(state.vars[b])
                    .saturating_add(state.vars[x]),
            )
        }
        Node::ApplyN(f, first, n) => {
            if !(3..=17).contains(&n) || n as usize != super::system_arity(c, f) {
                return Err("wrong number of function arguments".into());
            }
            let mut depth = 0;
            let (mut cost, mut vars) = (1u64, 0u64);
            for j in first..first + n {
                let j = j as usize;
                if !matches!(state.tys[j], Ty::Num(_)) {
                    return Err("function coordinates must be numbers".into());
                }
                depth = depth.max(state.depth[j]);
                cost = cost.saturating_add(state.cost[j]);
                vars = vars.saturating_add(state.vars[j]);
            }
            let result =
                super::function_object_entry(c, f).map_or(Ty::Num(0), |e| e.tys[e.root as usize]);
            (result, depth + 1, cost, vars)
        }
        Node::Apply2(f, a, b) => {
            let (a, b) = (a as usize, b as usize);
            if !matches!((state.tys[a], state.tys[b]), (Ty::Num(_), Ty::Num(_))) {
                return Err("function coordinates must be numbers".into());
            }
            (
                if super::inequality::is_inequality(c, f) {
                    Ty::Bool
                } else {
                    Ty::Num(0)
                },
                1 + state.depth[a].max(state.depth[b]),
                1u64.saturating_add(state.cost[a])
                    .saturating_add(state.cost[b]),
                state.vars[a].saturating_add(state.vars[b]),
            )
        }
        Node::FunctionObject(_) => (Ty::Function, 1, 1, 0),
        Node::Degree | Node::AngleLiteral(_) => (Ty::Num(1), 1, 1, 0),
        // `Kernel.getImaginaryUnit`: a `GeoVec2D` in the style COMPLEX
        Node::Imaginary => (Ty::Complex, 1, 1, 0),
        Node::Var => (state.variable, 1, 1, 1),
        Node::VarY => (Ty::Num(0), 1, 1, 1),
        Node::Obj(id) => (object_type(c, id)?, 1, 1, 0),
        Node::Cmd(def, _) => {
            // a segment is a number value and stays an operand everywhere
            if matches!(def.kind(), Kind::Line | Kind::Ray) && !state.line_operands[i] {
                return Err("a line made by a command is only an operand of `∥` and `⟂`".into());
            }
            (result_type(def.kind())?, 1, 1, 0)
        }
        Node::FnName(_) => return Err("a function name needs an argument".into()),
        Node::Tuple(a, b) | Node::Polar(a, b) => {
            let (a, b) = (a as usize, b as usize);
            let coords = [a, b].map(|i| operand_type(c, nodes, i, state.tys[i]));
            let scalar = |ty| matches!(ty, Ty::Num(_) | Ty::Bool);
            let numeric_list = |ty| {
                matches!(
                    ty,
                    Ty::List(Elem::Num | Elem::Bool | Elem::Empty | Elem::Any)
                )
            };
            let ty = if coords.into_iter().all(scalar) {
                Ty::Vec
            } else if matches!(nodes[i], Node::Tuple(..))
                && coords.into_iter().all(|ty| scalar(ty) || numeric_list(ty))
            {
                Ty::List(Elem::Vec)
            } else {
                return Err("coordinates must be numbers".into());
            };
            (
                ty,
                1 + state.depth[a].max(state.depth[b]),
                1u64.saturating_add(state.cost[a])
                    .saturating_add(state.cost[b]),
                state.vars[a].saturating_add(state.vars[b]),
            )
        }
        Node::Un(op, a) => {
            let a = a as usize;
            let ta = match state.tys[a] {
                Ty::Object
                    if matches!(op, Un::X | Un::Y | Un::Z) && is_line(c, nodes, a as u32) =>
                {
                    Ty::Vec
                }
                Ty::List(Elem::Num) if op == Un::Not && is_member_test(nodes, a) => {
                    Ty::List(Elem::Bool)
                }
                t => operand_type(c, nodes, a, t),
            };
            // Some function-valued step operands only become apparent
            // after binding the selected list rows and If branches.
            // bind_formals checks every such coordinate before use.
            let unary = if state.point_increment
                && matches!(op, Un::X | Un::Y)
                && super::point_increment::possible_function(nodes[a])
                && matches!(ta, Ty::Num(_) | Ty::Object | Ty::Function)
            {
                Ty::Num(0)
            } else {
                unary_type(op, ta)?
            };
            let ty = match unary {
                Ty::List(Elem::Bool) if !is_independent(nodes, a as u32) => Ty::List(Elem::Num),
                ty => ty,
            };
            (
                ty,
                1 + state.depth[a],
                state.cost[a].saturating_add(1),
                state.vars[a],
            )
        }
        Node::Bin(op, a, b) => {
            let (a, b) = (a as usize, b as usize);
            if op.is_command() && state.vars[a].saturating_add(state.vars[b]) > 0 {
                // GeoGebra rejects `Mod(x, 3)` in a function
                return Err("a command cannot take `x`".into());
            }
            // `==` and `!=` also compare geometric objects
            // (`ExpressionNode.isEqual`).
            let equality = matches!(op, Bin::Equal | Bin::NotEqual);
            let operand = |i: usize| operand_type(c, nodes, i, state.tys[i]);
            let (ta, tb) = (operand(a), operand(b));
            if op.is_comparison()
                && !equality
                && (is_arc(c, nodes, a) && state.vars[b] > 0
                    || is_arc(c, nodes, b) && state.vars[a] > 0)
            {
                return Err("an arc cannot be compared with `x`".into());
            }
            // `CmdMod` and `CmdDiv` take two numbers or two polynomials,
            // never a list
            if matches!(op, Bin::Mod | Bin::IntDiv)
                && (matches!(ta, Ty::List(_)) || matches!(tb, Ty::List(_)))
            {
                return Err("the command takes two numbers".into());
            }
            let simple = |t: Ty| matches!(t, Ty::Num(_) | Ty::Vec | Ty::Bool | Ty::Object);
            // a point object on the left of `∈` and a region or a path on
            // its right (`Operation.IS_ELEMENT_OF`)
            let point_set = op == Bin::Element
                && matches!(nodes[a], Node::Obj(p) if c.kind(p) == Kind::Point)
                && matches!(nodes[b], Node::Obj(set)
                    if crate::algo::predicate::is_element_set(c.kind(set)));
            let ty = if state.point_increment
                && op == Bin::Sub
                && ta == Ty::Text
                && matches!(tb, Ty::Num(_))
            {
                Ty::Text
            } else if point_set {
                Ty::Bool
            } else if op.is_set_test() || op == Bin::SetDifference {
                set_type(op, ta, tb)?
            } else if op.is_line_test() {
                // a segment is a line here, not its length
                line_test_type(c, nodes, op, a as u32, b as u32, state.tys[a], state.tys[b])?
            } else if op == Bin::VectorProduct {
                vector_product_type(ta, tb)?
            } else if equality
                && matches!(
                    (ta, tb),
                    (Ty::Function | Ty::Object, Ty::Function | Ty::Object)
                )
                && (ta == Ty::Function || tb == Ty::Function)
            {
                // two functions, or a function and a line
                // (`GeoFunction.isEqualExtended`)
                Ty::Bool
            } else if equality && (ta == Ty::Object || tb == Ty::Object) && simple(ta) && simple(tb)
            {
                Ty::Bool
            } else if !equality
                && (op.is_comparison() || op.is_logic())
                && [ta, tb].iter().any(|t| matches!(t, Ty::List(_)))
            {
                member_test_type(c, nodes, &state.tys, op, [(a, ta), (b, tb)])?
            } else {
                binary_type(op, ta, tb)?
            };
            (
                ty,
                1 + state.depth[a].max(state.depth[b]),
                1u64.saturating_add(state.cost[a])
                    .saturating_add(state.cost[b]),
                state.vars[a].saturating_add(state.vars[b]),
            )
        }
        Node::Algebra(op, a, b) => {
            let (a, b) = (a as usize, b as usize);
            if !matches!(state.tys[a], Ty::Num(_))
                || b != NONE as usize && !matches!(state.tys[b], Ty::Num(_))
            {
                return Err("the command needs numeric arguments".into());
            }
            let (bd, bc, bv) = if b == NONE as usize {
                (0, 0, 0)
            } else {
                (state.depth[b], state.cost[b], state.vars[b])
            };
            if state.vars[a].saturating_add(bv) != 0 {
                return Err("a command cannot take `x`".into());
            }
            let ty = if op.makes_list() {
                Ty::List(Elem::Num)
            } else if matches!(op, AlgebraOp::IsPrime | AlgebraOp::IsInteger) {
                Ty::Bool
            } else {
                Ty::Num(0)
            };
            (
                ty,
                1 + state.depth[a].max(bd),
                state.cost[a].saturating_add(bc).saturating_add(1),
                0,
            )
        }
        Node::Extremum(_, f, a, b) => {
            let [f, a, b] = [f, a, b].map(|i| i as usize);
            if [f, a, b]
                .iter()
                .any(|&i| !matches!(state.tys[i], Ty::Num(_)))
            {
                return Err("an extremum needs a numeric function and two numbers".into());
            }
            if state.vars[a] != 0 || state.vars[b] != 0 {
                return Err("an extremum needs fixed bounds".into());
            }
            (
                Ty::Vec,
                1 + state.depth[f].max(state.depth[a]).max(state.depth[b]),
                1u64.saturating_add(state.cost[f])
                    .saturating_add(state.cost[a])
                    .saturating_add(state.cost[b]),
                0,
            )
        }
        Node::SystemFunction(arity, a) => {
            let a = a as usize;
            if !matches!(state.tys[a], Ty::Num(_)) && (arity != 2 || state.tys[a] != Ty::Bool) {
                return Err("a system function must give a number".into());
            }
            (
                state.tys[a],
                state.depth[a] + 1,
                state.cost[a].saturating_add(1),
                0,
            )
        }
        Node::FunctionAsymptotes(a) => {
            let a = a as usize;
            if !(matches!(state.tys[a], Ty::Num(_))
                || matches!(nodes[a], Node::Obj(id) if c.kind(id) == Kind::ImplicitCurve))
            {
                return Err("Asymptote needs a real function or implicit curve".into());
            }
            (
                Ty::List(Elem::Object),
                state.depth[a] + 1,
                state.cost[a].saturating_add(1),
                0,
            )
        }
        Node::VertexForm(a) => {
            let a = a as usize;
            let functionable = match nodes[a] {
                Node::Obj(id) => {
                    c.kind(id).is_number()
                        || matches!(
                            c.kind(id),
                            Kind::Line
                                | Kind::Ray
                                | Kind::Segment
                                | Kind::Conic
                                | Kind::Circle
                                | Kind::Arc
                                | Kind::Sector
                        )
                }
                Node::Apply(_, x) if matches!(nodes[x as usize], Node::Var) => true,
                _ => {
                    matches!(state.tys[a], Ty::Num(_))
                        || state.tys[a] == Ty::Bool && state.vars[a] > 0
                }
            };
            if !functionable {
                return Err("IsVertexForm needs a function, number, line or conic".into());
            }
            (
                Ty::Bool,
                state.depth[a] + 1,
                state.cost[a].saturating_add(1),
                0,
            )
        }
        Node::RootList(a) => {
            let a = a as usize;
            if !matches!(state.tys[a], Ty::List(_)) || state.vars[a] != 0 {
                return Err("RootList needs a list of values".into());
            }
            (
                Ty::List(Elem::Vec),
                state.depth[a] + 1,
                state.cost[a].saturating_add(1),
                0,
            )
        }
        Node::InequalityVertices(a) => (Ty::List(Elem::Vec), state.depth[a as usize] + 1, 2, 0),
        Node::Iteration {
            mode,
            collect,
            formula,
            initial,
            count,
            ..
        } => {
            let [f, a, n] = [formula, initial, count].map(|i| i as usize);
            let ty = commands::function_analysis::iteration_type(
                mode,
                collect,
                state.tys[f],
                state.tys[a],
                state.tys[n],
            )?;
            if state.vars[a] != 0 || state.vars[n] != 0 {
                return Err("Iteration needs fixed initial values and count".into());
            }
            (
                ty,
                1 + state.depth[f].max(state.depth[a]).max(state.depth[n]),
                1u64.saturating_add(state.cost[f])
                    .saturating_add(state.cost[a])
                    .saturating_add(state.cost[n]),
                0,
            )
        }
        Node::PolynomialPart(_, a, b) => {
            let (a, b) = (a as usize, b as usize);
            if !matches!((state.tys[a], state.tys[b]), (Ty::Num(_), Ty::Num(_))) {
                return Err("polynomial division needs numeric functions".into());
            }
            (
                Ty::Num(0),
                1 + state.depth[a].max(state.depth[b]),
                1u64.saturating_add(state.cost[a])
                    .saturating_add(state.cost[b]),
                1,
            )
        }
        Node::If(mode, cond, then, rest) => {
            let (cond, then) = (cond as usize, then as usize);
            if state.tys[cond] != Ty::Bool {
                // `CmdIf`: `argErr` for a condition that is no boolean
                return Err("the condition of `If` must be a boolean".into());
            }
            let branch = |i: usize| match mode {
                IfMode::Else | IfMode::List | IfMode::ListNext if !is_arc(c, nodes, i) => {
                    operand_type(c, nodes, i, state.tys[i])
                }
                _ => state.tys[i],
            };
            let (ty, d, k, v) = if rest == NONE {
                (branch(then), 0, 0, 0)
            } else {
                let r = rest as usize;
                let ty = match mode {
                    IfMode::Algo => conditional_type(nodes, &state.tys, then, r),
                    IfMode::AlgoNext => state.tys[then],
                    _ => join(branch(then), branch(r))?,
                };
                (ty, state.depth[r], state.cost[r], state.vars[r])
            };
            if matches!(mode, IfMode::Else | IfMode::List | IfMode::ListNext)
                && !matches!(ty, Ty::Num(_))
            {
                // `CmdIf.checkAdd`: the branches must be functions
                return Err("the branches of a function's `If` must be numbers".into());
            }
            (
                ty,
                1 + state.depth[cond].max(state.depth[then]).max(d),
                1u64.saturating_add(state.cost[cond])
                    .saturating_add(state.cost[then])
                    .saturating_add(k),
                state.vars[cond]
                    .saturating_add(state.vars[then])
                    .saturating_add(v),
            )
        }
        Node::Cas(op, a, b) => {
            let a = a as usize;
            let b = (b != NONE).then_some(b as usize);
            let nested = i as u32 != state.body_root;
            let mut argument = state.tys[a];
            let graph = match (argument, op, b) {
                (Ty::Object, cas::Op::Simplify, None) => graph::source(c, nodes, a as u32),
                _ => None,
            };
            if let Some(id) = graph {
                if nested && graph::admits_nested(c, id) {
                    state.graph_rewrites += 1;
                    if state.graph_rewrites > graph::MAX_NESTED_REWRITES {
                        return Err("too many nested graph rewrites".into());
                    }
                    argument = Ty::Function;
                }
                #[cfg(feature = "giac")]
                if !nested && cas::giac_admits() {
                    argument = Ty::Function;
                }
            }
            let ty = op.result_type(argument, b.map(|i| state.tys[i]))?;
            let vars = if op.is_function() {
                state.vars[a]
                    .saturating_add(b.map_or(0, |i| state.vars[i]))
                    .max(u64::from(
                        (if nested { argument } else { state.tys[a] }) == Ty::Function
                            || b.is_some_and(|i| state.tys[i] == Ty::Function),
                    ))
            } else if matches!(
                op,
                super::cas::Op::NextPrime | super::cas::Op::PreviousPrime
            ) {
                state.vars[a]
            } else {
                0
            };
            (
                ty,
                1 + state.depth[a].max(b.map_or(0, |i| state.depth[i])),
                1u64.saturating_add(state.cost[a])
                    .saturating_add(b.map_or(0, |i| state.cost[i])),
                vars,
            )
        }
        Node::Apply(f, a) if c.kind(f) == Kind::Curve => {
            let a = a as usize;
            if !matches!(state.tys[a], Ty::Num(_)) {
                return Err("a curve takes a number".into());
            }
            (
                Ty::Vec,
                1 + state.depth[a],
                2u64.saturating_add(state.cost[a]),
                state.vars[a],
            )
        }
        Node::Apply(f, a) => {
            let a = a as usize;
            // `handleFunction`: a complex argument evaluates the whole body
            // of a function in the complex arithmetic
            if state.tys[a] == Ty::Complex {
                let (ty, d, k, v) = application_complex_type(c, f)?;
                (
                    ty,
                    d.saturating_add(state.depth[a]),
                    k.saturating_add(state.cost[a]),
                    v,
                )
            } else {
                // a point or a vector is evaluated to its first coordinate
                // (`evaluateDouble`), so `f((3, 4))` is `f(3)`
                let argument = operand_type(c, nodes, a, state.tys[a]);
                let list = c.kind(f) == Kind::Function
                    && matches!(
                        argument,
                        Ty::List(
                            Elem::Num
                                | Elem::Vec
                                | Elem::Bool
                                | Elem::List
                                | Elem::Empty
                                | Elem::Any
                        )
                    );
                if !list && !matches!(argument, Ty::Num(_) | Ty::Bool | Ty::Vec) {
                    return Err("a function takes a number".into());
                }
                // A direct call of a line or a conic samples its coefficients once.
                // In a function body it can substitute the argument repeatedly.
                let (fd, fc, fv) =
                    if !state.expand_line_calls && super::evaluatable::is_evaluatable(c.kind(f)) {
                        (1, 1, 1)
                    } else {
                        super::function_metrics(c, f)
                    };
                let boolean = super::function_signature(c, f).is_some_and(|f| f.boolean);
                let ty = if list {
                    Ty::List(if argument == Ty::List(Elem::List) {
                        Elem::List
                    } else if argument == Ty::List(Elem::Any) {
                        Elem::Any
                    } else if boolean {
                        Elem::Bool
                    } else {
                        Elem::Num
                    })
                } else if boolean {
                    Ty::Bool
                } else {
                    Ty::Num(0)
                };
                (
                    ty,
                    fd.saturating_add(state.depth[a]),
                    1u64.saturating_add(fc)
                        .saturating_add(fv.max(1).saturating_mul(state.cost[a])),
                    fv.saturating_mul(state.vars[a]),
                )
            }
        }
        Node::Inverse(a) => {
            let a = a as usize;
            if !matches!(state.tys[a], Ty::Num(_)) {
                return Err("`Invert` needs a function or matrix".into());
            }
            // Inverting an inverse visits its source to check for an
            // inverse and again to evaluate the original function.
            (
                Ty::Num(0),
                1 + state.depth[a],
                state.cost[a].saturating_mul(2).saturating_add(1),
                1,
            )
        }
        Node::Dilate(src, factor, center) => {
            let (s, f, p) = (src as usize, factor as usize, center as usize);
            if !matches!(state.tys[f], Ty::Num(_))
                || center != NONE
                    && (state.tys[p] != Ty::Vec
                        || vec_kind(c, nodes, &state.tys, center) != Kind::Point)
            {
                return Err("`Dilate` needs a numeric factor and an optional point".into());
            }
            let ty = match state.tys[s] {
                ty @ (Ty::List(_) | Ty::Bool | Ty::Object | Ty::Function) => ty,
                Ty::Num(_) => Ty::Num(0),
                _ => return Err("expected a list or a function".into()),
            };
            let (pd, pc, pv) = if center == NONE {
                (0, 0, 0)
            } else {
                (state.depth[p], state.cost[p], state.vars[p])
            };
            (
                ty,
                1 + state.depth[s].max(state.depth[f]).max(pd),
                state.cost[s]
                    .saturating_add(state.cost[f])
                    .saturating_add(pc)
                    .saturating_add(1),
                state.vars[s]
                    .saturating_add(state.vars[f])
                    .saturating_add(pv),
            )
        }
        Node::Transform(op, src, object, third) => {
            let (s, o, t) = (src as usize, object as usize, third as usize);
            let Ty::List(elem) = state.tys[s] else {
                return Err(format!(
                    "`{}` needs a list",
                    match op {
                        TransformOp::Translate => "Translate",
                        TransformOp::Rotate => "Rotate",
                        TransformOp::Mirror => "Mirror",
                        TransformOp::Shear => "Shear",
                        TransformOp::Stretch => "Stretch",
                    }
                ));
            };
            // a function becomes the curve of its graph under everything but
            // a translation and a mirror in a point
            let elem = match op {
                TransformOp::Rotate | TransformOp::Shear | TransformOp::Stretch
                    if elem == Elem::Function =>
                {
                    Elem::Object
                }
                TransformOp::Mirror
                    if elem == Elem::Function && !matches!(state.tys[o], Ty::Vec | Ty::Complex) =>
                {
                    Elem::Object
                }
                _ => elem,
            };
            let (td, tc, tv) = if third == NONE {
                (0, 0, 0)
            } else {
                (state.depth[t], state.cost[t], state.vars[t])
            };
            (
                Ty::List(elem),
                1 + state.depth[s].max(state.depth[o]).max(td),
                state.cost[s]
                    .saturating_add(state.cost[o])
                    .saturating_add(tc)
                    .saturating_add(1),
                state.vars[s]
                    .saturating_add(state.vars[o])
                    .saturating_add(tv),
            )
        }
        Node::Local(depth, elem) => (state.local(depth, elem)?, 1, 1, 0),
        Node::ObjectDefined(_) => (Ty::Bool, 1, 1, 0),
        Node::IntervalBound(..) => (Ty::Num(0), 1, 1, 0),
        Node::Defined(a, function) => {
            let a = a as usize;
            (
                Ty::Bool,
                1 + state.depth[a],
                1u64.saturating_add(state.cost[a]),
                if function { 0 } else { state.vars[a] },
            )
        }
        Node::Filter {
            keep,
            list,
            condition,
            ..
        } => {
            let (l, cond) = (list as usize, condition as usize);
            let Ty::List(elem) = state.tys[l] else {
                return Err("the filter needs a list".into());
            };
            if state.tys[cond] != Ty::Bool {
                return Err("the filter needs a boolean condition".into());
            }
            let ty = if keep { Ty::List(elem) } else { Ty::Num(0) };
            (
                ty,
                1 + state.depth[l].max(state.depth[cond]),
                state.cost[l]
                    .saturating_add(state.cost[cond])
                    .saturating_add(1),
                state.vars[l].saturating_add(state.vars[cond]),
            )
        }
        Node::Vector(a) => {
            let a = a as usize;
            (
                Ty::Vec,
                1 + state.depth[a],
                state.cost[a].saturating_add(1),
                state.vars[a],
            )
        }
        Node::Item(a) => {
            let a = a as usize;
            (state.tys[a], state.depth[a], state.cost[a], state.vars[a])
        }
        Node::ItemObject(_) => (Ty::Object, 1, 1, 0),
        Node::CellWatch(_) => (Ty::Num(0), 1, 1, 0),
        Node::CellItem(id) => (object_type(c, id)?, 1, 1, 0),
        Node::CellRange(first, len, template) => {
            let mut elem = Elem::Empty;
            for item in first..first + len {
                if matches!(nodes[item as usize], Node::CellItem(id) if !c.is_blank_cell(id)) {
                    elem = join_elem(elem, elem_of(state.tys[item as usize]));
                }
            }
            let elem = if elem == Elem::Empty { template } else { elem };
            (Ty::List(elem), 2, u64::from(len) + 1, 0)
        }
        Node::CellLookup(a, b, kind) => {
            let (a, b) = (a as usize, b as usize);
            if !matches!((state.tys[a], state.tys[b]), (Ty::Num(_), Ty::Num(_))) {
                return Err("spreadsheet coordinates must be numbers".into());
            }
            let ty = if kind == Kind::List {
                Ty::List(Elem::Any)
            } else {
                result_type(kind)?
            };
            (
                ty,
                1 + state.depth[a].max(state.depth[b]),
                1 + state.cost[a] + state.cost[b],
                state.vars[a] + state.vars[b],
            )
        }
        Node::List(first, len) => {
            let mut elem = Elem::Empty;
            let (mut d, mut k, mut v) = (0u32, 1u64, 0u64);
            for item in first..first.saturating_add(len) {
                let item = item as usize;
                elem = join_elem(elem, elem_of(state.tys[item]));
                d = d.max(state.depth[item]);
                k = k.saturating_add(state.cost[item]);
                v = v.saturating_add(state.vars[item]);
            }
            (Ty::List(elem), 1 + d, k, v)
        }
        Node::ListOp(ListOp::AngleStat, l, _) => {
            let l = l as usize;
            (
                Ty::Num(1),
                1 + state.depth[l],
                1 + state.cost[l],
                state.vars[l],
            )
        }
        Node::ListOp(op, l, n) => {
            if op == ListOp::Normalize && !normalize_points_fit(c, nodes, &state.tys, l) {
                return Err("Normalize cannot read a mixed list as points".into());
            }
            let elem = match state.tys[l as usize] {
                Ty::List(e) => e,
                _ => {
                    // `First(locus, n)`: the points of the locus or of the
                    // freehand function (`AlgoFirstLocus`)
                    if matches!(op, ListOp::First | ListOp::Last)
                        && matches!(nodes[l as usize], Node::Obj(id)
                            if c.kind(id) == Kind::Locus
                                || crate::algo::calculus::freehand_list(c, id).is_some())
                        && (n == NONE || matches!(state.tys[n as usize], Ty::Num(_) | Ty::Bool))
                    {
                        return Ok(assign(
                            state,
                            i as u32,
                            Ty::List(Elem::Vec),
                            1 + if n == NONE {
                                0
                            } else {
                                state.depth[n as usize]
                            },
                            1u64 + if n == NONE { 0 } else { state.cost[n as usize] },
                            if n == NONE { 0 } else { state.vars[n as usize] },
                        ));
                    }
                    // `l(i, j)` past the levels of the list: an undefined
                    // number (`handleElementOf`, wrong depth)
                    if op == ListOp::Index
                        && matches!(nodes[l as usize], Node::ListOp(ListOp::Index, ..))
                        && n != NONE
                        && matches!(state.tys[n as usize], Ty::Num(_) | Ty::Bool)
                    {
                        let (l, n) = (l as usize, n as usize);
                        return Ok(assign(
                            state,
                            i as u32,
                            Ty::Num(0),
                            1 + state.depth[l].max(state.depth[n]),
                            1 + state.cost[l] + state.cost[n],
                            state.vars[l] + state.vars[n],
                        ));
                    }
                    return Err("the command needs a list".into());
                }
            };
            // The object keeps its mixed slots. Only this use of the
            // list as a fold argument has function type.
            let elem = if matches!(op, ListOp::Sum | ListOp::Product)
                && matches!(elem, Elem::Any | Elem::Object)
                && (n == NONE || matches!(state.tys[n as usize], Ty::Num(0)))
                && super::function_fold_argument(c, nodes[l as usize], Ty::List(elem))
            {
                state.tys[l as usize] = Ty::List(Elem::Function);
                Elem::Function
            } else {
                elem
            };
            let object = commands::takes_object(op);
            let second_list = commands::second_list(op);
            if n != NONE
                && !object
                && !second_list
                && !matches!(state.tys[n as usize], Ty::Num(_) | Ty::Bool)
            {
                return Err("the index must be a number".into());
            }
            // `Sum` and `Product` of a list holding a point, a vector or a
            // complex number next to another element give an undefined
            // point (`PointNDFold` refuses the other element)
            let elem = if matches!(op, ListOp::Sum | ListOp::Product)
                && elem == Elem::Any
                && list_has_coordinates(c, nodes, &state.tys, l)
            {
                Elem::Vec
            } else {
                elem
            };
            // a list of numbers and booleans has mixed elements
            let numbers = matches!(elem, Elem::Num | Elem::Bool | Elem::Empty | Elem::Any);
            let ty = match deep_index_type(c, nodes, op, elem, i) {
                Some(ty) => ty,
                // The XML vertical-step reader keeps a statistic with
                // nonnumeric data as an undefined number. Ordinary input
                // retains the command's argument checks.
                None if state.point_increment
                    && super::point_increment::accepts_statistic(op, elem, n) =>
                {
                    Ty::Num(0)
                }
                None => commands::list_type(op, elem, numbers, nodes, &state.tys[..i], l, n)?,
            };
            let (nd, nc, nv) = if n == NONE {
                (0, 0, 0)
            } else {
                (
                    state.depth[n as usize],
                    state.cost[n as usize],
                    state.vars[n as usize],
                )
            };
            (
                ty,
                1 + state.depth[l as usize].max(nd),
                1u64.saturating_add(state.cost[l as usize])
                    .saturating_add(nc),
                state.vars[l as usize]
                    .saturating_add(nv)
                    .saturating_add(u64::from(
                        matches!(op, ListOp::Sum | ListOp::Product) && elem == Elem::Function,
                    )),
            )
        }
        Node::Range(..) | Node::Seq(..) => {
            let (args, elem): (&[u32], Elem) = match nodes[i] {
                Node::Range(a, b, c2) => (&[a, b, c2], Elem::Num),
                Node::Seq(e, a, b, c2, _) => (&[a, b, c2, e], elem_of(state.tys[e as usize])),
                _ => unreachable!("matched above"),
            };
            let (mut d, mut k, mut v) = (0u32, 1u64, 0u64);
            for (j, &a) in args.iter().enumerate() {
                if a == NONE {
                    continue;
                }
                let a = a as usize;
                if j < 3
                    && !matches!(
                        operand_type(c, nodes, a, state.tys[a]),
                        Ty::Num(_) | Ty::Bool
                    )
                {
                    return Err("the bounds of `Sequence` must be numbers".into());
                }
                d = d.max(state.depth[a]);
                k = k.saturating_add(state.cost[a]);
                v = v.saturating_add(state.vars[a]);
            }
            (Ty::List(elem), 1 + d, k, v)
        }
        Node::Call(CallOp::Zip, first, len) => {
            // the variables of the `Zip` take the elements of their lists;
            // the expression, parsed before them, is typed again with every
            // variable bound, as `resArgsForZip` resolves it last
            let expression = match nodes[first as usize] {
                Node::Item(e) => e,
                _ => return Err("the expression of a `Zip` is missing".into()),
            };
            // the bindings of this `Zip` only: they are popped again once
            // its expression is typed, so a `Zip` never retypes the
            // variable of a later `Sequence` of the same depth
            let bound = state.zip_locals.len();
            for k in 0..(len - 1) / 2 {
                let local = nodes[(first + 1 + 2 * k) as usize];
                let list = match nodes[(first + 2 + 2 * k) as usize] {
                    Node::Item(a) => a,
                    _ => return Err("the list of a `Zip` variable is missing".into()),
                };
                if let (Node::Local(d, _), Ty::List(e)) = (local, state.tys[list as usize]) {
                    // A curve is a geometric object whose call gives a point.
                    // Read the template without walking or evaluating the list.
                    let curve = match nodes[list as usize] {
                        Node::List(first, len) if len > 0 => matches!(
                            nodes[first as usize], Node::ItemObject(id) if c.kind(id) == Kind::Curve
                        ),
                        Node::Obj(id) => matches!(
                            c.elements(id).and_then(|list| list.get(0)),
                            Some(Element::Value(Kind::Curve, _))
                        ),
                        _ => false,
                    };
                    let elem = if curve {
                        Ty::Object
                    } else {
                        ty_of(e).unwrap_or(Ty::Num(0))
                    };
                    state.zip_locals.push((d, elem));
                }
            }
            // the expressions of `Zip` calls nested in this one are typed
            // by their own arms, with their own variables bound
            let block = subtree_min(nodes, expression);
            let mut nested: Vec<(u32, u32)> = Vec::new();
            for j in block..=expression {
                if let Node::Call(CallOp::Zip, inner_first, _) = nodes[j as usize] {
                    if let Node::Item(inner_expression) = nodes[inner_first as usize] {
                        nested.push((subtree_min(nodes, inner_expression), inner_expression));
                    }
                }
            }
            // the whole expression is typed again, now with its variables
            // bound (`check` leaves it out of its own walk)
            for j in block..=expression {
                if (j as usize) < i && !nested.iter().any(|&(lo, hi)| lo <= j && j <= hi) {
                    type_node(c, nodes, state, j)?;
                }
            }
            // The input lists between the expression and its Item wrapper
            // are outside the Zip scope. Their own locals may reuse a depth.
            type_node(c, nodes, state, first)?;
            state.zip_locals.truncate(bound);
            let tys = &state.tys[..i];
            let (mut md, mut mk, mut mv) = (0u32, 1u64, 0u64);
            for arg in first..first.saturating_add(len) {
                let arg = arg as usize;
                if arg < tys.len() {
                    md = md.max(state.depth[arg]);
                    mk = mk.saturating_add(state.cost[arg]);
                    mv = mv.saturating_add(state.vars[arg]);
                }
            }
            (
                Ty::List(elem_of(state.tys[expression as usize])),
                1 + md,
                mk,
                mv,
            )
        }
        Node::Call(CallOp::Lambda, first, _) => {
            // the body's variable is the function's own
            let first = first as usize;
            if !matches!(state.tys[first], Ty::Num(_) | Ty::Bool) {
                return Err("a list function must give a number or a boolean".into());
            }
            (Ty::Function, 1 + state.depth[first], state.cost[first], 0)
        }
        Node::Call(CallOp::LocalApply, first, len) => {
            // The local is followed by one or two arguments.
            if !(2..=3).contains(&len) {
                return Err("a Zip function takes one or two arguments".into());
            }
            let local = match nodes[first as usize] {
                Node::Item(a) => a,
                _ => first,
            };
            let Node::Local(depth, elem) = nodes[local as usize] else {
                return Err("the variable of an application is missing".into());
            };
            let ty = state.local(depth, elem)?;
            let args = first + 1..first.saturating_add(len);
            let (mut md, mut mk, mut mv) = (0u32, 1u64, 0u64);
            for arg in args.clone() {
                let arg = arg as usize;
                md = md.max(state.depth[arg]);
                mk = mk.saturating_add(state.cost[arg]);
                mv = mv.saturating_add(state.vars[arg]);
            }
            if ty == Ty::Object && elem == Elem::List {
                // A Zip binding is marked Object only for a curve template.
                if len != 2 || !matches!(state.tys[(first + 1) as usize], Ty::Num(_)) {
                    return Err("a curve takes one numeric parameter".into());
                }
                (Ty::Vec, 1 + md, mk, mv)
            } else if matches!(ty, Ty::Function | Ty::Object) {
                for arg in args {
                    let arg = arg as usize;
                    let argument = operand_type(c, nodes, arg, state.tys[arg]);
                    if !matches!(argument, Ty::Num(_) | Ty::Bool | Ty::Vec) {
                        return Err("a function takes a number".into());
                    }
                }
                (Ty::Num(0), 1 + md, mk, mv)
            } else {
                // the product with the arguments: with the first, or with
                // the point of two, as `f(1)` and `f(1, 2)` read before
                let arg = first + 1;
                let operand = if len == 3
                    && matches!(state.tys[arg as usize], Ty::Num(_))
                    && matches!(state.tys[(arg + 1) as usize], Ty::Num(_))
                {
                    Ty::Vec
                } else {
                    state.tys[arg as usize]
                };
                (binary_type(Bin::Mul, ty, operand)?, 1 + md, mk, mv)
            }
        }
        Node::Call(op, first, len) => {
            let ty = commands::call_type(op, c, nodes, &state.tys[..i], first, len)?;
            let (mut md, mut mk, mut mv) = (0u32, 1u64, 0u64);
            for arg in first..first.saturating_add(len) {
                let arg = arg as usize;
                md = md.max(state.depth[arg]);
                mk = mk.saturating_add(state.cost[arg]);
                mv = mv.saturating_add(state.vars[arg]);
            }
            (ty, 1 + md, mk, mv)
        }
    };
    state.tys[i] = ty;
    state.depth[i] = d;
    state.cost[i] = k;
    state.vars[i] = v;
    Ok((ty, d, k, v))
}

/// Assigns an already computed type and returns it (a typing that does not
/// read the state any further).
fn assign(state: &mut State, i: u32, ty: Ty, d: u32, k: u64, v: u64) -> (Ty, u32, u64, u64) {
    state.tys[i as usize] = ty;
    state.depth[i as usize] = d;
    state.cost[i as usize] = k;
    state.vars[i as usize] = v;
    (ty, d, k, v)
}

fn object_type(c: &Construction, id: Id) -> Result<Ty, String> {
    let kind = c.kind(id);
    match (kind, c.def(id)) {
        (Kind::List, Def::Expr(d)) => Ok(super::entry(c, d).root_ty()),
        (Kind::List, Def::Chart(_) | Def::Prove(_)) => Ok(Ty::List(Elem::Any)),
        // a walk holds copies of its expression
        (Kind::List, Def::Walk(d)) => Ok(Ty::List(match c.kind(c.list(d.args)[0]) {
            Kind::Number | Kind::Angle => Elem::Num,
            Kind::Boolean => Elem::Bool,
            Kind::Point | Kind::Vector => Elem::Vec,
            _ => Elem::Object,
        })),
        // a locus is the argument of `First(locus, n)` (`AlgoFirstLocus`);
        // anywhere else it reads as a plain number, which no operation
        // makes sense of and evaluates to the undefined number
        (Kind::Locus, _) => Ok(Ty::Num(0)),
        // a point or vector in the style `COORD_COMPLEX` is a complex number
        _ if matches!(kind, Kind::Point | Kind::Vector)
            && c.coordinate_mode(id) == Some(crate::algo::point::CoordMode::Complex) =>
        {
            Ok(Ty::Complex)
        }
        (kind, _) => result_type(kind),
    }
}

// ExpressionNode.shouldEvaluateToGeoVector follows the left side.
// The right side can veto it, except for a literal pair. Recurse
// through numeric expressions too: x(A) reads a point, but x(v)
// reads a vector. A command like Length produces a new number.
pub(super) fn permits_vector(
    c: &Construction,
    nodes: &[Node],
    node: Node,
    ty: Ty,
    read: impl Fn(u32) -> bool,
) -> bool {
    match (node, ty) {
        (Node::Item(arg), _) | (Node::Un(_, arg), Ty::Vec) => read(arg),
        (Node::CellLookup(_, _, kind), Ty::Vec) => kind == Kind::Vector,
        (Node::Un(Un::Length, _), Ty::Num(_)) => true,
        (Node::Un(_, arg), Ty::Num(_)) => read(arg),
        (Node::Apply(..) | Node::Apply2(..) | Node::ApplyN(..), Ty::Num(_)) => false,
        (
            Node::Bin(
                Bin::Add
                | Bin::Sub
                | Bin::Mul
                | Bin::Div
                | Bin::Pow
                | Bin::RootPow
                | Bin::Atan2
                | Bin::Atan2D
                | Bin::LogB
                | Bin::Round2,
                a,
                b,
            ),
            Ty::Vec | Ty::Num(_),
        ) => read(a) && (read(b) || matches!(nodes[b as usize], Node::Tuple(..) | Node::Polar(..))),
        (_, Ty::Num(_)) => true,
        (Node::Obj(id), Ty::Vec) => c.kind(id) == Kind::Vector,
        (Node::Cmd(def, _), Ty::Vec) => def.kind() == Kind::Vector,
        (Node::Vector(_), Ty::Vec) => true,
        (Node::ListOp(ListOp::ApplyMatrixCoordinates { vector }, ..), Ty::Vec) => vector,
        (
            Node::ListOp(
                ListOp::Element(Some(Kind::Vector))
                | ListOp::ObjectIndex(Some(Kind::Vector))
                | ListOp::SelectedElement(Kind::Vector),
                ..,
            ),
            Ty::Vec,
        ) => true,
        (Node::If(_, _, value, _), Ty::Vec) => read(value),
        _ => false,
    }
}

/// A list element and the same expression passed to a command
/// separately must have the same kind. Keep complex values as points.
pub(super) fn vec_kind(c: &Construction, nodes: &[Node], tys: &[Ty], i: u32) -> Kind {
    // Look only at this element during evaluation. Building a prefix
    // table per row would make literal lists quadratic.
    fn walk(c: &Construction, nodes: &[Node], tys: &[Ty], i: u32, left: u32) -> bool {
        left != 0
            && permits_vector(c, nodes, nodes[i as usize], tys[i as usize], |child| {
                walk(c, nodes, tys, child, left - 1)
            })
    }
    if tys.get(i as usize) == Some(&Ty::Vec) && walk(c, nodes, tys, i, super::parse::MAX_DEPTH) {
        Kind::Vector
    } else {
        Kind::Point
    }
}

/// The element type of a list of elements of type `t`.
pub(super) fn elem_of(t: Ty) -> Elem {
    match t {
        Ty::Num(_) => Elem::Num,
        Ty::Vec => Elem::Vec,
        Ty::Complex => Elem::Complex,
        Ty::Bool => Elem::Bool,
        Ty::Function => Elem::Function,
        Ty::Text => Elem::Text,
        Ty::List(_) => Elem::List,
        Ty::Object => Elem::Object,
    }
}

pub(super) fn join_elem(a: Elem, b: Elem) -> Elem {
    match (a, b) {
        (Elem::Empty, t) | (t, Elem::Empty) => t,
        (a, b) if a == b => a,
        // a list of complex numbers and Cartesian points reads its elements
        // as points
        (Elem::Vec, Elem::Complex) | (Elem::Complex, Elem::Vec) => Elem::Vec,
        _ => Elem::Any,
    }
}

/// The reference reads every entry as a point when the first entry is a
/// point or the last entry is a point after a numeric scan.
fn normalize_points_fit(c: &Construction, nodes: &[Node], types: &[Ty], list: u32) -> bool {
    let fits = |len: usize, first_numeric: bool, is_point: &dyn Fn(usize) -> bool| {
        len == 0 || !(is_point(0) || first_numeric && is_point(len - 1)) || (0..len).all(is_point)
    };
    match nodes[list as usize] {
        Node::List(start, len) if len != 0 => {
            let is_point = |i: usize| {
                let item = start + i as u32;
                matches!(types[item as usize], Ty::Vec | Ty::Complex)
                    && vec_kind(c, nodes, types, item) == Kind::Point
            };
            fits(
                len as usize,
                matches!(types[start as usize], Ty::Num(_)),
                &is_point,
            )
        }
        Node::Obj(id) => c.elements(id).is_none_or(|items| {
            let first_numeric =
                matches!(items.get(0), Some(super::Element::Value(kind, _)) if kind.is_number());
            fits(items.len(), first_numeric, &|i| {
                items.raw_point(i).is_some()
            })
        }),
        _ => true,
    }
}

/// Whether a list of mixed elements holds a point, a vector or a complex
/// number: a literal by the types of its items, an object by its elements.
fn list_has_coordinates(c: &Construction, nodes: &[Node], tys: &[Ty], l: u32) -> bool {
    match nodes[l as usize] {
        Node::List(first, len) => {
            (first..first + len).any(|k| matches!(tys[k as usize], Ty::Vec | Ty::Complex))
        }
        Node::Obj(id) => c.elements(id).is_some_and(|list| {
            list.iter().any(|element| {
                matches!(
                    element,
                    super::Element::Value(Kind::Point | Kind::Vector, _)
                )
            })
        }),
        _ => false,
    }
}

/// The type of one element of a list (`GeoList.createTemplateElement` for
/// an empty one: a number).
/// `l(i, j, ...)` of a list object whose elements are lists of lists: the
/// type of what the indexes reach, read from the current value of the list
/// along its first elements (`handleElementOf` walks one level per index).
/// `None` when the chain does not start at a list object or has no more
/// levels than the types of list elements know.
fn deep_index_type(
    c: &Construction,
    nodes: &[Node],
    op: ListOp,
    elem: Elem,
    i: usize,
) -> Option<Ty> {
    if op != ListOp::Index || elem != Elem::Any {
        return None;
    }
    let mut levels = 0;
    let mut node = i;
    let id = loop {
        match nodes[node] {
            Node::ListOp(ListOp::Index, l, _) => {
                levels += 1;
                node = l as usize;
            }
            Node::Obj(id) if c.kind(id) == Kind::List => break id,
            _ => return None,
        }
    };
    if levels < 2 {
        return None;
    }
    let mut list = c.elements(id)?;
    for level in 1..=levels {
        match list.get(0)? {
            super::Element::List(inner) if level < levels => list = inner,
            super::Element::List(inner) => {
                let elem = match inner.get(0) {
                    None => Elem::Empty,
                    Some(super::Element::List(_)) => Elem::List,
                    Some(super::Element::Text(_)) => Elem::Text,
                    Some(super::Element::Value(kind, _)) => match kind {
                        Kind::Number | Kind::Angle => Elem::Num,
                        Kind::Point | Kind::Vector => Elem::Vec,
                        Kind::Boolean => Elem::Bool,
                        _ => return None,
                    },
                };
                return Some(Ty::List(elem));
            }
            // more indexes than levels: an undefined number
            _ => return None,
        }
    }
    None
}

pub(super) fn ty_of(e: Elem) -> Result<Ty, String> {
    match e {
        Elem::Num | Elem::Empty => Ok(Ty::Num(0)),
        Elem::Vec => Ok(Ty::Vec),
        Elem::Complex => Ok(Ty::Complex),
        Elem::Bool => Ok(Ty::Bool),
        Elem::Function => Ok(Ty::Function),
        Elem::Text => Ok(Ty::Text),
        Elem::List => Ok(Ty::List(Elem::Any)),
        Elem::Object => Err("geometric list elements cannot be used as operands".into()),
        Elem::Any => Err("the elements of the list have different types".into()),
    }
}

/// The number that a command reading numbers gives (`AlgoStats1D`,
/// `AlgoListMinMax`); an error unless the elements may all be numbers.
pub(super) fn of_numbers(numbers: bool) -> Result<Ty, String> {
    if !numbers {
        return Err("the command needs a list of numbers".into());
    }
    Ok(Ty::Num(0))
}

fn result_type(kind: Kind) -> Result<Ty, String> {
    match kind {
        Kind::Number => Ok(Ty::Num(0)),
        Kind::Angle => Ok(Ty::Num(1)),
        Kind::Point | Kind::Vector => Ok(Ty::Vec),
        Kind::Boolean => Ok(Ty::Bool),
        Kind::Text => Ok(Ty::Text),
        _ => Ok(Ty::Object),
    }
}

/// `MyDouble`: functions drop the angle dimension except `abs`, `floor`,
/// `ceil` and `round`. A point or a vector is the complex number of its
/// coordinates for the functions that take one (`Operation`), whatever its
/// style: they give a complex number, `x()`, `y()`, `real()`, `imaginary()`
/// and `abs()` a number, `arg()` and `alt()` an angle, `floor()`, `ceil()`
/// and `round()` the operand's own style. A function that takes a number
/// only refuses both.
fn unary_type(op: Un, a: Ty) -> Result<Ty, String> {
    if let Ty::List(e) = a {
        // `MyList.apply`: element by element
        if op == Un::FractionalPart && e == Elem::List {
            return Ok(Ty::List(Elem::List));
        }
        return Ok(Ty::List(elem_of(scalar_unary_type(op, ty_of(e)?)?)));
    }
    scalar_unary_type(op, a)
}

fn scalar_unary_type(op: Un, a: Ty) -> Result<Ty, String> {
    if op == Un::Not {
        // `Operation.NOT`: `illegalBoolean` for anything else
        return match a {
            Ty::Bool => Ok(Ty::Bool),
            _ => Err("`\u{ac}` needs a boolean".into()),
        };
    }
    let complex = |complex: bool| {
        if complex {
            Ty::Complex
        } else {
            Ty::Vec
        }
    };
    match (op, a) {
        (Un::X | Un::Y | Un::Z | Un::Real | Un::Imaginary, Ty::Vec | Ty::Complex) => Ok(Ty::Num(0)),
        // `ExpressionNodeEvaluator.handleXcoord`, `handleYcoord` and
        // `handleZcoord`: anything but a vector, a 3D vector or a line is
        // `illegalArgument`, a `MyBoolean` as much as a number (`x(true)`).
        (Un::X | Un::Y | Un::Z, Ty::Num(_) | Ty::Bool) => {
            Err("a coordinate needs a point, vector or line".into())
        }
        // `real(3)` is 3, `imaginary(3)` is 0, `conjugate(3)` is 3; the copy
        // `getNumber()` makes has no angle dimension
        (Un::Real | Un::Conjugate, Ty::Num(_)) => Ok(Ty::Num(0)),
        (Un::Imaginary, Ty::Num(_)) => Ok(Ty::Num(0)),
        // `arg(number)`: 0 or π, a number; `alt(number)`: the angle 0
        (Un::Arg, Ty::Num(_)) => Ok(Ty::Num(0)),
        (Un::Alt, Ty::Num(_)) => Ok(Ty::Num(1)),
        (Un::Abs | Un::Length, Ty::Vec | Ty::Complex) => Ok(Ty::Num(0)),
        // `Operation.ARG` and `ALT` of a point: `setAngle`
        (Un::Arg | Un::Alt, Ty::Vec | Ty::Complex) => Ok(Ty::Num(1)),
        // `GeoVec2D.round`, `floor` and `ceil` keep the style of the operand
        (Un::Floor | Un::Ceil | Un::Round, ty @ (Ty::Vec | Ty::Complex)) => Ok(ty),
        (
            Un::Sin
            | Un::Cos
            | Un::Tan
            | Un::Csc
            | Un::Sec
            | Un::Cot
            | Un::Sinh
            | Un::Cosh
            | Un::Tanh
            | Un::Csch
            | Un::Sech
            | Un::Coth
            | Un::Asin
            | Un::AsinD
            | Un::Acos
            | Un::AcosD
            | Un::Atan
            | Un::Exp
            | Un::Ln
            | Un::Sqrt
            | Un::Cbrt
            | Un::Conjugate,
            Ty::Vec | Ty::Complex,
        ) => Ok(complex(true)),
        (_, Ty::Vec | Ty::Complex) => Err("this function needs a number".into()),
        (Un::Abs | Un::Floor | Un::Ceil | Un::Round, Ty::Num(d)) => Ok(Ty::Num(d)),
        // `MyDouble.asin(true)`: `makeAngle`
        (Un::AsinD | Un::AcosD | Un::AtanD, Ty::Num(_)) => Ok(Ty::Num(1)),
        (_, Ty::Num(_) | Ty::Bool) => Ok(Ty::Num(0)),
        (_, Ty::List(_)) => Err("a list of lists cannot be used here".into()),
        (_, Ty::Object) => Err("geometric list elements cannot be used as operands".into()),
        (_, Ty::Function | Ty::Text) => Err("this operand needs a number".into()),
    }
}

/// `Operation.IS_ELEMENT_OF`, `IS_SUBSET_OF`, `IS_SUBSET_OF_STRICT` and
/// `SET_DIFFERENCE`: an `IllegalListOperation` unless the lists are where
/// they belong. The result is a boolean, or the first list for `\`.
fn set_type(op: Bin, a: Ty, b: Ty) -> Result<Ty, String> {
    let left_list = matches!(a, Ty::List(_));
    let right_list = matches!(b, Ty::List(_));
    let lists = match op {
        Bin::Element => right_list,
        _ => left_list && right_list,
    };
    if !lists {
        return Err(match op {
            Bin::Element => "`∈` needs a list on its right",
            Bin::Subset => "`⊆` needs two lists",
            Bin::SubsetStrict => "`⊂` needs two lists",
            _ => "`\\` needs two lists",
        }
        .into());
    }
    Ok(match op {
        Bin::Element | Bin::Subset | Bin::SubsetStrict => Ty::Bool,
        // the elements are those of the first list
        _ => Ty::List(match a {
            Ty::List(e) => e,
            _ => Elem::Any,
        }),
    })
}

/// `Operation.PARALLEL` and `PERPENDICULAR`: an `IllegalComparison` unless
/// both operands are lines, segments or rays (`GeoLine`), or lists whose
/// elements all are (`MyList.apply` works element by element). The result
/// is a boolean, or a list of numbers: the reference stores each boolean
/// of a list as a `GeoNumeric`.
fn line_test_type(
    c: &Construction,
    nodes: &[Node],
    op: Bin,
    a: u32,
    b: u32,
    ta: Ty,
    tb: Ty,
) -> Result<Ty, String> {
    let need = || match op {
        Bin::Parallel => "`∥` needs two lines",
        _ => "`⟂` needs two lines",
    };
    let mut list = false;
    for (i, t) in [(a, ta), (b, tb)] {
        match t {
            Ty::Object => {
                if !is_line(c, nodes, i) {
                    return Err(need().into());
                }
            }
            Ty::List(e) if e != Elem::Empty => {
                if line_list(c, nodes, i) != Some(true) {
                    return Err(need().into());
                }
                list = true;
            }
            Ty::List(_) => list = true,
            _ => return Err(need().into()),
        }
    }
    Ok(if list { Ty::List(Elem::Num) } else { Ty::Bool })
}

/// Whether the node is a line, a segment or a ray: an object, a
/// spreadsheet cell of that kind, an inline command, or an `If` whose
/// branches all are.
pub(super) fn is_line(c: &Construction, nodes: &[Node], i: u32) -> bool {
    match nodes[i as usize] {
        Node::Obj(id) => predicate::is_line_kind(c.kind(id)),
        Node::CellLookup(_, _, kind) => predicate::is_line_kind(kind),
        Node::Cmd(def, _) => predicate::is_line_kind(def.kind()),
        Node::If(_, _, then, rest) => {
            is_line(c, nodes, then) && (rest == NONE || is_line(c, nodes, rest))
        }
        _ => false,
    }
}

/// Whether every element of the list at `i` is a line: a list literal, or
/// a list object whose elements are all of a line kind. `None` when the
/// elements are not known from the tree, as for a list made by a command.
fn line_list(c: &Construction, nodes: &[Node], i: u32) -> Option<bool> {
    match nodes[i as usize] {
        Node::List(first, len) => {
            let mut all = true;
            for item in first..first.saturating_add(len) {
                let line = match nodes[item as usize] {
                    Node::ItemObject(id) => Some(predicate::is_line_kind(c.kind(id))),
                    Node::Item(x) => match nodes[x as usize] {
                        Node::Obj(id) => Some(predicate::is_line_kind(c.kind(id))),
                        Node::Cmd(def, _) => Some(predicate::is_line_kind(def.kind())),
                        _ => None,
                    },
                    _ => return Some(false),
                };
                match line {
                    Some(false) => return Some(false),
                    other => all &= other.unwrap_or(false),
                }
            }
            Some(all)
        }
        Node::Obj(id) if c.kind(id) == Kind::List => {
            let elements = c.elements(id)?;
            (0..elements.len()).try_fold(true, |all, k| match elements.get(k) {
                Some(Element::Value(kind, _)) => Some(all && predicate::is_line_kind(kind)),
                _ => None,
            })
        }
        _ => None,
    }
}

/// `Operation.VECTORPRODUCT` (`handleVectorProduct`): an
/// `IllegalMultiplication` unless both operands are points or vectors, or
/// the right one is a list of them (`MyList.apply` works element by
/// element; a list on the left is refused as the reference refuses it
/// next to a vector). Two lists of numbers, or of points and vectors, make
/// the cross product of two triples (`MyList.vectorProduct`). The result is a number, or a list of
/// numbers.
fn vector_product_type(a: Ty, b: Ty) -> Result<Ty, String> {
    match (a, b) {
        (Ty::List(Elem::Num), Ty::List(Elem::Num)) | (Ty::List(Elem::Vec), Ty::List(Elem::Vec)) => {
            return Ok(Ty::List(Elem::Num))
        }
        _ => {}
    }
    // any two values with coordinates (`handleVectorProduct`)
    let vectors = |t: Ty| match t {
        Ty::Vec | Ty::Complex => Some(false),
        Ty::List(Elem::Vec | Elem::Complex | Elem::Empty) => Some(true),
        _ => None,
    };
    match (vectors(a), vectors(b)) {
        (Some(false), Some(list)) => Ok(if list {
            Ty::List(Elem::Num)
        } else {
            Ty::Num(0)
        }),
        _ => Err("`⊗` needs two vectors".into()),
    }
}

/// `MyDouble.add`, `mult`, `div`, `pow` for the angle dimension; vectors
/// add, scale and multiply to the scalar product.
fn binary_type(op: Bin, a: Ty, b: Ty) -> Result<Ty, String> {
    if op.is_set_test() || op == Bin::SetDifference {
        return Err("a set operator needs a list".into());
    }
    if op.is_line_test() || op == Bin::VectorProduct {
        return Err("a line operator needs lines or vectors".into());
    }
    if a == Ty::Text || b == Ty::Text {
        return match op {
            // `handleMult` joins text, including multiplication by juxtaposition.
            Bin::Add | Bin::Mul => Ok(Ty::Text),
            Bin::Pow if a == Ty::Text && matches!(b, Ty::Num(_)) => Ok(Ty::Text),
            Bin::Equal | Bin::NotEqual => Ok(Ty::Bool),
            _ => Err("text operands require concatenation".into()),
        };
    }
    if matches!(a, Ty::Object | Ty::Function) || matches!(b, Ty::Object | Ty::Function) {
        return Err("geometric objects cannot be used as arithmetic operands".into());
    }
    let list = |t: Ty| match t {
        Ty::List(e) => ty_of(e).map(Some),
        _ => Ok(None),
    };
    // `handleMinus`: a list minus a point, a vector or a complex number, or
    // the other way round, reads the list as one vector (`GeoVec2D.sub`),
    // whatever its elements are
    let is_list = |t: Ty| matches!(t, Ty::List(_));
    let coordinates = |t: Ty| matches!(t, Ty::Vec | Ty::Complex);
    if op == Bin::Sub && is_list(a) != is_list(b) && (coordinates(a) || coordinates(b)) {
        return Ok(Ty::Vec);
    }
    // `handleMult`, `handleDivide` and `handlePower`: a list multiplied by,
    // divided by or raised to a point, a vector or a complex number is
    // illegal (the other way round the operation applies to every element)
    if is_list(a) && coordinates(b) && matches!(op, Bin::Mul | Bin::Div | Bin::Pow | Bin::RootPow) {
        return Err(match op {
            Bin::Mul => "illegal multiplication",
            Bin::Div => "illegal division",
            _ => "illegal exponent",
        }
        .into());
    }
    match (list(a)?, list(b)?) {
        (None, None) => scalar_binary_type(op, a, b),
        // `ExpressionNode.isEqual`: two lists by their elements
        // (`MyList.isEqual`), a list and another value are not equal
        _ if matches!(op, Bin::Equal | Bin::NotEqual) => Ok(Ty::Bool),
        // `MyList.apply`: element by element, or every element with the
        // other operand
        _ if matches!(a, Ty::List(Elem::List)) || matches!(b, Ty::List(Elem::List)) => {
            Ok(Ty::List(Elem::List))
        }
        (la, lb) => {
            let t = scalar_binary_type(op, la.unwrap_or(a), lb.unwrap_or(b))?;
            Ok(Ty::List(elem_of(t)))
        }
    }
}

/// `MyDouble.add`, `mult`, `div`, `pow` for the angle dimension; vectors
/// add, scale and multiply to the scalar product. The complex arithmetic
/// (`handlePlus`, `handleMinus`, `handleMult`, `handleDivide` and
/// `handlePower` of a `GeoVec2D` in the style `COORD_COMPLEX`, or of two
/// vectors for a quotient or a power): a complex operand makes the result
/// complex, except the scalar product of two vectors that are not complex
/// and the inner product `v^2`.
pub(super) fn scalar_binary_type(op: Bin, a: Ty, b: Ty) -> Result<Ty, String> {
    use Ty::{Num, Vec};
    if matches!(a, Ty::List(_)) || matches!(b, Ty::List(_)) {
        return Err("arithmetic on lists of lists is not supported".into());
    }
    if op.is_logic() {
        // `Operation.AND` and the others: `IllegalBoolean` unless both are
        return match (a, b) {
            (Ty::Bool, Ty::Bool) => Ok(Ty::Bool),
            _ => Err("a logical operator needs two booleans".into()),
        };
    }
    if op.is_comparison() {
        // `==` and `!=` compare anything (a number and a point are not
        // equal); `<` and the others only numbers (`illegalComparison`)
        let ordered = !matches!(op, Bin::Equal | Bin::NotEqual);
        return if ordered && (a == Vec || a == Ty::Complex || b == Vec || b == Ty::Complex) {
            Err("only numbers can be ordered".into())
        } else {
            Ok(Ty::Bool)
        };
    }
    let complex = || Err("complex numbers are not supported".to_string());
    let coordinates = |t: Ty| matches!(t, Vec | Ty::Complex);
    let either_complex = a == Ty::Complex || b == Ty::Complex;
    match (op, numeric(a), numeric(b)) {
        (Bin::Add | Bin::Sub, Num(x), Num(y)) => Ok(Num(if x == y { x } else { 0 })),
        (Bin::Add | Bin::Sub, _, _) if either_complex => Ok(Ty::Complex),
        (Bin::Add | Bin::Sub, _, _) => Ok(Vec),
        (Bin::Mul, Num(x), Num(y)) => Ok(Num(x.saturating_add(y))),
        (Bin::Mul, _, _) if either_complex => Ok(Ty::Complex),
        (Bin::Mul, Vec, Vec) => Ok(Num(0)),
        (Bin::Mul, _, _) => Ok(Vec),
        (Bin::Div, Num(x), Num(y)) => Ok(Num(x.saturating_sub(y))),
        (Bin::Div, _, _) if either_complex => Ok(Ty::Complex),
        (Bin::Div, Vec, Num(_)) => Ok(Vec),
        // `handleDivide`: the quotient of two vectors is complex whatever
        // their style, and so is a number divided by a vector
        (Bin::Div, _, _) if coordinates(a) && coordinates(b) => Ok(Ty::Complex),
        (Bin::Div, Num(_), Vec) => Ok(Ty::Complex),
        (Bin::Pow | Bin::RootPow, Num(x), Num(y)) => Ok(Num(if y > 0 { 0 } else { x })),
        (Bin::Pow | Bin::RootPow, _, _) if either_complex => Ok(Ty::Complex),
        // `v^2` is the inner product of `v` with itself; `nroot(v, n)` is
        // the complex power (`Operation.NROOT`)
        (Bin::Pow, Vec, Num(_)) => Ok(Num(0)),
        (Bin::RootPow, Vec, Num(_)) => Ok(Ty::Complex),
        // `handlePower`: the power of two vectors, or of a number and one,
        // is complex whatever their style
        (Bin::Pow | Bin::RootPow, _, _) if coordinates(a) && coordinates(b) => Ok(Ty::Complex),
        (Bin::Pow | Bin::RootPow, Num(_), Vec) => Ok(Ty::Complex),
        // `ROUND2` of a vector keeps its style
        (Bin::Round2, ty @ (Vec | Ty::Complex), Num(_)) => Ok(ty),
        (Bin::Round2, Num(x), Num(_)) => Ok(Num(x)),
        (
            Bin::Atan2
            | Bin::LogB
            | Bin::FoldCount
            | Bin::Ncr
            | Bin::Npr
            | Bin::Polygamma
            | Bin::GammaIncomplete
            | Bin::LambertW
            | Bin::GammaRegularized
            | Bin::Beta,
            Num(_),
            Num(_),
        ) => Ok(Num(0)),
        // `MyDouble.atan2(y, true)`: `makeAngle`
        (Bin::Atan2D, Num(_), Num(_)) => Ok(Num(1)),
        (op, Num(_), Num(_)) if op.is_command() => Ok(Num(0)),
        (op, _, _) if op.is_command() => Err("the command takes two numbers".into()),
        _ => complex(),
    }
}

/// Widen through the alternatives of one call until the first incompatible
/// assignment. A nested `If` expression is a single alternative.
fn conditional_type(nodes: &[Node], types: &[Ty], first: usize, mut next: usize) -> Ty {
    let mut result = types[first];
    loop {
        let (branch, tail) = match nodes[next] {
            Node::If(IfMode::AlgoNext, _, branch, rest) => (branch as usize, rest),
            _ => (next, NONE),
        };
        result = match (result, types[branch]) {
            (Ty::Bool | Ty::Num(1), t @ Ty::Num(n)) if n != 1 => t,
            (Ty::Bool | Ty::Num(_), Ty::Vec) => Ty::Vec,
            // a complex branch makes a point; the style follows the branch
            // taken (`GeoPoint.set` copies it)
            (Ty::Bool | Ty::Num(_) | Ty::Vec, Ty::Complex)
            | (Ty::Complex, Ty::Bool | Ty::Num(_) | Ty::Vec) => Ty::Complex,
            (Ty::List(a), Ty::List(b)) => Ty::List(join_elem(a, b)),
            (a, b) if a == b => a,
            (Ty::Num(a), Ty::Num(b)) if a != 1 && b != 1 => Ty::Num(b),
            _ => break,
        };
        if tail == NONE {
            break;
        }
        next = tail as usize;
    }
    result
}

/// Combine the numeric branches of a conditional function.
fn join(a: Ty, b: Ty) -> Result<Ty, String> {
    match (a, b) {
        (Ty::Num(x), Ty::Num(_)) => Ok(Ty::Num(x)),
        (Ty::Vec | Ty::Num(_), Ty::Vec) | (Ty::Vec, Ty::Num(_)) => Ok(Ty::Vec),
        (Ty::Bool, Ty::Bool) => Ok(Ty::Bool),
        (Ty::List(x), Ty::List(y)) => Ok(Ty::List(join_elem(x, y))),
        _ => Err("the branches of `If` do not fit together".into()),
    }
}

/// A boolean where a number is expected is the number 1 or 0.
fn numeric(t: Ty) -> Ty {
    match t {
        Ty::Bool => Ty::Num(0),
        t => t,
    }
}

#[cfg(test)]
mod number_valued_object_tests {
    #[test]
    fn comparisons_of_number_valued_objects_use_their_magnitudes() {
        let c = crate::script::load(
            "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\nD = (4, 3)\n\
            p = Polygon(A, C, B)\nq = Polygon(A, B, D)\nr = PolyLine(A, B, C)\n\
            u = p == q\nv = p != q\nw = p == 6\nrb = r == 6\npb = p == r\n\
            f = Line(A, B)\ne = f != 6",
        )
        .unwrap();
        for (label, expected) in [
            ("u", true),
            ("v", false),
            ("w", true),
            ("rb", false),
            ("pb", false),
            ("e", true),
        ] {
            assert_eq!(
                c.value(c.id(label).unwrap()),
                crate::Value::Bool(expected),
                "{label}"
            );
        }
    }
}
