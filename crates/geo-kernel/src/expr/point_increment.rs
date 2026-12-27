//! Read-only list operations used by a saved point's vertical step.
//! Every branch is checked, even if an If does not select it at import.
//! Evaluation shares the presentation work allowance in the caller.

use super::{
    parse, Bin, CallOp, Construction, Elem, Kind, ListOp, Node, PointIncrement, Ty, Un, NONE,
};

impl parse::Parser<'_> {
    // A selected function followed by parentheses denotes a product
    // (Element[T,n](L) is Element[T,n] * L). A direct call f(L) was
    // already parsed as Apply. Never sample a function just to read
    // the length or definedness of these products.
    pub(super) fn point_step_node(&mut self, node: Node) -> Node {
        let Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Pow, a, b) = node else {
            return node;
        };
        let function = |i| {
            match self.node(i) {
                Node::FunctionObject(_)
                | Node::Call(CallOp::FunctionShape, ..)
                | Node::ListOp(
                    ListOp::Element(Some(Kind::Function))
                    | ListOp::ObjectIndex(Some(Kind::Function)),
                    ..,
                ) => true,
                Node::If(_, _, yes, _) => matches!(
                    self.node(yes),
                    Node::FunctionObject(_) | Node::Call(CallOp::FunctionShape, ..)
                ),
                // The index can be a Zip local whose type is still pending.
                Node::ListOp(ListOp::Element(None) | ListOp::ObjectIndex(None), list, _) => {
                    matches!(self.node(list), Node::Obj(id) if self.c.list_type(id) == Some(Kind::Function))
                }
                _ => false,
            }
        };
        let operands = if function(a) {
            [a, b]
        } else if function(b) {
            [b, a]
        } else {
            return node;
        };
        Node::Call(CallOp::FunctionShape, self.call_run(&operands), 2)
    }
}

impl<const M: bool> super::eval::Ctx<'_, M> {
    pub(in crate::expr) fn function_shape(&self, i: u32) -> Option<(u32, u32)> {
        let Node::Call(CallOp::FunctionShape, first, 2) = self.node(i) else {
            return None;
        };
        let (Node::Item(f), Node::Item(operand)) = (self.node(first), self.node(first + 1)) else {
            return None;
        };
        Some((f, operand))
    }

    /// Only list dimensions are observed by Length and Defined.
    /// Two unequal widths result in an empty list, as in list_binary.
    pub(in crate::expr) fn shape_length(&self, i: u32) -> Option<u32> {
        if let Node::If(_, _, yes, no) = self.node(i) {
            if self.function_shape(yes).is_some()
                || (no != NONE && self.function_shape(no).is_some())
            {
                return self.shape_length(self.if_alternative(i)?);
            }
        }
        let Some((a, b)) = self.function_shape(i) else {
            return self.list(i).map(|(_, len)| len);
        };
        if self.stop(1) {
            return None;
        }
        match (self.is_list(a), self.is_list(b)) {
            (true, true) => {
                let left = self.shape_length(a)?;
                Some(if left == self.shape_length(b)? {
                    left
                } else {
                    0
                })
            }
            (true, false) => self.shape_length(a),
            (false, true) => self.shape_length(b),
            _ => None,
        }
    }

    pub(in crate::expr) fn function_shape_defined(&self, i: u32) -> Option<bool> {
        if let Some((f, _)) = self.function_shape(i) {
            if self.stop(1) {
                return None;
            }
            if self.is_list(i) {
                return Some(self.shape_length(i).is_some());
            }
            return Some(
                self.function_shape_defined(f)
                    .unwrap_or_else(|| self.element(f).is_defined()),
            );
        }
        let Node::ListOp(op @ (ListOp::Element(_) | ListOp::ObjectIndex(_)), list, index) =
            self.node(i)
        else {
            return None;
        };
        if self.function_shape(list).is_some() {
            let at = self.full_number(index);
            let Some(len) = self.shape_length(list) else {
                return Some(false);
            };
            return Some(
                op.element_offset(at, len)
                    .is_some_and(|k| (0..i64::from(len)).contains(&k)),
            );
        }
        if matches!(
            op,
            ListOp::Element(Some(Kind::Function)) | ListOp::ObjectIndex(Some(Kind::Function))
        ) {
            return Some(self.element(i).is_defined());
        }
        None
    }
}

pub(super) fn reads_step_list(c: &Construction, parsed: &parse::Parsed) -> bool {
    super::reads_list(&parsed.nodes, &parsed.tys)
        || parsed.inputs.iter().any(|&id| c.kind(id) == Kind::List)
}

