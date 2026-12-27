// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoStats1D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoMedian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoQ1.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoQ3.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdOneListFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoMode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoPercentile.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/CmdPercentile.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoGeometricMean.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoHarmonicMean.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoRootMeanSquare.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoStats2D.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/CmdSXX.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/CmdSigmaXX.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Sums and descriptive statistics.

mod paired;
mod ranks;

use crate::algo::measure::segment_length;
use crate::expr::eval::{geometry_number, number_of, slot_val, Ctx, Lists, Val};
use crate::expr::parse::{list_arity, list_form, ListHead, Parser};
use crate::expr::types::of_numbers;
use crate::expr::{Bin, CallOp, Elem, ListOp, Node, Slot, Ty, NONE};
use crate::{Kind, Value};

/// The commands of this group (see `commands::is_command`).
pub(super) const NAMES: &[&str] = &[
    "Sum",
    "Mean",
    "mean",
    "Variance",
    "SD",
    "stdevp",
    "SampleVariance",
    "SampleSD",
    "stdev",
    "MAD",
    "mad",
    "Median",
    "Q1",
    "Quartile1",
    "Q3",
    "Quartile3",
    "Percentile",
    "Mode",
    "GeometricMean",
    "HarmonicMean",
    "RootMeanSquare",
    "Covariance",
    "PMCC",
    "CorrelationCoefficient",
    "SXY",
    "Sxy",
    "SigmaXY",
    "Spearman",
    "MeanX",
    "MeanY",
    "SDX",
    "SDY",
    "SampleSDX",
    "SampleSDY",
    "SYY",
    "Syy",
    "SigmaYY",
    "SXX",
    "Sxx",
    "SigmaXX",
];

pub(super) fn second_list(op: ListOp) -> bool {
    matches!(op, ListOp::Sxx { .. }) || takes_frequencies(op)
}

/// These statistics also accept a second list of frequencies.
fn takes_frequencies(op: ListOp) -> bool {
    matches!(
        op,
        ListOp::Mean
            | ListOp::Variance
            | ListOp::Sd
            | ListOp::SampleVariance
            | ListOp::SampleSd
            | ListOp::Mad
            | ListOp::Median
            | ListOp::Q1
            | ListOp::Q3
            | ListOp::SigmaXX { .. }
    )
}

/// List statistics, plus the fold and truncation forms of `Sum`.
pub(super) fn parse(p: &mut Parser, text: &str) -> Result<Option<u32>, String> {
    let op = match text {
        "Percentile" => return parse_percentile(p),
        "Sum" => ListOp::Sum,
        "Mean" | "mean" => ListOp::Mean,
        "Variance" => ListOp::Variance,
        "SD" | "stdevp" => ListOp::Sd,
        "SampleVariance" => ListOp::SampleVariance,
        "SampleSD" | "stdev" => ListOp::SampleSd,
        "MAD" | "mad" => ListOp::Mad,
        "Median" => ListOp::Median,
        "Q1" | "Quartile1" => ListOp::Q1,
        "Q3" | "Quartile3" => ListOp::Q3,
        "Mode" => ListOp::Mode,
        "GeometricMean" => ListOp::GeometricMean,
        "HarmonicMean" => ListOp::HarmonicMean,
        "RootMeanSquare" => ListOp::RootMeanSquare,
        "SXX" | "Sxx" | "SigmaXX" => return parse_x_moment(p, text),
        _ => return paired::parse(p, text),
    };
    // `Sum(expression, variable, from, to)`: the four-argument fold of
    // `CmdSum.processSymb`, with the variable bound locally, so it shadows
    // an object of the same name (`Sum(k^2, k, 1, 5)` with an existing
    // `k`). Over the variable `x` the expression stays a function of it.
    if op == ListOp::Sum {
        if let Some(node) = p.fold(text)? {
            return Ok(Some(node));
        }
        if let Some(node) = p.folded_arguments(Bin::Add, 0.0)? {
            return Ok(Some(node));
        }
    }
    let start = p.nodes.len();
    p.typed_list_command(|p, arguments| {
        let weighted = takes_frequencies(op);
        let args: Vec<_> = arguments.iter().map(|&(root, _, _)| root).collect();
        if op != ListOp::Sum {
            if let Some(list) = wrap_points_or_freehand(p, arguments) {
                return Ok(Some(Node::ListOp(op, list, NONE)));
            }
        }
        let lists: Vec<_> = arguments
            .iter()
            .map(|&(_, ty, _)| matches!(ty, Some(Ty::List(_))))
            .collect();
        // Sum(Sequence(t^2, t, 1, 3)) in a function of t is a sum
        // of functions. Reuse the same bounded evaluation as the
        // four-argument Sum. A step or limit needs a different range.
        if op == ListOp::Sum && p.only_parameter && args.len() == 1 {
            let first = args[0];
            if let Node::Seq(body, from, to, NONE, depth) = p.node(first) {
                if first as usize + 1 == p.nodes.len() && p.reads_function_variable(body) {
                    p.nodes[first as usize] = Node::Item(body);
                    p.push(Node::Local(depth, Elem::Num));
                    p.push(Node::Item(from));
                    p.push(Node::Item(to));
                    return Ok(Some(Node::Call(crate::expr::CallOp::SumFold, first, 4)));
                }
            }
        }
        if op == ListOp::Sum
            && matches!(arguments, [_] | [_, (_, Some(Ty::Num(0)), _)])
            && arguments[0]
                .1
                .is_some_and(|ty| super::super::function_fold_argument(p.c, p.node(args[0]), ty))
        {
            p.mark_function_fold();
            return Ok(Some(Node::ListOp(
                ListOp::Sum,
                args[0],
                args.get(1).copied().unwrap_or(NONE),
            )));
        }
        if let (&[l, f], &[true, true]) = (&args[..], &lists[..]) {
            return if op == ListOp::Sum || weighted {
                angle_result(p, start, arguments[0].1, Node::ListOp(op, l, f)).map(Some)
            } else {
                Err(list_arity(text, args.len()))
            };
        }
        if op != ListOp::Sum {
            // wrapInList requires GeoClass.NUMERIC. Only dimension one
            // represents an angle object (MyDouble.isAngle). A named
            // locus also has a numeric expression type for legacy use.
            if args.len() >= 2
                && arguments.iter().all(|&(root, ty, _)| {
                    matches!(ty, Some(Ty::Num(dimension)) if dimension != 1)
                        && (weighted
                            || !matches!(p.node(root), Node::Obj(id) if p.kind(id) != Kind::Number))
                })
            {
                let list = p.wrap_list(&args);
                return Ok(Some(Node::ListOp(op, list, NONE)));
            }
            return match list_form(text, op, false, &args, &lists)? {
                Some(node) => angle_result(p, start, arguments[0].1, node).map(Some),
                None => Ok(None),
            };
        }
        // `Sum(a, b, ...)` of anything but a list folds the arguments,
        // which GeoGebra wraps in a list of the class of the first
        // (`CmdSum`). Functions splice their bodies into one sum
        // (`FunctionFold`): applying them at a shared variable does the
        // same. Of two arguments the fold never runs: `CmdSum` wants a
        // list first (`argErr`).
        if args.len() >= 3 && !lists[0] {
            if arguments.iter().any(|&(_, ty, _)| ty == Some(Ty::Num(1))) {
                return Ok(None);
            }
            // The variadic coordinate form wraps only point arguments.
            // Vectors are accepted when supplied as elements of a list.
            if arguments.iter().any(|&(_, _, vector)| vector) {
                return Err("Sum needs vectors to be in a list".into());
            }
            let functions: Option<Vec<_>> = args.iter().map(|&a| p.applied_function(a)).collect();
            if let Some(ids) = functions {
                let var = p.push_var();
                let applied: Vec<u32> =
                    ids.iter().map(|&id| p.push(Node::Apply(id, var))).collect();
                let (last, init) = applied.split_last().unwrap();
                let mut acc = init[0];
                for &a in &init[1..] {
                    acc = p.push(Node::Bin(Bin::Add, acc, a));
                }
                return Ok(Some(Node::Bin(Bin::Add, acc, *last)));
            }
            // The variadic form wraps objects of the first argument's
            // class. Numeric promotion is specific to a GeoList input.
            if args.iter().any(|&a| p.applied_function(a).is_some()) {
                return Err("Sum needs a list to mix numbers and functions".into());
            }
            // A list of expressions that read the function variable is no
            // list value: their sum stays an expression of the function.
            if args.iter().any(|&a| p.reads_function_variable(a)) {
                let mut folded = args[0];
                for &a in &args[1..] {
                    folded = p.push(Node::Bin(Bin::Add, folded, a));
                }
                return Ok(Some(p.node(folded)));
            }
            let list = p.wrap_list(&args);
            return Ok(Some(Node::ListOp(op, list, NONE)));
        }
        match list_form(text, op, true, &args, &lists)? {
            Some(node) => angle_result(p, start, arguments[0].1, node).map(Some),
            None => Ok(None),
        }
    })
}

