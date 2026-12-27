// Based on AlgoSequence.java and AlgoFoldFunctions.java from GeoGebra, commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! A product of functions over a fixed sequence is a function expression.
//! Bind only the sequence variable. The resulting tree keeps the construction
//! references live and exposes the factors to polynomial and text commands.

use super::{math, parse, reparse, Bin, Elem, ListOp, Lit, Node, Parsed, NONE};
use crate::tol::MIN_PRECISION;
use crate::{Construction, Kind};

/// Same expansion ceiling as the function trees used in equations.
const MAX_NODES: usize = 4096;

/// Do not retry an invalid fixed sequence as a product of an
/// anonymous list. A live bound may come back into range on an edit.
pub(super) fn invalid_operand(c: &Construction, id: crate::Id) -> bool {
    if !c.label(id).starts_with('\0') {
        return false;
    }
    let crate::Def::Expr(d) = c.def(id) else {
        return false;
    };
    let e = super::entry(c, d);
    let Node::Seq(_, from, to, step, _) = e.nodes[e.root as usize] else {
        return false;
    };
    let literal = |i: u32| i == NONE || matches!(e.nodes[i as usize], Node::Num(_));
    (step != NONE && matches!(e.nodes[step as usize], Node::Num(0.0)))
        || ([from, to, step].into_iter().all(literal) && !c.value(id).is_defined())
}

pub(super) fn expand(c: &Construction, source: &Parsed) -> Option<Parsed> {
    if source.depth > parse::MAX_NESTING
        || !source
            .nodes
            .iter()
            .any(|node| matches!(node, Node::ListOp(ListOp::Product, _, NONE)))
    {
        return None;
    }
    let mut tree = Expansion {
        source,
        nodes: Vec::new(),
        lits: Vec::new(),
    };
    let root = tree.copy(source.root, None)?;
    // Recheck the expanded depth, evaluation cost and object dependencies.
    reparse(c, Kind::Function, &tree.nodes, &tree.lits, root)
}

struct Expansion<'a> {
    source: &'a Parsed,
    nodes: Vec<Node>,
    lits: Vec<Lit>,
}

impl Expansion<'_> {
    fn push(&mut self, node: Node, lit: Lit) -> Option<u32> {
        let index = self.nodes.len();
        if index >= MAX_NODES {
            return None;
        }
        self.nodes.push(node);
        self.lits.push(lit);
        Some(index as u32)
    }

    fn copy(&mut self, i: u32, local: Option<f64>) -> Option<u32> {
        let node = match self.source.nodes[i as usize] {
            Node::ListOp(ListOp::Product, list, NONE) if local.is_none() => {
                return self.product(list)
            }
            Node::Local(0, Elem::Num) => return self.push(Node::Num(local?), Lit::Plain),
            Node::Bin(op, a, b) => Node::Bin(op, self.copy(a, local)?, self.copy(b, local)?),
            Node::Un(op, a) => Node::Un(op, self.copy(a, local)?),
            Node::Apply(id, a) => Node::Apply(id, self.copy(a, local)?),
            node @ (Node::Var
            | Node::Num(_)
            | Node::MinusOne
            | Node::Obj(_)
            | Node::Degree
            | Node::AngleLiteral(_)) => node,
            _ => return None,
        };
        self.push(node, self.source.lits[i as usize].clone())
    }

    fn product(&mut self, list: u32) -> Option<u32> {
        let Node::Seq(body, from, to, step, 0) = self.source.nodes[list as usize] else {
            return None;
        };
        // Changing bounds would require rebuilding the function on edits.
        let literal = |i: u32| match self.source.nodes[i as usize] {
            Node::Num(x) if x.is_finite() => Some(x),
            _ => None,
        };
        let (mut value, end) = (literal(from)?, literal(to)?);
        let step = if step == NONE { 1.0 } else { literal(step)? };
        if step == 0.0
            || (end - value) * step <= -MIN_PRECISION
            || ((end - value) / step).is_infinite()
        {
            return None;
        }
        // A left fold grows by one level per additional factor. Never
        // allocate a list proportional to an unchecked range length.
        let mut result = None;
        let mut count = 0;
        while (step > 0.0 && value <= end + MIN_PRECISION)
            || (step < 0.0 && value >= end - MIN_PRECISION)
        {
            count += 1;
            if count > parse::MAX_DEPTH {
                return None;
            }
            let factor = self.copy(body, Some(value))?;
            result = Some(match result {
                None => factor,
                Some(prev) => self.push(Node::Bin(Bin::Mul, prev, factor), Lit::Plain)?,
            });
            value += step;
            if math::is_integer(value) {
                value = math::java_round(value) as f64;
            }
        }
        result
    }
}
