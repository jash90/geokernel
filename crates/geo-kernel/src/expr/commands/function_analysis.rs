// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIteration.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIterationList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRootList.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

mod svd;
pub use svd::decompose as singular_value_decomposition;

use crate::expr::{
    eval::{function_entry, number_of, slot_val, Ctx, Env, Local, Val, MAX_ELEMENTS},
    lex::Tok,
    parse::{list_form, Parser},
    types::{elem_of, ty_of},
    Bin, Elem, Entry, IterationMode, ListOp, Node, Slot, Ty, NONE,
};
use crate::{Kind, Value};

pub(super) const NAMES: &[&str] = &[
    "RootList",
    "Iteration",
    "IterationList",
    "NInvert",
    "nroot",
    "NRoot",
    "Asymptote",
    "Normalize",
    "SVD",
    "IsVertexForm",
];

pub(super) fn parse(p: &mut Parser<'_>, name: &str) -> Result<Option<u32>, String> {
    let node = match name {
        "IsVertexForm" => {
            let uses_var = p.uses_var;
            let result = p.function_command(|_, args, _| match args {
                [a] => Ok(Some(Node::VertexForm(*a))),
                _ => Err("IsVertexForm needs a function".into()),
            });
            p.uses_var = uses_var;
            return result;
        }
        "SVD" => {
            return p
                .list_command(|_, args, lists| list_form(name, ListOp::Svd, false, args, lists));
        }
        "Normalize" => {
            return p.list_command(|p, args, lists| {
                if !args.is_empty() && args.iter().all(|&a| point_argument(p, a)) {
                    let list = p.wrap_list(args);
                    return Ok(Some(Node::ListOp(ListOp::Normalize, list, NONE)));
                }
                list_form(name, ListOp::Normalize, false, args, lists)
            });
        }
        // the two spellings of `Operation.NROOT`
        "nroot" | "NRoot" => {
            let args = p.arguments()?;
            let [number, degree] = args[..] else {
                return Err(format!("`{name}` takes two arguments"));
            };
            let one = p.push(Node::Num(1.0));
            let exponent = p.push(Node::Bin(crate::expr::Bin::Div, one, degree));
            Node::Bin(crate::expr::Bin::RootPow, number, exponent)
        }
        "Asymptote" => {
            let uses_var = p.uses_var;
            let result = p.function_command(|p, args, _| match args {
                [a] if matches!(p.node(*a), Node::Apply(_, x) if matches!(p.node(x), Node::Var)) => {
                    Ok(Some(Node::FunctionAsymptotes(*a)))
                }
                _ => Ok(None),
            });
            p.uses_var = uses_var;
            return result;
        }
        "NInvert" => {
            return p.function_command(|p, args, _| match args {
                [a] if p.uses_function_variable(*a) => Ok(Some(Node::Inverse(*a))),
                _ => Err("NInvert needs a function".into()),
            });
        }
        "RootList" => {
            let args = p.arguments()?;
            let list = if let [a] = args.as_slice() {
                if matches!(p.checked_type(*a)?, Ty::List(_)) {
                    *a
                } else {
                    let first = p.push(Node::Item(*a));
                    p.push(Node::List(first, 1))
                }
            } else {
                let first = p.nodes.len() as u32;
                for a in &args {
                    p.push(Node::Item(*a));
                }
                p.push(Node::List(first, args.len() as u32))
            };
            Node::RootList(list)
        }
        "Iteration" | "IterationList" => {
            return parse_iteration(p, name == "IterationList").map(Some);
        }
        _ => return Ok(None),
    };
    Ok(Some(p.push(node)))
}