/// `AlgoStats1D` makes its output an unbounded angle when its list starts
/// with an angle as the command is made (`Sum`, `Mean`, `SD`, `Variance`,
/// `SampleSD`, `SampleVariance`, `MAD`, and `Product` with frequencies).
pub(super) fn angle_result(
    p: &mut Parser,
    start: usize,
    list_ty: Option<Ty>,
    node: Node,
) -> Result<Node, String> {
    let Node::ListOp(op, l, _) = node else {
        return Ok(node);
    };
    if op == ListOp::Sum
        && list_ty == Some(Ty::List(Elem::Object))
        && matches!(
            p.list_head_with_locals(start, l, true)?,
            ListHead::First(kind) if !numeric_magnitude(kind)
        )
    {
        return Err("Sum needs a list of numbers, coordinates, functions or text".into());
    }
    let stats = matches!(
        op,
        ListOp::Sum
            | ListOp::Product
            | ListOp::Mean
            | ListOp::Variance
            | ListOp::Sd
            | ListOp::SampleVariance
            | ListOp::SampleSd
            | ListOp::Mad
    );
    if !stats || !matches!(list_ty, Some(Ty::List(Elem::Num | Elem::Any))) {
        return Ok(node);
    }
    // A literal or a sequence tells its first element by its type, which
    // spares evaluating the list a second time.
    let first = match p.node(l) {
        Node::List(_, 0) => None,
        Node::List(first, _) => match p.node(first) {
            Node::Item(item) => Some(item),
            _ => Some(first),
        },
        Node::Seq(body, ..) => Some(body),
        _ => None,
    };
    let angle = match (p.node(l), first) {
        (Node::List(..) | Node::Seq(..), Some(first)) => {
            p.checked_type(first).is_ok_and(|ty| ty == Ty::Num(1))
        }
        (Node::List(..), None) => false,
        _ => p.first_list_kind(start, l)? == Some(Kind::Angle),
    };
    if !angle {
        return Ok(node);
    }
    let inner = p.push(node);
    Ok(Node::ListOp(ListOp::AngleStat, inner, NONE))
}

fn parse_x_moment(p: &mut Parser, text: &str) -> Result<Option<u32>, String> {
    let start = p.nodes.len();
    p.typed_list_command(|p, args| {
        let sigma = text == "SigmaXX";
        // `CmdSigmaXX` wraps points, numbers and a freehand function
        // (`CmdOneListFunction`); `CmdSXX` wraps two or more points only.
        let wrapped = if sigma || args.len() >= 2 {
            wrap_points_or_freehand(p, args).map(|list| (list, true))
        } else {
            None
        };
        let wrapped = wrapped.or_else(|| {
            (sigma && args.len() >= 2)
                .then(|| wrap_numbers(p, args).map(|list| (list, false)))
                .flatten()
        });
        if let Some((list, points)) = wrapped {
            let op = if sigma {
                ListOp::SigmaXX {
                    points,
                    angle: false,
                    late: false,
                }
            } else {
                ListOp::Sxx {
                    points,
                    angle: false,
                    late: false,
                }
            };
            return Ok(Some(Node::ListOp(op, list, NONE)));
        }
        let (left, right) = match *args {
            [(l, Some(Ty::List(_)), _)] => (l, NONE),
            [(l, Some(Ty::List(_)), _), (r, Some(Ty::List(_)), _)] => (l, r),
            _ => return Err(list_arity(text, args.len())),
        };
        // Paired Sxx is always scalar; the other forms keep their initial
        // dispatch. The one-list forms read the first element
        // (`GeoList.get(0)`), which throws for an empty list.
        let head = if sigma || right == NONE {
            p.list_head_with_locals(start, left, true)?
        } else {
            ListHead::Unknown
        };
        if right == NONE && head == ListHead::Empty {
            return Err(format!("`{text}` of an empty list fails in the reference"));
        }
        let first = match head {
            ListHead::First(kind) => Some(kind),
            _ => None,
        };
        let points = right == NONE && first.is_some_and(|kind| !numeric_magnitude(kind));
        let angle = first == Some(Kind::Angle);
        let late = right == NONE && head == ListHead::Unknown;
        let op = if sigma {
            ListOp::SigmaXX {
                points,
                angle,
                late,
            }
        } else {
            ListOp::Sxx {
                points,
                angle,
                late,
            }
        };
        Ok(Some(Node::ListOp(op, left, right)))
    })
}

/// `CommandProcessor.wrapInList` of two or more points (`GeoClass.POINT`),
/// or `wrapFreehandFunctionArgInList` of a single freehand function: a list
/// of the sample points made once, as free points, so the command keeps the
/// values of the moment it ran and saves them as a list of coordinates.
fn wrap_points_or_freehand(p: &mut Parser, args: &[(u32, Option<Ty>, bool)]) -> Option<u32> {
    if let &[(root, _, _)] = args {
        let (Node::Obj(id) | Node::FunctionObject(id)) = p.node(root) else {
            return None;
        };
        let samples = crate::expr::wrap::freehand_samples(p.c, id)?;
        let items: Vec<u32> = samples
            .into_iter()
            .map(|(x, y)| {
                let (x, y) = (p.push(Node::Num(x)), p.push(Node::Num(y)));
                p.push(Node::Tuple(x, y))
            })
            .collect();
        return Some(p.wrap_list(&items));
    }
    let points = args.len() >= 2
        && args
            .iter()
            .all(|&(_, ty, vector)| matches!(ty, Some(Ty::Vec | Ty::Complex)) && !vector);
    points.then(|| {
        let roots: Vec<u32> = args.iter().map(|&(root, _, _)| root).collect();
        p.wrap_list(&roots)
    })
}

