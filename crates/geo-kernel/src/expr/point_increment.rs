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
        // CmdProduct chooses the same TextFold as CmdSum. The XML
        // reader only needs its result class to bind a numeric step.
        if let Node::ListOp(ListOp::Product, list, NONE) = node {
            if self.list_element_type(list) == Some(Elem::Text) {
                return super::commands::text::call_node(
                    self,
                    super::commands::text::TextOp::Sum,
                    &[list],
                );
            }
        }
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
        // The XML reader treats x(function) as a product by the
        // formal variable. y(function) remains an invalid coordinate.
        if let Node::Un(Un::X, arg) = node {
            if function(arg) {
                let x = self.push(Node::Var);
                return Node::Call(CallOp::FunctionShape, self.call_run(&[arg, x]), 2);
            }
        }
        let Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Pow, a, b) = node else {
            return node;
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

/// AlgoStats1D retains an undefined result even when a homogeneous
/// list has no numbers. A text fold with an explicit count also has
/// to survive parsing before it can be bound to a constant NaN.
pub(super) fn accepts_statistic(op: ListOp, elem: Elem, count: u32) -> bool {
    if matches!(op, ListOp::Sum | ListOp::Product) {
        return elem == Elem::Text && count != NONE;
    }
    count == NONE
        && matches!(
            elem,
            Elem::Text | Elem::Vec | Elem::Complex | Elem::Function
        )
        && matches!(
            op,
            ListOp::Mean
                | ListOp::Min
                | ListOp::Max
                | ListOp::Median
                | ListOp::Mad
                | ListOp::Q1
                | ListOp::Q3
                | ListOp::Sd
                | ListOp::SampleSd
                | ListOp::Variance
                | ListOp::SampleVariance
                | ListOp::SigmaXX { points: false, .. }
        )
}

pub(super) fn reads_step_list(c: &Construction, parsed: &parse::Parsed) -> bool {
    super::reads_list(&parsed.nodes, &parsed.tys)
        || parsed.inputs.iter().any(|&id| c.kind(id) == Kind::List)
}

/// An Element in a live expression has the class copied when
/// AlgoListElement was created. Restore those classes before typing
/// the enclosing operations, even for an unselected If branch.
pub(super) fn element_classes(parsed: &parse::Parsed) -> impl Iterator<Item = (u32, Kind)> + '_ {
    parsed.nodes.iter().enumerate().filter_map(|(i, node)| {
        let Node::ListOp(ListOp::Element(kind) | ListOp::ObjectIndex(kind), ..) = *node else {
            return None;
        };
        let class = kind.or_else(|| match parsed.tys[i] {
            Ty::Text => Some(Kind::Text),
            Ty::Bool => Some(Kind::Boolean),
            Ty::Num(1) => Some(Kind::Angle),
            Ty::Num(_) => Some(Kind::Number),
            Ty::Vec => Some(Kind::Point),
            _ => None,
        })?;
        Some((i as u32, class))
    })
}