impl<const M: bool> Ctx<'_, M> {
    pub(in crate::expr) fn vertex_form(&self, root: u32) -> Val {
        match self.node(root) {
            Node::Obj(id) if matches!(self.c.kind(id), Kind::Conic | Kind::Circle) => {
                let vertex_form = self.c.conic(id).is_some_and(|conic| {
                    let [xx, yy, _, xy, x, y] = conic.matrix;
                    let zero = crate::tol::STANDARD_PRECISION;
                    conic.defined
                        && yy.abs() < zero
                        && xy.abs() < zero
                        && y.abs() >= zero
                        && xx != 0.0
                        && x == 0.0
                });
                Val::B(vertex_form, true)
            }
            Node::Apply(f, x) if matches!(self.node(x), Node::Var) => {
                let source = function_entry(self.c, f).or_else(|| {
                    self.c
                        .calculus_record(f)
                        .filter(|_| self.c.value(f) == Value::Function)?
                        .tree
                        .as_ref()
                });
                source.map_or(Val::B(false, true), |entry| {
                    self.vertex_expression(entry, entry.root)
                })
            }
            _ => self.vertex_expression(self.e, root),
        }
    }

    fn vertex_expression(&self, entry: &Entry, root: u32) -> Val {
        if self.stop(4 * (u64::from(root) + 1)) {
            return Val::B(false, false);
        }
        // Children precede their parents, so a subtree shared by several
        // branches is classified once.
        let mut constants = Vec::with_capacity(root as usize + 1);
        for node in &entry.nodes[..=root as usize] {
            let constant = match *node {
                Node::Num(_)
                | Node::MinusOne
                | Node::Degree
                | Node::AngleLiteral(_)
                | Node::Bool(_) => true,
                Node::Bin(op, a, b) if !op.is_command() => {
                    constants[a as usize] && constants[b as usize]
                }
                Node::Un(_, a) => constants[a as usize],
                _ => false,
            };
            constants.push(constant);
        }
        let node = |i: u32| entry.nodes[i as usize];
        let strip = |mut i, ops: &[Bin]| {
            for _ in 0..=root {
                let Node::Bin(op, a, b) = node(i) else {
                    break;
                };
                if !ops.contains(&op) {
                    break;
                }
                i = match (constants[a as usize], constants[b as usize]) {
                    (true, _) => b,
                    (_, true) => a,
                    _ => break,
                };
            }
            i
        };
        let add = [Bin::Add, Bin::Sub];
        let term = strip(strip(root, &add), &[Bin::Mul]);
        let result = match node(term) {
            Node::Bin(Bin::Pow | Bin::RootPow, base, exponent) => {
                matches!(node(exponent), Node::Num(2.0))
                    && matches!(node(strip(base, &add)), Node::Var)
            }
            _ => false,
        };
        Val::B(result, true)
    }
}

fn point_argument(p: &Parser<'_>, node: u32) -> bool {
    match p.node(node) {
        Node::Obj(id) => p.c.kind(id) == Kind::Point,
        Node::Vector(_) => false,
        _ => p.is_point_or_vector(node),
    }
}

