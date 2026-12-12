// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNodeEvaluator.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `l(i, x)` of a list of functions: the function at `i` evaluated at `x`,
//! and `l(i, x, y)` of a list of functions of two variables
//! (`ExpressionNodeEvaluator.handleElementOf`).

use super::eval::Ctx;
use super::parse::Parser;
use super::{CallOp, Element, ListOp, Node};
use crate::kernel::Kind;

/// The call node of `l(i, x[, y])`, for a list object whose first element
/// is a function taking the arguments after the index; `None` for any
/// other list or count of indexes.
pub(super) fn parse(p: &mut Parser, list: u32, indexes: &[u32]) -> Option<u32> {
    let Node::Obj(id) = p.node(list) else {
        return None;
    };
    let variables = match p.c.elements(id)?.get(0)? {
        Element::Value(Kind::Function, _) => 1,
        Element::Value(Kind::FunctionNVar, _) => 2,
        _ => return None,
    };
    if indexes.len() != variables + 1 {
        return None;
    }
    let mut args = Vec::with_capacity(indexes.len() + 1);
    args.push(list);
    args.extend_from_slice(indexes);
    let first = p.call_run(&args);
    Some(p.push(Node::Call(CallOp::ElementOf, first, args.len() as u32)))
}

/// The value of `l(i, x[, y])`: undefined when the element is missing or
/// takes another number of variables (`Wrong depth for Element`).
pub(super) fn value<const M: bool>(ctx: &Ctx<'_, M>, first: u32, len: u32) -> f64 {
    let arg = |k: u32| match ctx.e.nodes[(first + k) as usize] {
        Node::Item(a) => a,
        _ => first + k,
    };
    // An implicit application in a system function retains Element's
    // rounding and range rules, including the distinction from l(index).
    let (slot, offset) = match ctx.e.nodes[arg(0) as usize] {
        Node::ListOp(
            op @ (ListOp::Element(Some(Kind::FunctionNVar))
            | ListOp::ObjectIndex(Some(Kind::FunctionNVar))),
            list,
            index,
        ) if len == 3 => (ctx.pick(op, list, index), 1),
        _ => (ctx.pick(ListOp::Index, arg(0), arg(1)), 2),
    };
    let Some(slot) = slot else { return f64::NAN };
    let Some(id) = slot.object_id() else {
        let y = (len == offset + 2).then(|| ctx.full_number(arg(offset + 1)));
        return ctx
            .apply_slot(&slot, ctx.full_number(arg(offset)), y)
            .unwrap_or(f64::NAN);
    };
    if offset == 1 {
        return ctx
            .c
            .function_value_xy(id, ctx.full_number(arg(1)), ctx.full_number(arg(2)))
            .unwrap_or(f64::NAN);
    }
    let value = match (ctx.c.kind(id), len) {
        (Kind::Function, 3) => ctx.c.function_value(id, ctx.full_number(arg(2))),
        (Kind::FunctionNVar, 4) => {
            ctx.c
                .function_value_xy(id, ctx.full_number(arg(2)), ctx.full_number(arg(3)))
        }
        _ => None,
    };
    value.unwrap_or(f64::NAN)
}