/// AlgoListElement copies its selected class when an expression is
/// attached. A text, point or function selected at that time becomes
/// the constant NaN when the XML reader asks for a numeric increment.
pub(super) fn non_numeric_result(parsed: &parse::Parsed) -> bool {
    let i = parsed.root as usize;
    match parsed.nodes[i] {
        Node::Call(CallOp::FunctionShape, ..) => parsed.tys[i] == Ty::Function,
        Node::TextCmd(super::commands::text::TextOp::Sum, _, 1) => true,
        Node::If(..) | Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Pow, ..) => {
            !matches!(parsed.tys[i], Ty::Num(_) | Ty::Bool | Ty::List(_))
        }
        Node::ListOp(ListOp::Element(_) | ListOp::ObjectIndex(_), _, _) => {
            !matches!(parsed.tys[i], Ty::Num(_) | Ty::Bool)
        }
        Node::ListOp(ListOp::Sum | ListOp::Product, list, _) => {
            matches!(parsed.tys[i], Ty::Vec | Ty::Complex)
                || matches!(
                    parsed.tys[list as usize],
                    Ty::List(Elem::Function | Elem::Text)
                )
        }
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ResultClass {
    Number,
    Other,
    Invalid,
}

/// CmdSum.getFoldComputer also chooses the class for Product. A number
/// and a text have no common fold, even in a branch not taken by If.
/// A fold with a point or function produces a nonnumeric increment.
pub(super) fn class_at_read(
    c: &Construction,
    entry: &super::Entry,
    lists: &super::eval::Lists,
) -> ResultClass {
    use super::eval::{Ctx, Env};
    let ctx = Ctx::<true> {
        lists: Some(lists),
        meter: Some(lists),
        ..Ctx::new(c, entry, &Env::None)
    };
    let mut result = ResultClass::Number;
    let has_locals = entry
        .nodes
        .iter()
        .any(|node| matches!(node, Node::Local(..)));
    let mut functions = vec![false; entry.nodes.len()];
    for (i, node) in entry.nodes.iter().enumerate() {
        // A function in a later branch promotes an earlier number
        // even when that branch has not been selected.
        functions[i] = match *node {
            Node::Call(CallOp::FunctionShape, ..) => entry.tys[i] == Ty::Function,
            Node::ListOp(
                ListOp::Element(Some(Kind::Function)) | ListOp::ObjectIndex(Some(Kind::Function)),
                ..,
            ) => true,
            Node::ListOp(ListOp::Sum | ListOp::Product, list, _)
                if entry.tys[list as usize] == Ty::List(Elem::Function) =>
            {
                true
            }
            Node::If(_, _, yes, no) => {
                functions[yes as usize] || (no != NONE && functions[no as usize])
            }
            _ => false,
        };
        let Node::ListOp(ListOp::Sum | ListOp::Product, list, count) = *node else {
            continue;
        };
        if entry.tys[list as usize] != Ty::List(Elem::Any)
            || (count != NONE && matches!(entry.tys[count as usize], Ty::List(_)))
        {
            continue;
        }
        // A local list in a Zip or a Sequence only exists in its scope.
        if has_locals
            && i != entry.root as usize
            && !matches!(entry.nodes[list as usize], Node::Obj(_))
        {
            continue;
        }
        let Some((start, len)) = ctx.list(list) else {
            continue;
        };
        if !lists.charge(u64::from(len)) {
            return ResultClass::Invalid;
        }
        let (mut point, mut function, mut texts) = (false, false, 0);
        for j in 0..len {
            match lists.read(c, start + j).kind {
                Kind::Number
                | Kind::Angle
                | Kind::Boolean
                | Kind::Segment
                | Kind::Polygon
                | Kind::PolyLine
                | Kind::Arc
                | Kind::Sector => {}
                Kind::Point | Kind::Vector => point = true,
                Kind::Function | Kind::FunctionNVar => function = true,
                Kind::Text => texts += 1,
                _ => return ResultClass::Invalid,
            }
        }
        if (point && function) || (texts != 0 && texts != len) {
            return ResultClass::Invalid;
        }
        functions[i] = function;
        if i == entry.root as usize && (point || function || texts != 0) {
            result = ResultClass::Other;
        }
    }
    if functions[entry.root as usize] {
        ResultClass::Other
    } else {
        result
    }
}

pub(super) fn point_list_increment(
    c: &Construction,
    parsed: &parse::Parsed,
) -> Option<PointIncrement> {
    let numeric = |arg: u32| matches!(parsed.tys[arg as usize], Ty::Num(_));
    // NumberValue includes booleans. A mixed list can also be the
    // result of a slice, a matrix row or a branch. The statistic checks
    // the actual slots. Sum and Product choose their fold at creation.
    let numeric_list = |arg: u32| {
        matches!(
            parsed.tys[arg as usize],
            Ty::List(Elem::Num | Elem::Bool | Elem::Empty | Elem::Any)
        )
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
    let branch = |arg: u32| {
        parsed.tys[arg as usize] != Ty::Object
            || matches!(
                parsed.nodes[arg as usize],
                Node::ListOp(ListOp::Element(_) | ListOp::ObjectIndex(_), ..)
            )
    };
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
            Node::ListOp(ListOp::Sum | ListOp::Product, arg, count)
                if matches!(
                    parsed.tys[arg as usize],
                    Ty::List(Elem::Vec | Elem::Complex | Elem::Function | Elem::Text)
                ) && (count == NONE || numeric(count)) => {}
            Node::TextCmd(super::commands::text::TextOp::Sum, _, 1) => {}
            Node::ListOp(op, arg, count)
                if matches!(parsed.tys[arg as usize], Ty::List(elem)
                if accepts_statistic(op,elem,count) && (count==NONE||numeric(count))) => {}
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
                    && branch(yes)
                    && (no == NONE || branch(no)) => {}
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
            Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Pow, ..)
                if parsed.tys[i] == Ty::Text => {}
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