pub(super) fn normalize<const M: bool>(ctx: &Ctx<'_, M>, l: u32) -> Option<(u32, u32)> {
    let lists = ctx.lists?;
    let (start, len) = ctx.list(l)?;
    if len == 0 || !lists.charge(2 * u64::from(len)) {
        return None;
    }
    let read = |i| lists.read(ctx.c, start + i);
    let points = match (read(0).kind, read(len - 1).kind) {
        (Kind::Point, Kind::Point) => true,
        (first, last) if first.is_number() && last.is_number() => false,
        (first, last) if first.is_number() && last != Kind::Point => return Some((lists.len(), 0)),
        _ => return None,
    };
    let coordinate = |slot: Slot| {
        if points {
            match slot_val(&slot) {
                Val::V(x, y) => [x, y],
                _ => [f64::NAN; 2],
            }
        } else {
            [
                slot.numeric_cell()
                    .or_else(|| number_of(slot))
                    .unwrap_or(f64::NAN),
                0.0,
            ]
        }
    };
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for i in 0..len {
        let slot = read(i);
        if points && slot.kind != Kind::Point {
            return None;
        }
        for (axis, value) in coordinate(slot).into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    let scale = std::array::from_fn::<_, 2, _>(|i| {
        if max[i] == min[i] {
            max[i]
        } else {
            max[i] - min[i]
        }
    });
    let out = lists.reserve(len)?;
    for i in 0..len {
        let xy = coordinate(read(i));
        let scaled = |axis: usize| {
            if scale[axis] == 0.0 {
                0.0
            } else {
                (xy[axis] - min[axis]) / scale[axis]
            }
        };
        let slot = if points {
            Slot::coords(Kind::Point, scaled(0), scaled(1))
        } else {
            Slot::number(scaled(0))
        };
        lists.set(out + i, slot);
    }
    Some((out, len))
}

/// `SVD(list)` (`AlgoSVD`). An input that is undefined or not a matrix
/// (`GeoList.isMatrix`: rows of one nonzero length whose elements are not
/// lists) makes the result undefined for good (see [`super::super::Stuck`]).
pub(super) fn svd<const M: bool>(ctx: &Ctx<'_, M>, l: u32) -> Option<(u32, u32)> {
    let lists = ctx.lists?;
    if ctx.e.stuck.contains(l) {
        return None;
    }
    let stick = || {
        // running out of work is not an answer of the reference
        if !lists.over() {
            ctx.e.stuck.insert(l);
        }
        None
    };
    let Some((start, rows)) = ctx.list(l) else {
        return stick();
    };
    if rows == 0 {
        return stick();
    }
    let Some((_, cols)) = lists.read(ctx.c, start).run() else {
        return stick();
    };
    if cols == 0 {
        return stick();
    }
    if ctx.constant_undefined_matrix(l, start, rows) {
        return stick();
    }
    for i in 0..rows {
        match lists.read(ctx.c, start + i).run() {
            Some((input, length)) if length == cols => {
                if (0..cols).any(|j| lists.read(ctx.c, input + j).kind == Kind::List) {
                    return stick();
                }
            }
            _ => return stick(),
        }
    }
    if !lists.charge(u64::from(rows) * u64::from(cols)) {
        return None;
    }
    // A matrix with fewer rows than columns is decomposed transposed.
    let wide = rows < cols;
    let [height, width] = if wide { [cols, rows] } else { [rows, cols] }.map(|n| n as usize);
    let mut matrix = vec![vec![0.0; width]; height];
    for i in 0..rows {
        let (input, _) = lists.read(ctx.c, start + i).run()?;
        for j in 0..cols {
            // `NaN` and infinite entries are decomposed as they are
            let x = number_of(lists.read(ctx.c, input + j))?;
            let (r, c) = if wide { (j, i) } else { (i, j) };
            matrix[r as usize][c as usize] = x;
        }
    }
    let (mut left, singular, mut right) = svd::decompose(matrix, |work| lists.charge(work))?;
    if wide {
        std::mem::swap(&mut left, &mut right);
    }
    let rank = singular.len();
    let mut diag = vec![vec![0.0; rank]; rank];
    for (i, sigma) in singular.into_iter().enumerate() {
        diag[i][i] = sigma;
    }
    let out = lists.reserve(3)?;
    for (i, matrix) in [left, diag, right].into_iter().enumerate() {
        let run = lists.reserve(matrix.len() as u32)?;
        for (r, row) in matrix.iter().enumerate() {
            let cells = lists.reserve(rank as u32)?;
            for (col, &x) in row.iter().enumerate() {
                lists.set(cells + col as u32, Slot::number(x));
            }
            lists.set(run + r as u32, Slot::list(cells, rank as u32));
        }
        lists.set(out + i as u32, Slot::list(run, matrix.len() as u32));
    }
    Some((out, 3))
}

fn parse_iteration(p: &mut Parser<'_>, collect: bool) -> Result<u32, String> {
    p.expect(&Tok::LParen, "(")?;
    let start = p.pos;
    let mut depth = 0;
    let mut commas = Vec::new();
    for (index, token) in p.toks.iter().enumerate().skip(start) {
        match token.tok {
            Tok::LParen | Tok::LBrace => depth += 1,
            Tok::RParen if depth == 0 => break,
            Tok::RParen | Tok::RBrace => depth -= 1,
            Tok::Comma if depth == 0 => commas.push(index),
            _ => {}
        }
    }
    let [first, rest @ .., _] = commas.as_slice() else {
        return Err("Iteration needs a function, initial values and count".into());
    };
    let first = *first;
    let initial_start = rest.last().copied().unwrap_or(first) + 1;
    p.pos = initial_start;
    let initial_node_start = p.nodes.len();
    let initial = p.expression()?;
    p.expect(&Tok::Comma, ",")?;
    let count = p.expression()?;
    p.expect(&Tok::RParen, ")")?;
    let end = p.pos;
    let initial_type = p.checked_type(initial)?;
    let kind = if !collect
        && !rest.is_empty()
        && matches!(initial_type, Ty::List(Elem::Object | Elem::Function))
    {
        p.first_list_kind(initial_node_start, initial)?
            .filter(|&kind| super::super::list::is_element_object(kind))
    } else {
        None
    };
    let previous_var = p.uses_var;
    let previous_equation = p.equation;
    let local_start = p.locals.len();
    if rest.len() > super::super::parse::MAX_DEPTH as usize {
        return Err("too many iteration variables".into());
    }
    let mode = if !rest.is_empty() {
        let Ty::List(elem) = initial_type else {
            return Err("local iteration needs a list of initial values".into());
        };
        let mut last = first;
        for &separator in rest {
            let local = match &p.toks[last + 1].tok {
                Tok::Name { text, .. } if separator == last + 2 => text,
                _ => return Err("expected an iteration variable".into()),
            };
            if p.locals[local_start..]
                .iter()
                .any(|(name, _)| name == local)
            {
                return Err("duplicate iteration variable".into());
            }
            p.locals.push((local.to_string(), elem));
            last = separator;
        }
        IterationMode::Local {
            first: local_start as u32,
            count: rest.len() as u32,
        }
    } else if matches!(initial_type, Ty::List(_)) {
        p.equation = true;
        IterationMode::Indexed
    } else {
        IterationMode::Unary
    };
    p.pos = start;
    let formula = if rest.is_empty() {
        p.iteration_argument(matches!(mode, IterationMode::Indexed))
    } else {
        p.argument(false)
    };
    let variables = p.locals.split_off(local_start);
    let variables: Vec<_> = variables.into_iter().map(|(name, _)| name).collect();
    p.uses_var = previous_var;
    p.equation = previous_equation;
    if p.pos != first {
        return Err("invalid iteration formula".into());
    }
    p.pos = end;
    let iteration = p.push(Node::Iteration {
        mode,
        collect,
        formula: formula?,
        initial,
        count,
        kind,
    });
    p.name_variables(iteration, &variables);
    Ok(iteration)
}

pub(in crate::expr) fn iteration_type(
    mode: IterationMode,
    collect: bool,
    formula: Ty,
    initial: Ty,
    count: Ty,
) -> Result<Ty, String> {
    let ty = match (mode, formula, initial) {
        (IterationMode::Unary, Ty::Num(_), Ty::Num(_))
        | (IterationMode::Indexed, Ty::Num(_), Ty::List(Elem::Num | Elem::Empty)) => Ty::Num(0),
        (
            IterationMode::Local { .. },
            formula @ (Ty::Num(_) | Ty::Vec | Ty::Bool),
            Ty::List(elem),
        ) if elem == elem_of(formula) || elem == Elem::Empty => ty_of(elem_of(formula))?,
        // lists and texts as local values (`AlgoIterationList` takes any class)
        (IterationMode::Local { .. }, Ty::List(inner), Ty::List(Elem::List | Elem::Empty)) => {
            Ty::List(inner)
        }
        (IterationMode::Local { .. }, Ty::Text, Ty::List(Elem::Text | Elem::Empty)) => Ty::Text,
        (IterationMode::Local { .. }, Ty::Object, Ty::List(Elem::Object)) => Ty::Object,
        (IterationMode::Local { .. }, Ty::Function, Ty::List(Elem::Function)) => Ty::Function,
        _ => return Err("invalid iteration formula or starting values".into()),
    };
    if !matches!(count, Ty::Num(_)) {
        return Err("iteration count must be a number".into());
    }
    Ok(if collect { Ty::List(elem_of(ty)) } else { ty })
}

impl<const M: bool> Ctx<'_, M> {
    pub(crate) fn function_asymptotes(&self, source: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let values = match self.node(source) {
            Node::Apply(f, _) => crate::algo::analysis::asymptotes(self.c, f)?,
            Node::Obj(curve) => {
                crate::algo::implicit::asymptotes(self.c, curve, &|n| lists.charge(n))?
            }
            _ => return None,
        };
        let len = values.len() as u32;
        let start = lists.reserve(len)?;
        for (i, line) in values.into_iter().enumerate() {
            lists.set(start + i as u32, Slot::line(line));
        }
        Some((start, len))
    }

    pub(crate) fn root_list(&self, node: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let (source, len) = self.list(node)?;
        if len == 0 || !lists.charge(u64::from(len) * 2) {
            return None;
        }
        let numeric = (0..len)
            .filter(|i| lists.read(self.c, source + i).kind == Kind::Number)
            .count() as u32;
        let target = lists.reserve(numeric)?;
        let mut offset = 0;
        for i in 0..len {
            let slot = lists.read(self.c, source + i);
            if slot.kind == Kind::Number {
                let x = match slot.value {
                    Value::Number(x) => x,
                    _ => f64::NAN,
                };
                lists.set(target + offset, Slot::coords(Kind::Point, x, 0.0));
                offset += 1;
            }
        }
        Some((target, numeric))
    }

    pub(crate) fn iteration_list(
        &self,
        mode: IterationMode,
        formula: u32,
        initial: u32,
        count: u32,
    ) -> Option<(u32, u32)> {
        let count = self
            .iteration_count(count)
            .filter(|&n| u64::from(n) < MAX_ELEMENTS)?;
        let lists = self.lists?;
        let start = lists.reserve(count.checked_add(1)?)?;
        self.iterate(mode, formula, initial, count, Some(start))?;
        Some((start, count + 1))
    }

    fn iteration_count(&self, node: u32) -> Option<u32> {
        let n = self.full_number(node);
        if !n.is_finite() {
            return None;
        }
        let n = crate::expr::math::java_round(n) as i32;
        u32::try_from(n).ok()
    }

    pub(crate) fn iteration_value(
        &self,
        mode: IterationMode,
        formula: u32,
        initial: u32,
        count: u32,
    ) -> Option<Val> {
        self.iterate(mode, formula, initial, self.iteration_count(count)?, None)
    }

    fn iterate(
        &self,
        mode: IterationMode,
        formula: u32,
        initial: u32,
        steps: u32,
        output: Option<u32>,
    ) -> Option<Val> {
        let lists = self.lists?;
        // the elements are copies of the seeds (`AlgoIterationList`), so
        // vector seeds make vectors
        let coords = match mode {
            IterationMode::Local { .. } => {
                self.list(initial)
                    .filter(|&(_, len)| len > 0)
                    .map_or(Kind::Point, |(start, _)| {
                        match lists.read(self.c, start).kind {
                            Kind::Vector => Kind::Vector,
                            _ => Kind::Point,
                        }
                    })
            }
            _ => Kind::Point,
        };
        let write = |i, val| {
            if let Some(start) = output {
                lists.set(
                    start + i,
                    match val {
                        Val::N(x) => Slot::number(x),
                        Val::V(x, y) => Slot::coords(coords, x, y),
                        Val::C(x, y) => Slot::complex(x, y),
                        Val::B(x, true) => Slot::boolean(x),
                        Val::B(_, false) => Slot::undefined(Kind::Boolean),
                    },
                );
            }
        };
        if let IterationMode::Local { first, count } = mode {
            if matches!(
                self.e.tys[formula as usize],
                Ty::List(_) | Ty::Text | Ty::Object | Ty::Function
            ) {
                return self
                    .iterate_slots(first, count, formula, initial, steps, output)
                    .map(|_| Val::N(f64::NAN));
            }
            let (start, len) = self.list(initial)?;
            if len < count || !lists.charge(u64::from(len.min(steps + 1))) {
                return None;
            }
            let seed = |i| slot_val(&lists.read(self.c, start + i));
            for i in 0..len.min(steps + 1) {
                write(i, seed(i));
            }
            if steps < len {
                return Some(seed(steps));
            }
            let mut history: Vec<_> = (len - count..len).map(seed).collect();
            let mut value = *history.last()?;
            for i in len..=steps {
                if !lists.charge(u64::from(count)) {
                    return None;
                }
                value = local_formula(self, formula, first, &history);
                history.rotate_left(1);
                *history.last_mut()? = value;
                write(i, value);
            }
            return Some(value);
        }
        let (mut value, offset) = if matches!(mode, IterationMode::Indexed) {
            let (start, 2) = self.list(initial)? else {
                return None;
            };
            let a = crate::expr::eval::number_of(lists.read(self.c, start))?;
            let b = crate::expr::eval::number_of(lists.read(self.c, start + 1))?;
            if output.is_some() {
                let offset = f64::from(crate::expr::math::java_round(a) as i32);
                if (offset - a).abs() >= crate::tol::STANDARD_PRECISION {
                    return None;
                }
                (b, offset)
            } else {
                (a, crate::expr::math::java_round(b) as f64)
            }
        } else {
            (self.full_number(initial), 0.0)
        };
        if !value.is_finite() || !offset.is_finite() {
            return None;
        }
        write(0, Val::N(value));
        for i in 0..steps {
            if !lists.charge(1) {
                return None;
            }
            let env = if matches!(mode, IterationMode::Indexed) {
                Env::Pair(offset + f64::from(i), value)
            } else {
                Env::Value(value)
            };
            value = Ctx { env: &env, ..*self }.fast(formula);
            write(i + 1, Val::N(value));
        }
        Some(Val::N(value))
    }
}