/// `CommandProcessor.wrapInList` of two or more plain numbers
/// (`GeoClass.NUMERIC`: no angle and no other object with a number value).
fn wrap_numbers(p: &mut Parser, args: &[(u32, Option<Ty>, bool)]) -> Option<u32> {
    let numbers = args.iter().all(|&(root, ty, _)| {
        matches!(ty, Some(Ty::Num(dimension)) if dimension != 1)
            && !matches!(p.node(root), Node::Obj(id) if p.kind(id) != Kind::Number)
    });
    numbers.then(|| {
        let roots: Vec<u32> = args.iter().map(|&(root, _, _)| root).collect();
        p.wrap_list(&roots)
    })
}

fn parse_percentile(p: &mut Parser) -> Result<Option<u32>, String> {
    let args = p.arguments()?;
    if !matches!(args.len(), 2 | 3) {
        return Err(list_arity("Percentile", args.len()));
    }
    let probability = args[args.len() - 1];
    // A named locus has a legacy numeric expression type, but it is not a GeoNumeric.
    if matches!(p.node(probability), Node::Obj(id) if !matches!(p.kind(id), Kind::Number | Kind::Angle))
    {
        return Err("`Percentile` needs a numeric probability".into());
    }
    let first = p.call_run(&args);
    Ok(Some(p.push(Node::Call(
        CallOp::Percentile,
        first,
        args.len() as u32,
    ))))
}

/// The type of a list command of this group (see `commands::list_type`).
pub(super) fn list_type(
    op: ListOp,
    elem: Elem,
    numbers: bool,
    nodes: &[Node],
    _tys: &[Ty],
    l: u32,
    n: u32,
) -> Result<Option<Ty>, String> {
    Ok(Some(match op {
        // `AlgoStats1D` reads numbers; `Sum` adds points and vectors too
        // `Sum` of points is a point (`AlgoSum`); the sum of complex
        // numbers is a plain point
        ListOp::Sum if matches!(elem, Elem::Vec | Elem::Complex) => Ty::Vec,
        ListOp::Sum if elem == Elem::Function && matches!(nodes[l as usize], Node::Obj(_)) => {
            Ty::Num(0)
        }
        ListOp::Sum if elem == Elem::Object => Ty::Num(0),
        ListOp::Sum => of_numbers(numbers)?,
        // `AlgoStats1D` of a list of points is undefined
        ListOp::Mean if n == NONE && matches!(elem, Elem::Vec | Elem::Complex) => Ty::Num(0),
        ListOp::Mean if n == NONE => of_numbers(numbers)?,
        ListOp::Mode => Ty::List(Elem::Num),
        ListOp::AngleStat => Ty::Num(1),
        ListOp::GeometricMean | ListOp::HarmonicMean | ListOp::RootMeanSquare => Ty::Num(0),
        ListOp::Sxx { angle, .. } | ListOp::SigmaXX { angle, .. } => Ty::Num(i8::from(angle)),
        op if takes_frequencies(op) => Ty::Num(0),
        op if op.is_paired_statistic() => Ty::Num(0),
        _ => return Ok(None),
    }))
}

/// The value of a list command of this group (see `commands::list_value`).
pub(super) fn list_value<const M: bool>(
    ctx: &Ctx<'_, M>,
    i: u32,
    op: ListOp,
    l: u32,
    n: u32,
) -> Option<Val> {
    Some(match op {
        ListOp::Sum if ctx.e.tys[i as usize] == Ty::Vec => ctx.sum_vectors(l, n),
        ListOp::Sum => Val::N(ctx.stats(op, l, n)),
        ListOp::Mean
            if n == NONE
                && matches!(ctx.e.tys[l as usize], Ty::List(Elem::Vec | Elem::Complex)) =>
        {
            Val::N(f64::NAN)
        }
        ListOp::Mean if n == NONE => Val::N(ctx.stats(op, l, n)),
        ListOp::Median | ListOp::Q1 | ListOp::Q3 => {
            Val::N(crate::expr::distributions::kept(ctx, i, || {
                ctx.rank_statistic(op, l, n)
            }))
        }
        ListOp::Mode => Val::N(f64::NAN),
        ListOp::AngleStat => Val::N(ctx.full_number(l)),
        ListOp::GeometricMean | ListOp::HarmonicMean | ListOp::RootMeanSquare => {
            Val::N(ctx.simple_mean(op, l).unwrap_or(f64::NAN))
        }
        ListOp::Sxx { points, late, .. } => Val::N(
            ctx.x_moment(true, points, late, i, l, n)
                .unwrap_or(f64::NAN),
        ),
        ListOp::SigmaXX { points, late, .. } if n == NONE => Val::N(
            ctx.x_moment(false, points, late, i, l, NONE)
                .unwrap_or(f64::NAN),
        ),
        op if takes_frequencies(op) => Val::N(ctx.moments(op, l, n).unwrap_or(f64::NAN)),
        op if op.is_paired_statistic() => {
            Val::N(ctx.paired_statistic(op, l, n).unwrap_or(f64::NAN))
        }
        _ => return None,
    })
}

/// Read numeric-compatible samples, including segments and Booleans.
fn sample_number(slot: Slot) -> Option<f64> {
    match (slot.kind, slot.value) {
        (Kind::Segment, Value::Segment { x1, y1, x2, y2 }) => Some(segment_length(x1, y1, x2, y2)),
        (Kind::Segment, _) => Some(f64::NAN),
        // GeoBoolean::getDouble reads the stored false even when undefined.
        (Kind::Boolean, Value::Undefined) => Some(0.0),
        _ => number_of(slot),
    }
}

fn numeric_magnitude(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Number
            | Kind::Angle
            | Kind::Boolean
            | Kind::Segment
            | Kind::Polygon
            | Kind::PolyLine
            | Kind::Arc
            | Kind::Sector
    )
}

fn magnitude_sample(slot: Slot) -> Option<f64> {
    if let Some(value) = geometry_number(&slot) {
        return Some(value);
    }
    match (slot.kind, slot.value) {
        (Kind::Polygon | Kind::PolyLine | Kind::Arc | Kind::Sector, Value::Undefined) => {
            Some(f64::NAN)
        }
        _ => sample_number(slot),
    }
}

/// What a rank statistic's compute gives.
enum Rank {
    Value(f64),
    Undefined,
    /// The reference leaves the output as it was.
    Kept,
}

impl From<Option<f64>> for Rank {
    fn from(value: Option<f64>) -> Self {
        value.map_or(Self::Undefined, Self::Value)
    }
}