pub(super) fn point_list_increment(
    c: &Construction,
    parsed: &parse::Parsed,
) -> Option<PointIncrement> {
    let numeric = |arg: u32| matches!(parsed.tys[arg as usize], Ty::Num(_));
    let numeric_list = |arg: u32| {
        let i = arg as usize;
        match parsed.tys[i] {
            Ty::List(Elem::Num | Elem::Bool | Elem::Empty) => true,
            // A matrix row, a flattened list and the set operations
            // erase their element type. Evaluation checks the actual
            // elements under the same budget as the numeric fold.
            Ty::List(Elem::Any) => matches!(
                parsed.nodes[i],
                Node::ListOp(
                    ListOp::Element(_) | ListOp::Flatten | ListOp::Union | ListOp::Intersect,
                    ..,
                ) | Node::Call(CallOp::Insert, ..)
                    | Node::Apply(..)
            ),
            _ => false,
        }
    };
    let length_hint = |arg: u32| match parsed.nodes[arg as usize] {
        Node::Obj(id) => c.elements(id).map(|items| items.len()),
        Node::List(_, len) => Some(len as usize),
        _ => None,
    };
    let frequencies = |data: u32, weights: u32| {
        if !numeric_list(weights) {
            return false;
        }
        // Boolean weights are 0 or 1. A list with one more item
        // than the weights supplies the class boundaries.
        if parsed.tys[weights as usize] == Ty::List(Elem::Bool) {
            if let (Some(items), Some(count)) = (length_hint(data), length_hint(weights)) {
                return items == count || items == count + 1;
            }
        }
        true
    };
    let list = |arg: u32| matches!(parsed.tys[arg as usize], Ty::List(_));
    let scalar_or_list = |arg| numeric(arg) || list(arg);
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
            // The parser already checked the operand count and types of
            // these read-only operations. Check every nested expression,
            // including the branches an If did not take at import.
            Node::ListOp(
                ListOp::Element(_)
                | ListOp::ElementRow
                | ListOp::ObjectIndex(_)
                | ListOp::Index
                | ListOp::First
                | ListOp::Last
                | ListOp::Reverse
                | ListOp::Sort
                | ListOp::Append
                | ListOp::Prepend
                | ListOp::Join
                | ListOp::RemoveUndefined
                | ListOp::Unique
                | ListOp::Flatten
                | ListOp::PointList
                | ListOp::OrdinalRank
                | ListOp::TiedRank
                | ListOp::Union
                | ListOp::Intersect
                | ListOp::Remove
                | ListOp::Mode
                | ListOp::GeometricMean
                | ListOp::HarmonicMean
                | ListOp::RootMeanSquare
                | ListOp::Covariance
                | ListOp::Pmcc
                | ListOp::Sxy
                | ListOp::SigmaXy
                | ListOp::Spearman
                | ListOp::Syy
                | ListOp::MeanX
                | ListOp::MeanY
                | ListOp::SdX
                | ListOp::SdY
                | ListOp::SampleSdX
                | ListOp::SampleSdY
                | ListOp::SigmaYy
                | ListOp::Sxx { .. }
                | ListOp::SigmaXX { points: true, .. }
                | ListOp::Gcd
                | ListOp::Lcm
                | ListOp::Determinant,
                _,
                _,
            ) => {}
            Node::Call(
                CallOp::Take
                | CallOp::Insert
                | CallOp::IndexOf
                | CallOp::Classes
                | CallOp::Frequency
                | CallOp::Percentile
                | CallOp::Zip
                | CallOp::FunctionShape
                | CallOp::Fold
                | CallOp::SumFold,
                _,
                _,
            ) => {}
            Node::ListOp(ListOp::Sum, arg, count)
                if matches!(
                    parsed.tys[arg as usize],
                    Ty::List(Elem::Vec | Elem::Complex)
                ) && (count == NONE || numeric(count)) => {}
            Node::TextCmd(super::commands::text::TextOp::Length, _, 1)
            | Node::TextCmd(super::commands::text::TextOp::Display, _, 1) => {}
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
                    if count == NONE || frequencies(arg, count) => {}
                _ => return None,
            },
            Node::If(_, condition, yes, no)
                if parsed.tys[condition as usize] == Ty::Bool
                    && ((scalar_or_list(yes) && (no == NONE || scalar_or_list(no)))
                        || (parsed.tys[yes as usize] == Ty::Function
                            && (no == NONE || parsed.tys[no as usize] == Ty::Function))) => {}
            Node::Cmd(crate::Def::Measure(crate::algo::measure::MeasureDef::Slope(_)), _) => {}
            Node::Bool(_)
            | Node::Text
            | Node::Tuple(..)
            | Node::Var
            | Node::Defined(..)
            | Node::ObjectDefined(_)
            | Node::Filter { .. }
            | Node::Iteration { .. }
            | Node::Algebra(..) => {}
            Node::Num(_) | Node::MinusOne | Node::Degree | Node::AngleLiteral(_) | Node::Obj(_) => {
            }
            Node::List(..)
            | Node::Item(..)
            | Node::ItemObject(..)
            | Node::Seq(..)
            | Node::Range(..)
            | Node::Local(..) => {}
            Node::FunctionObject(id) if c.kind(id) == Kind::Function => {}
            Node::Apply(id, arg)
                if c.kind(id) == Kind::Function
                    && matches!(
                        parsed.tys[arg as usize],
                        Ty::Num(_) | Ty::Vec | Ty::Bool | Ty::List(_)
                    )
                    && scalar_or_list(i as u32) => {}
            Node::Un(Un::X | Un::Y | Un::Z, arg) if parsed.tys[arg as usize] == Ty::Vec => {}
            Node::Un(_, arg) if scalar_or_list(arg) => {}
            Node::Bin(_, left, right) if numeric(left) && numeric(right) => {}
            Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Pow, left, right)
                if scalar_or_list(left) && scalar_or_list(right) => {}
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