impl<const M: bool> Ctx<'_, M> {
    /// An iteration whose local values need a typed slot: each step binds
    /// the variables to the elements themselves, as a `Zip` does, and the
    /// formula gives the next element. The last element, or `None` when
    /// the iteration is undefined; with `output` every element is written
    /// from there.
    fn iterate_slots(
        &self,
        first: u32,
        count: u32,
        formula: u32,
        initial: u32,
        steps: u32,
        output: Option<u32>,
    ) -> Option<Slot> {
        let lists = self.lists?;
        let (start, len) = self.list(initial)?;
        if len < count || !lists.charge(u64::from(len.min(steps + 1))) {
            return None;
        }
        let write = |i: u32, slot: &Slot| {
            if let Some(out) = output {
                lists.set(out + i, slot.clone());
            }
        };
        for i in 0..len.min(steps + 1) {
            write(i, &lists.read(self.c, start + i));
        }
        if steps < len {
            return Some(lists.read(self.c, start + steps));
        }
        let mut history: Vec<Slot> = (len - count..len)
            .map(|i| lists.read(self.c, start + i))
            .collect();
        let mut value = history.last()?.clone();
        for i in len..=steps {
            if !lists.charge(u64::from(count)) {
                return None;
            }
            value = local_slots(self, formula, first, &history);
            if !lists.charge(value.copy_cost()) {
                return None;
            }
            history.rotate_left(1);
            *history.last_mut()? = value.clone();
            write(i, &value);
        }
        Some(value)
    }

    pub(crate) fn iteration_object(
        &self,
        mode: IterationMode,
        formula: u32,
        initial: u32,
        count: u32,
    ) -> Option<Slot> {
        let IterationMode::Local { first, count: vars } = mode else {
            return None;
        };
        let steps = self.iteration_count(count)?;
        self.iterate_slots(first, vars, formula, initial, steps, None)
    }

    /// The list of `Iteration` of list values (see [`Self::iterate_slots`]).
    pub(crate) fn iteration_last_list(
        &self,
        mode: IterationMode,
        formula: u32,
        initial: u32,
        count: u32,
    ) -> Option<(u32, u32)> {
        let IterationMode::Local { first, count: vars } = mode else {
            return None;
        };
        let steps = self.iteration_count(count)?;
        self.iterate_slots(first, vars, formula, initial, steps, None)?
            .run()
    }

    /// The text of `Iteration` of text values (see [`Self::iterate_slots`]).
    pub(crate) fn iteration_last_text(
        &self,
        mode: IterationMode,
        formula: u32,
        initial: u32,
        count: u32,
    ) -> Option<String> {
        let IterationMode::Local { first, count: vars } = mode else {
            return None;
        };
        let steps = self.iteration_count(count)?;
        self.iterate_slots(first, vars, formula, initial, steps, None)?
            .text_value()
            .map(str::to_owned)
    }
}