impl<const M: bool> Ctx<'_, M> {
    /// Raw x samples. The paired form of `Sxx` checks Y's size and element
    /// types. Its centered sum depends only on X.
    fn x_moment_template(&self, node: u32, operand: u32) -> Option<Kind> {
        let lists = self.lists?;
        let previous = self
            .e
            .list_history
            .records()
            .x_moment_kinds
            .get(&node)
            .copied();
        if previous.is_some() {
            return previous;
        }
        let mark = lists.len();
        let template = Ctx {
            use_zip_templates: true,
            ..*self
        };
        let kind = template.list(operand).and_then(|(start, len)| {
            if len == 0 {
                crate::expr::eval::throw();
                return None;
            }
            Some(lists.read(self.c, start).kind)
        });
        lists.truncate(mark);
        if let Some(kind) = kind {
            let mut records = self.e.list_history.records();
            records.x_moment_kinds.insert(node, kind);
            records.revision = records.revision.wrapping_add(1);
        }
        kind
    }

    fn x_moment(
        &self,
        centered: bool,
        points: bool,
        late: bool,
        node: u32,
        x: u32,
        y: u32,
    ) -> Option<f64> {
        let lists = self.lists?;
        let (start, len) = self.list(x)?;
        let points = if !late {
            points
        } else if self.locals.is_some() {
            !numeric_magnitude(self.x_moment_template(node, x)?)
        } else {
            len != 0 && !numeric_magnitude(lists.read(self.c, start).kind)
        };
        let y_start = if y == NONE {
            None
        } else {
            let (start, y_len) = self.list(y)?;
            if len != y_len {
                return None;
            }
            Some(start)
        };
        let reads = u64::from(len) * (1 + u64::from(y_start.is_some()));
        if !lists.charge(reads) {
            return None;
        }
        let (mut sum, mut squares) = (0.0, 0.0);
        for k in 0..len {
            if y_start.is_some_and(|start| !numeric_magnitude(lists.read(self.c, start + k).kind)) {
                return None;
            }
            let slot = lists.read(self.c, start + k);
            let x = if points {
                match (slot.kind, slot.shown()) {
                    (Kind::Point, Value::Point { x, .. }) => x,
                    (Kind::Point, _) => f64::NAN,
                    _ => return None,
                }
            } else {
                magnitude_sample(slot)?
            };
            sum += x;
            squares += x * x;
        }
        Some(if centered {
            squares - sum * sum / f64::from(len)
        } else {
            squares
        })
    }

    pub(super) fn percentile(&self, first: u32, arity: u32) -> Option<f64> {
        let percent = self.full_number(first + arity - 1) * 100.0;
        if percent.is_nan() && arity == 2 {
            // an undefined probability passes the range checks of
            // `AlgoPercentile` and of the library's `Percentile.evaluate`,
            // which answers the only value of one sample (and fails past it)
            let lists = self.lists?;
            let (start, len) = self.list(first)?;
            if len > 1 {
                // `estimate` reads the sample at index -1
                crate::expr::eval::throw();
            }
            return (len == 1)
                .then(|| magnitude_sample(lists.read(self.c, start)))
                .flatten();
        }
        if !(percent > 0.0 && percent <= 100.0) {
            return None;
        }
        let lists = self.lists?;
        let (start, len) = self.list(first)?;
        if len == 0 {
            return None;
        }
        if arity == 3 {
            // `AlgoPercentile.computeFromFrequencies`
            let (fstart, frequency_len) = self.list(first + 1)?;
            if frequency_len != len || !lists.charge(u64::from(len) * u64::from(4 + len.ilog2())) {
                return None;
            }
            let mut pairs = Vec::with_capacity(len as usize);
            for k in 0..len {
                let value = magnitude_sample(lists.read(self.c, start + k))?;
                let frequency = magnitude_sample(lists.read(self.c, fstart + k))?;
                if !frequency.is_finite() || frequency < 0.0 {
                    return None;
                }
                pairs.push((value, frequency));
            }
            let table = ranks::Table::new(pairs.into_iter());
            let n = table.n;
            if n == 0 || !lists.charge(2 * table.len() as u64) {
                return None;
            }
            let pos = percent / 100.0 * (f64::from(n) + 1.0);
            return Some(if pos < 1.0 {
                table.value_at(0)
            } else if pos >= f64::from(n) {
                table.value_at(n.wrapping_sub(1))
            } else {
                let int_pos = pos.floor() as i32;
                let lower = table.value_at(int_pos - 1);
                let upper = table.value_at(int_pos);
                lower + (pos - f64::from(int_pos)) * (upper - lower)
            });
        }
        if !lists.charge(u64::from(len)) {
            return None;
        }
        let mut work = Vec::with_capacity(len as usize);
        for k in 0..len {
            let value = magnitude_sample(lists.read(self.c, start + k))?;
            work.push(if value.is_nan() { f64::NAN } else { value });
        }
        if len == 1 {
            return Some(work[0]);
        }
        ranks::legacy_percentile(&mut work, percent, &mut |units| lists.charge(units))
    }

    pub(super) fn mode(&self, l: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let (start, len) = self.list(l)?;
        if len == 0 || !lists.charge(u64::from(len) * u64::from(3 + len.ilog2())) {
            return None;
        }
        let mut values = Vec::with_capacity(len as usize);
        for k in 0..len {
            let value = sample_number(lists.read(self.c, start + k))?;
            // NaNs never compare equal in a run of repeated values.
            if !value.is_nan() {
                values.push(value);
            }
        }
        values.sort_unstable_by(f64::total_cmp);
        let runs = || values.chunk_by(|a, b| a == b);
        let mut longest = 1;
        let mut count = 0;
        for run in runs().filter(|run| run.len() > 1) {
            if run.len() > longest {
                longest = run.len();
                count = 0;
            }
            if run.len() == longest {
                count += 1;
            }
        }
        let result = lists.reserve(count)?;
        if count > 0 {
            for (k, run) in runs().filter(|run| run.len() == longest).enumerate() {
                lists.set(result + k as u32, Slot::number(run[0]));
            }
        }
        Some((result, count))
    }

    fn simple_mean(&self, op: ListOp, l: u32) -> Option<f64> {
        let lists = self.lists?;
        let (start, len) = self.list(l)?;
        if len == 0 || !lists.charge(u64::from(len)) {
            return None;
        }
        let mut sum = 0.0;
        for k in 0..len {
            let value = sample_number(lists.read(self.c, start + k))?;
            sum += match op {
                ListOp::GeometricMean => value.ln(),
                ListOp::HarmonicMean => value.recip(),
                ListOp::RootMeanSquare => value * value,
                _ => unreachable!(),
            };
        }
        let size = f64::from(len);
        Some(match op {
            ListOp::GeometricMean => (sum / size).exp(),
            ListOp::HarmonicMean => size / sum,
            ListOp::RootMeanSquare => (sum / size).sqrt(),
            _ => unreachable!(),
        })
    }

    /// `AlgoStats1D` takes fractional weights and uses midpoints when
    /// there is one more class boundary than frequency.
    fn moments(&self, op: ListOp, l: u32, f: u32) -> Option<f64> {
        let lists = self.lists?;
        let (start, len) = self.list(l)?;
        let (frequencies, grouped, size) = if f == NONE {
            (None, false, len)
        } else {
            let (fstart, flen) = self.list(f)?;
            if len != flen && len != flen + 1 {
                return None;
            }
            (Some(fstart), len > flen, flen)
        };
        let reads = 1 + u64::from(frequencies.is_some()) + u64::from(grouped);
        let passes = if op == ListOp::Mad { 2 } else { 1 };
        let sigma = matches!(op, ListOp::SigmaXX { .. });
        if (size == 0 && !sigma) || !lists.charge(u64::from(size) * reads * passes) {
            return None;
        }
        let read_number = if sigma { magnitude_sample } else { number_of };
        let samples = (0..size).map(|k| {
            let first = read_number(lists.read(self.c, start + k))?;
            let value = if grouped {
                let next = read_number(lists.read(self.c, start + k + 1))?;
                (first + next) / 2.0
            } else {
                first
            };
            let weight = match frequencies {
                Some(fstart) => read_number(lists.read(self.c, fstart + k))?,
                None => 1.0,
            };
            if weight < 0.0 {
                return None;
            }
            Some((value, weight))
        });
        let (mut sum, mut squares, mut total) = (0.0, 0.0, 0.0);
        for sample in samples.clone() {
            let (value, weight) = sample?;
            let weighted = value * weight;
            sum += weighted;
            squares += value * weighted;
            total += weight;
        }
        let mean = sum / total;
        Some(match op {
            ListOp::SigmaXX { .. } => squares,
            ListOp::Mean => mean,
            ListOp::Mad => {
                let mut deviation = 0.0;
                for sample in samples {
                    let (value, weight) = sample?;
                    deviation += (mean - value).abs() * weight;
                }
                deviation / total
            }
            ListOp::Variance => squares / total - mean * mean,
            ListOp::Sd => (squares / total - mean * mean).sqrt(),
            ListOp::SampleVariance => (squares - sum * sum / total) / (total - 1.0),
            ListOp::SampleSd => ((squares - sum * sum / total) / (total - 1.0)).sqrt(),
            _ => unreachable!(),
        })
    }

    /// `AlgoMedian`, `AlgoQ1` and `AlgoQ3`. `None` when the reference
    /// leaves its output as it was: a quartile of a value list and a
    /// frequency list of different lengths, a grouped median with no class
    /// that reaches half the total.
    fn rank_statistic(&self, op: ListOp, l: u32, f: u32) -> Option<f64> {
        Some(match self.rank_statistic_value(op, l, f) {
            Rank::Value(value) => value,
            Rank::Undefined => f64::NAN,
            Rank::Kept => return None,
        })
    }

    fn rank_statistic_value(&self, op: ListOp, l: u32, f: u32) -> Rank {
        let Some(lists) = self.lists else {
            return Rank::Undefined;
        };
        let Some((start, len)) = self.list(l) else {
            return Rank::Undefined;
        };
        let quartile = op != ListOp::Median;
        if len == 0 || (quartile && len < 2) {
            return Rank::Undefined;
        }
        if f == NONE {
            return self.raw_rank(lists, op, start, len).into();
        }
        let Some((fstart, flen)) = self.list(f) else {
            return Rank::Undefined;
        };
        if len != flen {
            return if quartile {
                Rank::Kept
            } else if len == flen + 1 {
                self.grouped_median(lists, start, fstart, flen)
            } else {
                Rank::Undefined
            };
        }
        if !lists.charge(u64::from(len) * u64::from(4 + len.ilog2())) {
            return Rank::Undefined;
        }
        let mut pairs = Vec::with_capacity(len as usize);
        for k in 0..len {
            let Some(frequency) = number_of(lists.read(self.c, fstart + k)) else {
                return Rank::Undefined;
            };
            // NaN passes the check of a negative frequency and counts 0.
            if frequency < 0.0 {
                return Rank::Undefined;
            }
            pairs.push((f64::NAN, frequency));
        }
        for (k, pair) in pairs.iter_mut().enumerate() {
            let Some(value) = number_of(lists.read(self.c, start + k as u32)) else {
                return Rank::Undefined;
            };
            pair.0 = value;
        }
        let table = ranks::Table::new(pairs.into_iter());
        let n = table.n;
        if !lists.charge(2 * table.len() as u64) {
            return Rank::Undefined;
        }
        let at = |index: i32| table.value_at(index);
        let pair = |a: i32, b: i32| (at(a) + at(b)) / 2.0;
        // Java's 32-bit arithmetic, wrapping like the reference's.
        let (n1, n3) = (n.wrapping_add(1), n.wrapping_mul(3));
        Rank::Value(match op {
            ListOp::Median if n == 0 => return Rank::Undefined,
            ListOp::Median if n % 2 == 0 => pair(n / 2, n / 2 - 1),
            ListOp::Median => at(n.wrapping_sub(1) / 2),
            _ if n < 2 => return Rank::Undefined,
            ListOp::Q1 => match n % 4 {
                0 => pair(n / 4 - 1, n.wrapping_add(4) / 4 - 1),
                1 => pair((n - 1) / 4 - 1, n.wrapping_add(3) / 4 - 1),
                2 => at(n.wrapping_add(2) / 4 - 1),
                _ => at(n1 / 4 - 1),
            },
            _ => match n % 4 {
                0 => pair(n3 / 4 - 1, n3.wrapping_add(4) / 4 - 1),
                1 => pair(n3.wrapping_add(1) / 4 - 1, n3.wrapping_add(5) / 4 - 1),
                2 => at(n3.wrapping_add(2) / 4 - 1),
                _ => at(n3.wrapping_add(3) / 4 - 1),
            },
        })
    }

    /// The raw forms: the sorted samples, read at the positions of the
    /// reference's formulas (the median of the lower or upper half for the
    /// quartiles).
    fn raw_rank(&self, lists: &Lists, op: ListOp, start: u32, len: u32) -> Option<f64> {
        if !lists.charge(u64::from(len) * u64::from(3 + len.ilog2())) {
            return None;
        }
        let mut sorted = Vec::with_capacity(len as usize);
        for k in 0..len {
            let value = number_of(lists.read(self.c, start + k))?;
            sorted.push(if value.is_nan() { f64::NAN } else { value });
        }
        sorted.sort_unstable_by(f64::total_cmp);
        let len = len as usize;
        let size = if op == ListOp::Median { len } else { len / 2 };
        let offset = if op == ListOp::Q3 { len - size } else { 0 };
        let (lower, upper) = (offset + (size - 1) / 2, offset + size / 2);
        Some(if lower == upper {
            sorted[lower]
        } else {
            (sorted[lower] + sorted[upper]) / 2.0
        })
    }

    /// `AlgoMedian` of classes: interpolates inside the class that holds
    /// half of the total weight. The target uses the fractional weights,
    /// the running count their `(int)` casts in 32-bit arithmetic.
    fn grouped_median(&self, lists: &Lists, start: u32, fstart: u32, len: u32) -> Rank {
        if !lists.charge(4 * u64::from(len)) {
            return Rank::Undefined;
        }
        let read = |i| number_of(lists.read(self.c, i)).unwrap_or(f64::NAN);
        let n = (0..len).map(|k| read(fstart + k)).sum::<f64>();
        let mut cumulative = 0i32;
        for k in 0..len {
            let low = read(start + k);
            let high = read(start + k + 1);
            let frequency = read(fstart + k) as i32;
            if frequency < 0 {
                return Rank::Undefined;
            }
            if f64::from(cumulative.wrapping_add(frequency)) >= n / 2.0 {
                return Rank::Value(
                    low + (high - low) * (n / 2.0 - f64::from(cumulative)) / f64::from(frequency),
                );
            }
            cumulative = cumulative.wrapping_add(frequency);
        }
        Rank::Kept
    }

    /// `AlgoStats1D`: the sum, product or mean of the first `n` (all by
    /// default) elements as doubles. `n` is cut to a whole number and
    /// anything outside the list is undefined; no elements sum to 0, and
    /// have no product (as recorded with the harness) and no mean.
    pub(crate) fn stats(&self, op: ListOp, l: u32, n: u32) -> f64 {
        let Some(lists) = self.lists else {
            return f64::NAN;
        };
        // `Sum(list, frequencies)`: a second list weights the elements,
        // and a list one longer than its frequencies holds class bounds
        // whose midpoints count instead (`AlgoStats1D`).
        if op == ListOp::Sum && n != NONE && matches!(self.e.tys[n as usize], Ty::List(_)) {
            return self.sum_frequencies(lists, l, n);
        }
        let Some((start, size)) = self.truncated(l, n) else {
            return f64::NAN;
        };
        if size == 0 {
            return if op == ListOp::Sum { 0.0 } else { f64::NAN };
        }
        let (mut sum, mut product) = (0.0, 1.0);
        if !lists.charge(u64::from(size)) {
            return f64::NAN;
        }
        for k in 0..size {
            let slot = lists.read(self.c, start + k);
            let value = if op == ListOp::Sum {
                magnitude_sample(slot)
            } else {
                number_of(slot)
            };
            let Some(v) = value else {
                return f64::NAN;
            };
            sum += v;
            product *= v;
        }
        match op {
            ListOp::Sum => sum,
            ListOp::Product => product,
            _ => sum / f64::from(size),
        }
    }

    /// `Sum(list, frequencies)` (`AlgoStats1D` with `STATS_SIGMAX`): the
    /// sum of each element times its frequency, with the midpoint rule for
    /// class bounds; lists of any other lengths, a negative frequency or a
    /// missing element make the sum undefined, and no elements sum to 0.
    fn sum_frequencies(&self, lists: &crate::expr::eval::Lists, l: u32, f: u32) -> f64 {
        let (Some((start, len)), Some((fstart, flen))) = (self.list(l), self.list(f)) else {
            return f64::NAN;
        };
        let classes = len == flen + 1;
        if !classes && len != flen {
            return f64::NAN;
        }
        let size = if classes { len - 1 } else { len };
        if size == 0 {
            return 0.0;
        }
        if !lists.charge(u64::from(size) * (2 + u64::from(classes))) {
            return f64::NAN;
        }
        let mut sum = 0.0;
        for k in 0..size {
            let Some(value) = magnitude_sample(lists.read(self.c, start + k)) else {
                return f64::NAN;
            };
            let value = if classes {
                match magnitude_sample(lists.read(self.c, start + k + 1)) {
                    Some(next) => (value + next) / 2.0,
                    None => return f64::NAN,
                }
            } else {
                value
            };
            let Some(frequency) = magnitude_sample(lists.read(self.c, fstart + k)) else {
                return f64::NAN;
            };
            if frequency < 0.0 {
                return f64::NAN;
            }
            sum += value * frequency;
        }
        sum
    }

    /// The list `l` and how many of its elements a truncation `n` keeps
    /// (`AlgoStats1D`): all without `n`, `(int) n` otherwise, where 0 is
    /// none and a count below 0 or past the end is undefined.
    fn truncated(&self, l: u32, n: u32) -> Option<(u32, u32)> {
        let lists = self.lists?;
        let truncate = (n != NONE).then(|| {
            let mark = lists.len();
            let t = self.full_number(n);
            lists.truncate(mark);
            t
        });
        let (start, len) = self.list(l)?;
        match truncate {
            None => Some((start, len)),
            Some(t) if t.is_nan() => None,
            // Java's `(int)`: towards zero, saturating
            Some(t) => match u32::try_from(t as i32) {
                Ok(t) if t <= len => Some((start, t)),
                _ => None,
            },
        }
    }

    /// `Sum` of points and vectors: the sum of their coordinates.
    pub(crate) fn sum_vectors(&self, l: u32, n: u32) -> Val {
        let undefined = Val::V(f64::NAN, f64::NAN);
        let Some(lists) = self.lists else {
            return undefined;
        };
        let Some((start, size)) = self.truncated(l, n).filter(|&(_, size)| size > 0) else {
            return undefined;
        };
        let (mut x, mut y) = (0.0, 0.0);
        if !lists.charge(u64::from(size)) {
            return undefined;
        }
        for k in 0..size {
            // a complex number element counts with its coordinates
            match slot_val(&lists.read(self.c, start + k)) {
                Val::V(a, b) | Val::C(a, b) => {
                    x += a;
                    y += b;
                }
                _ => return undefined,
            }
        }
        Val::V(x, y)
    }

    /// `Product` of points, vectors and complex numbers: the complex
    /// product of their coordinates (`PointNDFold`); any other element
    /// makes it undefined.
    pub(crate) fn product_coordinates(&self, l: u32, n: u32) -> Val {
        use crate::expr::complex::Complex;
        let undefined = Val::V(f64::NAN, f64::NAN);
        let Some(lists) = self.lists else {
            return undefined;
        };
        let Some((start, size)) = self.truncated(l, n).filter(|&(_, size)| size > 0) else {
            return undefined;
        };
        if !lists.charge(u64::from(size)) {
            return undefined;
        }
        let mut product = Complex::ONE;
        for k in 0..size {
            match slot_val(&lists.read(self.c, start + k)) {
                Val::V(a, b) | Val::C(a, b) => product = product.multiply(Complex::new(a, b)),
                _ => return undefined,
            }
        }
        Val::V(product.re, product.im)
    }
}

