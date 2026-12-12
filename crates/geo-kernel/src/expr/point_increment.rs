//! Read-only list operations used by a saved point's vertical step.
//! Every branch is checked, even if an If does not select it at import.
//! Evaluation shares the presentation work allowance in the caller.

use super::{parse, Construction, Elem, Kind, ListOp, Node, PointIncrement, Ty, NONE};

pub(super) fn point_list_increment(
    c: &Construction,
    parsed: &parse::Parsed,
) -> Option<PointIncrement> {
    let numeric = |arg: u32| matches!(parsed.tys[arg as usize], Ty::Num(_));
    let numeric_list =
        |arg: u32| matches!(parsed.tys[arg as usize], Ty::List(Elem::Num | Elem::Empty));
    let mut length = None;
    for (i, node) in parsed.nodes.iter().enumerate() {
        match *node {
            Node::ListOp(ListOp::Length, arg, NONE)
                if matches!(parsed.tys[arg as usize], Ty::List(_)) =>
            {
                if i == parsed.root as usize {
                    if let Node::Obj(id) = parsed.nodes[arg as usize] {
                        length = Some(id);
                    }
                }
            }
            Node::ListOp(op, arg, count) if numeric_list(arg) => match op {
                ListOp::Sum | ListOp::Product if count != NONE && numeric(count) => {}
                ListOp::Sum
                | ListOp::Product
                | ListOp::Mad
                | ListOp::Q1
                | ListOp::Q3
                | ListOp::SigmaXX { .. }
                | ListOp::Mean
                | ListOp::Median
                | ListOp::Min
                | ListOp::Max
                | ListOp::Sd
                | ListOp::SampleSd
                | ListOp::Variance
                | ListOp::SampleVariance
                    if count == NONE || numeric_list(count) => {}
                _ => return None,
            },
            Node::If(_, condition, yes, no)
                if parsed.tys[condition as usize] == Ty::Bool
                    && numeric(yes)
                    && (no == NONE || numeric(no)) => {}
            Node::Bool(_) => {}
            Node::Num(_) | Node::MinusOne | Node::Degree | Node::AngleLiteral(_) | Node::Obj(_) => {
            }
            Node::List(..)
            | Node::Item(..)
            | Node::ItemObject(..)
            | Node::Seq(..)
            | Node::Range(..)
            | Node::Local(..) => {}
            Node::Apply(id, arg)
                if c.kind(id) == Kind::Function && numeric(arg) && numeric(i as u32) => {}
            Node::Un(_, arg) if numeric(arg) => {}
            Node::Bin(_, left, right) if numeric(left) && numeric(right) => {}
            _ => return None,
        }
    }
    if let Some(id) = length {
        return Some(PointIncrement::ListLength(id));
    }
    let inputs = parsed
        .inputs
        .iter()
        .copied()
        .filter(|&id| c.kind(id) == Kind::List)
        .collect();
    Some(PointIncrement::ListExpression(inputs))
}