/// The formula with the local variables bound to `values`, as an element.
fn local_slots<const M: bool>(ctx: &Ctx<'_, M>, node: u32, depth: u32, values: &[Slot]) -> Slot {
    if let Some((slot, rest)) = values.split_first() {
        let local = Local {
            depth,
            value: slot_val(slot),
            run: slot.run(),
            vector: slot.kind == Kind::Vector,
            text: slot.text_value(),
            object: Some(slot),
            up: ctx.locals,
            position: 0,
        };
        local_slots(
            &Ctx {
                locals: Some(&local),
                ..*ctx
            },
            node,
            depth + 1,
            rest,
        )
    } else {
        ctx.element(node)
    }
}

fn local_formula<const M: bool>(ctx: &Ctx<'_, M>, node: u32, depth: u32, values: &[Val]) -> Val {
    if let Some((&value, rest)) = values.split_first() {
        let local = Local {
            depth,
            value,
            run: None,
            vector: false,
            text: None,
            object: None,
            up: ctx.locals,
            position: 0,
        };
        local_formula(
            &Ctx {
                locals: Some(&local),
                ..*ctx
            },
            node,
            depth + 1,
            rest,
        )
    } else {
        ctx.full(node).val
    }
}

#[cfg(test)]
mod tests {
    use crate::{script, Value};