#[cfg(test)]
mod tests {
    use crate::expr::{with_evaluation_budget, work_done};
    use crate::{script, Kind, Value};

    #[test]
    fn x_moments_follow_named_lists_and_recover() {
        let mut c = script::load(
            "n = 1\nX = {2, 3}\nY = If(n > 0, {n, 1}, {})\na = SXX(X, Y)\nb = SigmaXX(X, Y)\nc = Sxx(Y)\nd = SigmaXX(Y)",
        )
        .unwrap();
        let outputs = ["a", "b", "c", "d"].map(|name| c.id(name).unwrap());
        let n = c.id("n").unwrap();
        for (input, expected) in [
            (1.0, [Some(0.5), Some(13.0), Some(0.0), Some(2.0)]),
            (2.0, [Some(0.5), Some(17.0), Some(0.5), Some(5.0)]),
            (0.0, [None, None, None, Some(0.0)]),
            (2.0, [Some(0.5), Some(17.0), Some(0.5), Some(5.0)]),
        ] {
            c.set_number(n, input).unwrap();
            assert_eq!(outputs.map(|id| c.number(id)), expected);
            assert!(outputs.iter().all(|&id| c.kind(id) == Kind::Number));
        }
    }

    #[test]
    fn x_moments_classify_large_inline_lists() {
        let c = script::load(
            "P = Sequence((k,k), k, 1, 20000)\na = SigmaXX(P)\nb = SigmaXX(Reverse(P))",
        )
        .unwrap();
        assert_eq!(c.number(c.id("a").unwrap()), Some(2_666_866_670_000.0));
        assert_eq!(c.number(c.id("b").unwrap()), c.number(c.id("a").unwrap()));
    }