    #[test]
    fn iteration_copies_a_polygon_into_a_live_output() {
        let mut c = script::load(concat!(
            "A = (0, 0)\nB = (2, 0)\nC = (0, 2)\nq = Polygon(A, B, C)\n",
            "r = Iteration(Dilate(p, 2, A), p, {q}, 2)",
        ))
        .unwrap();
        let r = c.id("r").unwrap();
        assert_eq!(c.value(r), Value::Polygon { area: 32.0 });
        c.move_point(c.id("B").unwrap(), 3.0, 1.0).unwrap();
        assert_eq!(c.value(r), Value::Polygon { area: 48.0 });
    }

    #[test]
    fn iterations_carry_lists_texts_and_circles() {
        let c = script::load(
            "L = Iteration(Append(a, 1), a, {{1}}, 2)\nT = IterationList(a + \"x\", a, {\"b\"}, 2)\nU = Iteration(b + a, a, b, {\"p\", \"q\"}, 3)\nk = Circle((1, 1), 1)\nC = Iteration(Dilate(a, 2, (1, 1)), a, {k}, 3)",
        )
        .unwrap();
        let value = |label| c.value(c.id(label).unwrap());
        assert_eq!(value("L"), Value::List { len: 3 });
        assert_eq!(value("T"), Value::List { len: 3 });
        assert_eq!(c.text(c.id("U").unwrap()), Some("qpq"));
        assert_eq!(
            value("C"),
            Value::Circle {
                cx: 1.0,
                cy: 1.0,
                r: 8.0
            }
        );
    }

    #[test]
    fn oversized_iteration_is_undefined_before_allocating_output() {
        let c = script::load("n = 1000000000\nr = Iteration(x+1,1,n)\nl = IterationList(x+1,1,n)")
            .unwrap();
        for label in ["r", "l"] {
            assert_eq!(c.value(c.id(label).unwrap()), Value::Undefined);
        }
    }
}