    #[test]
    fn x_moment_probes_do_not_use_spreadsheet_visits_in_algebra() {
        let samples = (0..17_000)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let terms = (0..70)
            .map(|i| format!("Sxx({{{i},{},{}}})", i + 1, i + 2))
            .collect::<Vec<_>>()
            .join("+");
        let c = script::load(&format!("a = SigmaXX({{{samples}}})\nb = {terms}")).unwrap();
        let squares = (0..17_000_i64).map(|i| i * i).sum::<i64>() as f64;
        assert_eq!(c.number(c.id("a").unwrap()), Some(squares));
        assert_eq!(c.number(c.id("b").unwrap()), Some(140.0));
    }

    #[test]
    fn x_moments_recover_when_an_oversized_inline_list_shrinks() {
        let mut c = script::load("n = 2000000\na = SigmaXX(Sequence(n))").unwrap();
        let a = c.id("a").unwrap();
        assert_eq!(c.value(a), Value::Undefined);
        c.set_number(c.id("n").unwrap(), 3.0).unwrap();
        assert_eq!(c.number(a), Some(14.0));
    }

    #[test]
    fn x_moments_probe_keeps_inactive_helper_element_caps_separate() {
        let c = script::load(
            "n = 1\na = SigmaXX(If(n > 0, {(2,3)}, Take(Sequence((k,k),k,1,2000000),1,1)))",
        )
        .unwrap();
        assert_eq!(c.number(c.id("a").unwrap()), Some(4.0));
    }

    #[test]
    fn x_moments_probe_charges_inactive_helpers_to_the_spreadsheet() {
        let c = script::load("n = 1").unwrap();
        let formula = "SigmaXX(If(n > 0, {1}, Take(Sequence(k,k,1,1000000),1,1)))";
        let mut budget = 16_384;
        let before = work_done();
        let result = crate::expr::spreadsheet_coordinate(&c, formula, &mut budget);
        assert_eq!(result.unwrap_err(), crate::spreadsheet::LIMIT);
        let spent = work_done() - before;
        assert!(spent <= 16_384 + crate::expr::MAX_OVERRUN, "spent {spent}");
    }

    #[test]
    fn x_moment_probe_reports_initial_spreadsheet_work_exhaustion() {
        let c = script::load("").unwrap();
        let mut budget = 16_384;
        let result = with_evaluation_budget(0, || {
            crate::expr::spreadsheet_coordinate(&c, "SigmaXX({1})", &mut budget)
        });
        assert_eq!(result.unwrap_err(), crate::spreadsheet::LIMIT);
    }

    #[test]
    fn x_moments_respect_list_forms_and_the_scan_budget() {
        let mut c = script::load(
            "L = Sequence(1024)\nF = {0.5, 1.25}\nG = {50000000, 125000000}\nX = {1, 3, 9}",
        )
        .unwrap();
        for (call, expected) in [
            ("SigmaXX({}, {})", Some(0.0)),
            ("SigmaXX({2}, {})", Some(0.0)),
            ("Sxx({(1, 2)}, {0})", None),
            ("SigmaXX({(1, 2)}, {0})", None),
            ("SigmaXX({Vector((1, 2))})", None),
            // separate numbers are one list
            ("SigmaXX(1, 2)", Some(5.0)),
        ] {
            let id = script::exec(&mut c, &format!("a = {call}"))
                .unwrap()
                .unwrap();
            assert_eq!(c.number(id), expected, "{call}");
            assert_eq!(c.kind(id), Kind::Number, "{call}");
        }
        for call in [
            // `GeoList.get(0)` of an empty list throws
            "Sxx({})",
            "SigmaXX({})",
            "Sxx(1, 2)",
            "Sxx({1, 2}, 1)",
            "SigmaXX({1, 2}, {1, 2}, true)",
        ] {
            assert!(
                script::exec(&mut c, &format!("a = {call}")).is_err(),
                "{call}"
            );
        }
        for (call, budget) in [
            ("Sxx(L)", 512),
            ("Sxx(L, L)", 1024),
            ("SigmaXX(L)", 512),
            ("SigmaXX(L, L)", 1024),
        ] {
            let line = format!("a = {call}");
            let id = with_evaluation_budget(budget, || script::exec(&mut c, &line))
                .unwrap()
                .unwrap();
            assert_eq!(c.value(id), Value::Undefined, "{call}");
            let id = script::exec(&mut c, &line).unwrap().unwrap();
            assert!(c.value(id).is_defined(), "{call}");
        }
        let work = [("F", 47.0), ("G", 4_700_000_000.0)].map(|(frequency, expected)| {
            let before = work_done();
            let id = with_evaluation_budget(128, || {
                script::exec(&mut c, &format!("a = SigmaXX(X, {frequency})"))
            })
            .unwrap()
            .unwrap();
            assert_eq!(c.value(id), Value::Number(expected));
            work_done() - before
        });
        assert_eq!(work[0], work[1]);
    }

    #[test]
    fn percentile_checks_probability_and_frequency_limits() {
        let c = with_evaluation_budget(128, || {
            script::load("a = Percentile({1, 10}, {1, 2147483646}, 0.5)")
        })
        .unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(10.0));
        // the library answers the only sample whatever the probability
        let c = script::load("a = Percentile({4}, 0 / 0)").unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(4.0));

        // two samples and an undefined probability: the reference reads the
        // sample at -1 and fails
        assert!(script::load("a = Percentile({1, 10}, 0 / 0)").is_err());
        let mut c = script::load("q = 0.5\na = Percentile({1, 10}, q)").unwrap();
        script::exec(&mut c, "q = 0 / 0").unwrap();
        assert!(!c.value(c.id("a").unwrap()).is_defined());

        for args in [
            "{1, 10}, {1, 1}, 0 / 0",
            // duplicate counts whose 32-bit sum wraps below the first rank
            "{1, 1, 10}, {2147483647, 1, 0}, 0.5",
            "{1, 10}, {-0.5, 1}, 0.5",
            "{1, 10}, {1 / 0, 1}, 0.5",
            "{1, 10}, {\"x\", 1}, 0.5",
            "{\"x\", 10}, {0, 1}, 0.5",
        ] {
            let c = script::load(&format!("a = Percentile({args})")).unwrap();
            let id = c.id("a").unwrap();
            assert_eq!(c.kind(id), crate::Kind::Number, "{args}");
            assert_eq!(c.value(id), Value::Undefined, "{args}");
        }
    }

    #[test]
    fn percentile_and_rank_counts_wrap_like_java_ints() {
        // `(int)` casts saturate and the sums wrap, as in the reference's
        // overflow probes: a negative total reads the smallest sample.
        for args in [
            "{1, 10}, {1, 2147483647}, 0.5",
            "{1, 10}, {2147483647, 1}, 0.5",
            "{1, 10}, {2147483648, 0}, 0.5",
            "{1, 10}, {2147483647, 2147483647}, 0.5",
        ] {
            let c = script::load(&format!("a = Percentile({args})")).unwrap();
            assert_eq!(c.value(c.id("a").unwrap()), Value::Number(1.0), "{args}");
        }
        // n = 2^31 - 4: 3 n wraps
        let c = script::load("a = Q3({1, 10}, {2147483643, 1})").unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(1.0));
        let c = script::load("a = Median({1, 10}, {2147483647, 2147483647})").unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(1.0));
    }

    #[test]
    fn rank_statistics_keep_their_result_where_the_reference_skips_it() {
        // a new output is zero
        let c = script::load("a = Q1({1, 2, 3}, {1, 1})\nb = Median({0, 1, 2}, {0 / 0, 0 / 0})")
            .unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(0.0));
        assert_eq!(c.value(c.id("b").unwrap()), Value::Number(0.0));
        let mut c = script::load(
            "f = {1, 1, 1, 1}\nq = Q3({1, 2, 3, 4}, f)\ng = {1, 1}\nm = Median({0, 1, 2}, g)",
        )
        .unwrap();
        let (q, m) = (c.id("q").unwrap(), c.id("m").unwrap());
        assert_eq!(c.value(q), Value::Number(3.5));
        assert_eq!(c.value(m), Value::Number(1.0));
        script::exec(&mut c, "f = {1, 1}").unwrap();
        script::exec(&mut c, "g = {0 / 0, 1}").unwrap();
        assert_eq!(c.value(q), Value::Number(3.5));
        assert_eq!(c.value(m), Value::Number(1.0));
        script::exec(&mut c, "f = {0, 1, 1, 1}").unwrap();
        assert_eq!(c.value(q), Value::Number(4.0));
    }

    #[test]
    fn percentile_charges_sorting_work() {
        let mut c = script::load("l = Sequence(1024)").unwrap();
        let line = "a = Percentile(l, 0.5)";
        let id = with_evaluation_budget(1024, || script::exec(&mut c, line))
            .unwrap()
            .unwrap();
        assert_eq!(c.value(id), Value::Undefined);
        let id = script::exec(&mut c, line).unwrap().unwrap();
        assert_eq!(c.value(id), Value::Number(512.5));
    }

    #[test]
    fn variadic_statistics_require_numbers_and_keep_list_and_numeric_expression_forms() {
        let mut c = script::load("a = 30°\nb = 60°\ns = Segment((0, 0), (3, 0))\nr = 42").unwrap();
        for (command, arguments) in [
            ("Median", "a, b"),
            ("Variance", "1, a, 2"),
            ("SD", "30°, 60°"),
            ("SampleVariance", "a + b, 2"),
            ("SampleSD", "a, 2"),
            ("MAD", "a, b"),
            ("Q1", "a, 2"),
            ("Q3", "1, a"),
            ("mean", "a, b"),
            ("Sum", "a, b, a"),
            ("Median", "s, 1"),
        ] {
            let line = format!("r = {command}({arguments})");
            assert!(script::exec(&mut c, &line).is_err(), "accepted {line}");
            assert_eq!(c.value(c.id("r").unwrap()), Value::Number(42.0));
        }
        for (call, expected) in [
            ("Median({a, b})", std::f64::consts::FRAC_PI_4),
            ("Mean({1, a, b})", (1.0 + std::f64::consts::FRAC_PI_2) / 3.0),
            ("Sum({1, a, b})", 1.0 + std::f64::consts::FRAC_PI_2),
            ("Median(a / b, 1, 2)", 1.0),
            ("Median(a * b, 1, 2)", 1.0),
            ("Mean(s + 1, s + 2)", 4.5),
            ("Sum(s + 1, s + 2, s + 3)", 15.0),
        ] {
            let id = script::exec(&mut c, &format!("out = {call}"))
                .unwrap()
                .unwrap();
            let Value::Number(actual) = c.value(id) else {
                panic!("{call} did not produce a number");
            };
            assert!((actual - expected).abs() < 1e-12, "{call} gave {actual}");
        }
    }

    #[test]
    fn variadic_statistics_classify_arguments_with_linear_work() {
        use crate::expr::{parse, types::CHECKED_SLOTS};
        use crate::Construction;

        let c = Construction::new();
        let count = 512;
        for (command, argument, max_slots_per_argument) in [
            ("Median", "1 + 2", 8),
            ("Median", "Median(1, 3)", 16),
            ("Sum", "1 + 2", 16),
            ("Sum", "(1, 2)", 16),
            ("Sum", "\"x\"", 8),
        ] {
            let args = vec![argument; count].join(", ");
            let source = format!("{command}({args})");
            let before = CHECKED_SLOTS.get();
            parse::parse(&c, &source).unwrap();
            let slots = CHECKED_SLOTS.get() - before;
            let limit = max_slots_per_argument * count + 2;
            assert!(
                slots <= limit,
                "{command} of {argument}: {slots} type-check slots, limit {limit}"
            );
        }
    }

    #[test]
    fn statistics_charge_input_rows_without_expanding_frequencies() {
        let mut c =
            script::load("l = {9, 1, 9}\nf = {2, 2, 2}\ng = {20000000, 20000000, 20000000}")
                .unwrap();
        for (command, expected) in [
            ("Median", 9.0),
            ("Q1", 1.0),
            ("Q3", 9.0),
            ("MAD", 32.0 / 9.0),
        ] {
            let work = [("a", "f"), ("b", "g")].map(|(label, frequency)| {
                let line = format!("{label} = {command}(l, {frequency})");
                let before = work_done();
                let id = with_evaluation_budget(128, || script::exec(&mut c, &line))
                    .unwrap()
                    .unwrap();
                let Value::Number(value) = c.value(id) else {
                    panic!("{line} became undefined");
                };
                assert!((value - expected).abs() < 1e-12, "{line} gave {value}");
                work_done() - before
            });
            assert_eq!(work[0], work[1], "{command}");
        }

        let mut c = script::load("l = Sequence(1024)").unwrap();
        for (command, budget) in [("MAD", 1500), ("Median", 4096)] {
            let line = format!("a = {command}(l)");
            let id = with_evaluation_budget(budget, || script::exec(&mut c, &line))
                .unwrap()
                .unwrap();
            assert_eq!(c.value(id), Value::Undefined, "{command}");
            let id = script::exec(&mut c, &line).unwrap().unwrap();
            assert!(c.value(id).is_defined(), "{command}");
        }
    }

    #[test]
    fn statistics_followup_charges_scans_and_sorting() {
        let mut c = script::load("l = Sequence(1024)").unwrap();
        for (command, budget) in [
            ("GeometricMean", 512),
            ("HarmonicMean", 512),
            ("RootMeanSquare", 512),
            ("Mode", 4096),
        ] {
            let line = format!("a = {command}(l)");
            let id = with_evaluation_budget(budget, || script::exec(&mut c, &line))
                .unwrap()
                .unwrap();
            assert_eq!(c.value(id), Value::Undefined, "{command}");
            let id = script::exec(&mut c, &line).unwrap().unwrap();
            assert!(c.value(id).is_defined(), "{command}");
        }
    }

    #[test]
    fn variadic_statistics_followup_classifies_arguments_with_linear_work() {
        use crate::expr::{parse, types::CHECKED_SLOTS};
        use crate::Construction;

        let c = Construction::new();
        let count = 512;
        for command in ["Mode", "GeometricMean", "HarmonicMean", "RootMeanSquare"] {
            let args = vec!["HarmonicMean(1, 3)"; count].join(", ");
            let before = CHECKED_SLOTS.get();
            parse::parse(&c, &format!("{command}({args})")).unwrap();
            let slots = CHECKED_SLOTS.get() - before;
            let limit = 16 * count + 2;
            assert!(
                slots <= limit,
                "{command}: {slots} type-check slots, limit {limit}"
            );
        }
    }
}
